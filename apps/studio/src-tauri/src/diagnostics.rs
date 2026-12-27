//! Bounded, deterministic, path-free diagnostics trace and export.
//!
//! Reads only the in-memory simulator protocol log and the bounded service
//! operation history. Neither command sends frames or mutates simulator state.
//! Notes/summaries are sanitized and truncated; no host path, username,
//! credential or secret is ever included.

use serde::{Deserialize, Serialize};
use zac009_simulator::{LogDirection, LogEntry, SimulatorDevice, sha256_hex};

use crate::dto::{
    ConnectionResponse, DiagnosticsResponse, STUDIO_APP_VERSION, STUDIO_CONTRACT_VERSION,
    VerificationFlags,
};
use crate::dto_ops::SNAPSHOT_PROTOCOL_VERSION;
use crate::messages::{
    diagnostics_export_limitations, diagnostics_export_warnings, diagnostics_trace_limitations,
    diagnostics_trace_warnings,
};
use crate::service::{Inner, ReadyState};
use crate::snapshots::is_safe_id;

/// Maximum raw protocol log entries returned by diagnostics trace/export.
pub const LOG_ENTRY_LIMIT: usize = 200;
/// Maximum operation history entries retained and returned.
pub const HISTORY_LIMIT: usize = 200;
/// Stable schema identifier embedded in the exported diagnostic bundle.
pub const DIAGNOSTICS_EXPORT_SCHEMA: &str = "zac-studio-diagnostics-export/1";
/// Suggested MIME type for the exported bundle.
pub const DIAGNOSTICS_EXPORT_MIME: &str = "application/json";
/// Suggested filename for the exported bundle (no path separators).
pub const DIAGNOSTICS_EXPORT_FILENAME: &str = "zac-studio-diagnostics.json";
const MAX_NOTE_CHARS: usize = 160;
const MAX_SUMMARY_CHARS: usize = 200;
const MAX_HEX_CHARS: usize = 2048;

/// One sanitized raw simulator protocol log entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawLogEntryDto {
    /// Monotonic simulator log sequence number.
    pub seq: u64,
    /// `wire_tx`, `wire_rx`, `request`, `reply`, `fault` or `error`.
    pub direction: String,
    /// Bounded lowercase ASCII hex bytes of the raw entry.
    pub hex: String,
    /// Original byte length of the logged frame/report.
    pub length: usize,
    /// Frame kind byte when the entry carries a decoded frame.
    pub kind: Option<u8>,
    /// Frame address byte.
    pub address: Option<u8>,
    /// Frame slot byte.
    pub slot: Option<u8>,
    /// Frame group byte.
    pub group: Option<u8>,
    /// Frame index byte.
    pub index: Option<u8>,
    /// Frame selector byte.
    pub selector: Option<u8>,
    /// Two-byte frame echo as lowercase hex (`0000` style).
    pub echo: Option<String>,
    /// Frame payload byte length.
    pub payload_len: Option<usize>,
    /// Sanitized/truncated diagnostic note (`""` when absent).
    pub note: String,
}

/// One bounded, sanitized operation history entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationHistoryDto {
    /// Monotonic history sequence number starting at 1.
    pub seq: u64,
    /// Stable action label (`connection`, `read_channel`, `plan_apply`, ...).
    pub action: String,
    /// Short sanitized summary with no host paths or dynamic secrets.
    pub summary: String,
    /// Channel label when the operation targets a channel.
    pub channel: Option<String>,
    /// `apply` or `restore` when the operation is a plan/apply/restore.
    pub plan_kind: Option<String>,
    /// Operation outcome label (`ok`, `applied`, `partial`, `error`, ...).
    pub result: Option<String>,
    /// Structured error code when the operation failed or returned a fault.
    pub error_code: Option<String>,
    /// A1 write frames observed during the operation.
    pub a1_frames: u32,
    /// A2 read/verify frames observed during the operation.
    pub a2_frames: u32,
    /// Record writes attempted during the operation.
    pub writes_attempted: u32,
    /// Whether any A1 write frame was observed during the operation.
    pub writes_performed: bool,
    /// ACK class when relevant.
    pub ack_received: Option<bool>,
    /// Readback performed class when relevant.
    pub readback_performed: Option<bool>,
    /// Readback match class when relevant.
    pub readback_matches: Option<bool>,
}

impl OperationHistoryDto {
    /// Start a history entry with zero frame/write counters and null flags.
    #[must_use]
    pub fn new(action: &str, summary: impl Into<String>) -> Self {
        Self {
            seq: 0,
            action: action.to_owned(),
            summary: summary.into(),
            channel: None,
            plan_kind: None,
            result: None,
            error_code: None,
            a1_frames: 0,
            a2_frames: 0,
            writes_attempted: 0,
            writes_performed: false,
            ack_received: None,
            readback_performed: None,
            readback_matches: None,
        }
    }
}

/// Response of `studio_diagnostics_trace`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsTraceResponse {
    /// Always `true`: trace generation itself succeeded.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Always `true`: trace reads send zero A1 frames.
    pub read_only: bool,
    /// Backend/application version.
    pub app_version: String,
    /// Command contract version.
    pub contract_version: u32,
    /// Whether the simulator service is ready.
    pub service_ready: bool,
    /// Stored structured failure when the service is not ready.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<crate::dto::StudioError>,
    /// Maximum raw log entries returned.
    pub log_limit: usize,
    /// Total raw log entries currently in the simulator log.
    pub log_total: usize,
    /// Whether older log entries were omitted.
    pub log_truncated: bool,
    /// Recent raw simulator log entries in ascending sequence order.
    pub raw_log: Vec<RawLogEntryDto>,
    /// Maximum operation history entries retained/returned.
    pub history_limit: usize,
    /// Total operation history entries recorded since service start.
    pub history_total: u64,
    /// Whether older operation history entries were dropped.
    pub history_truncated: bool,
    /// Retained operation history in ascending sequence order.
    pub operation_history: Vec<OperationHistoryDto>,
    /// Cumulative simulator A1 write request frames observed.
    pub a1_frames_total: u32,
    /// Cumulative simulator A2 read request frames observed.
    pub a2_frames_total: u32,
    /// Warnings about the trace boundary.
    pub warnings: Vec<String>,
    /// Scope limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: VerificationFlags,
    /// Always `false`.
    pub hardware_access: bool,
    /// Always `false`.
    pub network_access: bool,
    /// Always `false`.
    pub persistence_enabled: bool,
}

/// Safety proof flags embedded in the exported bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsExportSafetyDto {
    /// Always `true`.
    pub simulated: bool,
    /// Always `true`.
    pub read_only: bool,
    /// Always `false`.
    pub hardware_access: bool,
    /// Always `false`.
    pub network_access: bool,
    /// Always `false`.
    pub persistence_enabled: bool,
    /// Always `false`.
    pub persisted_verified: bool,
    /// Always `false`.
    pub dsp_effect_verified: bool,
    /// Always `false`.
    pub hardware_validated: bool,
    /// Cumulative simulator A1 write request frames observed when exported.
    pub a1_frames_total: u32,
    /// Cumulative simulator A2 read request frames observed when exported.
    pub a2_frames_total: u32,
}

/// Sanitized, self-contained diagnostic bundle serialized into `content`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsExportBundle {
    /// Export bundle schema identifier.
    pub schema: String,
    /// Backend/application version.
    pub app_version: String,
    /// Command contract version.
    pub contract_version: u32,
    /// Snapshot/protocol schema version.
    pub protocol_version: u32,
    /// Read-only simulator connection summary when ready.
    pub connection: Option<ConnectionResponse>,
    /// Existing diagnostics summary (device/session/evidence/unsupported).
    pub diagnostics: DiagnosticsResponse,
    /// Bounded raw log and operation history.
    pub trace: DiagnosticsTraceResponse,
    /// Export-level warnings.
    pub warnings: Vec<String>,
    /// Export-level limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: VerificationFlags,
    /// Explicit safety proof flags.
    pub safety: DiagnosticsExportSafetyDto,
}

/// Response of `studio_diagnostics_export`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsExportResponse {
    /// Always `true`: export generation succeeded in memory.
    pub ok: bool,
    /// Explicit simulator discriminator.
    pub simulated: bool,
    /// Transport label (`simulator`).
    pub transport: String,
    /// Always `true`.
    pub read_only: bool,
    /// Backend/application version.
    pub app_version: String,
    /// Command contract version.
    pub contract_version: u32,
    /// Snapshot/protocol schema version.
    pub protocol_version: u32,
    /// Export bundle schema identifier.
    pub export_schema: String,
    /// Suggested MIME type (`application/json`).
    pub mime_type: String,
    /// Suggested filename hint (no path separators).
    pub filename_hint: String,
    /// Deterministic pretty-printed JSON bundle (no file was written).
    pub content: String,
    /// SHA-256 of the UTF-8 `content` string.
    pub content_sha256: String,
    /// Byte length of `content`.
    pub content_bytes: usize,
    /// Export-level warnings.
    pub warnings: Vec<String>,
    /// Export-level limitations.
    pub limitations: Vec<String>,
    /// Explicit non-proof flags (all false).
    pub verification: VerificationFlags,
    /// Always `false`.
    pub hardware_access: bool,
    /// Always `false`.
    pub network_access: bool,
    /// Always `false`.
    pub persistence_enabled: bool,
}

/// Cumulative simulator request frame counts `(a1, a2)`.
#[must_use]
pub fn frame_counts(device: &SimulatorDevice) -> (u32, u32) {
    let mut a1: u32 = 0;
    let mut a2: u32 = 0;
    for entry in device.log() {
        if entry.direction != LogDirection::Request {
            continue;
        }
        if entry.kind == Some(zac009_protocol::WRITE_KIND) {
            a1 = a1.saturating_add(1);
        } else if entry.kind == Some(zac009_protocol::QUERY_KIND) {
            a2 = a2.saturating_add(1);
        }
    }
    (a1, a2)
}

/// Difference `after - before` saturating to zero.
#[must_use]
pub(crate) fn delta_u32(after: u32, before: u32) -> u32 {
    after.saturating_sub(before)
}

fn contains_host_path(text: &str) -> bool {
    // Detect absolute path/URL-shaped tokens without embedding a literal host
    // path marker string in the binary. Any absolute POSIX path, Windows
    // drive path or URL scheme token is treated as unsafe for export.
    text.split_whitespace().any(|token| {
        let trimmed = token
            .trim_matches(|ch: char| matches!(ch, ',' | ';' | '(' | ')' | ':' | '.' | '"' | '\\'));
        let bytes = trimmed.as_bytes();
        let posix_absolute = bytes.first() == Some(&b'/')
            && bytes.len() > 1
            && bytes.get(1..).is_some_and(|rest| rest.contains(&b'/'));
        let windows_absolute = bytes.get(1) == Some(&b':') && trimmed.contains('\\');
        let url_scheme = trimmed.contains("://");
        posix_absolute || windows_absolute || url_scheme
    })
}

/// Sanitize and bound arbitrary diagnostic text (notes/summaries).
#[must_use]
pub fn sanitize_diagnostic_text(raw: &str, max_chars: usize) -> String {
    if contains_host_path(raw) {
        return "[redacted]".to_owned();
    }
    let mut out = String::with_capacity(raw.len().min(max_chars));
    for (count, ch) in raw.chars().enumerate() {
        if count >= max_chars {
            out.push_str("...");
            break;
        }
        if ch.is_control() {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out.trim().to_owned()
}

fn sanitize_hex(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(MAX_HEX_CHARS));
    for ch in raw.chars() {
        if ch.is_ascii_hexdigit() {
            if out.len() >= MAX_HEX_CHARS {
                break;
            }
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn raw_log_entry_dto(entry: &LogEntry) -> RawLogEntryDto {
    RawLogEntryDto {
        seq: entry.seq,
        direction: entry.direction.as_str().to_owned(),
        hex: sanitize_hex(&entry.hex),
        length: entry.length,
        kind: entry.kind,
        address: entry.address,
        slot: entry.slot,
        group: entry.group,
        index: entry.index,
        selector: entry.selector,
        echo: entry.echo.map(|[high, low]| format!("{high:02x}{low:02x}")),
        payload_len: entry.payload_len,
        note: sanitize_diagnostic_text(&entry.note, MAX_NOTE_CHARS),
    }
}

impl ReadyState {
    /// Append one bounded history entry, assigning its sequence number.
    pub(crate) fn record_history(&mut self, mut entry: OperationHistoryDto) {
        self.history_next_seq = self.history_next_seq.saturating_add(1);
        entry.seq = self.history_next_seq;
        entry.summary = sanitize_diagnostic_text(&entry.summary, MAX_SUMMARY_CHARS);
        entry.action = sanitize_diagnostic_text(&entry.action, 64);
        if let Some(channel) = &entry.channel
            && !is_safe_id(channel, 8)
        {
            entry.channel = None;
        }
        if let Some(code) = &entry.error_code {
            entry.error_code = Some(sanitize_diagnostic_text(code, 64));
        }
        if let Some(result) = &entry.result {
            entry.result = Some(sanitize_diagnostic_text(result, 64));
        }
        if let Some(kind) = &entry.plan_kind
            && kind != "apply"
            && kind != "restore"
        {
            entry.plan_kind = None;
        }
        self.history_total = self.history_total.saturating_add(1);
        if self.history.len() >= HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back(entry);
    }
}

fn raw_log_slice(device: &SimulatorDevice) -> (Vec<RawLogEntryDto>, usize, bool) {
    let entries = device.log();
    let total = entries.len();
    let truncated = total > LOG_ENTRY_LIMIT;
    let start = total.saturating_sub(LOG_ENTRY_LIMIT);
    let raw_log = entries[start..]
        .iter()
        .map(raw_log_entry_dto)
        .collect::<Vec<_>>();
    (raw_log, total, truncated)
}

/// Build the diagnostics trace from the current service state.
#[must_use]
pub(crate) fn build_trace(inner: &Inner) -> DiagnosticsTraceResponse {
    match inner {
        Inner::Ready(state) => {
            let (raw_log, log_total, log_truncated) = raw_log_slice(&state.device);
            let (a1_frames_total, a2_frames_total) = frame_counts(&state.device);
            let history_total = state.history_total;
            let history_truncated = history_total > state.history.len() as u64;
            DiagnosticsTraceResponse {
                ok: true,
                simulated: true,
                transport: "simulator".to_owned(),
                read_only: true,
                app_version: STUDIO_APP_VERSION.to_owned(),
                contract_version: STUDIO_CONTRACT_VERSION,
                service_ready: true,
                failure: None,
                log_limit: LOG_ENTRY_LIMIT,
                log_total,
                log_truncated,
                raw_log,
                history_limit: HISTORY_LIMIT,
                history_total,
                history_truncated,
                operation_history: state.history.iter().cloned().collect(),
                a1_frames_total,
                a2_frames_total,
                warnings: diagnostics_trace_warnings(),
                limitations: diagnostics_trace_limitations(),
                verification: VerificationFlags::none(),
                hardware_access: false,
                network_access: false,
                persistence_enabled: false,
            }
        }
        Inner::Failed(state) => DiagnosticsTraceResponse {
            ok: true,
            simulated: true,
            transport: "simulator".to_owned(),
            read_only: true,
            app_version: STUDIO_APP_VERSION.to_owned(),
            contract_version: STUDIO_CONTRACT_VERSION,
            service_ready: false,
            failure: Some(state.failure.clone()),
            log_limit: LOG_ENTRY_LIMIT,
            log_total: 0,
            log_truncated: false,
            raw_log: Vec::new(),
            history_limit: HISTORY_LIMIT,
            history_total: 0,
            history_truncated: false,
            operation_history: Vec::new(),
            a1_frames_total: 0,
            a2_frames_total: 0,
            warnings: diagnostics_trace_warnings(),
            limitations: diagnostics_trace_limitations(),
            verification: VerificationFlags::none(),
            hardware_access: false,
            network_access: false,
            persistence_enabled: false,
        },
    }
}

/// Build the export response (sanitized JSON content string, no file write).
#[must_use]
pub(crate) fn build_export(
    inner: &Inner,
    diagnostics: DiagnosticsResponse,
    connection: Option<ConnectionResponse>,
) -> DiagnosticsExportResponse {
    let trace = build_trace(inner);
    let safety = DiagnosticsExportSafetyDto {
        simulated: true,
        read_only: true,
        hardware_access: false,
        network_access: false,
        persistence_enabled: false,
        persisted_verified: false,
        dsp_effect_verified: false,
        hardware_validated: false,
        a1_frames_total: trace.a1_frames_total,
        a2_frames_total: trace.a2_frames_total,
    };
    let bundle = DiagnosticsExportBundle {
        schema: DIAGNOSTICS_EXPORT_SCHEMA.to_owned(),
        app_version: STUDIO_APP_VERSION.to_owned(),
        contract_version: STUDIO_CONTRACT_VERSION,
        protocol_version: SNAPSHOT_PROTOCOL_VERSION,
        connection,
        diagnostics,
        trace,
        warnings: diagnostics_export_warnings(),
        limitations: diagnostics_export_limitations(),
        verification: VerificationFlags::none(),
        safety,
    };
    let content = serde_json::to_string_pretty(&bundle)
        .unwrap_or_else(|_| "{\"error\":\"diagnostics bundle serialization failed\"}".to_owned());
    let content_sha256 = sha256_hex(content.as_bytes());
    let content_bytes = content.len();
    DiagnosticsExportResponse {
        ok: true,
        simulated: true,
        transport: "simulator".to_owned(),
        read_only: true,
        app_version: STUDIO_APP_VERSION.to_owned(),
        contract_version: STUDIO_CONTRACT_VERSION,
        protocol_version: SNAPSHOT_PROTOCOL_VERSION,
        export_schema: DIAGNOSTICS_EXPORT_SCHEMA.to_owned(),
        mime_type: DIAGNOSTICS_EXPORT_MIME.to_owned(),
        filename_hint: DIAGNOSTICS_EXPORT_FILENAME.to_owned(),
        content,
        content_sha256,
        content_bytes,
        warnings: diagnostics_export_warnings(),
        limitations: diagnostics_export_limitations(),
        verification: VerificationFlags::none(),
        hardware_access: false,
        network_access: false,
        persistence_enabled: false,
    }
}
