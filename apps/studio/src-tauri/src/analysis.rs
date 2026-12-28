//! Offline, proposal-only Auto EQ and Auto Time Alignment command bridge.
//!
//! Every command in this module wraps pure functions from `zac009-analysis`
//! over measurements imported into this application session's in-memory store.
//! These commands perform zero device/simulator reads or writes, zero A1/A2
//! frames, and do not access the filesystem, network, audio capture/playback
//! or hardware from the backend; imported files are read locally by the
//! renderer's file picker/FileReader and exports use browser Copy/Download.
//! Results are deterministic proposals/refusals for explicit user review and
//! export only; no apply/save command exists in this slice.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zac009_analysis::{
    AUTO_EQ_POLICY_NOTE, AUTO_TA_POLICY_NOTE, AcousticCalibration, AcousticChannelInput,
    AcousticRepeat, AcousticSignal, AcousticValidationFlags, AutoEqConstraints, AutoEqInput,
    AutoEqProposal, AutoEqRefusal, AutoEqResult, AutoTaConfig, AutoTaInput, AutoTaProposal,
    AutoTaRefusal, AutoTaRefusalReason, AutoTaResult, DisplayRounding, MANUAL_TA_POLICY_NOTE,
    MagnitudeUnit, ManualChannelDistance, ManualReference, ManualTaRefusal, ManualTaRefusalReason,
    ManualTaResult, ManualTimeAlignmentInput, ManualTimeAlignmentProposal, MeasurementFlags,
    MeasurementInput, MeasurementPosition, MeasurementUnits, OptimizerRegularization,
    PositionAveraging, ProposalFlags, RefusalReason, TaProposalFlags, TargetCurve, TargetSource,
    TargetSpec, TimeEncodingModel, auto_ta_proposal_to_csv, auto_ta_proposal_to_json,
    auto_ta_refusal_to_csv, auto_ta_refusal_to_json, auto_ta_repeat_diagnostics_to_csv,
    calculate_manual_time_alignment, estimate_auto_time_alignment, manual_proposal_to_csv,
    manual_proposal_to_json, manual_refusal_to_csv, manual_refusal_to_json, optimize_auto_eq,
    parse_display_unit, parse_distance_unit, parse_encoding_model, proposal_bands_to_csv,
    proposal_diagnostics_to_csv, proposal_to_json, refusal_to_json,
};

use crate::error::StudioError;
use crate::measurements::{
    ANALYSIS_NO_DEVICE_NOTE, MAX_CHANNEL_LABEL_CHARS, MAX_MEASUREMENT_COUNT, MeasurementStore,
    RecordingKind, StoredMeasurement, StoredMeasurementData, finite_option, sanitize_plain_text,
};
use crate::service::StudioService;

/// Maximum analysis grid points accepted from the frontend.
pub const MAX_ANALYSIS_GRID_POINTS: usize = 2048;
/// Maximum editable target control points.
pub const MAX_TARGET_CONTROL_POINTS: usize = 512;
/// Maximum total measurement points across Auto EQ positions.
pub const MAX_AUTO_EQ_TOTAL_MEASUREMENT_POINTS: usize = 200_000;
/// Maximum manual TA input channels.
pub const MAX_MANUAL_TA_CHANNELS: usize = 64;
/// Maximum acoustic TA input channels.
pub const MAX_AUTO_TA_CHANNELS: usize = 64;
/// Maximum acoustic repeats per channel.
pub const MAX_AUTO_TA_REPEATS_PER_CHANNEL: usize = 64;
/// Maximum total acoustic repeats referenced in one request.
pub const MAX_AUTO_TA_TOTAL_REPEATS: usize = 1024;
/// Maximum generated proposal/export string length (4 MiB each).
pub const MAX_ANALYSIS_EXPORT_BYTES: usize = 4 * 1024 * 1024;

/// Proposal-only policy note included in limitations.
pub const PROPOSAL_ONLY_NOTE: &str = "Proposal only: no apply/save-to-device command exists in this offline slice; explicit user review and a separate hardware gate are required before any device write.";

/// Raw mapping summary for UI (no hardware write semantics).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawDelayMappingSummaryDto {
    /// Mapping model label.
    pub model: String,
    /// Model label including INFERRED.
    pub model_label: String,
    /// Evidence class label (`INFERRED`).
    pub evidence_label: String,
    /// Unclamped finite raw candidate when representable.
    pub candidate_raw: Option<f64>,
    /// Transport-valid u16 raw when representable.
    pub raw: Option<u16>,
    /// Whether a transport-valid raw was produced.
    pub raw_in_transport_range: bool,
    /// Round-trip decoded delay in ms.
    pub decoded_delay_ms: Option<f64>,
    /// Quantization error in ms.
    pub quantization_error_ms: Option<f64>,
    /// Whether raw is in the H3-verified policy set.
    pub in_verified_policy_set: bool,
    /// Whether the selected raw mapping passes the policy precheck.
    pub apply_policy_valid: bool,
    /// Deterministic human-readable issues (never clamped).
    pub issues: Vec<String>,
}

/// Display rounding summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundingDto {
    /// Millisecond display decimals.
    pub ms_decimals: u8,
    /// Distance display decimals.
    pub distance_decimals: u8,
}

/// Proposal-only safety flags mirrored from library outputs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaFlagsSummaryDto {
    /// Library `proposal_only`.
    pub proposal_only: bool,
    /// Library `requires_user_review`.
    pub requires_user_review: bool,
    /// Library `auto_apply`.
    pub auto_apply: bool,
    /// Library `hardware_gate_required`.
    pub hardware_gate_required: bool,
    /// Library `measured_before_after`.
    pub measured_before_after: bool,
    /// Library `dsp_effect_verified`.
    pub dsp_effect_verified: bool,
    /// Library `hardware_validated`.
    pub hardware_validated: bool,
    /// Library model label.
    pub model_label: String,
    /// Library hypothesis label.
    pub hypothesis_label: String,
}

/// Library refusal summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefusalSummaryDto {
    /// Deterministic refusal reason strings.
    pub reasons: Vec<String>,
    /// Library `proposal_created` (always false).
    pub proposal_created: bool,
    /// Library `hardware_write_attempted` (always false).
    pub hardware_write_attempted: bool,
    /// Library `auto_apply` (always false).
    pub auto_apply: bool,
    /// Library policy note.
    pub policy_note: String,
}

// ---------------------------------------------------------------------------
// Auto EQ request/response DTOs
// ---------------------------------------------------------------------------

/// Position averaging strategy request enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionAveragingRequest {
    /// Arithmetic mean of dB values.
    #[default]
    ArithmeticDb,
    /// Power/energy average.
    PowerEnergy,
}

impl From<PositionAveragingRequest> for PositionAveraging {
    fn from(value: PositionAveragingRequest) -> Self {
        match value {
            PositionAveragingRequest::ArithmeticDb => Self::ArithmeticDb,
            PositionAveragingRequest::PowerEnergy => Self::PowerEnergy,
        }
    }
}

/// Target provenance request enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetSourceRequest {
    /// Predefined/global target.
    Global,
    /// User-edited override.
    UserEdited,
}

impl From<TargetSourceRequest> for TargetSource {
    fn from(value: TargetSourceRequest) -> Self {
        match value {
            TargetSourceRequest::Global => Self::Global,
            TargetSourceRequest::UserEdited => Self::UserEdited,
        }
    }
}

/// Target curve kind request enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetCurveKindRequest {
    /// Per-grid dB values matching the analysis grid.
    PerGrid,
    /// Editable control points.
    ControlPoints,
}

/// Explicit caller-declared Auto EQ measurement flags. Defaults are all
/// uncalibrated/false; calibration is never auto-claimed from CSV metadata.
/// Studio rejects any request that sets `calibratedSpl` or
/// `calibrationValidated` true because no calibration validation workflow
/// exists in this application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct AutoEqFlagsRequest {
    /// Rejected if true: ZAC Studio cannot validate calibrated SPL claims.
    pub calibrated_spl: bool,
    /// Rejected if true: ZAC Studio cannot validate a calibration chain.
    pub calibration_validated: bool,
    /// Caller declares an uncalibrated phone microphone.
    pub phone_mic: bool,
    /// Caller declares capture clipping.
    pub clipping_detected: bool,
    /// Caller declares SNR/noise-floor failure.
    pub low_snr_or_noise_floor_failure: bool,
}

/// Target curve request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetSpecRequest {
    /// Target provenance (`global` or `user_edited`).
    pub source: TargetSourceRequest,
    /// Optional target label (sanitized/truncated).
    #[serde(default)]
    pub label: Option<String>,
    /// Curve kind (`per_grid` or `control_points`).
    pub curve: TargetCurveKindRequest,
    /// Target values in dB.
    pub values_db: Vec<f64>,
    /// Control-point frequencies in Hz (control_points only).
    #[serde(default)]
    pub frequencies_hz: Option<Vec<f64>>,
}

/// Partial Auto EQ constraints request; omitted fields use library defaults.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct AutoEqConstraintsRequest {
    /// Minimum filter frequency (Hz).
    pub min_frequency_hz: Option<f64>,
    /// Maximum filter frequency (Hz).
    pub max_frequency_hz: Option<f64>,
    /// Maximum boost (dB).
    pub max_boost_db: Option<f64>,
    /// Maximum cut magnitude (dB).
    pub max_cut_db: Option<f64>,
    /// Minimum octave bandwidth.
    pub min_bandwidth_oct: Option<f64>,
    /// Maximum octave bandwidth.
    pub max_bandwidth_oct: Option<f64>,
    /// Minimum boost bandwidth (octaves).
    pub min_boost_bandwidth_oct: Option<f64>,
    /// Available band slots.
    pub available_band_slots: Option<usize>,
    /// Maximum filter count.
    pub max_filter_count: Option<usize>,
    /// Blocked zero-based slots.
    pub blocked_slots: Option<Vec<usize>>,
    /// Cuts-only mode.
    pub cuts_only: Option<bool>,
    /// Total positive-gain budget (dB).
    pub max_total_boost_db: Option<f64>,
    /// Predicted max boost cap (dB).
    pub max_predicted_boost_db: Option<f64>,
    /// Minimum center separation (octaves).
    pub min_frequency_separation_oct: Option<f64>,
    /// Maximum greedy iterations.
    pub max_iterations: Option<usize>,
    /// Convergence tolerance (dB).
    pub convergence_tolerance_db: Option<f64>,
    /// Deep cancellation threshold (dB).
    pub deep_cancellation_threshold_db: Option<f64>,
}

impl AutoEqConstraintsRequest {
    fn apply(&self, constraints: &mut AutoEqConstraints) {
        if let Some(value) = self.min_frequency_hz {
            constraints.min_frequency_hz = value;
        }
        if let Some(value) = self.max_frequency_hz {
            constraints.max_frequency_hz = value;
        }
        if let Some(value) = self.max_boost_db {
            constraints.max_boost_db = value;
        }
        if let Some(value) = self.max_cut_db {
            constraints.max_cut_db = value;
        }
        if let Some(value) = self.min_bandwidth_oct {
            constraints.min_bandwidth_oct = value;
        }
        if let Some(value) = self.max_bandwidth_oct {
            constraints.max_bandwidth_oct = value;
        }
        if let Some(value) = self.min_boost_bandwidth_oct {
            constraints.min_boost_bandwidth_oct = value;
        }
        if let Some(value) = self.available_band_slots {
            constraints.available_band_slots = value;
        }
        if let Some(value) = self.max_filter_count {
            constraints.max_filter_count = value;
        }
        if let Some(value) = &self.blocked_slots {
            constraints.blocked_slots = value.clone();
        }
        if let Some(value) = self.cuts_only {
            constraints.cuts_only = value;
        }
        if let Some(value) = self.max_total_boost_db {
            constraints.max_total_boost_db = value;
        }
        if let Some(value) = self.max_predicted_boost_db {
            constraints.max_predicted_boost_db = value;
        }
        if let Some(value) = self.min_frequency_separation_oct {
            constraints.min_frequency_separation_oct = value;
        }
        if let Some(value) = self.max_iterations {
            constraints.max_iterations = value;
        }
        if let Some(value) = self.convergence_tolerance_db {
            constraints.convergence_tolerance_db = value;
        }
        if let Some(value) = self.deep_cancellation_threshold_db {
            constraints.deep_cancellation_threshold_db = value;
        }
    }
}

/// Partial optimizer regularization request; omitted fields use defaults.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct RegularizationRequest {
    /// Filter-count penalty.
    pub filter_count_penalty: Option<f64>,
    /// Boost penalty per dB^2.
    pub boost_penalty_per_db2: Option<f64>,
    /// Cut penalty per dB^2.
    pub cut_penalty_per_db2: Option<f64>,
    /// Bandwidth penalty per octave.
    pub bandwidth_penalty_per_oct: Option<f64>,
    /// Close-pair density penalty.
    pub density_penalty_per_pair: Option<f64>,
    /// Density reference distance (octaves).
    pub density_reference_oct: Option<f64>,
}

impl RegularizationRequest {
    fn apply(&self, regularization: &mut OptimizerRegularization) {
        if let Some(value) = self.filter_count_penalty {
            regularization.filter_count_penalty = value;
        }
        if let Some(value) = self.boost_penalty_per_db2 {
            regularization.boost_penalty_per_db2 = value;
        }
        if let Some(value) = self.cut_penalty_per_db2 {
            regularization.cut_penalty_per_db2 = value;
        }
        if let Some(value) = self.bandwidth_penalty_per_oct {
            regularization.bandwidth_penalty_per_oct = value;
        }
        if let Some(value) = self.density_penalty_per_pair {
            regularization.density_penalty_per_pair = value;
        }
        if let Some(value) = self.density_reference_oct {
            regularization.density_reference_oct = value;
        }
    }
}

/// Auto EQ proposal request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutoEqRequest {
    /// Explicit channel label for this single-channel optimization.
    pub channel_label: String,
    /// Explicit sample rate used by the nominal model (Hz).
    pub sample_rate_hz: f64,
    /// Ordered CSV response measurement ids (one per position).
    pub measurement_ids: Vec<String>,
    /// Averaging strategy for multiple positions.
    #[serde(default)]
    pub position_averaging: PositionAveragingRequest,
    /// Caller-declared measurement flags.
    #[serde(default)]
    pub measurement_flags: AutoEqFlagsRequest,
    /// Target curve specification.
    pub target: TargetSpecRequest,
    /// Strictly increasing analysis grid (Hz).
    pub grid_hz: Vec<f64>,
    /// Optional per-grid objective weights.
    #[serde(default)]
    pub weights: Option<Vec<f64>>,
    /// Optional partial constraints.
    #[serde(default)]
    pub constraints: AutoEqConstraintsRequest,
    /// Optional partial regularization.
    #[serde(default)]
    pub regularization: RegularizationRequest,
}

/// Library Auto EQ flags summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqFlagsSummaryDto {
    /// Library `proposal_only`.
    pub proposal_only: bool,
    /// Library `requires_user_review`.
    pub requires_user_review: bool,
    /// Library `auto_apply`.
    pub auto_apply: bool,
    /// Library `hardware_gate_required`.
    pub hardware_gate_required: bool,
    /// Library `measured_before_after`.
    pub measured_before_after: bool,
    /// Library `dsp_effect_verified`.
    pub dsp_effect_verified: bool,
    /// Library `hardware_validated`.
    pub hardware_validated: bool,
    /// Library model label.
    pub model_label: String,
    /// Library model classification.
    pub model_classification: String,
    /// Whether the library labeled input as calibrated SPL.
    pub input_calibrated_spl: bool,
}

/// Compact proposed band summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqBandSummaryDto {
    /// Provisional slot index (not written).
    pub proposed_slot: usize,
    /// Center frequency (Hz).
    pub frequency_hz: f64,
    /// Gain (dB).
    pub gain_db: f64,
    /// Octave bandwidth.
    pub bandwidth_oct: f64,
    /// Derived Q.
    pub q: f64,
    /// Direction label (`cut` or `boost`).
    pub direction: String,
}

/// Compact metrics summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqMetricsSummaryDto {
    /// Baseline weighted RMS error (dB).
    pub baseline_weighted_rms_error_db: f64,
    /// Proposed weighted RMS error (dB).
    pub proposed_weighted_rms_error_db: f64,
    /// Weighted RMS improvement (dB).
    pub weighted_rms_improvement_db: f64,
    /// Baseline max absolute error (dB).
    pub baseline_max_abs_error_db: f64,
    /// Proposed max absolute error (dB).
    pub proposed_max_abs_error_db: f64,
    /// Max absolute error improvement (dB).
    pub max_abs_improvement_db: f64,
    /// Baseline minimum signed residual (dB).
    pub baseline_min_residual_db: f64,
    /// Baseline maximum signed residual (dB).
    pub baseline_max_residual_db: f64,
    /// Proposed minimum signed residual (dB).
    pub proposed_min_residual_db: f64,
    /// Proposed maximum signed residual (dB).
    pub proposed_max_residual_db: f64,
    /// Total positive gain across bands (dB).
    pub total_positive_gain_db: f64,
    /// Modeled maximum positive-band boost (dB).
    pub predicted_max_boost_db: f64,
}

/// Compact residual issue summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqResidualIssueDto {
    /// Worst-point frequency (Hz).
    pub frequency_hz: f64,
    /// Signed residual (dB).
    pub residual_db: f64,
    /// Absolute magnitude (dB).
    pub magnitude_db: f64,
    /// Region minimum frequency (Hz).
    pub region_min_hz: f64,
    /// Region maximum frequency (Hz).
    pub region_max_hz: f64,
    /// Region width (octaves).
    pub region_width_oct: f64,
    /// Stable reason label.
    pub reason: String,
}

/// Compact Auto EQ proposal summary for UI display.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqSummaryDto {
    /// Channel label.
    pub channel_label: Option<String>,
    /// Sample rate used (Hz).
    pub sample_rate_hz: f64,
    /// Target provenance label.
    pub target_source: String,
    /// Optional target label.
    pub target_label: Option<String>,
    /// Whether the target overrode the global target.
    pub target_overrides_global: bool,
    /// Proposed band count.
    pub filter_count: usize,
    /// Proposed bands.
    pub bands: Vec<AutoEqBandSummaryDto>,
    /// Proposal status label.
    pub status: String,
    /// Stop reason label.
    pub stop_reason: String,
    /// Baseline/proposed metrics.
    pub metrics: AutoEqMetricsSummaryDto,
    /// Residual issues/rejected regions.
    pub residual_issues: Vec<AutoEqResidualIssueDto>,
    /// Uncertainty confidence label.
    pub uncertainty_confidence: String,
    /// Effective measurement calibration label (library output).
    pub calibrated_spl: bool,
    /// Whether input was relative/uncalibrated (library output).
    pub uncalibrated_relative: bool,
    /// Proposal warning labels.
    pub warnings: Vec<String>,
    /// Library safety/evidence flags.
    pub flags: AutoEqFlagsSummaryDto,
}

/// Auto EQ proposal/refusal response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqResponse {
    /// Always `true`.
    pub ok: bool,
    /// Always `true`.
    pub simulated: bool,
    /// Literal offline-analysis marker.
    pub offline_analysis: bool,
    /// Literal offline-analysis marker.
    pub transport: String,
    /// Outcome status (`proposal` or `refused`).
    pub status: String,
    /// Command-level proposal-only marker (always `true`).
    pub proposal_only: bool,
    /// Always `false`.
    pub auto_apply: bool,
    /// Always `true`.
    pub requires_user_review: bool,
    /// Always `true`.
    pub hardware_gate_required: bool,
    /// Always `0`.
    pub writes_attempted: u32,
    /// Always `0`.
    pub a1_frames: u32,
    /// Always `0`.
    pub a2_frames: u32,
    /// Always `false`.
    pub hardware_access: bool,
    /// Always `false`.
    pub network_access: bool,
    /// Always `false`.
    pub hardware_validated: bool,
    /// Deterministic proposal JSON when status is `proposal`.
    pub proposal_json: Option<String>,
    /// Deterministic refusal JSON when status is `refused`.
    pub refusal_json: Option<String>,
    /// Bands CSV for proposals (`null` on refusal).
    pub export_csv: Option<String>,
    /// Diagnostics CSV for proposals (`null` on refusal).
    pub diagnostics_csv: Option<String>,
    /// Refusal reason strings (empty for proposals).
    pub refusal_reasons: Vec<String>,
    /// Library refusal summary (`null` for proposals).
    pub refusal: Option<RefusalSummaryDto>,
    /// Compact proposal summary (`null` for refusals).
    pub summary: Option<AutoEqSummaryDto>,
    /// Proposal warnings or empty on refusal.
    pub warnings: Vec<String>,
    /// Policy/offline limitations.
    pub limitations: Vec<String>,
}

// ---------------------------------------------------------------------------
// Manual TA request/response DTOs
// ---------------------------------------------------------------------------

/// One manual TA channel distance request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManualChannelRequest {
    /// Channel/output label.
    pub channel: String,
    /// Distance in the request unit; `null`/omitted means missing.
    #[serde(default)]
    pub distance: Option<f64>,
}

/// Display rounding request overrides.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct RoundingRequest {
    /// Millisecond display decimals.
    pub ms_decimals: Option<u8>,
    /// Distance display decimals.
    pub distance_decimals: Option<u8>,
}

/// Manual TA proposal request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManualTaRequest {
    /// Channels and distances in input order.
    pub channels: Vec<ManualChannelRequest>,
    /// Distance unit (`cm` or `in`).
    pub distance_unit: String,
    /// Optional display unit (`ms`, `cm`, `in`); default `ms`.
    #[serde(default)]
    pub display_unit: Option<String>,
    /// Optional ambient temperature degC; default 20.0.
    #[serde(default)]
    pub temperature_c: Option<f64>,
    /// Optional reference (`auto_farthest` or channel label).
    #[serde(default)]
    pub reference: Option<String>,
    /// Optional encoding model (`core48k` or `dcp680`); default `core48k`.
    #[serde(default)]
    pub encoding_model: Option<String>,
    /// Optional rounding overrides.
    #[serde(default)]
    pub rounding: Option<RoundingRequest>,
}

/// Manual TA per-channel summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualChannelSummaryDto {
    /// Channel label.
    pub channel: String,
    /// Whether this row is the selected reference.
    pub is_reference: bool,
    /// Input distance value.
    pub input_distance_value: f64,
    /// Input distance unit.
    pub input_distance_unit: String,
    /// Input distance in metres.
    pub distance_m: f64,
    /// Proposed electronic delay in ms (unrounded).
    pub proposed_electronic_delay_ms: f64,
    /// Acoustic arrival offset vs reference in ms.
    pub acoustic_arrival_offset_vs_reference_ms: f64,
    /// Proposed electronic delay in seconds.
    pub proposed_electronic_delay_seconds: f64,
    /// Delay expressed in cm at the selected speed of sound.
    pub delay_cm: f64,
    /// Delay expressed in inches at the selected speed of sound.
    pub delay_inches: f64,
    /// Display unit.
    pub display_unit: String,
    /// Unrounded display value.
    pub display_value: f64,
    /// Rounded display text.
    pub display_text: String,
    /// Always `false`: crossover group delay not modeled.
    pub crossover_group_delay_included: bool,
    /// Mapping for the selected encoding model.
    pub selected_raw: RawDelayMappingSummaryDto,
    /// Core 48 kHz INFERRED mapping.
    pub core_48k_raw: RawDelayMappingSummaryDto,
    /// DCP680 formatter INFERRED mapping hypothesis.
    pub dcp680_raw: RawDelayMappingSummaryDto,
    /// Whether the selected mapping passes the raw policy precheck.
    pub apply_policy_valid: bool,
    /// Selected mapping issues.
    pub issues: Vec<String>,
}

/// Manual TA proposal summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualTaSummaryDto {
    /// Proposal schema version.
    pub proposal_version: String,
    /// Speed of sound (m/s).
    pub speed_of_sound_mps: f64,
    /// Temperature used (degC).
    pub temperature_c: f64,
    /// Input distance unit.
    pub distance_unit: String,
    /// Display unit.
    pub display_unit: String,
    /// Display rounding used.
    pub rounding: RoundingDto,
    /// Reference selection mode.
    pub reference_mode: String,
    /// Selected reference channel.
    pub reference_channel: String,
    /// Reference distance in metres.
    pub reference_distance_m: f64,
    /// Encoding model selected.
    pub encoding_model: String,
    /// Whether all channels pass the raw policy precheck.
    pub all_channels_apply_policy_valid: bool,
    /// Per-channel rows in input order.
    pub channels: Vec<ManualChannelSummaryDto>,
    /// Deterministic warnings.
    pub warnings: Vec<String>,
    /// Library safety flags.
    pub flags: TaFlagsSummaryDto,
}

/// Manual TA response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualTaResponse {
    /// Always `true`.
    pub ok: bool,
    /// Always `true`.
    pub simulated: bool,
    /// Literal offline-analysis marker.
    pub offline_analysis: bool,
    /// Literal offline-analysis marker.
    pub transport: String,
    /// Outcome status (`proposal` or `refused`).
    pub status: String,
    /// Always `true`.
    pub proposal_only: bool,
    /// Always `false`.
    pub auto_apply: bool,
    /// Always `true`.
    pub requires_user_review: bool,
    /// Always `true`.
    pub hardware_gate_required: bool,
    /// Always `0`.
    pub writes_attempted: u32,
    /// Always `0`.
    pub a1_frames: u32,
    /// Always `0`.
    pub a2_frames: u32,
    /// Always `false`.
    pub hardware_access: bool,
    /// Always `false`.
    pub network_access: bool,
    /// Always `false`.
    pub hardware_validated: bool,
    /// Deterministic proposal JSON when status is `proposal`.
    pub proposal_json: Option<String>,
    /// Deterministic refusal JSON when status is `refused`.
    pub refusal_json: Option<String>,
    /// Proposal/refusal CSV export.
    pub export_csv: Option<String>,
    /// Refusal reason strings (empty for proposals).
    pub refusal_reasons: Vec<String>,
    /// Library refusal summary (`null` for proposals).
    pub refusal: Option<RefusalSummaryDto>,
    /// Compact proposal summary (`null` for refusals).
    pub summary: Option<ManualTaSummaryDto>,
    /// Proposal warnings or empty on refusal.
    pub warnings: Vec<String>,
    /// Policy/offline limitations.
    pub limitations: Vec<String>,
}

// ---------------------------------------------------------------------------
// Acoustic TA request/response DTOs
// ---------------------------------------------------------------------------

/// One acoustic TA channel request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutoTaChannelRequest {
    /// Channel/output label.
    pub label: String,
    /// Ordered WAV measurement ids (repeats grouped).
    pub measurement_ids: Vec<String>,
    /// Optional declared SNR applied to every repeat of this channel.
    #[serde(default)]
    pub declared_snr_db: Option<f64>,
}

/// Calibration/timebase flags request (all booleans required).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcousticCalibrationRequest {
    /// Closed loopback path calibrated.
    pub loopback_calibrated: bool,
    /// Known loopback latency in ms.
    #[serde(default)]
    pub loopback_latency_ms: Option<f64>,
    /// Reference channel trace/position validated.
    pub reference_validated: bool,
    /// Captures share one clock/session.
    pub common_clock_session: bool,
    /// Captures were sequential.
    pub sequential_capture: bool,
    /// Sequential drift bound in ms.
    #[serde(default)]
    pub sequential_drift_bound_ms: Option<f64>,
    /// Latency calibration uncertainty in ms.
    #[serde(default)]
    pub latency_uncertainty_ms: Option<f64>,
    /// Bluetooth/wireless audio path involved.
    pub bluetooth_path: bool,
}

/// Capture validation flags request (all booleans required).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcousticValidationRequest {
    /// Capture clipping detected.
    pub clipping_detected: bool,
    /// SNR/noise-floor validation failed.
    pub low_snr_or_noise_floor_failure: bool,
    /// Reference channel flagged unreliable.
    pub reference_unreliable: bool,
    /// Sample-rate mismatch flagged.
    pub sample_rate_mismatch_flagged: bool,
}

/// Optional acoustic estimator config overrides.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct AutoTaConfigRequest {
    /// Minimum trace RMS.
    pub min_rms: Option<f64>,
    /// Minimum SNR (dB).
    pub min_snr_db: Option<f64>,
    /// Minimum peak correlation.
    pub min_peak_correlation: Option<f64>,
    /// Minimum peak-to-sidelobe ratio (dB).
    pub min_peak_to_sidelobe_ratio_db: Option<f64>,
    /// Peak exclusion radius (samples).
    pub peak_exclusion_radius_samples: Option<usize>,
    /// Minimum samples per trace.
    pub min_samples_per_trace: Option<usize>,
    /// Maximum samples per trace.
    pub max_samples_per_trace: Option<usize>,
    /// Maximum channels.
    pub max_channels: Option<usize>,
    /// Maximum repeats per channel.
    pub max_repeats: Option<usize>,
    /// Maximum repeat spread (ms).
    pub max_repeat_spread_ms: Option<f64>,
    /// Maximum sequential drift bound (ms).
    pub max_sequential_drift_ms: Option<f64>,
    /// Maximum latency uncertainty (ms).
    pub max_latency_uncertainty_ms: Option<f64>,
    /// Optional absolute lag search cap (samples).
    pub max_lag_samples: Option<usize>,
    /// Windowed-sinc interpolation half-width (samples).
    pub interpolation_half_width_samples: Option<usize>,
    /// Encoding model (`core48k` or `dcp680`).
    pub encoding_model: Option<String>,
    /// Nominal speed of sound (m/s) for equivalent distance.
    pub distance_speed_of_sound_mps: Option<f64>,
}

/// Acoustic TA proposal request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutoTaAcousticRequest {
    /// Reference measurement id (must belong to one of the channels).
    pub reference_measurement_id: String,
    /// Channels with WAV measurement ids grouped as repeats.
    pub channels: Vec<AutoTaChannelRequest>,
    /// Explicit calibration/timebase flags.
    pub calibration: AcousticCalibrationRequest,
    /// Explicit capture validation flags.
    pub validation: AcousticValidationRequest,
    /// Optional estimator config overrides.
    #[serde(default)]
    pub config: Option<AutoTaConfigRequest>,
}

/// Acoustic calibration summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaCalibrationSummaryDto {
    /// Calibration mode label.
    pub calibration_mode: String,
    /// Loopback calibrated flag.
    pub loopback_calibrated: bool,
    /// Loopback latency in ms.
    pub loopback_latency_ms: Option<f64>,
    /// Reference validated flag.
    pub reference_validated: bool,
    /// Common clock/session flag.
    pub common_clock_session: bool,
    /// Sequential capture flag.
    pub sequential_capture: bool,
    /// Sequential drift bound in ms.
    pub sequential_drift_bound_ms: Option<f64>,
    /// Latency uncertainty in ms.
    pub latency_uncertainty_ms: f64,
    /// Maximum allowed latency uncertainty in ms.
    pub max_latency_uncertainty_ms: f64,
    /// Bluetooth path flag.
    pub bluetooth_path: bool,
    /// Whether common path latency cancels in relative differences.
    pub common_path_latency_cancels_in_relative_difference: bool,
    /// Always `false` (no absolute latency claim).
    pub absolute_latency_claimed: bool,
}

/// Acoustic confidence summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaConfidenceSummaryDto {
    /// Repeat count.
    pub repeat_count: usize,
    /// Mean delay (ms).
    pub mean_delay_ms: f64,
    /// Minimum repeat delay (ms).
    pub min_repeat_delay_ms: f64,
    /// Maximum repeat delay (ms).
    pub max_repeat_delay_ms: f64,
    /// Max-min spread (ms).
    pub repeat_spread_ms: f64,
    /// Population standard deviation (ms).
    pub repeat_std_dev_ms: f64,
    /// Minimum peak correlation magnitude.
    pub min_peak_correlation_abs: f64,
    /// Maximum peak correlation magnitude.
    pub max_peak_correlation_abs: f64,
    /// Mean peak correlation magnitude.
    pub mean_peak_correlation_abs: f64,
    /// Worst peak-to-sidelobe ratio (dB).
    pub worst_peak_to_sidelobe_ratio_db: Option<f64>,
    /// Mean peak-to-sidelobe ratio (dB).
    pub mean_peak_to_sidelobe_ratio_db: Option<f64>,
    /// Minimum reference effective SNR (dB).
    pub min_reference_effective_snr_db: Option<f64>,
    /// Minimum channel effective SNR (dB).
    pub min_channel_effective_snr_db: Option<f64>,
    /// Quality label.
    pub quality_label: String,
    /// Per-repeat delay estimates (ms).
    pub repeat_delays_ms: Vec<f64>,
}

/// Acoustic ambiguity diagnostics summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaAmbiguitySummaryDto {
    /// Minimum peak correlation magnitude.
    pub min_peak_correlation_abs: f64,
    /// Required minimum peak correlation.
    pub min_required_peak_correlation: f64,
    /// Worst peak-to-sidelobe ratio (dB).
    pub worst_peak_to_sidelobe_ratio_db: Option<f64>,
    /// Required minimum ratio (dB).
    pub min_required_peak_to_sidelobe_ratio_db: f64,
    /// Whether gates concluded conclusively.
    pub conclusive: bool,
}

/// Acoustic drift diagnostics summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaDriftSummaryDto {
    /// Sequential capture flag.
    pub sequential_capture: bool,
    /// Declared drift bound (ms).
    pub sequential_drift_bound_ms: Option<f64>,
    /// Measured repeat spread (ms).
    pub measured_repeat_spread_ms: f64,
    /// Configured maximum spread (ms).
    pub max_repeat_spread_ms: f64,
    /// Whether drift is within bounds.
    pub drift_within_bound: bool,
}

/// Acoustic per-channel summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaChannelSummaryDto {
    /// Channel label.
    pub channel: String,
    /// Whether this row is the reference channel.
    pub is_reference: bool,
    /// Repeat count.
    pub repeat_count: usize,
    /// Estimated relative delay (ms).
    pub estimated_relative_delay_ms: f64,
    /// Proposed electronic delay (ms).
    pub proposed_electronic_delay_ms: f64,
    /// Acoustic arrival offset vs reference (ms).
    pub acoustic_arrival_offset_vs_reference_ms: f64,
    /// Optional equivalent distance in metres.
    pub equivalent_distance_m: Option<f64>,
    /// Always `false`: crossover group delay not separated.
    pub crossover_group_delay_separated: bool,
    /// Whether the selected raw mapping passes policy precheck.
    pub apply_policy_valid: bool,
    /// Selected raw mapping summary.
    pub selected_raw: RawDelayMappingSummaryDto,
    /// Core 48 kHz INFERRED mapping.
    pub core_48k_raw: RawDelayMappingSummaryDto,
    /// DCP680 formatter INFERRED mapping hypothesis.
    pub dcp680_raw: RawDelayMappingSummaryDto,
    /// Selected raw mapping issues.
    pub issues: Vec<String>,
    /// Confirmation/quality metrics (`null` for reference row).
    pub confidence: Option<AutoTaConfidenceSummaryDto>,
    /// Ambiguity diagnostics (`null` for reference row).
    pub ambiguity: Option<AutoTaAmbiguitySummaryDto>,
    /// Drift diagnostics.
    pub drift: AutoTaDriftSummaryDto,
}

/// Acoustic TA proposal summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaAcousticSummaryDto {
    /// Proposal schema version.
    pub proposal_version: String,
    /// Common sample rate (Hz).
    pub sample_rate_hz: f64,
    /// Reference channel label.
    pub reference_channel: String,
    /// Reference measurement id supplied by the caller.
    pub reference_measurement_id: String,
    /// Calibration summary.
    pub calibration: AutoTaCalibrationSummaryDto,
    /// Selected encoding model.
    pub encoding_model: String,
    /// Whether all channels pass raw policy precheck.
    pub all_channels_apply_policy_valid: bool,
    /// Per-channel rows in input order.
    pub channels: Vec<AutoTaChannelSummaryDto>,
    /// Deterministic warnings.
    pub warnings: Vec<String>,
    /// Library safety flags.
    pub flags: TaFlagsSummaryDto,
}

/// Acoustic TA response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaAcousticResponse {
    /// Always `true`.
    pub ok: bool,
    /// Always `true`.
    pub simulated: bool,
    /// Literal offline-analysis marker.
    pub offline_analysis: bool,
    /// Literal offline-analysis marker.
    pub transport: String,
    /// Outcome status (`proposal` or `refused`).
    pub status: String,
    /// Always `true`.
    pub proposal_only: bool,
    /// Always `false`.
    pub auto_apply: bool,
    /// Always `true`.
    pub requires_user_review: bool,
    /// Always `true`.
    pub hardware_gate_required: bool,
    /// Always `0`.
    pub writes_attempted: u32,
    /// Always `0`.
    pub a1_frames: u32,
    /// Always `0`.
    pub a2_frames: u32,
    /// Always `false`.
    pub hardware_access: bool,
    /// Always `false`.
    pub network_access: bool,
    /// Always `false`.
    pub hardware_validated: bool,
    /// Deterministic proposal JSON when status is `proposal`.
    pub proposal_json: Option<String>,
    /// Deterministic refusal JSON when status is `refused`.
    pub refusal_json: Option<String>,
    /// Proposal/refusal CSV export.
    pub export_csv: Option<String>,
    /// Repeat diagnostics CSV for proposals (`null` on refusal).
    pub repeat_diagnostics_csv: Option<String>,
    /// Refusal reason strings (empty for proposals).
    pub refusal_reasons: Vec<String>,
    /// Library refusal summary (`null` for proposals).
    pub refusal: Option<RefusalSummaryDto>,
    /// Compact proposal summary (`null` for refusals).
    pub summary: Option<AutoTaAcousticSummaryDto>,
    /// Proposal warnings or empty on refusal.
    pub warnings: Vec<String>,
    /// Policy/offline limitations.
    pub limitations: Vec<String>,
}

// ---------------------------------------------------------------------------
// Shared builders
// ---------------------------------------------------------------------------

fn proposal_limitations(policy_note: &str) -> Vec<String> {
    vec![
        policy_note.to_owned(),
        PROPOSAL_ONLY_NOTE.to_owned(),
        ANALYSIS_NO_DEVICE_NOTE.to_owned(),
    ]
}

fn check_export_size(name: &'static str, value: &str) -> Result<(), StudioError> {
    if value.len() > MAX_ANALYSIS_EXPORT_BYTES {
        return Err(StudioError::analysis_output_too_large(
            name,
            value.len(),
            MAX_ANALYSIS_EXPORT_BYTES,
        ));
    }
    Ok(())
}

fn raw_mapping_summary(mapping: &zac009_analysis::RawDelayMapping) -> RawDelayMappingSummaryDto {
    RawDelayMappingSummaryDto {
        model: mapping.model.as_str().to_owned(),
        model_label: mapping.model_label.to_owned(),
        evidence_label: mapping.evidence_label.to_owned(),
        candidate_raw: finite_option(mapping.candidate_raw),
        raw: mapping.raw,
        raw_in_transport_range: mapping.raw_in_transport_range,
        decoded_delay_ms: finite_option(mapping.decoded_delay_ms),
        quantization_error_ms: finite_option(mapping.quantization_error_ms),
        in_verified_policy_set: mapping.in_verified_policy_set,
        apply_policy_valid: mapping.apply_policy_valid,
        issues: mapping.issue_messages(),
    }
}

fn ta_flags_summary(flags: &TaProposalFlags) -> TaFlagsSummaryDto {
    TaFlagsSummaryDto {
        proposal_only: flags.proposal_only,
        requires_user_review: flags.requires_user_review,
        auto_apply: flags.auto_apply,
        hardware_gate_required: flags.hardware_gate_required,
        measured_before_after: flags.measured_before_after,
        dsp_effect_verified: flags.dsp_effect_verified,
        hardware_validated: flags.hardware_validated,
        model_label: flags.model_label.to_owned(),
        hypothesis_label: flags.hypothesis_label.to_owned(),
    }
}

fn auto_eq_flags_summary(flags: &ProposalFlags) -> AutoEqFlagsSummaryDto {
    AutoEqFlagsSummaryDto {
        proposal_only: flags.proposal_only,
        requires_user_review: flags.requires_user_review,
        auto_apply: flags.auto_apply,
        hardware_gate_required: flags.hardware_gate_required,
        measured_before_after: flags.measured_before_after,
        dsp_effect_verified: flags.dsp_effect_verified,
        hardware_validated: flags.hardware_validated,
        model_label: flags.model_label.to_owned(),
        model_classification: flags.model_classification.to_owned(),
        input_calibrated_spl: flags.input_calibrated_spl,
    }
}

fn refusal_summary(
    reasons: &[String],
    proposal_created: bool,
    hardware_write_attempted: bool,
    auto_apply: bool,
    policy_note: &str,
) -> RefusalSummaryDto {
    RefusalSummaryDto {
        reasons: reasons.to_vec(),
        proposal_created,
        hardware_write_attempted,
        auto_apply,
        policy_note: policy_note.to_owned(),
    }
}

// ---------------------------------------------------------------------------
// Auto EQ mapping/builders
// ---------------------------------------------------------------------------

fn build_auto_eq_target(request: &TargetSpecRequest) -> Result<TargetSpec, StudioError> {
    let label = request
        .label
        .as_deref()
        .map(|value| sanitize_plain_text(value, 128))
        .filter(|value| !value.is_empty());
    let curve = match request.curve {
        TargetCurveKindRequest::PerGrid => {
            if request.frequencies_hz.is_some() {
                return Err(StudioError::invalid_analysis_request(
                    "unexpected_target_frequencies",
                    "Target curve 'per_grid' must not include frequenciesHz.",
                ));
            }
            if request.values_db.len() > MAX_ANALYSIS_GRID_POINTS {
                return Err(StudioError::invalid_analysis_request(
                    "target_too_large",
                    "Target valuesDb exceeds the bounded analysis grid point cap.",
                ));
            }
            TargetCurve::PerGrid {
                values_db: request.values_db.clone(),
            }
        }
        TargetCurveKindRequest::ControlPoints => {
            let Some(frequencies_hz) = &request.frequencies_hz else {
                return Err(StudioError::invalid_analysis_request(
                    "missing_target_frequencies",
                    "Target curve 'control_points' requires frequenciesHz.",
                ));
            };
            if frequencies_hz.len() > MAX_TARGET_CONTROL_POINTS
                || request.values_db.len() > MAX_TARGET_CONTROL_POINTS
            {
                return Err(StudioError::invalid_analysis_request(
                    "target_too_large",
                    "Target control points exceed the bounded cap.",
                ));
            }
            TargetCurve::ControlPoints {
                frequencies_hz: frequencies_hz.clone(),
                values_db: request.values_db.clone(),
            }
        }
    };
    Ok(TargetSpec {
        curve,
        source: TargetSource::from(request.source),
        label,
    })
}

fn auto_eq_summary(proposal: &AutoEqProposal) -> AutoEqSummaryDto {
    let bands = proposal
        .bands
        .iter()
        .map(|band| AutoEqBandSummaryDto {
            proposed_slot: band.proposed_slot,
            frequency_hz: band.frequency_hz,
            gain_db: band.gain_db,
            bandwidth_oct: band.bandwidth_oct,
            q: band.q,
            direction: band.direction.as_str().to_owned(),
        })
        .collect();
    let residual_issues = proposal
        .residual_issues
        .iter()
        .map(|issue| AutoEqResidualIssueDto {
            frequency_hz: issue.frequency_hz,
            residual_db: issue.residual_db,
            magnitude_db: issue.magnitude_db,
            region_min_hz: issue.region_min_hz,
            region_max_hz: issue.region_max_hz,
            region_width_oct: issue.region_width_oct,
            reason: issue.reason.as_str().to_owned(),
        })
        .collect();
    let metrics = AutoEqMetricsSummaryDto {
        baseline_weighted_rms_error_db: proposal.metrics.baseline.weighted_rms_error_db,
        proposed_weighted_rms_error_db: proposal.metrics.proposed.weighted_rms_error_db,
        weighted_rms_improvement_db: proposal.metrics.weighted_rms_improvement_db,
        baseline_max_abs_error_db: proposal.metrics.baseline.max_abs_error_db,
        proposed_max_abs_error_db: proposal.metrics.proposed.max_abs_error_db,
        max_abs_improvement_db: proposal.metrics.max_abs_improvement_db,
        baseline_min_residual_db: proposal.metrics.baseline.min_residual_db,
        baseline_max_residual_db: proposal.metrics.baseline.max_residual_db,
        proposed_min_residual_db: proposal.metrics.proposed.min_residual_db,
        proposed_max_residual_db: proposal.metrics.proposed.max_residual_db,
        total_positive_gain_db: proposal.metrics.proposed.total_positive_gain_db,
        predicted_max_boost_db: proposal.metrics.proposed.predicted_max_boost_db,
    };
    AutoEqSummaryDto {
        channel_label: proposal.channel_label.clone(),
        sample_rate_hz: proposal.sample_rate_hz,
        target_source: proposal.target_used.source.as_str().to_owned(),
        target_label: proposal.target_used.label.clone(),
        target_overrides_global: proposal.target_used.overrides_global_target,
        filter_count: proposal.filter_count,
        bands,
        status: proposal.status.as_str().to_owned(),
        stop_reason: proposal.stop_reason.as_str().to_owned(),
        metrics,
        residual_issues,
        uncertainty_confidence: proposal.uncertainty.confidence.as_str().to_owned(),
        calibrated_spl: proposal.effective_measurement.calibrated_spl,
        uncalibrated_relative: proposal.effective_measurement.uncalibrated_relative,
        warnings: proposal
            .warnings
            .iter()
            .map(|warning| warning.as_str().to_owned())
            .collect(),
        flags: auto_eq_flags_summary(&proposal.flags),
    }
}

fn auto_eq_proposal_response(proposal: &AutoEqProposal) -> Result<AutoEqResponse, StudioError> {
    let proposal_json = proposal_to_json(proposal);
    let export_csv = proposal_bands_to_csv(proposal);
    let diagnostics_csv = proposal_diagnostics_to_csv(proposal);
    check_export_size("proposalJson", &proposal_json)?;
    check_export_size("exportCsv", &export_csv)?;
    check_export_size("diagnosticsCsv", &diagnostics_csv)?;
    let summary = auto_eq_summary(proposal);
    let warnings = summary.warnings.clone();
    Ok(AutoEqResponse {
        ok: true,
        simulated: true,
        offline_analysis: true,
        transport: "offline-analysis".to_owned(),
        status: "proposal".to_owned(),
        proposal_only: proposal.flags.proposal_only,
        auto_apply: proposal.flags.auto_apply,
        requires_user_review: proposal.flags.requires_user_review,
        hardware_gate_required: proposal.flags.hardware_gate_required,
        writes_attempted: 0,
        a1_frames: 0,
        a2_frames: 0,
        hardware_access: false,
        network_access: false,
        hardware_validated: proposal.flags.hardware_validated,
        proposal_json: Some(proposal_json),
        refusal_json: None,
        export_csv: Some(export_csv),
        diagnostics_csv: Some(diagnostics_csv),
        refusal_reasons: Vec::new(),
        refusal: None,
        summary: Some(summary),
        warnings,
        limitations: proposal_limitations(AUTO_EQ_POLICY_NOTE),
    })
}

fn auto_eq_refusal_response(refusal: &AutoEqRefusal) -> Result<AutoEqResponse, StudioError> {
    let refusal_json = refusal_to_json(refusal);
    check_export_size("refusalJson", &refusal_json)?;
    let reasons: Vec<String> = refusal.reasons.iter().map(ToString::to_string).collect();
    let refusal_summary = refusal_summary(
        &reasons,
        refusal.proposal_created,
        refusal.hardware_write_attempted,
        refusal.auto_apply,
        refusal.policy_note(),
    );
    Ok(AutoEqResponse {
        ok: true,
        simulated: true,
        offline_analysis: true,
        transport: "offline-analysis".to_owned(),
        status: "refused".to_owned(),
        proposal_only: true,
        auto_apply: refusal.auto_apply,
        requires_user_review: true,
        hardware_gate_required: true,
        writes_attempted: 0,
        a1_frames: 0,
        a2_frames: 0,
        hardware_access: false,
        network_access: false,
        hardware_validated: false,
        proposal_json: None,
        refusal_json: Some(refusal_json),
        export_csv: None,
        diagnostics_csv: None,
        refusal_reasons: reasons,
        refusal: Some(refusal_summary),
        summary: None,
        warnings: Vec::new(),
        limitations: proposal_limitations(AUTO_EQ_POLICY_NOTE),
    })
}

fn build_auto_eq_refusal(reasons: Vec<RefusalReason>) -> AutoEqRefusal {
    AutoEqRefusal {
        reasons,
        proposal_created: false,
        hardware_write_attempted: false,
        auto_apply: false,
    }
}

impl StudioService {
    /// Produce a deterministic offline Auto EQ proposal or refusal.
    ///
    /// # Errors
    ///
    /// Returns structured path-free errors for invalid ids, unknown ids,
    /// incompatible (WAV) measurements, request bounds or oversized exports.
    pub fn auto_eq_propose(&self, request: AutoEqRequest) -> Result<AutoEqResponse, StudioError> {
        if request.measurement_flags.calibrated_spl
            || request.measurement_flags.calibration_validated
        {
            return Err(StudioError::calibration_validation_unsupported());
        }
        let channel_label = sanitize_plain_text(&request.channel_label, MAX_CHANNEL_LABEL_CHARS);
        if channel_label.is_empty() {
            return Err(StudioError::invalid_analysis_request(
                "empty_channel_label",
                "channelLabel must be non-empty plain text.",
            ));
        }
        if request.measurement_ids.is_empty() {
            return Err(StudioError::invalid_analysis_request(
                "empty_measurement_ids",
                "measurementIds must contain at least one imported CSV response measurement.",
            ));
        }
        if request.measurement_ids.len() > MAX_MEASUREMENT_COUNT {
            return Err(StudioError::invalid_analysis_request(
                "too_many_measurements",
                "measurementIds exceeds the bounded measurement count.",
            ));
        }
        if request.grid_hz.len() > MAX_ANALYSIS_GRID_POINTS {
            return Err(StudioError::invalid_analysis_request(
                "grid_too_large",
                "gridHz exceeds the bounded analysis grid point cap.",
            ));
        }
        if let Some(weights) = &request.weights
            && weights.len() > MAX_ANALYSIS_GRID_POINTS
        {
            return Err(StudioError::invalid_analysis_request(
                "weights_too_large",
                "weights exceeds the bounded analysis grid point cap.",
            ));
        }

        let stored = {
            let store = self.measurement_store();
            let mut fetched = Vec::with_capacity(request.measurement_ids.len());
            for id in &request.measurement_ids {
                let entry = store.get_cloned(id)?;
                if entry.kind() != crate::measurements::MeasurementKindDto::CsvResponse {
                    return Err(StudioError::incompatible_measurement(
                        "wrong_measurement_kind",
                        format!(
                            "Auto EQ accepts only imported CSV response measurements; measurement '{id}' is a WAV recording."
                        ),
                    ));
                }
                fetched.push(entry);
            }
            fetched
        };

        let mut positions = Vec::with_capacity(stored.len());
        let mut any_linear = false;
        let mut total_points: usize = 0;
        let mut pre_reasons: Vec<RefusalReason> = Vec::new();
        let mut declared_rates: Vec<f64> = Vec::new();
        for entry in &stored {
            let StoredMeasurementData::CsvResponse { measurement } = &entry.data else {
                return Err(StudioError::incompatible_measurement(
                    "wrong_measurement_kind",
                    "Auto EQ accepts only imported CSV response measurements.",
                ));
            };
            total_points = total_points.saturating_add(measurement.frequencies_hz.len());
            if measurement.magnitude_unit == MagnitudeUnit::Db {
                match MeasurementPosition::from_measurement_db(measurement) {
                    Ok(position) => positions.push(position),
                    Err(reason) => pre_reasons.push(reason),
                }
            } else {
                any_linear = true;
                positions.push(MeasurementPosition {
                    frequencies_hz: measurement.frequencies_hz.clone(),
                    magnitude_db: measurement.magnitude.clone(),
                    uncertainty_db: None,
                });
            }
            if let Some(rate) = measurement.metadata.sample_rate_hz {
                let tolerance = 1.0e-9 * rate.abs().max(1.0);
                if !declared_rates
                    .iter()
                    .any(|existing| (*existing - rate).abs() <= tolerance)
                {
                    declared_rates.push(rate);
                }
            }
        }
        if total_points > MAX_AUTO_EQ_TOTAL_MEASUREMENT_POINTS {
            return Err(StudioError::invalid_analysis_request(
                "too_many_measurement_points",
                "Total measurement points across positions exceed the bounded cap.",
            ));
        }
        if !pre_reasons.is_empty() {
            let refusal = build_auto_eq_refusal(pre_reasons);
            return auto_eq_refusal_response(&refusal);
        }
        let sample_rate_hz = request.sample_rate_hz;
        if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
            let tolerance = 1.0e-9 * sample_rate_hz.abs().max(1.0);
            let mismatches: Vec<RefusalReason> = declared_rates
                .iter()
                .filter(|rate| ((**rate) - sample_rate_hz).abs() > tolerance)
                .map(|rate| RefusalReason::IncompatibleSampleRate {
                    input_hz: sample_rate_hz,
                    declared_hz: *rate,
                })
                .collect();
            if !mismatches.is_empty() {
                let refusal = build_auto_eq_refusal(mismatches);
                return auto_eq_refusal_response(&refusal);
            }
        }
        let target = build_auto_eq_target(&request.target)?;
        let mut constraints = AutoEqConstraints::default();
        request.constraints.apply(&mut constraints);
        request
            .regularization
            .apply(&mut constraints.regularization);
        // Studio never trusts or forwards caller calibration assertions: all
        // proposals are constructed uncalibrated/relative-only even if the
        // request omitted or sent false flags.
        let flags = MeasurementFlags {
            calibrated_spl: false,
            calibration_validated: false,
            phone_mic: request.measurement_flags.phone_mic,
            units: if any_linear {
                MeasurementUnits::LinearMagnitude
            } else {
                MeasurementUnits::Decibels
            },
            clipping_detected: request.measurement_flags.clipping_detected,
            low_snr_or_noise_floor_failure: request
                .measurement_flags
                .low_snr_or_noise_floor_failure,
            sample_rate_hz: declared_rates.first().copied(),
        };
        let input = AutoEqInput {
            channel_label: Some(channel_label),
            sample_rate_hz,
            measurement: MeasurementInput {
                positions,
                flags,
                averaging: PositionAveraging::from(request.position_averaging),
            },
            target,
            grid_hz: request.grid_hz,
            constraints,
            weights: request.weights,
        };
        match optimize_auto_eq(&input) {
            AutoEqResult::Proposal(proposal) => auto_eq_proposal_response(&proposal),
            AutoEqResult::Refused(refusal) => auto_eq_refusal_response(&refusal),
        }
    }
}

// ---------------------------------------------------------------------------
// Manual TA mapping/builders
// ---------------------------------------------------------------------------

fn manual_channel_summary(row: &zac009_analysis::ManualChannelDelay) -> ManualChannelSummaryDto {
    ManualChannelSummaryDto {
        channel: row.channel.clone(),
        is_reference: row.is_reference,
        input_distance_value: row.input_distance_value,
        input_distance_unit: row.input_distance_unit.as_str().to_owned(),
        distance_m: row.distance_m,
        proposed_electronic_delay_ms: row.proposed_electronic_delay_ms,
        acoustic_arrival_offset_vs_reference_ms: row.acoustic_arrival_offset_vs_reference_ms,
        proposed_electronic_delay_seconds: row.proposed_electronic_delay_seconds,
        delay_cm: row.delay_cm,
        delay_inches: row.delay_inches,
        display_unit: row.display_unit.as_str().to_owned(),
        display_value: row.display_value,
        display_text: row.display_text.clone(),
        crossover_group_delay_included: row.crossover_group_delay_included,
        selected_raw: raw_mapping_summary(&row.selected_raw),
        core_48k_raw: raw_mapping_summary(&row.core_48k_raw),
        dcp680_raw: raw_mapping_summary(&row.dcp680_raw),
        apply_policy_valid: row.apply_policy_valid,
        issues: row.selected_raw.issue_messages(),
    }
}

fn manual_summary(proposal: &ManualTimeAlignmentProposal) -> ManualTaSummaryDto {
    ManualTaSummaryDto {
        proposal_version: proposal.proposal_version.to_owned(),
        speed_of_sound_mps: proposal.speed_of_sound_mps,
        temperature_c: proposal.temperature_c,
        distance_unit: proposal.distance_unit.as_str().to_owned(),
        display_unit: proposal.display_unit.as_str().to_owned(),
        rounding: RoundingDto {
            ms_decimals: proposal.rounding.ms_decimals,
            distance_decimals: proposal.rounding.distance_decimals,
        },
        reference_mode: proposal.reference_mode.as_str().to_owned(),
        reference_channel: proposal.reference_channel.clone(),
        reference_distance_m: proposal.reference_distance_m,
        encoding_model: proposal.encoding_model.as_str().to_owned(),
        all_channels_apply_policy_valid: proposal.all_channels_apply_policy_valid,
        channels: proposal
            .channels
            .iter()
            .map(manual_channel_summary)
            .collect(),
        warnings: proposal
            .warnings
            .iter()
            .map(|warning| warning.as_str().to_owned())
            .collect(),
        flags: ta_flags_summary(&proposal.flags),
    }
}

fn manual_proposal_response(
    proposal: &ManualTimeAlignmentProposal,
) -> Result<ManualTaResponse, StudioError> {
    let proposal_json = manual_proposal_to_json(proposal);
    let export_csv = manual_proposal_to_csv(proposal);
    check_export_size("proposalJson", &proposal_json)?;
    check_export_size("exportCsv", &export_csv)?;
    let summary = manual_summary(proposal);
    let warnings = summary.warnings.clone();
    Ok(ManualTaResponse {
        ok: true,
        simulated: true,
        offline_analysis: true,
        transport: "offline-analysis".to_owned(),
        status: "proposal".to_owned(),
        proposal_only: proposal.flags.proposal_only,
        auto_apply: proposal.flags.auto_apply,
        requires_user_review: proposal.flags.requires_user_review,
        hardware_gate_required: proposal.flags.hardware_gate_required,
        writes_attempted: 0,
        a1_frames: 0,
        a2_frames: 0,
        hardware_access: false,
        network_access: false,
        hardware_validated: proposal.flags.hardware_validated,
        proposal_json: Some(proposal_json),
        refusal_json: None,
        export_csv: Some(export_csv),
        refusal_reasons: Vec::new(),
        refusal: None,
        summary: Some(summary),
        warnings,
        limitations: proposal_limitations(MANUAL_TA_POLICY_NOTE),
    })
}

fn manual_refusal_response(refusal: &ManualTaRefusal) -> Result<ManualTaResponse, StudioError> {
    let refusal_json = manual_refusal_to_json(refusal);
    let export_csv = manual_refusal_to_csv(refusal);
    check_export_size("refusalJson", &refusal_json)?;
    check_export_size("exportCsv", &export_csv)?;
    let reasons: Vec<String> = refusal.reasons.iter().map(ToString::to_string).collect();
    let refusal_summary = refusal_summary(
        &reasons,
        refusal.proposal_created,
        refusal.hardware_write_attempted,
        refusal.auto_apply,
        refusal.policy_note(),
    );
    Ok(ManualTaResponse {
        ok: true,
        simulated: true,
        offline_analysis: true,
        transport: "offline-analysis".to_owned(),
        status: "refused".to_owned(),
        proposal_only: true,
        auto_apply: refusal.auto_apply,
        requires_user_review: true,
        hardware_gate_required: true,
        writes_attempted: 0,
        a1_frames: 0,
        a2_frames: 0,
        hardware_access: false,
        network_access: false,
        hardware_validated: false,
        proposal_json: None,
        refusal_json: Some(refusal_json),
        export_csv: Some(export_csv),
        refusal_reasons: reasons,
        refusal: Some(refusal_summary),
        summary: None,
        warnings: Vec::new(),
        limitations: proposal_limitations(MANUAL_TA_POLICY_NOTE),
    })
}

impl StudioService {
    /// Run the offline manual distance-based time alignment calculator.
    ///
    /// # Errors
    ///
    /// Returns structured path-free errors for request bounds; library input
    /// validation issues are returned as a deterministic refusal outcome.
    pub fn auto_ta_manual(
        &self,
        request: ManualTaRequest,
    ) -> Result<ManualTaResponse, StudioError> {
        if request.channels.len() > MAX_MANUAL_TA_CHANNELS {
            return Err(StudioError::invalid_analysis_request(
                "too_many_channels",
                "channels exceeds the bounded manual TA channel cap.",
            ));
        }
        let mut reasons: Vec<ManualTaRefusalReason> = Vec::new();
        let distance_unit = match parse_distance_unit(&request.distance_unit) {
            Ok(unit) => Some(unit),
            Err(reason) => {
                reasons.push(reason);
                None
            }
        };
        let display_unit = match request.display_unit.as_deref() {
            Some(label) => match parse_display_unit(label) {
                Ok(unit) => unit,
                Err(reason) => {
                    reasons.push(reason);
                    zac009_analysis::DelayDisplayUnit::Milliseconds
                }
            },
            None => zac009_analysis::DelayDisplayUnit::Milliseconds,
        };
        let encoding_model = match request.encoding_model.as_deref() {
            Some(label) => match parse_encoding_model(label) {
                Ok(model) => model,
                Err(reason) => {
                    reasons.push(reason);
                    TimeEncodingModel::Core48k
                }
            },
            None => TimeEncodingModel::Core48k,
        };
        if !reasons.is_empty() || distance_unit.is_none() {
            let refusal = ManualTaRefusal {
                reasons,
                proposal_created: false,
                hardware_write_attempted: false,
                auto_apply: false,
            };
            return manual_refusal_response(&refusal);
        }
        let Some(distance_unit) = distance_unit else {
            let refusal = ManualTaRefusal {
                reasons: vec![ManualTaRefusalReason::UnsupportedDistanceUnit {
                    unit: request.distance_unit,
                }],
                proposal_created: false,
                hardware_write_attempted: false,
                auto_apply: false,
            };
            return manual_refusal_response(&refusal);
        };
        let channels = request
            .channels
            .iter()
            .map(|channel| ManualChannelDistance {
                channel: sanitize_plain_text(&channel.channel, MAX_CHANNEL_LABEL_CHARS),
                distance: channel.distance,
            })
            .collect();
        let reference = match request.reference.as_deref() {
            None => ManualReference::AutoFarthest,
            Some(value) => {
                let cleaned = sanitize_plain_text(value, MAX_CHANNEL_LABEL_CHARS);
                if cleaned.eq_ignore_ascii_case("auto_farthest") {
                    ManualReference::AutoFarthest
                } else {
                    ManualReference::Channel(cleaned)
                }
            }
        };
        let rounding = match request.rounding {
            Some(rounding) => {
                let defaults = DisplayRounding::default();
                DisplayRounding {
                    ms_decimals: rounding.ms_decimals.unwrap_or(defaults.ms_decimals),
                    distance_decimals: rounding
                        .distance_decimals
                        .unwrap_or(defaults.distance_decimals),
                }
            }
            None => DisplayRounding::default(),
        };
        let input = ManualTimeAlignmentInput {
            channels,
            distance_unit,
            display_unit,
            temperature_c: request.temperature_c.unwrap_or(20.0),
            reference,
            encoding_model,
            rounding,
        };
        match calculate_manual_time_alignment(&input) {
            ManualTaResult::Proposal(proposal) => manual_proposal_response(&proposal),
            ManualTaResult::Refused(refusal) => manual_refusal_response(&refusal),
        }
    }
}

// ---------------------------------------------------------------------------
// Acoustic TA mapping/builders
// ---------------------------------------------------------------------------

fn acoustic_channel_summary(
    row: &zac009_analysis::AutoTaChannelProposal,
) -> AutoTaChannelSummaryDto {
    let confidence = row
        .confidence
        .as_ref()
        .map(|confidence| AutoTaConfidenceSummaryDto {
            repeat_count: confidence.repeat_count,
            mean_delay_ms: confidence.mean_delay_ms,
            min_repeat_delay_ms: confidence.min_repeat_delay_ms,
            max_repeat_delay_ms: confidence.max_repeat_delay_ms,
            repeat_spread_ms: confidence.repeat_spread_ms,
            repeat_std_dev_ms: confidence.repeat_std_dev_ms,
            min_peak_correlation_abs: confidence.min_peak_correlation_abs,
            max_peak_correlation_abs: confidence.max_peak_correlation_abs,
            mean_peak_correlation_abs: confidence.mean_peak_correlation_abs,
            worst_peak_to_sidelobe_ratio_db: finite_option(
                confidence.worst_peak_to_sidelobe_ratio_db,
            ),
            mean_peak_to_sidelobe_ratio_db: finite_option(
                confidence.mean_peak_to_sidelobe_ratio_db,
            ),
            min_reference_effective_snr_db: finite_option(
                confidence.min_reference_effective_snr_db,
            ),
            min_channel_effective_snr_db: finite_option(confidence.min_channel_effective_snr_db),
            quality_label: confidence.quality_label.to_owned(),
            repeat_delays_ms: confidence
                .repeats
                .iter()
                .map(|repeat| repeat.delay_ms)
                .collect(),
        });
    let ambiguity = row
        .ambiguity_diagnostics
        .as_ref()
        .map(|ambiguity| AutoTaAmbiguitySummaryDto {
            min_peak_correlation_abs: ambiguity.min_peak_correlation_abs,
            min_required_peak_correlation: ambiguity.min_required_peak_correlation,
            worst_peak_to_sidelobe_ratio_db: finite_option(
                ambiguity.worst_peak_to_sidelobe_ratio_db,
            ),
            min_required_peak_to_sidelobe_ratio_db: ambiguity
                .min_required_peak_to_sidelobe_ratio_db,
            conclusive: ambiguity.conclusive,
        });
    AutoTaChannelSummaryDto {
        channel: row.channel.clone(),
        is_reference: row.is_reference,
        repeat_count: row.repeat_count,
        estimated_relative_delay_ms: row.estimated_relative_delay_ms,
        proposed_electronic_delay_ms: row.proposed_electronic_delay_ms,
        acoustic_arrival_offset_vs_reference_ms: row.acoustic_arrival_offset_vs_reference_ms,
        equivalent_distance_m: finite_option(row.equivalent_distance_m),
        crossover_group_delay_separated: row.crossover_group_delay_separated,
        apply_policy_valid: row.apply_policy_valid,
        selected_raw: raw_mapping_summary(&row.selected_raw),
        core_48k_raw: raw_mapping_summary(&row.core_48k_raw),
        dcp680_raw: raw_mapping_summary(&row.dcp680_raw),
        issues: row.selected_raw.issue_messages(),
        confidence,
        ambiguity,
        drift: AutoTaDriftSummaryDto {
            sequential_capture: row.drift_diagnostics.sequential_capture,
            sequential_drift_bound_ms: finite_option(
                row.drift_diagnostics.sequential_drift_bound_ms,
            ),
            measured_repeat_spread_ms: row.drift_diagnostics.measured_repeat_spread_ms,
            max_repeat_spread_ms: row.drift_diagnostics.max_repeat_spread_ms,
            drift_within_bound: row.drift_diagnostics.drift_within_bound,
        },
    }
}

fn acoustic_summary(
    proposal: &AutoTaProposal,
    reference_measurement_id: &str,
) -> AutoTaAcousticSummaryDto {
    AutoTaAcousticSummaryDto {
        proposal_version: proposal.proposal_version.to_owned(),
        sample_rate_hz: proposal.sample_rate_hz,
        reference_channel: proposal.reference_channel.clone(),
        reference_measurement_id: reference_measurement_id.to_owned(),
        calibration: AutoTaCalibrationSummaryDto {
            calibration_mode: proposal.calibration.calibration_mode.as_str().to_owned(),
            loopback_calibrated: proposal.calibration.loopback_calibrated,
            loopback_latency_ms: finite_option(proposal.calibration.loopback_latency_ms),
            reference_validated: proposal.calibration.reference_validated,
            common_clock_session: proposal.calibration.common_clock_session,
            sequential_capture: proposal.calibration.sequential_capture,
            sequential_drift_bound_ms: finite_option(
                proposal.calibration.sequential_drift_bound_ms,
            ),
            latency_uncertainty_ms: proposal.calibration.latency_uncertainty_ms,
            max_latency_uncertainty_ms: proposal.calibration.max_latency_uncertainty_ms,
            bluetooth_path: proposal.calibration.bluetooth_path,
            common_path_latency_cancels_in_relative_difference: proposal
                .calibration
                .common_path_latency_cancels_in_relative_difference,
            absolute_latency_claimed: proposal.calibration.absolute_latency_claimed,
        },
        encoding_model: proposal.encoding_model.as_str().to_owned(),
        all_channels_apply_policy_valid: proposal.all_channels_apply_policy_valid,
        channels: proposal
            .channels
            .iter()
            .map(acoustic_channel_summary)
            .collect(),
        warnings: proposal
            .warnings
            .iter()
            .map(|warning| warning.as_str().to_owned())
            .collect(),
        flags: ta_flags_summary(&proposal.flags),
    }
}

fn acoustic_proposal_response(
    proposal: &AutoTaProposal,
    reference_measurement_id: &str,
) -> Result<AutoTaAcousticResponse, StudioError> {
    let proposal_json = auto_ta_proposal_to_json(proposal);
    let export_csv = auto_ta_proposal_to_csv(proposal);
    let repeat_diagnostics_csv = auto_ta_repeat_diagnostics_to_csv(proposal);
    check_export_size("proposalJson", &proposal_json)?;
    check_export_size("exportCsv", &export_csv)?;
    check_export_size("repeatDiagnosticsCsv", &repeat_diagnostics_csv)?;
    let summary = acoustic_summary(proposal, reference_measurement_id);
    let warnings = summary.warnings.clone();
    Ok(AutoTaAcousticResponse {
        ok: true,
        simulated: true,
        offline_analysis: true,
        transport: "offline-analysis".to_owned(),
        status: "proposal".to_owned(),
        proposal_only: proposal.flags.proposal_only,
        auto_apply: proposal.flags.auto_apply,
        requires_user_review: proposal.flags.requires_user_review,
        hardware_gate_required: proposal.flags.hardware_gate_required,
        writes_attempted: 0,
        a1_frames: 0,
        a2_frames: 0,
        hardware_access: false,
        network_access: false,
        hardware_validated: proposal.flags.hardware_validated,
        proposal_json: Some(proposal_json),
        refusal_json: None,
        export_csv: Some(export_csv),
        repeat_diagnostics_csv: Some(repeat_diagnostics_csv),
        refusal_reasons: Vec::new(),
        refusal: None,
        summary: Some(summary),
        warnings,
        limitations: proposal_limitations(AUTO_TA_POLICY_NOTE),
    })
}

fn acoustic_refusal_response(
    refusal: &AutoTaRefusal,
) -> Result<AutoTaAcousticResponse, StudioError> {
    let refusal_json = auto_ta_refusal_to_json(refusal);
    let export_csv = auto_ta_refusal_to_csv(refusal);
    check_export_size("refusalJson", &refusal_json)?;
    check_export_size("exportCsv", &export_csv)?;
    let reasons: Vec<String> = refusal.reasons.iter().map(ToString::to_string).collect();
    let refusal_summary = refusal_summary(
        &reasons,
        refusal.proposal_created,
        refusal.hardware_write_attempted,
        refusal.auto_apply,
        refusal.policy_note(),
    );
    Ok(AutoTaAcousticResponse {
        ok: true,
        simulated: true,
        offline_analysis: true,
        transport: "offline-analysis".to_owned(),
        status: "refused".to_owned(),
        proposal_only: true,
        auto_apply: refusal.auto_apply,
        requires_user_review: true,
        hardware_gate_required: true,
        writes_attempted: 0,
        a1_frames: 0,
        a2_frames: 0,
        hardware_access: false,
        network_access: false,
        hardware_validated: false,
        proposal_json: None,
        refusal_json: Some(refusal_json),
        export_csv: Some(export_csv),
        repeat_diagnostics_csv: None,
        refusal_reasons: reasons,
        refusal: Some(refusal_summary),
        summary: None,
        warnings: Vec::new(),
        limitations: proposal_limitations(AUTO_TA_POLICY_NOTE),
    })
}

fn acoustic_config(
    request: Option<&AutoTaConfigRequest>,
) -> Result<AutoTaConfig, AutoTaRefusalReason> {
    let mut config = AutoTaConfig::default();
    let Some(request) = request else {
        return Ok(config);
    };
    if let Some(value) = request.min_rms {
        config.min_rms = value;
    }
    if let Some(value) = request.min_snr_db {
        config.min_snr_db = value;
    }
    if let Some(value) = request.min_peak_correlation {
        config.min_peak_correlation = value;
    }
    if let Some(value) = request.min_peak_to_sidelobe_ratio_db {
        config.min_peak_to_sidelobe_ratio_db = value;
    }
    if let Some(value) = request.peak_exclusion_radius_samples {
        config.peak_exclusion_radius_samples = value;
    }
    if let Some(value) = request.min_samples_per_trace {
        config.min_samples_per_trace = value;
    }
    if let Some(value) = request.max_samples_per_trace {
        config.max_samples_per_trace = value;
    }
    if let Some(value) = request.max_channels {
        config.max_channels = value;
    }
    if let Some(value) = request.max_repeats {
        config.max_repeats = value;
    }
    if let Some(value) = request.max_repeat_spread_ms {
        config.max_repeat_spread_ms = value;
    }
    if let Some(value) = request.max_sequential_drift_ms {
        config.max_sequential_drift_ms = value;
    }
    if let Some(value) = request.max_latency_uncertainty_ms {
        config.max_latency_uncertainty_ms = value;
    }
    if let Some(value) = request.max_lag_samples {
        config.max_lag_samples = Some(value);
    }
    if let Some(value) = request.interpolation_half_width_samples {
        config.interpolation_half_width_samples = value;
    }
    if let Some(label) = request.encoding_model.as_deref() {
        config.encoding_model =
            parse_encoding_model(label).map_err(|_| AutoTaRefusalReason::InvalidConfig {
                field: "encoding_model",
                detail: "must be core48k or dcp680",
            })?;
    }
    if let Some(value) = request.distance_speed_of_sound_mps {
        config.distance_speed_of_sound_mps = Some(value);
    }
    Ok(config)
}

fn acoustic_repeat_for(
    measurement_id: &str,
    stored: &StoredMeasurement,
    declared_snr_db: Option<f64>,
) -> Result<AcousticRepeat, StudioError> {
    let StoredMeasurementData::Wav {
        recording_kind,
        file,
    } = &stored.data
    else {
        return Err(StudioError::incompatible_measurement(
            "wrong_measurement_kind",
            format!(
                "Acoustic Auto TA requires imported WAV measurements; measurement '{measurement_id}' is a CSV response measurement."
            ),
        ));
    };
    let sample_rate_hz = f64::from(file.sample_rate_hz);
    let signal = match recording_kind {
        RecordingKind::ImpulseResponse => {
            if file.channels != 1 {
                return Err(StudioError::incompatible_measurement(
                    "unsupported_wav_channel_layout",
                    format!(
                        "Impulse-response measurement '{measurement_id}' must be mono; found {} channels.",
                        file.channels
                    ),
                ));
            }
            let samples = file.channel(0).ok_or_else(|| {
                StudioError::incompatible_measurement(
                    "unsupported_wav_channel_layout",
                    format!("Impulse-response measurement '{measurement_id}' has no channel 0."),
                )
            })?;
            AcousticSignal::ImpulseResponse(samples)
        }
        RecordingKind::MeasurementBlock => {
            if file.channels != 2 {
                return Err(StudioError::incompatible_measurement(
                    "unsupported_wav_channel_layout",
                    format!(
                        "Measurement-block recording '{measurement_id}' must be stereo (channel 0 test input, channel 1 measured output); found {} channels.",
                        file.channels
                    ),
                ));
            }
            let test_input = file.channel(0).ok_or_else(|| {
                StudioError::incompatible_measurement(
                    "unsupported_wav_channel_layout",
                    format!(
                        "Measurement-block recording '{measurement_id}' has no test-input channel."
                    ),
                )
            })?;
            let measured_output = file.channel(1).ok_or_else(|| {
                StudioError::incompatible_measurement(
                    "unsupported_wav_channel_layout",
                    format!("Measurement-block recording '{measurement_id}' has no measured-output channel."),
                )
            })?;
            AcousticSignal::MeasurementBlock {
                test_input,
                measured_output,
            }
        }
    };
    Ok(AcousticRepeat {
        sample_rate_hz,
        signal,
        declared_snr_db,
    })
}

impl StudioService {
    /// Run the gated offline acoustic Auto TA estimator over imported WAVs.
    ///
    /// # Errors
    ///
    /// Returns structured path-free errors for invalid/unknown ids,
    /// incompatible measurement kinds/layouts, request bounds or oversized
    /// exports; calibration/algorithm gates return deterministic refusals.
    pub fn auto_ta_acoustic(
        &self,
        request: AutoTaAcousticRequest,
    ) -> Result<AutoTaAcousticResponse, StudioError> {
        if request.channels.len() > MAX_AUTO_TA_CHANNELS {
            return Err(StudioError::invalid_analysis_request(
                "too_many_channels",
                "channels exceeds the bounded acoustic TA channel cap.",
            ));
        }
        let mut total_repeats: usize = 0;
        for channel in &request.channels {
            if channel.measurement_ids.len() > MAX_AUTO_TA_REPEATS_PER_CHANNEL {
                return Err(StudioError::invalid_analysis_request(
                    "too_many_repeats",
                    "A channel's measurementIds exceeds the bounded repeat cap.",
                ));
            }
            total_repeats = total_repeats.saturating_add(channel.measurement_ids.len());
        }
        if total_repeats > MAX_AUTO_TA_TOTAL_REPEATS {
            return Err(StudioError::invalid_analysis_request(
                "too_many_repeats",
                "Total referenced repeats exceed the bounded cap.",
            ));
        }
        MeasurementStore::validate_id(&request.reference_measurement_id)?;

        let (reference_stored, stored_by_id) = {
            let store = self.measurement_store();
            let reference_stored = store.get_cloned(&request.reference_measurement_id)?;
            let mut seen: Vec<String> = Vec::new();
            let mut map = BTreeMap::new();
            for channel in &request.channels {
                for id in &channel.measurement_ids {
                    MeasurementStore::validate_id(id)?;
                    if seen.iter().any(|existing| existing == id) {
                        return Err(StudioError::invalid_analysis_request(
                            "duplicate_measurement_id",
                            "A measurement id may appear only once across acoustic TA repeats.",
                        ));
                    }
                    seen.push(id.clone());
                    let entry = store.get_cloned(id)?;
                    map.insert(id.clone(), entry);
                }
            }
            (reference_stored, map)
        };
        let mut reference_channel_label: Option<String> = None;
        for channel in &request.channels {
            if channel
                .measurement_ids
                .iter()
                .any(|id| id == &request.reference_measurement_id)
            {
                reference_channel_label =
                    Some(sanitize_plain_text(&channel.label, MAX_CHANNEL_LABEL_CHARS));
                break;
            }
        }
        let Some(reference_channel) = reference_channel_label else {
            return Err(StudioError::incompatible_measurement(
                "reference_measurement_not_in_channels",
                "referenceMeasurementId must belong to one of the supplied channels.",
            ));
        };
        if !matches!(reference_stored.data, StoredMeasurementData::Wav { .. }) {
            return Err(StudioError::incompatible_measurement(
                "wrong_measurement_kind",
                "Acoustic Auto TA referenceMeasurementId must reference an imported WAV measurement.",
            ));
        }
        let reference_sample_rate_hz = match &reference_stored.data {
            StoredMeasurementData::Wav { file, .. } => f64::from(file.sample_rate_hz),
            StoredMeasurementData::CsvResponse { .. } => {
                return Err(StudioError::incompatible_measurement(
                    "wrong_measurement_kind",
                    "Acoustic Auto TA referenceMeasurementId must reference an imported WAV measurement.",
                ));
            }
        };
        let mut channels = Vec::with_capacity(request.channels.len());
        for channel in &request.channels {
            let mut repeats = Vec::with_capacity(channel.measurement_ids.len());
            for id in &channel.measurement_ids {
                let Some(stored) = stored_by_id.get(id) else {
                    return Err(StudioError::measurement_not_found());
                };
                repeats.push(acoustic_repeat_for(id, stored, channel.declared_snr_db)?);
            }
            channels.push(AcousticChannelInput {
                channel: sanitize_plain_text(&channel.label, MAX_CHANNEL_LABEL_CHARS),
                repeats,
            });
        }
        let config = match acoustic_config(request.config.as_ref()) {
            Ok(config) => config,
            Err(reason) => {
                let refusal = AutoTaRefusal {
                    reasons: vec![reason],
                    proposal_created: false,
                    hardware_write_attempted: false,
                    auto_apply: false,
                };
                return acoustic_refusal_response(&refusal);
            }
        };
        let input = AutoTaInput {
            sample_rate_hz: reference_sample_rate_hz,
            reference_channel,
            channels,
            calibration: AcousticCalibration {
                loopback_calibrated: request.calibration.loopback_calibrated,
                loopback_latency_ms: request.calibration.loopback_latency_ms,
                reference_validated: request.calibration.reference_validated,
                common_clock_session: request.calibration.common_clock_session,
                sequential_capture: request.calibration.sequential_capture,
                sequential_drift_bound_ms: request.calibration.sequential_drift_bound_ms,
                latency_uncertainty_ms: request.calibration.latency_uncertainty_ms,
                bluetooth_path: request.calibration.bluetooth_path,
            },
            validation: AcousticValidationFlags {
                clipping_detected: request.validation.clipping_detected,
                low_snr_or_noise_floor_failure: request.validation.low_snr_or_noise_floor_failure,
                reference_unreliable: request.validation.reference_unreliable,
                sample_rate_mismatch_flagged: request.validation.sample_rate_mismatch_flagged,
            },
            config,
        };
        match estimate_auto_time_alignment(&input) {
            AutoTaResult::Proposal(proposal) => {
                acoustic_proposal_response(&proposal, &request.reference_measurement_id)
            }
            AutoTaResult::Refused(refusal) => acoustic_refusal_response(&refusal),
        }
    }
}

/// Request/response JSON shape constants kept available for docs/tests.
#[must_use]
pub fn analysis_limit_summary() -> serde_json::Value {
    json!({
        "maxAnalysisGridPoints": MAX_ANALYSIS_GRID_POINTS,
        "maxTargetControlPoints": MAX_TARGET_CONTROL_POINTS,
        "maxAutoEqTotalMeasurementPoints": MAX_AUTO_EQ_TOTAL_MEASUREMENT_POINTS,
        "maxManualTaChannels": MAX_MANUAL_TA_CHANNELS,
        "maxAutoTaChannels": MAX_AUTO_TA_CHANNELS,
        "maxAutoTaRepeatsPerChannel": MAX_AUTO_TA_REPEATS_PER_CHANNEL,
        "maxAutoTaTotalRepeats": MAX_AUTO_TA_TOTAL_REPEATS,
        "maxExportBytes": MAX_ANALYSIS_EXPORT_BYTES,
    })
}
