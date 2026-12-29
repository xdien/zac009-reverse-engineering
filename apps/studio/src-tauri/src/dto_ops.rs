//! DTOs for the P3-05a local preset, dry-run plan, explicit simulator
//! apply/verify/restore command surface.
//!
//! All types serialize `camelCase`. The read-only connection/diagnostics/
//! channel/overview DTOs in `dto.rs` are intentionally unchanged; this module
//! adds the new simulator-only write-planning surface.
//!
//! Every response envelope carries explicit simulator/transport truth and
//! explicit non-proof verification flags. No boolean here claims EEPROM
//! persistence, DSP audio effect or hardware validation.

use serde::{Deserialize, Serialize};

use crate::dto::{ChannelSummaryDto, FixtureInfo};

/// Version of the persisted local preset JSON record schema.
pub const PRESET_RECORD_SCHEMA_VERSION: u32 = 1;
/// Stable record-kind discriminator stored in every preset JSON file.
pub const PRESET_RECORD_KIND: &str = "zac009.preset.v1";
/// ZAC-009 protocol schema version carried on snapshots/presets.
pub const SNAPSHOT_PROTOCOL_VERSION: u32 = 1;
/// Snapshot/preset schema version.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
/// Maximum accepted preset file size on read or write (1 MiB).
pub const MAX_PRESET_FILE_BYTES: usize = 1024 * 1024;
/// Maximum preset name length in Unicode scalar values.
pub const MAX_PRESET_NAME_CHARS: usize = 120;
/// Maximum preset description length in Unicode scalar values.
pub const MAX_PRESET_DESCRIPTION_CHARS: usize = 2000;
/// Canonical explanatory note stored with typed preset fields.
pub const PRESET_TYPED_FIELDS_NOTE: &str = "Typed fields decoded with core codecs; numerical encodings remain INFERRED and unknown records r34..r36 / padding bytes remain opaque UNKNOWN read-only data.";

/// Explicit non-proof verification flags (always false).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyFlagsDto {
    /// EEPROM persistence is never verified.
    pub persisted_verified: bool,
    /// DSP audio effect is never verified.
    pub dsp_audio_effect_verified: bool,
    /// No hardware validation has been performed.
    pub hardware_validated: bool,
}

impl SafetyFlagsDto {
    /// All flags false.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            persisted_verified: false,
            dsp_audio_effect_verified: false,
            hardware_validated: false,
        }
    }
}

/// Explicit ACK vs readback vs persistence vs audio-effect classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationVerificationDto {
    /// A validated `0x51` ACK was received for every planned write.
    pub ack_received: bool,
    /// A fresh simulator readback was performed.
    pub readback_performed: bool,
    /// The fresh simulator readback matched the intended target bytes.
    pub readback_matches: bool,
    /// EEPROM persistence is never verified.
    pub persisted_verified: bool,
    /// DSP audio effect is never verified.
    pub dsp_audio_effect_verified: bool,
    /// No hardware validation has been performed.
    pub hardware_validated: bool,
}

impl OperationVerificationDto {
    /// Construct an operation verification block; persistence/audio/hardware
    /// are always false.
    #[must_use]
    pub const fn new(ack_received: bool, readback_performed: bool, readback_matches: bool) -> Self {
        Self {
            ack_received,
            readback_performed,
            readback_matches,
            persisted_verified: false,
            dsp_audio_effect_verified: false,
            hardware_validated: false,
        }
    }
}

/// One raw block inside a captured snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockSnapshotDto {
    /// Block index inside the bank group.
    pub block: u8,
    /// Raw byte size (`288` for Bank03, `296` for Bank04).
    pub size: usize,
    /// SHA-256 of the raw block bytes.
    pub sha256: String,
    /// Lowercase hex of the raw block bytes.
    pub raw_hex: String,
}

/// Raw bank plus per-block digests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BankSnapshotDto {
    /// Protocol group byte (`0x03` Bank03, `0x04` Bank04).
    pub group: u8,
    /// Total concatenated byte size.
    pub size: usize,
    /// SHA-256 of all concatenated block bytes.
    pub sha256: String,
    /// Blocks in ascending order.
    pub blocks: Vec<BlockSnapshotDto>,
}

/// Raw simulator globals captured with a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlobalsSnapshotDto {
    /// Source label (`simulator-default` or `simulator-live`).
    pub source: String,
    /// Always `true`: globals are not a device capture.
    pub not_device_capture: bool,
    /// Raw 24-byte G0/G1/G2 hex.
    pub raw_hex: String,
    /// Byte length (24).
    pub size: usize,
    /// SHA-256 of the raw globals bytes.
    pub sha256: String,
}

/// Device identity metadata captured on snapshots and presets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotIdentityDto {
    /// Formatted USB identity (`0483:5750`).
    pub identity: String,
    /// Numeric vendor ID.
    pub vendor_id: Option<u16>,
    /// Numeric product ID.
    pub product_id: Option<u16>,
    /// Verified firmware version string.
    pub firmware: String,
    /// Simulator serial marker.
    pub serial: String,
    /// Device/preset mode; always `null` (unknown).
    pub mode: Option<u8>,
    /// Literal mode status (`unknown`).
    pub mode_status: String,
}

/// Snapshot digests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDigestsDto {
    /// SHA-256 of concatenated Bank03 bytes.
    pub bank03_sha256: String,
    /// SHA-256 of concatenated Bank04 bytes.
    pub bank04_sha256: String,
    /// SHA-256 of the 24-byte globals blob.
    pub globals_sha256: String,
    /// Canonical content digest (also the snapshot id suffix).
    pub snapshot_digest: String,
}

/// Response of `studio_snapshot_capture`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDto {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Content-addressed snapshot identifier (`snap_<hex>`).
    pub snapshot_id: String,
    /// Capture time in Unix epoch milliseconds.
    pub captured_at: u64,
    /// Source label (`simulator`).
    pub source: String,
    /// Snapshot schema version.
    pub schema_version: u32,
    /// Protocol schema version.
    pub protocol_version: u32,
    /// Fixture bundle source label.
    pub fixture_source: String,
    /// Device identity/firmware metadata.
    pub identity: SnapshotIdentityDto,
    /// Fixture provenance metadata (hashes and repository-relative names).
    pub fixtures: Vec<FixtureInfo>,
    /// Raw Bank03 (diagnostic, read-only) blocks and digests.
    pub bank03: BankSnapshotDto,
    /// Raw Bank04 live blocks and digests.
    pub bank04: BankSnapshotDto,
    /// Raw simulator globals.
    pub globals: GlobalsSnapshotDto,
    /// Convenience digests.
    pub digests: SnapshotDigestsDto,
    /// Operator warnings.
    pub warnings: Vec<String>,
    /// Scope limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: SafetyFlagsDto,
}

/// Fixture provenance stored on a preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresetProvenanceDto {
    /// Fixture bundle source label.
    pub fixture_source: String,
    /// Fixture hashes/provenance metadata.
    pub fixtures: Vec<FixtureInfo>,
}

/// Raw block snapshot payload stored inside a preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresetSnapshotDto {
    /// Raw Bank03 blocks.
    pub bank03: BankSnapshotDto,
    /// Raw Bank04 blocks.
    pub bank04: BankSnapshotDto,
    /// Raw globals bytes.
    pub globals: GlobalsSnapshotDto,
}

/// Typed decoded fields stored inside a preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresetTypedFieldsDto {
    /// Per-channel decoded summaries using core codecs.
    pub channels: Vec<ChannelSummaryDto>,
    /// Explanatory note about typed field limitations.
    pub note: String,
}

/// Immutable versioned local preset record (persisted as one JSON file).
///
/// `deny_unknown_fields` keeps the versioned schema strict: unknown fields
/// (including future fields without a schema-version bump) are rejected by the
/// preset store instead of being silently ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresetRecordDto {
    /// Record schema version.
    pub schema_version: u32,
    /// Record kind discriminator (`zac009.preset.v1`).
    pub record_kind: String,
    /// Protocol schema version.
    pub protocol_version: u32,
    /// Unique immutable preset identifier (`[A-Za-z0-9_-]+`).
    pub preset_id: String,
    /// Series identifier shared by successive saves with the same name.
    pub series_id: String,
    /// Monotonic version number within the series (starts at 1).
    pub version: u32,
    /// Operator-provided preset name.
    pub name: String,
    /// Optional operator description.
    pub description: Option<String>,
    /// Creation time in Unix epoch milliseconds.
    pub created_at: u64,
    /// Source label (`simulator`).
    pub source: String,
    /// Device identity/firmware metadata (mode unknown).
    pub identity: SnapshotIdentityDto,
    /// Fixture provenance.
    pub provenance: PresetProvenanceDto,
    /// Snapshot identifier used as the raw byte source.
    pub source_snapshot_id: String,
    /// Capture time of the source snapshot in Unix epoch milliseconds.
    pub source_captured_at: u64,
    /// Raw bank snapshot bytes.
    pub snapshot: PresetSnapshotDto,
    /// Typed decoded fields.
    pub typed_fields: PresetTypedFieldsDto,
    /// Warnings captured with the preset.
    pub warnings: Vec<String>,
    /// Scope limitations captured with the preset.
    pub limitations: Vec<String>,
}

/// Response wrapper for `studio_preset_save` / `studio_preset_get`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetResponse {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Local library operation (not a device write).
    pub local_library_operation: bool,
    /// Always `false`: preset save/get never writes to the device.
    pub device_write: bool,
    /// The immutable preset record.
    pub preset: PresetRecordDto,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: SafetyFlagsDto,
}

/// Concise preset list entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetSummaryDto {
    /// Preset identifier.
    pub preset_id: String,
    /// Series identifier.
    pub series_id: String,
    /// Version number within the series.
    pub version: u32,
    /// Preset name.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Creation time in Unix epoch milliseconds.
    pub created_at: u64,
    /// Schema version.
    pub schema_version: u32,
    /// Record kind discriminator.
    pub record_kind: String,
    /// Source label.
    pub source: String,
    /// Device identity string.
    pub device_identity: String,
    /// Firmware string.
    pub firmware: String,
    /// Mode (always `null`).
    pub mode: Option<u8>,
    /// Mode status (`unknown`).
    pub mode_status: String,
    /// Source snapshot identifier.
    pub source_snapshot_id: String,
    /// Bank03 digest.
    pub bank03_sha256: String,
    /// Bank04 digest.
    pub bank04_sha256: String,
    /// Globals digest.
    pub globals_sha256: String,
}

/// One unreadable/invalid preset file reported by list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetFileErrorDto {
    /// File name (basename only; never an absolute path).
    pub file: String,
    /// Stable reason label.
    pub reason: String,
    /// Static, path-free message.
    pub message: String,
}

/// Response of `studio_presets_list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetListResponse {
    /// Always `true` when listing completed.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Local library operation.
    pub local_library_operation: bool,
    /// Always `false`: listing never writes to the device.
    pub device_write: bool,
    /// Valid preset summaries sorted by creation id/name/version.
    pub presets: Vec<PresetSummaryDto>,
    /// Bad/corrupted files skipped with a report.
    pub errors: Vec<PresetFileErrorDto>,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: SafetyFlagsDto,
}

/// Response of `studio_preset_delete`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetDeleteResponse {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Local library operation.
    pub local_library_operation: bool,
    /// Always `false`: deleting a local file never writes to the device.
    pub device_write: bool,
    /// Deleted preset id.
    pub deleted_preset_id: String,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: SafetyFlagsDto,
}

/// Metadata attached to a snapshot loaded from a local preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetLoadedMetadataDto {
    /// Source preset identifier.
    pub preset_id: String,
    /// Source preset series identifier.
    pub series_id: String,
    /// Source preset version within its series.
    pub version: u32,
    /// Source preset display name.
    pub name: String,
    /// Source preset creation time in Unix epoch milliseconds.
    pub created_at: u64,
    /// Source label recorded on the preset (`simulator`).
    pub source: String,
    /// Device identity/firmware metadata stored on the preset (mode unknown).
    pub identity: SnapshotIdentityDto,
    /// Fixture source label recorded on the preset.
    pub fixture_source: String,
    /// Original source snapshot id recorded when the preset was saved.
    pub source_snapshot_id: String,
    /// Original source snapshot capture time in Unix epoch milliseconds.
    pub source_captured_at: u64,
    /// Preset record schema version.
    pub schema_version: u32,
    /// Preset protocol schema version.
    pub protocol_version: u32,
    /// Bank03 SHA-256 recorded on the preset.
    pub bank03_sha256: String,
    /// Bank04 SHA-256 recorded on the preset.
    pub bank04_sha256: String,
    /// Globals SHA-256 recorded on the preset.
    pub globals_sha256: String,
    /// Recomputed content digest used as the registered snapshot id suffix.
    pub snapshot_digest: String,
}

/// Response of `studio_preset_load_snapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetLoadSnapshotResponse {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Local library/registry operation (not a device write).
    pub local_library_operation: bool,
    /// Always `false`: loading a preset snapshot never writes to the device.
    pub device_write: bool,
    /// Always `true`: snapshot came from a local preset file.
    pub loaded_from_preset: bool,
    /// Source preset identifier.
    pub preset_id: String,
    /// Registered in-memory snapshot identifier usable by `studio_plan_restore`.
    pub snapshot_id: String,
    /// Snapshot metadata/provenance (path-free).
    pub metadata: PresetLoadedMetadataDto,
    /// Warnings (integrity revalidation, registry reuse, provenance).
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: SafetyFlagsDto,
}

/// Request for `studio_preset_save`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresetSaveRequest {
    /// Preset name (trimmed, non-empty, bounded).
    pub name: String,
    /// Optional description (bounded).
    #[serde(default)]
    pub description: Option<String>,
    /// Existing in-memory snapshot id; absent captures current simulator state.
    #[serde(default)]
    pub snapshot_id: Option<String>,
}

/// Request for `studio_preset_get` / `studio_preset_delete`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresetIdRequest {
    /// Preset identifier (`[A-Za-z0-9_-]+`).
    pub preset_id: String,
}

/// One side of a compare request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompareSourceRequest {
    /// Local preset id.
    #[serde(default)]
    pub preset_id: Option<String>,
    /// In-memory snapshot id.
    #[serde(default)]
    pub snapshot_id: Option<String>,
    /// Capture current simulator state as this side.
    #[serde(default)]
    pub current: Option<bool>,
}

/// Request for `studio_compare`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompareRequest {
    /// Base reference.
    pub base: CompareSourceRequest,
    /// Target reference.
    pub target: CompareSourceRequest,
}

/// One resolved compare reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareReferenceDto {
    /// `preset`, `snapshot` or `current`.
    pub kind: String,
    /// Preset/snapshot id when applicable.
    pub id: Option<String>,
    /// Preset name when applicable.
    pub name: Option<String>,
    /// Preset creation or snapshot capture time in Unix epoch milliseconds.
    pub captured_at: Option<u64>,
    /// Source label.
    pub source: String,
    /// Device identity string.
    pub device_identity: String,
    /// Numeric vendor id.
    pub vendor_id: Option<u16>,
    /// Numeric product id.
    pub product_id: Option<u16>,
    /// Firmware string.
    pub firmware: String,
    /// Serial string.
    pub serial: String,
    /// Mode (always `null`).
    pub mode: Option<u8>,
    /// Mode status.
    pub mode_status: String,
    /// Fixture source label.
    pub fixture_source: String,
    /// Bank03 digest.
    pub bank03_sha256: String,
    /// Bank04 digest.
    pub bank04_sha256: String,
    /// Globals digest.
    pub globals_sha256: String,
}

/// One differing byte between two records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareByteDiffDto {
    /// Byte offset inside the target record (`0..=7`).
    pub record_offset: u8,
    /// Byte offset inside the Bank04 block.
    pub block_offset: usize,
    /// Base byte.
    pub base: u8,
    /// Target byte.
    pub target: u8,
}

/// One decoded field difference (typed codec summary).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodedFieldDiffDto {
    /// Field label.
    pub field: String,
    /// ADR-0003 evidence class.
    pub evidence_class: String,
    /// Base rendered value.
    pub base: String,
    /// Target rendered value.
    pub target: String,
}

/// Difference for one 8-byte record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareRecordDto {
    /// Record index `0..=36`.
    pub record: u8,
    /// Record kind label (`peq`, `output`, `crossover`, `routing`, `unknown`).
    pub kind: String,
    /// Base raw record hex.
    pub base_raw_hex: String,
    /// Target raw record hex.
    pub target_raw_hex: String,
    /// Exact byte differences.
    pub byte_diffs: Vec<CompareByteDiffDto>,
    /// Decoded field summary differences.
    pub decoded_diff: Vec<DecodedFieldDiffDto>,
}

/// Per-channel compare detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareChannelDto {
    /// Public channel label.
    pub channel: String,
    /// Public channel number.
    pub channel_number: u8,
    /// Bank04 block index.
    pub block_index: u8,
    /// Base block SHA-256.
    pub block_sha256_base: String,
    /// Target block SHA-256.
    pub block_sha256_target: String,
    /// Count of unchanged records.
    pub unchanged_record_count: u32,
    /// Count of changed records.
    pub changed_record_count: u32,
    /// Changed records only.
    pub changed_records: Vec<CompareRecordDto>,
}

/// Response of `studio_compare`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareResponse {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Compare never writes to the device.
    pub read_only_operation: bool,
    /// Base reference.
    pub base: CompareReferenceDto,
    /// Target reference.
    pub target: CompareReferenceDto,
    /// Metadata mismatch warnings (identity/firmware/mode unknown).
    pub metadata_warnings: Vec<String>,
    /// Whether Bank03 bytes are equal.
    pub bank03_equal: bool,
    /// Whether globals bytes are equal.
    pub globals_equal: bool,
    /// Total records compared (`370`).
    pub total_records: u32,
    /// Count of unchanged records.
    pub unchanged_records: u32,
    /// Count of changed records.
    pub changed_records: u32,
    /// Per-channel details.
    pub channels: Vec<CompareChannelDto>,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: SafetyFlagsDto,
}

/// One PEQ band typed change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeqBandChangeRequest {
    /// Band index `0..=30` (record `r00..r30`).
    pub band: u8,
    /// Optional frequency in Hz (`20..=20000`).
    #[serde(default)]
    pub freq_hz: Option<u16>,
    /// Optional gain raw (`0..=1200`).
    #[serde(default)]
    pub gain_raw: Option<u16>,
    /// Optional bandwidth raw (`0..=1000`).
    #[serde(default)]
    pub bandwidth_raw: Option<u16>,
}

/// One routing lane typed change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoutingLaneChangeRequest {
    /// Lane index `0..=7`.
    pub lane: u8,
    /// Lane raw value; only `0` (`0x00`) and `100` (`0x64`) are accepted.
    pub value: u8,
}

/// Typed crossover frequency changes (`r32` frequency words only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CrossoverChangeRequest {
    /// Optional HPF frequency in Hz (`1..=20000`).
    #[serde(default)]
    pub hpf_frequency_hz: Option<u16>,
    /// Optional LPF frequency in Hz (`1..=20000`).
    #[serde(default)]
    pub lpf_frequency_hz: Option<u16>,
}

/// Typed time-alignment change (`r31` time word only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimeAlignmentChangeRequest {
    /// Time-alignment raw word; policy allows only `{0, 5, 10, 20}`.
    pub time_raw: u16,
}

/// Narrow typed change set for one channel block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSetRequest {
    /// PEQ band changes (`r00..r30` bytes 0..5 only).
    #[serde(default)]
    pub peq_bands: Option<Vec<PeqBandChangeRequest>>,
    /// Routing lane changes (`r33` conservative lanes only).
    #[serde(default)]
    pub routing_lanes: Option<Vec<RoutingLaneChangeRequest>>,
    /// Crossover frequency changes (`r32` frequency words only).
    #[serde(default)]
    pub crossover: Option<CrossoverChangeRequest>,
    /// Time-alignment change (`r31` time word only).
    #[serde(default)]
    pub time_alignment: Option<TimeAlignmentChangeRequest>,
}

/// Request for `studio_plan_apply`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyPlanRequest {
    /// Target channel `H1..H10` (only this channel is edited).
    pub channel: String,
    /// Typed change set for that channel.
    pub changes: ChangeSetRequest,
}

/// Request for `studio_plan_restore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanRestoreRequest {
    /// In-memory snapshot id to restore toward.
    pub snapshot_id: String,
}

/// Request for `studio_execute_plan` / `studio_execute_restore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutePlanRequest {
    /// Plan id created by `studio_plan_apply` / `studio_plan_restore`.
    pub plan_id: String,
    /// Explicit confirmation value; must equal `planId`.
    #[serde(default)]
    pub confirm_plan_id: Option<String>,
}

/// Request for `studio_verify_state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifyStateRequest {
    /// Verify against an in-memory snapshot.
    #[serde(default)]
    pub snapshot_id: Option<String>,
    /// Verify against an apply/restore plan's intended target.
    #[serde(default)]
    pub plan_id: Option<String>,
}

/// One differing byte from a plan/readback or verify comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ByteDiffDto {
    /// Byte offset inside the 8-byte record.
    pub record_offset: u8,
    /// Byte offset inside the 296-byte block.
    pub block_offset: usize,
    /// Predecessor/expected byte.
    pub predecessor: u8,
    /// Proposed/actual byte.
    pub proposed: u8,
}

/// One planned record write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedWriteDto {
    /// Bank04 block index.
    pub block: u8,
    /// Record index `0..=36`.
    pub record: u8,
    /// Record kind label.
    pub kind: String,
    /// Predecessor 8-byte record hex.
    pub predecessor_hex: String,
    /// Proposed 8-byte record hex.
    pub proposed_hex: String,
    /// Exact byte-level record diff.
    pub byte_diffs: Vec<ByteDiffDto>,
    /// Evidence class of the mutation.
    pub evidence_class: String,
    /// Narrow evidence scope.
    pub evidence_scope: String,
    /// Risk label.
    pub risk: String,
}

/// Plan digest bindings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanDigestsDto {
    /// Hash of session identity binding.
    pub session_digest: String,
    /// Hash of current full simulator state at planning.
    pub state_digest: String,
    /// Apply: target block SHA-256 before. Restore: Bank04 SHA-256 before.
    pub predecessor_digest: String,
    /// Apply: target block SHA-256 after. Restore: snapshot Bank04 SHA-256.
    pub target_digest: String,
    /// Canonical full-state digest expected after applying the plan.
    pub target_snapshot_digest: String,
}

/// Response of `studio_plan_apply` / `studio_plan_restore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanResponse {
    /// Always `true` when planning completed (even if not approved).
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Plan identifier.
    pub plan_id: String,
    /// `apply` or `restore`.
    pub plan_kind: String,
    /// Whether the plan may be executed.
    pub approved_to_apply: bool,
    /// Always `true`: explicit confirmation is required.
    pub confirmation_required: bool,
    /// The exact `confirmPlanId` value required on execution.
    pub confirmation_value: String,
    /// Wall-clock expiry in Unix epoch milliseconds.
    pub expires_at: u64,
    /// Target channel for apply plans; `null` for restore.
    pub channel: Option<String>,
    /// Target channel number for apply plans.
    pub channel_number: Option<u8>,
    /// Target block index for apply plans.
    pub block_index: Option<u8>,
    /// Source snapshot id for restore plans.
    pub source_snapshot_id: Option<String>,
    /// Binding digests.
    pub digests: PlanDigestsDto,
    /// Exact per-record writes (empty when no effective changes).
    pub writes: Vec<PlannedWriteDto>,
    /// Number of planned record writes.
    pub write_count: u32,
    /// Always `0`: planning performs no writes.
    pub writes_attempted: u32,
    /// Always `false`: planning performs no writes.
    pub writes_performed: bool,
    /// Always `0`: planning sends no A1 frames.
    pub a1_frames: u32,
    /// A2 read frames used during planning.
    pub a2_frames: u32,
    /// Always `false`: dry-run only.
    pub performs_writes: bool,
    /// Metadata mismatch warnings (restore identity/firmware/mode).
    pub metadata_warnings: Vec<String>,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: SafetyFlagsDto,
}

/// Per-record execution outcome for apply/restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordExecutionDto {
    /// Bank04 block index.
    pub block: u8,
    /// Record index.
    pub record: u8,
    /// Record kind label.
    pub kind: String,
    /// Stable status label.
    pub status: String,
    /// Validated ACK received for this record write.
    pub ack_received: bool,
    /// A full-block readback was performed for this record.
    pub readback_performed: bool,
    /// The readback matched the expected block.
    pub readback_matches: bool,
    /// Stable error code when the record did not complete.
    pub error_code: Option<String>,
    /// Path-free error message when the record did not complete.
    pub message: Option<String>,
}

/// Structured failure summary for execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteFailureDto {
    /// Stable error code.
    pub code: String,
    /// Path-free message.
    pub message: String,
    /// Target block.
    pub block: u8,
    /// Target record.
    pub record: u8,
    /// Failure stage (`send`, `ack-receive`, `precondition`, ...).
    pub stage: Option<String>,
    /// Whether the core session latched write-unknown state.
    pub write_state_unknown: bool,
    /// Whether ACK was received before failure.
    pub ack_received: bool,
    /// Whether readback matched before failure.
    pub readback_matches: bool,
}

/// Per-block readback digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockDigestDto {
    /// Block index.
    pub block: u8,
    /// SHA-256 of the read block bytes.
    pub sha256: String,
    /// Whether the block matches the expected target block.
    pub matches: bool,
}

/// One differing byte in a verify/readback diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyByteDiffDto {
    /// Byte offset inside the record.
    pub record_offset: u8,
    /// Byte offset inside the 296-byte block.
    pub block_offset: usize,
    /// Expected byte.
    pub expected: u8,
    /// Actual byte.
    pub actual: u8,
}

/// One differing record in a verify/readback diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyRecordDiffDto {
    /// Block index.
    pub block: u8,
    /// Record index.
    pub record: u8,
    /// Record kind label.
    pub kind: String,
    /// Expected record hex.
    pub expected_hex: String,
    /// Actual record hex.
    pub actual_hex: String,
    /// Byte-level differences.
    pub byte_diffs: Vec<VerifyByteDiffDto>,
}

/// Fresh readback verification block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadbackVerificationDto {
    /// Whether the readback completed.
    pub performed: bool,
    /// Whether the final live Bank04 bytes equal the intent.
    pub matches: bool,
    /// SHA-256 of the expected target Bank04 bytes.
    pub expected_bank04_sha256: String,
    /// SHA-256 of the read-back Bank04 bytes.
    pub actual_bank04_sha256: String,
    /// Per-block digests/matches.
    pub blocks: Vec<BlockDigestDto>,
    /// Record-level mismatches (empty on exact match).
    pub mismatches: Vec<VerifyRecordDiffDto>,
}

/// Response of `studio_execute_plan` / `studio_execute_restore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutePlanResponse {
    /// `true` only when every planned record applied and readback matched.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Plan identifier.
    pub plan_id: String,
    /// `apply` or `restore`.
    pub plan_kind: String,
    /// `applied`, `restored`, `partial`, `unknown_after_write`, or
    /// `failed_before_write`.
    pub result: String,
    /// Backup snapshot captured before any write attempt.
    pub backup_snapshot_id: String,
    /// Bank04 digest of the backup snapshot.
    pub backup_bank04_sha256: String,
    /// Expected target Bank04 digest.
    pub target_bank04_sha256: String,
    /// Number of record write operations attempted.
    pub writes_attempted: u32,
    /// `writesPerformed == (a1Frames > 0)`.
    pub writes_performed: bool,
    /// A1 write frames observed in the simulator log for this execution.
    pub a1_frames: u32,
    /// A2 read/verify frames observed for this execution.
    pub a2_frames: u32,
    /// Whether live simulator state differs from pre-execution observed state.
    pub state_mutated: bool,
    /// Whether post-execution state observation succeeded.
    pub state_mutated_observed: bool,
    /// Per-record execution results.
    pub records: Vec<RecordExecutionDto>,
    /// Fresh readback compared against the intended target.
    pub readback_verification: ReadbackVerificationDto,
    /// First failure, if any.
    pub failure: Option<ExecuteFailureDto>,
    /// Explicit ACK/readback/persistence/audio-effect verification classes.
    pub verification: OperationVerificationDto,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
}

/// Verify target descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyTargetDto {
    /// `snapshot` or `plan`.
    pub kind: String,
    /// Target id.
    pub id: String,
    /// Target Bank04 SHA-256.
    pub bank04_sha256: String,
}

/// Response of `studio_verify_state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyStateResponse {
    /// Always `true` when verification completed.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Whether fresh simulator readback matches the target.
    pub matched: bool,
    /// Target descriptor.
    pub target: VerifyTargetDto,
    /// SHA-256 of fresh read-back Bank04 bytes.
    pub readback_bank04_sha256: String,
    /// Per-block readback digests/matches.
    pub blocks: Vec<BlockDigestDto>,
    /// Record-level differences.
    pub diffs: Vec<VerifyRecordDiffDto>,
    /// Count of matching records.
    pub matched_records: u32,
    /// Count of mismatched records.
    pub mismatched_records: u32,
    /// Always `0`: verification never writes.
    pub writes_attempted: u32,
    /// Always `false`: verification never writes.
    pub writes_performed: bool,
    /// Always `0`: verification sends no A1 frames.
    pub a1_frames: u32,
    /// A2 read frames used by verification.
    pub a2_frames: u32,
    /// Always `false`: verification never mutates state.
    pub state_mutated: bool,
    /// Explicit ACK/readback/persistence/audio-effect classes.
    pub verification: OperationVerificationDto,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
}

/// Request for `studio_lifecycle_invalidate` (P5-02).
///
/// The frontend fires this on suspend/hidden/disconnect so every pending
/// dry-run plan from the previous lifecycle generation is stale and can
/// never execute. `deny_unknown_fields` keeps malformed bodies a structured
/// `invalid_request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LifecycleInvalidateRequest {
    /// Lifecycle trigger: `hidden`, `pagehide`, `blur`, or `disconnect`.
    /// Unknown values are rejected by the command layer.
    pub reason: String,
}

/// Response for `studio_lifecycle_invalidate` (P5-02). Zero writes, zero
/// simulator reads: only the lifecycle generation advances.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleInvalidateResponse {
    /// Always `true`.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label.
    pub transport: String,
    /// Echoed lifecycle trigger.
    pub reason: String,
    /// New lifecycle generation; pending plans from older generations are
    /// stale.
    pub lifecycle_generation: u64,
    /// Number of unconsumed pending plans invalidated by this bump.
    pub invalidated_pending: u64,
    /// Always `false`: invalidation never writes.
    pub writes_performed: bool,
    /// Always `0`: invalidation sends no A1 write frames.
    pub a1_frames: u32,
    /// A2 read frames observed (always `0`: invalidation performs no reads).
    pub a2_frames: u32,
    /// Explicit non-proof safety flags (always false).
    pub verification: SafetyFlagsDto,
}
