//! Typed DTOs returned by the ZAC Studio Tauri command boundary.
//!
//! All structs serialize with `camelCase` field names to match the explicit
//! TypeScript interfaces in `src/api/types.ts`. The JSON shape is pinned by
//! the contract goldens under `apps/studio/contracts/` and the Rust contract
//! tests in `tests/contracts.rs`.
//!
//! Naming is intentionally explicit: no boolean here claims ACK-as-persistence,
//! DSP audio effect or hardware validation. The `VerificationFlags` fields are
//! always `false` in this scaffold.

use serde::{Deserialize, Serialize};

/// Version of the frontend/backend command contract (`studio.v1`).
pub const STUDIO_CONTRACT_VERSION: u32 = 1;
/// Application version reported by the backend (matches `package.json`).
pub const STUDIO_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Structured command error serialized to the frontend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioError {
    /// Stable machine-readable error code.
    pub code: String,
    /// Human-readable, host-path-free message.
    pub message: String,
    /// Optional bounded details (never absolute host paths).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

/// Explicit non-proof flags. Values are always `false` in this scaffold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationFlags {
    /// EEPROM persistence is never verified from ACK or RAM readback.
    pub persisted_verified: bool,
    /// DSP audio effect is never verified from simulated reads.
    pub dsp_effect_verified: bool,
    /// No hardware validation has been performed (H1/H2 unauthorized).
    pub hardware_validated: bool,
}

impl VerificationFlags {
    /// All verification flags false: simulator reads prove neither audio
    /// effect nor persistence nor hardware behavior.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            persisted_verified: false,
            dsp_effect_verified: false,
            hardware_validated: false,
        }
    }
}

/// Simulator device identity and read-only state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// Formatted USB identity (`0483:5750`).
    pub identity: String,
    /// Numeric vendor ID (never used to open hardware here).
    pub vendor_id: Option<u16>,
    /// Numeric product ID (never used to open hardware here).
    pub product_id: Option<u16>,
    /// Verified firmware version string (`MLPH-EV1.03`).
    pub firmware: String,
    /// Serial marker (`ZAC009-SIMULATOR`).
    pub serial: String,
    /// Coarse session/connection state (`ready`, `faulted`, `closed`, ...).
    pub state: String,
    /// Device/preset mode; intentionally `null` because it is unknown.
    pub mode: Option<u8>,
    /// Literal status label for the unknown mode (`unknown`).
    pub mode_status: String,
    /// Whether the session is read-only.
    pub read_only: bool,
    /// Write-policy label (`read-only`).
    pub write_policy: String,
}

/// Provenance metadata for one loaded tracked fixture (no host paths).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureInfo {
    /// Repository-relative fixture path (`python-zac009/export-01/bank-03.bin`).
    pub name: String,
    /// SHA-256 computed from the validated fixture bytes.
    pub sha256: String,
    /// Manifest SHA-256 that was verified.
    pub expected_sha256: String,
    /// Validated byte size.
    pub size: usize,
    /// ADR-0003 evidence class from the fixture manifest.
    pub evidence_class: String,
    /// Fixture manifest mode label (not a runtime device mode claim).
    pub mode: u8,
    /// Manifest firmware version.
    pub firmware_version: String,
    /// Manifest provenance citation.
    pub provenance: String,
    /// Manifest limitations.
    pub limitations: String,
}

/// Simulator default globals metadata (clearly not a device capture).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsInfo {
    /// `simulator-default`.
    pub source: String,
    /// Always `true`: these bytes are simulator defaults, not a capture.
    pub not_device_capture: bool,
    /// Raw 24-byte G0/G1/G2 hex.
    pub raw_hex: String,
    /// Byte length.
    pub size: usize,
    /// SHA-256 of the raw globals bytes.
    pub sha256: String,
    /// Explanatory note.
    pub note: String,
}

/// Protocol and version metadata for the simulator session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolInfo {
    /// Human-readable protocol label.
    pub name: String,
    /// One transport message is one 64-byte report.
    pub report_size: usize,
    /// Framing note.
    pub framing: String,
    /// Expected firmware version.
    pub expected_firmware: String,
    /// Expected USB identity string.
    pub expected_identity: String,
    /// Whether the session-verified firmware equals the expected version.
    pub firmware_matches_expected: bool,
    /// Whether the simulator identity matches the expected `0483:5750`.
    pub identity_matches_expected: bool,
    /// Whether `Session::open` verified the exact version reply.
    pub session_version_verified: bool,
}

/// Response of `studio_connection`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionResponse {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator; always `true` in this scaffold.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Whether the backend session is read-only (always `true`).
    pub read_only: bool,
    /// Backend/application version.
    pub app_version: String,
    /// Command contract version.
    pub contract_version: u32,
    /// Fixture bundle source label (`default-export-01`).
    pub fixture_source: String,
    /// Simulated device information.
    pub device: DeviceInfo,
    /// Loaded fixture provenance metadata.
    pub fixtures: Vec<FixtureInfo>,
    /// Simulator default globals metadata.
    pub globals: GlobalsInfo,
    /// Protocol/version information.
    pub protocol: ProtocolInfo,
    /// Explicit non-proof flags (all false).
    pub verification: VerificationFlags,
    /// Warnings shown to the operator.
    pub warnings: Vec<String>,
    /// Scope limitations shown to the operator.
    pub limitations: Vec<String>,
}

/// Session health summary in diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    /// Active write policy (`read-only`).
    pub write_policy: String,
    /// Whether the exact firmware version was verified at open.
    pub verified: bool,
    /// Whether a prior transaction failure latched the session.
    pub faulted: bool,
    /// Whether the session was closed.
    pub closed: bool,
    /// Whether the device identity matched expected `0483:5750`.
    pub device_identity_matches: bool,
    /// Write-recovery state label (`clear`).
    pub write_recovery_state: String,
    /// Always `false`.
    pub dsp_effect_verified: bool,
    /// Always `false`.
    pub persisted_verified: bool,
    /// Number of channel read calls served since app start.
    pub read_calls: u64,
}

/// Evidence vocabulary summary for diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSummary {
    /// Source of the vocabulary (ADR-0003 / core evidence module).
    pub source: String,
    /// Ordered core evidence classes.
    pub classes: Vec<String>,
    /// Auxiliary markers that are not hardware evidence classes.
    pub auxiliary_markers: Vec<String>,
    /// Note about `SYNTHETIC` not being a device evidence class.
    pub note: String,
}

/// Response of `studio_diagnostics`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsResponse {
    /// Always `true` (diagnostics itself succeeded).
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Backend read-only status.
    pub read_only: bool,
    /// Backend/application version.
    pub app_version: String,
    /// Command contract version.
    pub contract_version: u32,
    /// Whether the read-only simulator service is ready.
    pub service_ready: bool,
    /// Failure that prevented service readiness, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<StudioError>,
    /// Device summary when the session is open.
    pub device: Option<DeviceInfo>,
    /// Session summary when the session is open.
    pub session: Option<SessionInfo>,
    /// Loaded fixture metadata (never host paths).
    pub fixtures: Vec<FixtureInfo>,
    /// Fixture bundle source label.
    pub fixture_source: String,
    /// Default globals metadata when ready.
    pub globals: Option<GlobalsInfo>,
    /// Evidence vocabulary summary.
    pub evidence: EvidenceSummary,
    /// Unsupported / out-of-scope capabilities.
    pub unsupported: Vec<String>,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: VerificationFlags,
    /// Always `false`: no hardware access path exists in this app.
    pub hardware_access: bool,
    /// Always `false`: no network access path exists in this app.
    pub network_access: bool,
    /// Always `false`: no persistence/write path exists in this app.
    pub persistence_enabled: bool,
}

/// One raw 8-byte record of a Bank04 block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRecordDto {
    /// Record index `0..=36`.
    pub record: u8,
    /// Byte offset within the 296-byte block.
    pub offset: usize,
    /// Raw 8-byte record hex.
    pub raw_hex: String,
    /// Record kind label (`peq`, `output`, `crossover`, `routing`, `unknown`).
    pub kind: String,
}

/// Decoded r31 enable byte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputEnableDto {
    /// Raw byte.
    pub raw: u8,
    /// Hex byte (`0x00` style).
    pub raw_hex: String,
    /// Decoded boolean for `0x00`/`0x01` only; `null` otherwise.
    pub enabled: Option<bool>,
    /// Legacy display string.
    pub legacy_display: String,
    /// Whether raw is within runtime-tested values `0x00`/`0x01`.
    pub within_verified_values: bool,
    /// Evidence class label.
    pub evidence_class: String,
}

/// Decoded r31 polarity byte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputPolarityDto {
    /// Raw byte.
    pub raw: u8,
    /// Hex byte.
    pub raw_hex: String,
    /// Decoded inversion for `0`/`1` only; `null` otherwise.
    pub inverted: Option<bool>,
    /// Core label (`Normal`, `Reverse`, `UNKNOWN`).
    pub label: String,
    /// Legacy SDK label when raw is `0`/`1`.
    pub legacy_sdk_label: Option<String>,
    /// Whether raw is within runtime-tested values `0`/`1`.
    pub within_verified_values: bool,
    /// Evidence class label.
    pub evidence_class: String,
}

/// Decoded r31 output gain word.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputGainDto {
    /// Raw u16.
    pub raw: u16,
    /// `(raw - 600) / 10`, rounded to 2 decimals.
    pub gain_db: f64,
    /// `raw / 10`, rounded to 2 decimals.
    pub panel_level: f64,
    /// Whether raw is inside the verified window `480..=600`.
    pub in_verified_window: bool,
    /// Evidence class label.
    pub evidence_class: String,
    /// Verified policy window minimum raw.
    pub verified_window_min: u16,
    /// Verified policy window maximum raw.
    pub verified_window_max: u16,
}

/// Decoded r31 time-alignment word with both hypotheses kept separate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputTimeDto {
    /// Raw u16.
    pub raw: u16,
    /// Whether raw is one of the H3-tested values `0/5/10/20`.
    pub runtime_verified_value: bool,
    /// Provisional 48 kHz encoding delay in seconds.
    pub inferred_delay_seconds: f64,
    /// Provisional 48 kHz encoding delay in ms.
    pub inferred_delay_ms: f64,
    /// Provisional 48 kHz encoding delay in us.
    pub inferred_delay_us: f64,
    /// DCP680 formatter hypothesis milliseconds.
    pub dcp680_hypothesis_ms: f64,
    /// DCP680 formatter display string.
    pub dcp680_display: String,
    /// DCP680 hypothesis text.
    pub dcp680_hypothesis: String,
    /// Legacy confidence string.
    pub dcp680_legacy_confidence: String,
    /// DCP680 hypothesis evidence class.
    pub dcp680_evidence_class: String,
    /// Functional evidence class.
    pub functional_evidence_class: String,
    /// Encoding evidence class.
    pub encoding_evidence_class: String,
    /// Max-delay evidence class.
    pub max_delay_evidence_class: String,
    /// Persistence evidence class.
    pub persistence_evidence_class: String,
    /// Runtime-tested raw values.
    pub tested_safe_raw_values: Vec<u32>,
}

/// Unknown r31 bytes 6..7 preserved and never exposed as EQ controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputUnknownBytesDto {
    /// Raw byte 6.
    pub eq_on_raw: u8,
    /// Byte 6 hex.
    pub eq_on_hex: String,
    /// Raw byte 7.
    pub eq_preset_raw: u8,
    /// Byte 7 hex.
    pub eq_preset_hex: String,
    /// Both unknown bytes hex.
    pub hex: String,
    /// Byte 6 evidence class.
    pub eq_on_evidence_class: String,
    /// Byte 7 evidence class.
    pub eq_preset_evidence_class: String,
    /// Explanatory note.
    pub note: String,
}

/// Decoded r31 output record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputRecordDto {
    /// Record index 31.
    pub record: u8,
    /// Byte offset 248.
    pub offset: usize,
    /// Raw record hex.
    pub raw_hex: String,
    /// Enable decode.
    pub enable: OutputEnableDto,
    /// Polarity decode.
    pub polarity: OutputPolarityDto,
    /// Gain decode.
    pub gain: OutputGainDto,
    /// Time-alignment decode.
    pub time: OutputTimeDto,
    /// Preserved unknown bytes.
    pub unknown_bytes: OutputUnknownBytesDto,
}

/// Decoded PEQ frequency word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqFreqDto {
    /// Raw u16.
    pub raw: u16,
    /// Interpreted Hz (INFERRED identity encoding).
    pub hz: u16,
    /// Whether raw was runtime-tested (`775`/`1250`).
    pub runtime_verified_value: bool,
    /// Whether raw is inside the static candidate range `20..=20000`.
    pub in_static_candidate_range: bool,
    /// Functional evidence class.
    pub evidence_class: String,
    /// Encoding evidence class.
    pub encoding_evidence_class: String,
}

/// Decoded PEQ gain word.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqGainDto {
    /// Raw u16.
    pub raw: u16,
    /// `raw * 0.1 - 60.0` dB (INFERRED encoding).
    pub db: f64,
    /// Whether raw was runtime-tested (`540`/`593`).
    pub runtime_verified_value: bool,
    /// Whether raw is inside the software sanity range `0..=1200`.
    pub in_software_range: bool,
    /// Functional evidence class.
    pub evidence_class: String,
    /// Encoding evidence class.
    pub encoding_evidence_class: String,
}

/// Decoded PEQ bandwidth word (octaves, not direct Q).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqBandwidthDto {
    /// Raw u16.
    pub raw: u16,
    /// `raw * 0.01 + 0.05` octaves (INFERRED hypothesis).
    pub octaves: f64,
    /// Encoding status label.
    pub encoding_status: String,
    /// Whether raw was runtime-tested (`112`/`224`).
    pub runtime_verified_value: bool,
    /// Whether raw is inside the software sanity range `0..=1000`.
    pub in_software_range: bool,
    /// Functional evidence class.
    pub evidence_class: String,
    /// Encoding evidence class.
    pub encoding_evidence_class: String,
}

/// Preserved unknown PEQ pad bytes `+6..+7`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqPadDto {
    /// Raw pad bytes hex.
    pub hex: String,
    /// Evidence class label.
    pub evidence_class: String,
}

/// One PEQ band record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqBandDto {
    /// Band/record index `0..=30`.
    pub record: u8,
    /// Byte offset within the block.
    pub offset: usize,
    /// Raw 8-byte record hex.
    pub raw_hex: String,
    /// Frequency decode.
    pub freq: PeqFreqDto,
    /// Gain decode.
    pub gain: PeqGainDto,
    /// Bandwidth decode.
    pub bandwidth: PeqBandwidthDto,
    /// Preserved unknown pad bytes.
    pub pad: PeqPadDto,
    /// Whether this exact band is inside the H3 block 2 r17 verified scope.
    pub runtime_verified_scope: bool,
}

/// Runtime-verified PEQ scope note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqVerifiedScopeDto {
    /// Verified channel.
    pub channel: String,
    /// Verified internal block.
    pub block: u8,
    /// Verified record.
    pub record: u8,
    /// Scope limitation note.
    pub note: String,
}

/// Decoded 31-band PEQ area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqDto {
    /// 31 decoded bands `r00..r30`.
    pub bands: Vec<PeqBandDto>,
    /// Raw `r31..r36` tail bytes hex.
    pub tail_hex: String,
    /// Number of bands (31).
    pub band_count: u8,
    /// Narrow runtime-verified scope.
    pub verified_scope: PeqVerifiedScopeDto,
}

/// Decoded crossover frequency word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossoverFreqDto {
    /// Raw u16.
    pub raw: u16,
    /// Hz value.
    pub hz: u16,
    /// Whether raw was runtime-tested for this side.
    pub runtime_verified_value: bool,
    /// Evidence class label.
    pub evidence_class: String,
}

/// Decoded crossover code byte (type/slope; not a proven ZAC label).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossoverCodeDto {
    /// Raw byte.
    pub raw: u8,
    /// Hex byte.
    pub raw_hex: String,
    /// DCP680 candidate label only.
    pub dcp680_candidate_label: Option<String>,
    /// Evidence class label.
    pub evidence_class: String,
    /// Note.
    pub note: String,
}

/// Decoded r32 crossover record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossoverDto {
    /// Record index 32.
    pub record: u8,
    /// Byte offset 256.
    pub offset: usize,
    /// Raw record hex.
    pub raw_hex: String,
    /// HPF frequency.
    pub hpf_freq: CrossoverFreqDto,
    /// HPF type code (UNKNOWN).
    pub hpf_type: CrossoverCodeDto,
    /// HPF slope/filter code (INFERRED functional only).
    pub hpf_slope: CrossoverCodeDto,
    /// LPF frequency.
    pub lpf_freq: CrossoverFreqDto,
    /// LPF type code (UNKNOWN).
    pub lpf_type: CrossoverCodeDto,
    /// LPF slope/filter code (UNKNOWN).
    pub lpf_slope: CrossoverCodeDto,
    /// Always `false`: crossover toggles are not supported.
    pub toggles_supported: bool,
    /// Explanatory note.
    pub note: String,
}

/// One lane with a raw outside `{0x00, 0x64}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingOutsideDto {
    /// Lane index.
    pub lane: usize,
    /// Raw byte.
    pub raw: u8,
    /// Hex byte.
    pub raw_hex: String,
}

/// One decoded routing lane byte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingLaneDto {
    /// Lane index `0..=7`.
    pub lane: usize,
    /// Raw byte.
    pub raw: u8,
    /// Hex byte.
    pub raw_hex: String,
    /// Percent candidate when raw <= 100.
    pub physical_percent_candidate: Option<f64>,
    /// Whether raw is inside candidate range `0..=100`.
    pub in_candidate_range: bool,
    /// Whether raw is one of the conservative verified values `0x00`/`0x64`.
    pub in_conservative_verified_values: bool,
    /// Unverified parity side hypothesis label.
    pub side_hypothesis: String,
    /// Functional evidence class.
    pub evidence_class: String,
    /// Semantics evidence class.
    pub semantics_evidence_class: String,
}

/// Decoded r33 routing record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingDto {
    /// Record index 33.
    pub record: u8,
    /// Byte offset 264.
    pub offset: usize,
    /// Raw record hex.
    pub raw_hex: String,
    /// Optional output/block index.
    pub output: Option<u8>,
    /// Lanes with raw `0x64`.
    pub active_lanes: Vec<usize>,
    /// Lanes with raw `0x00`.
    pub off_lanes: Vec<usize>,
    /// Lanes outside conservative verified values.
    pub outside_verified_values: Vec<RoutingOutsideDto>,
    /// All 8 lanes.
    pub lanes: Vec<RoutingLaneDto>,
    /// Whether this block is the runtime-verified routing scope (block 7/H8).
    pub runtime_verified_scope: bool,
    /// Hypothesis note.
    pub hypothesis: String,
}

/// Opaque unsupported record (`r34..r36`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnknownRecordDto {
    /// Record index.
    pub record: u8,
    /// Byte offset.
    pub offset: usize,
    /// Raw record hex.
    pub raw_hex: String,
    /// Always `UNKNOWN`.
    pub evidence_class: String,
    /// Always `true`.
    pub read_only: bool,
    /// Explanatory note.
    pub note: String,
}

/// Evidence entry for a decoded field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceEntryDto {
    /// Evidence vocabulary key.
    pub field: String,
    /// Functional evidence class.
    pub evidence_class: String,
    /// Optional separate encoding evidence class.
    pub encoding_evidence_class: Option<String>,
    /// Citation/basis text.
    pub basis: String,
}

/// Response of `studio_read_channel`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelReadResponse {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Backend read-only status.
    pub read_only: bool,
    /// Canonical channel label (`H1`..`H10`).
    pub channel: String,
    /// Public channel number `1..=10`.
    pub channel_number: u8,
    /// Internal Bank04 block index `0..=9`.
    pub block_index: u8,
    /// Bank group byte (4 = Bank04).
    pub group: u8,
    /// Block size in bytes (296).
    pub block_size: usize,
    /// SHA-256 of the raw block bytes.
    pub block_sha256: String,
    /// Full raw block hex (592 chars).
    pub raw_hex: String,
    /// Raw 8-byte records `r00..r36`.
    pub records: Vec<RawRecordDto>,
    /// Decoded output record r31.
    pub output: OutputRecordDto,
    /// Decoded PEQ area r00..r30.
    pub peq: PeqDto,
    /// Decoded crossover record r32.
    pub crossover: CrossoverDto,
    /// Decoded routing record r33.
    pub routing: RoutingDto,
    /// Opaque unknown records r34..r36.
    pub unknown_records: Vec<UnknownRecordDto>,
    /// Evidence entries with classes.
    pub evidence: Vec<EvidenceEntryDto>,
    /// Unsupported/read-only notes.
    pub unsupported: Vec<String>,
    /// Limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: VerificationFlags,
}

/// G0 byte-0 mode/source candidate summary (`label` is always `UNKNOWN`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsG0ModeDto {
    /// Raw byte.
    pub raw: u8,
    /// Hex byte (`0x04` style).
    pub raw_hex: String,
    /// Conservative label (`UNKNOWN`; no source name is invented).
    pub label: String,
    /// Evidence class label.
    pub evidence_class: String,
}

/// G0 byte-2 flags summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsG0FlagsDto {
    /// Raw byte.
    pub raw: u8,
    /// Hex byte.
    pub raw_hex: String,
    /// Bit 0 boot/ready flag.
    pub boot_ready_bit0: bool,
    /// Bit 1 peer status mirror.
    pub peer_status_bit1: bool,
    /// Evidence class label (`VERIFIED_STATIC`).
    pub evidence_class: String,
}

/// Concise G0 summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsG0Dto {
    /// Full 8-byte raw hex.
    pub raw_hex: String,
    /// Byte-0 mode/source candidate (label UNKNOWN).
    pub mode: GlobalsG0ModeDto,
    /// Byte-2 flags.
    pub flags: GlobalsG0FlagsDto,
    /// Unknown bytes `[1, 3, 4, 5, 6, 7]` hex (read-only UNKNOWN).
    pub unknown_bytes_hex: String,
}

/// G1 master-volume word summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsG1LevelDto {
    /// Raw u16 LE.
    pub raw: u16,
    /// Hex word (`0x003c` style).
    pub raw_hex: String,
    /// Panel level candidate (`raw` as float).
    pub panel_level: f64,
    /// `raw - 66` dB approximation.
    pub gain_db_approximation: i32,
    /// True only inside the TEST-009 verified window `48..=66`.
    pub in_runtime_verified_window: bool,
    /// Evidence class label.
    pub evidence_class: String,
}

/// G1 gate byte summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsG1GateDto {
    /// Raw byte.
    pub raw: u8,
    /// Hex byte.
    pub raw_hex: String,
    /// True when nonzero.
    pub open: bool,
    /// Evidence class label (`VERIFIED_STATIC`).
    pub evidence_class: String,
}

/// Concise G1 summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsG1Dto {
    /// Full 8-byte raw hex.
    pub raw_hex: String,
    /// Bytes `0..=1` master-volume word.
    pub level: GlobalsG1LevelDto,
    /// Byte 6 gate.
    pub gate: GlobalsG1GateDto,
    /// Unknown bytes `[2, 3, 4, 5, 7]` hex (read-only UNKNOWN).
    pub unknown_bytes_hex: String,
}

/// Concise G2 summary (opaque UNKNOWN block).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalsG2Dto {
    /// Full 8-byte raw hex.
    pub raw_hex: String,
    /// Evidence class label (`UNKNOWN`).
    pub evidence_class: String,
    /// Explanatory note.
    pub note: String,
}

/// G0/G1/G2 summary in the overview response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewGlobalsDto {
    /// `simulator-default`.
    pub source: String,
    /// Always `true`: defaults, not a captured device read.
    pub not_device_capture: bool,
    /// Full 24-byte raw hex.
    pub raw_hex: String,
    /// Byte size (24).
    pub size: usize,
    /// SHA-256 of the raw globals bytes.
    pub sha256: String,
    /// Decoded G0 summary.
    pub g0: GlobalsG0Dto,
    /// Decoded G1 summary.
    pub g1: GlobalsG1Dto,
    /// Decoded G2 summary.
    pub g2: GlobalsG2Dto,
    /// Explanatory note.
    pub note: String,
}

/// Concise r31 time-alignment summary with separate hypotheses preserved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputTimeSummaryDto {
    /// Raw u16.
    pub raw: u16,
    /// True only for the H3-tested raw values `0/5/10/20`.
    pub runtime_verified_value: bool,
    /// Provisional 48 kHz inferred delay in ms.
    pub inferred_delay_ms: f64,
    /// DCP680 formatter hypothesis ms.
    pub dcp680_hypothesis_ms: f64,
    /// DCP680 formatter display string.
    pub dcp680_display: String,
    /// Functional evidence class.
    pub functional_evidence_class: String,
    /// Encoding evidence class (`INFERRED`).
    pub encoding_evidence_class: String,
    /// DCP680 hypothesis evidence class (`INFERRED`).
    pub dcp680_evidence_class: String,
    /// Max-delay evidence class (`UNKNOWN`).
    pub max_delay_evidence_class: String,
    /// Persistence evidence class (`UNKNOWN`).
    pub persistence_evidence_class: String,
    /// Runtime-tested raw values.
    pub tested_safe_raw_values: Vec<u32>,
}

/// Concise r31 output summary for one channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelOutputSummaryDto {
    /// Record index 31.
    pub record: u8,
    /// Raw r31 hex.
    pub raw_hex: String,
    /// Enable decode with evidence.
    pub enable: OutputEnableDto,
    /// Polarity decode with evidence.
    pub polarity: OutputPolarityDto,
    /// Gain decode with evidence.
    pub gain: OutputGainDto,
    /// Time-alignment summary with separated hypotheses.
    pub time: OutputTimeSummaryDto,
    /// Preserved UNKNOWN bytes 6..7.
    pub unknown_bytes: OutputUnknownBytesDto,
}

/// Concise PEQ area summary (no duplicate band arrays).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqSummaryDto {
    /// Total PEQ slots (`r00..r30`, 31).
    pub slot_count: u8,
    /// Bands decoded with inferred numerical encodings (31).
    pub decoded_band_count: u8,
    /// Bands inside the runtime-verified scope (H3 block 2 r17 only).
    pub runtime_verified_scope_band_count: u8,
    /// Bands whose decoded gain is not flat (0.0 dB reference).
    pub non_flat_gain_band_count: u8,
    /// Minimum decoded band gain in dB.
    pub min_gain_db: f64,
    /// Maximum decoded band gain in dB.
    pub max_gain_db: f64,
    /// Functional evidence class (`VERIFIED_RUNTIME` scope only, not all bands).
    pub functional_evidence_class: String,
    /// Encoding evidence class (`INFERRED`).
    pub encoding_evidence_class: String,
    /// Pad bytes evidence class (`UNKNOWN`).
    pub pad_evidence_class: String,
    /// Narrow runtime-verified scope note.
    pub verified_scope: PeqVerifiedScopeDto,
    /// Explanatory note.
    pub note: String,
}

/// Concise crossover side (HPF or LPF) summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossoverSideSummaryDto {
    /// Frequency in Hz (raw word).
    pub freq_hz: u16,
    /// Raw frequency word.
    pub freq_raw: u16,
    /// True only for runtime-tested values on this side.
    pub freq_runtime_verified_value: bool,
    /// Frequency evidence class.
    pub freq_evidence_class: String,
    /// Type code byte hex.
    pub type_raw_hex: String,
    /// Type code evidence class.
    pub type_evidence_class: String,
    /// Slope/filter code byte hex.
    pub slope_raw_hex: String,
    /// Slope/filter code evidence class.
    pub slope_evidence_class: String,
}

/// Concise r32 crossover summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossoverSummaryDto {
    /// Record index 32.
    pub record: u8,
    /// Raw r32 hex.
    pub raw_hex: String,
    /// HPF summary.
    pub hpf: CrossoverSideSummaryDto,
    /// LPF summary.
    pub lpf: CrossoverSideSummaryDto,
    /// Always `false`: crossover toggles are unsupported.
    pub toggles_supported: bool,
    /// Explanatory note.
    pub note: String,
}

/// Concise r33 routing summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingSummaryDto {
    /// Record index 33.
    pub record: u8,
    /// Raw r33 hex.
    pub raw_hex: String,
    /// Optional output/block index.
    pub output: Option<u8>,
    /// Lanes with raw `0x64`.
    pub active_lanes: Vec<usize>,
    /// Lanes with raw `0x00`.
    pub off_lanes: Vec<usize>,
    /// Lanes outside conservative verified values.
    pub outside_verified_values: Vec<RoutingOutsideDto>,
    /// Lane evidence class (`VERIFIED_RUNTIME` on H8 scope only).
    pub lane_evidence_class: String,
    /// Lane semantics evidence class (`INFERRED` hypothesis).
    pub lane_semantics_evidence_class: String,
    /// Whether this block is the runtime-verified routing scope (block 7/H8).
    pub runtime_verified_scope: bool,
    /// Unverified lane-side hypothesis text.
    pub hypothesis: String,
}

/// One opaque unknown record summary (`r34..r36`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnknownRecordSummaryDto {
    /// Record index.
    pub record: u8,
    /// Raw 8-byte record hex.
    pub raw_hex: String,
    /// Always `UNKNOWN`.
    pub evidence_class: String,
    /// Always `true`.
    pub read_only: bool,
}

/// Explicit unknown/unsupported fields for one channel summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelUnknownSummaryDto {
    /// Opaque `r34..r36` records.
    pub records: Vec<UnknownRecordSummaryDto>,
    /// Always `false`; limiter controls are unsupported.
    pub limiter_supported: bool,
    /// Explanatory note.
    pub note: String,
}

/// Concise H1..H10 channel summary for the overview screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSummaryDto {
    /// Canonical channel label (`H1`..`H10`).
    pub channel: String,
    /// Public channel number `1..=10`.
    pub channel_number: u8,
    /// Internal Bank04 block index `0..=9`.
    pub block_index: u8,
    /// SHA-256 of the raw 296-byte block.
    pub block_sha256: String,
    /// Concise output r31 summary.
    pub output: ChannelOutputSummaryDto,
    /// Concise PEQ summary.
    pub peq: PeqSummaryDto,
    /// Concise crossover r32 summary.
    pub crossover: CrossoverSummaryDto,
    /// Concise routing r33 summary.
    pub routing: RoutingSummaryDto,
    /// Explicit unknown/unsupported fields.
    pub unknown: ChannelUnknownSummaryDto,
}

/// Response of `studio_overview`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewResponse {
    /// Always `true` on success.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Backend read-only status.
    pub read_only: bool,
    /// Backend/application version.
    pub app_version: String,
    /// Command contract version.
    pub contract_version: u32,
    /// Fixture bundle source label.
    pub fixture_source: String,
    /// Device/preset mode; always `null` because it is unknown.
    pub device_mode: Option<u8>,
    /// Literal status label for the unknown device mode (`unknown`).
    pub device_mode_status: String,
    /// Clarifies fixture export mode metadata versus unknown device mode.
    pub fixture_mode_note: String,
    /// G0/G1/G2 summary from the simulator session defaults.
    pub globals: OverviewGlobalsDto,
    /// All ten channel summaries in H1..H10 order.
    pub channels: Vec<ChannelSummaryDto>,
    /// Always `false`: limiter controls are unsupported.
    pub limiter_supported: bool,
    /// Unsupported/read-only notes.
    pub unsupported: Vec<String>,
    /// Operator-facing warnings.
    pub warnings: Vec<String>,
    /// Scope limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: VerificationFlags,
}
