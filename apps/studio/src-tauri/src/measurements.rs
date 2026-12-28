//! Bounded in-memory imported-measurement store and preview/import commands.
//!
//! Measurements arrive only as request payload strings/base64 from the
//! frontend. Nothing is read from or written to the filesystem, network,
//! audio devices, simulator or hardware: every command here is offline,
//! proposal-free and device-write-free (`writesAttempted = 0`, `a1Frames = 0`,
//! `a2Frames = 0`). Storage is per `StudioService` application session memory
//! and is intentionally non-persistent; exiting the app discards it.
//!
//! Personal-path hygiene: `sourceName` is reduced to its basename, control
//! characters are removed and lengths are bounded. CSV metadata strings are
//! not echoed back into responses. No raw payload contents are logged.

use std::sync::MutexGuard;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use zac009_analysis::{
    MAX_CSV_BYTES, MAX_MEASUREMENT_ROWS, MAX_WAV_BYTES, MAX_WAV_FRAMES, MagnitudeUnit, Measurement,
    MeasurementError, PhaseUnit, WavEncoding, WavError, WavFile, WavWarning, parse_measurement_csv,
    parse_wav,
};

use crate::error::StudioError;
use crate::service::StudioService;

/// Maximum stored measurements per application session.
pub const MAX_MEASUREMENT_COUNT: usize = 32;
/// Maximum estimated stored bytes per application session (32 MiB).
pub const MAX_MEASUREMENT_TOTAL_BYTES: usize = 32 * 1024 * 1024;
/// Maximum CSV text payload accepted by the app IPC bridge (2 MiB).
pub const MAX_CSV_CONTENT_BYTES: usize = 2 * 1024 * 1024;
/// Maximum WAV base64 payload accepted by the app IPC bridge (4 MiB encoded).
pub const MAX_WAV_BASE64_BYTES: usize = 4 * 1024 * 1024;
/// Maximum preview points returned per measurement.
pub const MAX_PREVIEW_POINTS: usize = 256;
/// Maximum sanitized source-name characters.
pub const MAX_SOURCE_NAME_CHARS: usize = 128;
/// Maximum sanitized channel-label characters.
pub const MAX_CHANNEL_LABEL_CHARS: usize = 64;
/// Maximum measurement id length.
pub const MAX_MEASUREMENT_ID_CHARS: usize = 64;

/// Public explanation of session-only storage (also attached to responses).
pub const MEASUREMENT_STORAGE_NOTE: &str = "Measurements are held only in memory for this application session; nothing is persisted to disk and all imported measurements are lost when the session ends.";
/// Public explanation of the offline/no-device boundary.
pub const ANALYSIS_NO_DEVICE_NOTE: &str = "Analysis commands are offline: zero device/simulator reads or writes, zero A1/A2 frames; they do not access the filesystem, network, audio capture/playback or hardware from the backend. Imported files are read locally by the renderer's file picker/FileReader; exports use browser Copy/Download only (the browser may save a downloaded file where the user chooses).";

/// Recording role assigned to an imported WAV measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordingKind {
    /// Caller-supplied impulse response (mono expected for Auto TA use).
    ImpulseResponse,
    /// Raw measurement block pair encoded as stereo WAV (channel 0 test
    /// input, channel 1 measured output).
    MeasurementBlock,
}

impl RecordingKind {
    /// Stable snake_case label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ImpulseResponse => "impulse_response",
            Self::MeasurementBlock => "measurement_block",
        }
    }
}

/// Stored measurement kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementKindDto {
    /// Imported frequency-response CSV.
    CsvResponse,
    /// Imported WAV recording.
    Wav,
}

impl MeasurementKindDto {
    /// Stable snake_case label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CsvResponse => "csv_response",
            Self::Wav => "wav",
        }
    }
}

/// Preview point kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewKind {
    /// Decimated/binned CSV frequency response.
    FrequencyResponse,
    /// Decimated WAV waveform/impulse samples.
    Waveform,
}

impl PreviewKind {
    /// Stable snake_case label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FrequencyResponse => "frequency_response",
            Self::Waveform => "waveform",
        }
    }
}

/// Request to import a CSV response measurement.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeasurementImportCsvRequest {
    /// Raw CSV text (bounded by [`MAX_CSV_CONTENT_BYTES`]).
    pub content: String,
    /// Optional display/source name (sanitized to basename/plain text).
    #[serde(default)]
    pub source_name: Option<String>,
    /// Optional channel label (sanitized plain text, bounded).
    #[serde(default)]
    pub channel_label: Option<String>,
}

/// Request to import a WAV measurement supplied as base64.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeasurementImportWavRequest {
    /// Strict standard base64 of WAV bytes (bounded by
    /// [`MAX_WAV_BASE64_BYTES`]).
    pub content_base64: String,
    /// Recording role (`impulse_response` or `measurement_block`).
    pub recording_kind: RecordingKind,
    /// Optional display/source name (sanitized to basename/plain text).
    #[serde(default)]
    pub source_name: Option<String>,
    /// Optional channel label (sanitized plain text, bounded).
    #[serde(default)]
    pub channel_label: Option<String>,
}

/// Request referencing one stored measurement id.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeasurementIdRequest {
    /// Strict measurement id (`[A-Za-z0-9_-]+`, max 64 chars).
    pub measurement_id: String,
}

/// Summary metadata for one stored measurement (all keys always present;
/// non-applicable fields are `null`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementSummaryDto {
    /// Session-local measurement id (`m1`, `m2`, ...).
    pub measurement_id: String,
    /// Measurement kind.
    pub kind: MeasurementKindDto,
    /// Sanitized display/source name.
    pub source_name: String,
    /// Optional sanitized channel label.
    pub channel_label: Option<String>,
    /// CSV frequency point count.
    pub frequency_count: Option<usize>,
    /// CSV minimum frequency (Hz).
    pub frequency_min_hz: Option<f64>,
    /// CSV maximum frequency (Hz).
    pub frequency_max_hz: Option<f64>,
    /// CSV declared magnitude unit (`dB` or `linear`).
    pub magnitude_unit: Option<String>,
    /// CSV optional phase unit (`deg` or `rad`).
    pub phase_unit: Option<String>,
    /// Whether CSV phase data was supplied.
    pub has_phase: Option<bool>,
    /// CSV declared sample rate (Hz) or WAV sample rate (Hz).
    pub sample_rate_hz: Option<f64>,
    /// WAV recording role.
    pub recording_kind: Option<String>,
    /// WAV channel count.
    pub channel_count: Option<u16>,
    /// WAV frame count.
    pub frame_count: Option<usize>,
    /// WAV duration in seconds.
    pub duration_seconds: Option<f64>,
    /// WAV encoding label (`pcm_integer` or `ieee_float32`).
    pub encoding: Option<String>,
    /// WAV bits per sample.
    pub bits_per_sample: Option<u16>,
    /// WAV peak absolute sample (raw normalized units).
    pub peak_abs: Option<f64>,
    /// Always `false`: imported levels are never validated SPL.
    pub calibrated_spl: bool,
    /// Always `false`: no calibration chain is validated at import.
    pub calibration_validated: bool,
    /// Deterministic import warnings (uncalibrated/unvalidated labels).
    pub warnings: Vec<String>,
}

/// Import response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementImportResponse {
    /// Always `true` on a successful import.
    pub ok: bool,
    /// Always `true`: offline app-session analysis surface.
    pub simulated: bool,
    /// Literal offline-analysis transport marker.
    pub offline_analysis: bool,
    /// Literal offline-analysis transport marker.
    pub transport: String,
    /// Imported measurement summary.
    pub measurement: MeasurementSummaryDto,
    /// Always `0` (zero device/simulator writes).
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
    /// Deterministic warnings.
    pub warnings: Vec<String>,
    /// Storage/offline limitations.
    pub limitations: Vec<String>,
}

/// List response envelope with the bounded in-memory store contents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementListResponse {
    /// Always `true`.
    pub ok: bool,
    /// Always `true`.
    pub simulated: bool,
    /// Literal offline-analysis marker.
    pub offline_analysis: bool,
    /// Literal offline-analysis marker.
    pub transport: String,
    /// Number of stored measurements.
    pub count: usize,
    /// Estimated stored bytes for all measurements.
    pub total_stored_bytes: usize,
    /// Session store count limit.
    pub max_measurements: usize,
    /// Session store byte limit.
    pub max_total_bytes: usize,
    /// Bridge CSV text cap.
    pub max_csv_content_bytes: usize,
    /// Bridge WAV base64 cap.
    pub max_wav_base64_bytes: usize,
    /// Preview point cap.
    pub max_preview_points: usize,
    /// Stored summaries in import order.
    pub measurements: Vec<MeasurementSummaryDto>,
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
    /// Deterministic warnings.
    pub warnings: Vec<String>,
    /// Storage/offline limitations.
    pub limitations: Vec<String>,
}

/// One decimated CSV preview point (magnitude may be `null` when a linear
/// zero maps to `-inf` dB).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvPreviewPointDto {
    /// Frequency (Hz).
    pub frequency_hz: f64,
    /// Magnitude in dB when finite (`null` for non-finite conversions).
    pub magnitude_db: Option<f64>,
}

/// One decimated WAV waveform preview point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WavPreviewPointDto {
    /// Time from start of file (seconds).
    pub time_seconds: f64,
    /// Channel-0 sample amplitude (raw normalized PCM/float units).
    pub amplitude: f64,
}

/// Bounded preview payload (max [`MAX_PREVIEW_POINTS`] points).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementPreviewDto {
    /// Preview point kind.
    pub kind: PreviewKind,
    /// Maximum points returned.
    pub max_points: usize,
    /// Total available source points.
    pub total_points: usize,
    /// Points actually returned.
    pub returned_points: usize,
    /// WAV preview channel index (`0`), `null` for CSV.
    pub channel_index: Option<usize>,
    /// Frequency-response points (empty for WAV).
    pub frequency_points: Vec<CsvPreviewPointDto>,
    /// Waveform points (empty for CSV).
    pub waveform_points: Vec<WavPreviewPointDto>,
}

/// Preview response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementPreviewResponse {
    /// Always `true`.
    pub ok: bool,
    /// Always `true`.
    pub simulated: bool,
    /// Literal offline-analysis marker.
    pub offline_analysis: bool,
    /// Literal offline-analysis marker.
    pub transport: String,
    /// Summary of the previewed measurement.
    pub measurement: MeasurementSummaryDto,
    /// Bounded decimated preview.
    pub preview: MeasurementPreviewDto,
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
    /// Deterministic warnings.
    pub warnings: Vec<String>,
    /// Storage/offline limitations.
    pub limitations: Vec<String>,
}

/// Delete response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementDeleteResponse {
    /// Always `true`.
    pub ok: bool,
    /// Always `true`.
    pub simulated: bool,
    /// Literal offline-analysis marker.
    pub offline_analysis: bool,
    /// Literal offline-analysis marker.
    pub transport: String,
    /// Removed measurement id.
    pub deleted_measurement_id: String,
    /// Remaining stored measurement count.
    pub remaining_count: usize,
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
    /// Deterministic warnings.
    pub warnings: Vec<String>,
    /// Storage/offline limitations.
    pub limitations: Vec<String>,
}

/// Stored measurement payload.
#[derive(Debug, Clone)]
pub(crate) enum StoredMeasurementData {
    /// Parsed CSV frequency-response measurement.
    CsvResponse {
        /// Parsed measurement (units preserved; compile-time uncalibrated).
        measurement: Measurement,
    },
    /// Parsed WAV recording.
    Wav {
        /// Recording role.
        recording_kind: RecordingKind,
        /// Parsed WAV samples/metadata.
        file: WavFile,
    },
}

/// One stored measurement entry.
#[derive(Debug, Clone)]
pub(crate) struct StoredMeasurement {
    /// Session-local id.
    pub(crate) id: String,
    /// Sanitized source name.
    pub(crate) source_name: String,
    /// Optional sanitized channel label.
    pub(crate) channel_label: Option<String>,
    /// Parsed payload.
    pub(crate) data: StoredMeasurementData,
    /// Estimated stored byte size.
    pub(crate) estimated_bytes: usize,
}

impl StoredMeasurement {
    /// Build the exact-key response summary for this measurement.
    #[must_use]
    pub(crate) fn summary(&self) -> MeasurementSummaryDto {
        match &self.data {
            StoredMeasurementData::CsvResponse { measurement } => {
                let frequency_count = measurement.frequencies_hz.len();
                let frequency_min_hz = measurement.frequencies_hz.first().copied();
                let frequency_max_hz = measurement.frequencies_hz.last().copied();
                MeasurementSummaryDto {
                    measurement_id: self.id.clone(),
                    kind: MeasurementKindDto::CsvResponse,
                    source_name: self.source_name.clone(),
                    channel_label: self.channel_label.clone(),
                    frequency_count: Some(frequency_count),
                    frequency_min_hz,
                    frequency_max_hz,
                    magnitude_unit: Some(
                        match measurement.magnitude_unit {
                            MagnitudeUnit::Db => "dB",
                            MagnitudeUnit::Linear => "linear",
                        }
                        .to_owned(),
                    ),
                    phase_unit: measurement.phase_unit.map(|unit| {
                        match unit {
                            PhaseUnit::Degrees => "deg",
                            PhaseUnit::Radians => "rad",
                        }
                        .to_owned()
                    }),
                    has_phase: Some(measurement.phase.is_some()),
                    sample_rate_hz: measurement.metadata.sample_rate_hz,
                    recording_kind: None,
                    channel_count: None,
                    frame_count: None,
                    duration_seconds: None,
                    encoding: None,
                    bits_per_sample: None,
                    peak_abs: None,
                    calibrated_spl: false,
                    calibration_validated: false,
                    warnings: measurement
                        .warnings
                        .iter()
                        .map(ToString::to_string)
                        .collect(),
                }
            }
            StoredMeasurementData::Wav {
                recording_kind,
                file,
            } => {
                let duration_seconds = if file.sample_rate_hz == 0 {
                    0.0
                } else {
                    file.frames as f64 / f64::from(file.sample_rate_hz)
                };
                MeasurementSummaryDto {
                    measurement_id: self.id.clone(),
                    kind: MeasurementKindDto::Wav,
                    source_name: self.source_name.clone(),
                    channel_label: self.channel_label.clone(),
                    frequency_count: None,
                    frequency_min_hz: None,
                    frequency_max_hz: None,
                    magnitude_unit: None,
                    phase_unit: None,
                    has_phase: None,
                    sample_rate_hz: Some(f64::from(file.sample_rate_hz)),
                    recording_kind: Some(recording_kind.as_str().to_owned()),
                    channel_count: Some(file.channels),
                    frame_count: Some(file.frames),
                    duration_seconds: Some(duration_seconds),
                    encoding: Some(
                        match file.encoding {
                            WavEncoding::PcmInteger => "pcm_integer",
                            WavEncoding::IeeeFloat32 => "ieee_float32",
                        }
                        .to_owned(),
                    ),
                    bits_per_sample: Some(file.bits_per_sample),
                    peak_abs: Some(file.peak_abs()),
                    calibrated_spl: false,
                    calibration_validated: false,
                    warnings: file.warnings.iter().map(wav_warning_text).collect(),
                }
            }
        }
    }

    /// Kind label for errors and diagnostics.
    #[must_use]
    pub(crate) const fn kind(&self) -> MeasurementKindDto {
        match &self.data {
            StoredMeasurementData::CsvResponse { .. } => MeasurementKindDto::CsvResponse,
            StoredMeasurementData::Wav { .. } => MeasurementKindDto::Wav,
        }
    }
}

/// Bounded in-memory measurement store (one per service session).
#[derive(Debug, Default)]
pub(crate) struct MeasurementStore {
    entries: Vec<StoredMeasurement>,
    next_id: u64,
    total_bytes: usize,
}

impl MeasurementStore {
    /// Empty store with sequential id counter starting at `m1`.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
            total_bytes: 0,
        }
    }

    /// Validate a measurement id shape without looking it up.
    pub(crate) fn validate_id(id: &str) -> Result<(), StudioError> {
        if id.is_empty()
            || id.len() > MAX_MEASUREMENT_ID_CHARS
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        {
            return Err(StudioError::invalid_measurement_id());
        }
        Ok(())
    }

    /// Look up a stored measurement by id (validating id shape first).
    pub(crate) fn get(&self, id: &str) -> Result<&StoredMeasurement, StudioError> {
        Self::validate_id(id)?;
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(StudioError::measurement_not_found)
    }

    /// Clone one stored measurement (for analysis mapping outside the lock).
    pub(crate) fn get_cloned(&self, id: &str) -> Result<StoredMeasurement, StudioError> {
        self.get(id).cloned()
    }

    /// Insert a parsed measurement after enforcing count and byte limits.
    pub(crate) fn insert(
        &mut self,
        data: StoredMeasurementData,
        source_name: String,
        channel_label: Option<String>,
    ) -> Result<&StoredMeasurement, StudioError> {
        let estimated_bytes = estimate_bytes(&data);
        if self.entries.len() >= MAX_MEASUREMENT_COUNT {
            return Err(StudioError::measurement_store_limit(
                "max_measurements",
                json!({
                    "reason": "max_measurements",
                    "max": MAX_MEASUREMENT_COUNT,
                    "count": self.entries.len(),
                }),
            ));
        }
        let next_total = self.total_bytes.saturating_add(estimated_bytes);
        if next_total > MAX_MEASUREMENT_TOTAL_BYTES {
            return Err(StudioError::measurement_store_limit(
                "max_total_bytes",
                json!({
                    "reason": "max_total_bytes",
                    "max": MAX_MEASUREMENT_TOTAL_BYTES,
                    "current": self.total_bytes,
                    "requested": estimated_bytes,
                }),
            ));
        }
        let id = format!("m{}", self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.total_bytes = next_total;
        self.entries.push(StoredMeasurement {
            id,
            source_name,
            channel_label,
            data,
            estimated_bytes,
        });
        self.entries
            .last()
            .ok_or_else(StudioError::measurement_not_found)
    }

    /// Delete one stored measurement by id.
    pub(crate) fn remove(&mut self, id: &str) -> Result<String, StudioError> {
        Self::validate_id(id)?;
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return Err(StudioError::measurement_not_found());
        };
        let removed = self.entries.remove(index);
        self.total_bytes = self.total_bytes.saturating_sub(removed.estimated_bytes);
        Ok(removed.id)
    }

    /// Summaries in import order.
    #[must_use]
    pub(crate) fn summaries(&self) -> Vec<MeasurementSummaryDto> {
        self.entries
            .iter()
            .map(StoredMeasurement::summary)
            .collect()
    }

    /// Number of entries (tests/diagnostics).
    #[must_use]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Total estimated stored bytes (tests/diagnostics).
    #[must_use]
    pub(crate) fn total_bytes(&self) -> usize {
        self.total_bytes
    }
}

fn estimate_bytes(data: &StoredMeasurementData) -> usize {
    match data {
        StoredMeasurementData::CsvResponse { measurement } => {
            let values = measurement
                .frequencies_hz
                .len()
                .saturating_add(measurement.magnitude.len())
                .saturating_add(measurement.phase.as_ref().map_or(0, Vec::len));
            let metadata = measurement
                .metadata
                .source
                .len()
                .saturating_add(
                    measurement
                        .metadata
                        .provenance
                        .as_ref()
                        .map_or(0, String::len),
                )
                .saturating_add(
                    measurement
                        .metadata
                        .microphone
                        .as_ref()
                        .map_or(0, String::len),
                )
                .saturating_add(
                    measurement
                        .metadata
                        .calibration
                        .as_ref()
                        .map_or(0, String::len),
                );
            values
                .saturating_mul(8)
                .saturating_add(metadata)
                .saturating_add(256)
        }
        StoredMeasurementData::Wav { file, .. } => {
            file.samples.len().saturating_mul(8).saturating_add(256)
        }
    }
}

fn wav_warning_text(warning: &WavWarning) -> String {
    match warning {
        WavWarning::FloatSamplesOutsideUnitRange { count } => {
            format!("float samples outside [-1, 1]: {count} (preserved unchanged, not clamped)")
        }
        WavWarning::UnknownChunksSkipped { count } => {
            format!("unknown WAV chunks skipped: {count}")
        }
    }
}

/// Strip control characters, trim and bound to `max_chars` plain-text chars.
#[must_use]
pub fn sanitize_plain_text(input: &str, max_chars: usize) -> String {
    input
        .chars()
        .filter(|character| !character.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// Neutralize a source name to a plain basename (never a host path), bounded.
#[must_use]
pub fn sanitize_source_name(input: &str, fallback: &str) -> String {
    let without_controls: String = input
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    let last_component = without_controls
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or("");
    let basename = match last_component.rfind(':') {
        Some(index) if index + 1 < last_component.len() => &last_component[index + 1..],
        _ => last_component,
    };
    let cleaned = sanitize_plain_text(basename, MAX_SOURCE_NAME_CHARS);
    if cleaned.is_empty() {
        fallback.to_owned()
    } else {
        cleaned
    }
}

fn sanitize_optional_channel_label(input: Option<String>) -> Option<String> {
    let cleaned = input.map(|value| sanitize_plain_text(&value, MAX_CHANNEL_LABEL_CHARS));
    cleaned.filter(|value| !value.is_empty())
}

fn sanitize_reason_detail(value: &str) -> String {
    sanitize_plain_text(value, 64)
}

fn measurement_error_details(error: &MeasurementError) -> (&'static str, Value) {
    let mut details = Map::new();
    let reason = match error {
        MeasurementError::InputTooLarge { size, max } => {
            details.insert("size".to_owned(), json!(size));
            details.insert("max".to_owned(), json!(max));
            "input_too_large"
        }
        MeasurementError::InvalidUtf8 { valid_up_to } => {
            details.insert("validUpTo".to_owned(), json!(valid_up_to));
            "invalid_utf8"
        }
        MeasurementError::MissingHeader => "missing_header",
        MeasurementError::UnknownMetadata { line, key } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("key".to_owned(), json!(sanitize_reason_detail(key)));
            "unknown_metadata"
        }
        MeasurementError::DuplicateMetadata { line, key } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("key".to_owned(), json!(sanitize_reason_detail(key)));
            "duplicate_metadata"
        }
        MeasurementError::EmptyMetadataValue { line, key } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("key".to_owned(), json!(sanitize_reason_detail(key)));
            "empty_metadata_value"
        }
        MeasurementError::InvalidMetadataSampleRate { line } => {
            details.insert("line".to_owned(), json!(line));
            "invalid_metadata_sample_rate"
        }
        MeasurementError::EmptyHeaderColumn { line } => {
            details.insert("line".to_owned(), json!(line));
            "empty_header_column"
        }
        MeasurementError::UnsupportedUnitColumn { line, column } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("column".to_owned(), json!(sanitize_reason_detail(column)));
            "unsupported_unit_column"
        }
        MeasurementError::UnknownHeaderColumn { line, column } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("column".to_owned(), json!(sanitize_reason_detail(column)));
            "unknown_header_column"
        }
        MeasurementError::DuplicateColumn { line, column } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("column".to_owned(), json!(sanitize_reason_detail(column)));
            "duplicate_column"
        }
        MeasurementError::MissingRequiredColumn { column } => {
            details.insert("column".to_owned(), json!(sanitize_reason_detail(column)));
            "missing_required_column"
        }
        MeasurementError::EmptyRow { line } => {
            details.insert("line".to_owned(), json!(line));
            "empty_row"
        }
        MeasurementError::UnexpectedComment { line } => {
            details.insert("line".to_owned(), json!(line));
            "unexpected_comment"
        }
        MeasurementError::WrongColumnCount {
            line,
            expected,
            actual,
        } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("expected".to_owned(), json!(expected));
            details.insert("actual".to_owned(), json!(actual));
            "wrong_column_count"
        }
        MeasurementError::EmptyField { line, column } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("column".to_owned(), json!(column));
            "empty_field"
        }
        MeasurementError::InvalidNumber { line, column, .. } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("column".to_owned(), json!(column));
            "invalid_number"
        }
        MeasurementError::NonFinite { line, column } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("column".to_owned(), json!(column));
            "non_finite"
        }
        MeasurementError::NonPositiveFrequency { line, frequency_hz } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("frequencyHz".to_owned(), finite_value(*frequency_hz));
            "non_positive_frequency"
        }
        MeasurementError::DuplicateFrequency { line, frequency_hz } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("frequencyHz".to_owned(), finite_value(*frequency_hz));
            "duplicate_frequency"
        }
        MeasurementError::NonMonotonicFrequency {
            line,
            previous_hz,
            current_hz,
        } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("previousHz".to_owned(), finite_value(*previous_hz));
            details.insert("currentHz".to_owned(), finite_value(*current_hz));
            "non_monotonic_frequency"
        }
        MeasurementError::FrequencyAboveNyquist {
            line,
            frequency_hz,
            nyquist_hz,
        } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("frequencyHz".to_owned(), finite_value(*frequency_hz));
            details.insert("nyquistHz".to_owned(), finite_value(*nyquist_hz));
            "frequency_above_nyquist"
        }
        MeasurementError::NegativeMagnitude { line, column } => {
            details.insert("line".to_owned(), json!(line));
            details.insert("column".to_owned(), json!(column));
            "negative_magnitude"
        }
        MeasurementError::NoDataRows => "no_data_rows",
        MeasurementError::TooManyRows { rows, max } => {
            details.insert("rows".to_owned(), json!(rows));
            details.insert("max".to_owned(), json!(max));
            "too_many_rows"
        }
    };
    (reason, Value::Object(details))
}

fn wav_error_details(error: &WavError) -> (&'static str, Value) {
    let mut details = Map::new();
    let reason = match error {
        WavError::InputTooLarge { size, max } => {
            details.insert("size".to_owned(), json!(size));
            details.insert("max".to_owned(), json!(max));
            "input_too_large"
        }
        WavError::Truncated {
            offset,
            needed,
            available,
        } => {
            details.insert("offset".to_owned(), json!(offset));
            details.insert("needed".to_owned(), json!(needed));
            details.insert("available".to_owned(), json!(available));
            "truncated"
        }
        WavError::InvalidRiffHeader => "invalid_riff_header",
        WavError::InvalidRiffSize { declared, actual } => {
            details.insert("declared".to_owned(), json!(declared));
            details.insert("actual".to_owned(), json!(actual));
            "invalid_riff_size"
        }
        WavError::ChunkTruncated {
            chunk,
            offset,
            size,
            remaining,
        } => {
            details.insert("chunk".to_owned(), json!(sanitize_reason_detail(chunk)));
            details.insert("offset".to_owned(), json!(offset));
            details.insert("size".to_owned(), json!(size));
            details.insert("remaining".to_owned(), json!(remaining));
            "chunk_truncated"
        }
        WavError::MissingChunk { chunk } => {
            details.insert("chunk".to_owned(), json!(sanitize_reason_detail(chunk)));
            "missing_chunk"
        }
        WavError::DuplicateChunk { chunk } => {
            details.insert("chunk".to_owned(), json!(sanitize_reason_detail(chunk)));
            "duplicate_chunk"
        }
        WavError::InvalidFmtSize { size } => {
            details.insert("size".to_owned(), json!(size));
            "invalid_fmt_size"
        }
        WavError::UnsupportedFormat { format_tag } => {
            details.insert("formatTag".to_owned(), json!(format_tag));
            "unsupported_format"
        }
        WavError::UnsupportedBitDepth {
            format_tag,
            bits_per_sample,
        } => {
            details.insert("formatTag".to_owned(), json!(format_tag));
            details.insert("bitsPerSample".to_owned(), json!(bits_per_sample));
            "unsupported_bit_depth"
        }
        WavError::InvalidChannelCount { channels } => {
            details.insert("channels".to_owned(), json!(channels));
            "invalid_channel_count"
        }
        WavError::InvalidSampleRate { sample_rate } => {
            details.insert("sampleRate".to_owned(), json!(sample_rate));
            "invalid_sample_rate"
        }
        WavError::InvalidBlockAlign {
            block_align,
            expected,
        } => {
            details.insert("blockAlign".to_owned(), json!(block_align));
            details.insert("expected".to_owned(), json!(expected));
            "invalid_block_align"
        }
        WavError::InvalidByteRate {
            byte_rate,
            expected,
        } => {
            details.insert("byteRate".to_owned(), json!(byte_rate));
            details.insert("expected".to_owned(), json!(expected));
            "invalid_byte_rate"
        }
        WavError::InvalidDataLength {
            data_len,
            block_align,
        } => {
            details.insert("dataLen".to_owned(), json!(data_len));
            details.insert("blockAlign".to_owned(), json!(block_align));
            "invalid_data_length"
        }
        WavError::EmptyData => "empty_data",
        WavError::TooManyFrames { frames, max } => {
            details.insert("frames".to_owned(), json!(frames));
            details.insert("max".to_owned(), json!(max));
            "too_many_frames"
        }
        WavError::NonFiniteSample { sample_index } => {
            details.insert("sampleIndex".to_owned(), json!(sample_index));
            "non_finite_sample"
        }
    };
    (reason, Value::Object(details))
}

fn finite_value(value: f64) -> Value {
    if value.is_finite() {
        json!(value)
    } else {
        Value::Null
    }
}

/// Convert a score into a JSON number only when finite.
pub(crate) fn finite_option(value: Option<f64>) -> Option<f64> {
    value.filter(|inner| inner.is_finite())
}

/// Strict standard base64 decoder (RFC 4648 alphabet, required padding,
/// bounded). Returns a stable reason label on rejection.
pub(crate) fn decode_base64_strict(input: &str) -> Result<Vec<u8>, (&'static str, Value)> {
    if input.len() > MAX_WAV_BASE64_BYTES {
        return Err((
            "base64_too_large",
            json!({ "size": input.len(), "max": MAX_WAV_BASE64_BYTES }),
        ));
    }
    if input.is_empty() {
        return Err(("base64_empty", json!({ "size": 0 })));
    }
    let bytes = input.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return Err(("base64_invalid_length", json!({ "length": bytes.len() })));
    }
    let mut output = Vec::with_capacity(bytes.len() / 4 * 3);
    let chunk_count = bytes.len() / 4;
    for (chunk_index, chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let is_last = chunk_index + 1 == chunk_count;
        let pad = if chunk[2] == b'=' {
            if chunk[3] != b'=' || !is_last {
                return Err((
                    "base64_invalid_padding",
                    json!({ "position": chunk_index * 4 + 2 }),
                ));
            }
            2
        } else if chunk[3] == b'=' {
            if !is_last {
                return Err((
                    "base64_invalid_padding",
                    json!({ "position": chunk_index * 4 + 3 }),
                ));
            }
            1
        } else {
            0
        };
        let v0 = base64_value(chunk[0]).ok_or_else(|| {
            (
                "base64_invalid_character",
                json!({ "position": chunk_index * 4 }),
            )
        })?;
        let v1 = base64_value(chunk[1]).ok_or_else(|| {
            (
                "base64_invalid_character",
                json!({ "position": chunk_index * 4 + 1 }),
            )
        })?;
        let v2 = if pad == 2 {
            0
        } else {
            base64_value(chunk[2]).ok_or_else(|| {
                (
                    "base64_invalid_character",
                    json!({ "position": chunk_index * 4 + 2 }),
                )
            })?
        };
        let v3 = if pad == 0 {
            base64_value(chunk[3]).ok_or_else(|| {
                (
                    "base64_invalid_character",
                    json!({ "position": chunk_index * 4 + 3 }),
                )
            })?
        } else {
            0
        };
        output.push((v0 << 2) | (v1 >> 4));
        if pad < 2 {
            output.push((v1 << 4) | (v2 >> 2));
        }
        if pad == 0 {
            output.push((v2 << 6) | v3);
        }
    }
    Ok(output)
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn preview_response(
    stored: &StoredMeasurement,
    preview: MeasurementPreviewDto,
) -> MeasurementPreviewResponse {
    MeasurementPreviewResponse {
        ok: true,
        simulated: true,
        offline_analysis: true,
        transport: "offline-analysis".to_owned(),
        measurement: stored.summary(),
        preview,
        writes_attempted: 0,
        a1_frames: 0,
        a2_frames: 0,
        hardware_access: false,
        network_access: false,
        hardware_validated: false,
        warnings: Vec::new(),
        limitations: measurement_limitations(),
    }
}

fn measurement_limitations() -> Vec<String> {
    vec![
        MEASUREMENT_STORAGE_NOTE.to_owned(),
        ANALYSIS_NO_DEVICE_NOTE.to_owned(),
    ]
}

fn csv_preview_points(measurement: &Measurement) -> Vec<CsvPreviewPointDto> {
    let frequencies = &measurement.frequencies_hz;
    let magnitude_db = measurement.magnitude_db();
    if frequencies.is_empty() {
        return Vec::new();
    }
    if frequencies.len() <= MAX_PREVIEW_POINTS {
        return frequencies
            .iter()
            .zip(&magnitude_db)
            .map(|(&frequency_hz, &db)| CsvPreviewPointDto {
                frequency_hz,
                magnitude_db: finite_option(Some(db)),
            })
            .collect();
    }
    let first = frequencies[0];
    let last = frequencies[frequencies.len() - 1];
    let log_min = first.log10();
    let log_max = last.log10();
    let span = log_max - log_min;
    if !span.is_finite() || span <= 0.0 {
        let step = frequencies.len() / MAX_PREVIEW_POINTS;
        return frequencies
            .iter()
            .zip(&magnitude_db)
            .enumerate()
            .filter(|(index, _)| index % step.max(1) == 0)
            .take(MAX_PREVIEW_POINTS)
            .map(|(_, (&frequency_hz, &db))| CsvPreviewPointDto {
                frequency_hz,
                magnitude_db: finite_option(Some(db)),
            })
            .collect();
    }
    let mut selected: Vec<Option<(usize, f64)>> = vec![None; MAX_PREVIEW_POINTS];
    for (index, &frequency) in frequencies.iter().enumerate() {
        let normalized = ((frequency.log10() - log_min) / span).clamp(0.0, 1.0);
        let bin =
            ((normalized * MAX_PREVIEW_POINTS as f64).floor() as usize).min(MAX_PREVIEW_POINTS - 1);
        let center = (bin as f64 + 0.5) / MAX_PREVIEW_POINTS as f64;
        let distance = (normalized - center).abs();
        let replace = match selected[bin] {
            None => true,
            Some((_, best)) => distance < best,
        };
        if replace {
            selected[bin] = Some((index, distance));
        }
    }
    selected
        .into_iter()
        .flatten()
        .map(|(index, _)| CsvPreviewPointDto {
            frequency_hz: frequencies[index],
            magnitude_db: finite_option(Some(magnitude_db[index])),
        })
        .collect()
}

fn wav_preview_points(file: &WavFile) -> Vec<WavPreviewPointDto> {
    let Some(samples) = file.channel(0) else {
        return Vec::new();
    };
    let total = samples.len();
    if total == 0 {
        return Vec::new();
    }
    let sample_rate = f64::from(file.sample_rate_hz);
    if total <= MAX_PREVIEW_POINTS {
        return samples
            .iter()
            .enumerate()
            .map(|(index, &amplitude)| WavPreviewPointDto {
                time_seconds: index as f64 / sample_rate,
                amplitude,
            })
            .collect();
    }
    let last = total - 1;
    (0..MAX_PREVIEW_POINTS)
        .map(|slot| {
            let index = slot.saturating_mul(last) / (MAX_PREVIEW_POINTS - 1);
            WavPreviewPointDto {
                time_seconds: index as f64 / sample_rate,
                amplitude: samples[index],
            }
        })
        .collect()
}

fn preview_for(stored: &StoredMeasurement) -> MeasurementPreviewDto {
    match &stored.data {
        StoredMeasurementData::CsvResponse { measurement } => {
            let points = csv_preview_points(measurement);
            MeasurementPreviewDto {
                kind: PreviewKind::FrequencyResponse,
                max_points: MAX_PREVIEW_POINTS,
                total_points: measurement.frequencies_hz.len(),
                returned_points: points.len(),
                channel_index: None,
                frequency_points: points,
                waveform_points: Vec::new(),
            }
        }
        StoredMeasurementData::Wav { file, .. } => {
            let points = wav_preview_points(file);
            MeasurementPreviewDto {
                kind: PreviewKind::Waveform,
                max_points: MAX_PREVIEW_POINTS,
                total_points: file.frames,
                returned_points: points.len(),
                channel_index: Some(0),
                frequency_points: Vec::new(),
                waveform_points: points,
            }
        }
    }
}

impl StudioService {
    pub(crate) fn measurement_store(&self) -> MutexGuard<'_, MeasurementStore> {
        self.measurements
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Import a CSV response measurement from request text (offline, bounded).
    ///
    /// # Errors
    ///
    /// Returns structured `measurement_import_rejected` for invalid/oversize
    /// CSV or `measurement_store_limit` when the session store bounds are hit.
    pub fn measurement_import_csv(
        &self,
        request: MeasurementImportCsvRequest,
    ) -> Result<MeasurementImportResponse, StudioError> {
        if request.content.len() > MAX_CSV_CONTENT_BYTES {
            return Err(StudioError::measurement_import_rejected(
                "csv",
                "content_too_large",
                json!({
                    "size": request.content.len(),
                    "max": MAX_CSV_CONTENT_BYTES,
                }),
            ));
        }
        let measurement =
            parse_measurement_csv(&request.content).map_err(|error| csv_import_error(&error))?;
        let fallback_name = sanitize_source_name(&measurement.metadata.source, "imported-csv");
        let source_name = match request.source_name {
            Some(name) => sanitize_source_name(&name, &fallback_name),
            None => fallback_name,
        };
        let channel_label = sanitize_optional_channel_label(request.channel_label);
        let summary = {
            let mut store = self.measurement_store();
            let stored = store.insert(
                StoredMeasurementData::CsvResponse { measurement },
                source_name,
                channel_label,
            )?;
            stored.summary()
        };
        Ok(MeasurementImportResponse {
            ok: true,
            simulated: true,
            offline_analysis: true,
            transport: "offline-analysis".to_owned(),
            measurement: summary,
            writes_attempted: 0,
            a1_frames: 0,
            a2_frames: 0,
            hardware_access: false,
            network_access: false,
            hardware_validated: false,
            warnings: Vec::new(),
            limitations: measurement_limitations(),
        })
    }

    /// Import a base64-encoded WAV measurement (offline, bounded, strict).
    ///
    /// # Errors
    ///
    /// Returns structured `measurement_import_rejected` for invalid base64,
    /// malformed/unsupported/oversize WAV bytes or store limit errors.
    pub fn measurement_import_wav(
        &self,
        request: MeasurementImportWavRequest,
    ) -> Result<MeasurementImportResponse, StudioError> {
        let bytes = decode_base64_strict(&request.content_base64).map_err(|(reason, extra)| {
            StudioError::measurement_import_rejected("wav", reason, extra)
        })?;
        let file = parse_wav(&bytes).map_err(|error| wav_import_error(&error))?;
        let fallback_name = "imported-wav";
        let source_name = match request.source_name {
            Some(name) => sanitize_source_name(&name, fallback_name),
            None => fallback_name.to_owned(),
        };
        let channel_label = sanitize_optional_channel_label(request.channel_label);
        let summary = {
            let mut store = self.measurement_store();
            let stored = store.insert(
                StoredMeasurementData::Wav {
                    recording_kind: request.recording_kind,
                    file,
                },
                source_name,
                channel_label,
            )?;
            stored.summary()
        };
        Ok(MeasurementImportResponse {
            ok: true,
            simulated: true,
            offline_analysis: true,
            transport: "offline-analysis".to_owned(),
            measurement: summary,
            writes_attempted: 0,
            a1_frames: 0,
            a2_frames: 0,
            hardware_access: false,
            network_access: false,
            hardware_validated: false,
            warnings: Vec::new(),
            limitations: measurement_limitations(),
        })
    }

    /// List stored measurement summaries in import order (read-only).
    #[must_use]
    pub fn measurement_list(&self) -> MeasurementListResponse {
        let store = self.measurement_store();
        MeasurementListResponse {
            ok: true,
            simulated: true,
            offline_analysis: true,
            transport: "offline-analysis".to_owned(),
            count: store.len(),
            total_stored_bytes: store.total_bytes(),
            max_measurements: MAX_MEASUREMENT_COUNT,
            max_total_bytes: MAX_MEASUREMENT_TOTAL_BYTES,
            max_csv_content_bytes: MAX_CSV_CONTENT_BYTES,
            max_wav_base64_bytes: MAX_WAV_BASE64_BYTES,
            max_preview_points: MAX_PREVIEW_POINTS,
            measurements: store.summaries(),
            writes_attempted: 0,
            a1_frames: 0,
            a2_frames: 0,
            hardware_access: false,
            network_access: false,
            hardware_validated: false,
            warnings: Vec::new(),
            limitations: measurement_limitations(),
        }
    }

    /// Return a bounded decimated preview for one stored measurement.
    ///
    /// # Errors
    ///
    /// Returns `invalid_measurement_id` or `measurement_not_found`.
    pub fn measurement_preview(
        &self,
        request: MeasurementIdRequest,
    ) -> Result<MeasurementPreviewResponse, StudioError> {
        let store = self.measurement_store();
        let stored = store.get(&request.measurement_id)?;
        let preview = preview_for(stored);
        Ok(preview_response(stored, preview))
    }

    /// Delete one stored measurement (memory only; zero device effects).
    ///
    /// # Errors
    ///
    /// Returns `invalid_measurement_id` or `measurement_not_found`.
    pub fn measurement_delete(
        &self,
        request: MeasurementIdRequest,
    ) -> Result<MeasurementDeleteResponse, StudioError> {
        let mut store = self.measurement_store();
        let deleted = store.remove(&request.measurement_id)?;
        let remaining = store.len();
        Ok(MeasurementDeleteResponse {
            ok: true,
            simulated: true,
            offline_analysis: true,
            transport: "offline-analysis".to_owned(),
            deleted_measurement_id: deleted,
            remaining_count: remaining,
            writes_attempted: 0,
            a1_frames: 0,
            a2_frames: 0,
            hardware_access: false,
            network_access: false,
            hardware_validated: false,
            warnings: Vec::new(),
            limitations: measurement_limitations(),
        })
    }
}

fn csv_import_error(error: &MeasurementError) -> StudioError {
    let (reason, extra) = measurement_error_details(error);
    StudioError::measurement_import_rejected("csv", reason, extra)
}

fn wav_import_error(error: &WavError) -> StudioError {
    let (reason, extra) = wav_error_details(error);
    StudioError::measurement_import_rejected("wav", reason, extra)
}

/// Constants echoed in responses so the frontend can document library caps.
pub const LIBRARY_LIMITS_NOTE: &str = "Library caps: CSV parser 4 MiB/100,000 rows; WAV parser 16 MiB/8,000,000 frames/64 channels; bridge caps apply first: CSV text <=2 MiB, WAV base64 <=4 MiB.";
/// Checked library constants used in tests/documentation.
#[must_use]
pub fn library_limit_summary() -> Value {
    json!({
        "csvBytes": MAX_CSV_BYTES,
        "csvRows": MAX_MEASUREMENT_ROWS,
        "wavBytes": MAX_WAV_BYTES,
        "wavFrames": MAX_WAV_FRAMES,
        "note": LIBRARY_LIMITS_NOTE,
    })
}
