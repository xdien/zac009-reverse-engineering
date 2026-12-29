//! Gated acoustic relative-arrival estimator (Phase 4C Auto TA).
//!
//! This module is pure `std`-only and offline: callers supply impulse responses
//! or equal-length measurement blocks captured with an isolated per-channel
//! repeatable test signal and a common timebase. There is **no** playback,
//! capture, audio-device, filesystem, network or hardware access here, and no
//! function schedules or applies a device write.
//!
//! Algorithm summary (deterministic and bounded):
//! 1. Validate calibration/timebase flags, channel/repeat structure, sample
//!    rates, finite samples, array size bounds, per-trace RMS/energy and SNR.
//! 2. Normalize each trace to unit L2 norm (scaled by peak to avoid overflow).
//! 3. Compute zero-padded linear cross-correlation
//!    `c[lag] = sum_n speaker[n] * reference[n + lag]` via FFT, so a positive
//!    peak lag means the speaker arrives earlier than the reference and equals
//!    the electronic delay that would align it to the reference.
//! 4. Find the integer peak and gate on normalized peak correlation and peak
//!    boundary; refine the peak with windowed-sinc fractional-sample
//!    interpolation.
//! 5. Resolve coherent arrivals with a residual matched-filter / greedy OMP
//!    model over fractional shifted-reference atoms: fit the primary arrival,
//!    scan the residual over the entire valid linear lag range (including
//!    truncated trace edges with per-lag atom-energy normalization and a
//!    minimum overlap-energy guard), extract coherent secondary taps only when
//!    both the post-fit coefficient significance and the residual-energy
//!    reduction are significant, and compare the total secondary/primary
//!    amplitude ratio against the 6 dB PSLR gate using the joint
//!    delay+amplitude covariance and a conservative noise margin (fail-closed
//!    for near-gate noisy or ill-conditioned fits). Single-arrival fits are
//!    gated against both noise and full-range residual coherence and report a
//!    documented noise/model-residual-limited PSLR; smooth noisy references use
//!    errors-in-variables Gram correction and sparse noisy references are
//!    noise-conditioned. Raw measurement blocks estimate output-domain noise
//!    directly from the normalized observation/fit residual; integer snapping
//!    is never used for gating.
//! 6. For repeated measurements, compute per-repeat estimates and gate on
//!    spread and sequential drift bounds; aggregate by arithmetic mean.
//!
//! Semantic separation: the estimate is a relative acoustic arrival derived
//! from the supplied traces and converted to a proposed electronic delay. It
//! includes whatever crossover/loudspeaker/room group delay is present in the
//! traces and does **not** separate crossover group delay from propagation
//! delay. Absolute latency, calibrated SPL and arbitrary microphone-position
//! accuracy are never claimed.

#![allow(clippy::cast_possible_wrap, clippy::struct_excessive_bools)]

use std::f64::consts::PI;
use std::fmt;

/// Relative tolerance for grouping tied adjacent primary-peak samples into
/// one plateau (not a second arrival). Used only for the legacy second-peak
/// diagnostic scan on clean noiseless single arrivals.
const PLATEAU_TIE_RELATIVE_TOLERANCE: f64 = 1.0e-6;
/// Lower bound used when normalizing residual ratios and signal fractions.
const RESIDUAL_RATIO_EPSILON: f64 = 1.0e-12;
/// Upper bound on extracted coherent arrivals (primary plus secondaries).
const MAX_COHERENT_TAPS: usize = 8;
/// Minimum separation (samples) between distinct coherent arrivals. Closer
/// (sub-sample) overlaps fall under the documented correlation/main-lobe
/// resolution limit and are not split into ill-conditioned atoms.
const MIN_TAP_SEPARATION_SAMPLES: f64 = 0.35;
/// Matched-filter extraction threshold in coefficient standard deviations.
/// Applied over the full valid lag range together with a residual-energy
/// reduction test, controlling false extraction for pure single arrivals while
/// retaining coherent taps whose SNR is well above the policy gate.
const COHERENT_TAP_SIGMA_THRESHOLD: f64 = 4.5;
/// Stricter post-fit tap significance for general (non-delta) reference
/// waveforms: smooth/noisy reference conditioning can leave coherent shape
/// mismatch, and true secondary pulse arrivals still have much higher coherent
/// matched-filter SNR over their multi-sample support.
const COHERENT_NON_DELTA_SIGMA_THRESHOLD: f64 = 8.0;
/// Lower matched-filter screen threshold for generating a candidate delay that
/// is then jointly refined (delay + all amplitudes) before the stricter
/// post-fit significance test; a single-delay residual projection can dilute a
/// true adjacent arrival when the initial single-arrival fit drifts toward it.
const COHERENT_CANDIDATE_SCREEN_SIGMA: f64 = 3.0;
/// Confidence margin `k` (in joint-covariance ratio standard deviations) added
/// to the point secondary/primary ratio before comparing with the gate. Under
/// noise this full conservative margin is always applied (including delay/
/// amplitude covariance and collinearity ridge drift); clean zero-noise fits
/// carry zero statistical uncertainty and are gated on their exact ratio.
const GATE_CONFIDENCE_K_MAX: f64 = 5.0;
/// Minimum conservative reporting margin (in joint-covariance ratio standard
/// deviations) applied to accepted noisy multi-arrival ratios so the reported
/// PSLR is a conservative lower bound rather than an optimistic point
/// estimate. The margin adapts upward with the relative uncertainty (dB per
/// ratio sigma) to keep the conditional-on-acceptance overstatement tail at
/// or below `ACCEPTED_PSLR_OVERSTATEMENT_DB` at `ACCEPTED_PSLR_TAIL_SIGMA`.
const ACCEPTED_PSLR_CONFIDENCE_K: f64 = 1.645;
/// Maximum tolerated optimistic PSLR tail used to size the adaptive margin.
const ACCEPTED_PSLR_OVERSTATEMENT_DB: f64 = 0.1;
/// Tail-sigma target for the adaptive accepted-PSLR reporting bound.
const ACCEPTED_PSLR_TAIL_SIGMA: f64 = 3.15;
/// Robust reference-conditioning threshold in estimated per-sample noise
/// standard deviations. Samples at or below this are discarded from the
/// reference used to build matched-filter atoms when the trace has a
/// measurable sparse-signal noise floor (never applied to dense/measurement
/// traces).
const REFERENCE_CONDITION_SIGMA: f64 = 5.0;
/// Report-only integer-lattice fit tolerance in noise-variance units. A
/// snapped fixed-delay fit within this residual-cost tolerance is used only to
/// report a bounded refusal PSLR / defensible lag after the gate decision; it
/// never gates or accepts a proposal (gating always uses the unsnapped
/// fractional fit).
const INTEGER_SNAP_SIGMA_SQUARED_FACTOR: f64 = 3.0;
/// Relative residual-energy floor below which the coherent model is treated
/// as exact and no additional taps are sought.
const EXACT_RESIDUAL_RELATIVE_FLOOR: f64 = 1.0e-18;
/// Minimum fraction of the reference energy an atom must retain after
/// truncation to the observation window to be considered a viable arrival
/// (prevents tiny far-outside-tail atoms from fitting numerical mismatch).
const MIN_ATOM_OVERLAP_ENERGY_FRACTION: f64 = 0.01;

/// Near-primary separations (in samples, both signs) evaluated when bounding
/// the orthogonalized atom energy of a hidden second arrival. The scan is
/// dense (0.01-sample steps) across the absorbed range up to 0.35, then grows
/// progressively coarser out to 8 samples. In addition, every noisy fit
/// always evaluates `HIDDEN_FRACTIONAL_SCAN_OFFSETS`, densely down to
/// `HIDDEN_FRACTIONAL_MIN_SEPARATION`, without any geometry gate: absorption
/// can shift a fitted delay toward a
/// hidden secondary by ~0.03-0.08 samples, so a true >=0.10 separation can
/// sit arbitrarily close to the fitted delay, and no delay-geometry heuristic
/// may disable the low-floor bound. The extraction separation guard stays at
/// 0.35; the hidden/absorbed bound covers every arrival that can merge into a
/// fitted tap's delay/amplitude ridge. The orthogonalized energy is always
/// computed from the actual truncated atom (never a fixed overlap-energy
/// floor).
const HIDDEN_SCAN_OFFSETS: [f64; 52] = [
    0.10, 0.11, 0.12, 0.13, 0.14, 0.15, 0.16, 0.17, 0.18, 0.19, 0.20, 0.21, 0.22, 0.23, 0.24, 0.25,
    0.26, 0.27, 0.28, 0.29, 0.30, 0.31, 0.32, 0.33, 0.34, 0.35, 0.38, 0.40, 0.42, 0.45, 0.48, 0.50,
    0.55, 0.60, 0.65, 0.70, 0.75, 0.80, 0.85, 0.90, 0.95, 1.00, 1.10, 1.20, 1.40, 1.70, 2.00, 2.50,
    3.00, 4.00, 5.00, 8.00,
];
/// Additional sub-0.10 offsets evaluated for every noisy fit (always on, not
/// geometry-gated) whose absorbed-primary delay shift can move a true
/// separation inside the regular 0.10-from-fitted scan exclusion. The scan is
/// dense right down to `HIDDEN_FRACTIONAL_MIN_SEPARATION = 0.001` (0.001-step
/// from 0.001 through 0.009, then 0.01-step through 0.09) because an
/// absorption shift of ~0.03-0.08 samples can leave a true separation >= 0.01
/// only ~0.001-0.02 from the fitted delay.
const HIDDEN_FRACTIONAL_SCAN_OFFSETS: [f64; 18] = [
    0.001, 0.002, 0.003, 0.004, 0.005, 0.006, 0.007, 0.008, 0.009, 0.01, 0.02, 0.03, 0.04, 0.05,
    0.06, 0.07, 0.08, 0.09,
];

/// Minimum separation (samples) from any fitted tap probed by the hidden/
/// absorbed-arrival bound for both delta and smooth references and for both
/// direct impulse responses and measurement blocks. Every noisy fit scans
/// densely down to `HIDDEN_FRACTIONAL_MIN_SEPARATION` (the low floor is never
/// gated on fitted-delay geometry). Retained as a reference boundary for the
/// dense 0.10..=0.35 part of the scan; the extraction separation guard stays
/// at `MIN_TAP_SEPARATION_SAMPLES`.
const HIDDEN_MIN_SEPARATION: f64 = 0.10;
/// Low fitted-offset scan floor applied to every noisy fit (direct impulse
/// responses and measurement blocks, delta and smooth references). Absorption
/// can shift the fitted delay toward an absorbed secondary by ~0.03-0.08
/// samples (including fitted delays landing within 0.02 of an integer), so a
/// true separation >= 0.01 (and true >= 0.10) can leave the hidden delay only
/// ~0.001-0.02 from the fitted delay. Scanning densely down to 0.001 makes the
/// bound fail closed there instead of accepting on the fitted ratio; no
/// geometry detection heuristic can disable it.
const HIDDEN_FRACTIONAL_MIN_SEPARATION: f64 = 0.001;

/// Scale applied to the extraction significance threshold when converting
/// noise into a hidden/absorbed-arrival amplitude bound. Full threshold (no
/// discount) for both delta and smooth references so an absorbed hidden
/// amplitude is never understated; conservative refusals are preferred.
const HIDDEN_DELTA_BOUND_THRESHOLD_SCALE: f64 = 1.0;
/// Smooth-reference hidden-bound threshold scale (full threshold, see above).
const HIDDEN_SMOOTH_BOUND_THRESHOLD_SCALE: f64 = 1.0;

/// Fractional offsets (in samples) beyond each observation edge probed for
/// edge-truncated delta-sinc atoms whose raw atom energy remains admissible.
const HIDDEN_DELTA_EDGE_FRACTIONS: [f64; 10] = [0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5];

/// Multiple of the extraction significance threshold an additional (beyond
/// primary) coherent tap must reach to be treated as robustly resolved rather
/// than a single threshold-crossing noise peak. A near-threshold noise peak
/// must not turn a single-arrival fit into a multi-tap fit and bypass the
/// hidden/absorbed-arrival confidence bound.
const ROBUST_TAP_SIGMA_MULTIPLIER: f64 = 1.5;
/// Alternatively, a near-threshold added tap whose fitted coefficient is a
/// large fraction of the existing primary (not a tiny noise-peak coefficient)
/// is a genuinely coherent secondary arrival; this preserves strongly
/// overlapping/noisy coherent multi-taps at the ordinary extraction threshold
/// while still rejecting weak noise peaks below the robust threshold.
const LARGE_SECONDARY_RELATIVE_COEF: f64 = 0.25;

/// Normalized atom/derivative-pair correlation above which a noisy multi-tap
/// fit is treated as near-collinear/ambiguous and refused `AmbiguousPeak`
/// instead of emitting a conclusive proposal (the delay/amplitude ridge can
/// redistribute energy between overlapping taps).
const NEAR_COLLINEAR_RHO_LIMIT: f64 = 0.05;

/// Relative residual-noise threshold below which a fit is treated as clean
/// (noiseless) for near-collinear ambiguity gating.
const CLEAN_FIT_RELATIVE_NOISE_LIMIT: f64 = 1.0e-9;

/// Relative noise floor below which the hidden-tap geometry bound is skipped
/// as numerically zero (well below any physically meaningful trace noise).
const HIDDEN_GEOMETRY_NOISE_FLOOR: f64 = 1.0e-12;
/// Relative residual RMS (fit residual / observation RMS) at or below which a
/// fit is treated as an exact noiseless model match (roundoff-level): clean
/// delta/sinc/measurement and integer-shift smooth goldens.
const CLEAN_EXACT_RESIDUAL_RELATIVE_LIMIT: f64 = 1.0e-9;
/// Relative residual RMS upper bound for deterministic dense-smooth
/// fractional-interpolation mismatch (~1e-5 relative for shifted Gaussian
/// pulses). This allowance is only granted when the quiet-region check
/// confirms zero additive noise on the speaker and reference traces.
const HIDDEN_CLEAN_RESIDUAL_RELATIVE_LIMIT: f64 = 2.0e-5;
/// Relative residual RMS upper bound for a clean near-collinear delta absorbed
/// fit whose residual is localized to the main lobe; granted only when the
/// far-region residual confirms zero additive noise.
const CLEAN_DELTA_MERGED_RESIDUAL_RELATIVE_LIMIT: f64 = 4.0e-5;
/// Reference sample magnitude (relative to its peak) below which a sample is
/// treated as signal-free for the dense-smooth quiet-region noise check.
const CLEAN_DENSE_QUIET_REFERENCE_FRACTION: f64 = 1.0e-9;
/// Speaker magnitude (relative to max observation RMS/peak) above which a
/// signal-free quiet sample indicates measurable additive noise.
const CLEAN_DENSE_QUIET_SPEAKER_FRACTION: f64 = 1.0e-8;
/// Minimum quiet observation samples required to trust the dense-smooth
/// noiseless classification (fail closed when too few exist).
const CLEAN_DENSE_QUIET_MIN_SAMPLES: usize = 4;
/// Distance from every fitted delta atom center (samples) excluded when
/// estimating the additive-noise floor from the absorbed-fit residual.
const CLEAN_DELTA_FAR_MARGIN_SAMPLES: f64 = 12.0;
/// Relative far-region residual RMS limit for the clean localized delta check:
/// clean near-collinear absorbed fits leave far residual ~0.015-0.021 of the
/// residual RMS (below ~8e-7 of the observation RMS under the residual limit),
/// while any additive noise >=1e-6 leaves a far residual floor >=~2e-6 of the
/// observation RMS.
const CLEAN_DELTA_FAR_RESIDUAL_RELATIVE_LIMIT: f64 = 1.3e-6;
/// Minimum far observation samples required for the localized delta check.
const CLEAN_DELTA_FAR_MIN_SAMPLES: usize = 8;

use crate::complex::Complex;
use crate::fft::{MAX_FFT_LENGTH, fft_radix2, ifft_radix2};
use crate::transfer::{TransferConfig, estimate_transfer_response};

use super::{
    CORE_SPEED_OF_SOUND_20C_M_S, RAW_POLICY_NOTE, RawDelayMapping, TA_POLICY_NOTE,
    TIME_ALIGNMENT_VERIFIED_RAW_VALUES, TaProposalFlags, TimeEncodingModel, assess_raw_delay,
};

/// Proposal classification label.
pub const AUTO_TA_CLASSIFICATION: &str = "ACOUSTIC_RELATIVE_ARRIVAL_PROPOSAL";
/// Human-readable proposal label.
pub const AUTO_TA_LABEL: &str = "auto-ta-acoustic-proposal-only";
/// Model label attached to flags/exports.
pub const AUTO_TA_MODEL_LABEL: &str = "normalized-cross-correlation-windowed-sinc";
/// Hypothesis label attached to flags/exports.
pub const AUTO_TA_HYPOTHESIS_LABEL: &str = "relative-acoustic-arrival-hypothesis-not-absolute";
/// Policy note repeated on proposals/refusals.
pub const AUTO_TA_POLICY_NOTE: &str = TA_POLICY_NOTE;
/// Isolated per-channel test-signal context (documentation only; no capture).
pub const AUTO_TA_MEASUREMENT_CONTEXT_NOTE: &str = "Inputs are caller-supplied impulse responses or measurement blocks captured with a repeatable isolated per-channel test signal and a validated common timebase. This library performs no playback, capture, audio-device access, network access, filesystem access, scheduling or hardware write.";
/// Deterministic algorithm description attached to proposals.
pub const AUTO_TA_ALGORITHM_NOTE: &str = "Delay estimate = normalized cross-correlation between reference and channel traces (FFT, zero-padded linear correlation), integer peak detection with peak-to-sidelobe/peak-to-second-peak gating, fractional-sample peak refinement via windowed-sinc (Blackman-Harris, configured half-width) interpolation, trace RMS/energy/SNR gating, and repeated-measurement spread/drift checks. Sign: positive estimated relative delay means the channel arrives earlier than the reference and should be delayed electronically to match.";
/// Semantic separation note.
pub const AUTO_TA_SEMANTICS_NOTE: &str = "estimated_relative_delay_ms and proposed_electronic_delay_ms are local electronic-delay proposals derived from measured relative acoustic arrival. acoustic_arrival_offset_vs_reference_ms is the physical relative arrival offset in the supplied traces (negative when the channel arrives earlier). Crossover/loudspeaker group delay and room/reflection effects are included in whatever the traces contain but are NOT separated from propagation delay by this estimator; electronic delay, acoustic arrival and crossover group delay are distinct quantities.";
/// Common timebase note.
pub const COMMON_TIMEBASE_NOTE: &str = "Relative arrival is estimated only under the caller's explicit common clock/session and validated reference assumptions; no absolute latency, calibrated SPL or arbitrary-microphone-position accuracy is claimed.";
/// Reference-latency calibration note.
pub const REFERENCE_LATENCY_NOTE: &str = "Loopback calibration records a known common playback->capture path latency, which cancels in relative channel differences. Without loopback calibration the result is a relative-only hypothesis and Bluetooth/wireless paths are refused. Latency uncertainty must be explicit and within the configured tolerance.";
/// Equivalent-distance assumption note.
pub const EQUIVALENT_DISTANCE_NOTE: &str = "equivalent_distance_m = proposed delay (seconds) * configured nominal speed of sound; default 343.0 m/s (20 degC ideal-gas anchor), not a measured air-temperature calibration.";
/// Interpolation note.
pub const INTERPOLATION_NOTE: &str = "Fractional sample refinement evaluates the band-limited correlation between samples with a windowed-sinc kernel: Blackman-Harris window, `samples[n] * sinc(t - n) * window((t - n) / half_width)` for `half_width` configured samples each side; coarse 0.01-sample grid plus bounded ternary refinement within +-0.5 sample of the integer peak. Accuracy is limited by input bandwidth, noise, dispersion and the documented tolerance; no absolute accuracy claim is made.";

/// Input signal for one repeat: either a caller-supplied impulse response or
/// equal-length raw test-input/measured-output measurement blocks.
#[derive(Debug, Clone, PartialEq)]
pub enum AcousticSignal {
    /// Caller-supplied impulse response samples (already deconvolved or
    /// synthetic).
    ImpulseResponse(Vec<f64>),
    /// Raw measurement blocks (test signal input and measured output) of
    /// equal length at the same sample rate. Converted internally to an
    /// impulse response with the crate's regularized transfer estimator.
    MeasurementBlock {
        /// Test signal samples supplied to the channel.
        test_input: Vec<f64>,
        /// Measured microphone/capture output samples.
        measured_output: Vec<f64>,
    },
}

/// One repeat measurement for a channel.
#[derive(Debug, Clone, PartialEq)]
pub struct AcousticRepeat {
    /// Sample rate of this repeat in Hz; must match the common input rate.
    pub sample_rate_hz: f64,
    /// Impulse response or measurement blocks.
    pub signal: AcousticSignal,
    /// Optional caller-declared SNR in dB; gated in addition to the estimated
    /// trace SNR when present.
    pub declared_snr_db: Option<f64>,
}

impl AcousticRepeat {
    /// Convenience constructor for an impulse-response repeat at 48 kHz.
    #[must_use]
    pub fn impulse_response(sample_rate_hz: f64, samples: Vec<f64>) -> Self {
        Self {
            sample_rate_hz,
            signal: AcousticSignal::ImpulseResponse(samples),
            declared_snr_db: None,
        }
    }
}

/// One channel's channel label and repeat measurements.
#[derive(Debug, Clone, PartialEq)]
pub struct AcousticChannelInput {
    /// Channel/output label (must be unique, non-empty).
    pub channel: String,
    /// One or more repeats; every channel must have the same repeat count as
    /// the reference channel.
    pub repeats: Vec<AcousticRepeat>,
}

/// Explicit calibration/timebase validation flags. Defaults are conservative
/// and refuse estimation until the caller validates them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AcousticCalibration {
    /// Closed loopback path was calibrated.
    pub loopback_calibrated: bool,
    /// Known loopback/common-path latency in ms (required when
    /// `loopback_calibrated`; must be finite and >= 0).
    pub loopback_latency_ms: Option<f64>,
    /// Reference channel trace/position is reliable and validated.
    pub reference_validated: bool,
    /// Captures share one clock and one measurement session.
    pub common_clock_session: bool,
    /// Captures were sequential (requires a drift bound).
    pub sequential_capture: bool,
    /// Caller bound on sequential drift across the session in ms.
    pub sequential_drift_bound_ms: Option<f64>,
    /// Caller bound on latency calibration uncertainty in ms (required).
    pub latency_uncertainty_ms: Option<f64>,
    /// Bluetooth/wireless audio path involved (requires loopback calibration).
    pub bluetooth_path: bool,
}

/// Explicit capture validation flags supplied by the caller in addition to
/// automatic trace checks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcousticValidationFlags {
    /// Clipping was detected in the capture (refuses estimation).
    pub clipping_detected: bool,
    /// SNR/noise-floor validation failed (refuses estimation).
    pub low_snr_or_noise_floor_failure: bool,
    /// Reference channel is flagged unreliable (refuses estimation).
    pub reference_unreliable: bool,
    /// Caller flagged a sample-rate mismatch (refuses estimation).
    pub sample_rate_mismatch_flagged: bool,
}

/// Estimator configuration and documented thresholds. `Default` values are
/// conservative starting points, not validated hardware limits.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoTaConfig {
    /// Minimum trace RMS (scaled to avoid overflow); at or below/practically
    /// quiet traces are refused.
    pub min_rms: f64,
    /// Minimum acceptable SNR in dB (declared and/or estimated).
    pub min_snr_db: f64,
    /// Minimum normalized cross-correlation peak magnitude `[0, 1]`.
    pub min_peak_correlation: f64,
    /// Minimum peak-to-sidelobe/second-peak ratio in dB; peaks closer than
    /// this are ambiguous/inconclusive.
    pub min_peak_to_sidelobe_ratio_db: f64,
    /// Samples excluded on each side of the integer peak when computing the
    /// trace noise floor. Secondary correlation peaks/plateaus are still
    /// detected inside this radius (including within the main lobe), so this
    /// radius never hides comparable nearby arrivals.
    pub peak_exclusion_radius_samples: usize,
    /// Minimum accepted samples per trace.
    pub min_samples_per_trace: usize,
    /// Maximum accepted samples per trace (bounded work).
    pub max_samples_per_trace: usize,
    /// Maximum channels accepted.
    pub max_channels: usize,
    /// Maximum repeats per channel accepted.
    pub max_repeats: usize,
    /// Maximum allowed spread (max-min) across repeated delay estimates (ms).
    pub max_repeat_spread_ms: f64,
    /// Maximum accepted declared sequential drift bound (ms).
    pub max_sequential_drift_ms: f64,
    /// Maximum accepted latency calibration uncertainty (ms).
    pub max_latency_uncertainty_ms: f64,
    /// Optional absolute lag search cap in samples; `None` searches the full
    /// linear lag range.
    pub max_lag_samples: Option<usize>,
    /// Windowed-sinc interpolation half-width in samples (`4..=64`).
    pub interpolation_half_width_samples: usize,
    /// Raw mapping model selected for the per-channel apply-policy precheck.
    pub encoding_model: TimeEncodingModel,
    /// Optional nominal speed of sound (m/s) used for equivalent distance;
    /// `None` disables equivalent distance.
    pub distance_speed_of_sound_mps: Option<f64>,
}

impl Default for AutoTaConfig {
    fn default() -> Self {
        Self {
            min_rms: 1e-6,
            min_snr_db: 20.0,
            min_peak_correlation: 0.5,
            min_peak_to_sidelobe_ratio_db: 6.0,
            peak_exclusion_radius_samples: 4,
            min_samples_per_trace: 8,
            max_samples_per_trace: 262_144,
            max_channels: 32,
            max_repeats: 16,
            max_repeat_spread_ms: 0.25,
            max_sequential_drift_ms: 0.5,
            max_latency_uncertainty_ms: 0.5,
            max_lag_samples: None,
            interpolation_half_width_samples: 24,
            encoding_model: TimeEncodingModel::Core48k,
            distance_speed_of_sound_mps: Some(CORE_SPEED_OF_SOUND_20C_M_S),
        }
    }
}

/// Complete acoustic estimator input; every value is explicit.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoTaInput {
    /// Required common sample rate in Hz.
    pub sample_rate_hz: f64,
    /// Reference channel label; must be one of `channels`.
    pub reference_channel: String,
    /// Reference and speaker channels; the reference channel is included and
    /// receives a zero relative delay row.
    pub channels: Vec<AcousticChannelInput>,
    /// Calibration/timebase flags.
    pub calibration: AcousticCalibration,
    /// Capture validation flags.
    pub validation: AcousticValidationFlags,
    /// Estimator configuration/thresholds.
    pub config: AutoTaConfig,
}

/// Typed acoustic estimation refusal reasons. Multiple independent reasons may
/// be returned in deterministic order; a refusal never contains a guessed
/// delay or clamped value.
#[derive(Debug, Clone, PartialEq)]
pub enum AutoTaRefusalReason {
    /// No channels supplied.
    NoChannels,
    /// Empty/whitespace channel label.
    EmptyChannelLabel {
        /// Input index.
        index: usize,
    },
    /// Duplicate channel label.
    DuplicateChannel {
        /// Duplicated label.
        channel: String,
    },
    /// Reference channel label was not found.
    MissingReferenceChannel {
        /// Requested reference label.
        channel: String,
    },
    /// A channel has no repeats.
    NoRepeats {
        /// Channel label.
        channel: String,
    },
    /// A channel's repeat count differs from the reference channel.
    RepeatCountMismatch {
        /// Channel label.
        channel: String,
        /// Reference repeat count.
        expected: usize,
        /// Channel repeat count.
        actual: usize,
    },
    /// Channel count exceeded the configured bound.
    TooManyChannels {
        /// Supplied count.
        count: usize,
        /// Maximum accepted.
        max: usize,
    },
    /// Repeat count exceeded the configured bound.
    TooManyRepeats {
        /// Channel label.
        channel: String,
        /// Supplied count.
        count: usize,
        /// Maximum accepted.
        max: usize,
    },
    /// Sample rate was non-finite or not positive.
    InvalidSampleRate {
        /// Optional channel context.
        channel: Option<String>,
        /// Optional repeat context.
        repeat: Option<usize>,
        /// Rejected rate in Hz.
        value: f64,
    },
    /// Per-repeat sample rate differs from the declared common rate.
    SampleRateMismatch {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Common declared rate in Hz.
        expected_hz: f64,
        /// Actual repeat rate in Hz.
        actual_hz: f64,
    },
    /// Caller validation flag reported a sample-rate mismatch.
    SampleRateMismatchFlagged,
    /// Trace was empty.
    EmptyTrace {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
    },
    /// Trace was shorter than the configured minimum.
    TraceTooShort {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Actual sample count.
        len: usize,
        /// Minimum accepted.
        min: usize,
    },
    /// Trace exceeded the configured maximum.
    TraceTooLarge {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Actual sample count.
        len: usize,
        /// Maximum accepted.
        max: usize,
    },
    /// Sample was NaN or infinite.
    NonFiniteSample {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Field name (`impulse_response`, `measurement_test_input`, ...).
        field: &'static str,
        /// Sample index.
        index: usize,
    },
    /// Measurement block input/output lengths differ.
    BlockLengthMismatch {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Input length.
        input_len: usize,
        /// Output length.
        output_len: usize,
    },
    /// Measurement block transfer/deconvolution failed.
    MeasurementBlockError {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Underlying error description.
        detail: String,
    },
    /// Trace RMS/peak energy was too low (or zero).
    LowEnergy {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Field/stage label.
        field: &'static str,
        /// Measured RMS.
        rms: f64,
        /// Configured threshold.
        threshold: f64,
    },
    /// Caller validation flag reported clipping.
    ClippingDetected,
    /// Caller validation flag reported SNR/noise-floor failure.
    LowSnrOrNoiseFloorFailure,
    /// Declared SNR was non-finite.
    InvalidDeclaredSnr {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
    },
    /// Effective SNR was below the configured threshold.
    LowSnr {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Effective SNR in dB.
        snr_db: f64,
        /// Minimum accepted dB.
        threshold_db: f64,
    },
    /// Trace left no samples outside the peak exclusion window to estimate
    /// the noise floor, so SNR is unmeasurable and the trace is refused.
    SnrNotMeasurable {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
    },
    /// Reference channel was flagged unreliable by the caller.
    ReferenceFlaggedUnreliable,
    /// Reference channel was not explicitly validated.
    ReferenceNotValidated,
    /// Bluetooth/wireless path lacks loopback calibration.
    BluetoothLatencyUncalibrated,
    /// No common clock/session was asserted.
    NoCommonTimebase,
    /// Loopback calibration flag/value was invalid.
    InvalidLoopbackCalibration {
        /// Explanation.
        detail: &'static str,
    },
    /// Loopback latency supplied without `loopback_calibrated = true`.
    InconsistentLoopbackCalibration,
    /// Latency uncertainty was not supplied.
    MissingLatencyUncertainty,
    /// Latency uncertainty was non-finite or negative.
    InvalidLatencyUncertainty {
        /// Rejected value.
        value: f64,
    },
    /// Latency uncertainty exceeded the configured tolerance.
    LatencyUncertaintyExceeded {
        /// Supplied uncertainty in ms.
        uncertainty_ms: f64,
        /// Configured tolerance in ms.
        tolerance_ms: f64,
    },
    /// Sequential capture lacked a drift bound.
    MissingSequentialDriftBound,
    /// Sequential capture needs at least two repeats per channel so drift
    /// (repeat spread) can be measured; a single repeat cannot verify drift.
    SequentialDriftUnmeasurable {
        /// Supplied repeat count per channel.
        repeat_count: usize,
        /// Minimum required repeat count.
        min_repeats: usize,
    },
    /// Sequential drift bound was non-finite or negative.
    InvalidSequentialDriftBound {
        /// Rejected value.
        value: f64,
    },
    /// Sequential drift bound exceeded the configured tolerance.
    SequentialDriftBoundExceedsTolerance {
        /// Supplied bound in ms.
        bound_ms: f64,
        /// Configured tolerance in ms.
        tolerance_ms: f64,
    },
    /// Configuration field was invalid.
    InvalidConfig {
        /// Field name.
        field: &'static str,
        /// Explanation.
        detail: &'static str,
    },
    /// A computed value was non-finite.
    NonFiniteResult {
        /// Field/operation name.
        field: &'static str,
    },
    /// Correlation peak magnitude was below the minimum (no clear peak).
    NoClearPeak {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Peak normalized correlation magnitude.
        peak_correlation: f64,
        /// Minimum accepted correlation.
        min_correlation: f64,
    },
    /// Peaks were ambiguous / inconclusive.
    AmbiguousPeak {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Peak-to-sidelobe ratio in dB.
        peak_to_sidelobe_ratio_db: f64,
        /// Minimum accepted ratio in dB.
        min_ratio_db: f64,
    },
    /// Correlation peak sat on the search boundary.
    PeakAtSearchBoundary {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Signed peak lag in samples.
        lag_samples: f64,
    },
    /// Required correlation FFT length exceeded the crate bound.
    CorrelationBufferTooLarge {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Required linear lag count.
        needed: usize,
        /// Maximum transform length.
        max: usize,
    },
    /// FFT/deconvolution helper returned an error during correlation.
    CorrelationFftError {
        /// Channel label.
        channel: String,
        /// Repeat index.
        repeat: usize,
        /// Underlying error description.
        detail: String,
    },
    /// Repeated measurements spread beyond tolerance.
    InconsistentRepeats {
        /// Channel label.
        channel: String,
        /// Measured max-min spread in ms.
        spread_ms: f64,
        /// Configured tolerance in ms.
        tolerance_ms: f64,
    },
    /// Measured repeat spread exceeded the declared sequential drift bound.
    SequentialDriftExceeded {
        /// Channel label.
        channel: String,
        /// Measured max-min spread in ms.
        measured_spread_ms: f64,
        /// Declared drift bound in ms.
        bound_ms: f64,
    },
    /// Internal invariant failed; no proposal fabricated.
    InternalInvariant {
        /// Invariant name.
        field: &'static str,
    },
}

impl fmt::Display for AutoTaRefusalReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoChannels => write!(f, "no channels supplied"),
            Self::EmptyChannelLabel { index } => {
                write!(f, "channel[{index}] label must not be empty")
            }
            Self::DuplicateChannel { channel } => write!(f, "duplicate channel {channel}"),
            Self::MissingReferenceChannel { channel } => {
                write!(f, "reference channel {channel} is not a supplied channel")
            }
            Self::NoRepeats { channel } => write!(f, "channel {channel} has no repeats"),
            Self::RepeatCountMismatch {
                channel,
                expected,
                actual,
            } => write!(
                f,
                "channel {channel} has {actual} repeats; reference has {expected}"
            ),
            Self::TooManyChannels { count, max } => {
                write!(f, "{count} channels exceed maximum {max}")
            }
            Self::TooManyRepeats {
                channel,
                count,
                max,
            } => {
                write!(
                    f,
                    "channel {channel} has {count} repeats exceeding maximum {max}"
                )
            }
            Self::InvalidSampleRate {
                channel,
                repeat,
                value,
            } => match (channel, repeat) {
                (Some(channel), Some(repeat)) => {
                    write!(
                        f,
                        "{channel} repeat[{repeat}] invalid sample rate {value} Hz"
                    )
                }
                _ => write!(f, "invalid common sample rate {value} Hz"),
            },
            Self::SampleRateMismatch {
                channel,
                repeat,
                expected_hz,
                actual_hz,
            } => write!(
                f,
                "{channel} repeat[{repeat}] sample rate {actual_hz} Hz differs from common {expected_hz} Hz"
            ),
            Self::SampleRateMismatchFlagged => {
                write!(f, "validation flags report a sample-rate mismatch")
            }
            Self::EmptyTrace { channel, repeat } => {
                write!(f, "{channel} repeat[{repeat}] trace is empty")
            }
            Self::TraceTooShort {
                channel,
                repeat,
                len,
                min,
            } => write!(
                f,
                "{channel} repeat[{repeat}] trace length {len} is below minimum {min}"
            ),
            Self::TraceTooLarge {
                channel,
                repeat,
                len,
                max,
            } => write!(
                f,
                "{channel} repeat[{repeat}] trace length {len} exceeds maximum {max}"
            ),
            Self::NonFiniteSample {
                channel,
                repeat,
                field,
                index,
            } => write!(
                f,
                "{channel} repeat[{repeat}] {field}[{index}] must be finite"
            ),
            Self::BlockLengthMismatch {
                channel,
                repeat,
                input_len,
                output_len,
            } => write!(
                f,
                "{channel} repeat[{repeat}] measurement block length mismatch: input {input_len} vs output {output_len}"
            ),
            Self::MeasurementBlockError {
                channel,
                repeat,
                detail,
            } => write!(
                f,
                "{channel} repeat[{repeat}] measurement block conversion failed: {detail}"
            ),
            Self::LowEnergy {
                channel,
                repeat,
                field,
                rms,
                threshold,
            } => write!(
                f,
                "{channel} repeat[{repeat}] {field} RMS {rms} is too low (threshold {threshold})"
            ),
            Self::ClippingDetected => write!(f, "validation flags report clipping"),
            Self::LowSnrOrNoiseFloorFailure => {
                write!(f, "validation flags report low SNR/noise-floor failure")
            }
            Self::InvalidDeclaredSnr { channel, repeat } => {
                write!(f, "{channel} repeat[{repeat}] declared SNR must be finite")
            }
            Self::LowSnr {
                channel,
                repeat,
                snr_db,
                threshold_db,
            } => write!(
                f,
                "{channel} repeat[{repeat}] SNR {snr_db} dB is below minimum {threshold_db} dB"
            ),
            Self::SnrNotMeasurable { channel, repeat } => write!(
                f,
                "{channel} repeat[{repeat}] has no samples outside the peak exclusion window; SNR cannot be measured"
            ),
            Self::ReferenceFlaggedUnreliable => {
                write!(f, "reference channel flagged unreliable")
            }
            Self::ReferenceNotValidated => {
                write!(f, "reference channel was not explicitly validated")
            }
            Self::BluetoothLatencyUncalibrated => write!(
                f,
                "Bluetooth/wireless latency guard: loopback calibration is required"
            ),
            Self::NoCommonTimebase => {
                write!(f, "common clock/session timebase was not asserted")
            }
            Self::InvalidLoopbackCalibration { detail } => {
                write!(f, "invalid loopback calibration: {detail}")
            }
            Self::InconsistentLoopbackCalibration => write!(
                f,
                "loopback latency supplied without loopback_calibrated=true"
            ),
            Self::MissingLatencyUncertainty => {
                write!(f, "latency calibration uncertainty was not supplied")
            }
            Self::InvalidLatencyUncertainty { value } => {
                write!(f, "invalid latency uncertainty {value} ms")
            }
            Self::LatencyUncertaintyExceeded {
                uncertainty_ms,
                tolerance_ms,
            } => write!(
                f,
                "latency uncertainty {uncertainty_ms} ms exceeds tolerance {tolerance_ms} ms"
            ),
            Self::MissingSequentialDriftBound => {
                write!(f, "sequential capture requires an explicit drift bound")
            }
            Self::SequentialDriftUnmeasurable {
                repeat_count,
                min_repeats,
            } => write!(
                f,
                "sequential capture requires at least {min_repeats} repeats per channel to measure drift; got {repeat_count}"
            ),
            Self::InvalidSequentialDriftBound { value } => {
                write!(f, "invalid sequential drift bound {value} ms")
            }
            Self::SequentialDriftBoundExceedsTolerance {
                bound_ms,
                tolerance_ms,
            } => write!(
                f,
                "sequential drift bound {bound_ms} ms exceeds tolerance {tolerance_ms} ms"
            ),
            Self::InvalidConfig { field, detail } => {
                write!(f, "invalid config {field}: {detail}")
            }
            Self::NonFiniteResult { field } => {
                write!(f, "{field} overflowed finite f64")
            }
            Self::NoClearPeak {
                channel,
                repeat,
                peak_correlation,
                min_correlation,
            } => write!(
                f,
                "{channel} repeat[{repeat}] no clear peak: correlation {peak_correlation} < {min_correlation}"
            ),
            Self::AmbiguousPeak {
                channel,
                repeat,
                peak_to_sidelobe_ratio_db,
                min_ratio_db,
            } => write!(
                f,
                "{channel} repeat[{repeat}] ambiguous peak: peak-to-sidelobe {peak_to_sidelobe_ratio_db} dB < {min_ratio_db} dB"
            ),
            Self::PeakAtSearchBoundary {
                channel,
                repeat,
                lag_samples,
            } => write!(
                f,
                "{channel} repeat[{repeat}] peak at search boundary (lag {lag_samples} samples)"
            ),
            Self::CorrelationBufferTooLarge {
                channel,
                repeat,
                needed,
                max,
            } => write!(
                f,
                "{channel} repeat[{repeat}] correlation length {needed} exceeds maximum {max}"
            ),
            Self::CorrelationFftError {
                channel,
                repeat,
                detail,
            } => write!(
                f,
                "{channel} repeat[{repeat}] correlation FFT failed: {detail}"
            ),
            Self::InconsistentRepeats {
                channel,
                spread_ms,
                tolerance_ms,
            } => write!(
                f,
                "{channel} repeat spread {spread_ms} ms exceeds tolerance {tolerance_ms} ms"
            ),
            Self::SequentialDriftExceeded {
                channel,
                measured_spread_ms,
                bound_ms,
            } => write!(
                f,
                "{channel} measured repeat spread {measured_spread_ms} ms exceeds sequential drift bound {bound_ms} ms"
            ),
            Self::InternalInvariant { field } => {
                write!(f, "internal invariant failed: {field}")
            }
        }
    }
}

impl std::error::Error for AutoTaRefusalReason {}

/// Typed acoustic refusal; never carries a proposal or guessed delay.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoTaRefusal {
    /// Deterministic refusal reasons.
    pub reasons: Vec<AutoTaRefusalReason>,
    /// Always `false`.
    pub proposal_created: bool,
    /// Always `false`.
    pub hardware_write_attempted: bool,
    /// Always `false`.
    pub auto_apply: bool,
}

impl AutoTaRefusal {
    /// Policy note accompanying refusals.
    #[must_use]
    pub const fn policy_note(&self) -> &'static str {
        "No acoustic time-alignment proposal created; unreliable/invalid inputs refused with reasons, no guessed delay, no clamping; no hardware write attempted."
    }
}

impl fmt::Display for AutoTaRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "acoustic time alignment refused: ")?;
        for (index, reason) in self.reasons.iter().enumerate() {
            if index > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{reason}")?;
        }
        Ok(())
    }
}

impl std::error::Error for AutoTaRefusal {}

/// Calibration mode reflected in the proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CalibrationMode {
    /// Closed loopback path calibrated; relative differences are compensated
    /// for the common path by monitoring calibration.
    LoopbackCalibrated,
    /// Common clock/session + validated reference only; relative-only
    /// hypothesis with no absolute latency claim.
    UncalibratedRelativeOnly,
}

impl CalibrationMode {
    /// Stable machine-readable label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LoopbackCalibrated => "loopback_calibrated",
            Self::UncalibratedRelativeOnly => "uncalibrated_relative_only",
        }
    }
}

/// Warnings attached to an acoustic proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoTaWarning {
    /// Electronic delay is not the same as acoustic arrival.
    ElectronicDelayNotAcousticArrival,
    /// Crossover group delay is not separated.
    CrossoverGroupDelayNotSeparated,
    /// Isolated per-channel test signal context only; no capture code.
    IsolatedPerChannelTestSignalContext,
    /// Common timebase assumed from explicit flags.
    CommonTimebaseAssumed,
    /// Raw mapping is explicitly `INFERRED`.
    RawMappingInferred,
    /// Raw mapping is not hardware-verified.
    HardwareMappingNotVerified,
    /// Result is uncalibrated relative-only hypothesis (no loopback).
    UncalibratedRelativeOnlyHypothesis,
    /// Loopback common-path latency cancels in relative differences.
    LoopbackCommonPathLatencyCancelsInRelativeDifference,
    /// Sequential drift bound was applied.
    SequentialDriftBoundApplied,
    /// Repeated measurement spread was checked.
    RepeatedMeasurementSpreadChecked,
    /// Equivalent distance uses nominal configured speed of sound.
    EquivalentDistanceNominalSpeedAssumption,
    /// Measurement blocks were converted to impulse responses.
    MeasurementBlockDeconvolutionUsed,
    /// DCP680 model is a legacy hypothesis not live-verified for ZAC-009.
    Dcp680HypothesisNotLiveVerified,
    /// Bluetooth latency guard satisfied by loopback calibration.
    BluetoothLatencyGuardLoopbackCalibrated,
    /// Reference-channel repeat drift is not applicable/not assessed: each
    /// repeat is aligned to its own reference, so reference repeat spread is
    /// zero by construction and is reported with `drift_within_bound = false`.
    ReferenceDriftNotApplicable,
}

impl AutoTaWarning {
    /// Stable machine-readable warning label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ElectronicDelayNotAcousticArrival => "electronic_delay_not_acoustic_arrival",
            Self::CrossoverGroupDelayNotSeparated => "crossover_group_delay_not_separated",
            Self::IsolatedPerChannelTestSignalContext => {
                "isolated_per_channel_test_signal_context_only"
            }
            Self::CommonTimebaseAssumed => "common_timebase_assumed",
            Self::RawMappingInferred => "raw_mapping_inferred",
            Self::HardwareMappingNotVerified => "hardware_mapping_not_verified",
            Self::UncalibratedRelativeOnlyHypothesis => "uncalibrated_relative_only_hypothesis",
            Self::LoopbackCommonPathLatencyCancelsInRelativeDifference => {
                "loopback_common_path_latency_cancels_in_relative_difference"
            }
            Self::SequentialDriftBoundApplied => "sequential_drift_bound_applied",
            Self::RepeatedMeasurementSpreadChecked => "repeated_measurement_spread_checked",
            Self::EquivalentDistanceNominalSpeedAssumption => {
                "equivalent_distance_nominal_speed_assumption"
            }
            Self::MeasurementBlockDeconvolutionUsed => "measurement_block_deconvolution_used",
            Self::Dcp680HypothesisNotLiveVerified => "dcp680_hypothesis_not_live_verified",
            Self::BluetoothLatencyGuardLoopbackCalibrated => {
                "bluetooth_latency_guard_loopback_calibrated"
            }
            Self::ReferenceDriftNotApplicable => "reference_drift_not_applicable",
        }
    }
}

impl fmt::Display for AutoTaWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Common timebase assumption recorded on the proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct CommonTimebaseAssumption {
    /// Common sample rate in Hz.
    pub sample_rate_hz: f64,
    /// Reference channel label.
    pub reference_channel: String,
    /// Explicit common clock/session flag.
    pub common_clock_session: bool,
    /// Calibration mode.
    pub calibration_mode: CalibrationMode,
    /// Always `false`: no absolute latency is claimed.
    pub absolute_latency_claimed: bool,
    /// Explanatory note.
    pub note: &'static str,
}

/// Calibration summary recorded on the proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoTaCalibrationSummary {
    /// Calibration mode.
    pub calibration_mode: CalibrationMode,
    /// Loopback calibration flag.
    pub loopback_calibrated: bool,
    /// Known loopback/common-path latency in ms, if calibrated.
    pub loopback_latency_ms: Option<f64>,
    /// Reference validated flag.
    pub reference_validated: bool,
    /// Common clock/session flag.
    pub common_clock_session: bool,
    /// Sequential capture flag.
    pub sequential_capture: bool,
    /// Sequential drift bound in ms, if sequential.
    pub sequential_drift_bound_ms: Option<f64>,
    /// Latency uncertainty in ms (validated present).
    pub latency_uncertainty_ms: f64,
    /// Configured maximum latency uncertainty in ms.
    pub max_latency_uncertainty_ms: f64,
    /// Bluetooth path flag.
    pub bluetooth_path: bool,
    /// Common-path latency cancels in relative differences.
    pub common_path_latency_cancels_in_relative_difference: bool,
    /// Always `false`: no absolute latency claim.
    pub absolute_latency_claimed: bool,
}

/// Reference-latency diagnostics repeated on each channel row.
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceLatencyDiagnostics {
    /// Reference channel label.
    pub reference_channel: String,
    /// Calibration mode.
    pub calibration_mode: CalibrationMode,
    /// Loopback calibration flag.
    pub loopback_calibrated: bool,
    /// Loopback/common-path latency in ms, if calibrated.
    pub loopback_latency_ms: Option<f64>,
    /// Latency uncertainty in ms.
    pub latency_uncertainty_ms: f64,
    /// Configured tolerance in ms.
    pub max_latency_uncertainty_ms: f64,
    /// Common clock/session flag.
    pub common_clock_session: bool,
    /// Sequential capture flag.
    pub sequential_capture: bool,
    /// Sequential drift bound in ms, if sequential.
    pub sequential_drift_bound_ms: Option<f64>,
    /// Bluetooth path flag.
    pub bluetooth_path: bool,
    /// Bluetooth guard requires loopback calibration.
    pub bluetooth_requires_loopback_calibration: bool,
    /// Always `false`.
    pub absolute_latency_claimed: bool,
    /// Explanatory note.
    pub note: &'static str,
}

/// Per-trace diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct AcousticTraceDiagnostics {
    /// Channel label.
    pub channel: String,
    /// Repeat index.
    pub repeat_index: usize,
    /// Sample rate in Hz.
    pub sample_rate_hz: f64,
    /// Trace RMS (peak-scaled calculation).
    pub rms: f64,
    /// Trace peak absolute sample.
    pub peak_abs: f64,
    /// Estimated SNR outside the peak exclusion radius (`None` when the
    /// outside-window samples are all exactly zero and the trace has at least
    /// `2 * peak_exclusion_radius + 1` outside-window samples; such a trace is
    /// explicitly labeled by `noiseless_floor_assumed = true`. Traces with no
    /// samples or too few samples outside the exclusion window are refused as
    /// `SnrNotMeasurable`).
    pub estimated_snr_db: Option<f64>,
    /// Whether `estimated_snr_db` is `None` because every outside-window
    /// sample was exactly zero (noiseless synthetic floor assumed). Never
    /// true for a refused trace; a non-noiseless trace with a measurable floor
    /// reports `estimated_snr_db = Some(..)`.
    pub noiseless_floor_assumed: bool,
    /// Caller-declared SNR if supplied.
    pub declared_snr_db: Option<f64>,
    /// Minimum of declared/estimated SNR values present.
    pub effective_snr_db: Option<f64>,
    /// Whether the trace came from measurement-block deconvolution.
    pub from_measurement_block: bool,
}

/// Per-repeat correlation estimate and diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct AcousticRepeatEstimate {
    /// Repeat index.
    pub repeat_index: usize,
    /// Fractional peak lag in samples; positive means the channel arrives
    /// earlier than the reference (electronic delay to align).
    pub lag_samples: f64,
    /// Derived delay in ms (`lag_samples / sample_rate_hz * 1000`).
    pub delay_ms: f64,
    /// Normalized correlation peak magnitude (fractional refinement).
    pub peak_correlation_abs: f64,
    /// Signed normalized correlation peak.
    pub peak_correlation_signed: f64,
    /// Peak-to-sidelobe (secondary/primary amplitude) ratio in dB derived
    /// from the extracted coherent arrivals: `-20 log10(sqrt(sum a_j^2) /
    /// |a_primary|)` over the fitted secondary taps plus residual coherent
    /// energy. For refusals the reported value is the honest fitted point
    /// PSLR when it is below threshold, otherwise clamped below
    /// `min_peak_to_sidelobe_ratio_db` (conservative joint-covariance bounds
    /// drive refusal but never report an above-gate value). For single-arrival
    /// fits this is the noise/model-residual-limited PSLR (or the legacy
    /// deterministic diagnostic on clean noiseless single arrivals).
    pub peak_to_sidelobe_ratio_db: Option<f64>,
    /// Magnitude of the largest secondary arrival in normalized trace units
    /// (`0` when none). In the coherent matched-filter fits this is the
    /// largest non-primary fitted tap coefficient magnitude (normalized
    /// reference/observation units); on the legacy clean noiseless
    /// single-arrival diagnostic branch it is the worst non-primary
    /// cross-correlation local peak/isolated plateau magnitude.
    pub second_peak_correlation_abs: f64,
    /// Lag of the largest secondary fitted arrival in samples (legacy
    /// diagnostic local-peak lag on clean noiseless single arrivals).
    pub second_peak_lag_samples: Option<f64>,
    /// Separation between fractional peak and second peak in samples.
    pub second_peak_separation_samples: Option<f64>,
    /// Whether the integer peak sat on the search boundary.
    pub peak_at_search_boundary: bool,
    /// Reference trace estimated SNR.
    pub reference_estimated_snr_db: Option<f64>,
    /// Channel trace estimated SNR.
    pub channel_estimated_snr_db: Option<f64>,
    /// Reference trace declared SNR.
    pub reference_declared_snr_db: Option<f64>,
    /// Channel trace declared SNR.
    pub channel_declared_snr_db: Option<f64>,
    /// Reference trace effective SNR.
    pub reference_effective_snr_db: Option<f64>,
    /// Channel trace effective SNR.
    pub channel_effective_snr_db: Option<f64>,
    /// Reference trace RMS.
    pub reference_rms: f64,
    /// Channel trace RMS.
    pub channel_rms: f64,
    /// Reference trace peak absolute sample.
    pub reference_peak_abs: f64,
    /// Channel trace peak absolute sample.
    pub channel_peak_abs: f64,
    /// Reference trace came from measurement blocks.
    pub reference_from_measurement_block: bool,
    /// Channel trace came from measurement blocks.
    pub channel_from_measurement_block: bool,
}

/// Aggregate confidence/quality metrics for a channel across repeats.
#[derive(Debug, Clone, PartialEq)]
pub struct AcousticConfidenceMetrics {
    /// Number of repeats.
    pub repeat_count: usize,
    /// Arithmetic mean of per-repeat delay estimates in ms.
    pub mean_delay_ms: f64,
    /// Minimum per-repeat delay in ms.
    pub min_repeat_delay_ms: f64,
    /// Maximum per-repeat delay in ms.
    pub max_repeat_delay_ms: f64,
    /// Max-min spread in ms.
    pub repeat_spread_ms: f64,
    /// Population standard deviation of per-repeat delays in ms.
    pub repeat_std_dev_ms: f64,
    /// Minimum normalized peak correlation magnitude across repeats.
    pub min_peak_correlation_abs: f64,
    /// Maximum normalized peak correlation magnitude across repeats.
    pub max_peak_correlation_abs: f64,
    /// Mean normalized peak correlation magnitude across repeats.
    pub mean_peak_correlation_abs: f64,
    /// Worst (minimum) peak-to-sidelobe ratio across repeats that had one.
    pub worst_peak_to_sidelobe_ratio_db: Option<f64>,
    /// Mean peak-to-sidelobe ratio across repeats that had one.
    pub mean_peak_to_sidelobe_ratio_db: Option<f64>,
    /// Minimum effective reference trace SNR across repeats.
    pub min_reference_effective_snr_db: Option<f64>,
    /// Minimum effective channel trace SNR across repeats.
    pub min_channel_effective_snr_db: Option<f64>,
    /// Quality label (relative, uncalibrated).
    pub quality_label: &'static str,
    /// Per-repeat estimates.
    pub repeats: Vec<AcousticRepeatEstimate>,
}

/// Ambiguity diagnostics for a channel.
#[derive(Debug, Clone, PartialEq)]
pub struct AmbiguityDiagnostics {
    /// Minimum normalized peak correlation across repeats.
    pub min_peak_correlation_abs: f64,
    /// Configured minimum peak correlation.
    pub min_required_peak_correlation: f64,
    /// Worst non-primary peak/plateau ratio across repeats (if any).
    pub worst_peak_to_sidelobe_ratio_db: Option<f64>,
    /// Configured minimum ratio in dB.
    pub min_required_peak_to_sidelobe_ratio_db: f64,
    /// Derived from per-repeat unimodality/ratio and peak-correlation gates;
    /// returned proposals only include channels where all gates passed.
    pub conclusive: bool,
}

/// Drift/repeat-spread diagnostics for a channel.
#[derive(Debug, Clone, PartialEq)]
pub struct DriftDiagnostics {
    /// Sequential capture flag.
    pub sequential_capture: bool,
    /// Declared sequential drift bound in ms.
    pub sequential_drift_bound_ms: Option<f64>,
    /// Measured max-min spread in ms. For the reference row this is `0.0` by
    /// construction (not a measured spread: each repeat is aligned to its own
    /// reference); when `repeat_count >= 2` the reference row sets
    /// `drift_within_bound = false` and the proposal emits the
    /// `reference_drift_not_applicable` warning instead of claiming a bound
    /// was satisfied.
    pub measured_repeat_spread_ms: f64,
    /// Configured max repeat spread in ms.
    pub max_repeat_spread_ms: f64,
    /// Whether spread is within the declared bound/config. `false` on the
    /// reference row of a repeated capture because reference drift is not
    /// applicable/not assessed, not because a measured drift failed.
    pub drift_within_bound: bool,
}

/// Per-channel acoustic proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoTaChannelProposal {
    /// Channel label.
    pub channel: String,
    /// Whether this row is the reference channel.
    pub is_reference: bool,
    /// Repeat count for this channel.
    pub repeat_count: usize,
    /// Estimated relative delay in ms (mean across repeats; electronic delay
    /// to add to this channel to align with reference; 0 for reference).
    pub estimated_relative_delay_ms: f64,
    /// Proposed electronic delay in ms (same value as estimated relative
    /// delay; local proposal only).
    pub proposed_electronic_delay_ms: f64,
    /// Physical acoustic arrival offset vs reference in ms
    /// (`-estimated_relative_delay_ms`).
    pub acoustic_arrival_offset_vs_reference_ms: f64,
    /// Optional equivalent propagation distance in metres at configured
    /// nominal speed of sound.
    pub equivalent_distance_m: Option<f64>,
    /// Always `false`: crossover group delay is not separated in this model.
    pub crossover_group_delay_separated: bool,
    /// Confidence/quality metrics (`None` for the reference row).
    pub confidence: Option<AcousticConfidenceMetrics>,
    /// Ambiguity diagnostics (`None` for the reference row).
    pub ambiguity_diagnostics: Option<AmbiguityDiagnostics>,
    /// Drift/repeat-spread diagnostics.
    pub drift_diagnostics: DriftDiagnostics,
    /// Reference-latency diagnostics.
    pub reference_latency: ReferenceLatencyDiagnostics,
    /// Per-repeat trace diagnostics for this channel.
    pub trace_diagnostics: Vec<AcousticTraceDiagnostics>,
    /// Core provisional 48 kHz mapping comparison (`INFERRED`).
    pub core_48k_raw: RawDelayMapping,
    /// DCP680 formatter hypothesis comparison (`INFERRED`).
    pub dcp680_raw: RawDelayMapping,
    /// Mapping comparison for the configured encoding model.
    pub selected_raw: RawDelayMapping,
    /// Whether the selected mapping passes the raw policy gate for review
    /// (still requires user review and hardware gate).
    pub apply_policy_valid: bool,
}

/// Acoustic Auto TA proposal; local relative-arrival hypothesis only.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoTaProposal {
    /// Schema/version tag.
    pub proposal_version: &'static str,
    /// Classification label.
    pub classification: &'static str,
    /// Human-readable label.
    pub label: &'static str,
    /// Policy note.
    pub policy_note: &'static str,
    /// Fixed proposal-only safety flags.
    pub flags: TaProposalFlags,
    /// Model label.
    pub model_label: &'static str,
    /// Hypothesis label.
    pub hypothesis_label: &'static str,
    /// Measurement context note.
    pub measurement_context_note: &'static str,
    /// Algorithm description note.
    pub algorithm_note: &'static str,
    /// Interpolation description note.
    pub interpolation_note: &'static str,
    /// Common sample rate in Hz.
    pub sample_rate_hz: f64,
    /// Reference channel label.
    pub reference_channel: String,
    /// Common timebase assumption.
    pub common_timebase_assumption: CommonTimebaseAssumption,
    /// Calibration summary.
    pub calibration: AutoTaCalibrationSummary,
    /// Reference latency diagnostics.
    pub reference_latency: ReferenceLatencyDiagnostics,
    /// Configuration used (echoed for reproducibility).
    pub config: AutoTaConfig,
    /// Selected raw encoding model.
    pub encoding_model: TimeEncodingModel,
    /// Selected model label.
    pub encoding_model_label: &'static str,
    /// Runtime-verified raw policy set.
    pub verified_raw_values: [u16; 4],
    /// Raw policy note.
    pub raw_policy_note: &'static str,
    /// Semantic separation note.
    pub semantics_note: &'static str,
    /// Equivalent distance assumption note.
    pub equivalent_distance_note: &'static str,
    /// Per-channel rows in input order.
    pub channels: Vec<AutoTaChannelProposal>,
    /// True only when every channel passes the raw policy precheck.
    pub all_channels_apply_policy_valid: bool,
    /// Deterministic warnings.
    pub warnings: Vec<AutoTaWarning>,
}

impl AutoTaProposal {
    /// Look up a channel row by label.
    #[must_use]
    pub fn channel(&self, label: &str) -> Option<&AutoTaChannelProposal> {
        self.channels.iter().find(|row| row.channel == label)
    }
}

/// Acoustic estimator result.
#[derive(Debug, Clone, PartialEq)]
pub enum AutoTaResult {
    /// Valid proposal for review.
    Proposal(Box<AutoTaProposal>),
    /// Typed refusal; no proposal/guessed delay produced.
    Refused(AutoTaRefusal),
}

impl AutoTaResult {
    /// Borrow the proposal when present.
    #[must_use]
    pub fn proposal(&self) -> Option<&AutoTaProposal> {
        match self {
            Self::Proposal(proposal) => Some(proposal),
            Self::Refused(_) => None,
        }
    }

    /// Borrow the refusal when present.
    #[must_use]
    pub fn refusal(&self) -> Option<&AutoTaRefusal> {
        match self {
            Self::Refused(refusal) => Some(refusal),
            Self::Proposal(_) => None,
        }
    }
}

/// Compute peak absolute and RMS of a finite non-empty trace using peak-scaled
/// arithmetic to avoid overflow. Returns `None` for empty or non-finite input.
#[must_use]
pub fn trace_max_abs_and_rms(samples: &[f64]) -> Option<(f64, f64)> {
    if samples.is_empty() {
        return None;
    }
    let mut peak = 0.0_f64;
    for &sample in samples {
        if !sample.is_finite() {
            return None;
        }
        let magnitude = sample.abs();
        if magnitude > peak {
            peak = magnitude;
        }
    }
    if peak == 0.0 {
        return Some((0.0, 0.0));
    }
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        let scaled = sample / peak;
        sum_sq += scaled * scaled;
    }
    let rms = peak * (sum_sq / (samples.len() as f64)).sqrt();
    rms.is_finite().then_some((peak, rms))
}

enum TraceSnrEstimate {
    /// Finite SNR estimate in dB.
    Measured(f64),
    /// Samples exist outside the peak window and are all exactly zero
    /// (noiseless synthetic trace): there is no noise floor above zero.
    /// Carries the number of outside-window samples available for the floor.
    NoNoiseEnergy { outside_samples: usize },
    /// Every sample lies inside the peak exclusion window, so no noise floor
    /// can be estimated; callers must refuse rather than silently skip gating.
    NoSamplesOutsideExclusion,
}

fn estimate_trace_snr(samples: &[f64], peak_abs: f64, exclusion_radius: usize) -> TraceSnrEstimate {
    if peak_abs <= 0.0 {
        return TraceSnrEstimate::NoNoiseEnergy { outside_samples: 0 };
    }
    let mut peak_index = 0usize;
    let mut best = 0.0_f64;
    for (index, &sample) in samples.iter().enumerate() {
        let magnitude = sample.abs();
        if magnitude > best {
            best = magnitude;
            peak_index = index;
        }
    }
    let mut sum_sq = 0.0_f64;
    let mut count = 0usize;
    for (index, &sample) in samples.iter().enumerate() {
        if index.abs_diff(peak_index) <= exclusion_radius {
            continue;
        }
        let scaled = sample / peak_abs;
        sum_sq += scaled * scaled;
        count += 1;
    }
    if count == 0 {
        return TraceSnrEstimate::NoSamplesOutsideExclusion;
    }
    if sum_sq == 0.0 {
        return TraceSnrEstimate::NoNoiseEnergy {
            outside_samples: count,
        };
    }
    let noise_rms = (sum_sq / (count as f64)).sqrt();
    if noise_rms <= 0.0 || !noise_rms.is_finite() {
        return TraceSnrEstimate::NoNoiseEnergy {
            outside_samples: count,
        };
    }
    let snr = -20.0 * noise_rms.log10();
    if snr.is_finite() {
        TraceSnrEstimate::Measured(snr)
    } else {
        TraceSnrEstimate::NoNoiseEnergy {
            outside_samples: count,
        }
    }
}

#[derive(Debug, Clone)]
struct PreparedTrace {
    normalized: Vec<f64>,
    rms: f64,
    peak_abs: f64,
    estimated_snr_db: Option<f64>,
    noiseless_floor_assumed: bool,
    effective_snr_db: Option<f64>,
    declared_snr_db: Option<f64>,
    from_measurement_block: bool,
    /// Estimated noise energy fraction `[0, 0.95]` of the unit-norm normalized
    /// trace (from the outside-window noise floor estimate).
    noise_energy_fraction: f64,
    /// Deconvolved impulse-response trace for measurement blocks (kept as a
    /// fallback when raw measured outputs cannot be paired directly). `None`
    /// for directly supplied impulse responses.
    deconvolved_normalized: Option<Vec<f64>>,
    /// Raw test-input block for measurement blocks, used to verify that both
    /// channels share the same repeatable test signal before analyzing raw
    /// measured outputs directly.
    measurement_test_input: Option<Vec<f64>>,
}

fn min_present(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn validate_config(config: &AutoTaConfig) -> Vec<AutoTaRefusalReason> {
    let mut reasons = Vec::new();
    let mut check_zero = |field: &'static str, value: f64| {
        if !value.is_finite() || value < 0.0 {
            reasons.push(AutoTaRefusalReason::InvalidConfig {
                field,
                detail: "must be finite and >= 0",
            });
        }
    };
    check_zero("min_rms", config.min_rms);
    check_zero("max_repeat_spread_ms", config.max_repeat_spread_ms);
    check_zero("max_sequential_drift_ms", config.max_sequential_drift_ms);
    check_zero(
        "max_latency_uncertainty_ms",
        config.max_latency_uncertainty_ms,
    );
    if !config.min_snr_db.is_finite() {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "min_snr_db",
            detail: "must be finite",
        });
    }
    if !config.min_peak_correlation.is_finite()
        || !(0.0..=1.0).contains(&config.min_peak_correlation)
    {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "min_peak_correlation",
            detail: "must be finite in 0..=1",
        });
    }
    if !config.min_peak_to_sidelobe_ratio_db.is_finite()
        || config.min_peak_to_sidelobe_ratio_db < 0.0
    {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "min_peak_to_sidelobe_ratio_db",
            detail: "must be finite and >= 0",
        });
    }
    if config.peak_exclusion_radius_samples == 0 {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "peak_exclusion_radius_samples",
            detail: "must be >= 1",
        });
    }
    if config.min_samples_per_trace < 4 {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "min_samples_per_trace",
            detail: "must be >= 4",
        });
    }
    if config.max_samples_per_trace < config.min_samples_per_trace {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "max_samples_per_trace",
            detail: "must be >= min_samples_per_trace",
        });
    }
    if config.max_samples_per_trace > MAX_FFT_LENGTH {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "max_samples_per_trace",
            detail: "must not exceed MAX_FFT_LENGTH",
        });
    }
    if config.max_channels == 0 {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "max_channels",
            detail: "must be >= 1",
        });
    }
    if config.max_repeats == 0 {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "max_repeats",
            detail: "must be >= 1",
        });
    }
    if let Some(max_lag) = config.max_lag_samples {
        if max_lag == 0 {
            reasons.push(AutoTaRefusalReason::InvalidConfig {
                field: "max_lag_samples",
                detail: "must be >= 1 when set",
            });
        }
    }
    if !(4..=64).contains(&config.interpolation_half_width_samples) {
        reasons.push(AutoTaRefusalReason::InvalidConfig {
            field: "interpolation_half_width_samples",
            detail: "must be in 4..=64",
        });
    }
    if let Some(speed) = config.distance_speed_of_sound_mps {
        if !speed.is_finite() || speed <= 0.0 {
            reasons.push(AutoTaRefusalReason::InvalidConfig {
                field: "distance_speed_of_sound_mps",
                detail: "must be finite and > 0 when set",
            });
        }
    }
    reasons
}

fn validate_calibration(
    calibration: &AcousticCalibration,
    flags: &AcousticValidationFlags,
    config: &AutoTaConfig,
) -> Vec<AutoTaRefusalReason> {
    let mut reasons = Vec::new();
    if flags.clipping_detected {
        reasons.push(AutoTaRefusalReason::ClippingDetected);
    }
    if flags.low_snr_or_noise_floor_failure {
        reasons.push(AutoTaRefusalReason::LowSnrOrNoiseFloorFailure);
    }
    if flags.reference_unreliable {
        reasons.push(AutoTaRefusalReason::ReferenceFlaggedUnreliable);
    }
    if flags.sample_rate_mismatch_flagged {
        reasons.push(AutoTaRefusalReason::SampleRateMismatchFlagged);
    }
    if !calibration.reference_validated {
        reasons.push(AutoTaRefusalReason::ReferenceNotValidated);
    }
    if !calibration.common_clock_session {
        reasons.push(AutoTaRefusalReason::NoCommonTimebase);
    }
    if calibration.bluetooth_path && !calibration.loopback_calibrated {
        reasons.push(AutoTaRefusalReason::BluetoothLatencyUncalibrated);
    }
    match (
        calibration.loopback_calibrated,
        calibration.loopback_latency_ms,
    ) {
        (true, None) => reasons.push(AutoTaRefusalReason::InvalidLoopbackCalibration {
            detail: "loopback_calibrated requires loopback_latency_ms",
        }),
        (true, Some(value)) if !value.is_finite() || value < 0.0 => {
            reasons.push(AutoTaRefusalReason::InvalidLoopbackCalibration {
                detail: "loopback_latency_ms must be finite and >= 0",
            });
        }
        (false, Some(_)) => {
            reasons.push(AutoTaRefusalReason::InconsistentLoopbackCalibration);
        }
        _ => {}
    }
    match calibration.latency_uncertainty_ms {
        None => reasons.push(AutoTaRefusalReason::MissingLatencyUncertainty),
        Some(value) if !value.is_finite() || value < 0.0 => {
            reasons.push(AutoTaRefusalReason::InvalidLatencyUncertainty { value });
        }
        Some(value) if value > config.max_latency_uncertainty_ms => {
            reasons.push(AutoTaRefusalReason::LatencyUncertaintyExceeded {
                uncertainty_ms: value,
                tolerance_ms: config.max_latency_uncertainty_ms,
            });
        }
        _ => {}
    }
    if calibration.sequential_capture {
        match calibration.sequential_drift_bound_ms {
            None => reasons.push(AutoTaRefusalReason::MissingSequentialDriftBound),
            Some(value) if !value.is_finite() || value < 0.0 => {
                reasons.push(AutoTaRefusalReason::InvalidSequentialDriftBound { value });
            }
            Some(value) if value > config.max_sequential_drift_ms => {
                reasons.push(AutoTaRefusalReason::SequentialDriftBoundExceedsTolerance {
                    bound_ms: value,
                    tolerance_ms: config.max_sequential_drift_ms,
                });
            }
            _ => {}
        }
    } else if let Some(value) = calibration.sequential_drift_bound_ms {
        if !value.is_finite() || value < 0.0 {
            reasons.push(AutoTaRefusalReason::InvalidSequentialDriftBound { value });
        }
    }
    reasons
}

fn validate_structure(
    input: &AutoTaInput,
    config: &AutoTaConfig,
) -> Result<(usize, usize), Vec<AutoTaRefusalReason>> {
    if input.channels.is_empty() {
        return Err(vec![AutoTaRefusalReason::NoChannels]);
    }
    if input.channels.len() > config.max_channels {
        return Err(vec![AutoTaRefusalReason::TooManyChannels {
            count: input.channels.len(),
            max: config.max_channels,
        }]);
    }
    let mut reasons = Vec::new();
    let mut seen: Vec<&str> = Vec::with_capacity(input.channels.len());
    for (index, channel) in input.channels.iter().enumerate() {
        if channel.channel.trim().is_empty() {
            reasons.push(AutoTaRefusalReason::EmptyChannelLabel { index });
        } else if seen.iter().any(|label| *label == channel.channel) {
            reasons.push(AutoTaRefusalReason::DuplicateChannel {
                channel: channel.channel.clone(),
            });
        } else {
            seen.push(channel.channel.as_str());
        }
        match channel.repeats.len() {
            0 => reasons.push(AutoTaRefusalReason::NoRepeats {
                channel: channel.channel.clone(),
            }),
            count if count > config.max_repeats => {
                reasons.push(AutoTaRefusalReason::TooManyRepeats {
                    channel: channel.channel.clone(),
                    count,
                    max: config.max_repeats,
                });
            }
            _ => {}
        }
    }
    let Some(reference_index) = input
        .channels
        .iter()
        .position(|channel| channel.channel == input.reference_channel)
    else {
        reasons.push(AutoTaRefusalReason::MissingReferenceChannel {
            channel: input.reference_channel.clone(),
        });
        return Err(reasons);
    };
    let expected = input.channels[reference_index].repeats.len();
    if expected > 0 {
        for (index, channel) in input.channels.iter().enumerate() {
            if index == reference_index {
                continue;
            }
            let actual = channel.repeats.len();
            if actual > 0 && actual != expected && actual <= config.max_repeats {
                reasons.push(AutoTaRefusalReason::RepeatCountMismatch {
                    channel: channel.channel.clone(),
                    expected,
                    actual,
                });
            }
        }
    }
    if input.calibration.sequential_capture && expected < 2 {
        reasons.push(AutoTaRefusalReason::SequentialDriftUnmeasurable {
            repeat_count: expected,
            min_repeats: 2,
        });
    }
    if reasons.is_empty() {
        Ok((reference_index, expected))
    } else {
        Err(reasons)
    }
}

fn rates_match(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

fn first_non_finite(samples: &[f64]) -> Option<usize> {
    samples.iter().position(|sample| !sample.is_finite())
}

#[allow(clippy::too_many_arguments)]
fn prepare_trace(
    channel: &str,
    repeat_index: usize,
    repeat: &AcousticRepeat,
    common_rate_hz: f64,
    config: &AutoTaConfig,
    reasons: &mut Vec<AutoTaRefusalReason>,
) -> Option<PreparedTrace> {
    let rate_hz = repeat.sample_rate_hz;
    if !rate_hz.is_finite() || rate_hz <= 0.0 {
        reasons.push(AutoTaRefusalReason::InvalidSampleRate {
            channel: Some(channel.to_owned()),
            repeat: Some(repeat_index),
            value: rate_hz,
        });
        return None;
    }
    if !rates_match(rate_hz, common_rate_hz) {
        reasons.push(AutoTaRefusalReason::SampleRateMismatch {
            channel: channel.to_owned(),
            repeat: repeat_index,
            expected_hz: common_rate_hz,
            actual_hz: rate_hz,
        });
        return None;
    }
    if let Some(declared) = repeat.declared_snr_db {
        if !declared.is_finite() {
            reasons.push(AutoTaRefusalReason::InvalidDeclaredSnr {
                channel: channel.to_owned(),
                repeat: repeat_index,
            });
            return None;
        }
    }

    let (ir, from_measurement_block, raw_measurement) = match &repeat.signal {
        AcousticSignal::ImpulseResponse(samples) => {
            if samples.is_empty() {
                reasons.push(AutoTaRefusalReason::EmptyTrace {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                });
                return None;
            }
            if samples.len() < config.min_samples_per_trace {
                reasons.push(AutoTaRefusalReason::TraceTooShort {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    len: samples.len(),
                    min: config.min_samples_per_trace,
                });
                return None;
            }
            if samples.len() > config.max_samples_per_trace {
                reasons.push(AutoTaRefusalReason::TraceTooLarge {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    len: samples.len(),
                    max: config.max_samples_per_trace,
                });
                return None;
            }
            if let Some(index) = first_non_finite(samples) {
                reasons.push(AutoTaRefusalReason::NonFiniteSample {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    field: "impulse_response",
                    index,
                });
                return None;
            }
            (samples.clone(), false, None)
        }
        AcousticSignal::MeasurementBlock {
            test_input,
            measured_output,
        } => {
            if test_input.is_empty() && measured_output.is_empty() {
                reasons.push(AutoTaRefusalReason::EmptyTrace {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                });
                return None;
            }
            if test_input.len() != measured_output.len() {
                reasons.push(AutoTaRefusalReason::BlockLengthMismatch {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    input_len: test_input.len(),
                    output_len: measured_output.len(),
                });
                return None;
            }
            let len = test_input.len();
            if len < config.min_samples_per_trace {
                reasons.push(AutoTaRefusalReason::TraceTooShort {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    len,
                    min: config.min_samples_per_trace,
                });
                return None;
            }
            if len > config.max_samples_per_trace {
                reasons.push(AutoTaRefusalReason::TraceTooLarge {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    len,
                    max: config.max_samples_per_trace,
                });
                return None;
            }
            if let Some(index) = first_non_finite(test_input) {
                reasons.push(AutoTaRefusalReason::NonFiniteSample {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    field: "measurement_test_input",
                    index,
                });
                return None;
            }
            if let Some(index) = first_non_finite(measured_output) {
                reasons.push(AutoTaRefusalReason::NonFiniteSample {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    field: "measurement_measured_output",
                    index,
                });
                return None;
            }
            for (field, samples) in [
                ("measurement_test_input", test_input.as_slice()),
                ("measurement_measured_output", measured_output.as_slice()),
            ] {
                let Some((peak, rms)) = trace_max_abs_and_rms(samples) else {
                    reasons.push(AutoTaRefusalReason::NonFiniteResult { field });
                    return None;
                };
                if peak == 0.0 || rms < config.min_rms {
                    reasons.push(AutoTaRefusalReason::LowEnergy {
                        channel: channel.to_owned(),
                        repeat: repeat_index,
                        field,
                        rms,
                        threshold: config.min_rms,
                    });
                    return None;
                }
            }
            let transfer_config = TransferConfig::default();
            let response = match estimate_transfer_response(
                test_input,
                rate_hz,
                measured_output,
                rate_hz,
                &transfer_config,
            ) {
                Ok(response) => response,
                Err(error) => {
                    reasons.push(AutoTaRefusalReason::MeasurementBlockError {
                        channel: channel.to_owned(),
                        repeat: repeat_index,
                        detail: error.to_string(),
                    });
                    return None;
                }
            };
            if response.impulse_response.is_empty() {
                reasons.push(AutoTaRefusalReason::EmptyTrace {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                });
                return None;
            }
            // The regularized deconvolution returns a circular IFFT longer
            // than the observed block. Trailing circular pre-ring/wrap samples
            // beyond the observed input length are not a causal impulse
            // response; condition them out before residual/gating analysis.
            let mut impulse_response = response.impulse_response;
            if impulse_response.len() > len {
                impulse_response.truncate(len);
            }
            (
                impulse_response,
                true,
                Some((test_input.clone(), measured_output.clone())),
            )
        }
    };

    let Some((peak_abs, rms)) = trace_max_abs_and_rms(&ir) else {
        reasons.push(AutoTaRefusalReason::NonFiniteResult {
            field: "trace_energy",
        });
        return None;
    };
    if peak_abs == 0.0 || rms < config.min_rms || !rms.is_finite() {
        reasons.push(AutoTaRefusalReason::LowEnergy {
            channel: channel.to_owned(),
            repeat: repeat_index,
            field: if from_measurement_block {
                "deconvolved_impulse_response"
            } else {
                "impulse_response"
            },
            rms,
            threshold: config.min_rms,
        });
        return None;
    }

    let mut noiseless_floor_assumed = false;
    let estimated_snr_db =
        match estimate_trace_snr(&ir, peak_abs, config.peak_exclusion_radius_samples) {
            TraceSnrEstimate::Measured(value) => Some(value),
            TraceSnrEstimate::NoNoiseEnergy { outside_samples } => {
                // A noiseless zero floor is only trusted when at least as many
                // outside-window samples as the peak-window width are present
                // (`2 * peak_exclusion_radius_samples + 1`, default 9). Short
                // traces with too few/zero noise-floor samples are refused
                // conservatively rather than silently skipping SNR gating.
                let min_outside = config
                    .peak_exclusion_radius_samples
                    .saturating_mul(2)
                    .saturating_add(1);
                if outside_samples < min_outside {
                    reasons.push(AutoTaRefusalReason::SnrNotMeasurable {
                        channel: channel.to_owned(),
                        repeat: repeat_index,
                    });
                    return None;
                }
                // Accepted noiseless synthetic trace: label explicitly.
                noiseless_floor_assumed = true;
                None
            }
            TraceSnrEstimate::NoSamplesOutsideExclusion => {
                reasons.push(AutoTaRefusalReason::SnrNotMeasurable {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                });
                return None;
            }
        };
    let declared_snr_db = repeat.declared_snr_db;
    let effective_snr_db = min_present(declared_snr_db, estimated_snr_db);
    if let Some(snr_db) = effective_snr_db {
        if snr_db < config.min_snr_db {
            reasons.push(AutoTaRefusalReason::LowSnr {
                channel: channel.to_owned(),
                repeat: repeat_index,
                snr_db,
                threshold_db: config.min_snr_db,
            });
            return None;
        }
    }

    // The residual noise model applies only to directly supplied impulse
    // responses. Deconvolved measurement-block impulse responses contain
    // structured regularization/circular-wrap artifacts (not white additive
    // noise), so the outside-window trace energy is not treated as a white
    // noise floor by the least-squares residual model (the existing SNR gate
    // still uses it).
    let noise_rel_peak = if from_measurement_block {
        0.0
    } else {
        match estimated_snr_db {
            Some(snr_db) if snr_db.is_finite() => 10.0_f64.powf(-snr_db / 20.0),
            _ => 0.0,
        }
    };
    let mut sum_sq = 0.0_f64;
    for &sample in &ir {
        let scaled = sample / peak_abs;
        sum_sq += scaled * scaled;
    }
    let noise_energy_fraction = if sum_sq > 0.0 && noise_rel_peak > 0.0 {
        let fraction = (ir.len() as f64) * noise_rel_peak * noise_rel_peak / sum_sq;
        if fraction.is_finite() {
            fraction.clamp(0.0, 0.95)
        } else {
            0.0
        }
    } else {
        0.0
    };
    let norm = sum_sq.sqrt();
    if !norm.is_finite() || norm <= 0.0 {
        reasons.push(AutoTaRefusalReason::NonFiniteResult {
            field: "trace_normalization",
        });
        return None;
    }
    let deconvolved_normalized: Vec<f64> = ir
        .iter()
        .map(|&sample| (sample / peak_abs) / norm)
        .collect();
    if deconvolved_normalized
        .iter()
        .any(|value| !value.is_finite())
    {
        reasons.push(AutoTaRefusalReason::NonFiniteResult {
            field: "normalized_trace",
        });
        return None;
    }
    let (normalized, deconvolved_normalized, measurement_test_input) =
        if let Some((test_input, measured_output)) = raw_measurement {
            let Some((raw_peak, _)) = trace_max_abs_and_rms(&measured_output) else {
                reasons.push(AutoTaRefusalReason::NonFiniteResult {
                    field: "measurement_measured_output",
                });
                return None;
            };
            let mut raw_sum_sq = 0.0_f64;
            for &sample in &measured_output {
                let scaled = sample / raw_peak;
                raw_sum_sq += scaled * scaled;
            }
            let raw_norm = raw_sum_sq.sqrt();
            if raw_peak == 0.0 || !raw_norm.is_finite() || raw_norm <= 0.0 {
                reasons.push(AutoTaRefusalReason::LowEnergy {
                    channel: channel.to_owned(),
                    repeat: repeat_index,
                    field: "measurement_measured_output",
                    rms: 0.0,
                    threshold: config.min_rms,
                });
                return None;
            }
            let raw_normalized: Vec<f64> = measured_output
                .iter()
                .map(|&sample| (sample / raw_peak) / raw_norm)
                .collect();
            if raw_normalized.iter().any(|value| !value.is_finite()) {
                reasons.push(AutoTaRefusalReason::NonFiniteResult {
                    field: "normalized_measurement_output",
                });
                return None;
            }
            (
                raw_normalized,
                Some(deconvolved_normalized),
                Some(test_input),
            )
        } else {
            (deconvolved_normalized, None, None)
        };

    Some(PreparedTrace {
        normalized,
        rms,
        peak_abs,
        estimated_snr_db,
        noiseless_floor_assumed,
        effective_snr_db,
        declared_snr_db,
        from_measurement_block,
        noise_energy_fraction,
        deconvolved_normalized,
        measurement_test_input,
    })
}

fn refused(reasons: Vec<AutoTaRefusalReason>) -> AutoTaResult {
    AutoTaResult::Refused(AutoTaRefusal {
        reasons,
        proposal_created: false,
        hardware_write_attempted: false,
        auto_apply: false,
    })
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let px = PI * x;
        px.sin() / px
    }
}

fn blackman_harris_weight(x: f64) -> f64 {
    if x.abs() > 1.0 {
        return 0.0;
    }
    let a0 = 0.358_75;
    let a1 = 0.488_29;
    let a2 = 0.141_28;
    let a3 = 0.011_68;
    a0 + a1 * (PI * x).cos() + a2 * (2.0 * PI * x).cos() + a3 * (3.0 * PI * x).cos()
}

/// Band-limited interpolation of `corr` at continuous index `t` using a
/// Blackman-Harris windowed sinc kernel of `half_width` samples each side.
/// Out-of-range samples are treated as zero (the linear correlation is zero
/// outside its support).
fn interpolate_windowed_sinc(corr: &[f64], t: f64, half_width: usize) -> f64 {
    if corr.is_empty() || !t.is_finite() {
        return f64::NAN;
    }
    let center = t.floor() as isize;
    let width = half_width as isize;
    let mut sum = 0.0_f64;
    for n in (center - width)..=(center + width) {
        if n < 0 {
            continue;
        }
        let Ok(index) = usize::try_from(n) else {
            continue;
        };
        if index >= corr.len() {
            continue;
        }
        let d = t - n as f64;
        if d.abs() > half_width as f64 {
            continue;
        }
        let weight = blackman_harris_weight(d / half_width as f64);
        sum += corr[index] * sinc(d) * weight;
    }
    sum
}

fn refine_peak_delta(corr: &[f64], peak_index: usize, signed_peak: f64, half_width: usize) -> f64 {
    let sign = if signed_peak >= 0.0 { 1.0 } else { -1.0 };
    let evaluate =
        |delta: f64| sign * interpolate_windowed_sinc(corr, peak_index as f64 + delta, half_width);
    let mut best_delta = 0.0_f64;
    let mut best_value = evaluate(0.0);
    if !best_value.is_finite() {
        return f64::NAN;
    }
    for step in 0..=100 {
        let delta = -0.5 + f64::from(step) * 0.01;
        let value = evaluate(delta);
        if value.is_finite() && value > best_value {
            best_value = value;
            best_delta = delta;
        }
    }
    let mut lo = (best_delta - 0.01).max(-0.5);
    let mut hi = (best_delta + 0.01).min(0.5);
    for _ in 0..40 {
        let m1 = lo + (hi - lo) / 3.0;
        let m2 = hi - (hi - lo) / 3.0;
        let v1 = evaluate(m1);
        let v2 = evaluate(m2);
        if !v1.is_finite() || !v2.is_finite() {
            break;
        }
        if v1 < v2 {
            lo = m1;
        } else {
            hi = m2;
        }
    }
    let candidate = lo.midpoint(hi);
    let candidate_value = evaluate(candidate);
    if candidate_value.is_finite() && candidate_value >= best_value {
        candidate
    } else {
        best_delta
    }
}

/// Reference conditioning for the coherent matched-filter/OMP residual model.
///
/// Sparse noisy references are hard-thresholded only when significant samples
/// collapse to a single delta-like peak (exact temporal localization); smooth
/// noisy references keep their observed waveform and carry an errors-in-
/// variables noise fraction for signal-Gram correction; clean/dense/measurement
/// references are retained unchanged.
struct ConditionedReference {
    signal: Vec<f64>,
    delta: Option<(usize, f64)>,
    sigma_after_norm: f64,
    noise_fraction_correction: f64,
}

enum ResidualError {
    Fft(String),
    NonFinite(&'static str),
    Singular,
}

fn map_residual_error(
    error: ResidualError,
    channel: &str,
    repeat_index: usize,
) -> AutoTaRefusalReason {
    match error {
        ResidualError::Fft(detail) => AutoTaRefusalReason::CorrelationFftError {
            channel: channel.to_owned(),
            repeat: repeat_index,
            detail,
        },
        ResidualError::NonFinite(field) => AutoTaRefusalReason::NonFiniteResult { field },
        ResidualError::Singular => AutoTaRefusalReason::InternalInvariant {
            field: "residual_model_linear_system",
        },
    }
}

fn single_nonzero_sample(samples: &[f64]) -> Option<(usize, f64)> {
    let mut found: Option<(usize, f64)> = None;
    for (index, &value) in samples.iter().enumerate() {
        if value != 0.0 {
            if found.is_some() {
                return None;
            }
            found = Some((index, value));
        }
    }
    found
}

fn condition_reference_trace(
    normalized: &[f64],
    noise_energy_fraction: f64,
    skip: bool,
) -> ConditionedReference {
    let unchanged = |_kept_count: usize, sigma_after_norm: f64| {
        let delta = single_nonzero_sample(normalized);
        ConditionedReference {
            signal: normalized.to_vec(),
            delta,
            sigma_after_norm,
            noise_fraction_correction: 0.0,
        }
    };
    if skip || normalized.len() < 4 {
        return unchanged(0, 0.0);
    }
    let mut abs_values: Vec<f64> = normalized.iter().copied().map(f64::abs).collect();
    abs_values.sort_by(f64::total_cmp);
    let middle = abs_values.len() / 2;
    let median = if abs_values.len() % 2 == 0 {
        abs_values[middle - 1].midpoint(abs_values[middle])
    } else {
        abs_values[middle]
    };
    if !median.is_finite() || median <= 0.0 {
        return unchanged(0, 0.0);
    }
    let mad_sigma = median / 0.6745;
    let mut sigma = f64::INFINITY;
    if noise_energy_fraction > 0.0 {
        let existing_sigma = (noise_energy_fraction / normalized.len() as f64).sqrt();
        if existing_sigma.is_finite() && existing_sigma > 0.0 {
            sigma = sigma.min(existing_sigma);
        }
    }
    if mad_sigma.is_finite() && mad_sigma > 0.0 {
        sigma = sigma.min(mad_sigma);
    }
    if !sigma.is_finite() || sigma <= 0.0 {
        return unchanged(0, 0.0);
    }
    let threshold = REFERENCE_CONDITION_SIGMA * sigma;
    let mut hard = normalized.to_vec();
    for value in &mut hard {
        if value.abs() <= threshold {
            *value = 0.0;
        }
    }
    let kept_count = hard.iter().filter(|value| **value != 0.0).count();
    if kept_count == 0 || kept_count > (normalized.len() / 4).max(8) {
        return unchanged(0, 0.0);
    }
    if kept_count <= 1 {
        let norm_sq: f64 = hard.iter().map(|value| value * value).sum();
        let norm = norm_sq.sqrt();
        if !norm.is_finite() || norm <= 0.0 {
            return unchanged(0, 0.0);
        }
        for value in &mut hard {
            *value /= norm;
        }
        let delta = single_nonzero_sample(&hard);
        return ConditionedReference {
            signal: hard,
            delta,
            sigma_after_norm: 0.0,
            noise_fraction_correction: 0.0,
        };
    }
    // Smooth/noisy reference: keep the observed waveform and correct the
    // errors-in-variables attenuation/noise covariance statistically rather
    // than hard-truncating the pulse shape.
    let noise_fraction = noise_energy_fraction.clamp(0.0, 0.95);
    ConditionedReference {
        signal: normalized.to_vec(),
        delta: None,
        sigma_after_norm: (noise_fraction / normalized.len() as f64).sqrt(),
        noise_fraction_correction: noise_fraction,
    }
}

fn sinc_derivative(x: f64) -> f64 {
    if x.abs() < 1.0e-8 {
        return 0.0;
    }
    let px = PI * x;
    (px * px.cos() - px.sin()) / (PI * x * x)
}

/// Second derivative of `sinc(x)` (used only for the errors-in-variables
/// derivative covariance correction on dense noisy references).
fn sinc_second_derivative(x: f64) -> f64 {
    if x.abs() < 1.0e-4 {
        return -PI * PI / 3.0 + PI.powi(4) * x * x / 10.0;
    }
    let px = PI * x;
    (-PI * px.sin() - 2.0 * sinc_derivative(x)) / x
}

struct AtomModel {
    reference: Vec<f64>,
    observation_len: usize,
    delta: Option<(usize, f64)>,
    padded_len: usize,
    spectrum: Vec<Complex>,
    reference_noise_fraction: f64,
    reference_energy: f64,
}

impl AtomModel {
    fn new(
        conditioned: &ConditionedReference,
        observation_len: usize,
    ) -> Result<Self, ResidualError> {
        if observation_len == 0 || conditioned.signal.is_empty() {
            return Err(ResidualError::NonFinite("atom_model_length"));
        }
        let reference_energy: f64 = conditioned.signal.iter().map(|value| value * value).sum();
        if conditioned.delta.is_some() {
            return Ok(Self {
                reference: conditioned.signal.clone(),
                observation_len,
                delta: conditioned.delta,
                padded_len: 0,
                spectrum: Vec::new(),
                reference_noise_fraction: conditioned.noise_fraction_correction,
                reference_energy,
            });
        }
        let reference_len = conditioned.signal.len();
        let max_len = reference_len.max(observation_len).max(1);
        let desired_len = max_len.saturating_mul(8).max(64);
        let padded_len = desired_len
            .checked_next_power_of_two()
            .unwrap_or(MAX_FFT_LENGTH)
            .min(MAX_FFT_LENGTH);
        if padded_len < reference_len || padded_len < observation_len {
            return Err(ResidualError::NonFinite("atom_model_transform_length"));
        }
        let mut buffer = vec![Complex::zero(); padded_len];
        for (index, &value) in conditioned.signal.iter().enumerate() {
            buffer[index] = Complex::new(value, 0.0);
        }
        let spectrum =
            fft_radix2(&buffer).map_err(|error| ResidualError::Fft(error.to_string()))?;
        Ok(Self {
            reference: conditioned.signal.clone(),
            observation_len,
            delta: None,
            padded_len,
            spectrum,
            reference_noise_fraction: conditioned.noise_fraction_correction,
            reference_energy,
        })
    }

    fn atom(&self, delay: f64) -> Result<Vec<f64>, ResidualError> {
        if !delay.is_finite() {
            return Err(ResidualError::NonFinite("atom_delay"));
        }
        let mut atom = vec![0.0_f64; self.observation_len];
        if let Some((position, amplitude)) = self.delta {
            let center = position as f64;
            for (index, slot) in atom.iter_mut().enumerate() {
                let value = amplitude * sinc(index as f64 + delay - center);
                if !value.is_finite() {
                    return Err(ResidualError::NonFinite("atom_value"));
                }
                *slot = value;
            }
            return Ok(atom);
        }
        let two_pi_over_len = 2.0 * PI / (self.padded_len as f64);
        let mut buffer = Vec::with_capacity(self.padded_len);
        for (index, spectrum_value) in self.spectrum.iter().enumerate() {
            let signed_k = if index <= self.padded_len / 2 {
                index as isize
            } else {
                index as isize - self.padded_len as isize
            };
            let angle = two_pi_over_len * (signed_k as f64) * delay;
            let (sin_angle, cos_angle) = angle.sin_cos();
            let phase = Complex::new(cos_angle, sin_angle);
            let value = *spectrum_value * phase;
            if !value.is_finite() {
                return Err(ResidualError::NonFinite("atom_spectrum"));
            }
            buffer.push(value);
        }
        let time_domain =
            ifft_radix2(&buffer).map_err(|error| ResidualError::Fft(error.to_string()))?;
        for (slot, value) in atom.iter_mut().zip(time_domain) {
            if !value.re.is_finite() {
                return Err(ResidualError::NonFinite("atom_value"));
            }
            *slot = value.re;
        }
        Ok(atom)
    }

    fn atom_and_deriv(&self, delay: f64) -> Result<(Vec<f64>, Vec<f64>), ResidualError> {
        if !delay.is_finite() {
            return Err(ResidualError::NonFinite("atom_delay"));
        }
        let mut atom = vec![0.0_f64; self.observation_len];
        let mut deriv = vec![0.0_f64; self.observation_len];
        if let Some((position, amplitude)) = self.delta {
            let center = position as f64;
            for (index, (slot, dslot)) in atom.iter_mut().zip(&mut deriv).enumerate() {
                let x = index as f64 + delay - center;
                let value = amplitude * sinc(x);
                let dvalue = amplitude * sinc_derivative(x);
                if !value.is_finite() || !dvalue.is_finite() {
                    return Err(ResidualError::NonFinite("atom_derivative"));
                }
                *slot = value;
                *dslot = dvalue;
            }
            return Ok((atom, deriv));
        }
        let two_pi_over_len = 2.0 * PI / (self.padded_len as f64);
        let mut buffer = Vec::with_capacity(self.padded_len);
        let mut deriv_buffer = Vec::with_capacity(self.padded_len);
        for (index, spectrum_value) in self.spectrum.iter().enumerate() {
            let signed_k = if index <= self.padded_len / 2 {
                index as isize
            } else {
                index as isize - self.padded_len as isize
            };
            let frequency = two_pi_over_len * (signed_k as f64);
            let angle = frequency * delay;
            let (sin_angle, cos_angle) = angle.sin_cos();
            let phase = Complex::new(cos_angle, sin_angle);
            let value = *spectrum_value * phase;
            let dvalue = Complex::new(-value.im * frequency, value.re * frequency);
            if !value.is_finite() || !dvalue.is_finite() {
                return Err(ResidualError::NonFinite("atom_spectrum"));
            }
            buffer.push(value);
            deriv_buffer.push(dvalue);
        }
        let time_domain =
            ifft_radix2(&buffer).map_err(|error| ResidualError::Fft(error.to_string()))?;
        let deriv_time =
            ifft_radix2(&deriv_buffer).map_err(|error| ResidualError::Fft(error.to_string()))?;
        for ((slot, dslot), (value, dvalue)) in atom
            .iter_mut()
            .zip(&mut deriv)
            .zip(time_domain.iter().zip(&deriv_time))
        {
            if !value.re.is_finite() || !dvalue.re.is_finite() {
                return Err(ResidualError::NonFinite("atom_derivative"));
            }
            *slot = value.re;
            *dslot = dvalue.re;
        }
        Ok((atom, deriv))
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[allow(clippy::needless_range_loop)]
fn solve_dense(matrix: &[Vec<f64>], rhs: &[f64]) -> Option<Vec<f64>> {
    let n = rhs.len();
    if n == 0 {
        return Some(Vec::new());
    }
    if matrix.len() != n || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut a = matrix.to_vec();
    let mut b = rhs.to_vec();
    for column in 0..n {
        let mut pivot_row = column;
        let mut pivot_abs = a[column][column].abs();
        for row in (column + 1)..n {
            let candidate = a[row][column].abs();
            if candidate > pivot_abs {
                pivot_abs = candidate;
                pivot_row = row;
            }
        }
        if !pivot_abs.is_finite() || pivot_abs <= 1.0e-14 {
            return None;
        }
        if pivot_row != column {
            a.swap(column, pivot_row);
            b.swap(column, pivot_row);
        }
        let pivot = a[column][column];
        for row in (column + 1)..n {
            let factor = a[row][column] / pivot;
            if factor != 0.0 {
                for k in column..n {
                    a[row][k] -= factor * a[column][k];
                }
                b[row] -= factor * b[column];
            }
        }
    }
    let mut solution = vec![0.0_f64; n];
    for row in (0..n).rev() {
        let mut sum = b[row];
        for column in (row + 1)..n {
            sum -= a[row][column] * solution[column];
        }
        let value = sum / a[row][row];
        if !value.is_finite() {
            return None;
        }
        solution[row] = value;
    }
    Some(solution)
}

fn invert_dense(matrix: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = matrix.len();
    let mut inverse = vec![vec![0.0_f64; n]; n];
    for column in 0..n {
        let mut rhs = vec![0.0_f64; n];
        rhs[column] = 1.0;
        let solution = solve_dense(matrix, &rhs)?;
        for row in 0..n {
            inverse[row][column] = solution[row];
        }
    }
    Some(inverse)
}

/// Errors-in-variables noise covariance kernel between two model basis
/// vectors of the given kinds (`0` = atom, `1` = delay derivative), expressed
/// in the reference-noise-fraction units used by `AtomModel`.
fn noise_kernel(model: &AtomModel, kind_a: u8, delay_a: f64, kind_b: u8, delay_b: f64) -> f64 {
    let fraction = model.reference_noise_fraction;
    if fraction <= 0.0 {
        return 0.0;
    }
    let delta = delay_b - delay_a;
    match (kind_a, kind_b) {
        (0, 0) => fraction * sinc(delta),
        (0, 1) => fraction * sinc_derivative(delta),
        (1, 0) => -fraction * sinc_derivative(delta),
        (1, 1) => -fraction * sinc_second_derivative(delta),
        _ => 0.0,
    }
}

fn corrected_dot(
    model: &AtomModel,
    kind_a: u8,
    delay_a: f64,
    vector_a: &[f64],
    kind_b: u8,
    delay_b: f64,
    vector_b: &[f64],
) -> f64 {
    dot(vector_a, vector_b) - noise_kernel(model, kind_a, delay_a, kind_b, delay_b)
}

/// Shared orthogonalization basis: every fitted atom together with its delay
/// derivative, with errors-in-variables corrected Gram matrix. Candidate
/// scoring, extraction significance and the hidden-tap geometry bound all use
/// this same subspace so a near-collinear arrival absorbed into a fitted
/// tap's delay/amplitude ridge is never treated as orthogonal noise.
struct OrthBasis {
    delays: Vec<f64>,
    atoms: Vec<Vec<f64>>,
    derivs: Vec<Vec<f64>>,
    gram_inv: Option<Vec<Vec<f64>>>,
}

impl OrthBasis {
    fn new(model: &AtomModel, delays: &[f64]) -> Result<Self, ResidualError> {
        let mut atoms = Vec::with_capacity(delays.len());
        let mut derivs = Vec::with_capacity(delays.len());
        for &delay in delays {
            let (atom, deriv) = model.atom_and_deriv(delay)?;
            atoms.push(atom);
            derivs.push(deriv);
        }
        let k = delays.len();
        let m = 2 * k;
        let mut gram = vec![vec![0.0_f64; m]; m];
        for i in 0..k {
            for j in 0..k {
                gram[i][j] = corrected_dot(model, 0, delays[i], &atoms[i], 0, delays[j], &atoms[j]);
                gram[i][k + j] =
                    corrected_dot(model, 0, delays[i], &atoms[i], 1, delays[j], &derivs[j]);
                gram[k + i][j] =
                    corrected_dot(model, 1, delays[i], &derivs[i], 0, delays[j], &atoms[j]);
                gram[k + i][k + j] =
                    corrected_dot(model, 1, delays[i], &derivs[i], 1, delays[j], &derivs[j]);
            }
        }
        let jitter = if model.reference_noise_fraction > 0.0 {
            1.0e-8
        } else {
            1.0e-12
        };
        for (index, row) in gram.iter_mut().enumerate() {
            row[index] += jitter;
        }
        let gram_inv = invert_dense(&gram);
        Ok(Self {
            delays: delays.to_vec(),
            atoms,
            derivs,
            gram_inv,
        })
    }
}

struct OrthogonalizedAtom {
    atom: Vec<f64>,
    atom_dot: f64,
    perp: f64,
    coords: Vec<f64>,
}

fn orthogonalize_atom(
    model: &AtomModel,
    basis: &OrthBasis,
    delay: f64,
) -> Result<Option<OrthogonalizedAtom>, ResidualError> {
    if !delay.is_finite() {
        return Ok(None);
    }
    let atom = model.atom(delay)?;
    let atom_dot = dot(&atom, &atom);
    if !atom_dot.is_finite() || atom_dot <= 1.0e-12 {
        return Ok(None);
    }
    let signal_norm = atom_dot - noise_kernel(model, 0, delay, 0, delay);
    if !signal_norm.is_finite() || signal_norm <= 1.0e-12 {
        return Ok(None);
    }
    let k = basis.delays.len();
    let m = 2 * k;
    let Some(gram_inv) = basis.gram_inv.as_ref() else {
        return Ok(None);
    };
    if m == 0 || gram_inv.len() != m || gram_inv.iter().any(|row| row.len() != m) {
        return Ok(None);
    }
    let mut bvec = vec![0.0_f64; m];
    for index in 0..k {
        bvec[index] = corrected_dot(
            model,
            0,
            delay,
            &atom,
            0,
            basis.delays[index],
            &basis.atoms[index],
        );
        bvec[k + index] = corrected_dot(
            model,
            0,
            delay,
            &atom,
            1,
            basis.delays[index],
            &basis.derivs[index],
        );
    }
    let mut coords = vec![0.0_f64; m];
    for row in 0..m {
        let mut sum = 0.0_f64;
        for column in 0..m {
            sum += gram_inv[row][column] * bvec[column];
        }
        coords[row] = sum;
    }
    let projection: f64 = bvec
        .iter()
        .zip(&coords)
        .map(|(value, coord)| value * coord)
        .sum();
    let perp = signal_norm - projection;
    if !perp.is_finite() {
        return Ok(None);
    }
    Ok(Some(OrthogonalizedAtom {
        atom,
        atom_dot,
        perp: perp.max(0.0),
        coords,
    }))
}

fn robust_noise_sigma(trace: &[f64], noise_energy_fraction: f64) -> f64 {
    if trace.is_empty() {
        return 0.0;
    }
    let mut abs_values: Vec<f64> = trace.iter().copied().map(f64::abs).collect();
    abs_values.sort_by(f64::total_cmp);
    let middle = abs_values.len() / 2;
    let median = if abs_values.len() % 2 == 0 {
        abs_values[middle - 1].midpoint(abs_values[middle])
    } else {
        abs_values[middle]
    };
    let mut sigma = f64::INFINITY;
    if median.is_finite() && median > 0.0 {
        let mad_sigma = median / 0.6745;
        if mad_sigma.is_finite() && mad_sigma > 0.0 {
            sigma = sigma.min(mad_sigma);
        }
    }
    if noise_energy_fraction > 0.0 {
        let existing_sigma = (noise_energy_fraction / trace.len() as f64).sqrt();
        if existing_sigma.is_finite() && existing_sigma > 0.0 {
            sigma = sigma.min(existing_sigma);
        }
    }
    if sigma.is_finite() && sigma > 0.0 {
        sigma
    } else {
        0.0
    }
}

fn mad_noise_sigma(trace: &[f64]) -> f64 {
    if trace.is_empty() {
        return 0.0;
    }
    let mut abs_values: Vec<f64> = trace.iter().copied().map(f64::abs).collect();
    abs_values.sort_by(f64::total_cmp);
    let middle = abs_values.len() / 2;
    let median = if abs_values.len() % 2 == 0 {
        abs_values[middle - 1].midpoint(abs_values[middle])
    } else {
        abs_values[middle]
    };
    if median.is_finite() && median > 0.0 {
        median / 0.6745
    } else {
        0.0
    }
}

fn ratio_uncertainty_joint(fit: &CoherentFit, primary_index: usize, sigma_eff: f64) -> Option<f64> {
    if sigma_eff <= 0.0 || !sigma_eff.is_finite() {
        return Some(0.0);
    }
    let k = fit.coefs.len();
    if k == 0 || primary_index >= k {
        return Some(0.0);
    }
    let cov = fit.joint_cov.as_ref()?;
    if cov.len() != 2 * k || cov.iter().any(|row| row.len() != 2 * k) {
        return None;
    }
    let primary = fit.coefs[primary_index];
    if primary.abs() <= RESIDUAL_RATIO_EPSILON {
        return Some(0.0);
    }
    let mut secondary_energy = 0.0_f64;
    for (index, &coef) in fit.coefs.iter().enumerate() {
        if index != primary_index {
            secondary_energy += coef * coef;
        }
    }
    let secondary_norm = secondary_energy.sqrt();
    let ratio = secondary_norm / primary.abs();
    let mut gradient = vec![0.0_f64; 2 * k];
    for (index, &coef) in fit.coefs.iter().enumerate() {
        if index != primary_index && secondary_norm > RESIDUAL_RATIO_EPSILON {
            gradient[k + index] = coef / (secondary_norm * primary.abs());
        }
    }
    gradient[k + primary_index] = -ratio / primary;
    let mut quadratic = 0.0_f64;
    for i in 0..(2 * k) {
        let mut row_sum = 0.0_f64;
        for j in 0..(2 * k) {
            row_sum += cov[i][j] * gradient[j];
        }
        quadratic += gradient[i] * row_sum;
    }
    if !quadratic.is_finite() || quadratic < -1.0e-9 {
        return None;
    }
    let variance = sigma_eff * sigma_eff * quadratic.max(0.0);
    if !variance.is_finite() {
        return None;
    }
    let sigma = variance.sqrt();
    if !sigma.is_finite() {
        return None;
    }
    Some(sigma)
}

struct CoherentFit {
    delays: Vec<f64>,
    coefs: Vec<f64>,
    cost: f64,
    reference_error_sigma: f64,
    /// Residual-derived per-sample noise estimate of the normalized
    /// observation for the final gate (never derived from a trace-SNR total
    /// that can count coherent arrivals as noise).
    noise_sigma: f64,
    /// Largest coherent residual projection not absorbed into the fit, if the
    /// full-range residual scan found one at/above the extraction threshold.
    residual_coherent_coefficient_abs: f64,
    residual_coherent_delay: Option<f64>,
    /// Joint delay+amplitude inverse normal matrix `(J^T J)^{-1}` at the final
    /// fit (used to propagate delay/amplitude covariance into the ratio gate).
    /// `None` when the fit is singular/ill-conditioned.
    joint_cov: Option<Vec<Vec<f64>>>,
    /// Conservative upper bound on a hidden secondary/primary amplitude ratio
    /// from the model's minimum orthogonalized (and truncated) atom energy and
    /// the actual extraction threshold (4.5 sigma delta-like, 8 sigma
    /// non-delta). Zero when noiseless.
    hidden_tap_ratio: f64,
    /// Maximum normalized correlation between fitted atom pairs on the
    /// signal-corrected Gram inner product (near-collinear ambiguity metric).
    max_atom_correlation: f64,
    /// True when the greedy extraction encountered a credible candidate whose
    /// joint fit was ill-conditioned/near-collinear (ambiguous ridge) but was
    /// not accepted as a separably resolved tap; the fit must fail closed.
    ambiguous_trial: bool,
    /// Optional integer-lattice report fit (direct impulse responses only),
    /// accepted only within the documented noise-cost tolerance and small
    /// delay drift. Used solely to report an honest refusal ratio after the
    /// gate decision; never for accepting or gating.
    snapped_coefs: Option<Vec<f64>>,
}

impl CoherentFit {
    fn empty_with_cost(cost: f64) -> Self {
        Self {
            delays: Vec::new(),
            coefs: Vec::new(),
            cost,
            reference_error_sigma: 0.0,
            noise_sigma: 0.0,
            residual_coherent_coefficient_abs: 0.0,
            residual_coherent_delay: None,
            joint_cov: None,
            hidden_tap_ratio: 0.0,
            max_atom_correlation: 0.0,
            ambiguous_trial: false,
            snapped_coefs: None,
        }
    }
}

fn atoms_at(model: &AtomModel, delays: &[f64]) -> Result<Vec<Vec<f64>>, ResidualError> {
    let mut atoms = Vec::with_capacity(delays.len());
    for &delay in delays {
        atoms.push(model.atom(delay)?);
    }
    Ok(atoms)
}

fn residual_after_fit(y: &[f64], atoms: &[Vec<f64>], coefs: &[f64]) -> Vec<f64> {
    let mut residual = y.to_vec();
    for (atom, &coef) in atoms.iter().zip(coefs) {
        for (slot, &value) in residual.iter_mut().zip(atom) {
            *slot -= coef * value;
        }
    }
    residual
}

#[allow(clippy::needless_range_loop)]
fn fit_fixed_delays(
    model: &AtomModel,
    y: &[f64],
    delays: &[f64],
) -> Result<CoherentFit, ResidualError> {
    let k = delays.len();
    if k == 0 {
        return Ok(CoherentFit::empty_with_cost(
            y.iter().map(|value| value * value).sum(),
        ));
    }
    let atoms = atoms_at(model, delays)?;
    let mut gram = vec![vec![0.0_f64; k]; k];
    let mut rhs = vec![0.0_f64; k];
    for row in 0..k {
        rhs[row] = dot(y, &atoms[row]);
        for column in 0..k {
            gram[row][column] = dot(&atoms[row], &atoms[column]);
        }
    }
    let reference_noise_fraction = model.reference_noise_fraction;
    if reference_noise_fraction > 0.0 {
        for row in 0..k {
            for column in 0..k {
                gram[row][column] -= reference_noise_fraction * sinc(delays[row] - delays[column]);
            }
        }
    }
    let mut solve_matrix = gram.clone();
    for row in 0..k {
        let jitter = if reference_noise_fraction > 0.0 {
            1.0e-8
        } else {
            1.0e-12
        };
        solve_matrix[row][row] += jitter;
    }
    let coefs = solve_dense(&solve_matrix, &rhs).ok_or(ResidualError::Singular)?;
    if coefs.iter().any(|value| !value.is_finite()) {
        return Err(ResidualError::NonFinite("residual_coefficients"));
    }
    let residual = residual_after_fit(y, &atoms, &coefs);
    let cost: f64 = residual.iter().map(|value| value * value).sum();
    if !cost.is_finite() {
        return Err(ResidualError::NonFinite("residual_cost"));
    }
    Ok(CoherentFit {
        delays: delays.to_vec(),
        coefs,
        cost,
        reference_error_sigma: 0.0,
        noise_sigma: 0.0,
        residual_coherent_coefficient_abs: 0.0,
        residual_coherent_delay: None,
        joint_cov: None,
        hidden_tap_ratio: 0.0,
        max_atom_correlation: 0.0,
        ambiguous_trial: false,
        snapped_coefs: None,
    })
}

#[allow(clippy::needless_range_loop)]
fn fit_lm(
    model: &AtomModel,
    y: &[f64],
    delays_init: &[f64],
    max_iters: usize,
) -> Result<CoherentFit, ResidualError> {
    let k = delays_init.len();
    if k == 0 {
        return fit_fixed_delays(model, y, delays_init);
    }
    let initial = fit_fixed_delays(model, y, delays_init)?;
    let mut delays = initial.delays.clone();
    let mut coefs = initial.coefs;
    let mut lambda = 1.0e-3_f64;
    let y_len = y.len();
    for _ in 0..max_iters {
        let mut atoms = Vec::with_capacity(k);
        let mut derivs = Vec::with_capacity(k);
        for &delay in &delays {
            let (atom, deriv) = model.atom_and_deriv(delay)?;
            atoms.push(atom);
            derivs.push(deriv);
        }
        let residual = residual_after_fit(y, &atoms, &coefs);
        let cost: f64 = residual.iter().map(|value| value * value).sum();
        if !cost.is_finite() {
            return Err(ResidualError::NonFinite("lm_cost"));
        }
        let param_count = 2 * k;
        let mut hessian = vec![vec![0.0_f64; param_count]; param_count];
        let mut gradient = vec![0.0_f64; param_count];
        for i in 0..k {
            for j in 0..k {
                let mut h_dd = 0.0_f64;
                let mut h_dc = 0.0_f64;
                let mut h_cc = 0.0_f64;
                for n in 0..y_len {
                    h_dd += coefs[i] * derivs[i][n] * coefs[j] * derivs[j][n];
                    h_dc += coefs[i] * derivs[i][n] * atoms[j][n];
                    h_cc += atoms[i][n] * atoms[j][n];
                }
                hessian[i][j] = h_dd;
                hessian[i][k + j] = h_dc;
                hessian[k + j][i] = h_dc;
                hessian[k + i][k + j] = h_cc;
            }
            let mut g_d = 0.0_f64;
            let mut g_c = 0.0_f64;
            for n in 0..y_len {
                g_d += coefs[i] * derivs[i][n] * residual[n];
                g_c += atoms[i][n] * residual[n];
            }
            gradient[i] = g_d;
            gradient[k + i] = g_c;
        }
        let mut damped = hessian;
        for (index, row) in damped.iter_mut().enumerate() {
            let diagonal = row[index].abs().max(1.0e-12);
            row[index] += lambda * diagonal;
        }
        let Some(step) = solve_dense(&damped, &gradient) else {
            lambda *= 10.0;
            if lambda > 1.0e9 {
                break;
            }
            continue;
        };
        let finite_step = step.iter().all(|value| value.is_finite());
        if !finite_step {
            lambda *= 10.0;
            if lambda > 1.0e9 {
                break;
            }
            continue;
        }
        let mut trial_delays = delays.clone();
        let mut trial_coefs = coefs.clone();
        for index in 0..k {
            trial_delays[index] += step[index];
            trial_coefs[index] += step[k + index];
        }
        if trial_delays.iter().any(|value| !value.is_finite())
            || trial_coefs.iter().any(|value| !value.is_finite())
        {
            lambda *= 10.0;
            if lambda > 1.0e9 {
                break;
            }
            continue;
        }
        let trial_atoms = atoms_at(model, &trial_delays)?;
        let trial_residual = residual_after_fit(y, &trial_atoms, &trial_coefs);
        let trial_cost: f64 = trial_residual.iter().map(|value| value * value).sum();
        if trial_cost.is_finite() && trial_cost < cost {
            let max_step = step.iter().copied().map(f64::abs).fold(0.0_f64, f64::max);
            delays = trial_delays;
            coefs = trial_coefs;
            lambda = (lambda * 0.5).max(1.0e-9);
            if max_step < 1.0e-10 {
                break;
            }
        } else {
            lambda *= 10.0;
            if lambda > 1.0e9 {
                break;
            }
        }
    }
    fit_fixed_delays(model, y, &delays)
}

struct CandidateScore {
    delay: f64,
    z: f64,
    coefficient_abs: f64,
}

#[allow(clippy::too_many_arguments)]
fn candidate_score(
    model: &AtomModel,
    residual: &[f64],
    basis: &OrthBasis,
    existing_coefs: &[f64],
    delay: f64,
    sigma_eff: f64,
) -> Result<Option<CandidateScore>, ResidualError> {
    let Some(orth) = orthogonalize_atom(model, basis, delay)? else {
        return Ok(None);
    };
    if orth.atom_dot < MIN_ATOM_OVERLAP_ENERGY_FRACTION * model.reference_energy {
        return Ok(None);
    }
    if orth.perp <= 1.0e-10 * orth.atom_dot {
        return Ok(None);
    }
    let reference_noise_fraction = model.reference_noise_fraction;
    let mut numerator = dot(residual, &orth.atom);
    if reference_noise_fraction > 0.0 {
        let mut correction = 0.0_f64;
        for (index, &existing_delay) in basis.delays.iter().enumerate() {
            if let Some(&coefficient) = existing_coefs.get(index) {
                correction += coefficient * sinc(delay - existing_delay);
            }
        }
        numerator += reference_noise_fraction * correction;
    }
    let numerator = numerator.abs();
    if !numerator.is_finite() {
        return Err(ResidualError::NonFinite("matched_filter_candidate"));
    }
    let z = numerator / (sigma_eff * orth.perp.sqrt());
    if !z.is_finite() {
        return Ok(None);
    }
    let coefficient_abs = numerator / orth.perp;
    if !coefficient_abs.is_finite() {
        return Ok(None);
    }
    Ok(Some(CandidateScore {
        delay,
        z,
        coefficient_abs,
    }))
}

#[allow(clippy::too_many_arguments)]
fn best_secondary_candidate(
    model: &AtomModel,
    residual: &[f64],
    basis: &OrthBasis,
    existing_coefs: &[f64],
    sigma_eff: f64,
    center_lag: f64,
    search_half_width: usize,
) -> Result<Option<CandidateScore>, ResidualError> {
    let reference_len = model.reference.len();
    let observation_len = model.observation_len;
    let needed = reference_len
        .checked_add(observation_len)
        .and_then(|value| value.checked_sub(1))
        .ok_or(ResidualError::NonFinite("matched_filter_length"))?;
    let transform_len = needed
        .checked_next_power_of_two()
        .filter(|&len| len <= MAX_FFT_LENGTH)
        .ok_or(ResidualError::NonFinite("matched_filter_length"))?;
    let mut reference_buffer = vec![Complex::zero(); transform_len];
    let mut residual_buffer = vec![Complex::zero(); transform_len];
    for (index, &value) in model.reference.iter().enumerate() {
        reference_buffer[index] = Complex::new(value, 0.0);
    }
    for (index, &value) in residual.iter().enumerate() {
        residual_buffer[index] = Complex::new(value, 0.0);
    }
    let reference_spectrum =
        fft_radix2(&reference_buffer).map_err(|error| ResidualError::Fft(error.to_string()))?;
    let residual_spectrum =
        fft_radix2(&residual_buffer).map_err(|error| ResidualError::Fft(error.to_string()))?;
    let mut product = Vec::with_capacity(transform_len);
    for (reference_value, residual_value) in reference_spectrum.iter().zip(&residual_spectrum) {
        let value = *reference_value * residual_value.conj();
        if !value.is_finite() {
            return Err(ResidualError::NonFinite("matched_filter_spectrum"));
        }
        product.push(value);
    }
    let correlation_complex =
        ifft_radix2(&product).map_err(|error| ResidualError::Fft(error.to_string()))?;
    let lag_min = -((observation_len as isize) - 1);
    let lag_max = reference_len as isize - 1;
    if lag_min > lag_max {
        return Ok(None);
    }
    let mut correlation = Vec::with_capacity(needed);
    for index in 0..needed {
        let lag = lag_min + index as isize;
        let circular = lag.rem_euclid(transform_len as isize) as usize;
        let value = correlation_complex[circular].re;
        if !value.is_finite() {
            return Err(ResidualError::NonFinite("matched_filter_correlation"));
        }
        correlation.push(value);
    }
    let _ = center_lag;
    // Full linear lag range: every arrival representable in the observation
    // window is searched, including arrivals truncated at the trace edges.
    let search_min = lag_min;
    let search_max = lag_max;
    if search_min > search_max {
        return Ok(None);
    }
    // Approximate per-lag atom energy used only to rank local maxima so a
    // truncated edge atom is not masked by interior noise peaks. Exact
    // normalization and orthogonalization happen in `candidate_score`.
    let ref_energy_prefix: Vec<f64> = {
        let mut prefix = Vec::with_capacity(reference_len + 1);
        prefix.push(0.0_f64);
        let mut sum = 0.0_f64;
        for &value in &model.reference {
            sum += value * value;
            prefix.push(sum);
        }
        prefix
    };
    let sinc_edge_window = (search_half_width as f64).max(32.0);
    let atom_energy_approx = |lag: isize| -> f64 {
        if let Some((center, amplitude)) = model.delta {
            let p = center as f64 - lag as f64;
            let len = observation_len;
            if p >= sinc_edge_window && p <= (len as f64 - 1.0 - sinc_edge_window) {
                return amplitude * amplitude;
            }
            let lo = ((p - sinc_edge_window).floor() as isize).max(0);
            let hi = ((p + sinc_edge_window).ceil() as isize).min(len as isize - 1);
            let mut energy = 0.0_f64;
            for n in lo..=hi {
                let value = sinc(n as f64 - p);
                energy += value * value;
            }
            amplitude * amplitude * energy
        } else {
            let start = lag.max(0);
            let end = (lag + observation_len as isize).min(reference_len as isize);
            if end <= start {
                0.0
            } else {
                ref_energy_prefix[end as usize] - ref_energy_prefix[start as usize]
            }
        }
    };
    let mut integer_peaks: Vec<(isize, f64)> = Vec::new();
    for lag in search_min..=search_max {
        let index = (lag - lag_min) as usize;
        let magnitude = correlation[index].abs();
        if magnitude <= 0.0 {
            continue;
        }
        let left = if index > 0 {
            correlation[index - 1].abs()
        } else {
            f64::NEG_INFINITY
        };
        let right = if index + 1 < correlation.len() {
            correlation[index + 1].abs()
        } else {
            f64::NEG_INFINITY
        };
        if magnitude >= left && magnitude >= right {
            let energy = atom_energy_approx(lag);
            if energy.is_finite()
                && energy >= MIN_ATOM_OVERLAP_ENERGY_FRACTION * model.reference_energy
            {
                integer_peaks.push((lag, magnitude / energy.sqrt()));
            }
        }
    }
    if integer_peaks.is_empty() {
        return Ok(None);
    }
    integer_peaks.sort_by(|left, right| {
        right
            .1
            .total_cmp(&left.1)
            .then_with(|| left.0.cmp(&right.0))
    });
    let mut best: Option<CandidateScore> = None;
    for (evaluated, (lag, _)) in integer_peaks.into_iter().enumerate() {
        if evaluated >= 8 {
            break;
        }
        let index = (lag - lag_min) as usize;
        let signed_peak = correlation[index];
        let delta = refine_peak_delta(&correlation, index, signed_peak, search_half_width);
        let refined_delay = lag as f64 + if delta.is_finite() { delta } else { 0.0 };
        if model.delta.is_some() {
            let mut local_best: Option<CandidateScore> = None;
            for step in -10_i32..=10 {
                let delay = lag as f64 + f64::from(step) * 0.05;
                if let Some(score) =
                    candidate_score(model, residual, basis, existing_coefs, delay, sigma_eff)?
                {
                    if local_best
                        .as_ref()
                        .is_none_or(|current| score.z > current.z)
                    {
                        local_best = Some(score);
                    }
                }
            }
            if let Some(score) = local_best {
                if best.as_ref().is_none_or(|current| score.z > current.z) {
                    best = Some(score);
                }
            }
        } else if let Some(score) = candidate_score(
            model,
            residual,
            basis,
            existing_coefs,
            refined_delay,
            sigma_eff,
        )? {
            if best.as_ref().is_none_or(|current| score.z > current.z) {
                best = Some(score);
            }
        }
    }
    Ok(best)
}

#[allow(clippy::too_many_arguments)]
fn residual_rms_sigma(cost: f64, observation_len: usize, tap_count: usize) -> f64 {
    if !cost.is_finite() || cost <= 0.0 || observation_len == 0 {
        return 0.0;
    }
    let dof = observation_len
        .saturating_sub(tap_count.saturating_mul(2))
        .max(1);
    (cost / dof as f64).sqrt()
}

fn compute_joint_covariance(model: &AtomModel, fit: &CoherentFit) -> Option<Vec<Vec<f64>>> {
    let k = fit.delays.len();
    if k == 0 || fit.coefs.len() != k {
        return None;
    }
    let mut atoms = Vec::with_capacity(k);
    let mut derivs = Vec::with_capacity(k);
    for &delay in &fit.delays {
        let (atom, deriv) = model.atom_and_deriv(delay).ok()?;
        atoms.push(atom);
        derivs.push(deriv);
    }
    let n = atoms.first().map_or(0, Vec::len);
    if n == 0 {
        return None;
    }
    let param_count = 2 * k;
    let mut hessian = vec![vec![0.0_f64; param_count]; param_count];
    for i in 0..k {
        for j in 0..k {
            let mut h_dd = 0.0_f64;
            let mut h_dc = 0.0_f64;
            let mut h_cc = 0.0_f64;
            for sample in 0..n {
                h_dd += fit.coefs[i] * derivs[i][sample] * fit.coefs[j] * derivs[j][sample];
                h_dc += fit.coefs[i] * derivs[i][sample] * atoms[j][sample];
                h_cc += atoms[i][sample] * atoms[j][sample];
            }
            hessian[i][j] = h_dd;
            hessian[i][k + j] = h_dc;
            hessian[k + j][i] = h_dc;
            hessian[k + i][k + j] = h_cc;
        }
    }
    if hessian
        .iter()
        .enumerate()
        .any(|(index, row)| !row[index].is_finite())
    {
        return None;
    }
    let mut jittered = hessian;
    for (index, row) in jittered.iter_mut().enumerate() {
        row[index] += 1.0e-12 * row[index].abs().max(1.0e-12);
    }
    invert_dense(&jittered)
}

/// Untruncated normalized autocorrelation of two shifted reference atoms at
/// delay difference `delta_delay`. Edge-truncated atoms otherwise understate
/// their intrinsic overlap when normalized by truncated observation-window
/// energies; using the full zero-padded reference autocorrelation restores the
/// reference-shift correlation used by the near-collinear guard.
fn full_reference_autocorrelation(model: &AtomModel, delta_delay: f64) -> f64 {
    if !delta_delay.is_finite() {
        return 0.0;
    }
    let noise_fraction = model.reference_noise_fraction;
    let denominator = (model.reference_energy - noise_fraction).max(1.0e-12);
    if model.delta.is_some() {
        let full_dot = model.reference_energy * sinc(delta_delay);
        let corrected = full_dot - noise_fraction * sinc(delta_delay);
        return (corrected.abs() / denominator).min(1.0);
    }
    if model.spectrum.is_empty() || model.padded_len == 0 {
        return 0.0;
    }
    let two_pi_over_len = 2.0 * PI / (model.padded_len as f64);
    let mut sum = 0.0_f64;
    for (index, spectrum_value) in model.spectrum.iter().enumerate() {
        let signed_k = if index <= model.padded_len / 2 {
            index as isize
        } else {
            index as isize - model.padded_len as isize
        };
        let angle = two_pi_over_len * (signed_k as f64) * delta_delay;
        let power = spectrum_value.re * spectrum_value.re + spectrum_value.im * spectrum_value.im;
        sum += power * angle.cos();
    }
    let full_dot = sum / (model.padded_len as f64);
    let corrected = full_dot - noise_fraction * sinc(delta_delay);
    (corrected.abs() / denominator).min(1.0)
}

/// Maximum normalized signal-corrected correlation between fitted taps. The
/// atom-atom term uses the untruncated reference autocorrelation (so
/// edge-adjacent near-collinear pairs are detected rather than masked by
/// observation-window truncation). For edge-truncated fitted atoms the
/// derivative-augmented atom/derivative cross-correlation is also included,
/// catching edge delay/amplitude ridges whose truncated atom-atom inner
/// product is small.
fn max_pair_atom_correlation(model: &AtomModel, fit: &CoherentFit) -> Result<f64, ResidualError> {
    let k = fit.delays.len();
    if k < 2 {
        return Ok(0.0);
    }
    let mut atoms = Vec::with_capacity(k);
    let mut derivs = Vec::with_capacity(k);
    let mut truncated = Vec::with_capacity(k);
    for &delay in &fit.delays {
        let (atom, deriv) = model.atom_and_deriv(delay)?;
        let atom_energy = dot(&atom, &atom);
        let truncation_threshold = (1.0 - 1.0e-5) * model.reference_energy;
        truncated.push(!atom_energy.is_finite() || atom_energy < truncation_threshold);
        atoms.push(atom);
        derivs.push(deriv);
    }
    let mut max_correlation = 0.0_f64;
    for i in 0..k {
        for j in (i + 1)..k {
            let delta = fit.delays[j] - fit.delays[i];
            let atom_correlation = full_reference_autocorrelation(model, delta);
            if atom_correlation.is_finite() && atom_correlation > max_correlation {
                max_correlation = atom_correlation;
            }
            if !truncated[i] && !truncated[j] {
                continue;
            }
            let pairs = [
                (0_u8, 0_u8, &atoms[i], &atoms[j]),
                (0, 1, &atoms[i], &derivs[j]),
                (1, 0, &derivs[i], &atoms[j]),
                (1, 1, &derivs[i], &derivs[j]),
            ];
            for (kind_i, kind_j, vector_i, vector_j) in pairs {
                let norm_i = dot(vector_i, vector_i)
                    - noise_kernel(model, kind_i, fit.delays[i], kind_i, fit.delays[i]);
                let norm_j = dot(vector_j, vector_j)
                    - noise_kernel(model, kind_j, fit.delays[j], kind_j, fit.delays[j]);
                if !norm_i.is_finite()
                    || !norm_j.is_finite()
                    || norm_i <= 1.0e-12
                    || norm_j <= 1.0e-12
                {
                    continue;
                }
                let correlation = corrected_dot(
                    model,
                    kind_i,
                    fit.delays[i],
                    vector_i,
                    kind_j,
                    fit.delays[j],
                    vector_j,
                );
                if !correlation.is_finite() {
                    continue;
                }
                let normalized =
                    (correlation.abs() / (norm_i.max(0.0) * norm_j.max(0.0)).sqrt()).min(1.0);
                if normalized.is_finite() && normalized > max_correlation {
                    max_correlation = normalized;
                }
            }
        }
    }
    Ok(max_correlation)
}

/// Conservative upper bound on the true secondary/primary amplitude ratio of
/// an unmodeled hidden/absorbed arrival consistent with a fitted model.
/// Uses the actual orthogonalized/truncated atom energy of every admissible
/// hidden delay (projected against all fitted atoms plus their delay
/// derivatives), a primary lower bound reduced by the worst collinear
/// absorption coupling on the dominant fitted tap, and the extraction
/// significance threshold. Applied to both single- and multi-tap fits so a
/// spurious extra tap can never disable the absorbed/hidden-arrival bound;
/// extraction additionally requires extra taps to be robustly resolved.
fn hidden_tap_ratio_bound(
    model: &AtomModel,
    fit: &CoherentFit,
    residual: &[f64],
    gate_noise_sigma: f64,
    threshold: f64,
    min_separation: f64,
) -> Result<f64, ResidualError> {
    if fit.coefs.is_empty() || fit.coefs.len() != fit.delays.len() || fit.delays.is_empty() {
        return Ok(0.0);
    }
    let mut primary_index = 0usize;
    let mut primary_abs = fit.coefs[0].abs();
    for (index, &coef) in fit.coefs.iter().enumerate().skip(1) {
        if coef.abs() > primary_abs {
            primary_abs = coef.abs();
            primary_index = index;
        }
    }
    if !primary_abs.is_finite() || primary_abs <= RESIDUAL_RATIO_EPSILON {
        return Ok(0.0);
    }
    let basis = OrthBasis::new(model, &fit.delays)?;
    if basis.gram_inv.is_none() {
        return Ok(f64::INFINITY);
    }
    let min_admissible_energy = MIN_ATOM_OVERLAP_ENERGY_FRACTION * model.reference_energy;
    let mut max_ratio = 0.0_f64;
    let mut candidate_delays = Vec::new();
    let fractional_scan = min_separation < HIDDEN_MIN_SEPARATION - 1.0e-9;
    for &base_delay in &basis.delays {
        let offsets = HIDDEN_SCAN_OFFSETS.iter().chain(
            HIDDEN_FRACTIONAL_SCAN_OFFSETS
                .iter()
                .filter(|_| fractional_scan),
        );
        for &offset in offsets {
            if offset < min_separation - 1.0e-9 {
                continue;
            }
            candidate_delays.push(base_delay - offset);
            candidate_delays.push(base_delay + offset);
        }
    }
    if let Some((position, _)) = model.delta {
        let position = position as f64;
        let last = (model.observation_len as f64) - 1.0;
        for &fraction in &HIDDEN_DELTA_EDGE_FRACTIONS {
            candidate_delays.push(position + fraction);
            candidate_delays.push(position - (last + fraction));
        }
    }
    let lag_min = -((model.observation_len as f64) - 1.0);
    let lag_max = (model.reference.len() as f64) - 1.0;
    for delay in candidate_delays {
        if !delay.is_finite() || delay < lag_min || delay > lag_max {
            continue;
        }
        if basis
            .delays
            .iter()
            .any(|base| (delay - base).abs() < min_separation - 1.0e-9)
        {
            continue;
        }
        let Some(orth) = orthogonalize_atom(model, &basis, delay)? else {
            continue;
        };
        if orth.atom_dot < min_admissible_energy {
            continue;
        }
        if !orth.perp.is_finite() || orth.perp <= 0.0 {
            return Ok(f64::INFINITY);
        }
        let threshold_scale = if model.delta.is_some() {
            HIDDEN_DELTA_BOUND_THRESHOLD_SCALE
        } else {
            HIDDEN_SMOOTH_BOUND_THRESHOLD_SCALE
        };
        let noise_amplitude_bound =
            threshold * threshold_scale * gate_noise_sigma / orth.perp.sqrt();
        if !noise_amplitude_bound.is_finite() {
            return Ok(f64::INFINITY);
        }
        // Observed coherent residual amplitude along this orthogonalized
        // hidden direction. A hidden arrival whose residual statistic sits
        // above the extraction threshold (e.g. absorbed within the extraction
        // separation guard, edge-truncated, or missed by the residual peak
        // search) must still be bounded by its observed amplitude plus the
        // noise-threshold margin; otherwise a below-extraction noise bound
        // would understate a genuinely present absorbed arrival.
        let observed_amplitude =
            if residual.len() == model.observation_len && residual.len() == orth.atom.len() {
                let resid_dot_atom = dot(residual, &orth.atom);
                let k = basis.delays.len();
                let mut basis_projection = 0.0_f64;
                for index in 0..k {
                    let coord_atom = orth.coords.get(index).copied().unwrap_or(0.0);
                    let coord_deriv = orth.coords.get(k + index).copied().unwrap_or(0.0);
                    basis_projection += coord_atom * dot(residual, &basis.atoms[index]);
                    basis_projection += coord_deriv * dot(residual, &basis.derivs[index]);
                }
                let numerator = (resid_dot_atom - basis_projection).abs();
                if numerator.is_finite() {
                    numerator / orth.perp
                } else {
                    0.0
                }
            } else {
                0.0
            };
        let amplitude_bound = noise_amplitude_bound + observed_amplitude;
        if !amplitude_bound.is_finite() {
            return Ok(f64::INFINITY);
        }
        let coupling = orth
            .coords
            .get(primary_index)
            .map_or(0.0, |value| value.abs());
        let primary_lower = primary_abs - amplitude_bound * coupling;
        if !primary_lower.is_finite() || primary_lower <= RESIDUAL_RATIO_EPSILON {
            return Ok(f64::INFINITY);
        }
        let ratio = amplitude_bound / primary_lower;
        if !ratio.is_finite() {
            return Ok(f64::INFINITY);
        }
        if ratio > max_ratio {
            max_ratio = ratio;
        }
    }
    Ok(max_ratio)
}

/// Confirm that a smooth dense-reference fit is genuinely noiseless before
/// allowing the deterministic fractional-interpolation mismatch allowance.
/// Requires a real quiet region where the shifted reference has negligible
/// signal for every fitted delay and the observed speaker is also negligible
/// there; any measurable additive noise on either trace (including reference-
/// only noise, which leaves no quiet reference samples) fails the check and
/// forces the always-on low-floor hidden bound. Fail closed when too few quiet
/// samples exist or any input is non-finite.
fn dense_smooth_fit_is_noiseless(
    model: &AtomModel,
    fit: &CoherentFit,
    channel_trace: &[f64],
    y_rms: f64,
) -> bool {
    if model.delta.is_some()
        || fit.delays.is_empty()
        || channel_trace.len() != model.observation_len
        || model.reference.is_empty()
        || !y_rms.is_finite()
        || y_rms <= 0.0
    {
        return false;
    }
    if fit.delays.iter().any(|delay| !delay.is_finite()) {
        return false;
    }
    let reference_peak = model
        .reference
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !reference_peak.is_finite() || reference_peak <= 0.0 {
        return false;
    }
    let quiet_reference_limit = CLEAN_DENSE_QUIET_REFERENCE_FRACTION * reference_peak;
    let quiet_speaker_limit = CLEAN_DENSE_QUIET_SPEAKER_FRACTION * reference_peak.max(y_rms);
    // The reference trace itself must contain genuine signal-free samples:
    // additive reference noise raises every tail sample above the quiet limit,
    // so a noisy reference has no quiet samples and is never treated as clean.
    let quiet_reference_samples = model
        .reference
        .iter()
        .filter(|value| value.abs() <= quiet_reference_limit)
        .count();
    if quiet_reference_samples < CLEAN_DENSE_QUIET_MIN_SAMPLES {
        return false;
    }
    let mut quiet_count = 0usize;
    for (index, &sample) in channel_trace.iter().enumerate() {
        let mut quiet = true;
        for &delay in &fit.delays {
            let position = index as f64 + delay;
            let lower = position.floor() as isize;
            let upper = lower + 1;
            let lower_value = usize::try_from(lower)
                .ok()
                .and_then(|i| model.reference.get(i))
                .map_or(0.0, |value| value.abs());
            let upper_value = usize::try_from(upper)
                .ok()
                .and_then(|i| model.reference.get(i))
                .map_or(0.0, |value| value.abs());
            if lower_value.max(upper_value) > quiet_reference_limit {
                quiet = false;
                break;
            }
        }
        if !quiet {
            continue;
        }
        quiet_count += 1;
        if !sample.is_finite() || sample.abs() > quiet_speaker_limit {
            return false;
        }
    }
    quiet_count >= CLEAN_DENSE_QUIET_MIN_SAMPLES
}

/// Confirm that a delta-reference near-collinear absorbed fit is genuinely
/// noiseless: the deterministic residual of a clean absorbed secondary is
/// localized to the main lobe, leaving only the interpolation/roundoff floor
/// far from every fitted atom center. Any additive noise >=1e-6 raises the
/// far-region residual above `CLEAN_DELTA_FAR_RESIDUAL_RELATIVE_LIMIT`, so the
/// clean allowance is denied and the always-on low-floor hidden bound runs.
/// Fail closed when too few far samples exist or any input is non-finite.
fn delta_fit_far_residual_is_noiseless(
    model: &AtomModel,
    fit: &CoherentFit,
    residual: &[f64],
    y_rms: f64,
) -> bool {
    let Some((position, _)) = model.delta else {
        return false;
    };
    if fit.delays.is_empty()
        || residual.len() != model.observation_len
        || !y_rms.is_finite()
        || y_rms <= 0.0
    {
        return false;
    }
    if fit.delays.iter().any(|delay| !delay.is_finite()) {
        return false;
    }
    let center_base = position as f64;
    let mut far_count = 0usize;
    let mut far_energy = 0.0_f64;
    for (index, &value) in residual.iter().enumerate() {
        let far = fit.delays.iter().all(|&delay| {
            (index as f64 - (center_base - delay)).abs() > CLEAN_DELTA_FAR_MARGIN_SAMPLES
        });
        if !far {
            continue;
        }
        if !value.is_finite() {
            return false;
        }
        far_count += 1;
        far_energy += value * value;
    }
    if far_count < CLEAN_DELTA_FAR_MIN_SAMPLES {
        return false;
    }
    let far_rms = (far_energy / far_count as f64).sqrt();
    far_rms.is_finite() && far_rms <= CLEAN_DELTA_FAR_RESIDUAL_RELATIVE_LIMIT * y_rms
}

#[allow(clippy::too_many_arguments)]
fn fit_coherent_arrivals(
    reference_trace: &[f64],
    channel_trace: &[f64],
    noise_energy_fraction_ref: f64,
    noise_energy_fraction_chan: f64,
    skip_reference_conditioning: bool,
    center_lag: f64,
    interpolation_half_width: usize,
    raw_peak_candidates: &[f64],
) -> Result<CoherentFit, ResidualError> {
    let conditioned = condition_reference_trace(
        reference_trace,
        noise_energy_fraction_ref,
        skip_reference_conditioning,
    );
    let observation_len = channel_trace.len();
    let model = AtomModel::new(&conditioned, observation_len)?;
    // Raw measurement blocks are analyzed in the output domain, so their
    // per-sample noise is estimated from the fit residual itself (the
    // deconvolved-IR noise fraction is in a different domain/scale and must
    // not be reused here). Direct impulse responses retain the robust trace
    // noise estimate so clean smooth-pulse model mismatch is not mistaken for
    // noise/taps.
    let trace_channel_sigma = if skip_reference_conditioning {
        0.0
    } else {
        robust_noise_sigma(channel_trace, noise_energy_fraction_chan)
    };
    let combined_trace_sigma = trace_channel_sigma.hypot(conditioned.sigma_after_norm);
    let y_norm_sq: f64 = channel_trace.iter().map(|value| value * value).sum();
    let sigma_floor = 1.0e-9_f64.max((y_norm_sq / observation_len.max(1) as f64).sqrt() * 1.0e-4);
    let mut fit = fit_lm(&model, channel_trace, &[center_lag], 120)?;
    let mut ambiguous_trial_detected = false;
    for _ in 1..MAX_COHERENT_TAPS {
        if fit.cost <= EXACT_RESIDUAL_RELATIVE_FLOOR * y_norm_sq {
            break;
        }
        let basis = OrthBasis::new(&model, &fit.delays)?;
        let existing_atoms = &basis.atoms;
        let residual = residual_after_fit(channel_trace, existing_atoms, &fit.coefs);
        let residual_sigma = residual_rms_sigma(fit.cost, observation_len, fit.delays.len());
        let sigma_eff = if skip_reference_conditioning {
            residual_sigma.max(sigma_floor)
        } else if model.delta.is_some() {
            mad_noise_sigma(&residual).max(sigma_floor)
        } else {
            let combined = combined_trace_sigma.max(sigma_floor);
            if combined > 0.0 {
                combined
            } else {
                residual_sigma.max(sigma_floor)
            }
        };
        let mut candidates: Vec<CandidateScore> = Vec::new();
        if let Some(residual_candidate) = best_secondary_candidate(
            &model,
            &residual,
            &basis,
            &fit.coefs,
            sigma_eff,
            center_lag,
            interpolation_half_width,
        )? {
            candidates.push(residual_candidate);
        }
        if model.delta.is_some() {
            for &raw_delay in raw_peak_candidates {
                if fit
                    .delays
                    .iter()
                    .any(|delay| (raw_delay - delay).abs() < MIN_TAP_SEPARATION_SAMPLES)
                {
                    continue;
                }
                let Some(score) =
                    candidate_score(&model, &residual, &basis, &fit.coefs, raw_delay, sigma_eff)?
                else {
                    continue;
                };
                if score.z.is_finite() && score.z >= COHERENT_CANDIDATE_SCREEN_SIGMA {
                    candidates.push(score);
                }
            }
        }
        candidates.sort_by(|left, right| right.z.total_cmp(&left.z));
        candidates.dedup_by(|left, right| (left.delay - right.delay).abs() < 0.1);
        candidates.truncate(4);
        let significance_threshold = if model.delta.is_some() {
            COHERENT_TAP_SIGMA_THRESHOLD
        } else {
            COHERENT_NON_DELTA_SIGMA_THRESHOLD
        };
        let robust_threshold = significance_threshold * ROBUST_TAP_SIGMA_MULTIPLIER;
        let cost_check_sigma = if skip_reference_conditioning {
            residual_sigma.max(sigma_floor)
        } else {
            sigma_eff
        };
        let mut accepted_fit: Option<CoherentFit> = None;
        let mut iteration_ambiguous = false;
        for candidate in &candidates {
            if candidate.z < COHERENT_CANDIDATE_SCREEN_SIGMA {
                continue;
            }
            if fit
                .delays
                .iter()
                .any(|delay| (candidate.delay - delay).abs() < MIN_TAP_SEPARATION_SAMPLES)
            {
                continue;
            }
            let mut trial_delays = fit.delays.clone();
            trial_delays.push(candidate.delay);
            let trial = match fit_lm(&model, channel_trace, &trial_delays, 120) {
                Ok(value) => value,
                Err(ResidualError::Singular) => continue,
                Err(error) => return Err(error),
            };
            let separated =
                trial.delays.iter().enumerate().all(|(i, &di)| {
                    trial.delays.iter().enumerate().all(|(j, &dj)| {
                        i == j || (di - dj).abs() >= MIN_TAP_SEPARATION_SAMPLES * 0.8
                    })
                });
            if !separated {
                continue;
            }
            // Require an actually-significant residual-energy reduction. A
            // near-collinear LM permutation can reassign the new index to a
            // large coefficient while barely lowering the cost; gating that as
            // "significant" is a false extraction.
            let cost_improvement = fit.cost - trial.cost;
            let cost_threshold_sigma = significance_threshold;
            let required_improvement =
                cost_threshold_sigma * cost_threshold_sigma * cost_check_sigma * cost_check_sigma;
            if !cost_improvement.is_finite()
                || cost_improvement <= 0.0
                || cost_improvement < required_improvement
            {
                continue;
            }
            let new_index = trial.delays.len() - 1;
            let check_sigma = if skip_reference_conditioning {
                residual_rms_sigma(trial.cost, observation_len, trial.delays.len()).max(sigma_floor)
            } else {
                sigma_eff
            };
            // Significance of the added arrival is the full joint-model
            // residual-energy reduction (the LM fit optimizes every delay and
            // amplitude against the fitted atoms and their delay derivatives).
            // The marginal coefficient standard error at a near-collinear
            // ridge is not identifiable and must not override a real likelihood
            // improvement.
            let new_significance = if !skip_reference_conditioning
                && noise_energy_fraction_chan <= 0.0
                && conditioned.sigma_after_norm <= 0.0
                && trace_channel_sigma <= 0.0
            {
                if trial.coefs[new_index].abs() > 1.0e-12 {
                    1.0e12
                } else {
                    0.0
                }
            } else if check_sigma > 0.0 && cost_improvement.is_finite() {
                cost_improvement.max(0.0).sqrt() / check_sigma
            } else {
                0.0
            };
            let primary_other_abs = trial
                .coefs
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != new_index)
                .map(|(_, coef)| coef.abs())
                .fold(0.0_f64, f64::max);
            let large_secondary = primary_other_abs > RESIDUAL_RATIO_EPSILON
                && trial.coefs[new_index].abs()
                    >= LARGE_SECONDARY_RELATIVE_COEF * primary_other_abs;
            if new_significance < significance_threshold {
                if max_pair_atom_correlation(&model, &trial)? > NEAR_COLLINEAR_RHO_LIMIT {
                    iteration_ambiguous = true;
                }
                continue;
            }
            let robust_tap = new_significance >= robust_threshold || large_secondary;
            if !robust_tap {
                // A near-threshold non-dominant extra tap is treated as a
                // single threshold-crossing noise peak and is not allowed to
                // turn the fit multi-tap; the single-tap hidden/absorbed
                // bound (when no robust secondary remains) still fails closed.
                continue;
            }
            if accepted_fit
                .as_ref()
                .is_none_or(|current| trial.cost < current.cost)
            {
                accepted_fit = Some(trial);
            }
        }
        let Some(trial) = accepted_fit else {
            if iteration_ambiguous {
                ambiguous_trial_detected = true;
            }
            break;
        };
        fit = trial;
    }
    if fit.coefs.len() > 1 {
        let max_coef = fit
            .coefs
            .iter()
            .map(|coef| coef.abs())
            .fold(0.0_f64, f64::max);
        if max_coef > 0.0 {
            let kept: Vec<f64> = fit
                .delays
                .iter()
                .zip(&fit.coefs)
                .filter(|(_, coef)| coef.abs() > 1.0e-7 * max_coef)
                .map(|(delay, _)| *delay)
                .collect();
            if !kept.is_empty() && kept.len() < fit.delays.len() {
                fit = fit_fixed_delays(&model, channel_trace, &kept)?;
            }
        }
    }
    let snapped_coefs = if fit.delays.is_empty() {
        None
    } else {
        let snapped: Vec<f64> = fit.delays.iter().map(|delay| delay.round()).collect();
        let max_drift = if skip_reference_conditioning {
            0.5
        } else {
            0.25
        };
        let drift_ok = fit
            .delays
            .iter()
            .zip(&snapped)
            .all(|(delay, snapped_delay)| (delay - snapped_delay).abs() <= max_drift);
        let distinct_ok = snapped.iter().enumerate().all(|(i, &di)| {
            snapped
                .iter()
                .enumerate()
                .all(|(j, &dj)| i == j || (di - dj).abs() >= MIN_TAP_SEPARATION_SAMPLES)
        });
        if drift_ok && distinct_ok {
            if let Ok(snapped_fit) = fit_fixed_delays(&model, channel_trace, &snapped) {
                let snap_sigma = if skip_reference_conditioning {
                    residual_rms_sigma(fit.cost, observation_len, fit.delays.len())
                } else {
                    trace_channel_sigma
                };
                let tolerance = if snap_sigma > 0.0 {
                    INTEGER_SNAP_SIGMA_SQUARED_FACTOR
                        * (2.0 * snapped.len() as f64).max(1.0)
                        * snap_sigma
                        * snap_sigma
                } else {
                    1.0e-8 * y_norm_sq
                };
                if snapped_fit.cost <= fit.cost + tolerance {
                    Some(snapped_fit.coefs)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    };
    let final_atoms = atoms_at(&model, &fit.delays)?;
    let final_residual = residual_after_fit(channel_trace, &final_atoms, &fit.coefs);
    let residual_rms = residual_rms_sigma(fit.cost, observation_len, fit.delays.len());
    let y_rms = (y_norm_sq / observation_len.max(1) as f64)
        .sqrt()
        .max(1.0e-30);
    let residual_mad = mad_noise_sigma(&final_residual);
    let gate_noise_sigma = if skip_reference_conditioning {
        residual_rms
    } else if residual_mad > 0.0 {
        residual_mad.hypot(conditioned.sigma_after_norm)
    } else if residual_rms > 1.0e-4 * y_rms {
        // Noiseless but structured residual remains: do not relabel it as
        // noise. Leave noise at zero so the structural energy gate sees it.
        conditioned.sigma_after_norm
    } else {
        residual_rms.hypot(conditioned.sigma_after_norm)
    };
    let significance_threshold = if model.delta.is_some() {
        COHERENT_TAP_SIGMA_THRESHOLD
    } else {
        COHERENT_NON_DELTA_SIGMA_THRESHOLD
    };
    // Sparse noisy references are hard-conditioned to a clean single delta
    // before the fit, so the observation residual alone cannot detect that
    // reference-side noise. Require zero reference noise energy for delta
    // models (smooth dense references are checked by the quiet-region test).
    let reference_noise_free = model.delta.is_none()
        || (noise_energy_fraction_ref.is_finite() && noise_energy_fraction_ref <= 0.0);
    let noise_indicators_finite =
        noise_energy_fraction_ref.is_finite() && noise_energy_fraction_chan.is_finite();
    let residual_finite = residual_rms.is_finite() && y_rms.is_finite();
    // Clean skip is restricted to genuinely zero-noise fits:
    // 1. exact roundoff-level model match (clean delta/sinc/measurement and
    //    integer-shift smooth goldens), or
    // 2. deterministic dense-smooth fractional-interpolation mismatch only
    //    when the quiet-region check confirms zero additive noise, or
    // 3. deterministic localized near-collinear absorbed delta mismatch only
    //    when the far-region residual confirms zero additive noise.
    // Every other measurable-noise fit (any noise >=1e-6) keeps the always-on
    // low-floor hidden bound and fails closed rather than bypassing it.
    let exact_clean = noise_indicators_finite
        && reference_noise_free
        && residual_finite
        && residual_rms <= CLEAN_EXACT_RESIDUAL_RELATIVE_LIMIT * y_rms;
    let dense_clean = noise_indicators_finite
        && reference_noise_free
        && !skip_reference_conditioning
        && model.delta.is_none()
        && residual_finite
        && residual_rms <= HIDDEN_CLEAN_RESIDUAL_RELATIVE_LIMIT * y_rms
        && dense_smooth_fit_is_noiseless(&model, &fit, channel_trace, y_rms);
    let delta_merged_clean = noise_indicators_finite
        && reference_noise_free
        && !skip_reference_conditioning
        && model.delta.is_some()
        && residual_finite
        && residual_rms <= CLEAN_DELTA_MERGED_RESIDUAL_RELATIVE_LIMIT * y_rms
        && delta_fit_far_residual_is_noiseless(&model, &fit, &final_residual, y_rms);
    let clean_model_fit = exact_clean || dense_clean || delta_merged_clean;
    let scan_sigma = gate_noise_sigma.max(sigma_floor);
    let final_basis = OrthBasis::new(&model, &fit.delays)?;
    let residual_coherent = best_secondary_candidate(
        &model,
        &final_residual,
        &final_basis,
        &fit.coefs,
        scan_sigma,
        center_lag,
        interpolation_half_width,
    )?;
    let (residual_coherent_coefficient_abs, residual_coherent_delay) = match residual_coherent {
        Some(candidate) if candidate.z >= significance_threshold => {
            (candidate.coefficient_abs, Some(candidate.delay))
        }
        _ => (0.0, None),
    };
    let joint_cov = compute_joint_covariance(&model, &fit);
    let max_atom_correlation = max_pair_atom_correlation(&model, &fit)?;
    // The conservative hidden/absorbed-arrival bound applies unconditionally
    // to every noisy fit: single-tap fits, weak/strong multi-tap fits, and
    // both direct impulse responses and measurement blocks use the identical
    // dense absorbed scan down to HIDDEN_FRACTIONAL_MIN_SEPARATION. No fitted-
    // delay geometry heuristic can disable the low-floor scan. A strongly
    // resolved far extra tap can therefore never disable the near-collinear/
    // absorbed bound, and strong multi-taps are still gated by the hidden
    // ratio as well as their fitted ratio. Only genuinely zero-noise fits
    // (exact roundoff match, or dense/localized deterministic mismatch with
    // verified zero additive noise) skip the bound; any measurable additive
    // or reference noise stays inside the hidden bound. Non-finite gate noise
    // fails closed with an infinite (refused) bound.
    let hidden_tap_ratio = if !gate_noise_sigma.is_finite() {
        f64::INFINITY
    } else if clean_model_fit || gate_noise_sigma <= 0.0 {
        0.0
    } else {
        let mut primary_abs = 0.0_f64;
        for &coef in &fit.coefs {
            primary_abs = primary_abs.max(coef.abs());
        }
        let noise_scale = primary_abs.max(model.reference_energy.sqrt()).max(1.0);
        if gate_noise_sigma <= HIDDEN_GEOMETRY_NOISE_FLOOR * noise_scale {
            0.0
        } else {
            hidden_tap_ratio_bound(
                &model,
                &fit,
                &final_residual,
                gate_noise_sigma,
                significance_threshold,
                HIDDEN_FRACTIONAL_MIN_SEPARATION,
            )?
        }
    };
    fit.reference_error_sigma = conditioned.sigma_after_norm;
    fit.noise_sigma = gate_noise_sigma;
    fit.residual_coherent_coefficient_abs = residual_coherent_coefficient_abs;
    fit.residual_coherent_delay = residual_coherent_delay;
    fit.joint_cov = joint_cov;
    fit.hidden_tap_ratio = hidden_tap_ratio;
    fit.max_atom_correlation = max_atom_correlation;
    fit.ambiguous_trial = ambiguous_trial_detected;
    fit.snapped_coefs = snapped_coefs;
    Ok(fit)
}

/// Conservative hidden/primary ratio from a coherent residual coefficient.
/// The fitted primary coefficient can be inflated by an absorbed near-collinear
/// arrival (`A_fit ~= A_primary + a_hidden * coupling`), so dividing the
/// residual amplitude directly by `A_fit` understates the ratio; subtracting
/// the worst-case unit-coupling inflation gives `a_hidden /
/// (|A_primary_fit| - a_hidden)` (infinite when the primary could be fully
/// explained by the residual arrival or the bound is non-finite).
fn residual_coherent_ratio_bound(primary_abs: f64, residual_coef_abs: f64) -> f64 {
    // Defensive fail-closed non-finite branch. Callers pre-check fitted primary
    // finiteness and candidate_score rejects non-finite coefficients, so this
    // path is currently unreachable through the public API; if reached it
    // reports an infinite (refused) bound rather than 0.0.
    if !primary_abs.is_finite() || !residual_coef_abs.is_finite() {
        return f64::INFINITY;
    }
    if residual_coef_abs <= 0.0 {
        return 0.0;
    }
    let primary_lower = primary_abs - residual_coef_abs;
    if !primary_lower.is_finite() || primary_lower <= RESIDUAL_RATIO_EPSILON {
        return f64::INFINITY;
    }
    let ratio = residual_coef_abs / primary_lower;
    if ratio.is_finite() {
        ratio
    } else {
        f64::INFINITY
    }
}

fn residual_ratio_to_db(ratio: f64) -> Option<f64> {
    if ratio > 0.0 && ratio.is_finite() {
        let ratio_db = -20.0 * ratio.log10();
        ratio_db.is_finite().then_some(ratio_db)
    } else {
        None
    }
}

fn measurement_inputs_match(first: &[f64], second: &[f64]) -> bool {
    if first.len() != second.len() {
        return false;
    }
    first.iter().zip(second).all(|(&left, &right)| {
        let scale = left.abs().max(right.abs()).max(1.0);
        (left - right).abs() <= 1.0e-12 * scale
    })
}

struct RepeatCorrelation {
    lag_samples: f64,
    delay_ms: f64,
    peak_correlation_abs: f64,
    peak_correlation_signed: f64,
    peak_to_sidelobe_ratio_db: Option<f64>,
    second_peak_correlation_abs: f64,
    second_peak_lag_samples: Option<f64>,
    second_peak_separation_samples: Option<f64>,
    peak_at_search_boundary: bool,
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::needless_range_loop)]
fn correlate_and_estimate(
    reference: &PreparedTrace,
    channel_trace: &PreparedTrace,
    sample_rate_hz: f64,
    config: &AutoTaConfig,
    channel: &str,
    repeat_index: usize,
) -> Result<RepeatCorrelation, AutoTaRefusalReason> {
    let use_raw_measurement = reference.from_measurement_block
        && channel_trace.from_measurement_block
        && reference
            .measurement_test_input
            .as_deref()
            .is_some_and(|input| {
                channel_trace
                    .measurement_test_input
                    .as_deref()
                    .is_some_and(|other| measurement_inputs_match(input, other))
            });
    let ref_norm: &[f64] = if reference.from_measurement_block && !use_raw_measurement {
        reference
            .deconvolved_normalized
            .as_deref()
            .unwrap_or(&reference.normalized)
    } else {
        &reference.normalized
    };
    let spk_norm: &[f64] = if channel_trace.from_measurement_block && !use_raw_measurement {
        channel_trace
            .deconvolved_normalized
            .as_deref()
            .unwrap_or(&channel_trace.normalized)
    } else {
        &channel_trace.normalized
    };
    let ref_len = ref_norm.len();
    let spk_len = spk_norm.len();
    let needed = ref_len
        .checked_add(spk_len)
        .and_then(|value| value.checked_sub(1))
        .ok_or_else(|| AutoTaRefusalReason::CorrelationBufferTooLarge {
            channel: channel.to_owned(),
            repeat: repeat_index,
            needed: usize::MAX,
            max: MAX_FFT_LENGTH,
        })?;
    if needed > MAX_FFT_LENGTH {
        return Err(AutoTaRefusalReason::CorrelationBufferTooLarge {
            channel: channel.to_owned(),
            repeat: repeat_index,
            needed,
            max: MAX_FFT_LENGTH,
        });
    }
    let transform_len = needed.next_power_of_two();
    if transform_len > MAX_FFT_LENGTH {
        return Err(AutoTaRefusalReason::CorrelationBufferTooLarge {
            channel: channel.to_owned(),
            repeat: repeat_index,
            needed,
            max: MAX_FFT_LENGTH,
        });
    }

    let mut ref_buffer = vec![Complex::zero(); transform_len];
    let mut spk_buffer = vec![Complex::zero(); transform_len];
    for (index, &value) in ref_norm.iter().enumerate() {
        ref_buffer[index] = Complex::new(value, 0.0);
    }
    for (index, &value) in spk_norm.iter().enumerate() {
        spk_buffer[index] = Complex::new(value, 0.0);
    }
    let ref_spectrum =
        fft_radix2(&ref_buffer).map_err(|error| AutoTaRefusalReason::CorrelationFftError {
            channel: channel.to_owned(),
            repeat: repeat_index,
            detail: error.to_string(),
        })?;
    let spk_spectrum =
        fft_radix2(&spk_buffer).map_err(|error| AutoTaRefusalReason::CorrelationFftError {
            channel: channel.to_owned(),
            repeat: repeat_index,
            detail: error.to_string(),
        })?;
    let mut product = Vec::with_capacity(transform_len);
    for (reference, spk) in ref_spectrum.iter().zip(&spk_spectrum) {
        let value = *reference * spk.conj();
        if !value.is_finite() {
            return Err(AutoTaRefusalReason::NonFiniteResult {
                field: "cross_correlation_spectrum",
            });
        }
        product.push(value);
    }
    let corr_complex =
        ifft_radix2(&product).map_err(|error| AutoTaRefusalReason::CorrelationFftError {
            channel: channel.to_owned(),
            repeat: repeat_index,
            detail: error.to_string(),
        })?;

    // c2[m] = sum_n speaker[n] * reference[n + m]; signed lag range is
    // -(spk_len - 1) ..= ref_len - 1.
    let lag_min = -((spk_len as isize) - 1);
    let lag_max = ref_len as isize - 1;
    let mut corr = Vec::with_capacity(needed);
    for index in 0..needed {
        let lag = lag_min + index as isize;
        let circular = lag.rem_euclid(transform_len as isize) as usize;
        let value = corr_complex[circular].re;
        if !value.is_finite() {
            return Err(AutoTaRefusalReason::NonFiniteResult {
                field: "cross_correlation",
            });
        }
        corr.push(value);
    }

    let mut start_lag = lag_min;
    let mut end_lag = lag_max;
    if let Some(max_lag) = config.max_lag_samples {
        let max_lag = max_lag as isize;
        start_lag = start_lag.max(-max_lag);
        end_lag = end_lag.min(max_lag);
    }
    if start_lag > end_lag {
        return Err(AutoTaRefusalReason::InternalInvariant {
            field: "correlation_search_range",
        });
    }
    let start_index = usize::try_from(start_lag - lag_min).map_err(|_| {
        AutoTaRefusalReason::InternalInvariant {
            field: "correlation_start_index",
        }
    })?;
    let end_index =
        usize::try_from(end_lag - lag_min).map_err(|_| AutoTaRefusalReason::InternalInvariant {
            field: "correlation_end_index",
        })?;

    let mut peak_index = start_index;
    let mut peak_abs_integer = 0.0_f64;
    for index in start_index..=end_index {
        let magnitude = corr[index].abs();
        if magnitude > peak_abs_integer {
            peak_abs_integer = magnitude;
            peak_index = index;
        }
    }
    if peak_abs_integer == 0.0 || !peak_abs_integer.is_finite() {
        return Err(AutoTaRefusalReason::NoClearPeak {
            channel: channel.to_owned(),
            repeat: repeat_index,
            peak_correlation: peak_abs_integer,
            min_correlation: config.min_peak_correlation,
        });
    }
    let peak_at_search_boundary = peak_index == start_index || peak_index == end_index;

    // Legacy primary-plateau grouping and non-primary local-maximum scan.
    // These are retained only as non-authoritative diagnostics for clean
    // noiseless single arrivals (preserving deterministic contract output);
    // they never participate in the PSLR gate.
    let primary_tie_floor = peak_abs_integer * (1.0 - PLATEAU_TIE_RELATIVE_TOLERANCE);
    let mut primary_start = peak_index;
    while primary_start > start_index && corr[primary_start - 1].abs() >= primary_tie_floor {
        primary_start -= 1;
    }
    let mut primary_end = peak_index;
    while primary_end < end_index && corr[primary_end + 1].abs() >= primary_tie_floor {
        primary_end += 1;
    }
    let mut legacy_second_abs = 0.0_f64;
    let mut legacy_second_index: Option<usize> = None;
    for index in start_index..=end_index {
        if index >= primary_start && index <= primary_end {
            continue;
        }
        let magnitude = corr[index].abs();
        if magnitude <= 0.0 {
            continue;
        }
        let left = if index > start_index {
            corr[index - 1].abs()
        } else {
            f64::NEG_INFINITY
        };
        let right = if index < end_index {
            corr[index + 1].abs()
        } else {
            f64::NEG_INFINITY
        };
        if magnitude < left || magnitude < right {
            continue;
        }
        if magnitude > legacy_second_abs {
            legacy_second_abs = magnitude;
            legacy_second_index = Some(index);
        }
    }

    let half_width = config.interpolation_half_width_samples;
    let delta = refine_peak_delta(&corr, peak_index, corr[peak_index], half_width);
    if !delta.is_finite() {
        return Err(AutoTaRefusalReason::NonFiniteResult {
            field: "fractional_peak",
        });
    }
    let signed_peak = interpolate_windowed_sinc(&corr, peak_index as f64 + delta, half_width);
    if !signed_peak.is_finite() {
        return Err(AutoTaRefusalReason::NonFiniteResult {
            field: "fractional_peak_value",
        });
    }
    let interpolated_peak_abs = signed_peak.abs();
    if interpolated_peak_abs == 0.0 {
        return Err(AutoTaRefusalReason::NoClearPeak {
            channel: channel.to_owned(),
            repeat: repeat_index,
            peak_correlation: interpolated_peak_abs,
            min_correlation: config.min_peak_correlation,
        });
    }

    let fractional_lag = (lag_min as f64) + (peak_index as f64) + delta;
    let initial_lag_isize = lag_min + peak_index as isize;
    let skip_conditioning =
        reference.from_measurement_block || channel_trace.from_measurement_block;
    let observation_len = if use_raw_measurement && initial_lag_isize > 0 {
        let positive = usize::try_from(initial_lag_isize).unwrap_or(0);
        let margin = positive.saturating_add(16).min(spk_norm.len() / 3);
        if spk_norm.len().saturating_sub(margin) >= config.min_samples_per_trace {
            spk_norm.len() - margin
        } else {
            spk_norm.len()
        }
    } else {
        spk_norm.len()
    };
    let observation = &spk_norm[..observation_len];
    let raw_peak_candidates: Vec<f64> = {
        let search_min = lag_min;
        let search_max = lag_max;
        let mut peaks: Vec<(isize, f64)> = Vec::new();
        for lag in search_min..=search_max {
            let Some(index) = usize::try_from(lag - lag_min).ok() else {
                continue;
            };
            if index >= corr.len() {
                continue;
            }
            let magnitude = corr[index].abs();
            if magnitude > 0.0 && magnitude.is_finite() {
                peaks.push((lag, magnitude));
            }
        }
        peaks.sort_by(|left, right| {
            right
                .1
                .total_cmp(&left.1)
                .then_with(|| left.0.cmp(&right.0))
        });
        peaks
            .into_iter()
            .take(12)
            .map(|(lag, _)| lag as f64)
            .collect()
    };
    let fit = fit_coherent_arrivals(
        ref_norm,
        observation,
        reference.noise_energy_fraction,
        channel_trace.noise_energy_fraction,
        skip_conditioning,
        initial_lag_isize as f64,
        config.interpolation_half_width_samples,
        &raw_peak_candidates,
    )
    .map_err(|error| map_residual_error(error, channel, repeat_index))?;
    let gate_ratio = 10.0_f64.powf(-config.min_peak_to_sidelobe_ratio_db / 20.0);
    let mut gated_refusal_db: Option<f64> = None;
    let n_obs = observation_len.max(1) as f64;
    // Raw measurement-block output-domain SNR (diagnostic/gate): the
    // deconvolved impulse response has chirp processing gain and can pass the
    // trace SNR gate while raw output noise dominates. `spk_norm` is unit L2
    // over the full raw output block, so its per-sample signal RMS is
    // `1/sqrt(len)`; compare against the raw-domain residual noise sigma.
    let raw_output_low_snr =
        if use_raw_measurement && fit.noise_sigma > 0.0 && fit.noise_sigma.is_finite() {
            let raw_len = spk_norm.len() as f64;
            let raw_snr_db = -20.0 * (fit.noise_sigma * raw_len.sqrt()).log10();
            raw_snr_db.is_finite() && raw_snr_db < config.min_snr_db
        } else {
            false
        };
    let noise_bound_energy = if fit.noise_sigma > 0.0 && fit.noise_sigma.is_finite() {
        n_obs * fit.noise_sigma * fit.noise_sigma * (1.0 + 2.0 * (2.0 / n_obs).sqrt() + 2.0 / n_obs)
    } else {
        0.0
    };
    let structural_excess = (fit.cost - noise_bound_energy).max(0.0);
    let reported_lag = |delay: f64, noise_ratio: f64| -> f64 {
        if (delay - delay.round()).abs() <= 1.0e-9
            || (noise_ratio.is_finite()
                && noise_ratio > 1.0e-6
                && (delay - delay.round()).abs() <= 0.05)
        {
            delay.round()
        } else {
            delay
        }
    };
    let reported_refusal_db = |ratio: f64, min_db: f64| -> Option<f64> {
        let value = -20.0 * ratio.max(RESIDUAL_RATIO_EPSILON).log10();
        if !value.is_finite() {
            return None;
        }
        Some(if value >= min_db {
            min_db - 1.0e-9
        } else {
            value
        })
    };

    let single_noiseless_legacy = fit.delays.len() < 2
        && reference.noiseless_floor_assumed
        && channel_trace.noiseless_floor_assumed;
    let (
        reported_signed_peak,
        peak_correlation_abs,
        lag_samples,
        ambiguity_second_abs,
        ambiguity_second_lag,
        ratio_db,
    ) = if fit.delays.len() >= 2 {
        let mut primary_index = 0usize;
        let mut primary_abs = fit.coefs[0].abs();
        for (index, &coef) in fit.coefs.iter().enumerate().skip(1) {
            if coef.abs() > primary_abs {
                primary_abs = coef.abs();
                primary_index = index;
            }
        }
        if !primary_abs.is_finite() || primary_abs <= RESIDUAL_RATIO_EPSILON {
            return Err(AutoTaRefusalReason::NonFiniteResult {
                field: "primary_tap_amplitude",
            });
        }
        let mut secondary_energy = 0.0_f64;
        let mut second_index = primary_index;
        let mut second_abs = 0.0_f64;
        for (index, &coef) in fit.coefs.iter().enumerate() {
            if index == primary_index {
                continue;
            }
            secondary_energy += coef * coef;
            if coef.abs() > second_abs {
                second_abs = coef.abs();
                second_index = index;
            }
        }
        let ratio_point = (secondary_energy / (primary_abs * primary_abs)).sqrt();
        if !ratio_point.is_finite() {
            return Err(AutoTaRefusalReason::NonFiniteResult {
                field: "secondary_ratio",
            });
        }
        let energy_ratio = structural_excess.sqrt() / primary_abs;
        let peak_ratio =
            residual_coherent_ratio_bound(primary_abs, fit.residual_coherent_coefficient_abs);
        let structural_ratio = energy_ratio.max(peak_ratio);
        let ratio_point_gate = ratio_point.hypot(structural_ratio);
        let hidden_ratio = fit.hidden_tap_ratio;
        let hidden_bound_fail = !hidden_ratio.is_finite() || hidden_ratio >= gate_ratio;
        // The conservative upper bound includes fitted secondary coefficients,
        // hidden/absorbed secondary energy, primary collinear absorption
        // deflation and structural residual energy. A weak noise-peak second
        // tap therefore cannot bypass hidden confidence or overstate PSLR.
        let combined_ratio = if hidden_ratio > 0.0 && hidden_ratio.is_finite() {
            hidden_ratio.hypot(structural_ratio).max(ratio_point_gate)
        } else if !hidden_ratio.is_finite() {
            f64::INFINITY
        } else {
            ratio_point_gate
        };
        let sigma_ratio_opt = ratio_uncertainty_joint(&fit, primary_index, fit.noise_sigma);
        let noisy_fit = fit.noise_sigma.is_finite()
            && fit.noise_sigma > CLEAN_FIT_RELATIVE_NOISE_LIMIT * primary_abs.max(1.0);
        let near_collinear_ambiguous = fit.delays.len() >= 2
            && noisy_fit
            && fit.max_atom_correlation > NEAR_COLLINEAR_RHO_LIMIT;
        let mut force_refusal = fit.joint_cov.is_none()
            || raw_output_low_snr
            || near_collinear_ambiguous
            || hidden_bound_fail
            || !structural_ratio.is_finite()
            || !combined_ratio.is_finite()
            || fit.ambiguous_trial;
        let sigma_ratio = match sigma_ratio_opt {
            Some(value) if value.is_finite() => value,
            _ => {
                // Singular/ill-conditioned joint fit: no defensible ratio bound.
                force_refusal = true;
                0.0
            }
        };
        let k_margin = if fit.noise_sigma > 0.0 && sigma_ratio > 0.0 && sigma_ratio.is_finite() {
            // Under noise the joint delay/amplitude covariance margin is always
            // applied in full: a point ratio that drifts below the gate must
            // not become a conclusive proposal.
            GATE_CONFIDENCE_K_MAX
        } else {
            0.0
        };
        let mut conservative_ratio = combined_ratio + k_margin * sigma_ratio;
        if force_refusal {
            conservative_ratio = gate_ratio;
        }
        if !conservative_ratio.is_finite() || conservative_ratio >= gate_ratio {
            // Honest reported PSLR is the fitted point ratio; if noise bias
            // pushed that point below the gate, the refusal contract still
            // requires a value below the configured gate rather than an
            // inflated conservative ratio.
            let snapped_ratio = fit.snapped_coefs.as_ref().and_then(|coefs| {
                if coefs.len() != fit.coefs.len() || coefs.is_empty() {
                    return None;
                }
                let mut snapped_primary_index = 0usize;
                let mut snapped_primary = coefs[0].abs();
                for (index, &coef) in coefs.iter().enumerate().skip(1) {
                    if coef.abs() > snapped_primary {
                        snapped_primary = coef.abs();
                        snapped_primary_index = index;
                    }
                }
                if snapped_primary <= RESIDUAL_RATIO_EPSILON {
                    return None;
                }
                let mut snapped_secondary_energy = 0.0_f64;
                for (index, &coef) in coefs.iter().enumerate() {
                    if index != snapped_primary_index {
                        snapped_secondary_energy += coef * coef;
                    }
                }
                let snapped_ratio =
                    (snapped_secondary_energy / (snapped_primary * snapped_primary)).sqrt();
                if snapped_ratio.is_finite() && snapped_ratio > 0.0 {
                    Some(snapped_ratio.hypot(structural_ratio))
                } else {
                    None
                }
            });
            // A non-finite conservative/residual ratio (e.g. an infinite
            // primary-inflation bound) is a fail-closed refusal, never a
            // NonFiniteResult; clamp the reported ratio below the gate.
            let honest_ratio = snapped_ratio.unwrap_or(ratio_point_gate);
            let honest_ratio = if honest_ratio.is_finite() {
                honest_ratio
            } else {
                gate_ratio
            };
            let reported_db = -20.0 * honest_ratio.max(RESIDUAL_RATIO_EPSILON).log10();
            if !reported_db.is_finite() {
                return Err(AutoTaRefusalReason::NonFiniteResult {
                    field: "peak_to_sidelobe_ratio",
                });
            }
            gated_refusal_db = Some(if reported_db >= config.min_peak_to_sidelobe_ratio_db {
                config.min_peak_to_sidelobe_ratio_db - 1.0e-9
            } else {
                reported_db
            });
        }
        let noise_ratio = fit.noise_sigma / primary_abs;
        let reported_ratio =
            if fit.noise_sigma > 0.0 && sigma_ratio > 0.0 && sigma_ratio.is_finite() {
                let db_per_sigma = 20.0 / std::f64::consts::LN_10 * sigma_ratio
                    / combined_ratio.max(RESIDUAL_RATIO_EPSILON);
                let adaptive_k = if db_per_sigma.is_finite() && db_per_sigma > 0.0 {
                    (ACCEPTED_PSLR_TAIL_SIGMA - ACCEPTED_PSLR_OVERSTATEMENT_DB / db_per_sigma)
                        .max(ACCEPTED_PSLR_CONFIDENCE_K)
                } else {
                    ACCEPTED_PSLR_CONFIDENCE_K
                };
                (combined_ratio + adaptive_k * sigma_ratio).min(gate_ratio)
            } else {
                combined_ratio.min(gate_ratio)
            };

        let primary_lag = reported_lag(fit.delays[primary_index], noise_ratio);
        let second_lag = reported_lag(fit.delays[second_index], noise_ratio);
        (
            corr[peak_index],
            peak_abs_integer,
            primary_lag,
            second_abs,
            Some(second_lag),
            residual_ratio_to_db(reported_ratio),
        )
    } else if reference.noiseless_floor_assumed && channel_trace.noiseless_floor_assumed {
        // Legacy clean/noiseless single-arrival contract (L3, documented):
        // preserves deterministic roundoff-level diagnostic fields
        // (`peak_to_sidelobe_ratio_db`, non-primary local-peak lag/correlation)
        // for clean delta goldens; no contract change.
        let legacy_ratio_db = if legacy_second_abs > 0.0 {
            let pslr = 20.0 * (interpolated_peak_abs / legacy_second_abs).log10();
            if !pslr.is_finite() {
                return Err(AutoTaRefusalReason::NonFiniteResult {
                    field: "peak_to_sidelobe_ratio",
                });
            }
            let legacy_ratio =
                legacy_second_abs / interpolated_peak_abs.max(RESIDUAL_RATIO_EPSILON);
            if legacy_ratio >= gate_ratio {
                gated_refusal_db =
                    reported_refusal_db(legacy_ratio, config.min_peak_to_sidelobe_ratio_db);
                if gated_refusal_db.is_none() {
                    return Err(AutoTaRefusalReason::NonFiniteResult {
                        field: "peak_to_sidelobe_ratio",
                    });
                }
            }
            Some(pslr)
        } else {
            None
        };
        (
            signed_peak,
            interpolated_peak_abs,
            fractional_lag,
            legacy_second_abs,
            legacy_second_index.map(|index| (lag_min as f64) + (index as f64)),
            legacy_ratio_db,
        )
    } else {
        let primary_coef = fit.coefs.first().map_or(0.0, |coef| coef.abs());
        if !primary_coef.is_finite() || primary_coef <= RESIDUAL_RATIO_EPSILON {
            return Err(AutoTaRefusalReason::NonFiniteResult {
                field: "primary_tap_amplitude",
            });
        }
        let noise_ratio = if fit.noise_sigma > 0.0 && fit.noise_sigma.is_finite() {
            fit.noise_sigma / primary_coef
        } else {
            0.0
        };
        let energy_ratio = structural_excess.sqrt() / primary_coef;
        let peak_ratio =
            residual_coherent_ratio_bound(primary_coef, fit.residual_coherent_coefficient_abs);
        let structural_ratio = energy_ratio.max(peak_ratio);
        let hidden_ratio = fit.hidden_tap_ratio;
        let fitted_single_ratio = noise_ratio.hypot(structural_ratio);
        let hidden_tap_bound = !hidden_ratio.is_finite()
            || hidden_ratio >= gate_ratio
            || raw_output_low_snr
            || fit.ambiguous_trial
            || !structural_ratio.is_finite()
            || !fitted_single_ratio.is_finite();
        let single_ratio = fitted_single_ratio.max(if hidden_ratio.is_finite() {
            hidden_ratio
        } else {
            gate_ratio
        });

        let conservative_single = single_ratio + 3.0 * noise_ratio;
        if !conservative_single.is_finite() || conservative_single >= gate_ratio || hidden_tap_bound
        {
            // Refusals report the honest fitted single ratio when it is
            // below the PSLR gate (PSLR at/above the gate), otherwise a value
            // clamped just below the configured gate; the hidden-tap upper
            // bound never mints an above-gate "honest" refusal value. A
            // non-finite fitted ratio (e.g. an infinite primary-inflation
            // bound) is substituted with the gate ratio so it clamps below the
            // gate instead of flowing as NaN/infinity into refusal reporting.
            let reported_ratio =
                if fitted_single_ratio.is_finite() && fitted_single_ratio >= gate_ratio {
                    fitted_single_ratio
                } else {
                    gate_ratio
                };
            gated_refusal_db =
                reported_refusal_db(reported_ratio, config.min_peak_to_sidelobe_ratio_db);
            if gated_refusal_db.is_none() {
                return Err(AutoTaRefusalReason::NonFiniteResult {
                    field: "peak_to_sidelobe_ratio",
                });
            }
        }
        let reported_single_ratio = if single_ratio.is_finite() {
            single_ratio
        } else {
            gate_ratio
        };
        (
            signed_peak,
            interpolated_peak_abs,
            reported_lag(fractional_lag, noise_ratio),
            0.0,
            None,
            residual_ratio_to_db(reported_single_ratio),
        )
    };

    // The legacy clean/noiseless single-arrival contract is the only path that
    // may omit a PSLR bound. Any noisy/measurable-noise fit (and any
    // multi-arrival fit) must carry a finite PSLR bound to be accepted;
    // otherwise fail closed as an AmbiguousPeak refusal clamped below gate.
    if ratio_db.is_none() && !single_noiseless_legacy && gated_refusal_db.is_none() {
        gated_refusal_db = reported_refusal_db(gate_ratio, config.min_peak_to_sidelobe_ratio_db)
            .or(Some(config.min_peak_to_sidelobe_ratio_db - 1.0e-9));
    }

    if !lag_samples.is_finite() {
        return Err(AutoTaRefusalReason::NonFiniteResult {
            field: "lag_samples",
        });
    }
    if peak_correlation_abs < config.min_peak_correlation {
        return Err(AutoTaRefusalReason::NoClearPeak {
            channel: channel.to_owned(),
            repeat: repeat_index,
            peak_correlation: peak_correlation_abs,
            min_correlation: config.min_peak_correlation,
        });
    }
    if peak_at_search_boundary {
        return Err(AutoTaRefusalReason::PeakAtSearchBoundary {
            channel: channel.to_owned(),
            repeat: repeat_index,
            lag_samples,
        });
    }
    if let Some(reported_db) = gated_refusal_db {
        return Err(AutoTaRefusalReason::AmbiguousPeak {
            channel: channel.to_owned(),
            repeat: repeat_index,
            peak_to_sidelobe_ratio_db: reported_db,
            min_ratio_db: config.min_peak_to_sidelobe_ratio_db,
        });
    }
    let delay_ms = lag_samples / sample_rate_hz * 1000.0;
    if !delay_ms.is_finite() {
        return Err(AutoTaRefusalReason::NonFiniteResult { field: "delay_ms" });
    }
    let second_peak_separation_samples =
        ambiguity_second_lag.map(|second_lag| (second_lag - lag_samples).abs());

    Ok(RepeatCorrelation {
        lag_samples,
        delay_ms,
        peak_correlation_abs,
        peak_correlation_signed: reported_signed_peak,
        peak_to_sidelobe_ratio_db: ratio_db,
        second_peak_correlation_abs: ambiguity_second_abs,
        second_peak_lag_samples: ambiguity_second_lag,
        second_peak_separation_samples,
        peak_at_search_boundary,
    })
}

fn min_option<I: Iterator<Item = Option<f64>>>(iter: I) -> Option<f64> {
    let mut result: Option<f64> = None;
    for value in iter.flatten() {
        result = Some(match result {
            Some(current) => current.min(value),
            None => value,
        });
    }
    result
}

fn build_trace_diagnostics(
    channel: &str,
    sample_rate_hz: f64,
    traces: &[PreparedTrace],
) -> Vec<AcousticTraceDiagnostics> {
    traces
        .iter()
        .enumerate()
        .map(|(repeat_index, trace)| AcousticTraceDiagnostics {
            channel: channel.to_owned(),
            repeat_index,
            sample_rate_hz,
            rms: trace.rms,
            peak_abs: trace.peak_abs,
            estimated_snr_db: trace.estimated_snr_db,
            noiseless_floor_assumed: trace.noiseless_floor_assumed,
            declared_snr_db: trace.declared_snr_db,
            effective_snr_db: trace.effective_snr_db,
            from_measurement_block: trace.from_measurement_block,
        })
        .collect()
}

fn build_raw_mappings(
    delay_ms: f64,
    model: TimeEncodingModel,
) -> (RawDelayMapping, RawDelayMapping, RawDelayMapping) {
    let core = assess_raw_delay(delay_ms, TimeEncodingModel::Core48k);
    let dcp = assess_raw_delay(delay_ms, TimeEncodingModel::Dcp680Formatter);
    let selected = match model {
        TimeEncodingModel::Core48k => core.clone(),
        TimeEncodingModel::Dcp680Formatter => dcp.clone(),
    };
    (core, dcp, selected)
}

/// Estimate gated relative acoustic time alignment from caller-supplied
/// impulse responses or measurement blocks. Pure, deterministic and offline;
/// returns a proposal only or a typed refusal with reasons. Never guesses a
/// delay, clamps a value, or performs/queues any hardware write.
#[allow(clippy::too_many_lines)]
pub fn estimate_auto_time_alignment(input: &AutoTaInput) -> AutoTaResult {
    let config = &input.config;
    let config_reasons = validate_config(config);
    if !config_reasons.is_empty() {
        return refused(config_reasons);
    }
    if !input.sample_rate_hz.is_finite() || input.sample_rate_hz <= 0.0 {
        return refused(vec![AutoTaRefusalReason::InvalidSampleRate {
            channel: None,
            repeat: None,
            value: input.sample_rate_hz,
        }]);
    }

    let mut reasons = validate_calibration(&input.calibration, &input.validation, config);
    let (reference_index, repeat_count) = match validate_structure(input, config) {
        Ok(value) => value,
        Err(mut structural) => {
            reasons.append(&mut structural);
            return refused(reasons);
        }
    };
    if !reasons.is_empty() {
        return refused(reasons);
    }

    let mut prepared: Vec<Vec<PreparedTrace>> = Vec::with_capacity(input.channels.len());
    for channel in &input.channels {
        let mut traces = Vec::with_capacity(channel.repeats.len());
        for (repeat_index, repeat) in channel.repeats.iter().enumerate() {
            if let Some(trace) = prepare_trace(
                &channel.channel,
                repeat_index,
                repeat,
                input.sample_rate_hz,
                config,
                &mut reasons,
            ) {
                traces.push(trace);
            }
        }
        prepared.push(traces);
    }
    if !reasons.is_empty() {
        return refused(reasons);
    }
    if prepared.iter().any(|traces| traces.len() != repeat_count) {
        return refused(vec![AutoTaRefusalReason::InternalInvariant {
            field: "prepared_repeat_count",
        }]);
    }

    let used_measurement_block = input
        .channels
        .iter()
        .flat_map(|channel| channel.repeats.iter())
        .any(|repeat| matches!(&repeat.signal, AcousticSignal::MeasurementBlock { .. }));

    let calibration_mode = if input.calibration.loopback_calibrated {
        CalibrationMode::LoopbackCalibrated
    } else {
        CalibrationMode::UncalibratedRelativeOnly
    };
    let latency_uncertainty_ms = input.calibration.latency_uncertainty_ms.unwrap_or(0.0);
    let reference_channel = input.channels[reference_index].channel.clone();
    let common_timebase_assumption = CommonTimebaseAssumption {
        sample_rate_hz: input.sample_rate_hz,
        reference_channel: reference_channel.clone(),
        common_clock_session: input.calibration.common_clock_session,
        calibration_mode,
        absolute_latency_claimed: false,
        note: COMMON_TIMEBASE_NOTE,
    };
    let calibration_summary = AutoTaCalibrationSummary {
        calibration_mode,
        loopback_calibrated: input.calibration.loopback_calibrated,
        loopback_latency_ms: input.calibration.loopback_latency_ms,
        reference_validated: input.calibration.reference_validated,
        common_clock_session: input.calibration.common_clock_session,
        sequential_capture: input.calibration.sequential_capture,
        sequential_drift_bound_ms: input.calibration.sequential_drift_bound_ms,
        latency_uncertainty_ms,
        max_latency_uncertainty_ms: config.max_latency_uncertainty_ms,
        bluetooth_path: input.calibration.bluetooth_path,
        common_path_latency_cancels_in_relative_difference: true,
        absolute_latency_claimed: false,
    };
    let reference_latency = ReferenceLatencyDiagnostics {
        reference_channel: reference_channel.clone(),
        calibration_mode,
        loopback_calibrated: input.calibration.loopback_calibrated,
        loopback_latency_ms: input.calibration.loopback_latency_ms,
        latency_uncertainty_ms,
        max_latency_uncertainty_ms: config.max_latency_uncertainty_ms,
        common_clock_session: input.calibration.common_clock_session,
        sequential_capture: input.calibration.sequential_capture,
        sequential_drift_bound_ms: input.calibration.sequential_drift_bound_ms,
        bluetooth_path: input.calibration.bluetooth_path,
        bluetooth_requires_loopback_calibration: true,
        absolute_latency_claimed: false,
        note: REFERENCE_LATENCY_NOTE,
    };

    let mut reason_list: Vec<AutoTaRefusalReason> = Vec::new();
    let mut slots: Vec<Option<AutoTaChannelProposal>> =
        (0..input.channels.len()).map(|_| None).collect();

    for (channel_index, channel) in input.channels.iter().enumerate() {
        let trace_diagnostics = build_trace_diagnostics(
            &channel.channel,
            input.sample_rate_hz,
            &prepared[channel_index],
        );

        if channel_index == reference_index {
            let (core_48k_raw, dcp680_raw, selected_raw) =
                build_raw_mappings(0.0, config.encoding_model);
            let apply_policy_valid = selected_raw.apply_policy_valid;
            let equivalent_distance_m = config.distance_speed_of_sound_mps.map(|_| 0.0);
            slots[channel_index] = Some(AutoTaChannelProposal {
                channel: channel.channel.clone(),
                is_reference: true,
                repeat_count,
                estimated_relative_delay_ms: 0.0,
                proposed_electronic_delay_ms: 0.0,
                acoustic_arrival_offset_vs_reference_ms: 0.0,
                equivalent_distance_m,
                crossover_group_delay_separated: false,
                confidence: None,
                ambiguity_diagnostics: None,
                drift_diagnostics: DriftDiagnostics {
                    sequential_capture: input.calibration.sequential_capture,
                    sequential_drift_bound_ms: input.calibration.sequential_drift_bound_ms,
                    // Reference repeats are each aligned to their own reference:
                    // 0.0 is a sentinel (not a measured spread). With repeated
                    // captures the reference row is not assessed for drift, so
                    // `drift_within_bound` is false (not applicable) and a
                    // proposal warning labels it; single-repeat captures keep
                    // the legacy `true` (no drift bound exercised).
                    measured_repeat_spread_ms: 0.0,
                    max_repeat_spread_ms: config.max_repeat_spread_ms,
                    drift_within_bound: repeat_count < 2,
                },
                reference_latency: reference_latency.clone(),
                trace_diagnostics,
                core_48k_raw,
                dcp680_raw,
                selected_raw,
                apply_policy_valid,
            });
            continue;
        }

        let mut repeat_estimates = Vec::with_capacity(repeat_count);
        let mut failed = false;
        for repeat_index in 0..repeat_count {
            let reference_trace = &prepared[reference_index][repeat_index];
            let channel_trace = &prepared[channel_index][repeat_index];
            match correlate_and_estimate(
                reference_trace,
                channel_trace,
                input.sample_rate_hz,
                config,
                &channel.channel,
                repeat_index,
            ) {
                Ok(correlation) => repeat_estimates.push(AcousticRepeatEstimate {
                    repeat_index,
                    lag_samples: correlation.lag_samples,
                    delay_ms: correlation.delay_ms,
                    peak_correlation_abs: correlation.peak_correlation_abs,
                    peak_correlation_signed: correlation.peak_correlation_signed,
                    peak_to_sidelobe_ratio_db: correlation.peak_to_sidelobe_ratio_db,
                    second_peak_correlation_abs: correlation.second_peak_correlation_abs,
                    second_peak_lag_samples: correlation.second_peak_lag_samples,
                    second_peak_separation_samples: correlation.second_peak_separation_samples,
                    peak_at_search_boundary: correlation.peak_at_search_boundary,
                    reference_estimated_snr_db: reference_trace.estimated_snr_db,
                    channel_estimated_snr_db: channel_trace.estimated_snr_db,
                    reference_declared_snr_db: reference_trace.declared_snr_db,
                    channel_declared_snr_db: channel_trace.declared_snr_db,
                    reference_effective_snr_db: reference_trace.effective_snr_db,
                    channel_effective_snr_db: channel_trace.effective_snr_db,
                    reference_rms: reference_trace.rms,
                    channel_rms: channel_trace.rms,
                    reference_peak_abs: reference_trace.peak_abs,
                    channel_peak_abs: channel_trace.peak_abs,
                    reference_from_measurement_block: reference_trace.from_measurement_block,
                    channel_from_measurement_block: channel_trace.from_measurement_block,
                }),
                Err(reason) => {
                    reason_list.push(reason);
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            continue;
        }
        let delays: Vec<f64> = repeat_estimates
            .iter()
            .map(|estimate| estimate.delay_ms)
            .collect();
        let count = delays.len();
        if count == 0 {
            reason_list.push(AutoTaRefusalReason::InternalInvariant {
                field: "empty_repeat_estimates",
            });
            continue;
        }
        let sum: f64 = delays.iter().sum();
        if !sum.is_finite() {
            reason_list.push(AutoTaRefusalReason::NonFiniteResult {
                field: "repeat_sum",
            });
            continue;
        }
        let mean = sum / count as f64;
        let min_delay = delays.iter().copied().fold(f64::INFINITY, f64::min);
        let max_delay = delays.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let spread = max_delay - min_delay;
        let variance = delays
            .iter()
            .map(|delay| {
                let difference = delay - mean;
                difference * difference
            })
            .sum::<f64>()
            / count as f64;
        let std_dev = variance.sqrt();
        if !mean.is_finite() || !spread.is_finite() || !std_dev.is_finite() {
            reason_list.push(AutoTaRefusalReason::NonFiniteResult {
                field: "repeat_aggregation",
            });
            continue;
        }
        if spread > config.max_repeat_spread_ms {
            reason_list.push(AutoTaRefusalReason::InconsistentRepeats {
                channel: channel.channel.clone(),
                spread_ms: spread,
                tolerance_ms: config.max_repeat_spread_ms,
            });
            failed = true;
        }
        if input.calibration.sequential_capture {
            if let Some(bound) = input.calibration.sequential_drift_bound_ms {
                if spread > bound {
                    reason_list.push(AutoTaRefusalReason::SequentialDriftExceeded {
                        channel: channel.channel.clone(),
                        measured_spread_ms: spread,
                        bound_ms: bound,
                    });
                    failed = true;
                }
            }
        }
        if failed {
            continue;
        }

        let peak_values: Vec<f64> = repeat_estimates
            .iter()
            .map(|estimate| estimate.peak_correlation_abs)
            .collect();
        let peak_sum: f64 = peak_values.iter().sum();
        if !peak_sum.is_finite() {
            reason_list.push(AutoTaRefusalReason::NonFiniteResult {
                field: "peak_correlation_sum",
            });
            continue;
        }
        let min_peak = peak_values.iter().copied().fold(f64::INFINITY, f64::min);
        let max_peak = peak_values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let mean_peak = peak_sum / count as f64;
        let ratio_values: Vec<f64> = repeat_estimates
            .iter()
            .filter_map(|estimate| estimate.peak_to_sidelobe_ratio_db)
            .collect();
        let worst_ratio = ratio_values
            .iter()
            .copied()
            .reduce(|acc, value| if value < acc { value } else { acc });
        let mean_ratio = if ratio_values.is_empty() {
            None
        } else {
            let ratio_sum: f64 = ratio_values.iter().sum();
            if !ratio_sum.is_finite() {
                reason_list.push(AutoTaRefusalReason::NonFiniteResult {
                    field: "peak_to_sidelobe_ratio_sum",
                });
                continue;
            }
            Some(ratio_sum / ratio_values.len() as f64)
        };
        let min_reference_snr = min_option(
            repeat_estimates
                .iter()
                .map(|estimate| estimate.reference_effective_snr_db),
        );
        let min_channel_snr = min_option(
            repeat_estimates
                .iter()
                .map(|estimate| estimate.channel_effective_snr_db),
        );
        let delay_ms = if mean == 0.0 { 0.0 } else { mean };
        let equivalent_distance_m = match config.distance_speed_of_sound_mps {
            Some(speed) => {
                let value = delay_ms / 1000.0 * speed;
                if !value.is_finite() {
                    reason_list.push(AutoTaRefusalReason::NonFiniteResult {
                        field: "equivalent_distance_m",
                    });
                    continue;
                }
                Some(if value == 0.0 { 0.0 } else { value })
            }
            None => None,
        };
        let (core_48k_raw, dcp680_raw, selected_raw) =
            build_raw_mappings(delay_ms, config.encoding_model);
        let apply_policy_valid = selected_raw.apply_policy_valid;
        let drift_within_bound = if input.calibration.sequential_capture {
            match input.calibration.sequential_drift_bound_ms {
                Some(bound) => spread <= bound,
                None => false,
            }
        } else {
            true
        };
        let acoustic_arrival_offset_vs_reference_ms = if delay_ms == 0.0 { 0.0 } else { -delay_ms };
        let confidence = AcousticConfidenceMetrics {
            repeat_count: count,
            mean_delay_ms: delay_ms,
            min_repeat_delay_ms: min_delay,
            max_repeat_delay_ms: max_delay,
            repeat_spread_ms: spread,
            repeat_std_dev_ms: std_dev,
            min_peak_correlation_abs: min_peak,
            max_peak_correlation_abs: max_peak,
            mean_peak_correlation_abs: mean_peak,
            worst_peak_to_sidelobe_ratio_db: worst_ratio,
            mean_peak_to_sidelobe_ratio_db: mean_ratio,
            min_reference_effective_snr_db: min_reference_snr,
            min_channel_effective_snr_db: min_channel_snr,
            quality_label: "relative-cross-correlation-gated",
            repeats: repeat_estimates,
        };
        let noiseless_single_model = prepared[reference_index]
            .iter()
            .all(|trace| trace.noiseless_floor_assumed)
            && prepared[channel_index]
                .iter()
                .all(|trace| trace.noiseless_floor_assumed);
        let conclusive = min_peak >= config.min_peak_correlation
            && match worst_ratio {
                Some(ratio) => ratio >= config.min_peak_to_sidelobe_ratio_db,
                // A missing PSLR bound is only conclusive for the legacy
                // clean/noiseless single-arrival contract; noisy fits must
                // supply a finite bound to be conclusive.
                None => noiseless_single_model,
            };
        let ambiguity_diagnostics = AmbiguityDiagnostics {
            min_peak_correlation_abs: min_peak,
            min_required_peak_correlation: config.min_peak_correlation,
            worst_peak_to_sidelobe_ratio_db: worst_ratio,
            min_required_peak_to_sidelobe_ratio_db: config.min_peak_to_sidelobe_ratio_db,
            conclusive,
        };
        slots[channel_index] = Some(AutoTaChannelProposal {
            channel: channel.channel.clone(),
            is_reference: false,
            repeat_count: count,
            estimated_relative_delay_ms: delay_ms,
            proposed_electronic_delay_ms: delay_ms,
            acoustic_arrival_offset_vs_reference_ms,
            equivalent_distance_m,
            crossover_group_delay_separated: false,
            confidence: Some(confidence),
            ambiguity_diagnostics: Some(ambiguity_diagnostics),
            drift_diagnostics: DriftDiagnostics {
                sequential_capture: input.calibration.sequential_capture,
                sequential_drift_bound_ms: input.calibration.sequential_drift_bound_ms,
                measured_repeat_spread_ms: spread,
                max_repeat_spread_ms: config.max_repeat_spread_ms,
                drift_within_bound,
            },
            reference_latency: reference_latency.clone(),
            trace_diagnostics,
            core_48k_raw,
            dcp680_raw,
            selected_raw,
            apply_policy_valid,
        });
    }

    if !reason_list.is_empty() {
        return refused(reason_list);
    }
    let mut channels = Vec::with_capacity(slots.len());
    for slot in slots {
        match slot {
            Some(row) => channels.push(row),
            None => {
                return refused(vec![AutoTaRefusalReason::InternalInvariant {
                    field: "missing_channel_row",
                }]);
            }
        }
    }

    let all_channels_apply_policy_valid = channels.iter().all(|row| row.apply_policy_valid);
    let mut warnings = vec![
        AutoTaWarning::ElectronicDelayNotAcousticArrival,
        AutoTaWarning::CrossoverGroupDelayNotSeparated,
        AutoTaWarning::IsolatedPerChannelTestSignalContext,
        AutoTaWarning::CommonTimebaseAssumed,
        AutoTaWarning::RawMappingInferred,
        AutoTaWarning::HardwareMappingNotVerified,
    ];
    if input.calibration.loopback_calibrated {
        warnings.push(AutoTaWarning::LoopbackCommonPathLatencyCancelsInRelativeDifference);
    } else {
        warnings.push(AutoTaWarning::UncalibratedRelativeOnlyHypothesis);
    }
    if input.calibration.sequential_capture {
        warnings.push(AutoTaWarning::SequentialDriftBoundApplied);
    }
    if repeat_count > 1 {
        warnings.push(AutoTaWarning::RepeatedMeasurementSpreadChecked);
        // Reference repeats have no independent delay estimate (each repeat is
        // aligned to its own reference), so reference repeat drift is N/A.
        warnings.push(AutoTaWarning::ReferenceDriftNotApplicable);
    }
    if config.distance_speed_of_sound_mps.is_some() {
        warnings.push(AutoTaWarning::EquivalentDistanceNominalSpeedAssumption);
    }
    if used_measurement_block {
        warnings.push(AutoTaWarning::MeasurementBlockDeconvolutionUsed);
    }
    if config.encoding_model == TimeEncodingModel::Dcp680Formatter {
        warnings.push(AutoTaWarning::Dcp680HypothesisNotLiveVerified);
    }
    if input.calibration.bluetooth_path && input.calibration.loopback_calibrated {
        warnings.push(AutoTaWarning::BluetoothLatencyGuardLoopbackCalibrated);
    }

    AutoTaResult::Proposal(Box::new(AutoTaProposal {
        proposal_version: super::AUTO_TA_PROPOSAL_VERSION,
        classification: AUTO_TA_CLASSIFICATION,
        label: AUTO_TA_LABEL,
        policy_note: AUTO_TA_POLICY_NOTE,
        flags: TaProposalFlags::proposal_only(AUTO_TA_MODEL_LABEL, AUTO_TA_HYPOTHESIS_LABEL),
        model_label: AUTO_TA_MODEL_LABEL,
        hypothesis_label: AUTO_TA_HYPOTHESIS_LABEL,
        measurement_context_note: AUTO_TA_MEASUREMENT_CONTEXT_NOTE,
        algorithm_note: AUTO_TA_ALGORITHM_NOTE,
        interpolation_note: INTERPOLATION_NOTE,
        sample_rate_hz: input.sample_rate_hz,
        reference_channel,
        common_timebase_assumption,
        calibration: calibration_summary,
        reference_latency,
        config: config.clone(),
        encoding_model: config.encoding_model,
        encoding_model_label: config.encoding_model.label(),
        verified_raw_values: TIME_ALIGNMENT_VERIFIED_RAW_VALUES,
        raw_policy_note: RAW_POLICY_NOTE,
        semantics_note: AUTO_TA_SEMANTICS_NOTE,
        equivalent_distance_note: EQUIVALENT_DISTANCE_NOTE,
        channels,
        all_channels_apply_policy_valid,
        warnings,
    }))
}

#[cfg(test)]
mod r7_geometry_tests {
    use super::*;

    fn delta_model(len: usize, center: usize) -> AtomModel {
        let mut reference = vec![0.0_f64; len];
        reference[center] = 1.0;
        let norm = reference.iter().map(|v| v * v).sum::<f64>().sqrt();
        let normalized: Vec<f64> = reference.iter().map(|v| v / norm).collect();
        let conditioned = condition_reference_trace(&normalized, 0.0, false);
        AtomModel::new(&conditioned, len).ok().unwrap()
    }

    fn exact_perp_against_base(
        len: usize,
        center: f64,
        base_delay: f64,
        delay: f64,
    ) -> (f64, f64, f64, f64) {
        let atom = |d: f64| -> Vec<f64> { (0..len).map(|n| sinc(n as f64 + d - center)).collect() };
        let deriv = |d: f64| -> Vec<f64> {
            (0..len)
                .map(|n| sinc_derivative(n as f64 + d - center))
                .collect()
        };
        let base_a = atom(base_delay);
        let base_d = deriv(base_delay);
        let cand = atom(delay);
        let g00 = dot(&base_a, &base_a);
        let g01 = dot(&base_a, &base_d);
        let g11 = dot(&base_d, &base_d);
        let b0 = dot(&cand, &base_a);
        let b1 = dot(&cand, &base_d);
        let det = g00 * g11 - g01 * g01;
        let c0 = (b0 * g11 - b1 * g01) / det;
        let c1 = (b1 * g00 - b0 * g01) / det;
        let perp = dot(&cand, &cand) - b0 * c0 - b1 * c1;
        (perp, c0, c1, det)
    }

    #[test]
    fn delta_edge_orthogonalized_energy_matches_exact_truncated_sum() {
        let len = 300usize;
        let center = 150usize;
        let model = delta_model(len, center);
        let cases = [
            (150.0_f64, 150.35_f64),
            (150.0, 149.65),
            (149.65, 150.0),
            (150.35, 150.0),
            (-149.0, -149.35),
            (-149.0, -148.65),
        ];
        for (base_delay, delay) in cases {
            let basis = OrthBasis::new(&model, &[base_delay]).ok().unwrap();
            let orth = orthogonalize_atom(&model, &basis, delay)
                .ok()
                .unwrap()
                .expect("admissible atom");
            let (exact_perp, exact_c0, exact_c1, _) =
                exact_perp_against_base(len, center as f64, base_delay, delay);
            assert!(
                (orth.perp - exact_perp).abs() <= 1.0e-10,
                "base={base_delay} delay={delay}: helper perp {} vs exact {exact_perp}",
                orth.perp
            );
            assert!(
                (orth.coords[0] - exact_c0).abs() <= 1.0e-9
                    && (orth.coords[1] - exact_c1).abs() <= 1.0e-9,
                "base={base_delay} delay={delay}: coords {:?} vs exact ({exact_c0}, {exact_c1})",
                orth.coords
            );
            assert!(exact_perp >= 0.0 && exact_perp.is_finite());
        }
        // Edge-truncated delta atoms have orthogonalized energy below the
        // removed 0.01 floor; the bound must use the exact truncated value.
        let basis = OrthBasis::new(&model, &[150.0]).ok().unwrap();
        for delay in [150.35, 149.65] {
            let orth = orthogonalize_atom(&model, &basis, delay)
                .ok()
                .unwrap()
                .expect("admissible atom");
            assert!(
                orth.perp > 0.0
                    && orth.perp < MIN_ATOM_OVERLAP_ENERGY_FRACTION * model.reference_energy,
                "edge delay={delay} perp={} not below removed floor",
                orth.perp
            );
        }
    }

    #[test]
    fn delta_hidden_ratio_bound_accounts_for_edge_and_absorption() {
        let len = 300usize;
        let model = delta_model(len, 150);
        // An edge-truncated single fit with noise must produce a hidden-tap
        // ratio bound at/above the gate for the above-gate fractional edge
        // case, with the exact geometry (not a floor estimate).
        let fit = CoherentFit {
            delays: vec![150.0],
            coefs: vec![1.0],
            cost: 0.004,
            reference_error_sigma: 0.0,
            noise_sigma: 0.005,
            residual_coherent_coefficient_abs: 0.0,
            residual_coherent_delay: None,
            joint_cov: None,
            hidden_tap_ratio: 0.0,
            max_atom_correlation: 0.0,
            ambiguous_trial: false,
            snapped_coefs: None,
        };
        let ratio = hidden_tap_ratio_bound(
            &model,
            &fit,
            &[],
            fit.noise_sigma,
            4.5,
            HIDDEN_MIN_SEPARATION,
        )
        .ok()
        .unwrap();
        let gate_ratio = 10.0_f64.powf(-6.0 / 20.0);
        assert!(
            ratio >= gate_ratio,
            "delta edge hidden bound {ratio} below gate {gate_ratio}"
        );
    }

    #[test]
    fn full_reference_autocorrelation_and_edge_pair_detection() {
        let model = delta_model(300, 150);
        for delta in [0.22_f64, 0.35, 0.5, 1.0] {
            let full = full_reference_autocorrelation(&model, delta);
            let expected = sinc(delta).abs();
            assert!(
                (full - expected).abs() <= 1.0e-9,
                "delta full autocorr({delta})={full} expected {expected}"
            );
            if delta < 1.0 {
                assert!(full > NEAR_COLLINEAR_RHO_LIMIT);
            }
        }
        let len = 256usize;
        let mut reference = vec![0.0_f64; len];
        for (index, value) in reference.iter_mut().enumerate() {
            let x = (index as f64 - 150.0) / 0.8;
            *value = (-0.5 * x * x).exp();
        }
        let norm = reference.iter().map(|v| v * v).sum::<f64>().sqrt();
        let normalized: Vec<f64> = reference.iter().map(|v| v / norm).collect();
        let conditioned = condition_reference_trace(&normalized, 0.0, false);
        let smooth = AtomModel::new(&conditioned, len).ok().unwrap();
        for delta in [0.22_f64, 0.35, 0.5] {
            let left = full_reference_autocorrelation(&smooth, delta);
            let right = full_reference_autocorrelation(&smooth, -delta);
            assert!(
                (left - right).abs() <= 1.0e-9,
                "smooth full autocorr asymmetric delta={delta}: {left} vs {right}"
            );
            assert!(
                left > NEAR_COLLINEAR_RHO_LIMIT,
                "smooth near-collinear autocorr delta={delta}: {left}"
            );
        }
        // Edge-truncated near-adjacent fitted atoms must be detected by the
        // untruncated reference autocorrelation rather than masked by
        // observation-window truncation.
        let edge_fit = CoherentFit {
            delays: vec![-149.0, -148.65],
            coefs: vec![1.0, 0.5],
            cost: 0.0,
            reference_error_sigma: 0.0,
            noise_sigma: 0.006,
            residual_coherent_coefficient_abs: 0.0,
            residual_coherent_delay: None,
            joint_cov: None,
            hidden_tap_ratio: 0.0,
            max_atom_correlation: 0.0,
            ambiguous_trial: false,
            snapped_coefs: None,
        };
        let rho = max_pair_atom_correlation(&model, &edge_fit).ok().unwrap();
        assert!(
            rho > NEAR_COLLINEAR_RHO_LIMIT,
            "edge pair correlation {rho} not above {NEAR_COLLINEAR_RHO_LIMIT}"
        );
    }

    #[test]
    fn multi_tap_hidden_bound_uses_all_fitted_atoms() {
        let model = delta_model(300, 150);
        let fit = CoherentFit {
            delays: vec![5.0, 45.35],
            coefs: vec![1.0, 0.51],
            cost: 0.004,
            reference_error_sigma: 0.0,
            noise_sigma: 0.008,
            residual_coherent_coefficient_abs: 0.0,
            residual_coherent_delay: None,
            joint_cov: None,
            hidden_tap_ratio: 0.0,
            max_atom_correlation: 0.0,
            ambiguous_trial: false,
            snapped_coefs: None,
        };
        let ratio = hidden_tap_ratio_bound(
            &model,
            &fit,
            &[],
            fit.noise_sigma,
            4.5,
            HIDDEN_MIN_SEPARATION,
        )
        .ok()
        .unwrap();
        let gate_ratio = 10.0_f64.powf(-6.0 / 20.0);
        assert!(
            ratio >= gate_ratio,
            "multi hidden bound {ratio} below gate {gate_ratio}"
        );
    }

    fn smooth_model(len: usize, center: f64, pulse_sigma: f64) -> AtomModel {
        let reference: Vec<f64> = (0..len)
            .map(|index| {
                let x = (index as f64 - center) / pulse_sigma;
                (-0.5 * x * x).exp()
            })
            .collect();
        let norm = reference.iter().map(|v| v * v).sum::<f64>().sqrt();
        let normalized: Vec<f64> = reference.iter().map(|v| v / norm).collect();
        let conditioned = condition_reference_trace(&normalized, 0.0, false);
        AtomModel::new(&conditioned, len).ok().unwrap()
    }

    fn base_fit(delays: Vec<f64>, coefs: Vec<f64>, noise_sigma: f64) -> CoherentFit {
        CoherentFit {
            delays,
            coefs,
            cost: 0.0,
            reference_error_sigma: 0.0,
            noise_sigma,
            residual_coherent_coefficient_abs: 0.0,
            residual_coherent_delay: None,
            joint_cov: None,
            hidden_tap_ratio: 0.0,
            max_atom_correlation: 0.0,
            ambiguous_trial: false,
            snapped_coefs: None,
        }
    }

    #[test]
    fn hidden_scan_is_floorless_dense_and_uses_full_threshold() {
        assert!((HIDDEN_SCAN_OFFSETS[0] - HIDDEN_MIN_SEPARATION).abs() <= 1e-12);
        assert!(HIDDEN_SCAN_OFFSETS.windows(2).all(|pair| pair[1] > pair[0]));
        for step in 10..=35 {
            let target = f64::from(step) / 100.0;
            assert!(
                HIDDEN_SCAN_OFFSETS
                    .iter()
                    .any(|offset| (*offset - target).abs() <= 1e-9),
                "missing dense absorbed offset {target}"
            );
        }
        assert!(*HIDDEN_SCAN_OFFSETS.last().unwrap() >= 8.0);
    }

    #[test]
    fn wide_pulse_smooth_absorbed_bound_reaches_gate() {
        let gate_ratio = 10.0_f64.powf(-6.0 / 20.0);
        // Wide pulse (sigma 1.5) low-noise absorbed geometry (offset ~0.22).
        let model = smooth_model(300, 150.0, 1.5);
        let fit = base_fit(vec![4.869], vec![1.0], 4.0e-4);
        let ratio = hidden_tap_ratio_bound(
            &model,
            &fit,
            &[],
            fit.noise_sigma,
            8.0,
            HIDDEN_MIN_SEPARATION,
        )
        .ok()
        .unwrap();
        assert!(
            ratio >= gate_ratio,
            "wide-pulse absorbed hidden bound {ratio} below gate {gate_ratio}"
        );
    }

    #[test]
    fn strong_multi_fit_keeps_hidden_absorbed_bound() {
        let gate_ratio = 10.0_f64.powf(-6.0 / 20.0);
        // Exact R1 smooth strong-multi geometry: strong far tap at -35 plus
        // an absorbed hidden arrival near the primary tap.
        let model = smooth_model(300, 150.0, 0.8);
        let fit = base_fit(
            vec![5.108_142_674_578_540_5, -35.042_417_526_038_95],
            vec![0.989_351_691_635_108_5, 0.133_411_346_918_713_34],
            2.965_197e-3,
        );
        let ratio = hidden_tap_ratio_bound(
            &model,
            &fit,
            &[],
            fit.noise_sigma,
            8.0,
            HIDDEN_MIN_SEPARATION,
        )
        .ok()
        .unwrap();
        assert!(
            ratio >= gate_ratio,
            "strong multi hidden bound {ratio} below gate {gate_ratio}"
        );
    }

    #[test]
    fn residual_coherent_ratio_compensates_primary_inflation() {
        let ratio = residual_coherent_ratio_bound(1.0, 0.34);
        assert!((ratio - 0.34 / 0.66).abs() <= 1e-12);
        assert!(ratio > 0.34);
        assert!(residual_coherent_ratio_bound(1.0, 1.0).is_infinite());
        assert_eq!(residual_coherent_ratio_bound(1.0, 0.0), 0.0);
        assert!(residual_coherent_ratio_bound(0.5, 0.6).is_infinite());
        assert!(residual_coherent_ratio_bound(f64::NAN, 0.5).is_infinite());
        assert!(residual_coherent_ratio_bound(1.0, f64::NAN).is_infinite());
        assert!(residual_coherent_ratio_bound(f64::INFINITY, 0.5).is_infinite());
        assert!(residual_coherent_ratio_bound(1.0, f64::NEG_INFINITY).is_infinite());
    }

    #[test]
    fn fractional_and_edge_geometry_enable_low_absorbed_scan() {
        // The low-floor absorbed scan is always on for noisy fits; no fitted-
        // delay geometry heuristic can disable it.
        assert!(
            (HIDDEN_FRACTIONAL_MIN_SEPARATION - 0.001).abs() <= 1e-12,
            "fractional scan floor regressed"
        );
        assert!(
            (HIDDEN_FRACTIONAL_SCAN_OFFSETS[0] - HIDDEN_FRACTIONAL_MIN_SEPARATION).abs() <= 1e-12
        );
        assert!(
            HIDDEN_FRACTIONAL_SCAN_OFFSETS
                .windows(2)
                .all(|pair| pair[1] > pair[0])
        );
        for (index, expected) in (1..=9).map(|milli| f64::from(milli) / 1000.0).enumerate() {
            assert!(
                (HIDDEN_FRACTIONAL_SCAN_OFFSETS[index] - expected).abs() <= 1e-12,
                "fractional dense offset {index} expected {expected}"
            );
        }
        for (offset, expected) in HIDDEN_FRACTIONAL_SCAN_OFFSETS[9..].iter().zip(1..=9) {
            assert!(
                (*offset - f64::from(expected) / 100.0).abs() <= 1e-12,
                "fractional offset {offset} expected {expected}"
            );
        }
        assert!((HIDDEN_FRACTIONAL_SCAN_OFFSETS[17] - 0.09).abs() <= 1e-12);
    }

    #[test]
    fn observed_residual_amplitude_lifts_edge_merged_hidden_bound() {
        let gate_ratio = 10.0_f64.powf(-6.0 / 20.0);
        let model = delta_model(128, 64);
        let fit = base_fit(
            vec![62.042_118_931_435_18],
            vec![1.000_308_019_342_095_7],
            8.029e-4,
        );
        let base = hidden_tap_ratio_bound(
            &model,
            &fit,
            &[],
            fit.noise_sigma,
            4.5,
            HIDDEN_MIN_SEPARATION,
        )
        .ok()
        .unwrap();
        // Build the orthogonalized residual of a below-gate .4 hidden arrival
        // at true delay lag 62.15 (offset ~0.108 from the fitted tap) and
        // verify the observed residual amplitude is reflected in the bound.
        let basis = OrthBasis::new(&model, &fit.delays).ok().unwrap();
        let orth = orthogonalize_atom(&model, &basis, 62.15)
            .ok()
            .unwrap()
            .expect("admissible hidden atom");
        let basis_len = basis.delays.len();
        let mut hidden_perp = orth.atom.clone();
        for index in 0..basis_len {
            let atom_coord = orth.coords[index];
            let deriv_coord = orth.coords[basis_len + index];
            for (sample, slot) in hidden_perp.iter_mut().enumerate() {
                *slot -= atom_coord * basis.atoms[index][sample]
                    + deriv_coord * basis.derivs[index][sample];
            }
        }
        let residual: Vec<f64> = hidden_perp.iter().map(|value| 0.3 * value).collect();
        let observed = hidden_tap_ratio_bound(
            &model,
            &fit,
            &residual,
            fit.noise_sigma,
            4.5,
            HIDDEN_MIN_SEPARATION,
        )
        .ok()
        .unwrap();
        assert!(
            observed > base,
            "observed residual bound {observed} did not exceed noise-only {base}"
        );
        assert!(
            observed >= gate_ratio,
            "observed residual bound {observed} below gate {gate_ratio}"
        );
    }
}
