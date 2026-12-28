//! Phase 4B deterministic, offline Auto EQ optimizer (proposal export only).
//!
//! This module is a pure `std`-only library: it performs **no** filesystem,
//! network, audio capture/playback, HID/USB/UART or hardware access and it
//! never applies, schedules or encodes a device write. The output is an
//! inspectable **proposal** derived from a nominal RBJ peaking-biquad model
//! over caller-supplied measurements and an editable target curve.
//!
//! Key safety/label limits:
//!
//! * Optimization is refused with typed [`RefusalReason`]s on invalid
//!   measurement flags (clipping, low SNR/noise-floor failure, incompatible
//!   units, unvalidated calibration claims, non-finite/non-monotonic data,
//!   insufficient points, frequencies above Nyquist) and invalid
//!   targets/constraints/grids. No fit is fabricated on refusal.
//! * Raw/uncalibrated/phone-microphone measurements are accepted for relative
//!   shape correction only and remain labeled `calibrated_spl = false` in the
//!   proposal; they are never absolute SPL.
//! * Proposed bands are nominal model values (continuous Hz/dB/octave plus
//!   derived Q), not protocol words and not hardware-verified. Protocol
//!   rounding/validation is a separate explicit step.
//! * Every proposal carries `proposal_only = true`,
//!   `requires_user_review = true`, `auto_apply = false`,
//!   `hardware_gate_required = true`, `measured_before_after = false`,
//!   `dsp_effect_verified = false` and `hardware_validated = false`.
//! * The optimizer does not promise a flat response; deep narrow
//!   cancellations are left unfilled and reported with reasons.

use std::cmp::Ordering;
use std::fmt::{self, Write as _};

use crate::grid::interpolate_db_curve;
use crate::measurement::{MagnitudeUnit, Measurement};
use crate::peq_response::{
    Bandwidth, PEQ_RESPONSE_ASSUMPTIONS, PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_LABEL,
    PEQ_RESPONSE_MODEL, bandwidth_oct_to_q, peq_response_db,
};

/// Deterministic JSON schema/version tag for proposal exports.
pub const AUTO_EQ_PROPOSAL_VERSION: &str = "zac009-auto-eq-proposal-v1";
/// Classification label attached to every proposal.
pub const AUTO_EQ_CLASSIFICATION: &str = "NOMINAL_UNMEASURED_PROPOSAL";
/// Human-readable label attached to every proposal.
pub const AUTO_EQ_LABEL: &str = "proposal-only-nominal-unmeasured";
/// Policy note repeated in exports and README.
pub const AUTO_EQ_POLICY_NOTE: &str = "Proposal only: not applied to any device, no hardware write, no measured before/after, no DSP effect verification, no hardware validation, no flat-response promise; nominal RBJ model, not hardware-measured.";
/// Minimum analysis/measurement points accepted.
pub const MIN_ANALYSIS_POINTS: usize = 4;
/// Policy minimum filter center frequency (Hz).
pub const MIN_FILTER_FREQ_HZ: f64 = 20.0;
/// Policy maximum filter center frequency (Hz).
pub const MAX_FILTER_FREQ_HZ: f64 = 20_000.0;
/// Core-protocol software bandwidth minimum in octaves (raw 0 -> 0.05).
pub const MIN_OCTAVE_BANDWIDTH: f64 = 0.05;
/// Core-protocol software bandwidth maximum in octaves (raw 1000 -> 10.05).
pub const MAX_OCTAVE_BANDWIDTH: f64 = 10.05;
/// Hard upper bound for configured positive boost limit (dB).
pub const MAX_BOOST_DB_LIMIT: f64 = 12.0;
/// Hard upper bound for configured cut limit (dB).
pub const MAX_CUT_DB_LIMIT: f64 = 24.0;
/// Hard upper bound for the total positive-gain budget (dB sum).
pub const MAX_TOTAL_BOOST_BUDGET_DB_LIMIT: f64 = 24.0;
/// Hard upper bound for configurable band-slot count.
pub const MAX_BAND_SLOTS_LIMIT: usize = 64;
/// Hard upper bound for greedy iterations.
pub const MAX_ITERATIONS_LIMIT: usize = 128;
/// Analysis magnitude sanity bound (dB); inputs beyond this are refused.
pub const MAX_ABS_LEVEL_DB: f64 = 600.0;

const MAX_CENTER_CANDIDATES: usize = 64;
const GAIN_SEARCH_GRID_POINTS: usize = 17;
const GAIN_TERNARY_ITERATIONS: usize = 18;
const FEASIBLE_GAIN_BISECTION_ITERATIONS: usize = 32;

/// Declared measurement magnitude units understood by the optimizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementUnits {
    /// Relative dB magnitude (accepted).
    Decibels,
    /// Linear magnitude without a validated dB reference (refused).
    LinearMagnitude,
    /// Unknown/undeclared units (refused).
    Unsupported,
}

impl MeasurementUnits {
    /// Stable machine-readable unit label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Decibels => "dB",
            Self::LinearMagnitude => "linear",
            Self::Unsupported => "unsupported",
        }
    }
}

/// Deterministic multi-position averaging strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionAveraging {
    /// Arithmetic mean of per-point dB values (amplitude-consistent mean).
    ArithmeticDb,
    /// Power/energy average `10*log10(mean(10^(dB/10)))`.
    PowerEnergy,
}

impl PositionAveraging {
    /// Stable machine-readable strategy label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ArithmeticDb => "arithmetic_db",
            Self::PowerEnergy => "power_energy",
        }
    }
}

/// Measurement validity/calibration flags supplied explicitly by the caller.
///
/// `calibrated_spl` and `calibration_validated` are caller **self-declarations
/// only**: this crate has no microphone/SPL calibration-chain validation
/// workflow and does not perform one. `calibrated_spl = true` requires
/// `calibration_validated = true` or it is refused; when both are passed true
/// the proposal remains explicitly flagged with the
/// `calibration_claim_self_declared_unvalidated` warning (still not a
/// validated calibration claim), and refusals that accompany caller-true
/// flags carry an explicit self-declaration reason. An uncalibrated/relative
/// measurement (including a phone microphone) is accepted for relative
/// equalization but the proposal remains labeled `calibrated_spl = false`.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct MeasurementFlags {
    /// Whether the caller self-declares absolute calibrated SPL levels.
    /// Caller self-declaration only; no validation workflow exists in this
    /// crate.
    pub calibrated_spl: bool,
    /// Whether the caller self-declares that an external calibration chain was
    /// validated. Caller self-declaration only; no validation workflow exists
    /// in this crate.
    pub calibration_validated: bool,
    /// Whether the input came from an uncalibrated phone microphone.
    pub phone_mic: bool,
    /// Declared magnitude units.
    pub units: MeasurementUnits,
    /// Clipping was detected in the capture (refuses optimization).
    pub clipping_detected: bool,
    /// SNR/noise-floor validation failed (refuses optimization).
    pub low_snr_or_noise_floor_failure: bool,
    /// Optional declared sample rate; must match the optimizer input rate.
    pub sample_rate_hz: Option<f64>,
}

impl Default for MeasurementFlags {
    fn default() -> Self {
        Self {
            calibrated_spl: false,
            calibration_validated: false,
            phone_mic: false,
            units: MeasurementUnits::Decibels,
            clipping_detected: false,
            low_snr_or_noise_floor_failure: false,
            sample_rate_hz: None,
        }
    }
}

/// One measured frequency-response position.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasurementPosition {
    /// Strictly increasing finite frequencies in Hz.
    pub frequencies_hz: Vec<f64>,
    /// Magnitude in relative dB (same length as `frequencies_hz`).
    pub magnitude_db: Vec<f64>,
    /// Optional per-point standard uncertainty in dB (same length).
    pub uncertainty_db: Option<Vec<f64>>,
}

impl MeasurementPosition {
    /// Build a position from an imported [`Measurement`] when it is declared
    /// in dB. Non-dB units are refused rather than silently converted.
    ///
    /// # Errors
    ///
    /// Returns a typed [`RefusalReason`] for incompatible units or non-finite
    /// magnitudes.
    pub fn from_measurement_db(measurement: &Measurement) -> Result<Self, RefusalReason> {
        if measurement.magnitude_unit != MagnitudeUnit::Db {
            return Err(RefusalReason::IncompatibleUnits {
                units: measurement.magnitude_unit.to_string(),
            });
        }
        if measurement.frequencies_hz.len() != measurement.magnitude.len() {
            return Err(RefusalReason::LengthMismatch {
                field: "measurement magnitude_db",
                left: measurement.frequencies_hz.len(),
                right: measurement.magnitude.len(),
            });
        }
        for (index, &value) in measurement.magnitude.iter().enumerate() {
            if !value.is_finite() {
                return Err(RefusalReason::NonFiniteValue {
                    field: "magnitude_db",
                    index: Some(index),
                });
            }
        }
        Ok(Self {
            frequencies_hz: measurement.frequencies_hz.clone(),
            magnitude_db: measurement.magnitude.clone(),
            uncertainty_db: None,
        })
    }
}

/// Measurement input set: one or more positions plus shared flags/averaging.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasurementInput {
    /// Measurement positions; at least one is required.
    pub positions: Vec<MeasurementPosition>,
    /// Explicit validity/calibration/units flags.
    pub flags: MeasurementFlags,
    /// Deterministic averaging strategy across positions.
    pub averaging: PositionAveraging,
}

/// A target curve: per-grid values or editable control points.
#[derive(Debug, Clone, PartialEq)]
pub enum TargetCurve {
    /// Target values in dB on the analysis grid (length must match grid).
    PerGrid {
        /// Target dB per analysis-grid point.
        values_db: Vec<f64>,
    },
    /// Editable control points interpolated linearly in log10-frequency
    /// (linear in dB), without extrapolation.
    ControlPoints {
        /// Strictly increasing control-point frequencies (Hz).
        frequencies_hz: Vec<f64>,
        /// Control-point target values (dB).
        values_db: Vec<f64>,
    },
}

/// Provenance of the target curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSource {
    /// Predefined/global target supplied by the caller.
    Global,
    /// User-edited target curve that bypasses/replaces the global target.
    UserEdited,
}

impl TargetSource {
    /// Stable machine-readable source label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::UserEdited => "user_edited",
        }
    }
}

/// Explicit target specification including editable-curve provenance.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetSpec {
    /// Target curve values or control points.
    pub curve: TargetCurve,
    /// Whether this is the global target or a user-edited override.
    pub source: TargetSource,
    /// Optional human-readable label recorded in the proposal.
    pub label: Option<String>,
}

/// Regularization weights for the deterministic objective.
#[derive(Debug, Clone, PartialEq)]
pub struct OptimizerRegularization {
    /// Additive objective penalty per proposed filter (dB^2 units).
    pub filter_count_penalty: f64,
    /// Objective penalty per squared positive gain (`max(gain,0)^2`).
    pub boost_penalty_per_db2: f64,
    /// Objective penalty per squared negative gain (`max(-gain,0)^2`).
    pub cut_penalty_per_db2: f64,
    /// Objective penalty per `1 / bandwidth_oct`.
    pub bandwidth_penalty_per_oct: f64,
    /// Objective penalty per close band pair.
    pub density_penalty_per_pair: f64,
    /// Pairwise distance threshold (octaves) below which density penalty applies.
    pub density_reference_oct: f64,
}

impl Default for OptimizerRegularization {
    fn default() -> Self {
        Self {
            filter_count_penalty: 0.01,
            boost_penalty_per_db2: 0.01,
            cut_penalty_per_db2: 0.001,
            bandwidth_penalty_per_oct: 0.005,
            density_penalty_per_pair: 0.01,
            density_reference_oct: 0.5,
        }
    }
}

/// Explicit optimizer constraints. Defaults are documented nominal policy
/// values, not measured hardware capabilities.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoEqConstraints {
    /// Allowed filter center minimum (Hz), validated `>= 20`.
    pub min_frequency_hz: f64,
    /// Allowed filter center maximum (Hz), validated `<= 20_000` and `< Nyquist`.
    pub max_frequency_hz: f64,
    /// Maximum positive gain (dB), validated `0..=12`.
    pub max_boost_db: f64,
    /// Maximum cut magnitude (dB, positive number), validated `0..=24`.
    pub max_cut_db: f64,
    /// Minimum octave bandwidth (validated `>= 0.05`).
    pub min_bandwidth_oct: f64,
    /// Maximum octave bandwidth (validated `<= 10.05`).
    pub max_bandwidth_oct: f64,
    /// Minimum bandwidth for positive-gain bands; excludes narrow boosts.
    pub min_boost_bandwidth_oct: f64,
    /// Total band slots available in the target layout (`0..=64`).
    pub available_band_slots: usize,
    /// Maximum number of proposed filters, `<=` usable slots.
    pub max_filter_count: usize,
    /// Zero-based slots that may not be used by the proposal.
    pub blocked_slots: Vec<usize>,
    /// If true, no positive-gain bands may be proposed.
    pub cuts_only: bool,
    /// Cap on the sum of positive gains across proposed bands (dB).
    pub max_total_boost_db: f64,
    /// Cap on the modeled maximum positive-filter boost over the grid (dB).
    pub max_predicted_boost_db: f64,
    /// Minimum center-frequency separation in octaves (0 disables check).
    pub min_frequency_separation_oct: f64,
    /// Maximum greedy iterations (`1..=128`).
    pub max_iterations: usize,
    /// Weighted RMS threshold below which no correction is needed / converged.
    pub convergence_tolerance_db: f64,
    /// Residual depth threshold for deep-cancellation reporting (dB > 0).
    pub deep_cancellation_threshold_db: f64,
    /// Objective regularization terms.
    pub regularization: OptimizerRegularization,
}

impl Default for AutoEqConstraints {
    fn default() -> Self {
        Self {
            min_frequency_hz: MIN_FILTER_FREQ_HZ,
            max_frequency_hz: MAX_FILTER_FREQ_HZ,
            max_boost_db: 6.0,
            max_cut_db: 12.0,
            min_bandwidth_oct: 0.20,
            max_bandwidth_oct: 3.0,
            min_boost_bandwidth_oct: 0.50,
            available_band_slots: 31,
            max_filter_count: 10,
            blocked_slots: Vec::new(),
            cuts_only: false,
            max_total_boost_db: 6.0,
            max_predicted_boost_db: 6.0,
            min_frequency_separation_oct: 0.25,
            max_iterations: 32,
            convergence_tolerance_db: 0.05,
            deep_cancellation_threshold_db: 6.0,
            regularization: OptimizerRegularization::default(),
        }
    }
}

/// Complete optimizer input; every value is explicit.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoEqInput {
    /// Optional channel label recorded in the proposal (one channel per call).
    pub channel_label: Option<String>,
    /// Explicit sample rate used by the nominal RBJ model (Hz).
    pub sample_rate_hz: f64,
    /// Measured response positions and validity flags.
    pub measurement: MeasurementInput,
    /// Editable target curve specification.
    pub target: TargetSpec,
    /// Strictly increasing analysis frequency grid (Hz).
    pub grid_hz: Vec<f64>,
    /// Optimizer constraints.
    pub constraints: AutoEqConstraints,
    /// Optional per-grid objective weights (nonnegative, at least one > 0).
    /// When `None`, uniform weight `1.0` per grid point is used.
    pub weights: Option<Vec<f64>>,
}

/// Typed refusal reasons. Multiple independent reasons can be returned.
#[derive(Debug, Clone, PartialEq)]
pub enum RefusalReason {
    /// No measurement positions were supplied.
    MissingMeasurement,
    /// Capture clipping was flagged.
    ClippingDetected,
    /// Low SNR / noise-floor validation failed.
    LowSnrOrNoiseFloorFailure,
    /// Units are incompatible with dB-domain optimization.
    IncompatibleUnits {
        /// Declared unit label.
        units: String,
    },
    /// Absolute SPL calibration was claimed without validation.
    UnvalidatedCalibrationClaim,
    /// Caller passed a true calibration flag; calibration flags are caller
    /// self-declarations only and this crate performs no calibration-chain
    /// validation.
    SelfDeclaredCalibrationUnvalidated,
    /// Calibration flags are internally inconsistent.
    IncompatibleCalibration {
        /// Explanation.
        detail: &'static str,
    },
    /// Sample rate is non-finite or not positive.
    InvalidSampleRate {
        /// Rejected sample rate.
        sample_rate_hz: f64,
    },
    /// Declared measurement sample rate disagrees with the explicit input rate.
    IncompatibleSampleRate {
        /// Explicit optimizer sample rate.
        input_hz: f64,
        /// Declared measurement sample rate.
        declared_hz: f64,
    },
    /// A value was NaN or infinite.
    NonFiniteValue {
        /// Field name.
        field: &'static str,
        /// Optional index.
        index: Option<usize>,
    },
    /// A value that must be positive was zero or negative.
    NonPositiveValue {
        /// Field name.
        field: &'static str,
        /// Optional index.
        index: Option<usize>,
    },
    /// A frequency grid was not strictly increasing.
    NonMonotonicGrid {
        /// Grid/source field name.
        field: &'static str,
        /// Offending index.
        index: usize,
        /// Previous value.
        previous: f64,
        /// Current value.
        current: f64,
    },
    /// A frequency grid contained an exact duplicate.
    DuplicateFrequency {
        /// Grid/source field name.
        field: &'static str,
        /// Offending index.
        index: usize,
        /// Duplicated frequency.
        value: f64,
    },
    /// Two paired arrays had different lengths.
    LengthMismatch {
        /// Field name.
        field: &'static str,
        /// Left length.
        left: usize,
        /// Right length.
        right: usize,
    },
    /// Too few measurement points for fitting.
    InsufficientMeasurementPoints {
        /// Point count found.
        points: usize,
        /// Minimum accepted count.
        min: usize,
    },
    /// Too few analysis grid points.
    InsufficientGridPoints {
        /// Point count found.
        points: usize,
        /// Minimum accepted count.
        min: usize,
    },
    /// Frequency exceeded Nyquist for the explicit sample rate.
    FrequencyAboveNyquist {
        /// Field name.
        field: &'static str,
        /// Rejected frequency.
        frequency_hz: f64,
        /// Nyquist limit.
        nyquist_hz: f64,
    },
    /// Analysis grid lies outside the measured frequency range (no extrapolation).
    GridOutsideMeasurementRange {
        /// Grid minimum.
        min_grid_hz: f64,
        /// Grid maximum.
        max_grid_hz: f64,
        /// Measured minimum.
        min_measured_hz: f64,
        /// Measured maximum.
        max_measured_hz: f64,
    },
    /// Multiple positions did not share an identical frequency grid.
    IncompatiblePositionGrids {
        /// Position index that differed.
        position: usize,
    },
    /// Some positions supplied uncertainty and others did not.
    IncompatibleUncertaintyAcrossPositions,
    /// An uncertainty value was invalid.
    InvalidUncertainty {
        /// Position index.
        position: usize,
        /// Point index.
        index: usize,
        /// Explanation.
        detail: &'static str,
    },
    /// Objective weights were invalid.
    InvalidWeights {
        /// Optional index.
        index: Option<usize>,
        /// Explanation.
        detail: &'static str,
    },
    /// Measurement or target level magnitude exceeded the analysis sanity bound.
    InputLevelOutOfRange {
        /// Field name.
        field: &'static str,
        /// Optional position/index context (position * grid length + index or similar).
        index: Option<usize>,
    },
    /// Target curve was invalid.
    InvalidTargetCurve {
        /// Explanation.
        detail: &'static str,
    },
    /// Constraints were invalid.
    InvalidConstraints {
        /// Constraint field.
        field: &'static str,
        /// Explanation.
        detail: String,
    },
    /// No grid frequency lies inside the allowed filter frequency range.
    NoEligibleFilterFrequencies {
        /// Allowed minimum.
        min_hz: f64,
        /// Allowed maximum.
        max_hz: f64,
    },
    /// An algorithm invariant failed; no proposal is fabricated.
    InternalInvariant {
        /// Failed invariant name.
        field: &'static str,
    },
    /// An internal model/objective computation overflowed finite `f64`.
    NumericalOverflow {
        /// Field/operation name.
        field: &'static str,
    },
}

impl fmt::Display for RefusalReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingMeasurement => write!(f, "no measurement positions supplied"),
            Self::ClippingDetected => write!(f, "measurement flags report clipping"),
            Self::LowSnrOrNoiseFloorFailure => {
                write!(f, "measurement flags report low SNR/noise-floor failure")
            }
            Self::IncompatibleUnits { units } => {
                write!(
                    f,
                    "measurement units {units} are incompatible with dB optimization"
                )
            }
            Self::UnvalidatedCalibrationClaim => {
                write!(
                    f,
                    "calibrated SPL claimed without validated calibration chain"
                )
            }
            Self::SelfDeclaredCalibrationUnvalidated => {
                write!(
                    f,
                    "calibration flags are caller self-declared only; no calibration-chain validation workflow exists in this crate"
                )
            }
            Self::IncompatibleCalibration { detail } => write!(f, "calibration flags: {detail}"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "invalid sample rate {sample_rate_hz} Hz")
            }
            Self::IncompatibleSampleRate {
                input_hz,
                declared_hz,
            } => write!(
                f,
                "declared measurement sample rate {declared_hz} Hz differs from input {input_hz} Hz"
            ),
            Self::NonFiniteValue { field, index } => match index {
                Some(index) => write!(f, "{field}[{index}] must be finite"),
                None => write!(f, "{field} must be finite"),
            },
            Self::NonPositiveValue { field, index } => match index {
                Some(index) => write!(f, "{field}[{index}] must be > 0"),
                None => write!(f, "{field} must be > 0"),
            },
            Self::NonMonotonicGrid {
                field,
                index,
                previous,
                current,
            } => write!(
                f,
                "{field} not strictly increasing at index {index}: {current} after {previous}"
            ),
            Self::DuplicateFrequency {
                field,
                index,
                value,
            } => write!(f, "{field} duplicate frequency {value} Hz at index {index}"),
            Self::LengthMismatch { field, left, right } => {
                write!(f, "{field} length mismatch: {left} vs {right}")
            }
            Self::InsufficientMeasurementPoints { points, min } => {
                write!(f, "measurement has {points} points, need at least {min}")
            }
            Self::InsufficientGridPoints { points, min } => {
                write!(f, "grid has {points} points, need at least {min}")
            }
            Self::FrequencyAboveNyquist {
                field,
                frequency_hz,
                nyquist_hz,
            } => write!(
                f,
                "{field} frequency {frequency_hz} Hz exceeds Nyquist {nyquist_hz} Hz"
            ),
            Self::GridOutsideMeasurementRange {
                min_grid_hz,
                max_grid_hz,
                min_measured_hz,
                max_measured_hz,
            } => write!(
                f,
                "grid {min_grid_hz}..={max_grid_hz} Hz outside measured range \
                 {min_measured_hz}..={max_measured_hz} Hz"
            ),
            Self::IncompatiblePositionGrids { position } => write!(
                f,
                "measurement position[{position}] frequency grid differs from position[0]"
            ),
            Self::IncompatibleUncertaintyAcrossPositions => {
                write!(f, "only some measurement positions supplied uncertainty")
            }
            Self::InvalidUncertainty {
                position,
                index,
                detail,
            } => write!(f, "uncertainty[{position}][{index}] invalid: {detail}"),
            Self::InvalidWeights { index, detail } => match index {
                Some(index) => write!(f, "weights[{index}] invalid: {detail}"),
                None => write!(f, "weights invalid: {detail}"),
            },
            Self::InputLevelOutOfRange { field, index } => match index {
                Some(index) => write!(
                    f,
                    "{field}[{index}] magnitude exceeds analysis bound {MAX_ABS_LEVEL_DB} dB"
                ),
                None => write!(
                    f,
                    "{field} magnitude exceeds analysis bound {MAX_ABS_LEVEL_DB} dB"
                ),
            },
            Self::InvalidTargetCurve { detail } => write!(f, "target curve invalid: {detail}"),
            Self::InvalidConstraints { field, detail } => {
                write!(f, "constraint {field} invalid: {detail}")
            }
            Self::NoEligibleFilterFrequencies { min_hz, max_hz } => write!(
                f,
                "no analysis grid frequency lies inside allowed filter range {min_hz}..={max_hz} Hz"
            ),
            Self::InternalInvariant { field } => {
                write!(f, "internal invariant failed: {field}")
            }
            Self::NumericalOverflow { field } => {
                write!(f, "{field} overflowed finite f64 range")
            }
        }
    }
}

impl std::error::Error for RefusalReason {}

/// Typed refusal wrapper; a refusal never carries a proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoEqRefusal {
    /// All refusal reasons (deterministic order).
    pub reasons: Vec<RefusalReason>,
    /// Always `false`: no proposal was created.
    pub proposal_created: bool,
    /// Always `false`: no hardware write was attempted.
    pub hardware_write_attempted: bool,
    /// Always `false`: no automatic application path exists.
    pub auto_apply: bool,
}

impl AutoEqRefusal {
    /// Policy note accompanying refusals.
    #[must_use]
    pub const fn policy_note(&self) -> &'static str {
        "No proposal created; no fit fabricated; no hardware write attempted."
    }
}

impl fmt::Display for AutoEqRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "auto-eq refused: ")?;
        for (index, reason) in self.reasons.iter().enumerate() {
            if index > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{reason}")?;
        }
        Ok(())
    }
}

impl std::error::Error for AutoEqRefusal {}

/// Proposed band gain direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandDirection {
    /// Negative gain (cut).
    Cut,
    /// Positive gain (boost).
    Boost,
}

impl BandDirection {
    /// Stable machine-readable direction label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Boost => "boost",
        }
    }
}

/// Proposed nominal PEQ band (continuous values, not protocol words).
#[derive(Debug, Clone, PartialEq)]
pub struct ProposedPeqBand {
    /// Deterministically assigned provisional slot index (not written).
    pub proposed_slot: usize,
    /// Center frequency (Hz).
    pub frequency_hz: f64,
    /// Gain (dB); negative for cuts, positive for boosts.
    pub gain_db: f64,
    /// Octave bandwidth.
    pub bandwidth_oct: f64,
    /// Derived `Q = sqrt(2^N) / (2^N - 1)` for the octave bandwidth.
    pub q: f64,
    /// Gain direction classification.
    pub direction: BandDirection,
}

/// Optimizer stop reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// Weighted RMS reached the configured convergence tolerance.
    Converged,
    /// No candidate improved the regularized objective.
    NoImprovingCandidate,
    /// Maximum filter count reached while residual remained above tolerance.
    FilterLimit,
    /// Boost budget/cap prevented further positive-gain correction.
    BoostBudget,
    /// Cuts-only mode prevented a needed positive-gain band.
    CutOnly,
    /// Baseline residual already within tolerance; no correction needed.
    NoCorrectionNeeded,
    /// Configured iteration limit reached.
    IterationLimit,
}

impl StopReason {
    /// Stable snake_case label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Converged => "converged",
            Self::NoImprovingCandidate => "no_improving_candidate",
            Self::FilterLimit => "filter_limit",
            Self::BoostBudget => "boost_budget",
            Self::CutOnly => "cut_only",
            Self::NoCorrectionNeeded => "no_correction_needed",
            Self::IterationLimit => "iteration_limit",
        }
    }
}

/// High-level proposal status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalStatus {
    /// One or more bands are proposed.
    CorrectionProposed,
    /// Baseline residual already within convergence tolerance; zero bands.
    NoCorrectionNeeded,
    /// No improving band could be placed within constraints; zero bands.
    NoImprovingBandFound,
}

impl ProposalStatus {
    /// Stable snake_case label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CorrectionProposed => "correction_proposed",
            Self::NoCorrectionNeeded => "no_correction_needed",
            Self::NoImprovingBandFound => "no_improving_band_found",
        }
    }
}

/// Reason attached to a residual issue / blocked band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResidualReason {
    /// Deep residual dip/cancellation left unfilled rather than boosted hugely.
    DeepCancellationNotFilled,
    /// Total/predicted boost budget exhausted.
    BoostBudgetExhausted,
    /// Boost cap (`max_boost_db`) prevented filling.
    BoostCapLimit,
    /// Cut cap (`max_cut_db`) prevented correcting an excess.
    CutCapLimit,
    /// Narrow boost excluded by `min_boost_bandwidth_oct`.
    NarrowNotchBoostExcluded,
    /// Cuts-only mode prevented a needed boost.
    CutOnlyMode,
    /// Filter count limit reached.
    FilterCountLimit,
    /// Minimum frequency separation blocked placement.
    MinSeparationConstraint,
    /// No candidate improved the objective.
    NoImprovingCandidate,
    /// Positive residual excess (measured above target) remains.
    ResidualExcessNotCorrected,
}

impl ResidualReason {
    /// Stable snake_case label (e.g. `deep_cancellation_not_filled`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DeepCancellationNotFilled => "deep_cancellation_not_filled",
            Self::BoostBudgetExhausted => "boost_budget_exhausted",
            Self::BoostCapLimit => "boost_cap_limit",
            Self::CutCapLimit => "cut_cap_limit",
            Self::NarrowNotchBoostExcluded => "narrow_notch_boost_excluded",
            Self::CutOnlyMode => "cut_only_mode",
            Self::FilterCountLimit => "filter_count_limit",
            Self::MinSeparationConstraint => "min_separation_constraint",
            Self::NoImprovingCandidate => "no_improving_candidate",
            Self::ResidualExcessNotCorrected => "residual_excess_not_corrected",
        }
    }
}

/// Residual issue / rejected residual region reported in the proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct ResidualIssue {
    /// Worst-point frequency (Hz).
    pub frequency_hz: f64,
    /// Signed residual at the worst point (`measured + correction - target`, dB).
    pub residual_db: f64,
    /// Absolute depth/excess magnitude (dB).
    pub magnitude_db: f64,
    /// Region start frequency (Hz).
    pub region_min_hz: f64,
    /// Region end frequency (Hz).
    pub region_max_hz: f64,
    /// Region width in octaves.
    pub region_width_oct: f64,
    /// Blocked/unresolved reason.
    pub reason: ResidualReason,
}

/// Per-region residual metrics.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionResidual {
    /// Stable region name.
    pub region: &'static str,
    /// Nominal region lower frequency (Hz).
    pub min_hz: f64,
    /// Nominal region upper frequency (Hz).
    pub max_hz: f64,
    /// Grid points in the region.
    pub point_count: usize,
    /// Weighted RMS residual in the region (dB).
    pub weighted_rms_error_db: f64,
    /// Maximum absolute residual in the region (dB).
    pub max_abs_error_db: f64,
}

/// Modeled response metrics over the analysis grid.
#[derive(Debug, Clone, PartialEq)]
pub struct ResponseMetrics {
    /// Weighted RMS error vs target (dB).
    pub weighted_rms_error_db: f64,
    /// Weighted maximum absolute error vs target (dB).
    pub weighted_max_abs_error_db: f64,
    /// Unweighted maximum absolute error vs target (dB).
    pub max_abs_error_db: f64,
    /// Maximum signed residual (`modeled - target`, dB).
    pub max_residual_db: f64,
    /// Minimum signed residual (`modeled - target`, dB).
    pub min_residual_db: f64,
    /// Sum of positive band gains (dB).
    pub total_positive_gain_db: f64,
    /// Modeled maximum boost from positive-gain bands (dB).
    pub predicted_max_boost_db: f64,
    /// Per-region residuals (only regions with grid points).
    pub per_region: Vec<RegionResidual>,
}

/// Baseline-vs-proposed comparison data on the same analysis grid.
#[derive(Debug, Clone, PartialEq)]
pub struct ComparisonMetrics {
    /// Metrics with zero correction (baseline measured response).
    pub baseline: ResponseMetrics,
    /// Metrics with proposed bands applied in the nominal model.
    pub proposed: ResponseMetrics,
    /// `baseline.weighted_rms_error_db - proposed.weighted_rms_error_db`.
    pub weighted_rms_improvement_db: f64,
    /// `baseline.max_abs_error_db - proposed.max_abs_error_db`.
    pub max_abs_improvement_db: f64,
    /// Baseline modeled response (`measured_db` on grid, no EQ applied).
    pub baseline_modeled_db: Vec<f64>,
    /// Proposed modeled response (`measured_db + nominal correction`).
    pub proposed_modeled_db: Vec<f64>,
    /// Nominal EQ correction in dB on the grid.
    pub correction_db: Vec<f64>,
    /// Baseline residual (`baseline_modeled_db - target_db`).
    pub baseline_error_db: Vec<f64>,
    /// Proposed residual (`proposed_modeled_db - target_db`).
    pub proposed_error_db: Vec<f64>,
}

/// Residual confidence derived only from supplied per-point uncertainty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResidualConfidence {
    /// All post-fit residuals are within supplied per-point uncertainty.
    WithinMeasurementUncertainty,
    /// At least one post-fit residual exceeds supplied uncertainty.
    BeyondMeasurementUncertainty,
    /// No uncertainty was supplied; confidence cannot be assessed.
    UncertaintyNotSupplied,
}

impl ResidualConfidence {
    /// Stable snake_case label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WithinMeasurementUncertainty => "within_measurement_uncertainty",
            Self::BeyondMeasurementUncertainty => "beyond_measurement_uncertainty",
            Self::UncertaintyNotSupplied => "uncertainty_not_supplied",
        }
    }
}

/// Summary of supplied uncertainty versus final residual.
#[derive(Debug, Clone, PartialEq)]
pub struct ResidualUncertaintySummary {
    /// Whether per-point uncertainty was supplied.
    pub supplied: bool,
    /// Maximum supplied uncertainty on the grid (dB).
    pub max_uncertainty_db: Option<f64>,
    /// Weighted mean supplied uncertainty on the grid (dB).
    pub weighted_mean_uncertainty_db: Option<f64>,
    /// Points where `|proposed residual| <= uncertainty`.
    pub points_within_uncertainty: Option<usize>,
    /// Points where `|proposed residual| > uncertainty`.
    pub points_beyond_uncertainty: Option<usize>,
    /// Derived confidence classification.
    pub confidence: ResidualConfidence,
    /// Explicit caveat label.
    pub note: &'static str,
}

/// Effective validated measurement context included in the proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveMeasurement {
    /// Averaged/interpolated measured response on the analysis grid (dB).
    pub measured_db: Vec<f64>,
    /// Optional interpolated standard uncertainty (dB).
    pub uncertainty_db: Option<Vec<f64>>,
    /// Effective objective weights on the analysis grid.
    pub weights: Vec<f64>,
    /// Number of measurement positions combined.
    pub position_count: usize,
    /// Averaging strategy used.
    pub averaging: PositionAveraging,
    /// Caller-supplied flags (echoed; calibration entries are self-declared
    /// only and not validated by this crate).
    pub flags: MeasurementFlags,
    /// Caller self-declared calibrated-SPL label (only true when the caller
    /// passed both `calibrated_spl` and `calibration_validated` true for a
    /// non-phone-mic input; a `CalibrationClaimSelfDeclaredUnvalidated`
    /// warning is emitted and no validation is claimed).
    pub calibrated_spl: bool,
    /// True when input is relative/uncalibrated.
    pub uncalibrated_relative: bool,
}

/// Target metadata and evaluated values used by the proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetUsed {
    /// Target provenance.
    pub source: TargetSource,
    /// Optional label.
    pub label: Option<String>,
    /// True when this target overrides/bypasses a global target.
    pub overrides_global_target: bool,
    /// Control-point frequencies if the curve was control-point based.
    pub control_point_frequencies_hz: Option<Vec<f64>>,
    /// Control-point values if the control-point curve was used.
    pub control_point_values_db: Option<Vec<f64>>,
    /// Analysis grid frequencies (Hz).
    pub frequencies_hz: Vec<f64>,
    /// Target values on the analysis grid (dB).
    pub target_db: Vec<f64>,
}

/// Explicit proposal-only safety/evidence flags.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ProposalFlags {
    /// Always `true`.
    pub proposal_only: bool,
    /// Always `true`.
    pub requires_user_review: bool,
    /// Always `false`.
    pub auto_apply: bool,
    /// Always `true`.
    pub hardware_gate_required: bool,
    /// Always `false`.
    pub measured_before_after: bool,
    /// Always `false`.
    pub dsp_effect_verified: bool,
    /// Always `false`.
    pub hardware_validated: bool,
    /// Nominal model label (`nominal-unmeasured`).
    pub model_label: &'static str,
    /// Model classification (`INFERRED_NOMINAL_MODEL`).
    pub model_classification: &'static str,
    /// Whether the caller self-declared the input measurement as calibrated
    /// SPL (self-declaration only; no validation workflow exists here).
    pub input_calibrated_spl: bool,
}

impl ProposalFlags {
    fn new(input_calibrated_spl: bool) -> Self {
        Self {
            proposal_only: true,
            requires_user_review: true,
            auto_apply: false,
            hardware_gate_required: true,
            measured_before_after: false,
            dsp_effect_verified: false,
            hardware_validated: false,
            model_label: PEQ_RESPONSE_LABEL,
            model_classification: PEQ_RESPONSE_CLASSIFICATION,
            input_calibrated_spl,
        }
    }
}

/// Non-fatal proposal warnings (never a calibration/verification claim).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalWarning {
    /// Input was relative/uncalibrated (not absolute SPL).
    UncalibratedRelativeInput,
    /// Caller self-declared calibration flags were passed true; no
    /// calibration-chain validation exists in this crate.
    CalibrationClaimSelfDeclaredUnvalidated,
    /// Model is nominal and unmeasured.
    NominalModelUnmeasured,
    /// No measured before/after verification exists.
    NoMeasuredBeforeAfter,
    /// No measurement uncertainty was supplied.
    UncertaintyNotSupplied,
    /// Cuts-only mode was active.
    CutsOnlyMode,
    /// Boost budget/cap limited the proposal.
    BoostBudgetLimited,
}

impl ProposalWarning {
    /// Stable snake_case label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UncalibratedRelativeInput => "uncalibrated_relative_input",
            Self::CalibrationClaimSelfDeclaredUnvalidated => {
                "calibration_claim_self_declared_unvalidated"
            }
            Self::NominalModelUnmeasured => "nominal_model_unmeasured",
            Self::NoMeasuredBeforeAfter => "no_measured_before_after",
            Self::UncertaintyNotSupplied => "uncertainty_not_supplied",
            Self::CutsOnlyMode => "cuts_only_mode",
            Self::BoostBudgetLimited => "boost_budget_limited",
        }
    }
}

/// Deterministic optimizer accounting summary.
#[derive(Debug, Clone, PartialEq)]
pub struct OptimizerSummary {
    /// Greedy iterations executed.
    pub iterations: usize,
    /// Deterministic candidate/band evaluations counted.
    pub candidate_evaluations: usize,
    /// Baseline regularized objective (weighted MSE, no bands).
    pub objective_baseline: f64,
    /// Final regularized objective.
    pub objective_proposed: f64,
    /// Configured maximum iterations.
    pub max_iterations: usize,
}

/// Complete deterministic Auto EQ proposal (proposal only; never applied).
#[derive(Debug, Clone, PartialEq)]
pub struct AutoEqProposal {
    /// Export schema version.
    pub proposal_version: &'static str,
    /// Proposal classification label.
    pub classification: &'static str,
    /// Proposal label.
    pub label: &'static str,
    /// Policy/safety note.
    pub policy_note: &'static str,
    /// Explicit proposal-only flags.
    pub flags: ProposalFlags,
    /// Nominal model description.
    pub model: &'static str,
    /// Nominal model assumptions/limits.
    pub model_assumptions: &'static str,
    /// Optional channel label supplied by the caller.
    pub channel_label: Option<String>,
    /// Explicit sample rate used.
    pub sample_rate_hz: f64,
    /// Validated constraints used (unchanged from input).
    pub constraints: AutoEqConstraints,
    /// Target used and override metadata.
    pub target_used: TargetUsed,
    /// Analysis frequency grid (Hz).
    pub analysis_grid_hz: Vec<f64>,
    /// Validated effective measurement context and weights.
    pub effective_measurement: EffectiveMeasurement,
    /// Proposed bands ordered by frequency.
    pub bands: Vec<ProposedPeqBand>,
    /// Number of proposed bands.
    pub filter_count: usize,
    /// High-level status.
    pub status: ProposalStatus,
    /// Optimizer stop reason.
    pub stop_reason: StopReason,
    /// Baseline-vs-proposed modeled metrics and residuals.
    pub metrics: ComparisonMetrics,
    /// Residual issues / rejected or unfilled regions.
    pub residual_issues: Vec<ResidualIssue>,
    /// Residual uncertainty summary.
    pub uncertainty: ResidualUncertaintySummary,
    /// Non-fatal warnings.
    pub warnings: Vec<ProposalWarning>,
    /// Optimizer accounting.
    pub optimizer: OptimizerSummary,
}

/// Result of an optimizer call: either a proposal or a typed refusal.
#[derive(Debug, Clone, PartialEq)]
pub enum AutoEqResult {
    /// Deterministic proposal (proposal only; never applied).
    Proposal(Box<AutoEqProposal>),
    /// Typed refusal with reasons; no fit fabricated.
    Refused(AutoEqRefusal),
}

impl AutoEqResult {
    /// Borrow the proposal if present.
    #[must_use]
    pub fn proposal(&self) -> Option<&AutoEqProposal> {
        match self {
            Self::Proposal(proposal) => Some(proposal),
            Self::Refused(_) => None,
        }
    }

    /// Borrow the refusal if present.
    #[must_use]
    pub fn refusal(&self) -> Option<&AutoEqRefusal> {
        match self {
            Self::Proposal(_) => None,
            Self::Refused(refusal) => Some(refusal),
        }
    }
}

struct ValidatedInput {
    sample_rate_hz: f64,
    nyquist_hz: f64,
    constraints: AutoEqConstraints,
    grid: Vec<f64>,
    measured_db: Vec<f64>,
    uncertainty_db: Option<Vec<f64>>,
    weights: Vec<f64>,
    total_weight: f64,
    target_used: TargetUsed,
    target_db: Vec<f64>,
    effective_flags: MeasurementFlags,
    calibrated_spl: bool,
    position_count: usize,
    averaging: PositionAveraging,
    channel_label: Option<String>,
}

fn refusal(reasons: Vec<RefusalReason>) -> AutoEqResult {
    AutoEqResult::Refused(AutoEqRefusal {
        reasons,
        proposal_created: false,
        hardware_write_attempted: false,
        auto_apply: false,
    })
}

fn push_constraint_reason(
    reasons: &mut Vec<RefusalReason>,
    field: &'static str,
    detail: impl Into<String>,
) {
    reasons.push(RefusalReason::InvalidConstraints {
        field,
        detail: detail.into(),
    });
}

fn validate_sample_rate(sample_rate_hz: f64) -> bool {
    sample_rate_hz.is_finite() && sample_rate_hz > 0.0
}

fn validate_grid(
    grid: &[f64],
    sample_rate_valid: bool,
    nyquist_hz: f64,
    reasons: &mut Vec<RefusalReason>,
) {
    if grid.len() < MIN_ANALYSIS_POINTS {
        reasons.push(RefusalReason::InsufficientGridPoints {
            points: grid.len(),
            min: MIN_ANALYSIS_POINTS,
        });
    }
    for (index, &freq) in grid.iter().enumerate() {
        if !freq.is_finite() {
            reasons.push(RefusalReason::NonFiniteValue {
                field: "grid_hz",
                index: Some(index),
            });
            continue;
        }
        if freq <= 0.0 {
            reasons.push(RefusalReason::NonPositiveValue {
                field: "grid_hz",
                index: Some(index),
            });
            continue;
        }
        if sample_rate_valid && freq > nyquist_hz {
            reasons.push(RefusalReason::FrequencyAboveNyquist {
                field: "grid_hz",
                frequency_hz: freq,
                nyquist_hz,
            });
        }
        if index > 0 {
            let previous = grid[index - 1];
            if previous.is_finite() && previous > 0.0 {
                if freq.total_cmp(&previous) == Ordering::Equal {
                    reasons.push(RefusalReason::DuplicateFrequency {
                        field: "grid_hz",
                        index,
                        value: freq,
                    });
                } else if freq < previous {
                    reasons.push(RefusalReason::NonMonotonicGrid {
                        field: "grid_hz",
                        index,
                        previous,
                        current: freq,
                    });
                }
            }
        }
    }
}

fn validate_flags(sample_rate_hz: f64, flags: &MeasurementFlags, reasons: &mut Vec<RefusalReason>) {
    if flags.units != MeasurementUnits::Decibels {
        reasons.push(RefusalReason::IncompatibleUnits {
            units: flags.units.as_str().to_owned(),
        });
    }
    if flags.clipping_detected {
        reasons.push(RefusalReason::ClippingDetected);
    }
    if flags.low_snr_or_noise_floor_failure {
        reasons.push(RefusalReason::LowSnrOrNoiseFloorFailure);
    }
    if flags.calibrated_spl && !flags.calibration_validated {
        reasons.push(RefusalReason::UnvalidatedCalibrationClaim);
    }
    if flags.phone_mic && flags.calibrated_spl {
        reasons.push(RefusalReason::IncompatibleCalibration {
            detail: "phone microphone cannot be claimed as calibrated SPL",
        });
    }
    if let Some(declared) = flags.sample_rate_hz {
        if !validate_sample_rate(declared) {
            reasons.push(RefusalReason::InvalidSampleRate {
                sample_rate_hz: declared,
            });
        } else if (declared - sample_rate_hz).abs() > 1.0e-9 * sample_rate_hz.abs().max(1.0) {
            reasons.push(RefusalReason::IncompatibleSampleRate {
                input_hz: sample_rate_hz,
                declared_hz: declared,
            });
        }
    }
}

fn validate_position(
    position: &MeasurementPosition,
    position_index: usize,
    sample_rate_valid: bool,
    nyquist_hz: f64,
    reasons: &mut Vec<RefusalReason>,
) {
    let points = position.frequencies_hz.len();
    if points < MIN_ANALYSIS_POINTS {
        reasons.push(RefusalReason::InsufficientMeasurementPoints {
            points,
            min: MIN_ANALYSIS_POINTS,
        });
    }
    if points != position.magnitude_db.len() {
        reasons.push(RefusalReason::LengthMismatch {
            field: "measurement magnitude_db",
            left: points,
            right: position.magnitude_db.len(),
        });
    }
    if let Some(uncertainty) = &position.uncertainty_db {
        if uncertainty.len() != points {
            reasons.push(RefusalReason::LengthMismatch {
                field: "measurement uncertainty_db",
                left: points,
                right: uncertainty.len(),
            });
        }
        for (index, &value) in uncertainty.iter().enumerate() {
            if !value.is_finite() {
                reasons.push(RefusalReason::InvalidUncertainty {
                    position: position_index,
                    index,
                    detail: "must be finite",
                });
            } else if value < 0.0 {
                reasons.push(RefusalReason::InvalidUncertainty {
                    position: position_index,
                    index,
                    detail: "must be >= 0",
                });
            } else if value > MAX_ABS_LEVEL_DB {
                reasons.push(RefusalReason::InvalidUncertainty {
                    position: position_index,
                    index,
                    detail: "exceeds analysis bound",
                });
            }
        }
    }
    for (index, &freq) in position.frequencies_hz.iter().enumerate() {
        if !freq.is_finite() {
            reasons.push(RefusalReason::NonFiniteValue {
                field: "measurement frequency_hz",
                index: Some(index),
            });
            continue;
        }
        if freq <= 0.0 {
            reasons.push(RefusalReason::NonPositiveValue {
                field: "measurement frequency_hz",
                index: Some(index),
            });
            continue;
        }
        if sample_rate_valid && freq > nyquist_hz {
            reasons.push(RefusalReason::FrequencyAboveNyquist {
                field: "measurement frequency_hz",
                frequency_hz: freq,
                nyquist_hz,
            });
        }
        if index > 0 {
            let previous = position.frequencies_hz[index - 1];
            if previous.is_finite() && previous > 0.0 {
                if freq.total_cmp(&previous) == Ordering::Equal {
                    reasons.push(RefusalReason::DuplicateFrequency {
                        field: "measurement frequency_hz",
                        index,
                        value: freq,
                    });
                } else if freq < previous {
                    reasons.push(RefusalReason::NonMonotonicGrid {
                        field: "measurement frequency_hz",
                        index,
                        previous,
                        current: freq,
                    });
                }
            }
        }
    }
    for (index, &value) in position.magnitude_db.iter().enumerate() {
        if !value.is_finite() {
            reasons.push(RefusalReason::NonFiniteValue {
                field: "measurement magnitude_db",
                index: Some(index),
            });
        } else if value.abs() > MAX_ABS_LEVEL_DB {
            reasons.push(RefusalReason::InputLevelOutOfRange {
                field: "measurement magnitude_db",
                index: Some(index),
            });
        }
    }
}

fn validate_positions(
    positions: &[MeasurementPosition],
    grid: &[f64],
    sample_rate_valid: bool,
    nyquist_hz: f64,
    reasons: &mut Vec<RefusalReason>,
) {
    if positions.is_empty() {
        reasons.push(RefusalReason::MissingMeasurement);
        return;
    }
    for (position_index, position) in positions.iter().enumerate() {
        validate_position(
            position,
            position_index,
            sample_rate_valid,
            nyquist_hz,
            reasons,
        );
    }
    let first = &positions[0];
    let first_uncertainty = first.uncertainty_db.is_some();
    for (position_index, position) in positions.iter().enumerate().skip(1) {
        let same_grid = position.frequencies_hz.len() == first.frequencies_hz.len()
            && position
                .frequencies_hz
                .iter()
                .zip(&first.frequencies_hz)
                .all(|(left, right)| left.total_cmp(right) == Ordering::Equal);
        if !same_grid {
            reasons.push(RefusalReason::IncompatiblePositionGrids {
                position: position_index,
            });
        }
        if position.uncertainty_db.is_some() != first_uncertainty {
            reasons.push(RefusalReason::IncompatibleUncertaintyAcrossPositions);
        }
    }
    if !first.frequencies_hz.is_empty()
        && !grid.is_empty()
        && first
            .frequencies_hz
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
    {
        let min_measured = first.frequencies_hz[0];
        let max_measured = first.frequencies_hz[first.frequencies_hz.len() - 1];
        if let (Some(&min_grid), Some(&max_grid)) = (grid.first(), grid.last()) {
            if min_grid < min_measured || max_grid > max_measured {
                reasons.push(RefusalReason::GridOutsideMeasurementRange {
                    min_grid_hz: min_grid,
                    max_grid_hz: max_grid,
                    min_measured_hz: min_measured,
                    max_measured_hz: max_measured,
                });
            }
        }
    }
}

fn validate_weights(weights: Option<&[f64]>, grid_len: usize, reasons: &mut Vec<RefusalReason>) {
    let Some(weights) = weights else {
        return;
    };
    if weights.len() != grid_len {
        reasons.push(RefusalReason::LengthMismatch {
            field: "weights",
            left: weights.len(),
            right: grid_len,
        });
        return;
    }
    let mut sum = 0.0_f64;
    for (index, &weight) in weights.iter().enumerate() {
        if !weight.is_finite() {
            reasons.push(RefusalReason::InvalidWeights {
                index: Some(index),
                detail: "must be finite",
            });
        } else if weight < 0.0 {
            reasons.push(RefusalReason::InvalidWeights {
                index: Some(index),
                detail: "must be >= 0",
            });
        } else {
            sum += weight;
        }
    }
    if !sum.is_finite() || sum <= 0.0 {
        reasons.push(RefusalReason::InvalidWeights {
            index: None,
            detail: "weight sum must be finite and > 0",
        });
    }
}

fn validate_target(
    target: &TargetSpec,
    grid: &[f64],
    sample_rate_valid: bool,
    nyquist_hz: f64,
    reasons: &mut Vec<RefusalReason>,
) {
    match &target.curve {
        TargetCurve::PerGrid { values_db } => {
            if values_db.len() != grid.len() {
                reasons.push(RefusalReason::LengthMismatch {
                    field: "target PerGrid values_db",
                    left: values_db.len(),
                    right: grid.len(),
                });
            }
            for (index, &value) in values_db.iter().enumerate() {
                if !value.is_finite() {
                    reasons.push(RefusalReason::NonFiniteValue {
                        field: "target values_db",
                        index: Some(index),
                    });
                } else if value.abs() > MAX_ABS_LEVEL_DB {
                    reasons.push(RefusalReason::InputLevelOutOfRange {
                        field: "target values_db",
                        index: Some(index),
                    });
                }
            }
        }
        TargetCurve::ControlPoints {
            frequencies_hz,
            values_db,
        } => {
            if frequencies_hz.len() != values_db.len() {
                reasons.push(RefusalReason::LengthMismatch {
                    field: "target control points",
                    left: frequencies_hz.len(),
                    right: values_db.len(),
                });
            }
            if frequencies_hz.len() < 2 {
                reasons.push(RefusalReason::InvalidTargetCurve {
                    detail: "control-point target needs at least 2 points",
                });
            }
            for (index, &freq) in frequencies_hz.iter().enumerate() {
                if !freq.is_finite() || freq <= 0.0 {
                    reasons.push(RefusalReason::InvalidTargetCurve {
                        detail: "control-point frequencies must be finite and > 0",
                    });
                    let _ = index;
                    continue;
                }
                if sample_rate_valid && freq > nyquist_hz {
                    reasons.push(RefusalReason::FrequencyAboveNyquist {
                        field: "target control point frequency_hz",
                        frequency_hz: freq,
                        nyquist_hz,
                    });
                }
                if index > 0 {
                    let previous = frequencies_hz[index - 1];
                    if previous.is_finite() && previous > 0.0 && freq <= previous {
                        reasons.push(RefusalReason::InvalidTargetCurve {
                            detail: "control-point frequencies must be strictly increasing",
                        });
                    }
                }
            }
            for (index, &value) in values_db.iter().enumerate() {
                if !value.is_finite() {
                    reasons.push(RefusalReason::NonFiniteValue {
                        field: "target values_db",
                        index: Some(index),
                    });
                } else if value.abs() > MAX_ABS_LEVEL_DB {
                    reasons.push(RefusalReason::InputLevelOutOfRange {
                        field: "target values_db",
                        index: Some(index),
                    });
                }
            }
            if frequencies_hz.len() >= 2
                && frequencies_hz.iter().all(|v| v.is_finite() && *v > 0.0)
                && !grid.is_empty()
                && grid.iter().all(|v| v.is_finite() && *v > 0.0)
            {
                let min_target = frequencies_hz[0];
                let max_target = frequencies_hz[frequencies_hz.len() - 1];
                if grid[0] < min_target || grid[grid.len() - 1] > max_target {
                    reasons.push(RefusalReason::InvalidTargetCurve {
                        detail: "analysis grid outside control-point frequency range (no extrapolation)",
                    });
                }
            }
        }
    }
}

fn validate_constraints(
    constraints: &AutoEqConstraints,
    sample_rate_valid: bool,
    nyquist_hz: f64,
    reasons: &mut Vec<RefusalReason>,
) {
    if !constraints.min_frequency_hz.is_finite()
        || constraints.min_frequency_hz < MIN_FILTER_FREQ_HZ
    {
        push_constraint_reason(
            reasons,
            "min_frequency_hz",
            format!("must be finite and >= policy minimum {MIN_FILTER_FREQ_HZ} Hz"),
        );
    }
    if !constraints.max_frequency_hz.is_finite()
        || constraints.max_frequency_hz > MAX_FILTER_FREQ_HZ
    {
        push_constraint_reason(
            reasons,
            "max_frequency_hz",
            format!("must be finite and <= policy maximum {MAX_FILTER_FREQ_HZ} Hz"),
        );
    }
    if constraints.min_frequency_hz.is_finite()
        && constraints.max_frequency_hz.is_finite()
        && constraints.min_frequency_hz >= constraints.max_frequency_hz
    {
        push_constraint_reason(
            reasons,
            "max_frequency_hz",
            "must be greater than min_frequency_hz",
        );
    }
    if sample_rate_valid
        && constraints.max_frequency_hz.is_finite()
        && constraints.max_frequency_hz >= nyquist_hz
    {
        push_constraint_reason(
            reasons,
            "max_frequency_hz",
            "must be below Nyquist for the configured sample rate",
        );
    }
    if !constraints.max_boost_db.is_finite()
        || constraints.max_boost_db < 0.0
        || constraints.max_boost_db > MAX_BOOST_DB_LIMIT
    {
        push_constraint_reason(
            reasons,
            "max_boost_db",
            format!("must be finite in 0..={MAX_BOOST_DB_LIMIT}"),
        );
    }
    if !constraints.max_cut_db.is_finite()
        || constraints.max_cut_db < 0.0
        || constraints.max_cut_db > MAX_CUT_DB_LIMIT
    {
        push_constraint_reason(
            reasons,
            "max_cut_db",
            format!("must be finite in 0..={MAX_CUT_DB_LIMIT}"),
        );
    }
    if constraints.max_boost_db.is_finite()
        && constraints.max_cut_db.is_finite()
        && constraints.max_boost_db == 0.0
        && constraints.max_cut_db == 0.0
    {
        push_constraint_reason(reasons, "max_cut_db", "gain limits cannot both be zero");
    }
    if constraints.cuts_only && constraints.max_cut_db.is_finite() && constraints.max_cut_db == 0.0
    {
        push_constraint_reason(
            reasons,
            "max_cut_db",
            "cuts-only mode requires max_cut_db > 0",
        );
    }
    let min_bw_ok = constraints.min_bandwidth_oct.is_finite()
        && constraints.min_bandwidth_oct >= MIN_OCTAVE_BANDWIDTH
        && constraints.min_bandwidth_oct <= MAX_OCTAVE_BANDWIDTH;
    let max_bw_ok = constraints.max_bandwidth_oct.is_finite()
        && constraints.max_bandwidth_oct >= MIN_OCTAVE_BANDWIDTH
        && constraints.max_bandwidth_oct <= MAX_OCTAVE_BANDWIDTH;
    if !min_bw_ok {
        push_constraint_reason(
            reasons,
            "min_bandwidth_oct",
            format!("must be finite in {MIN_OCTAVE_BANDWIDTH}..={MAX_OCTAVE_BANDWIDTH}"),
        );
    }
    if !max_bw_ok {
        push_constraint_reason(
            reasons,
            "max_bandwidth_oct",
            format!("must be finite in {MIN_OCTAVE_BANDWIDTH}..={MAX_OCTAVE_BANDWIDTH}"),
        );
    }
    if min_bw_ok && max_bw_ok && constraints.min_bandwidth_oct > constraints.max_bandwidth_oct {
        push_constraint_reason(
            reasons,
            "min_bandwidth_oct",
            "must not exceed max_bandwidth_oct",
        );
    }
    if min_bw_ok
        && max_bw_ok
        && (!constraints.min_boost_bandwidth_oct.is_finite()
            || constraints.min_boost_bandwidth_oct < constraints.min_bandwidth_oct
            || constraints.min_boost_bandwidth_oct > constraints.max_bandwidth_oct)
    {
        push_constraint_reason(
            reasons,
            "min_boost_bandwidth_oct",
            "must be finite within min_bandwidth_oct..=max_bandwidth_oct",
        );
    }
    let slots_ok = constraints.available_band_slots >= 1
        && constraints.available_band_slots <= MAX_BAND_SLOTS_LIMIT;
    if !slots_ok {
        push_constraint_reason(
            reasons,
            "available_band_slots",
            format!("must be in 1..={MAX_BAND_SLOTS_LIMIT}"),
        );
    }
    if slots_ok {
        let mut seen = Vec::with_capacity(constraints.blocked_slots.len());
        let mut slots_ok_local = true;
        for &slot in &constraints.blocked_slots {
            if slot >= constraints.available_band_slots {
                push_constraint_reason(
                    reasons,
                    "blocked_slots",
                    format!(
                        "slot {slot} is outside 0..{}",
                        constraints.available_band_slots
                    ),
                );
                slots_ok_local = false;
            } else if seen.contains(&slot) {
                push_constraint_reason(
                    reasons,
                    "blocked_slots",
                    format!("duplicate blocked slot {slot}"),
                );
                slots_ok_local = false;
            } else {
                seen.push(slot);
            }
        }
        let usable = constraints
            .available_band_slots
            .saturating_sub(constraints.blocked_slots.len());
        if slots_ok_local && usable == 0 {
            push_constraint_reason(
                reasons,
                "blocked_slots",
                "no usable band slots remain after blocked slots",
            );
        } else if constraints.max_filter_count > usable {
            push_constraint_reason(
                reasons,
                "max_filter_count",
                format!("must be <= usable band slots ({usable})"),
            );
        }
    }
    if !constraints.max_total_boost_db.is_finite()
        || constraints.max_total_boost_db < 0.0
        || constraints.max_total_boost_db > MAX_TOTAL_BOOST_BUDGET_DB_LIMIT
    {
        push_constraint_reason(
            reasons,
            "max_total_boost_db",
            format!("must be finite in 0..={MAX_TOTAL_BOOST_BUDGET_DB_LIMIT}"),
        );
    }
    if !constraints.max_predicted_boost_db.is_finite()
        || constraints.max_predicted_boost_db < 0.0
        || constraints.max_predicted_boost_db > MAX_BOOST_DB_LIMIT
    {
        push_constraint_reason(
            reasons,
            "max_predicted_boost_db",
            format!("must be finite in 0..={MAX_BOOST_DB_LIMIT}"),
        );
    }
    if !constraints.min_frequency_separation_oct.is_finite()
        || constraints.min_frequency_separation_oct < 0.0
        || constraints.min_frequency_separation_oct > 8.0
    {
        push_constraint_reason(
            reasons,
            "min_frequency_separation_oct",
            "must be finite in 0..=8",
        );
    }
    if constraints.max_iterations == 0 || constraints.max_iterations > MAX_ITERATIONS_LIMIT {
        push_constraint_reason(
            reasons,
            "max_iterations",
            format!("must be in 1..={MAX_ITERATIONS_LIMIT}"),
        );
    }
    if !constraints.convergence_tolerance_db.is_finite()
        || constraints.convergence_tolerance_db < 0.0
        || constraints.convergence_tolerance_db > 24.0
    {
        push_constraint_reason(
            reasons,
            "convergence_tolerance_db",
            "must be finite in 0..=24",
        );
    }
    if !constraints.deep_cancellation_threshold_db.is_finite()
        || constraints.deep_cancellation_threshold_db <= 0.0
        || constraints.deep_cancellation_threshold_db > 60.0
    {
        push_constraint_reason(
            reasons,
            "deep_cancellation_threshold_db",
            "must be finite in (0, 60]",
        );
    }
    let reg = &constraints.regularization;
    for (field, value) in [
        (
            "regularization.filter_count_penalty",
            reg.filter_count_penalty,
        ),
        (
            "regularization.boost_penalty_per_db2",
            reg.boost_penalty_per_db2,
        ),
        (
            "regularization.cut_penalty_per_db2",
            reg.cut_penalty_per_db2,
        ),
        (
            "regularization.bandwidth_penalty_per_oct",
            reg.bandwidth_penalty_per_oct,
        ),
        (
            "regularization.density_penalty_per_pair",
            reg.density_penalty_per_pair,
        ),
    ] {
        if !value.is_finite() || value < 0.0 {
            push_constraint_reason(reasons, field, "must be finite and >= 0");
        }
    }
    if !reg.density_reference_oct.is_finite()
        || reg.density_reference_oct < 0.0
        || reg.density_reference_oct > 8.0
    {
        push_constraint_reason(
            reasons,
            "regularization.density_reference_oct",
            "must be finite in 0..=8",
        );
    }
}

fn combine_positions(
    positions: &[MeasurementPosition],
    averaging: PositionAveraging,
) -> Result<(Vec<f64>, Option<Vec<f64>>), RefusalReason> {
    let first = &positions[0];
    let frequencies = first.frequencies_hz.clone();
    let mut measured = vec![0.0_f64; frequencies.len()];
    if positions.len() == 1 {
        measured.clone_from(&first.magnitude_db);
    } else if averaging == PositionAveraging::ArithmeticDb {
        let count = positions.len() as f64;
        for (index, out) in measured.iter_mut().enumerate() {
            let sum: f64 = positions
                .iter()
                .map(|position| position.magnitude_db[index])
                .sum();
            *out = sum / count;
        }
    } else {
        let count = positions.len() as f64;
        for (index, out) in measured.iter_mut().enumerate() {
            let mut power_sum = 0.0_f64;
            for position in positions {
                let power = 10.0_f64.powf(position.magnitude_db[index] / 10.0);
                if !power.is_finite() {
                    return Err(RefusalReason::NumericalOverflow {
                        field: "power_average_power",
                    });
                }
                power_sum += power;
            }
            let mean_power = power_sum / count;
            if !mean_power.is_finite() || mean_power <= 0.0 {
                return Err(RefusalReason::NumericalOverflow {
                    field: "power_average_mean",
                });
            }
            *out = 10.0 * mean_power.log10();
        }
    }
    if measured.iter().any(|value| !value.is_finite()) {
        return Err(RefusalReason::NumericalOverflow {
            field: "combined_measurement_db",
        });
    }
    let uncertainty = if let Some(first_uncertainty) = &first.uncertainty_db {
        let count_sq = (positions.len() as f64) * (positions.len() as f64);
        let mut combined = vec![0.0_f64; frequencies.len()];
        for (index, out) in combined.iter_mut().enumerate() {
            let mut sum_sq = 0.0_f64;
            for position in positions {
                let value = position
                    .uncertainty_db
                    .as_ref()
                    .map_or(first_uncertainty[index], |values| values[index]);
                sum_sq += value * value;
            }
            *out = (sum_sq / count_sq).sqrt();
        }
        if combined.iter().any(|value| !value.is_finite()) {
            return Err(RefusalReason::NumericalOverflow {
                field: "combined_uncertainty_db",
            });
        }
        Some(combined)
    } else {
        None
    };
    Ok((measured, uncertainty))
}

#[allow(clippy::needless_pass_by_value)]
fn map_interpolation_error(error: crate::grid::GridError, field: &'static str) -> RefusalReason {
    match error {
        crate::grid::GridError::OutOfMeasuredRange {
            target_hz,
            min_hz,
            max_hz,
        } => match field {
            "target" => RefusalReason::InvalidTargetCurve {
                detail: "analysis grid outside control-point frequency range (no extrapolation)",
            },
            _ => RefusalReason::GridOutsideMeasurementRange {
                min_grid_hz: target_hz,
                max_grid_hz: target_hz,
                min_measured_hz: min_hz,
                max_measured_hz: max_hz,
            },
        },
        crate::grid::GridError::NonFinite {
            field: inner,
            index,
        } => RefusalReason::NonFiniteValue {
            field: inner,
            index,
        },
        _ => RefusalReason::InvalidTargetCurve {
            detail: "target/grid interpolation failed validation",
        },
    }
}

fn build_validated(input: &AutoEqInput) -> Result<ValidatedInput, Vec<RefusalReason>> {
    let mut reasons = Vec::new();
    let sample_rate_valid = validate_sample_rate(input.sample_rate_hz);
    if !sample_rate_valid {
        reasons.push(RefusalReason::InvalidSampleRate {
            sample_rate_hz: input.sample_rate_hz,
        });
    }
    let nyquist_hz = if sample_rate_valid {
        input.sample_rate_hz / 2.0
    } else {
        0.0
    };

    validate_grid(&input.grid_hz, sample_rate_valid, nyquist_hz, &mut reasons);
    validate_flags(input.sample_rate_hz, &input.measurement.flags, &mut reasons);
    validate_positions(
        &input.measurement.positions,
        &input.grid_hz,
        sample_rate_valid,
        nyquist_hz,
        &mut reasons,
    );
    validate_weights(input.weights.as_deref(), input.grid_hz.len(), &mut reasons);
    validate_target(
        &input.target,
        &input.grid_hz,
        sample_rate_valid,
        nyquist_hz,
        &mut reasons,
    );
    validate_constraints(
        &input.constraints,
        sample_rate_valid,
        nyquist_hz,
        &mut reasons,
    );

    let grid_valid = input.grid_hz.len() >= MIN_ANALYSIS_POINTS
        && input
            .grid_hz
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
        && input.grid_hz.windows(2).all(|pair| pair[0] < pair[1]);
    let constraints_valid = input.constraints.min_frequency_hz.is_finite()
        && input.constraints.max_frequency_hz.is_finite()
        && input.constraints.min_frequency_hz >= MIN_FILTER_FREQ_HZ
        && input.constraints.max_frequency_hz <= MAX_FILTER_FREQ_HZ
        && input.constraints.min_frequency_hz < input.constraints.max_frequency_hz;
    if grid_valid && constraints_valid && sample_rate_valid {
        let has_eligible = input.grid_hz.iter().any(|&freq| {
            freq >= input.constraints.min_frequency_hz
                && freq <= input.constraints.max_frequency_hz
                && freq < nyquist_hz
        });
        if !has_eligible {
            reasons.push(RefusalReason::NoEligibleFilterFrequencies {
                min_hz: input.constraints.min_frequency_hz,
                max_hz: input.constraints.max_frequency_hz,
            });
        }
    }

    if !reasons.is_empty() {
        if input.measurement.flags.calibrated_spl || input.measurement.flags.calibration_validated {
            reasons.push(RefusalReason::SelfDeclaredCalibrationUnvalidated);
        }
        return Err(reasons);
    }

    let (combined_measured, combined_uncertainty) =
        combine_positions(&input.measurement.positions, input.measurement.averaging)
            .map_err(|reason| vec![reason])?;

    let measurement_freqs = &input.measurement.positions[0].frequencies_hz;
    let measured_db = interpolate_db_curve(measurement_freqs, &combined_measured, &input.grid_hz)
        .map_err(|error| vec![map_interpolation_error(error, "measurement")])?;
    let uncertainty_db = match combined_uncertainty {
        Some(values) => Some(
            interpolate_db_curve(measurement_freqs, &values, &input.grid_hz)
                .map_err(|error| vec![map_interpolation_error(error, "uncertainty")])?,
        ),
        None => None,
    };

    let (target_db, control_point_frequencies_hz, control_point_values_db) =
        match &input.target.curve {
            TargetCurve::PerGrid { values_db } => (values_db.clone(), None, None),
            TargetCurve::ControlPoints {
                frequencies_hz,
                values_db,
            } => {
                let interpolated = interpolate_db_curve(frequencies_hz, values_db, &input.grid_hz)
                    .map_err(|error| vec![map_interpolation_error(error, "target")])?;
                (
                    interpolated,
                    Some(frequencies_hz.clone()),
                    Some(values_db.clone()),
                )
            }
        };

    let weights = match &input.weights {
        Some(values) => values.clone(),
        None => vec![1.0_f64; input.grid_hz.len()],
    };
    let total_weight: f64 = weights.iter().sum();
    if !total_weight.is_finite() || total_weight <= 0.0 {
        return Err(vec![RefusalReason::InvalidWeights {
            index: None,
            detail: "weight sum must be finite and > 0",
        }]);
    }
    if measured_db.iter().any(|v| !v.is_finite()) || target_db.iter().any(|v| !v.is_finite()) {
        return Err(vec![RefusalReason::NumericalOverflow {
            field: "interpolated_curve",
        }]);
    }

    let calibrated_spl = input.measurement.flags.calibrated_spl
        && input.measurement.flags.calibration_validated
        && !input.measurement.flags.phone_mic;
    let target_used = TargetUsed {
        source: input.target.source,
        label: input.target.label.clone(),
        overrides_global_target: input.target.source == TargetSource::UserEdited,
        control_point_frequencies_hz,
        control_point_values_db,
        frequencies_hz: input.grid_hz.clone(),
        target_db: target_db.clone(),
    };

    Ok(ValidatedInput {
        sample_rate_hz: input.sample_rate_hz,
        nyquist_hz,
        constraints: input.constraints.clone(),
        grid: input.grid_hz.clone(),
        measured_db,
        uncertainty_db,
        weights,
        total_weight,
        target_used,
        target_db,
        effective_flags: input.measurement.flags.clone(),
        calibrated_spl,
        position_count: input.measurement.positions.len(),
        averaging: input.measurement.averaging,
        channel_label: input.channel_label.clone(),
    })
}

#[derive(Debug, Clone)]
struct InternalBand {
    frequency_hz: f64,
    gain_db: f64,
    bandwidth_oct: f64,
}

#[derive(Debug, Clone)]
struct ShapeCandidate {
    center_hz: f64,
    bandwidth_oct: f64,
    shape_db_per_gain: Vec<f64>,
}

#[derive(Debug, Clone)]
struct BestChoice {
    objective: f64,
    center_hz: f64,
    bandwidth_oct: f64,
    gain_db: f64,
}

#[derive(Debug, Clone)]
struct EvalOutcome {
    objective: f64,
    response_db: Vec<f64>,
    residual_db: Vec<f64>,
}

struct SearchContext<'a> {
    validated: &'a ValidatedInput,
    eval_count: usize,
}

fn weighted_mse(
    residual: &[f64],
    weights: &[f64],
    total_weight: f64,
) -> Result<f64, RefusalReason> {
    let mut sum = 0.0_f64;
    for (&r, &w) in residual.iter().zip(weights) {
        sum += w * r * r;
    }
    let mse = sum / total_weight;
    if !mse.is_finite() || mse < 0.0 {
        return Err(RefusalReason::NumericalOverflow {
            field: "weighted_mse",
        });
    }
    Ok(mse)
}

fn weighted_rms(
    residual: &[f64],
    weights: &[f64],
    total_weight: f64,
) -> Result<f64, RefusalReason> {
    Ok(weighted_mse(residual, weights, total_weight)?.sqrt())
}

fn evaluate_band_db(
    grid: &[f64],
    center_hz: f64,
    gain_db: f64,
    bandwidth_oct: f64,
    sample_rate_hz: f64,
) -> Result<Vec<f64>, RefusalReason> {
    let response = peq_response_db(
        grid,
        center_hz,
        gain_db,
        Bandwidth::Octaves(bandwidth_oct),
        sample_rate_hz,
    )
    .map_err(|_| RefusalReason::NumericalOverflow {
        field: "nominal_peq_response",
    })?;
    if response.iter().any(|value| !value.is_finite()) {
        return Err(RefusalReason::NumericalOverflow {
            field: "nominal_peq_response_db",
        });
    }
    Ok(response)
}

fn band_regularization(gain_db: f64, bandwidth_oct: f64, constraints: &AutoEqConstraints) -> f64 {
    let reg = &constraints.regularization;
    let gain = if gain_db > 0.0 {
        reg.boost_penalty_per_db2 * gain_db * gain_db
    } else {
        reg.cut_penalty_per_db2 * gain_db * gain_db
    };
    reg.filter_count_penalty + gain + reg.bandwidth_penalty_per_oct / bandwidth_oct
}

fn density_cost(existing: &[InternalBand], center_hz: f64, constraints: &AutoEqConstraints) -> f64 {
    let reg = &constraints.regularization;
    if reg.density_penalty_per_pair == 0.0 || reg.density_reference_oct <= 0.0 {
        return 0.0;
    }
    let mut cost = 0.0_f64;
    for band in existing {
        let distance = (center_hz / band.frequency_hz).log2().abs();
        if distance < reg.density_reference_oct {
            let delta = reg.density_reference_oct - distance;
            cost += reg.density_penalty_per_pair * delta * delta;
        }
    }
    cost
}

fn center_candidates(validated: &ValidatedInput) -> Vec<f64> {
    let constraints = &validated.constraints;
    let mut eligible = Vec::new();
    for (index, &freq) in validated.grid.iter().enumerate() {
        if freq >= constraints.min_frequency_hz
            && freq <= constraints.max_frequency_hz
            && freq < validated.nyquist_hz
        {
            eligible.push(index);
        }
    }
    if eligible.len() <= MAX_CENTER_CANDIDATES {
        return eligible
            .into_iter()
            .map(|index| validated.grid[index])
            .collect();
    }
    let count = eligible.len();
    let mut out = Vec::with_capacity(MAX_CENTER_CANDIDATES);
    for step in 0..MAX_CENTER_CANDIDATES {
        let index = if step + 1 == MAX_CENTER_CANDIDATES {
            count - 1
        } else {
            (step * (count - 1)) / (MAX_CENTER_CANDIDATES - 1)
        };
        let freq = validated.grid[eligible[index]];
        if out
            .last()
            .is_none_or(|&last: &f64| last.total_cmp(&freq) != Ordering::Equal)
        {
            out.push(freq);
        }
    }
    out
}

fn bandwidth_candidates(constraints: &AutoEqConstraints) -> Vec<f64> {
    let min_bw = constraints.min_bandwidth_oct;
    let max_bw = constraints.max_bandwidth_oct;
    let presets = [
        0.05,
        0.1,
        0.125,
        1.0 / 6.0,
        0.25,
        1.0 / 3.0,
        0.5,
        2.0 / 3.0,
        1.0,
        1.5,
        2.0,
        3.0,
        4.0,
        6.0,
        8.0,
        10.05,
        constraints.min_boost_bandwidth_oct,
    ];
    let mut values: Vec<f64> = presets
        .into_iter()
        .filter(|value| *value >= min_bw && *value <= max_bw)
        .collect();
    values.push(min_bw);
    values.push(max_bw);
    values.sort_by(f64::total_cmp);
    values.dedup_by(|left, right| left.total_cmp(right) == Ordering::Equal);
    values
}

fn separation_ok(
    existing: &[InternalBand],
    center_hz: f64,
    constraints: &AutoEqConstraints,
) -> bool {
    if constraints.min_frequency_separation_oct <= 0.0 {
        return true;
    }
    existing.iter().all(|band| {
        let distance = (center_hz / band.frequency_hz).log2().abs();
        distance >= constraints.min_frequency_separation_oct - 1.0e-12
    })
}

fn build_shape_candidates(
    validated: &ValidatedInput,
) -> Result<Vec<ShapeCandidate>, RefusalReason> {
    let centers = center_candidates(validated);
    let bandwidths = bandwidth_candidates(&validated.constraints);
    let mut out = Vec::with_capacity(centers.len() * bandwidths.len());
    for &center_hz in &centers {
        for &bandwidth_oct in &bandwidths {
            let shape = evaluate_band_db(
                &validated.grid,
                center_hz,
                1.0,
                bandwidth_oct,
                validated.sample_rate_hz,
            )?;
            out.push(ShapeCandidate {
                center_hz,
                bandwidth_oct,
                shape_db_per_gain: shape,
            });
        }
    }
    Ok(out)
}

fn candidate_better(candidate: &BestChoice, current: &BestChoice) -> bool {
    match candidate.objective.total_cmp(&current.objective) {
        Ordering::Less => true,
        Ordering::Greater => false,
        Ordering::Equal => {
            let candidate_cut = candidate.gain_db < 0.0;
            let current_cut = current.gain_db < 0.0;
            if candidate_cut != current_cut {
                return candidate_cut;
            }
            match candidate.center_hz.total_cmp(&current.center_hz) {
                Ordering::Less => true,
                Ordering::Greater => false,
                Ordering::Equal => {
                    match candidate.bandwidth_oct.total_cmp(&current.bandwidth_oct) {
                        Ordering::Less => true,
                        Ordering::Greater => false,
                        Ordering::Equal => {
                            candidate.gain_db.total_cmp(&current.gain_db) == Ordering::Less
                        }
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_with_band(
    context: &mut SearchContext<'_>,
    current_residual: &[f64],
    current_reg: f64,
    current_bands: &[InternalBand],
    current_positive_response: &[f64],
    center_hz: f64,
    bandwidth_oct: f64,
    gain_db: f64,
) -> Result<Option<EvalOutcome>, RefusalReason> {
    let validated = context.validated;
    let constraints = &validated.constraints;
    if gain_db > 0.0 && bandwidth_oct < constraints.min_boost_bandwidth_oct - 1.0e-12 {
        return Ok(None);
    }
    context.eval_count += 1;
    let response = evaluate_band_db(
        &validated.grid,
        center_hz,
        gain_db,
        bandwidth_oct,
        validated.sample_rate_hz,
    )?;
    if gain_db > 0.0 {
        for (index, &value) in response.iter().enumerate() {
            let positive = current_positive_response[index] + value;
            if positive > constraints.max_predicted_boost_db + 1.0e-9 {
                return Ok(None);
            }
        }
    }
    let mut residual = vec![0.0_f64; validated.grid.len()];
    for (index, out) in residual.iter_mut().enumerate() {
        *out = current_residual[index] + response[index];
        if !out.is_finite() {
            return Err(RefusalReason::NumericalOverflow {
                field: "candidate_residual_db",
            });
        }
    }
    let mse = weighted_mse(&residual, &validated.weights, validated.total_weight)?;
    let reg = current_reg
        + band_regularization(gain_db, bandwidth_oct, constraints)
        + density_cost(current_bands, center_hz, constraints);
    let objective = mse + reg;
    if !objective.is_finite() {
        return Err(RefusalReason::NumericalOverflow {
            field: "candidate_objective",
        });
    }
    Ok(Some(EvalOutcome {
        objective,
        response_db: response,
        residual_db: residual,
    }))
}

#[allow(clippy::too_many_arguments)]
fn refine_gain(
    context: &mut SearchContext<'_>,
    current_residual: &[f64],
    current_reg: f64,
    current_bands: &[InternalBand],
    current_positive_response: &[f64],
    center_hz: f64,
    bandwidth_oct: f64,
    lower: f64,
    upper: f64,
) -> Result<Option<(f64, EvalOutcome)>, RefusalReason> {
    let mut feasible_upper = upper;
    if feasible_upper > 0.0
        && evaluate_with_band(
            context,
            current_residual,
            current_reg,
            current_bands,
            current_positive_response,
            center_hz,
            bandwidth_oct,
            feasible_upper,
        )?
        .is_none()
    {
        let mut lo = 0.0_f64;
        let mut hi = feasible_upper;
        for _ in 0..FEASIBLE_GAIN_BISECTION_ITERATIONS {
            let mid = lo + (hi - lo) * 0.5;
            if evaluate_with_band(
                context,
                current_residual,
                current_reg,
                current_bands,
                current_positive_response,
                center_hz,
                bandwidth_oct,
                mid,
            )?
            .is_some()
            {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        feasible_upper = lo;
    }
    if lower > feasible_upper {
        return Ok(None);
    }
    if (feasible_upper - lower).abs() < 1.0e-12 {
        if let Some(outcome) = evaluate_with_band(
            context,
            current_residual,
            current_reg,
            current_bands,
            current_positive_response,
            center_hz,
            bandwidth_oct,
            lower,
        )? {
            return Ok(Some((lower, outcome)));
        }
        return Ok(None);
    }
    let span = feasible_upper - lower;
    let steps = GAIN_SEARCH_GRID_POINTS - 1;
    let mut best: Option<(f64, EvalOutcome)> = None;
    let mut sampled: Vec<f64> = Vec::with_capacity(GAIN_SEARCH_GRID_POINTS);
    for step in 0..GAIN_SEARCH_GRID_POINTS {
        let gain = if step == 0 {
            lower
        } else if step == steps {
            feasible_upper
        } else {
            lower + span * (step as f64) / (steps as f64)
        };
        sampled.push(gain);
        if let Some(outcome) = evaluate_with_band(
            context,
            current_residual,
            current_reg,
            current_bands,
            current_positive_response,
            center_hz,
            bandwidth_oct,
            gain,
        )? {
            let replace = match &best {
                None => true,
                Some((best_gain, best_outcome)) => {
                    outcome.objective < best_outcome.objective - 1.0e-15
                        || ((outcome.objective - best_outcome.objective).abs() <= 1.0e-15
                            && gain.abs() < best_gain.abs())
                }
            };
            if replace {
                best = Some((gain, outcome));
            }
        }
    }
    let Some((mut best_gain, mut best_outcome)) = best else {
        return Ok(None);
    };
    let best_index = sampled
        .iter()
        .position(|value| value.total_cmp(&best_gain) == Ordering::Equal)
        .unwrap_or(0);
    let mut lo = sampled[best_index.saturating_sub(1)];
    let mut hi = sampled[(best_index + 1).min(sampled.len() - 1)];
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    for _ in 0..GAIN_TERNARY_ITERATIONS {
        let left = lo + (hi - lo) / 3.0;
        let right = hi - (hi - lo) / 3.0;
        let left_val = evaluate_with_band(
            context,
            current_residual,
            current_reg,
            current_bands,
            current_positive_response,
            center_hz,
            bandwidth_oct,
            left,
        )?;
        let right_val = evaluate_with_band(
            context,
            current_residual,
            current_reg,
            current_bands,
            current_positive_response,
            center_hz,
            bandwidth_oct,
            right,
        )?;
        let left_obj = left_val
            .as_ref()
            .map_or(f64::INFINITY, |outcome| outcome.objective);
        let right_obj = right_val
            .as_ref()
            .map_or(f64::INFINITY, |outcome| outcome.objective);
        if left_obj <= right_obj {
            hi = right;
            if let Some(outcome) = left_val {
                if outcome.objective < best_outcome.objective {
                    best_gain = left;
                    best_outcome = outcome;
                }
            }
        } else {
            lo = left;
            if let Some(outcome) = right_val {
                if outcome.objective < best_outcome.objective {
                    best_gain = right;
                    best_outcome = outcome;
                }
            }
        }
    }
    Ok(Some((best_gain, best_outcome)))
}

struct OptimizerOutput {
    bands: Vec<InternalBand>,
    correction_db: Vec<f64>,
    residual_db: Vec<f64>,
    total_positive_gain_db: f64,
    predicted_max_boost_db: f64,
    objective_baseline: f64,
    objective_proposed: f64,
    iterations: usize,
    eval_count: usize,
    stop_reason: StopReason,
    narrow_boost_blocked_centers: Vec<f64>,
    min_separation_blocked_centers: Vec<f64>,
    boost_cap_blocked_centers: Vec<f64>,
}

#[allow(clippy::too_many_lines)]
fn run_optimizer(validated: &ValidatedInput) -> Result<OptimizerOutput, RefusalReason> {
    let constraints = &validated.constraints;
    let n = validated.grid.len();
    let mut residual = vec![0.0_f64; n];
    for (index, out) in residual.iter_mut().enumerate() {
        *out = validated.measured_db[index] - validated.target_db[index];
        if !out.is_finite() {
            return Err(RefusalReason::NumericalOverflow {
                field: "baseline_residual_db",
            });
        }
    }
    let baseline_mse = weighted_mse(&residual, &validated.weights, validated.total_weight)?;
    let baseline_rms = baseline_mse.sqrt();
    let objective_baseline = baseline_mse;

    if baseline_rms <= constraints.convergence_tolerance_db {
        return Ok(OptimizerOutput {
            bands: Vec::new(),
            correction_db: vec![0.0_f64; n],
            residual_db: residual,
            total_positive_gain_db: 0.0,
            predicted_max_boost_db: 0.0,
            objective_baseline,
            objective_proposed: objective_baseline,
            iterations: 0,
            eval_count: 0,
            stop_reason: StopReason::NoCorrectionNeeded,
            narrow_boost_blocked_centers: Vec::new(),
            min_separation_blocked_centers: Vec::new(),
            boost_cap_blocked_centers: Vec::new(),
        });
    }

    let shapes = build_shape_candidates(validated)?;
    let centers = center_candidates(validated);
    let bandwidths = bandwidth_candidates(constraints);
    let mut context = SearchContext {
        validated,
        eval_count: shapes.len(),
    };
    let mut bands: Vec<InternalBand> = Vec::new();
    let mut current_correction = vec![0.0_f64; n];
    let mut current_residual = residual;
    let mut current_positive_response = vec![0.0_f64; n];
    let mut total_positive_gain = 0.0_f64;
    let mut current_reg = 0.0_f64;
    let mut current_objective = objective_baseline;
    let mut iterations = 0usize;
    let mut narrow_boost_blocked_centers: Vec<f64> = Vec::new();
    let mut min_separation_blocked_centers: Vec<f64> = Vec::new();
    let mut boost_cap_blocked_centers: Vec<f64> = Vec::new();
    let stop_reason;

    loop {
        let rms = weighted_rms(
            &current_residual,
            &validated.weights,
            validated.total_weight,
        )?;
        if rms <= constraints.convergence_tolerance_db {
            stop_reason = StopReason::Converged;
            break;
        }
        if bands.len() >= constraints.max_filter_count {
            stop_reason = StopReason::FilterLimit;
            break;
        }
        if iterations >= constraints.max_iterations {
            stop_reason = StopReason::IterationLimit;
            break;
        }

        let remaining_total_boost = (constraints.max_total_boost_db - total_positive_gain).max(0.0);
        let mut best_choice: Option<BestChoice> = None;
        let mut saw_cut_only_block = false;
        let mut saw_boost_budget_block = false;

        for shape in &shapes {
            let separation_allowed = separation_ok(&bands, shape.center_hz, constraints);
            let mut numer = 0.0_f64;
            let mut denom = 0.0_f64;
            for (index, &shape_value) in shape.shape_db_per_gain.iter().enumerate() {
                let weight = validated.weights[index];
                numer += weight * shape_value * current_residual[index];
                denom += weight * shape_value * shape_value;
            }
            if !numer.is_finite() || !denom.is_finite() || denom <= 1.0e-12 {
                continue;
            }
            let raw_gain = -numer / denom;
            if !raw_gain.is_finite() {
                continue;
            }
            let physical_gain = raw_gain.clamp(-constraints.max_cut_db, constraints.max_boost_db);
            let boost_bandwidth_ok =
                shape.bandwidth_oct >= constraints.min_boost_bandwidth_oct - 1.0e-12;
            let upper = if constraints.cuts_only || !boost_bandwidth_ok {
                0.0
            } else {
                constraints.max_boost_db.min(remaining_total_boost).max(0.0)
            };
            let lower = -constraints.max_cut_db;
            let gain = raw_gain.clamp(lower, upper);
            let boost_cap_limited = raw_gain > constraints.max_boost_db + 1.0e-9;
            let boost_budget_limited = physical_gain > remaining_total_boost + 1.0e-9;

            // Track why an otherwise-improving positive-gain candidate was blocked.
            if separation_allowed
                && physical_gain > 1.0e-9
                && (constraints.cuts_only
                    || !boost_bandwidth_ok
                    || boost_cap_limited
                    || boost_budget_limited
                    || physical_gain > upper + 1.0e-9)
            {
                let mut diag_mse_ok = true;
                let mut sum = 0.0_f64;
                for (index, &shape_value) in shape.shape_db_per_gain.iter().enumerate() {
                    let value = current_residual[index] + physical_gain * shape_value;
                    if !value.is_finite() {
                        diag_mse_ok = false;
                        break;
                    }
                    sum += validated.weights[index] * value * value;
                }
                if diag_mse_ok {
                    let diag_mse = sum / validated.total_weight;
                    let diag_reg = current_reg
                        + band_regularization(physical_gain, shape.bandwidth_oct, constraints)
                        + density_cost(&bands, shape.center_hz, constraints);
                    let diag_obj = diag_mse + diag_reg;
                    if diag_obj.is_finite() && diag_obj < current_objective - 1.0e-12 {
                        if constraints.cuts_only {
                            saw_cut_only_block = true;
                        } else if !boost_bandwidth_ok {
                            narrow_boost_blocked_centers.push(shape.center_hz);
                        } else if physical_gain > upper + 1.0e-9 || boost_budget_limited {
                            saw_boost_budget_block = true;
                        } else if boost_cap_limited {
                            boost_cap_blocked_centers.push(shape.center_hz);
                        } else {
                            saw_boost_budget_block = true;
                        }
                    }
                }
            }
            if gain.abs() < 1.0e-9 {
                continue;
            }

            let mut approx_sum = 0.0_f64;
            let mut approx_ok = true;
            for (index, &shape_value) in shape.shape_db_per_gain.iter().enumerate() {
                let value = current_residual[index] + gain * shape_value;
                if !value.is_finite() {
                    approx_ok = false;
                    break;
                }
                approx_sum += validated.weights[index] * value * value;
            }
            if !approx_ok {
                continue;
            }
            let approx_mse = approx_sum / validated.total_weight;
            let approx_reg = current_reg
                + band_regularization(gain, shape.bandwidth_oct, constraints)
                + density_cost(&bands, shape.center_hz, constraints);
            let approx_objective = approx_mse + approx_reg;
            if !approx_objective.is_finite() || approx_objective >= current_objective - 1.0e-12 {
                continue;
            }
            if !separation_allowed {
                min_separation_blocked_centers.push(shape.center_hz);
                continue;
            }
            let candidate = BestChoice {
                objective: approx_objective,
                center_hz: shape.center_hz,
                bandwidth_oct: shape.bandwidth_oct,
                gain_db: gain,
            };
            if best_choice
                .as_ref()
                .is_none_or(|current| candidate_better(&candidate, current))
            {
                best_choice = Some(candidate);
            }
        }

        let Some(choice) = best_choice else {
            stop_reason = if constraints.cuts_only && saw_cut_only_block {
                StopReason::CutOnly
            } else if saw_boost_budget_block {
                StopReason::BoostBudget
            } else if saw_cut_only_block {
                StopReason::CutOnly
            } else {
                StopReason::NoImprovingCandidate
            };
            break;
        };

        let boost_bandwidth_ok =
            choice.bandwidth_oct >= constraints.min_boost_bandwidth_oct - 1.0e-12;
        let upper = if constraints.cuts_only || !boost_bandwidth_ok {
            0.0
        } else {
            constraints
                .max_boost_db
                .min((constraints.max_total_boost_db - total_positive_gain).max(0.0))
                .max(0.0)
        };
        let lower = -constraints.max_cut_db;
        let Some((refined_gain, mut outcome)) = refine_gain(
            &mut context,
            &current_residual,
            current_reg,
            &bands,
            &current_positive_response,
            choice.center_hz,
            choice.bandwidth_oct,
            lower,
            upper,
        )?
        else {
            stop_reason = if constraints.cuts_only {
                StopReason::CutOnly
            } else if saw_boost_budget_block {
                StopReason::BoostBudget
            } else {
                StopReason::NoImprovingCandidate
            };
            break;
        };
        if refined_gain > 0.0 && !boost_bandwidth_ok {
            stop_reason = StopReason::NoImprovingCandidate;
            break;
        }

        // Lightweight deterministic local coordinate refinement on center and
        // bandwidth at the refined gain: try neighbouring candidates.
        let center_index = centers
            .iter()
            .position(|value| value.total_cmp(&choice.center_hz) == Ordering::Equal);
        let bandwidth_index = bandwidths
            .iter()
            .position(|value| value.total_cmp(&choice.bandwidth_oct) == Ordering::Equal);
        let mut refined_center = choice.center_hz;
        let mut refined_bandwidth = choice.bandwidth_oct;
        if let Some(c_idx) = center_index {
            for neighbor in [c_idx.wrapping_sub(1), c_idx + 1] {
                if neighbor < centers.len() && neighbor != c_idx {
                    let candidate_center = centers[neighbor];
                    if !separation_ok(&bands, candidate_center, constraints) {
                        continue;
                    }
                    if let Some(neighbor_outcome) = evaluate_with_band(
                        &mut context,
                        &current_residual,
                        current_reg,
                        &bands,
                        &current_positive_response,
                        candidate_center,
                        refined_bandwidth,
                        refined_gain,
                    )? {
                        if neighbor_outcome.objective < outcome.objective {
                            outcome = neighbor_outcome;
                            refined_center = candidate_center;
                        }
                    }
                }
            }
        }
        if let Some(b_idx) = bandwidth_index {
            for neighbor in [b_idx.wrapping_sub(1), b_idx + 1] {
                if neighbor < bandwidths.len() && neighbor != b_idx {
                    let candidate_bw = bandwidths[neighbor];
                    if refined_gain > 0.0
                        && candidate_bw < constraints.min_boost_bandwidth_oct - 1.0e-12
                    {
                        continue;
                    }
                    if let Some(neighbor_outcome) = evaluate_with_band(
                        &mut context,
                        &current_residual,
                        current_reg,
                        &bands,
                        &current_positive_response,
                        refined_center,
                        candidate_bw,
                        refined_gain,
                    )? {
                        if neighbor_outcome.objective < outcome.objective {
                            outcome = neighbor_outcome;
                            refined_bandwidth = candidate_bw;
                        }
                    }
                }
            }
        }

        if outcome.objective >= current_objective - 1.0e-12 {
            stop_reason = if constraints.cuts_only && choice.gain_db > 0.0 {
                StopReason::CutOnly
            } else if saw_boost_budget_block {
                StopReason::BoostBudget
            } else {
                StopReason::NoImprovingCandidate
            };
            break;
        }
        if refined_center < constraints.min_frequency_hz
            || refined_center > constraints.max_frequency_hz
            || refined_center >= validated.nyquist_hz
        {
            return Err(RefusalReason::InternalInvariant {
                field: "refined_center_out_of_range",
            });
        }
        let q = bandwidth_oct_to_q(refined_bandwidth).map_err(|_| {
            RefusalReason::NumericalOverflow {
                field: "bandwidth_q_conversion",
            }
        })?;
        if !q.is_finite() {
            return Err(RefusalReason::NumericalOverflow {
                field: "bandwidth_q_conversion",
            });
        }

        current_reg += band_regularization(refined_gain, refined_bandwidth, constraints)
            + density_cost(&bands, refined_center, constraints);
        bands.push(InternalBand {
            frequency_hz: refined_center,
            gain_db: refined_gain,
            bandwidth_oct: refined_bandwidth,
        });
        for (index, value) in outcome.response_db.iter().enumerate() {
            current_correction[index] += value;
        }
        current_residual = outcome.residual_db;
        if refined_gain > 0.0 {
            total_positive_gain += refined_gain;
            for (index, value) in outcome.response_db.iter().enumerate() {
                current_positive_response[index] += value;
            }
        }
        current_objective = outcome.objective;
        iterations += 1;
    }

    bands.sort_by(|left, right| {
        left.frequency_hz
            .total_cmp(&right.frequency_hz)
            .then_with(|| left.gain_db.total_cmp(&right.gain_db))
            .then_with(|| left.bandwidth_oct.total_cmp(&right.bandwidth_oct))
    });
    let predicted_max_boost_db = current_positive_response
        .iter()
        .fold(0.0_f64, |acc, &value| acc.max(value));
    if !predicted_max_boost_db.is_finite() {
        return Err(RefusalReason::NumericalOverflow {
            field: "predicted_max_boost_db",
        });
    }
    let objective_proposed = weighted_mse(
        &current_residual,
        &validated.weights,
        validated.total_weight,
    )? + current_reg;
    if !objective_proposed.is_finite() {
        return Err(RefusalReason::NumericalOverflow {
            field: "objective_proposed",
        });
    }
    for centers in [
        &mut narrow_boost_blocked_centers,
        &mut min_separation_blocked_centers,
        &mut boost_cap_blocked_centers,
    ] {
        centers.sort_by(f64::total_cmp);
        centers.dedup_by(|left, right| left.total_cmp(right) == Ordering::Equal);
    }
    Ok(OptimizerOutput {
        bands,
        correction_db: current_correction,
        residual_db: current_residual,
        total_positive_gain_db: total_positive_gain,
        predicted_max_boost_db,
        objective_baseline,
        objective_proposed,
        iterations,
        eval_count: context.eval_count,
        stop_reason,
        narrow_boost_blocked_centers,
        min_separation_blocked_centers,
        boost_cap_blocked_centers,
    })
}

const REGION_DEFS: [(&str, f64, f64); 7] = [
    ("sub_bass", 0.0, 60.0),
    ("bass", 60.0, 250.0),
    ("low_mid", 250.0, 500.0),
    ("mid", 500.0, 2_000.0),
    ("high_mid", 2_000.0, 6_000.0),
    ("presence", 6_000.0, 12_000.0),
    ("treble", 12_000.0, f64::INFINITY),
];

fn build_response_metrics(
    grid: &[f64],
    residual: &[f64],
    weights: &[f64],
    total_weight: f64,
    total_positive_gain_db: f64,
    predicted_max_boost_db: f64,
) -> Result<ResponseMetrics, RefusalReason> {
    let weighted_rms_error_db = weighted_rms(residual, weights, total_weight)?;
    let mut weighted_max_abs_error_db = 0.0_f64;
    let mut max_abs_error_db = 0.0_f64;
    let mut max_residual_db = f64::NEG_INFINITY;
    let mut min_residual_db = f64::INFINITY;
    for (index, &value) in residual.iter().enumerate() {
        let abs = value.abs();
        max_abs_error_db = max_abs_error_db.max(abs);
        if weights[index] > 0.0 {
            weighted_max_abs_error_db = weighted_max_abs_error_db.max(abs);
        }
        max_residual_db = max_residual_db.max(value);
        min_residual_db = min_residual_db.min(value);
    }
    let mut per_region = Vec::new();
    for (name, region_min, region_max) in REGION_DEFS {
        let indices: Vec<usize> = grid
            .iter()
            .enumerate()
            .filter(|&(_, &freq)| freq >= region_min && freq < region_max)
            .map(|(index, _)| index)
            .collect();
        if indices.is_empty() {
            continue;
        }
        let mut region_weight = 0.0_f64;
        let mut region_sum = 0.0_f64;
        let mut region_max = 0.0_f64;
        for &index in &indices {
            let value = residual[index];
            region_weight += weights[index];
            region_sum += weights[index] * value * value;
            region_max = region_max.max(value.abs());
        }
        let region_rms = if region_weight > 0.0 {
            let mse = region_sum / region_weight;
            if !mse.is_finite() {
                return Err(RefusalReason::NumericalOverflow {
                    field: "region_residual",
                });
            }
            mse.sqrt()
        } else {
            0.0
        };
        let last_index = indices[indices.len() - 1];
        let effective_max = if region_max.is_finite() {
            region_max
        } else {
            grid[last_index]
        };
        per_region.push(RegionResidual {
            region: name,
            min_hz: region_min,
            max_hz: effective_max,
            point_count: indices.len(),
            weighted_rms_error_db: region_rms,
            max_abs_error_db: region_max,
        });
    }
    if !weighted_max_abs_error_db.is_finite()
        || !max_abs_error_db.is_finite()
        || !max_residual_db.is_finite()
        || !min_residual_db.is_finite()
        || !total_positive_gain_db.is_finite()
        || !predicted_max_boost_db.is_finite()
    {
        return Err(RefusalReason::NumericalOverflow {
            field: "response_metrics",
        });
    }
    Ok(ResponseMetrics {
        weighted_rms_error_db,
        weighted_max_abs_error_db,
        max_abs_error_db,
        max_residual_db,
        min_residual_db,
        total_positive_gain_db,
        predicted_max_boost_db,
        per_region,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_residual_issues(
    grid: &[f64],
    residual: &[f64],
    band_count: usize,
    constraints: &AutoEqConstraints,
    total_positive_gain_db: f64,
    predicted_max_boost_db: f64,
    stop_reason: StopReason,
    narrow_boost_blocked_centers: &[f64],
    min_separation_blocked_centers: &[f64],
    boost_cap_blocked_centers: &[f64],
) -> Vec<ResidualIssue> {
    let mut issues = Vec::new();
    let threshold = constraints.deep_cancellation_threshold_db;
    let n = grid.len();
    let total_boost_exhausted = total_positive_gain_db >= constraints.max_total_boost_db - 1.0e-9;
    let predicted_boost_exhausted =
        predicted_max_boost_db >= constraints.max_predicted_boost_db - 1.0e-9;
    let at_filter_limit = band_count >= constraints.max_filter_count;

    // Deep dips (measured below target; would need positive gain).
    let mut index = 0usize;
    while index < n {
        if residual[index] > -threshold {
            index += 1;
            continue;
        }
        let start = index;
        while index + 1 < n && residual[index + 1] <= -threshold {
            index += 1;
        }
        let end = index;
        let mut worst = start;
        for probe in start..=end {
            if residual[probe] < residual[worst] {
                worst = probe;
            }
        }
        let depth = -residual[worst];
        let half_depth = depth / 2.0;
        let mut left = worst;
        while left > 0 && residual[left - 1] <= -half_depth {
            left -= 1;
        }
        let mut right = worst;
        while right + 1 < n && residual[right + 1] <= -half_depth {
            right += 1;
        }
        let width_oct = if grid[right] > 0.0 && grid[left] > 0.0 {
            (grid[right] / grid[left]).log2().abs()
        } else {
            0.0
        };
        let narrow = width_oct < constraints.min_boost_bandwidth_oct - 1.0e-12;
        let region_min_hz = grid[left];
        let region_max_hz = grid[right];
        let center_in_region = |centers: &[f64]| {
            centers.iter().any(|center| {
                *center >= region_min_hz - 1.0e-9 && *center <= region_max_hz + 1.0e-9
            })
        };
        let reason = if constraints.cuts_only {
            ResidualReason::CutOnlyMode
        } else if total_boost_exhausted || predicted_boost_exhausted {
            ResidualReason::BoostBudgetExhausted
        } else if at_filter_limit && !narrow {
            ResidualReason::FilterCountLimit
        } else if narrow || center_in_region(narrow_boost_blocked_centers) {
            ResidualReason::NarrowNotchBoostExcluded
        } else if center_in_region(min_separation_blocked_centers) {
            ResidualReason::MinSeparationConstraint
        } else if constraints.max_boost_db <= 0.0 || center_in_region(boost_cap_blocked_centers) {
            ResidualReason::BoostCapLimit
        } else if stop_reason == StopReason::NoImprovingCandidate {
            ResidualReason::NoImprovingCandidate
        } else {
            ResidualReason::DeepCancellationNotFilled
        };
        issues.push(ResidualIssue {
            frequency_hz: grid[worst],
            residual_db: residual[worst],
            magnitude_db: depth,
            region_min_hz: grid[left],
            region_max_hz: grid[right],
            region_width_oct: width_oct,
            reason,
        });
        index = end + 1;
    }

    // Excesses (measured above target; would need a cut).
    index = 0;
    while index < n {
        if residual[index] < threshold {
            index += 1;
            continue;
        }
        let start = index;
        while index + 1 < n && residual[index + 1] >= threshold {
            index += 1;
        }
        let end = index;
        let mut worst = start;
        for probe in start..=end {
            if residual[probe] > residual[worst] {
                worst = probe;
            }
        }
        let excess = residual[worst];
        let half = excess / 2.0;
        let mut left = worst;
        while left > 0 && residual[left - 1] >= half {
            left -= 1;
        }
        let mut right = worst;
        while right + 1 < n && residual[right + 1] >= half {
            right += 1;
        }
        let width_oct = if grid[right] > 0.0 && grid[left] > 0.0 {
            (grid[right] / grid[left]).log2().abs()
        } else {
            0.0
        };
        let reason = if at_filter_limit {
            ResidualReason::FilterCountLimit
        } else if constraints.max_cut_db <= 0.0 {
            ResidualReason::CutCapLimit
        } else {
            ResidualReason::ResidualExcessNotCorrected
        };
        issues.push(ResidualIssue {
            frequency_hz: grid[worst],
            residual_db: residual[worst],
            magnitude_db: excess,
            region_min_hz: grid[left],
            region_max_hz: grid[right],
            region_width_oct: width_oct,
            reason,
        });
        index = end + 1;
    }
    issues
}

fn build_uncertainty_summary(
    residual: &[f64],
    uncertainty_db: Option<&[f64]>,
    weights: &[f64],
    total_weight: f64,
) -> Result<ResidualUncertaintySummary, RefusalReason> {
    if let Some(uncertainty) = uncertainty_db {
        let mut max_uncertainty = 0.0_f64;
        let mut weighted_sum = 0.0_f64;
        let mut within = 0usize;
        let mut beyond = 0usize;
        for (index, &residual_value) in residual.iter().enumerate() {
            let u = uncertainty[index];
            max_uncertainty = max_uncertainty.max(u);
            weighted_sum += weights[index] * u;
            if residual_value.abs() <= u {
                within += 1;
            } else {
                beyond += 1;
            }
        }
        let mean = weighted_sum / total_weight;
        if !max_uncertainty.is_finite() || !mean.is_finite() {
            return Err(RefusalReason::NumericalOverflow {
                field: "uncertainty_summary",
            });
        }
        let confidence = if beyond == 0 {
            ResidualConfidence::WithinMeasurementUncertainty
        } else {
            ResidualConfidence::BeyondMeasurementUncertainty
        };
        Ok(ResidualUncertaintySummary {
            supplied: true,
            max_uncertainty_db: Some(max_uncertainty),
            weighted_mean_uncertainty_db: Some(mean),
            points_within_uncertainty: Some(within),
            points_beyond_uncertainty: Some(beyond),
            confidence,
            note: "derived only from supplied per-point uncertainty; not a measured verification",
        })
    } else {
        Ok(ResidualUncertaintySummary {
            supplied: false,
            max_uncertainty_db: None,
            weighted_mean_uncertainty_db: None,
            points_within_uncertainty: None,
            points_beyond_uncertainty: None,
            confidence: ResidualConfidence::UncertaintyNotSupplied,
            note: "no measurement uncertainty supplied; confidence not assessed",
        })
    }
}

fn build_proposal(
    validated: &ValidatedInput,
    output: OptimizerOutput,
) -> Result<AutoEqProposal, RefusalReason> {
    let constraints = &validated.constraints;
    let n = validated.grid.len();
    let mut proposed_modeled_db = vec![0.0_f64; n];
    for index in 0..n {
        proposed_modeled_db[index] = validated.measured_db[index] + output.correction_db[index];
        if !proposed_modeled_db[index].is_finite() {
            return Err(RefusalReason::NumericalOverflow {
                field: "proposed_modeled_db",
            });
        }
    }
    let baseline_modeled_db = validated.measured_db.clone();
    let mut baseline_error_db = vec![0.0_f64; n];
    let mut proposed_error_db = vec![0.0_f64; n];
    for index in 0..n {
        baseline_error_db[index] = baseline_modeled_db[index] - validated.target_db[index];
        proposed_error_db[index] = proposed_modeled_db[index] - validated.target_db[index];
        if !baseline_error_db[index].is_finite() || !proposed_error_db[index].is_finite() {
            return Err(RefusalReason::NumericalOverflow {
                field: "comparison_residual_db",
            });
        }
    }
    let baseline = build_response_metrics(
        &validated.grid,
        &baseline_error_db,
        &validated.weights,
        validated.total_weight,
        0.0,
        0.0,
    )?;
    let proposed = build_response_metrics(
        &validated.grid,
        &proposed_error_db,
        &validated.weights,
        validated.total_weight,
        output.total_positive_gain_db,
        output.predicted_max_boost_db,
    )?;
    let weighted_rms_improvement_db =
        baseline.weighted_rms_error_db - proposed.weighted_rms_error_db;
    let max_abs_improvement_db = baseline.max_abs_error_db - proposed.max_abs_error_db;
    if !weighted_rms_improvement_db.is_finite() || !max_abs_improvement_db.is_finite() {
        return Err(RefusalReason::NumericalOverflow {
            field: "improvement_metrics",
        });
    }

    let mut available_slots: Vec<usize> = (0..constraints.available_band_slots)
        .filter(|slot| !constraints.blocked_slots.contains(slot))
        .collect();
    if available_slots.len() < output.bands.len() {
        return Err(RefusalReason::InvalidConstraints {
            field: "blocked_slots",
            detail: "fewer usable slots than proposed bands".to_owned(),
        });
    }
    let mut bands = Vec::with_capacity(output.bands.len());
    for (index, band) in output.bands.iter().enumerate() {
        let q = bandwidth_oct_to_q(band.bandwidth_oct).map_err(|_| {
            RefusalReason::NumericalOverflow {
                field: "bandwidth_q_conversion",
            }
        })?;
        if !q.is_finite()
            || !band.frequency_hz.is_finite()
            || !band.gain_db.is_finite()
            || !band.bandwidth_oct.is_finite()
        {
            return Err(RefusalReason::NumericalOverflow {
                field: "proposed_band",
            });
        }
        if band.gain_db > 0.0 && band.bandwidth_oct < constraints.min_boost_bandwidth_oct - 1.0e-12
        {
            return Err(RefusalReason::InternalInvariant {
                field: "proposed_boost_bandwidth",
            });
        }
        if band.gain_db > constraints.max_boost_db + 1.0e-9
            || band.gain_db < -constraints.max_cut_db - 1.0e-9
            || band.frequency_hz < constraints.min_frequency_hz - 1.0e-9
            || band.frequency_hz > constraints.max_frequency_hz + 1.0e-9
            || band.frequency_hz >= validated.nyquist_hz
            || band.bandwidth_oct < constraints.min_bandwidth_oct - 1.0e-12
            || band.bandwidth_oct > constraints.max_bandwidth_oct + 1.0e-12
        {
            return Err(RefusalReason::InternalInvariant {
                field: "proposed_band_constraints",
            });
        }
        bands.push(ProposedPeqBand {
            proposed_slot: available_slots[index],
            frequency_hz: band.frequency_hz,
            gain_db: band.gain_db,
            bandwidth_oct: band.bandwidth_oct,
            q,
            direction: if band.gain_db > 0.0 {
                BandDirection::Boost
            } else {
                BandDirection::Cut
            },
        });
    }
    // Keep the borrow checker honest: available_slots is only consumed for
    // deterministic provisional slot assignment.
    available_slots.clear();

    let status = if bands.is_empty() {
        if output.stop_reason == StopReason::NoCorrectionNeeded {
            ProposalStatus::NoCorrectionNeeded
        } else {
            ProposalStatus::NoImprovingBandFound
        }
    } else {
        ProposalStatus::CorrectionProposed
    };
    let residual_issues = build_residual_issues(
        &validated.grid,
        &output.residual_db,
        bands.len(),
        constraints,
        output.total_positive_gain_db,
        output.predicted_max_boost_db,
        output.stop_reason,
        &output.narrow_boost_blocked_centers,
        &output.min_separation_blocked_centers,
        &output.boost_cap_blocked_centers,
    );
    let uncertainty = build_uncertainty_summary(
        &output.residual_db,
        validated.uncertainty_db.as_deref(),
        &validated.weights,
        validated.total_weight,
    )?;

    let mut warnings = Vec::new();
    if !validated.calibrated_spl {
        warnings.push(ProposalWarning::UncalibratedRelativeInput);
    }
    if validated.effective_flags.calibrated_spl || validated.effective_flags.calibration_validated {
        warnings.push(ProposalWarning::CalibrationClaimSelfDeclaredUnvalidated);
    }
    warnings.push(ProposalWarning::NominalModelUnmeasured);
    warnings.push(ProposalWarning::NoMeasuredBeforeAfter);
    if validated.uncertainty_db.is_none() {
        warnings.push(ProposalWarning::UncertaintyNotSupplied);
    }
    if constraints.cuts_only {
        warnings.push(ProposalWarning::CutsOnlyMode);
    }
    if output.stop_reason == StopReason::BoostBudget
        || output.total_positive_gain_db >= constraints.max_total_boost_db - 1.0e-9
        || output.predicted_max_boost_db >= constraints.max_predicted_boost_db - 1.0e-9
    {
        warnings.push(ProposalWarning::BoostBudgetLimited);
    }

    Ok(AutoEqProposal {
        proposal_version: AUTO_EQ_PROPOSAL_VERSION,
        classification: AUTO_EQ_CLASSIFICATION,
        label: AUTO_EQ_LABEL,
        policy_note: AUTO_EQ_POLICY_NOTE,
        flags: ProposalFlags::new(validated.calibrated_spl),
        model: PEQ_RESPONSE_MODEL,
        model_assumptions: PEQ_RESPONSE_ASSUMPTIONS,
        channel_label: validated.channel_label.clone(),
        sample_rate_hz: validated.sample_rate_hz,
        constraints: constraints.clone(),
        target_used: validated.target_used.clone(),
        analysis_grid_hz: validated.grid.clone(),
        effective_measurement: EffectiveMeasurement {
            measured_db: validated.measured_db.clone(),
            uncertainty_db: validated.uncertainty_db.clone(),
            weights: validated.weights.clone(),
            position_count: validated.position_count,
            averaging: validated.averaging,
            flags: validated.effective_flags.clone(),
            calibrated_spl: validated.calibrated_spl,
            uncalibrated_relative: !validated.calibrated_spl,
        },
        filter_count: bands.len(),
        bands,
        status,
        stop_reason: output.stop_reason,
        metrics: ComparisonMetrics {
            baseline,
            proposed,
            weighted_rms_improvement_db,
            max_abs_improvement_db,
            baseline_modeled_db,
            proposed_modeled_db,
            correction_db: output.correction_db,
            baseline_error_db,
            proposed_error_db,
        },
        residual_issues,
        uncertainty,
        warnings,
        optimizer: OptimizerSummary {
            iterations: output.iterations,
            candidate_evaluations: output.eval_count,
            objective_baseline: output.objective_baseline,
            objective_proposed: output.objective_proposed,
            max_iterations: constraints.max_iterations,
        },
    })
}

/// Run the deterministic offline Auto EQ optimizer on explicit inputs.
///
/// This never touches hardware, audio, files, network or UI and never applies
/// or schedules a device write. Invalid inputs return a typed [`AutoEqRefusal`]
/// with reasons; no fit is fabricated. Otherwise a proposal-only result with
/// nominal RBJ model values and explicit safety/evidence flags is returned.
#[must_use]
pub fn optimize_auto_eq(input: &AutoEqInput) -> AutoEqResult {
    let validated = match build_validated(input) {
        Ok(validated) => validated,
        Err(reasons) => return refusal(reasons),
    };
    match run_optimizer(&validated).and_then(|output| build_proposal(&validated, output)) {
        Ok(proposal) => AutoEqResult::Proposal(Box::new(proposal)),
        Err(reason) => refusal(vec![reason]),
    }
}

fn json_escape(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if u32::from(other) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(other));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

fn json_f64(out: &mut String, value: f64) {
    if !value.is_finite() {
        out.push_str("null");
        return;
    }
    let value = if value == 0.0 { 0.0 } else { value };
    let _ = write!(out, "{value}");
}

fn json_bool(out: &mut String, value: bool) {
    out.push_str(if value { "true" } else { "false" });
}

fn json_opt_str(out: &mut String, value: Option<&str>) {
    match value {
        Some(value) => json_escape(out, value),
        None => out.push_str("null"),
    }
}

fn json_opt_f64(out: &mut String, value: Option<f64>) {
    match value {
        Some(value) => json_f64(out, value),
        None => out.push_str("null"),
    }
}

fn json_opt_usize(out: &mut String, value: Option<usize>) {
    match value {
        Some(value) => {
            let _ = write!(out, "{value}");
        }
        None => out.push_str("null"),
    }
}

fn json_f64_array(out: &mut String, values: &[f64]) {
    out.push('[');
    for (index, &value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        json_f64(out, value);
    }
    out.push(']');
}

fn json_opt_f64_array(out: &mut String, values: Option<&[f64]>) {
    match values {
        Some(values) => json_f64_array(out, values),
        None => out.push_str("null"),
    }
}

fn json_string_array(out: &mut String, values: &[String]) {
    out.push('[');
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        json_escape(out, value);
    }
    out.push(']');
}

fn push_flags_json(out: &mut String, flags: &ProposalFlags) {
    out.push('{');
    let _ = write!(
        out,
        "\"proposal_only\":{},\"requires_user_review\":{},\"auto_apply\":{},\
         \"hardware_gate_required\":{},\"measured_before_after\":{},\
         \"dsp_effect_verified\":{},\"hardware_validated\":{},",
        flags.proposal_only,
        flags.requires_user_review,
        flags.auto_apply,
        flags.hardware_gate_required,
        flags.measured_before_after,
        flags.dsp_effect_verified,
        flags.hardware_validated
    );
    out.push_str("\"model_label\":");
    json_escape(out, flags.model_label);
    out.push_str(",\"model_classification\":");
    json_escape(out, flags.model_classification);
    out.push_str(",\"input_calibrated_spl\":");
    json_bool(out, flags.input_calibrated_spl);
    out.push('}');
}

fn push_constraints_json(out: &mut String, constraints: &AutoEqConstraints) {
    out.push('{');
    out.push_str("\"min_frequency_hz\":");
    json_f64(out, constraints.min_frequency_hz);
    out.push_str(",\"max_frequency_hz\":");
    json_f64(out, constraints.max_frequency_hz);
    out.push_str(",\"max_boost_db\":");
    json_f64(out, constraints.max_boost_db);
    out.push_str(",\"max_cut_db\":");
    json_f64(out, constraints.max_cut_db);
    out.push_str(",\"min_bandwidth_oct\":");
    json_f64(out, constraints.min_bandwidth_oct);
    out.push_str(",\"max_bandwidth_oct\":");
    json_f64(out, constraints.max_bandwidth_oct);
    out.push_str(",\"min_boost_bandwidth_oct\":");
    json_f64(out, constraints.min_boost_bandwidth_oct);
    let _ = write!(
        out,
        ",\"available_band_slots\":{},\"max_filter_count\":{},\"blocked_slots\":[",
        constraints.available_band_slots, constraints.max_filter_count
    );
    for (index, slot) in constraints.blocked_slots.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(out, "{slot}");
    }
    out.push_str("],\"cuts_only\":");
    json_bool(out, constraints.cuts_only);
    out.push_str(",\"max_total_boost_db\":");
    json_f64(out, constraints.max_total_boost_db);
    out.push_str(",\"max_predicted_boost_db\":");
    json_f64(out, constraints.max_predicted_boost_db);
    out.push_str(",\"min_frequency_separation_oct\":");
    json_f64(out, constraints.min_frequency_separation_oct);
    let _ = write!(
        out,
        ",\"max_iterations\":{},\"convergence_tolerance_db\":",
        constraints.max_iterations
    );
    json_f64(out, constraints.convergence_tolerance_db);
    out.push_str(",\"deep_cancellation_threshold_db\":");
    json_f64(out, constraints.deep_cancellation_threshold_db);
    out.push_str(",\"regularization\":{\"filter_count_penalty\":");
    json_f64(out, constraints.regularization.filter_count_penalty);
    out.push_str(",\"boost_penalty_per_db2\":");
    json_f64(out, constraints.regularization.boost_penalty_per_db2);
    out.push_str(",\"cut_penalty_per_db2\":");
    json_f64(out, constraints.regularization.cut_penalty_per_db2);
    out.push_str(",\"bandwidth_penalty_per_oct\":");
    json_f64(out, constraints.regularization.bandwidth_penalty_per_oct);
    out.push_str(",\"density_penalty_per_pair\":");
    json_f64(out, constraints.regularization.density_penalty_per_pair);
    out.push_str(",\"density_reference_oct\":");
    json_f64(out, constraints.regularization.density_reference_oct);
    out.push_str("}}");
}

fn push_measurement_flags_json(out: &mut String, flags: &MeasurementFlags) {
    out.push('{');
    out.push_str("\"calibrated_spl\":");
    json_bool(out, flags.calibrated_spl);
    out.push_str(",\"calibration_validated\":");
    json_bool(out, flags.calibration_validated);
    out.push_str(",\"phone_mic\":");
    json_bool(out, flags.phone_mic);
    out.push_str(",\"units\":");
    json_escape(out, flags.units.as_str());
    out.push_str(",\"clipping_detected\":");
    json_bool(out, flags.clipping_detected);
    out.push_str(",\"low_snr_or_noise_floor_failure\":");
    json_bool(out, flags.low_snr_or_noise_floor_failure);
    out.push_str(",\"sample_rate_hz\":");
    json_opt_f64(out, flags.sample_rate_hz);
    out.push('}');
}

fn push_metrics_json(out: &mut String, metrics: &ResponseMetrics) {
    out.push('{');
    out.push_str("\"weighted_rms_error_db\":");
    json_f64(out, metrics.weighted_rms_error_db);
    out.push_str(",\"weighted_max_abs_error_db\":");
    json_f64(out, metrics.weighted_max_abs_error_db);
    out.push_str(",\"max_abs_error_db\":");
    json_f64(out, metrics.max_abs_error_db);
    out.push_str(",\"max_residual_db\":");
    json_f64(out, metrics.max_residual_db);
    out.push_str(",\"min_residual_db\":");
    json_f64(out, metrics.min_residual_db);
    out.push_str(",\"total_positive_gain_db\":");
    json_f64(out, metrics.total_positive_gain_db);
    out.push_str(",\"predicted_max_boost_db\":");
    json_f64(out, metrics.predicted_max_boost_db);
    out.push_str(",\"per_region\":[");
    for (index, region) in metrics.per_region.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"region\":");
        json_escape(out, region.region);
        out.push_str(",\"min_hz\":");
        json_f64(out, region.min_hz);
        out.push_str(",\"max_hz\":");
        json_f64(out, region.max_hz);
        let _ = write!(out, ",\"point_count\":{}", region.point_count);
        out.push_str(",\"weighted_rms_error_db\":");
        json_f64(out, region.weighted_rms_error_db);
        out.push_str(",\"max_abs_error_db\":");
        json_f64(out, region.max_abs_error_db);
        out.push('}');
    }
    out.push_str("]}");
}

/// Serialize a proposal to deterministic JSON (std-only, stable field order).
#[must_use]
pub fn proposal_to_json(proposal: &AutoEqProposal) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str("\"proposal_version\":");
    json_escape(&mut out, proposal.proposal_version);
    out.push_str(",\"classification\":");
    json_escape(&mut out, proposal.classification);
    out.push_str(",\"label\":");
    json_escape(&mut out, proposal.label);
    out.push_str(",\"policy_note\":");
    json_escape(&mut out, proposal.policy_note);
    out.push_str(",\"flags\":");
    push_flags_json(&mut out, &proposal.flags);
    out.push_str(",\"model\":");
    json_escape(&mut out, proposal.model);
    out.push_str(",\"model_assumptions\":");
    json_escape(&mut out, proposal.model_assumptions);
    out.push_str(",\"channel\":");
    json_opt_str(&mut out, proposal.channel_label.as_deref());
    out.push_str(",\"sample_rate_hz\":");
    json_f64(&mut out, proposal.sample_rate_hz);
    out.push_str(",\"constraints\":");
    push_constraints_json(&mut out, &proposal.constraints);

    out.push_str(",\"target\":{\"source\":");
    json_escape(&mut out, proposal.target_used.source.as_str());
    out.push_str(",\"label\":");
    json_opt_str(&mut out, proposal.target_used.label.as_deref());
    out.push_str(",\"overrides_global_target\":");
    json_bool(&mut out, proposal.target_used.overrides_global_target);
    out.push_str(",\"control_point_frequencies_hz\":");
    json_opt_f64_array(
        &mut out,
        proposal.target_used.control_point_frequencies_hz.as_deref(),
    );
    out.push_str(",\"control_point_values_db\":");
    json_opt_f64_array(
        &mut out,
        proposal.target_used.control_point_values_db.as_deref(),
    );
    out.push_str(",\"frequencies_hz\":");
    json_f64_array(&mut out, &proposal.target_used.frequencies_hz);
    out.push_str(",\"target_db\":");
    json_f64_array(&mut out, &proposal.target_used.target_db);
    out.push('}');

    out.push_str(",\"analysis_grid_hz\":");
    json_f64_array(&mut out, &proposal.analysis_grid_hz);

    let measurement = &proposal.effective_measurement;
    out.push_str(",\"effective_measurement\":{\"measured_db\":");
    json_f64_array(&mut out, &measurement.measured_db);
    out.push_str(",\"uncertainty_db\":");
    json_opt_f64_array(&mut out, measurement.uncertainty_db.as_deref());
    out.push_str(",\"weights\":");
    json_f64_array(&mut out, &measurement.weights);
    let _ = write!(
        out,
        ",\"position_count\":{},\"averaging\":",
        measurement.position_count
    );
    json_escape(&mut out, measurement.averaging.as_str());
    out.push_str(",\"calibrated_spl\":");
    json_bool(&mut out, measurement.calibrated_spl);
    out.push_str(",\"uncalibrated_relative\":");
    json_bool(&mut out, measurement.uncalibrated_relative);
    out.push_str(",\"flags\":");
    push_measurement_flags_json(&mut out, &measurement.flags);
    out.push('}');

    out.push_str(",\"bands\":[");
    for (index, band) in proposal.bands.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"proposed_slot\":{},\"frequency_hz\":",
            band.proposed_slot
        );
        json_f64(&mut out, band.frequency_hz);
        out.push_str(",\"gain_db\":");
        json_f64(&mut out, band.gain_db);
        out.push_str(",\"bandwidth_oct\":");
        json_f64(&mut out, band.bandwidth_oct);
        out.push_str(",\"q\":");
        json_f64(&mut out, band.q);
        out.push_str(",\"direction\":");
        json_escape(&mut out, band.direction.as_str());
        out.push('}');
    }
    out.push(']');
    let _ = write!(out, ",\"filter_count\":{}", proposal.filter_count);
    out.push_str(",\"status\":");
    json_escape(&mut out, proposal.status.as_str());
    out.push_str(",\"stop_reason\":");
    json_escape(&mut out, proposal.stop_reason.as_str());

    let metrics = &proposal.metrics;
    out.push_str(",\"metrics\":{\"baseline\":");
    push_metrics_json(&mut out, &metrics.baseline);
    out.push_str(",\"proposed\":");
    push_metrics_json(&mut out, &metrics.proposed);
    out.push_str(",\"weighted_rms_improvement_db\":");
    json_f64(&mut out, metrics.weighted_rms_improvement_db);
    out.push_str(",\"max_abs_improvement_db\":");
    json_f64(&mut out, metrics.max_abs_improvement_db);
    out.push_str(",\"baseline_modeled_db\":");
    json_f64_array(&mut out, &metrics.baseline_modeled_db);
    out.push_str(",\"proposed_modeled_db\":");
    json_f64_array(&mut out, &metrics.proposed_modeled_db);
    out.push_str(",\"correction_db\":");
    json_f64_array(&mut out, &metrics.correction_db);
    out.push_str(",\"baseline_error_db\":");
    json_f64_array(&mut out, &metrics.baseline_error_db);
    out.push_str(",\"proposed_error_db\":");
    json_f64_array(&mut out, &metrics.proposed_error_db);
    out.push('}');

    out.push_str(",\"residual_issues\":[");
    for (index, issue) in proposal.residual_issues.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"frequency_hz\":");
        json_f64(&mut out, issue.frequency_hz);
        out.push_str(",\"residual_db\":");
        json_f64(&mut out, issue.residual_db);
        out.push_str(",\"magnitude_db\":");
        json_f64(&mut out, issue.magnitude_db);
        out.push_str(",\"region_min_hz\":");
        json_f64(&mut out, issue.region_min_hz);
        out.push_str(",\"region_max_hz\":");
        json_f64(&mut out, issue.region_max_hz);
        out.push_str(",\"region_width_oct\":");
        json_f64(&mut out, issue.region_width_oct);
        out.push_str(",\"reason\":");
        json_escape(&mut out, issue.reason.as_str());
        out.push('}');
    }
    out.push(']');

    let uncertainty = &proposal.uncertainty;
    out.push_str(",\"uncertainty\":{\"supplied\":");
    json_bool(&mut out, uncertainty.supplied);
    out.push_str(",\"max_uncertainty_db\":");
    json_opt_f64(&mut out, uncertainty.max_uncertainty_db);
    out.push_str(",\"weighted_mean_uncertainty_db\":");
    json_opt_f64(&mut out, uncertainty.weighted_mean_uncertainty_db);
    out.push_str(",\"points_within_uncertainty\":");
    json_opt_usize(&mut out, uncertainty.points_within_uncertainty);
    out.push_str(",\"points_beyond_uncertainty\":");
    json_opt_usize(&mut out, uncertainty.points_beyond_uncertainty);
    out.push_str(",\"confidence\":");
    json_escape(&mut out, uncertainty.confidence.as_str());
    out.push_str(",\"note\":");
    json_escape(&mut out, uncertainty.note);
    out.push('}');

    out.push_str(",\"warnings\":[");
    for (index, warning) in proposal.warnings.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        json_escape(&mut out, warning.as_str());
    }
    out.push(']');

    let optimizer = &proposal.optimizer;
    let _ = write!(
        out,
        ",\"optimizer\":{{\"iterations\":{},\"candidate_evaluations\":{},\
         \"objective_baseline\":",
        optimizer.iterations, optimizer.candidate_evaluations
    );
    json_f64(&mut out, optimizer.objective_baseline);
    out.push_str(",\"objective_proposed\":");
    json_f64(&mut out, optimizer.objective_proposed);
    let _ = write!(out, ",\"max_iterations\":{}}}}}", optimizer.max_iterations);
    out
}

/// Serialize a refusal to deterministic JSON.
#[must_use]
pub fn refusal_to_json(refusal: &AutoEqRefusal) -> String {
    let reasons: Vec<String> = refusal.reasons.iter().map(ToString::to_string).collect();
    let mut out = String::new();
    out.push('{');
    out.push_str("\"refusal\":true,\"proposal_version\":");
    json_escape(&mut out, AUTO_EQ_PROPOSAL_VERSION);
    out.push_str(",\"policy_note\":");
    json_escape(&mut out, refusal.policy_note());
    out.push_str(",\"proposal_created\":");
    json_bool(&mut out, refusal.proposal_created);
    out.push_str(",\"hardware_write_attempted\":");
    json_bool(&mut out, refusal.hardware_write_attempted);
    out.push_str(",\"auto_apply\":");
    json_bool(&mut out, refusal.auto_apply);
    out.push_str(",\"reasons\":");
    json_string_array(&mut out, &reasons);
    out.push('}');
    out
}

fn csv_f64(value: f64) -> String {
    if !value.is_finite() {
        "null".to_owned()
    } else if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
}

/// Deterministic CSV of proposed bands (stable column/row order).
#[must_use]
pub fn proposal_bands_to_csv(proposal: &AutoEqProposal) -> String {
    let mut out = String::from("proposed_slot,frequency_hz,gain_db,bandwidth_oct,q,direction\n");
    for band in &proposal.bands {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{}",
            band.proposed_slot,
            csv_f64(band.frequency_hz),
            csv_f64(band.gain_db),
            csv_f64(band.bandwidth_oct),
            csv_f64(band.q),
            band.direction.as_str()
        );
    }
    out
}

/// Deterministic CSV of per-grid baseline/proposed residuals and context.
#[must_use]
pub fn proposal_diagnostics_to_csv(proposal: &AutoEqProposal) -> String {
    let mut out = String::from(
        "frequency_hz,weight,measured_db,target_db,baseline_error_db,proposed_error_db,\
         correction_db,uncertainty_db\n",
    );
    let measurement = &proposal.effective_measurement;
    for index in 0..proposal.analysis_grid_hz.len() {
        let uncertainty = measurement
            .uncertainty_db
            .as_ref()
            .map_or_else(String::new, |values| csv_f64(values[index]));
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{}",
            csv_f64(proposal.analysis_grid_hz[index]),
            csv_f64(measurement.weights[index]),
            csv_f64(measurement.measured_db[index]),
            csv_f64(proposal.target_used.target_db[index]),
            csv_f64(proposal.metrics.baseline_error_db[index]),
            csv_f64(proposal.metrics.proposed_error_db[index]),
            csv_f64(proposal.metrics.correction_db[index]),
            uncertainty
        );
    }
    out
}
