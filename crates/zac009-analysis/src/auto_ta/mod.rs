//! Phase 4C Auto Time Alignment (offline, proposal-only).
//!
//! This module provides two pure `std`-only components:
//!
//! * [`manual`] — a local geometric distance calculator shared with the UI
//!   semantics: `delay = (reference_distance - speaker_distance) / c(T)` with
//!   `c(T) = 343.0 * sqrt((273.15 + T) / 293.15)` m/s, farthest-speaker default
//!   reference, unit conversions, display rounding and explicitly `INFERRED`
//!   raw-policy comparison (`core48k` and `dcp680` mappings).
//! * [`acoustic`] — a gated impulse-response/cross-correlation estimator for
//!   relative arrival delay with fractional-sample windowed-sinc interpolation,
//!   confidence/ambiguity/SNR/repeatability/drift checks, reference/latency
//!   calibration gating and typed refusals.
//!
//! There is **no** playback, capture, audio-device, filesystem, network,
//! hardware, clock, random or UI dependency here, and no function applies,
//! schedules or encodes a device write. Every proposal is a local artifact for
//! explicit user review; any hardware write remains behind a separate gate.
//!
//! Semantic separation: an electronic delay setting is not an acoustic arrival
//! time and neither is a crossover/speaker group delay. The manual calculator
//! models geometric propagation only (crossover group delay not modeled). The
//! acoustic estimator measures relative arrival from supplied traces, which
//! includes whatever crossover/speaker/room response is present in those traces;
//! it cannot separate propagation delay from crossover group delay from a
//! single impulse correlation. Neither path claims absolute accuracy, calibrated
//! SPL, arbitrary-mic-position accuracy or verified hardware mapping.

use std::fmt;

pub mod acoustic;
mod export;
pub mod manual;

pub use acoustic::{
    AUTO_TA_ALGORITHM_NOTE, AUTO_TA_CLASSIFICATION, AUTO_TA_HYPOTHESIS_LABEL, AUTO_TA_LABEL,
    AUTO_TA_MEASUREMENT_CONTEXT_NOTE, AUTO_TA_MODEL_LABEL, AUTO_TA_POLICY_NOTE,
    AUTO_TA_SEMANTICS_NOTE, AcousticCalibration, AcousticChannelInput, AcousticConfidenceMetrics,
    AcousticRepeat, AcousticRepeatEstimate, AcousticSignal, AcousticTraceDiagnostics,
    AcousticValidationFlags, AmbiguityDiagnostics, AutoTaCalibrationSummary, AutoTaChannelProposal,
    AutoTaConfig, AutoTaInput, AutoTaProposal, AutoTaRefusal, AutoTaRefusalReason, AutoTaResult,
    AutoTaWarning, COMMON_TIMEBASE_NOTE, CalibrationMode, CommonTimebaseAssumption,
    DriftDiagnostics, EQUIVALENT_DISTANCE_NOTE, INTERPOLATION_NOTE, REFERENCE_LATENCY_NOTE,
    ReferenceLatencyDiagnostics, estimate_auto_time_alignment, trace_max_abs_and_rms,
};
pub use export::{
    auto_ta_proposal_to_csv, auto_ta_proposal_to_json, auto_ta_refusal_to_csv,
    auto_ta_refusal_to_json, auto_ta_repeat_diagnostics_to_csv, manual_proposal_to_csv,
    manual_proposal_to_json, manual_refusal_to_csv, manual_refusal_to_json,
};
pub use manual::{
    ACOUSTIC_ARRIVAL_NOTE, CROSSOVER_GROUP_DELAY_NOTE, ELECTRONIC_DELAY_NOTE,
    MANUAL_TA_CLASSIFICATION, MANUAL_TA_HYPOTHESIS_LABEL, MANUAL_TA_LABEL, MANUAL_TA_MODEL_LABEL,
    MANUAL_TA_POLICY_NOTE, ManualChannelDelay, ManualChannelDistance, ManualReference,
    ManualTaRefusal, ManualTaRefusalReason, ManualTaResult, ManualTaSemantics, ManualTaWarning,
    ManualTimeAlignmentInput, ManualTimeAlignmentProposal, REFERENCE_TIE_BREAK_NOTE,
    ReferenceSelectionMode, calculate_manual_time_alignment, parse_display_unit,
    parse_distance_unit, parse_encoding_model,
};

/// Core reference speed of sound at 20 degC (m/s), shared with the UI model.
pub const CORE_SPEED_OF_SOUND_20C_M_S: f64 = 343.0;
/// Centimetres per inch (international inch).
pub const CM_PER_INCH: f64 = 2.54;
/// Assumed sample rate for the provisional core 48 kHz raw mapping (Hz).
pub const TIME_ALIGNMENT_SAMPLE_RATE_HZ: f64 = 48_000.0;
/// Runtime-verified H3 write policy raw values for `r31[4:6]` (time alignment).
///
/// Only these raw values were exercised on H3 Bank04 block 2 (Writes/readback
/// byte verified; raw 20 burst observed at coarse scope resolution). Other
/// outputs/values, maximum delay and persistence remain `UNKNOWN`.
pub const TIME_ALIGNMENT_VERIFIED_RAW_VALUES: [u16; 4] = [0, 5, 10, 20];
/// Minimum transport raw value (u16).
pub const TIME_ALIGNMENT_RAW_MIN: u16 = 0;
/// Maximum transport raw value (u16).
pub const TIME_ALIGNMENT_RAW_MAX: u16 = u16::MAX;
/// Formula string shared with the UI model.
pub const SPEED_OF_SOUND_FORMULA: &str = "c(T) = 343.0 * sqrt((273.15 + T) / 293.15) m/s (ideal-gas model anchored to core 343.0 m/s at 20 degC)";
/// Note about the 1 ms / 34.3 cm hypothesis at 20 degC.
pub const DISTANCE_HYPOTHESIS_NOTE: &str = "1 ms of air propagation = 34.3 cm only at 343.0 m/s (20 degC ideal-gas anchor); environmental assumption, not a measured calibration";
/// Policy note for every generated proposal and refusal.
pub const TA_POLICY_NOTE: &str = "Proposal only for explicit user review: no device write, no auto-apply, no scheduling, no measured before/after, no DSP effect verification, no hardware validation; hardware gate required before any write.";
/// Core provisional 48 kHz raw mapping note (explicit `INFERRED`).
pub const CORE_48K_MODEL_NOTE: &str = "Core provisional encoding (INFERRED): delay_seconds = raw / 48000 and inverse raw = round_ties_even(delay_ms * 48), u16 range 0..=65535; 48 kHz sample rate assumed and not independently verified.";
/// DCP680 host-formatter raw mapping note (explicit `INFERRED`, legacy hypothesis).
pub const DCP680_MODEL_NOTE: &str = "DCP680 formatter hypothesis (INFERRED, legacy unverified-peer, not live-verified for ZAC-009): raw < 100 -> delay_ms = raw * 0.1; raw >= 100 -> delay_ms = raw - 90 (raw 100 = 10.0 ms); inverse rounds ties-to-even with sub-10 ms raw 0..=99 and >=10 ms raw 100..=65535; a UI clamp candidate [0, 960] is NOT applied.";
/// Runtime policy note covering verified raw set and unknown limits.
pub const RAW_POLICY_NOTE: &str = "Runtime-verified H3 write policy for r31[4:6] is raw set {0, 5, 10, 20} only (H3 Bank04 block 2 byte write/readback; raw 20 burst ~400 us at coarse scope resolution). Raw mapping is INFERRED; maximum delay, persistence, other outputs and other values are UNKNOWN. Out-of-policy/out-of-range/negative results are flagged and refused for apply, never clamped.";
/// Manual proposal schema version.
pub const MANUAL_TA_PROPOSAL_VERSION: &str = "zac009-auto-ta-manual-v1";
/// Acoustic proposal schema version.
pub const AUTO_TA_PROPOSAL_VERSION: &str = "zac009-auto-ta-acoustic-v1";

/// Distance input unit for the manual calculator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DistanceUnit {
    /// Centimetres.
    Centimeters,
    /// Inches.
    Inches,
}

impl DistanceUnit {
    /// Stable unit label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Centimeters => "cm",
            Self::Inches => "in",
        }
    }
}

impl fmt::Display for DistanceUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Display unit for a proposed relative delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DelayDisplayUnit {
    /// Milliseconds.
    Milliseconds,
    /// Centimetres of propagation distance at the selected speed of sound.
    Centimeters,
    /// Inches of propagation distance at the selected speed of sound.
    Inches,
}

impl DelayDisplayUnit {
    /// Stable unit label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Milliseconds => "ms",
            Self::Centimeters => "cm",
            Self::Inches => "in",
        }
    }
}

impl fmt::Display for DelayDisplayUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Documented display rounding precision; calculations always use unrounded
/// `f64` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayRounding {
    /// Decimal places for millisecond display.
    pub ms_decimals: u8,
    /// Decimal places for centimetre/inch display.
    pub distance_decimals: u8,
}

impl Default for DisplayRounding {
    fn default() -> Self {
        Self {
            ms_decimals: 3,
            distance_decimals: 2,
        }
    }
}

/// Note describing display rounding.
pub const DISPLAY_ROUNDING_NOTE: &str = "Calculations use unrounded f64 values. Display text rounds half-up away from zero on the magnitude (non-negative results: half-up) to the configured decimals: default ms 3 decimals, cm/in 2 decimals; raw encoding rounds ties-to-even per model. Display text is presentation only.";

/// Round-half-up helper used for display text (magnitude half-up; sign
/// restored). Non-finite inputs are returned unchanged. Calculations never use
/// this rounded value.
#[must_use]
pub fn round_half_up(value: f64, decimals: u8) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let factor = 10.0_f64.powi(i32::from(decimals));
    let scaled = value.abs() * factor;
    let rounded = (scaled + 0.5 + f64::EPSILON * scaled.max(1.0)).floor() / factor;
    let signed = if value < 0.0 { -rounded } else { rounded };
    if signed == 0.0 { 0.0 } else { signed }
}

/// Format a delay/distance display value with documented precision.
#[must_use]
pub fn format_delay_value(value: f64, unit: DelayDisplayUnit, rounding: DisplayRounding) -> String {
    if !value.is_finite() {
        return "n/a".to_owned();
    }
    let decimals = match unit {
        DelayDisplayUnit::Milliseconds => rounding.ms_decimals,
        DelayDisplayUnit::Centimeters | DelayDisplayUnit::Inches => rounding.distance_decimals,
    };
    let rounded = round_half_up(value, decimals);
    format!("{:.*}", usize::from(decimals), rounded)
}

/// Ideal-gas speed of sound at `temp_c` (degC), anchored to 343.0 m/s at
/// 20 degC. Returns `None` for non-finite temperatures or temperatures at or
/// below absolute zero (`-273.15 degC`).
#[must_use]
pub fn speed_of_sound_mps(temp_c: f64) -> Option<f64> {
    if !temp_c.is_finite() || temp_c <= -273.15 {
        return None;
    }
    let value = CORE_SPEED_OF_SOUND_20C_M_S * ((273.15 + temp_c) / 293.15).sqrt();
    (value.is_finite() && value > 0.0).then_some(value)
}

/// Convert a distance in cm/in to metres; returns `None` for non-finite input.
/// Sign is preserved (callers validate non-negativity for speaker distances).
#[must_use]
pub fn distance_to_meters(value: f64, unit: DistanceUnit) -> Option<f64> {
    if !value.is_finite() {
        return None;
    }
    let meters = match unit {
        DistanceUnit::Centimeters => value / 100.0,
        DistanceUnit::Inches => value * CM_PER_INCH / 100.0,
    };
    meters.is_finite().then_some(meters)
}

/// Convert metres to cm/in; returns `None` for non-finite input.
#[must_use]
pub fn meters_to_distance(meters: f64, unit: DistanceUnit) -> Option<f64> {
    if !meters.is_finite() {
        return None;
    }
    let value = match unit {
        DistanceUnit::Centimeters => meters * 100.0,
        DistanceUnit::Inches => meters * 100.0 / CM_PER_INCH,
    };
    value.is_finite().then_some(value)
}

/// Convert a delay in seconds to a display unit at `speed_mps` (ms, cm, or
/// in). Returns `None` for non-finite delay or invalid speed.
#[must_use]
pub fn delay_seconds_to_display(
    delay_seconds: f64,
    speed_mps: f64,
    unit: DelayDisplayUnit,
) -> Option<f64> {
    if !delay_seconds.is_finite() || !speed_mps.is_finite() || speed_mps <= 0.0 {
        return None;
    }
    let value = match unit {
        DelayDisplayUnit::Milliseconds => delay_seconds * 1000.0,
        DelayDisplayUnit::Centimeters => delay_seconds * speed_mps * 100.0,
        DelayDisplayUnit::Inches => delay_seconds * speed_mps * 100.0 / CM_PER_INCH,
    };
    value.is_finite().then_some(value)
}

/// Raw-encoding interpretation model. Both are `INFERRED`, not verified
/// hardware mappings; the runtime write policy is only the raw set
/// `{0, 5, 10, 20}` on H3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeEncodingModel {
    /// Core provisional 48 kHz model: `delay_seconds = raw / 48000`.
    Core48k,
    /// DCP680 host-formatter hypothesis (legacy unverified-peer).
    Dcp680Formatter,
}

impl TimeEncodingModel {
    /// Stable machine-readable identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Core48k => "core48k",
            Self::Dcp680Formatter => "dcp680",
        }
    }

    /// Human-readable label including the evidence classification.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Core48k => "Core provisional 48 kHz model (INFERRED)",
            Self::Dcp680Formatter => "DCP680 formatter hypothesis (INFERRED)",
        }
    }

    /// Detailed mapping note.
    #[must_use]
    pub const fn mapping_note(self) -> &'static str {
        match self {
            Self::Core48k => CORE_48K_MODEL_NOTE,
            Self::Dcp680Formatter => DCP680_MODEL_NOTE,
        }
    }
}

impl fmt::Display for TimeEncodingModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Safety/evidence flags present on every proposal (manual and acoustic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct TaProposalFlags {
    /// Always `true`: output is a proposal only.
    pub proposal_only: bool,
    /// Always `true`: explicit user review is required.
    pub requires_user_review: bool,
    /// Always `false`: no automatic application path exists.
    pub auto_apply: bool,
    /// Always `true`: hardware gate is required before any write.
    pub hardware_gate_required: bool,
    /// Always `false`: no before/after measurement was performed.
    pub measured_before_after: bool,
    /// Always `false`: no DSP effect was verified.
    pub dsp_effect_verified: bool,
    /// Always `false`: no hardware validation was performed.
    pub hardware_validated: bool,
    /// Model identifier label.
    pub model_label: &'static str,
    /// Hypothesis identifier label.
    pub hypothesis_label: &'static str,
}

impl TaProposalFlags {
    /// Construct the fixed proposal-only flag set for a model/hypothesis.
    #[must_use]
    pub const fn proposal_only(model_label: &'static str, hypothesis_label: &'static str) -> Self {
        Self {
            proposal_only: true,
            requires_user_review: true,
            auto_apply: false,
            hardware_gate_required: true,
            measured_before_after: false,
            dsp_effect_verified: false,
            hardware_validated: false,
            model_label,
            hypothesis_label,
        }
    }
}

impl Default for TaProposalFlags {
    fn default() -> Self {
        Self::proposal_only("unspecified-model", "unspecified-hypothesis")
    }
}

/// Typed issue for a raw-policy assessment. Issues are never silently fixed by
/// clamping; the candidate raw is preserved for inspection.
#[derive(Debug, Clone, PartialEq)]
pub enum RawPolicyIssue {
    /// Delay was negative (output farther than selected reference).
    NegativeDelay {
        /// Rejected delay in milliseconds.
        delay_ms: f64,
    },
    /// Delay was NaN or infinite.
    NonFiniteDelay,
    /// The mapping produced a raw value outside its explicit branch/u16 range.
    OutOfRange {
        /// Mapping model.
        model: TimeEncodingModel,
        /// Unclamped candidate raw value (may be non-finite on overflow).
        candidate_raw: f64,
        /// Inclusive minimum accepted raw for this branch.
        min: u16,
        /// Inclusive maximum accepted raw for this branch.
        max: u16,
        /// Branch/range description.
        detail: &'static str,
    },
    /// Raw is transport-valid but outside the H3-verified policy set.
    OutsideVerifiedPolicy {
        /// Transport-valid raw outside `{0, 5, 10, 20}`.
        raw: u16,
    },
}

impl fmt::Display for RawPolicyIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeDelay { delay_ms } => write!(
                f,
                "negative delay {delay_ms} ms: output is farther than the selected reference; not clamped"
            ),
            Self::NonFiniteDelay => write!(f, "delay is non-finite; no raw mapping"),
            Self::OutOfRange {
                model,
                candidate_raw,
                min,
                max,
                detail,
            } => {
                if candidate_raw.is_finite() {
                    write!(
                        f,
                        "{model} mapping candidate raw {candidate_raw} is outside {min}..={max} ({detail}); not clamped"
                    )
                } else {
                    write!(
                        f,
                        "{model} mapping candidate raw overflowed finite range for {min}..={max} ({detail}); not clamped"
                    )
                }
            }
            Self::OutsideVerifiedPolicy { raw } => write!(
                f,
                "raw {raw} is transport-valid but outside the H3-verified policy set {{0, 5, 10, 20}}; not valid for apply (not clamped)"
            ),
        }
    }
}

/// Raw-encoding assessment for one delay and one explicit `INFERRED` mapping.
#[derive(Debug, Clone, PartialEq)]
pub struct RawDelayMapping {
    /// Mapping model used.
    pub model: TimeEncodingModel,
    /// Model label including `INFERRED`.
    pub model_label: &'static str,
    /// Always `"INFERRED"` (never a verified hardware mapping).
    pub evidence_label: &'static str,
    /// Detailed mapping note.
    pub mapping_note: &'static str,
    /// Unclamped rounded raw candidate, including out-of-range values when
    /// finite-able (for overflow this may be infinite).
    pub candidate_raw: Option<f64>,
    /// Transport-valid u16 raw, only when the candidate is in range.
    pub raw: Option<u16>,
    /// Whether a transport-valid `raw` was produced.
    pub raw_in_transport_range: bool,
    /// Model-decoded delay in ms for `raw` (round-trip diagnostic).
    pub decoded_delay_ms: Option<f64>,
    /// `decoded_delay_ms - original_delay_ms` (quantization error).
    pub quantization_error_ms: Option<f64>,
    /// Whether `raw` is in the H3 runtime-verified policy set `{0,5,10,20}`.
    pub in_verified_policy_set: bool,
    /// True only when a transport-valid raw is in the verified policy set and
    /// no issue was raised. Still requires user review and hardware gate.
    pub apply_policy_valid: bool,
    /// All issues in deterministic order.
    pub issues: Vec<RawPolicyIssue>,
}

impl RawDelayMapping {
    /// Render issues as human-readable strings.
    #[must_use]
    pub fn issue_messages(&self) -> Vec<String> {
        self.issues.iter().map(ToString::to_string).collect()
    }
}

/// Assess a proposed delay in milliseconds against one raw mapping model and
/// the H3-verified raw policy set.
///
/// The calculation is pure and deterministic. Negative, non-finite,
/// out-of-range or out-of-policy values are flagged, never clamped.
#[must_use]
pub fn assess_raw_delay(delay_ms: f64, model: TimeEncodingModel) -> RawDelayMapping {
    let mut issues = Vec::new();
    let mut candidate_raw = None;
    let mut raw = None;
    let mut decoded_delay_ms = None;

    if !delay_ms.is_finite() {
        issues.push(RawPolicyIssue::NonFiniteDelay);
    } else if delay_ms < 0.0 {
        issues.push(RawPolicyIssue::NegativeDelay { delay_ms });
    } else {
        match model {
            TimeEncodingModel::Core48k => {
                let candidate = (delay_ms * 48.0).round_ties_even();
                candidate_raw = Some(candidate);
                if candidate.is_finite() && (0.0..=f64::from(u16::MAX)).contains(&candidate) {
                    let value = candidate as u16;
                    raw = Some(value);
                    decoded_delay_ms = Some(f64::from(value) / 48.0);
                } else {
                    issues.push(RawPolicyIssue::OutOfRange {
                        model,
                        candidate_raw: candidate,
                        min: u16::MIN,
                        max: u16::MAX,
                        detail: "core48k u16 transport range",
                    });
                }
            }
            TimeEncodingModel::Dcp680Formatter => {
                if delay_ms < 10.0 {
                    let candidate = (delay_ms * 10.0).round_ties_even();
                    candidate_raw = Some(candidate);
                    if candidate.is_finite() && (0.0..=99.0).contains(&candidate) {
                        let value = candidate as u16;
                        raw = Some(value);
                        decoded_delay_ms = Some(f64::from(value) * 0.1);
                    } else {
                        issues.push(RawPolicyIssue::OutOfRange {
                            model,
                            candidate_raw: candidate,
                            min: 0,
                            max: 99,
                            detail: "DCP680 hypothesis sub-10 ms branch",
                        });
                    }
                } else {
                    let candidate = (delay_ms + 90.0).round_ties_even();
                    candidate_raw = Some(candidate);
                    if candidate.is_finite() && (100.0..=f64::from(u16::MAX)).contains(&candidate) {
                        let value = candidate as u16;
                        raw = Some(value);
                        decoded_delay_ms = Some(f64::from(value) - 90.0);
                    } else {
                        issues.push(RawPolicyIssue::OutOfRange {
                            model,
                            candidate_raw: candidate,
                            min: 100,
                            max: u16::MAX,
                            detail: "DCP680 hypothesis >= 10 ms branch",
                        });
                    }
                }
            }
        }
    }

    let mut in_verified_policy_set = false;
    if let Some(value) = raw {
        if TIME_ALIGNMENT_VERIFIED_RAW_VALUES.contains(&value) {
            in_verified_policy_set = true;
        } else {
            issues.push(RawPolicyIssue::OutsideVerifiedPolicy { raw: value });
        }
    }
    let quantization_error_ms = match decoded_delay_ms {
        Some(decoded) if delay_ms.is_finite() => Some(decoded - delay_ms),
        _ => None,
    };
    let apply_policy_valid = raw.is_some() && in_verified_policy_set && issues.is_empty();

    RawDelayMapping {
        model,
        model_label: model.label(),
        evidence_label: "INFERRED",
        mapping_note: model.mapping_note(),
        candidate_raw,
        raw,
        raw_in_transport_range: raw.is_some(),
        decoded_delay_ms,
        quantization_error_ms,
        in_verified_policy_set,
        apply_policy_valid,
        issues,
    }
}
