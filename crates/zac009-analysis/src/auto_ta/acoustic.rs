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
//! 4. Find the integer peak, gate on normalized peak correlation, peak
//!    boundary, peak-to-sidelobe / peak-to-second-peak ratio (excluding
//!    `peak_exclusion_radius_samples` around the peak), then refine the peak
//!    with windowed-sinc fractional-sample interpolation.
//! 5. For repeated measurements, compute per-repeat estimates and gate on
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
/// one plateau (not a second arrival).
const PLATEAU_TIE_RELATIVE_TOLERANCE: f64 = 1.0e-6;
/// Outward-neighbor cliff ratio below which a comparable plateau is treated as
/// an isolated multi-arrival plateau rather than a smooth main-lobe shape.
const ISOLATED_PLATEAU_CLIFF_FRACTION: f64 = 0.2;
/// Minimum shoulder magnitude relative to the integer correlation peak for an
/// adjacent cliff-bounded sample to count as a discrete secondary arrival.
/// Rejects FFT roundoff/noise-level residuals on clean single-arrival traces.
const SHOULDER_MIN_RELATIVE_MAGNITUDE: f64 = 1.0e-6;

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
    /// Peak-to-sidelobe (worst non-primary local peak or isolated plateau)
    /// ratio in dB, `None` when no other correlation peak exists.
    pub peak_to_sidelobe_ratio_db: Option<f64>,
    /// Magnitude of the worst non-primary correlation peak/isolated plateau
    /// (0 if none). Includes peaks inside the peak exclusion radius/main lobe.
    pub second_peak_correlation_abs: f64,
    /// Signed integer lag of the second peak when present.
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

    let (ir, from_measurement_block) = match &repeat.signal {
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
            (samples.clone(), false)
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
            (response.impulse_response, true)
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

    let mut sum_sq = 0.0_f64;
    for &sample in &ir {
        let scaled = sample / peak_abs;
        sum_sq += scaled * scaled;
    }
    let norm = sum_sq.sqrt();
    if !norm.is_finite() || norm <= 0.0 {
        reasons.push(AutoTaRefusalReason::NonFiniteResult {
            field: "trace_normalization",
        });
        return None;
    }
    let normalized: Vec<f64> = ir
        .iter()
        .map(|&sample| (sample / peak_abs) / norm)
        .collect();
    if normalized.iter().any(|value| !value.is_finite()) {
        reasons.push(AutoTaRefusalReason::NonFiniteResult {
            field: "normalized_trace",
        });
        return None;
    }

    Some(PreparedTrace {
        normalized,
        rms,
        peak_abs,
        estimated_snr_db,
        noiseless_floor_assumed,
        effective_snr_db,
        declared_snr_db,
        from_measurement_block,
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
    let ref_len = reference.normalized.len();
    let spk_len = channel_trace.normalized.len();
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
    for (index, &value) in reference.normalized.iter().enumerate() {
        ref_buffer[index] = Complex::new(value, 0.0);
    }
    for (index, &value) in channel_trace.normalized.iter().enumerate() {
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

    // Group a contiguous near-tie plateau around the integer peak (for example
    // a clean band-limited pulse sampled at a half-sample offset has two equal
    // adjacent top samples). Those tied samples belong to the primary lobe and
    // are not themselves a second arrival; isolated plateaus with sharp cliffs
    // are separately detected below.
    let primary_tie_floor = peak_abs_integer * (1.0 - PLATEAU_TIE_RELATIVE_TOLERANCE);
    let mut primary_start = peak_index;
    while primary_start > start_index && corr[primary_start - 1].abs() >= primary_tie_floor {
        primary_start -= 1;
    }
    let mut primary_end = peak_index;
    while primary_end < end_index && corr[primary_end + 1].abs() >= primary_tie_floor {
        primary_end += 1;
    }

    // Find the largest non-primary local maximum of |correlation| across the
    // whole search range, including inside `peak_exclusion_radius_samples`.
    // Monotonic main-lobe shoulders are not local maxima, so clean narrowband
    // pulses remain accepted while distinct close arrivals are exposed.
    let mut second_peak_abs = 0.0_f64;
    let mut second_peak_index: Option<usize> = None;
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
        if magnitude > second_peak_abs {
            second_peak_abs = magnitude;
            second_peak_index = Some(index);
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

    // Worst non-primary peak/plateau candidate. Start with the largest local
    // maximum found across the full search range.
    let mut ambiguity_second_abs = second_peak_abs;
    let mut ambiguity_second_lag = second_peak_index.map(|index| (lag_min as f64) + (index as f64));
    let mut discrete_adjacent_secondary = false;

    // Detect an isolated discrete plateau/shoulder: a run of >= 2 samples at
    // or above the configured comparability floor whose immediate outward
    // neighbors fall sharply compared to the run itself. The floor is derived
    // from the **integer** peak magnitude: windowed-sinc interpolation can
    // overshoot on a discontinuous adjacent shoulder, which would otherwise
    // raise the floor above the shoulder sample and hide it. This catches
    // equal/close adjacent arrivals whose correlation is a short cliff-bound
    // plateau, while a smooth band-limited main lobe (narrowband or
    // half-sample offset) has substantial smooth shoulders and is not flagged.
    let comparable_floor =
        peak_abs_integer * 10.0_f64.powf(-config.min_peak_to_sidelobe_ratio_db / 20.0);
    let mut run_start = peak_index;
    while run_start > start_index && corr[run_start - 1].abs() >= comparable_floor {
        run_start -= 1;
    }
    let mut run_end = peak_index;
    while run_end < end_index && corr[run_end + 1].abs() >= comparable_floor {
        run_end += 1;
    }
    if run_end > run_start {
        let mut run_min = f64::INFINITY;
        for index in run_start..=run_end {
            let magnitude = corr[index].abs();
            if magnitude < run_min {
                run_min = magnitude;
            }
        }
        let left_neighbor = (run_start > start_index).then(|| corr[run_start - 1].abs());
        let right_neighbor = (run_end < end_index).then(|| corr[run_end + 1].abs());
        let cliff_limit = ISOLATED_PLATEAU_CLIFF_FRACTION * run_min;
        let mut has_side = false;
        let mut all_sides_cliff = true;
        for neighbor in [left_neighbor, right_neighbor].into_iter().flatten() {
            has_side = true;
            if neighbor >= cliff_limit {
                all_sides_cliff = false;
            }
        }
        if has_side && all_sides_cliff {
            discrete_adjacent_secondary = true;
            // Report the largest plateau sample other than the integer peak.
            let mut plateau_second_abs = 0.0_f64;
            let mut plateau_second_index: Option<usize> = None;
            for index in run_start..=run_end {
                if index == peak_index {
                    continue;
                }
                let magnitude = corr[index].abs();
                if magnitude > plateau_second_abs {
                    plateau_second_abs = magnitude;
                    plateau_second_index = Some(index);
                }
            }
            if plateau_second_abs > ambiguity_second_abs {
                ambiguity_second_abs = plateau_second_abs;
                ambiguity_second_lag =
                    plateau_second_index.map(|index| (lag_min as f64) + (index as f64));
            }
        }
    }

    // Adjacent non-local-maximum shoulder samples directly bordering the
    // primary lobe: a discrete second arrival exactly one sample away is a
    // monotonic shoulder (not a local maximum), so the local-maximum scan
    // cannot see it. Count such shoulder samples when the next outward sample
    // falls below the cliff fraction of the shoulder itself; a smooth
    // band-limited main lobe decays gradually and is not flagged. This also
    // yields an honest second-peak magnitude/lag for PSLR above the gate
    // (e.g. a -8 dB adjacent arrival), instead of a ~1e-16 FFT residual. The
    // low relative floor rejects roundoff on clean single-arrival traces.
    let shoulder_floor = peak_abs_integer * SHOULDER_MIN_RELATIVE_MAGNITUDE;
    let side_candidates = [
        (primary_start.checked_sub(1), primary_start.checked_sub(2)),
        (primary_end.checked_add(1), primary_end.checked_add(2)),
    ];
    for (shoulder_candidate, outward_candidate) in side_candidates {
        let Some(shoulder_index) = shoulder_candidate else {
            continue;
        };
        if shoulder_index < start_index || shoulder_index > end_index {
            continue;
        }
        let magnitude = corr[shoulder_index].abs();
        if magnitude < shoulder_floor {
            continue;
        }
        let outward = outward_candidate
            .filter(|index| *index < corr.len())
            .map_or(0.0, |index| corr[index].abs());
        if outward >= ISOLATED_PLATEAU_CLIFF_FRACTION * magnitude {
            continue;
        }
        discrete_adjacent_secondary = true;
        if magnitude > ambiguity_second_abs {
            ambiguity_second_abs = magnitude;
            ambiguity_second_lag = Some((lag_min as f64) + (shoulder_index as f64));
        }
    }

    // When a discrete adjacent secondary arrival was detected, the windowed-
    // sinc refinement is pulled toward that neighbor (an overshoot artifact
    // on a discontinuous multi-arrival correlation). Report the primary
    // integer lag/magnitude honestly instead, and compute PSLR against that
    // non-overshooting primary reference. Smooth narrowband pulses or clean
    // single arrivals are unaffected.
    let (reported_signed_peak, peak_correlation_abs) = if discrete_adjacent_secondary {
        (corr[peak_index], peak_abs_integer)
    } else {
        (signed_peak, interpolated_peak_abs)
    };
    let peak_reference_abs =
        if discrete_adjacent_secondary && interpolated_peak_abs > peak_abs_integer {
            peak_abs_integer
        } else {
            interpolated_peak_abs
        };

    let ratio_db = if ambiguity_second_abs > 0.0 {
        let ratio = 20.0 * (peak_reference_abs / ambiguity_second_abs).log10();
        if !ratio.is_finite() {
            return Err(AutoTaRefusalReason::NonFiniteResult {
                field: "peak_to_sidelobe_ratio",
            });
        }
        Some(ratio)
    } else {
        None
    };
    let lag_delta = if discrete_adjacent_secondary {
        0.0
    } else {
        delta
    };
    let lag_samples = (lag_min as f64) + (peak_index as f64) + lag_delta;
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
    if let Some(ratio_db) = ratio_db {
        if ratio_db < config.min_peak_to_sidelobe_ratio_db {
            return Err(AutoTaRefusalReason::AmbiguousPeak {
                channel: channel.to_owned(),
                repeat: repeat_index,
                peak_to_sidelobe_ratio_db: ratio_db,
                min_ratio_db: config.min_peak_to_sidelobe_ratio_db,
            });
        }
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
        let conclusive = min_peak >= config.min_peak_correlation
            && worst_ratio.is_none_or(|ratio| ratio >= config.min_peak_to_sidelobe_ratio_db);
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
