//! Manual distance-based time-alignment calculator (Phase 4C).
//!
//! Pure local geometry model shared with the UI semantics:
//! `delay = (reference_distance - speaker_distance) / c(T)` where
//! `c(T) = 343.0 * sqrt((273.15 + T) / 293.15)` m/s. The farthest speaker is
//! the default reference (ties: earliest channel in input order, i.e. lowest
//! channel index). Calculations use unrounded `f64`; display text rounds
//! half-up to the configured decimals.
//!
//! Out-of-policy, out-of-range or negative raw comparisons are always flagged
//! and refused for apply; values are never clamped. This module has no
//! hardware, audio, filesystem or network access and never writes a device.

use std::fmt;

use super::{
    DISPLAY_ROUNDING_NOTE, DISTANCE_HYPOTHESIS_NOTE, DelayDisplayUnit, DisplayRounding,
    DistanceUnit, RAW_POLICY_NOTE, RawDelayMapping, SPEED_OF_SOUND_FORMULA, TA_POLICY_NOTE,
    TIME_ALIGNMENT_VERIFIED_RAW_VALUES, TaProposalFlags, TimeEncodingModel, assess_raw_delay,
    delay_seconds_to_display, distance_to_meters, format_delay_value, speed_of_sound_mps,
};

/// Proposal classification label.
pub const MANUAL_TA_CLASSIFICATION: &str = "LOCAL_GEOMETRIC_MODEL_PROPOSAL";
/// Human-readable proposal label.
pub const MANUAL_TA_LABEL: &str = "manual-distance-calculator-proposal-only";
/// Model label attached to flags and exports.
pub const MANUAL_TA_MODEL_LABEL: &str = "ideal-gas-speed-of-sound-geometry-only-inferred";
/// Hypothesis label attached to flags.
pub const MANUAL_TA_HYPOTHESIS_LABEL: &str = "local-geometric-delay-hypothesis";
/// Policy note repeated on proposals/refusals.
pub const MANUAL_TA_POLICY_NOTE: &str = TA_POLICY_NOTE;
/// Tie-break and reference-selection note.
pub const REFERENCE_TIE_BREAK_NOTE: &str = "Default reference is the farthest speaker by distance. Exact distance ties break deterministically to the earliest channel in input order (lowest channel index). An explicit reference may be selected; negative proposed delays (a channel farther than the explicit reference) are flagged and refused for apply, never clamped.";
/// Electronic delay vs acoustic arrival note.
pub const ELECTRONIC_DELAY_NOTE: &str = "proposed_electronic_delay_ms is a local proposal for the electronic delay setting to add to a channel so its geometric propagation arrival matches the selected reference; it is a model value, not a device read/write.";
/// Acoustic arrival note.
pub const ACOUSTIC_ARRIVAL_NOTE: &str = "acoustic_arrival_offset_vs_reference_ms is (speaker_distance - reference_distance) / c(T): positive means this speaker arrives later than the reference; it equals -proposed_electronic_delay_ms.";
/// Crossover group delay note.
pub const CROSSOVER_GROUP_DELAY_NOTE: &str = "Crossover/loudspeaker group delay is NOT included or modeled by this geometric calculator; electronic delay, acoustic propagation arrival and crossover-related group delay are separate quantities.";

/// Which reference selection produced the proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReferenceSelectionMode {
    /// Farthest speaker by distance with earliest-input-index tie-break.
    AutoFarthest,
    /// Caller-selected explicit channel.
    Explicit,
}

impl ReferenceSelectionMode {
    /// Stable machine-readable label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AutoFarthest => "auto",
            Self::Explicit => "explicit",
        }
    }
}

/// Parse a strict distance unit label (`cm`/`in`); invalid labels return a
/// typed refusal reason instead of defaulting.
///
/// # Errors
///
/// Returns [`ManualTaRefusalReason::UnsupportedDistanceUnit`] for any other
/// label.
pub fn parse_distance_unit(label: &str) -> Result<DistanceUnit, ManualTaRefusalReason> {
    match label.trim().to_ascii_lowercase().as_str() {
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => {
            Ok(DistanceUnit::Centimeters)
        }
        "in" | "inch" | "inches" => Ok(DistanceUnit::Inches),
        _ => Err(ManualTaRefusalReason::UnsupportedDistanceUnit {
            unit: label.to_owned(),
        }),
    }
}

/// Parse a strict display unit label (`ms`/`cm`/`in`); invalid labels return
/// a typed refusal reason instead of defaulting.
///
/// # Errors
///
/// Returns [`ManualTaRefusalReason::UnsupportedDisplayUnit`] for any other
/// label.
pub fn parse_display_unit(label: &str) -> Result<DelayDisplayUnit, ManualTaRefusalReason> {
    match label.trim().to_ascii_lowercase().as_str() {
        "ms" | "millisecond" | "milliseconds" => Ok(DelayDisplayUnit::Milliseconds),
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => {
            Ok(DelayDisplayUnit::Centimeters)
        }
        "in" | "inch" | "inches" => Ok(DelayDisplayUnit::Inches),
        _ => Err(ManualTaRefusalReason::UnsupportedDisplayUnit {
            unit: label.to_owned(),
        }),
    }
}

/// Parse a strict raw encoding model label (`core48k`/`dcp680`); invalid
/// labels return a typed refusal reason instead of defaulting.
///
/// # Errors
///
/// Returns [`ManualTaRefusalReason::UnsupportedEncodingModel`] for any other
/// label.
pub fn parse_encoding_model(label: &str) -> Result<TimeEncodingModel, ManualTaRefusalReason> {
    match label.trim().to_ascii_lowercase().as_str() {
        "core48k" | "core_48k" => Ok(TimeEncodingModel::Core48k),
        "dcp680" | "dcp680_formatter" => Ok(TimeEncodingModel::Dcp680Formatter),
        _ => Err(ManualTaRefusalReason::UnsupportedEncodingModel {
            model: label.to_owned(),
        }),
    }
}

/// Reference selection input.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ManualReference {
    /// Select the farthest speaker; ties break to earliest input channel.
    #[default]
    AutoFarthest,
    /// Use the named channel as reference.
    Channel(String),
}

/// One channel distance input. `None` represents a missing value and is
/// refused explicitly rather than defaulted.
#[derive(Debug, Clone, PartialEq)]
pub struct ManualChannelDistance {
    /// Channel/output label (e.g. `H1`).
    pub channel: String,
    /// Distance in the request's [`DistanceUnit`]; `None` means missing.
    pub distance: Option<f64>,
}

impl ManualChannelDistance {
    /// Convenience constructor for a present distance.
    #[must_use]
    pub fn new(channel: impl Into<String>, distance: f64) -> Self {
        Self {
            channel: channel.into(),
            distance: Some(distance),
        }
    }

    /// Convenience constructor for a missing distance.
    #[must_use]
    pub fn missing(channel: impl Into<String>) -> Self {
        Self {
            channel: channel.into(),
            distance: None,
        }
    }
}

/// Complete manual calculator input; every value is explicit.
#[derive(Debug, Clone, PartialEq)]
pub struct ManualTimeAlignmentInput {
    /// Per-output distances in input order (used for tie-breaking).
    pub channels: Vec<ManualChannelDistance>,
    /// Unit for `channels[].distance`.
    pub distance_unit: DistanceUnit,
    /// Display unit for the row display value/text.
    pub display_unit: DelayDisplayUnit,
    /// Ambient temperature in degC; must be finite and `> -273.15`.
    pub temperature_c: f64,
    /// Reference selection (default farthest).
    pub reference: ManualReference,
    /// Raw mapping model selected for the per-row apply-policy precheck.
    pub encoding_model: TimeEncodingModel,
    /// Display rounding precision (calculations remain unrounded).
    pub rounding: DisplayRounding,
}

impl Default for ManualTimeAlignmentInput {
    fn default() -> Self {
        Self {
            channels: Vec::new(),
            distance_unit: DistanceUnit::Centimeters,
            display_unit: DelayDisplayUnit::Milliseconds,
            temperature_c: 20.0,
            reference: ManualReference::AutoFarthest,
            encoding_model: TimeEncodingModel::Core48k,
            rounding: DisplayRounding::default(),
        }
    }
}

/// Typed manual calculator refusal reasons. All invalid inputs are refused with
/// reasons, never clamped or defaulted.
#[derive(Debug, Clone, PartialEq)]
pub enum ManualTaRefusalReason {
    /// No channels were supplied.
    NoChannels,
    /// A channel label was empty/whitespace.
    EmptyChannelLabel {
        /// Input index.
        index: usize,
    },
    /// Duplicate channel label.
    DuplicateChannel {
        /// Duplicated label.
        channel: String,
    },
    /// Channel distance was missing (`None`).
    MissingDistance {
        /// Channel label.
        channel: String,
    },
    /// Channel distance was NaN or infinite.
    NonFiniteDistance {
        /// Channel label.
        channel: String,
    },
    /// Channel distance was negative.
    NegativeDistance {
        /// Channel label.
        channel: String,
        /// Rejected value.
        value: f64,
    },
    /// Ambient temperature was non-finite or at/below absolute zero.
    InvalidTemperature {
        /// Rejected temperature in degC.
        value: f64,
    },
    /// Explicit reference label is not one of the supplied channels.
    UnknownReference {
        /// Requested reference label.
        channel: String,
    },
    /// Distance unit label was not `cm` or `in`.
    UnsupportedDistanceUnit {
        /// Rejected unit label.
        unit: String,
    },
    /// Display unit label was not `ms`, `cm` or `in`.
    UnsupportedDisplayUnit {
        /// Rejected unit label.
        unit: String,
    },
    /// Encoding model label was not `core48k` or `dcp680`.
    UnsupportedEncodingModel {
        /// Rejected model label.
        model: String,
    },
    /// Display precision decimals were outside the supported `0..=9` range.
    InvalidDisplayPrecision {
        /// Field name.
        field: &'static str,
        /// Rejected decimals.
        decimals: u8,
    },
    /// A computed intermediate or result value was non-finite.
    NonFiniteResult {
        /// Channel label.
        channel: String,
    },
}

impl fmt::Display for ManualTaRefusalReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoChannels => write!(f, "no channels supplied"),
            Self::EmptyChannelLabel { index } => {
                write!(f, "channel[{index}] label must not be empty")
            }
            Self::DuplicateChannel { channel } => {
                write!(f, "duplicate channel label {channel}")
            }
            Self::MissingDistance { channel } => {
                write!(f, "distance for {channel} is missing")
            }
            Self::NonFiniteDistance { channel } => {
                write!(f, "distance for {channel} must be finite")
            }
            Self::NegativeDistance { channel, value } => write!(
                f,
                "distance for {channel} ({value}) must be non-negative; not clamped"
            ),
            Self::InvalidTemperature { value } => write!(
                f,
                "ambient temperature {value} degC is invalid; must be finite and > -273.15 degC"
            ),
            Self::UnknownReference { channel } => {
                write!(f, "reference channel {channel} is not a supplied channel")
            }
            Self::UnsupportedDistanceUnit { unit } => {
                write!(f, "unsupported distance unit {unit}; expected cm or in")
            }
            Self::UnsupportedDisplayUnit { unit } => {
                write!(f, "unsupported display unit {unit}; expected ms, cm or in")
            }
            Self::UnsupportedEncodingModel { model } => {
                write!(
                    f,
                    "unsupported encoding model {model}; expected core48k or dcp680"
                )
            }
            Self::InvalidDisplayPrecision { field, decimals } => {
                write!(f, "display precision {field}={decimals} must be in 0..=9")
            }
            Self::NonFiniteResult { channel } => {
                write!(f, "computed result for {channel} overflowed finite f64")
            }
        }
    }
}

impl std::error::Error for ManualTaRefusalReason {}

/// Typed manual refusal; never carries a proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct ManualTaRefusal {
    /// Deterministic refusal reasons.
    pub reasons: Vec<ManualTaRefusalReason>,
    /// Always `false`.
    pub proposal_created: bool,
    /// Always `false`.
    pub hardware_write_attempted: bool,
    /// Always `false`.
    pub auto_apply: bool,
}

impl ManualTaRefusal {
    /// Policy note accompanying refusals.
    #[must_use]
    pub const fn policy_note(&self) -> &'static str {
        "No manual proposal created; invalid inputs are refused, not clamped; no hardware write attempted."
    }
}

impl fmt::Display for ManualTaRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "manual time alignment refused: ")?;
        for (index, reason) in self.reasons.iter().enumerate() {
            if index > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{reason}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ManualTaRefusal {}

/// Warnings attached to a manual proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ManualTaWarning {
    /// Crossover/group delay not modeled.
    CrossoverGroupDelayNotModeled,
    /// Electronic delay is a local proposal only.
    ElectronicDelayIsLocalProposal,
    /// Acoustic arrival is geometric propagation only.
    AcousticArrivalPropagationOnly,
    /// Raw mapping is explicit `INFERRED`.
    RawMappingInferred,
    /// DCP680 hypothesis is legacy/unverified for ZAC-009.
    Dcp680HypothesisNotLiveVerified,
    /// Raw mapping is not hardware-verified.
    HardwareMappingNotVerified,
    /// Display rounding affects presentation only.
    DisplayRoundingPresentationOnly,
}

impl ManualTaWarning {
    /// Stable machine-readable warning label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CrossoverGroupDelayNotModeled => "crossover_group_delay_not_modeled",
            Self::ElectronicDelayIsLocalProposal => "electronic_delay_is_local_proposal",
            Self::AcousticArrivalPropagationOnly => "acoustic_arrival_propagation_only",
            Self::RawMappingInferred => "raw_mapping_inferred",
            Self::Dcp680HypothesisNotLiveVerified => "dcp680_hypothesis_not_live_verified",
            Self::HardwareMappingNotVerified => "hardware_mapping_not_verified",
            Self::DisplayRoundingPresentationOnly => "display_rounding_presentation_only",
        }
    }
}

impl fmt::Display for ManualTaWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Semantic notes carried on the manual proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManualTaSemantics {
    /// Electronic delay note.
    pub electronic_delay_note: &'static str,
    /// Acoustic arrival note.
    pub acoustic_arrival_note: &'static str,
    /// Crossover/group-delay note.
    pub crossover_group_delay_note: &'static str,
    /// Distance hypothesis note.
    pub distance_hypothesis_note: &'static str,
}

impl Default for ManualTaSemantics {
    fn default() -> Self {
        Self {
            electronic_delay_note: ELECTRONIC_DELAY_NOTE,
            acoustic_arrival_note: ACOUSTIC_ARRIVAL_NOTE,
            crossover_group_delay_note: CROSSOVER_GROUP_DELAY_NOTE,
            distance_hypothesis_note: DISTANCE_HYPOTHESIS_NOTE,
        }
    }
}

/// One channel's manual proposal output.
#[derive(Debug, Clone, PartialEq)]
pub struct ManualChannelDelay {
    /// Channel/output label.
    pub channel: String,
    /// Original input distance value.
    pub input_distance_value: f64,
    /// Original input distance unit.
    pub input_distance_unit: DistanceUnit,
    /// Distance converted to metres (unrounded).
    pub distance_m: f64,
    /// Whether this channel is the selected reference.
    pub is_reference: bool,
    /// Proposed electronic delay in milliseconds (unrounded); negative if
    /// this channel is farther than an explicit reference.
    pub proposed_electronic_delay_ms: f64,
    /// Acoustic arrival offset vs reference in ms: `-proposed_electronic_delay_ms`.
    pub acoustic_arrival_offset_vs_reference_ms: f64,
    /// Proposed delay expressed in seconds.
    pub proposed_electronic_delay_seconds: f64,
    /// Proposed delay expressed in centimetres of propagation at `c(T)`.
    pub delay_cm: f64,
    /// Proposed delay expressed in inches of propagation at `c(T)`.
    pub delay_inches: f64,
    /// Selected display unit.
    pub display_unit: DelayDisplayUnit,
    /// Display value in `display_unit` (unrounded).
    pub display_value: f64,
    /// Rounded display text.
    pub display_text: String,
    /// Rounding metadata used for `display_text`.
    pub rounding: DisplayRounding,
    /// Always `false` (this model does not include crossover group delay).
    pub crossover_group_delay_included: bool,
    /// Core provisional 48 kHz mapping comparison (`INFERRED`).
    pub core_48k_raw: RawDelayMapping,
    /// DCP680 formatter hypothesis comparison (`INFERRED`).
    pub dcp680_raw: RawDelayMapping,
    /// Mapping comparison for `ManualTimeAlignmentInput::encoding_model`.
    pub selected_raw: RawDelayMapping,
    /// Whether the selected model mapping passes the raw policy gate for
    /// explicit review/apply (still requires hardware gate and user review).
    pub apply_policy_valid: bool,
}

/// Manual calculator proposal; local values only.
#[derive(Debug, Clone, PartialEq)]
pub struct ManualTimeAlignmentProposal {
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
    /// Speed of sound at `temperature_c` in m/s.
    pub speed_of_sound_mps: f64,
    /// Formula string.
    pub speed_of_sound_formula: &'static str,
    /// Ambient temperature used (degC).
    pub temperature_c: f64,
    /// Input distance unit.
    pub distance_unit: DistanceUnit,
    /// Display unit.
    pub display_unit: DelayDisplayUnit,
    /// Display rounding metadata.
    pub rounding: DisplayRounding,
    /// Display rounding note.
    pub display_rounding_note: &'static str,
    /// Reference selection mode used.
    pub reference_mode: ReferenceSelectionMode,
    /// Selected reference channel.
    pub reference_channel: String,
    /// Selected reference distance in metres.
    pub reference_distance_m: f64,
    /// Tie-break/reference note.
    pub reference_tie_break_note: &'static str,
    /// Selected raw encoding model.
    pub encoding_model: TimeEncodingModel,
    /// Selected model label.
    pub encoding_model_label: &'static str,
    /// Runtime-verified raw policy set.
    pub verified_raw_values: [u16; 4],
    /// Raw policy note.
    pub raw_policy_note: &'static str,
    /// Semantic notes.
    pub semantics: ManualTaSemantics,
    /// Per-channel rows in input order.
    pub channels: Vec<ManualChannelDelay>,
    /// True only when every channel mapping passes the policy precheck.
    pub all_channels_apply_policy_valid: bool,
    /// Deterministic warnings.
    pub warnings: Vec<ManualTaWarning>,
}

impl ManualTimeAlignmentProposal {
    /// Look up a channel row by label.
    #[must_use]
    pub fn channel(&self, label: &str) -> Option<&ManualChannelDelay> {
        self.channels.iter().find(|row| row.channel == label)
    }
}

/// Manual calculator result.
#[derive(Debug, Clone, PartialEq)]
pub enum ManualTaResult {
    /// Valid proposal for review.
    Proposal(Box<ManualTimeAlignmentProposal>),
    /// Typed refusal; no proposal produced.
    Refused(ManualTaRefusal),
}

impl ManualTaResult {
    /// Borrow the proposal when present.
    #[must_use]
    pub fn proposal(&self) -> Option<&ManualTimeAlignmentProposal> {
        match self {
            Self::Proposal(proposal) => Some(proposal),
            Self::Refused(_) => None,
        }
    }

    /// Borrow the refusal when present.
    #[must_use]
    pub fn refusal(&self) -> Option<&ManualTaRefusal> {
        match self {
            Self::Refused(refusal) => Some(refusal),
            Self::Proposal(_) => None,
        }
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn validate_input(
    input: &ManualTimeAlignmentInput,
) -> (Vec<ManualTaRefusalReason>, Vec<Option<f64>>, Option<f64>) {
    let mut reasons = Vec::new();
    if input.rounding.ms_decimals > 9 {
        reasons.push(ManualTaRefusalReason::InvalidDisplayPrecision {
            field: "ms_decimals",
            decimals: input.rounding.ms_decimals,
        });
    }
    if input.rounding.distance_decimals > 9 {
        reasons.push(ManualTaRefusalReason::InvalidDisplayPrecision {
            field: "distance_decimals",
            decimals: input.rounding.distance_decimals,
        });
    }
    if input.channels.is_empty() {
        reasons.push(ManualTaRefusalReason::NoChannels);
    }

    let mut distances_m = Vec::with_capacity(input.channels.len());
    let mut seen_labels: Vec<&str> = Vec::with_capacity(input.channels.len());
    for (index, channel) in input.channels.iter().enumerate() {
        if channel.channel.trim().is_empty() {
            reasons.push(ManualTaRefusalReason::EmptyChannelLabel { index });
        } else if seen_labels.iter().any(|seen| *seen == channel.channel) {
            reasons.push(ManualTaRefusalReason::DuplicateChannel {
                channel: channel.channel.clone(),
            });
        } else {
            seen_labels.push(channel.channel.as_str());
        }
        match channel.distance {
            None => {
                reasons.push(ManualTaRefusalReason::MissingDistance {
                    channel: channel.channel.clone(),
                });
                distances_m.push(None);
            }
            Some(value) if !value.is_finite() => {
                reasons.push(ManualTaRefusalReason::NonFiniteDistance {
                    channel: channel.channel.clone(),
                });
                distances_m.push(None);
            }
            Some(value) if value < 0.0 => {
                reasons.push(ManualTaRefusalReason::NegativeDistance {
                    channel: channel.channel.clone(),
                    value,
                });
                distances_m.push(None);
            }
            Some(value) => {
                let meters = distance_to_meters(value, input.distance_unit);
                if meters.is_none() || !meters.is_some_and(f64::is_finite) {
                    reasons.push(ManualTaRefusalReason::NonFiniteDistance {
                        channel: channel.channel.clone(),
                    });
                    distances_m.push(None);
                } else {
                    distances_m.push(meters);
                }
            }
        }
    }

    let speed = speed_of_sound_mps(input.temperature_c);
    if speed.is_none() {
        reasons.push(ManualTaRefusalReason::InvalidTemperature {
            value: input.temperature_c,
        });
    }

    if let ManualReference::Channel(reference) = &input.reference {
        if !input
            .channels
            .iter()
            .any(|channel| &channel.channel == reference)
        {
            reasons.push(ManualTaRefusalReason::UnknownReference {
                channel: reference.clone(),
            });
        }
    }
    (reasons, distances_m, speed)
}

/// Compute a manual time-alignment proposal from channel distances and ambient
/// temperature. Pure, deterministic and local; never clamps or writes.
#[must_use]
pub fn calculate_manual_time_alignment(input: &ManualTimeAlignmentInput) -> ManualTaResult {
    let (mut reasons, distances_m, speed) = validate_input(input);
    if !reasons.is_empty() {
        return ManualTaResult::Refused(ManualTaRefusal {
            reasons,
            proposal_created: false,
            hardware_write_attempted: false,
            auto_apply: false,
        });
    }
    let Some(speed) = speed else {
        // Defensive: validation above always catches this, but never panic.
        return ManualTaResult::Refused(ManualTaRefusal {
            reasons: vec![ManualTaRefusalReason::InvalidTemperature {
                value: input.temperature_c,
            }],
            proposal_created: false,
            hardware_write_attempted: false,
            auto_apply: false,
        });
    };

    let reference_index = match &input.reference {
        ManualReference::Channel(reference) => input
            .channels
            .iter()
            .position(|channel| &channel.channel == reference)
            .unwrap_or(0),
        ManualReference::AutoFarthest => {
            let mut best_index = 0usize;
            let mut best_distance = distances_m[0].unwrap_or(0.0);
            for (index, distance) in distances_m.iter().enumerate().skip(1) {
                if let Some(distance) = distance {
                    // Strict `>` keeps the earliest input channel on exact ties.
                    if *distance > best_distance {
                        best_distance = *distance;
                        best_index = index;
                    }
                }
            }
            best_index
        }
    };
    let Some(reference_distance_m) = distances_m[reference_index] else {
        return ManualTaResult::Refused(ManualTaRefusal {
            reasons: vec![ManualTaRefusalReason::MissingDistance {
                channel: input.channels[reference_index].channel.clone(),
            }],
            proposal_created: false,
            hardware_write_attempted: false,
            auto_apply: false,
        });
    };
    let reference_channel = input.channels[reference_index].channel.clone();
    let reference_mode = match &input.reference {
        ManualReference::AutoFarthest => ReferenceSelectionMode::AutoFarthest,
        ManualReference::Channel(_) => ReferenceSelectionMode::Explicit,
    };

    let mut rows = Vec::with_capacity(input.channels.len());
    for (index, channel) in input.channels.iter().enumerate() {
        let Some(distance_m) = distances_m[index] else {
            reasons.push(ManualTaRefusalReason::NonFiniteDistance {
                channel: channel.channel.clone(),
            });
            continue;
        };
        let delay_seconds = (reference_distance_m - distance_m) / speed;
        let delay_ms = delay_seconds * 1000.0;
        let delay_cm = delay_seconds * speed * 100.0;
        let delay_inches = delay_seconds * speed * 100.0 / super::CM_PER_INCH;
        let display_value =
            delay_seconds_to_display(delay_seconds, speed, input.display_unit).unwrap_or(f64::NAN);
        let values = [
            delay_seconds,
            delay_ms,
            delay_cm,
            delay_inches,
            display_value,
        ];
        if values.iter().any(|value| !value.is_finite()) {
            reasons.push(ManualTaRefusalReason::NonFiniteResult {
                channel: channel.channel.clone(),
            });
            continue;
        }
        let display_text = format_delay_value(display_value, input.display_unit, input.rounding);
        let core_48k_raw = assess_raw_delay(delay_ms, TimeEncodingModel::Core48k);
        let dcp680_raw = assess_raw_delay(delay_ms, TimeEncodingModel::Dcp680Formatter);
        let selected_raw = match input.encoding_model {
            TimeEncodingModel::Core48k => core_48k_raw.clone(),
            TimeEncodingModel::Dcp680Formatter => dcp680_raw.clone(),
        };
        let apply_policy_valid = selected_raw.apply_policy_valid;
        rows.push(ManualChannelDelay {
            channel: channel.channel.clone(),
            input_distance_value: channel.distance.unwrap_or(distance_m),
            input_distance_unit: input.distance_unit,
            distance_m,
            is_reference: index == reference_index,
            proposed_electronic_delay_ms: normalize_zero(delay_ms),
            acoustic_arrival_offset_vs_reference_ms: normalize_zero(-delay_ms),
            proposed_electronic_delay_seconds: normalize_zero(delay_seconds),
            delay_cm: normalize_zero(delay_cm),
            delay_inches: normalize_zero(delay_inches),
            display_unit: input.display_unit,
            display_value: normalize_zero(display_value),
            display_text,
            rounding: input.rounding,
            crossover_group_delay_included: false,
            core_48k_raw,
            dcp680_raw,
            selected_raw,
            apply_policy_valid,
        });
    }

    if !reasons.is_empty() {
        return ManualTaResult::Refused(ManualTaRefusal {
            reasons,
            proposal_created: false,
            hardware_write_attempted: false,
            auto_apply: false,
        });
    }

    let all_channels_apply_policy_valid = rows.iter().all(|row| row.apply_policy_valid);
    let mut warnings = vec![
        ManualTaWarning::CrossoverGroupDelayNotModeled,
        ManualTaWarning::ElectronicDelayIsLocalProposal,
        ManualTaWarning::AcousticArrivalPropagationOnly,
        ManualTaWarning::RawMappingInferred,
        ManualTaWarning::HardwareMappingNotVerified,
        ManualTaWarning::DisplayRoundingPresentationOnly,
    ];
    if input.encoding_model == TimeEncodingModel::Dcp680Formatter {
        warnings.push(ManualTaWarning::Dcp680HypothesisNotLiveVerified);
    }

    ManualTaResult::Proposal(Box::new(ManualTimeAlignmentProposal {
        proposal_version: super::MANUAL_TA_PROPOSAL_VERSION,
        classification: MANUAL_TA_CLASSIFICATION,
        label: MANUAL_TA_LABEL,
        policy_note: MANUAL_TA_POLICY_NOTE,
        flags: TaProposalFlags::proposal_only(MANUAL_TA_MODEL_LABEL, MANUAL_TA_HYPOTHESIS_LABEL),
        model_label: MANUAL_TA_MODEL_LABEL,
        speed_of_sound_mps: speed,
        speed_of_sound_formula: SPEED_OF_SOUND_FORMULA,
        temperature_c: input.temperature_c,
        distance_unit: input.distance_unit,
        display_unit: input.display_unit,
        rounding: input.rounding,
        display_rounding_note: DISPLAY_ROUNDING_NOTE,
        reference_mode,
        reference_channel,
        reference_distance_m,
        reference_tie_break_note: REFERENCE_TIE_BREAK_NOTE,
        encoding_model: input.encoding_model,
        encoding_model_label: input.encoding_model.label(),
        verified_raw_values: TIME_ALIGNMENT_VERIFIED_RAW_VALUES,
        raw_policy_note: RAW_POLICY_NOTE,
        semantics: ManualTaSemantics::default(),
        channels: rows,
        all_channels_apply_policy_valid,
        warnings,
    }))
}
