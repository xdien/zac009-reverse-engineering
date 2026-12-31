//! Q1-02 shared Rust service behind the C ABI JSON bridge.
//!
//! One explicit JSON command/dispatch API (`zac_q1_command_json` /
//! `zac_q1_state_json`, plus the Rust-facing [`BridgeState::q1_command`]) for
//! the Qt/QML workbench. It reuses the existing pure-Rust SDK crates
//! (`zac009-core` codecs/safety, `zac009-analysis` response/Auto EQ/Auto TA/
//! measurement/WAV, `zac009-simulator` fixtures) exactly as the Tauri
//! adapter does; no Tauri code is modified and no protocol write path is
//! exposed. Every physical-commit command is refused in Rust with
//! `E_H2_NOT_REQUESTED` (Q1 never writes to hardware, in simulator or REAL).
//!
//! State separation (Q1-02 invariant): the immutable *snapshot* (decoded
//! model + raw Bank03/Bank04/globals bytes of one coherent read) is never
//! mutated by edits; the editable *draft* is a separate copy of the raw
//! Bank04 blocks with bounded undo/redo history. Session generation guards
//! every mutating command so stale UI actions fail closed.
//!
//! Contracts, schemas and limits: `docs/architecture/q1-02-backend-api.md`.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::similar_names,
    clippy::too_many_lines,
    clippy::too_many_arguments,
    clippy::float_cmp
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use zac009_analysis::measurement::{Measurement, parse_measurement_csv};
use zac009_analysis::wav::{WavFile, parse_wav};
use zac009_core::ChannelId;
use zac009_core::evidence::EvidenceClass;
use zac009_core::fields::crossover::{CrossoverField, decode_r32, patch_r32_block};
use zac009_core::fields::output::{
    OutputField, R31_GAIN_RAW_MAX, R31_GAIN_RAW_MIN, decode_output, patch_r31_block,
};
use zac009_core::fields::peq::{PeqField, patch_block as patch_peq_block};
use zac009_core::fields::routing::{decode_r33_block, patch_r33_block_conservative};
use zac009_core::fields::time_alignment::{
    TIME_ALIGNMENT_ENCODING_CLASSIFICATION, TIME_ALIGNMENT_VERIFIED_RAW_VALUES, raw_from_delay_ms,
};
use zac009_simulator::sha256_hex;

use crate::response::{response_for_block, response_json, response_json_for_block};
use crate::{
    BridgeEvent, BridgeMode, BridgeState, ConnectionStateLabel, EXPECTED_FIRMWARE, SCHEMA_VERSION,
    now_unix_ms, sanitize_message,
};
use zac009_analysis::response::ResponseSource;

/// Q1 bridge schema version (`q1_schema_version` in every Q1 response).
pub const Q1_SCHEMA_VERSION: u32 = 2;
/// Qt preset record schema version (own store; see q1-02 doc for the
/// Tauri-compatibility rationale).
pub const QT_PRESET_SCHEMA_VERSION: u32 = 1;
/// Qt preset record kind discriminator.
pub const QT_PRESET_RECORD_KIND: &str = "zac009.qt-preset.v1";
/// Maximum preset/preset-export file bytes accepted or written.
pub const MAX_QT_PRESET_BYTES: usize = 2 * 1024 * 1024;
/// Bounded draft history depth (undo and redo stacks, per session).
pub const MAX_HISTORY: usize = 50;
/// Maximum stored measurements per bridge session.
pub const MAX_MEASUREMENTS: usize = 64;

const BLOCK_LEN: usize = 296;
const BANK03_BLOCK_LEN: usize = 288;
const GLOBALS_LEN: usize = 24;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

// ---------------------------------------------------------------------------
// Error / ok envelopes
// ---------------------------------------------------------------------------

fn err_value(code: &str, message: &str) -> Value {
    json!({
        "ok": false,
        "q1_schema_version": Q1_SCHEMA_VERSION,
        "schema_version": SCHEMA_VERSION,
        "command": null,
        "error": {"code": code, "message": sanitize_message(message)},
        "read_only_hardware": true,
        "real_apply_blocked": true,
    })
}

fn err_named(command: &str, code: &str, message: impl Into<String>) -> Value {
    let message = message.into();
    let mut v = err_value(code, &message);
    v["command"] = json!(command);
    v
}

type CmdResult = Result<Value, Value>;

fn fail<T>(command: &str, code: &str, message: impl Into<String>) -> Result<T, Value> {
    Err(err_named(command, code, message.into()))
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn hex_lower(bytes: &[u8]) -> String {
    crate::export01::hex_lower(bytes)
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16)?;
        let lo = (bytes[i + 1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    Some(out)
}

fn is_safe_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn slugify_name(name: &str) -> Option<String> {
    let mut out = String::new();
    let mut last_dash = true; // suppress leading dash
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if (ch == '-' || ch == '_' || ch == ' ' || ch == '.' || ch == '/') && !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() { None } else { Some(out) }
}

fn valid_display_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= 120
        && trimmed.chars().all(|c| !c.is_control())
}

fn base64_decode_strict(text: &str) -> Option<Vec<u8>> {
    const TABLE: &[u8; 256] = &{
        let mut t = [255_u8; 256];
        let mut i = 0;
        while i < 64 {
            let c = match i {
                0..=25 => b'A' + i,
                26..=51 => b'a' + (i - 26),
                52..=61 => b'0' + (i - 52),
                62 => b'+',
                _ => b'/',
            };
            t[c as usize] = i;
            i += 1;
        }
        t
    };
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let mut i = 0;
    while i < bytes.len() {
        let chunk = &bytes[i..i + 4];
        let pad = chunk.iter().filter(|&&b| b == b'=').count();
        if pad > 0 && i + 4 != bytes.len() {
            return None;
        }
        if pad > 2 {
            return None;
        }
        let mut vals = [0_u8; 4];
        for (j, &b) in chunk.iter().enumerate() {
            if b == b'=' {
                vals[j] = 0;
            } else {
                let v = TABLE[b as usize];
                if v == 255 {
                    return None;
                }
                vals[j] = v;
            }
        }
        let triple = (u32::from(vals[0]) << 18)
            | (u32::from(vals[1]) << 12)
            | (u32::from(vals[2]) << 6)
            | u32::from(vals[3]);
        out.push((triple >> 16) as u8);
        if pad < 2 {
            out.push((triple >> 8) as u8);
        }
        if pad < 1 {
            out.push(triple as u8);
        }
        i += 4;
    }
    Some(out)
}

fn num_or_null(v: f64) -> Value {
    if v.is_finite() { json!(v) } else { Value::Null }
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn arg_bool(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn arg_f64(args: &Value, key: &str) -> Option<f64> {
    args.get(key).and_then(Value::as_f64)
}

fn arg_u64(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(Value::as_u64).or_else(|| {
        args.get(key).and_then(Value::as_f64).and_then(|v| {
            if v.is_finite() && v >= 0.0 {
                Some(v as u64)
            } else {
                None
            }
        })
    })
}

fn parse_channel_arg(args: &Value, command: &str) -> Result<ChannelId, Value> {
    if let Some(text) = arg_str(args, "channel") {
        return ChannelId::parse(text)
            .map_err(|e| err_named(command, "E_INVALID_CHANNEL", e.to_string()));
    }
    if let Some(n) = args.get("channel_number").and_then(Value::as_u64) {
        let n8 = u8::try_from(n).map_err(|_| {
            err_named(
                command,
                "E_INVALID_CHANNEL",
                "channel_number outside 1..=10",
            )
        })?;
        return ChannelId::new(n8)
            .map_err(|e| err_named(command, "E_INVALID_CHANNEL", e.to_string()));
    }
    if let Some(idx) = args.get("channel_index").and_then(Value::as_u64) {
        let n = idx.checked_add(1).and_then(|v| u8::try_from(v).ok());
        return n
            .and_then(|n8| ChannelId::new(n8).ok())
            .ok_or_else(|| err_named(command, "E_INVALID_CHANNEL", "channel_index outside 0..=9"));
    }
    Err(err_named(
        command,
        "E_INVALID_CHANNEL",
        "channel is required (\"H1\"..\"H10\")",
    ))
}

fn io_label(e: &std::io::Error) -> &'static str {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::NotFound => "not_found",
        ErrorKind::PermissionDenied => "permission_denied",
        ErrorKind::AlreadyExists => "already_exists",
        ErrorKind::InvalidInput => "invalid_input",
        ErrorKind::InvalidData => "invalid_data",
        ErrorKind::StorageFull => "storage_full",
        ErrorKind::ReadOnlyFilesystem => "read_only_filesystem",
        _ => "io_error",
    }
}

/// Default Qt preset directory (separate from the Tauri store):
/// `$ZAC_QT_PRESET_DIR`, else `$XDG_DATA_HOME/zac-studio-qt/presets`, else
/// `$HOME/.local/share/zac-studio-qt/presets`, else `<temp>/zac-studio-qt-data/presets`.
#[must_use]
pub fn default_qt_preset_dir() -> PathBuf {
    if let Some(v) = std::env::var_os("ZAC_QT_PRESET_DIR")
        && !v.is_empty()
    {
        return PathBuf::from(v);
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local").join("share"))
        })
        .unwrap_or_else(|| std::env::temp_dir().join("zac-studio-qt-data"));
    base.join("zac-studio-qt").join("presets")
}

fn check_root_dir(root: &Path, create: bool) -> Result<(), String> {
    match std::fs::symlink_metadata(root) {
        Ok(md) => {
            if md.file_type().is_symlink() {
                return Err("preset root is a symlink (rejected)".to_owned());
            }
            if !md.file_type().is_dir() {
                return Err("preset root exists but is not a directory".to_owned());
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if !create {
                return Ok(());
            }
            std::fs::create_dir_all(root)
                .map_err(|e| format!("preset dir create failed ({})", io_label(&e)))?;
            let md = std::fs::symlink_metadata(root)
                .map_err(|e| format!("preset dir inspect failed ({})", io_label(&e)))?;
            if md.file_type().is_symlink() || !md.file_type().is_dir() {
                return Err("preset root is not a real directory (rejected)".to_owned());
            }
            Ok(())
        }
        Err(e) => Err(format!("preset dir inspect failed ({})", io_label(&e))),
    }
}

fn write_atomic(root: &Path, target: &Path, bytes: &[u8], overwrite: bool) -> Result<(), String> {
    check_root_dir(root, true)?;
    // Parent of target must be the (real) root itself for store writes, or a
    // real directory for explicit export paths (callers validate).
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(".tmp-q1.{}.{}", std::process::id(), counter);
    let parent = target.parent().unwrap_or(root);
    let tmp = parent.join(tmp_name);
    {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| format!("temp create failed ({})", io_label(&e)))?;
        if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("write failed ({})", io_label(&e)));
        }
    }
    if overwrite {
        // Refuse to replace a symlink target.
        if let Ok(md) = std::fs::symlink_metadata(target)
            && md.file_type().is_symlink()
        {
            let _ = std::fs::remove_file(&tmp);
            return Err("target is a symlink (rejected)".to_owned());
        }
        std::fs::rename(&tmp, target).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("rename failed ({})", io_label(&e))
        })
    } else {
        match std::fs::hard_link(&tmp, target) {
            Ok(()) => {
                let _ = std::fs::remove_file(&tmp);
                Ok(())
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let _ = std::fs::remove_file(&tmp);
                Err("already_exists".to_owned())
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(format!("link failed ({})", io_label(&e)))
            }
        }
    }
}

/// Q1-07 Medium-2: Rust-validated path check exposed to the file dialogs.
/// Same policy as `validate_export_path` (absolute, safe file name, real
/// parent directory, target not a symlink) plus: an existing target must be
/// a regular file. Returns `{"ok":true,...}` or a structured error.
fn cmd_validate_path(state: &BridgeState, args: &Value) -> CmdResult {
    let command = "validate_path";
    let raw = arg_str(args, "path")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "path is required"))?;
    match validate_export_path(raw) {
        Ok(path) => {
            if let Ok(md) = std::fs::symlink_metadata(&path)
                && !md.file_type().is_file()
            {
                return fail(
                    command,
                    "E_VALIDATION",
                    "path exists but is not a regular file",
                );
            }
            let _ = state;
            Ok(json!({
                "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                "command": command, "valid": true, "hardware_write": false,
            }))
        }
        Err(e) => fail(command, "E_VALIDATION", format!("path rejected: {e}")),
    }
}

/// Q1-07 Medium-2: read a user-chosen text file through Rust validation
/// (absolute path, same `validate_export_path` policy, existing REGULAR
/// non-symlink file, 2 MiB cap). QML never reads arbitrary paths itself.
fn cmd_read_file_text(state: &BridgeState, args: &Value) -> CmdResult {
    let command = "read_file_text";
    let raw = arg_str(args, "path")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "path is required"))?;
    let path = validate_export_path(raw)
        .map_err(|e| err_named(command, "E_VALIDATION", format!("path rejected: {e}")))?;
    let md = std::fs::symlink_metadata(&path)
        .and_then(|md| {
            if md.file_type().is_symlink() || !md.file_type().is_file() {
                Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "not a regular file",
                ))
            } else {
                Ok(md)
            }
        })
        .map_err(|_| {
            err_named(
                command,
                "E_NOT_FOUND",
                "file not found or not a regular file",
            )
        })?;
    if md.len() > MAX_QT_PRESET_BYTES as u64 {
        return fail(command, "E_VALIDATION", "file too large (2 MiB cap)");
    }
    let bytes = std::fs::read(&path)
        .map_err(|e| err_named(command, "E_IO", format!("read failed ({})", io_label(&e))))?;
    let content = String::from_utf8(bytes)
        .map_err(|_| err_named(command, "E_VALIDATION", "file is not valid UTF-8 text"))?;
    let _ = state;
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "content": content, "hardware_write": false,
    }))
}

/// Q1-07 Medium-2: write user-chosen text through Rust validation (absolute
/// path, `validate_export_path` policy, atomic write, no symlink follow).
/// `overwrite:true` is required to replace an existing regular file.
fn cmd_write_file_text(_state: &BridgeState, args: &Value) -> CmdResult {
    let command = "write_file_text";
    let raw = arg_str(args, "path")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "path is required"))?;
    let content = arg_str(args, "content")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "content is required"))?;
    if content.len() > MAX_QT_PRESET_BYTES {
        return fail(command, "E_VALIDATION", "content too large (2 MiB cap)");
    }
    let dest = validate_export_path(raw)
        .map_err(|e| err_named(command, "E_VALIDATION", format!("path rejected: {e}")))?;
    if let Ok(md) = std::fs::symlink_metadata(&dest)
        && !md.file_type().is_file()
    {
        return fail(
            command,
            "E_VALIDATION",
            "target exists but is not a regular file",
        );
    }
    let root = dest
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/"));
    write_atomic(
        &root,
        &dest,
        content.as_bytes(),
        arg_bool(args, "overwrite", false),
    )
    .map_err(|e| {
        if e == "already_exists" {
            err_named(
                command,
                "E_EXISTS",
                "target already exists; pass overwrite:true",
            )
        } else {
            err_named(command, "E_IO", format!("write failed: {e}"))
        }
    })?;
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "written": true, "hardware_write": false,
    }))
}

fn validate_export_path(raw: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err("path must be absolute".to_owned());
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return Err("path has no usable file name".to_owned());
    };
    if name.is_empty()
        || name.starts_with('.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        || name.contains("..")
    {
        return Err("file name is unsafe".to_owned());
    }
    let Some(parent) = path.parent() else {
        return Err("path has no parent directory".to_owned());
    };
    let md = std::fs::symlink_metadata(parent)
        .map_err(|e| format!("parent dir unavailable ({})", io_label(&e)))?;
    if md.file_type().is_symlink() || !md.file_type().is_dir() {
        return Err("parent must be a real directory (symlinks rejected)".to_owned());
    }
    if let Ok(md) = std::fs::symlink_metadata(&path)
        && md.file_type().is_symlink()
    {
        return Err("target is a symlink (rejected)".to_owned());
    }
    Ok(path)
}

// ---------------------------------------------------------------------------
// Session / snapshot / draft model
// ---------------------------------------------------------------------------

/// Immutable coherent read: decoded model + raw bytes of one read sweep.
#[derive(Debug, Clone)]
pub struct SnapshotModel {
    pub generation: u64,
    pub mode: String,
    pub firmware: Option<String>,
    pub vid_pid: Option<String>,
    pub serial: Option<String>,
    pub source: String,
    pub simulated: bool,
    pub connected_at_unix_ms: u64,
    pub bank03: Vec<Vec<u8>>,         // 5 x 288 (empty if not read)
    pub bank04: Vec<[u8; BLOCK_LEN]>, // 10 x 296
    pub globals: [u8; GLOBALS_LEN],
    pub has_globals: bool,
    pub has_bank03: bool,
}

/// Editable draft: separate raw Bank04 copy + per-field dirty metadata.
#[derive(Debug, Clone)]
pub struct DraftModel {
    /// Snapshot generation this draft was derived from.
    pub source_generation: u64,
    /// Origin label: `connect`, `preset_load:<id>`, `preset_import`, ...
    pub origin: String,
    pub bank04: Vec<[u8; BLOCK_LEN]>,
    /// field key -> origin note (`edit`, `undo_base`, ...); keys are the
    /// user-facing names used in dirty summaries.
    pub field_origins: BTreeMap<String, String>,
}

/// Stored measurement (CSV frequency response or WAV waveform).
#[derive(Debug, Clone)]
pub enum StoredMeasurement {
    Csv(Measurement),
    Wav(WavFile),
}

impl StoredMeasurement {
    fn kind_label(&self) -> &'static str {
        match self {
            Self::Csv(_) => "csv_frequency_response",
            Self::Wav(_) => "wav_waveform",
        }
    }
}

/// Q1-02 service state owned by `BridgeState` (not exposed over the C ABI
/// beyond JSON). Cleared with the session except preset dir + measurements
/// counter-independent library config.
#[derive(Debug, Clone)]
pub struct Q1State {
    pub preset_dir: PathBuf,
    pub connected_at_unix_ms: Option<u64>,
    pub connection_id: u64,
    pub snapshot: Option<SnapshotModel>,
    pub draft: Option<DraftModel>,
    pub undo_stack: Vec<Vec<[u8; BLOCK_LEN]>>,
    pub redo_stack: Vec<Vec<[u8; BLOCK_LEN]>>,
    pub undo_labels: Vec<String>,
    pub redo_labels: Vec<String>,
    pub measurements: Vec<(String, StoredMeasurement, Option<String>)>,
    pub measurement_seq: u64,
    pub has_h1_export_data: bool,
    pub channels_data_status: Vec<String>,
}

impl Default for Q1State {
    fn default() -> Self {
        Self::new()
    }
}

impl Q1State {
    #[must_use]
    pub fn new() -> Self {
        Self {
            preset_dir: default_qt_preset_dir(),
            connected_at_unix_ms: None,
            connection_id: 0,
            snapshot: None,
            draft: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            undo_labels: Vec::new(),
            redo_labels: Vec::new(),
            measurements: Vec::new(),
            measurement_seq: 0,
            has_h1_export_data: false,
            channels_data_status: Vec::new(),
        }
    }

    /// Test seam / host override for the preset directory.
    pub fn set_preset_dir(&mut self, dir: PathBuf) {
        self.preset_dir = dir;
    }

    /// Clear everything belonging to the session (called on any
    /// connect/disconnect/failure path of the Q0 bridge).
    pub fn clear_session(&mut self) {
        self.connected_at_unix_ms = None;
        self.snapshot = None;
        self.draft = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.undo_labels.clear();
        self.redo_labels.clear();
        self.measurements.clear();
        self.has_h1_export_data = false;
        self.channels_data_status.clear();
    }

    /// Q0 refresh hook (Q1-07 High-2): intentionally does NOT mutate the
    /// Q1 snapshot, draft or generation.
    ///
    /// Refresh semantics: the snapshot captured by `take_snapshot` is
    /// FROZEN for the whole session generation. A Q0 `snapshot_json()`
    /// re-read (Diagnostics, Refresh, channel-response paths) refreshes
    /// only the Q0 `channels` view in `BridgeState`; it must never rewrite
    /// Q1 snapshot bytes under an existing draft (that silently recomputed
    /// dirty counts at an unchanged generation). To capture newer device
    /// bytes coherently, issue an explicit `take_snapshot`, which bumps
    /// the generation and installs a fresh snapshot+draft pair.
    ///
    /// The `preset_dir` host override is still adopted (it cannot affect
    /// snapshot/draft/generation), and the arguments are kept so callers
    /// and future diagnostics retain the refresh context.
    pub fn sync_from_channels(
        &mut self,
        generation: u64,
        mode: &str,
        raws: &[[u8; BLOCK_LEN]],
        preset_dir: PathBuf,
    ) {
        let _ = (generation, mode, raws);
        self.preset_dir = preset_dir;
    }

    fn push_history(&mut self, label: String) {
        if let Some(draft) = &self.draft {
            self.undo_stack.push(draft.bank04.clone());
            self.undo_labels.push(label);
            if self.undo_stack.len() > MAX_HISTORY {
                self.undo_stack.remove(0);
                self.undo_labels.remove(0);
            }
            self.redo_stack.clear();
            self.redo_labels.clear();
        }
    }

    fn restore_history(&mut self, bank04: Vec<[u8; BLOCK_LEN]>, label: &str) {
        if let Some(draft) = self.draft.as_mut() {
            draft.bank04 = bank04;
            // Recompute field origins against the snapshot below by caller;
            // here just record the move.
            let key = format!("history:{label}");
            draft.field_origins.insert(key, label.to_owned());
        }
    }

    /// Per-channel changed-field names (draft vs snapshot), deterministic.
    fn dirty_summary(&self) -> (usize, Vec<Value>) {
        let (Some(snap), Some(draft)) = (&self.snapshot, &self.draft) else {
            return (0, Vec::new());
        };
        let mut total = 0_usize;
        let mut per_channel = Vec::new();
        for idx in 0..10_usize {
            let Some(ch) = ChannelId::new((idx + 1) as u8).ok() else {
                continue;
            };
            let fields = changed_fields(&snap.bank04[idx], &draft.bank04[idx]);
            total += fields.len();
            per_channel.push(json!({
                "channel": ch.label(),
                "block_index": ch.block_index(),
                "changed_fields": fields,
                "dirty": !fields.is_empty(),
            }));
        }
        (total, per_channel)
    }
}

fn changed_fields(snapshot_block: &[u8; BLOCK_LEN], draft_block: &[u8; BLOCK_LEN]) -> Vec<String> {
    let mut out = Vec::new();
    // PEQ bands
    for band in 0..31_usize {
        let s = band * 8;
        let (a, b) = (&snapshot_block[s..s + 8], &draft_block[s..s + 8]);
        if a[0..2] != b[0..2] {
            out.push(format!("peq[{band}].freq"));
        }
        if a[2..4] != b[2..4] {
            out.push(format!("peq[{band}].gain"));
        }
        if a[4..6] != b[4..6] {
            out.push(format!("peq[{band}].bandwidth"));
        }
    }
    // r31
    let s = 248;
    let (a, b) = (&snapshot_block[s..s + 8], &draft_block[s..s + 8]);
    if a[0] != b[0] {
        out.push("output.enabled".to_owned());
    }
    if a[1] != b[1] {
        out.push("output.polarity_inverted".to_owned());
    }
    if a[2..4] != b[2..4] {
        out.push("output.gain".to_owned());
    }
    if a[4..6] != b[4..6] {
        out.push("output.delay_raw".to_owned());
    }
    if a[6..8] != b[6..8] {
        out.push("output.unknown_bytes".to_owned());
    }
    // r32
    let s = 256;
    let (a, b) = (&snapshot_block[s..s + 8], &draft_block[s..s + 8]);
    if a[0..2] != b[0..2] {
        out.push("crossover.hpf_freq_hz".to_owned());
    }
    if a[4..6] != b[4..6] {
        out.push("crossover.lpf_freq_hz".to_owned());
    }
    if a[2] != b[2] || a[3] != b[3] || a[6] != b[6] || a[7] != b[7] {
        out.push("crossover.codes".to_owned());
    }
    // r33
    let s = 264;
    if snapshot_block[s..s + 8] != draft_block[s..s + 8] {
        for lane in 0..8_usize {
            if snapshot_block[s + lane] != draft_block[s + lane] {
                out.push(format!("routing.lane[{lane}]"));
            }
        }
    }
    // tail r34..r36 must never differ via this API (preserved raw)
    if snapshot_block[272..296] != draft_block[272..296] {
        out.push("unknown_tail".to_owned());
    }
    out
}

fn bank_digest(bank04: &[[u8; BLOCK_LEN]]) -> String {
    let mut cat = Vec::with_capacity(bank04.len() * BLOCK_LEN);
    for b in bank04 {
        cat.extend_from_slice(b);
    }
    sha256_hex(&cat)
}

fn evidence_label(class: EvidenceClass) -> &'static str {
    class.as_str()
}

// ---------------------------------------------------------------------------
// Decoded JSON builders (snapshot = Q0 decode + routing/globals; draft = same
// decoders over draft bytes with source=draft responses)
// ---------------------------------------------------------------------------

fn routing_json_for_block(channel: ChannelId, block: &[u8]) -> Value {
    match decode_r33_block(block, Some(channel.block_index())) {
        Ok(row) => {
            let lanes: Vec<Value> = row
                .lanes
                .iter()
                .map(|lane| {
                    json!({
                        "lane": lane.index,
                        "raw": lane.raw,
                        "raw_hex": format!("0x{:02x}", lane.raw),
                        "on": lane.raw == 0x64,
                        "off": lane.raw == 0x00,
                        "in_conservative_verified_values": lane.in_conservative_verified_values,
                        "physical_percent_candidate": lane.physical_percent_candidate,
                        "side_hypothesis": lane.side_hypothesis.as_str(),
                        "side_hypothesis_status": "INFERRED (unverified even/odd parity hypothesis)",
                        "evidence": evidence_label(lane.evidence.class),
                        "semantics_evidence": evidence_label(lane.semantics_evidence.class),
                        // Conservative draft-edit policy (zero-A1: draft only).
                        "editable_in_draft": lane.in_conservative_verified_values,
                        "editable_reason": if lane.in_conservative_verified_values {
                            "value 0x00/0x64 (core conservative verified values); draft-only edit"
                        } else {
                            "raw outside {0x00,0x64}: lane is read-only in draft (core safety policy)"
                        },
                    })
                })
                .collect();
            json!({
                "channel": channel.label(),
                "block_index": channel.block_index(),
                "source": "r33 (Bank04 offset 0x108, 8 lane bytes)",
                "evidence": "VERIFIED_RUNTIME (H8 TEST-004/TEST-005, values 0x00/0x64 only)",
                "semantics_evidence": "INFERRED (even=left / odd=right is an unverified hypothesis)",
                "lanes": lanes,
                "active_lanes": row.active_lanes,
                "off_lanes": row.off_lanes,
                "outside_verified_values": row
                    .outside_verified_values
                    .iter()
                    .map(|(lane, raw)| json!({"lane": lane, "raw": raw}))
                    .collect::<Vec<_>>(),
                "editable_values": [0, 100],
                "affected_channels": [channel.label()],
            })
        }
        Err(e) => json!({
            "channel": channel.label(),
            "error": e.to_string(),
            "lanes": [],
            "editable_in_draft": false,
        }),
    }
}

fn decoded_channel_json(
    channel: ChannelId,
    block: &[u8],
    source: ResponseSource,
    q0_json: Option<&Value>,
) -> Value {
    // Base = Q0 decode of exactly these bytes (re-decoded here for draft
    // bytes; for snapshot bytes callers pass the already-decoded Q0 JSON).
    let base = match q0_json {
        Some(v) => v.clone(),
        None => decode_channel_for_q1(channel, block),
    };
    let mut out = base;
    if let Some(obj) = out.as_object_mut() {
        obj.insert("routing".to_owned(), routing_json_for_block(channel, block));
        // Response provenance: snapshot vs draft (Q1-01 schema retained).
        obj.insert(
            "response".to_owned(),
            match source {
                ResponseSource::Snapshot => response_json_for_block(channel, block),
                ResponseSource::Draft => {
                    match response_for_block(channel, block, ResponseSource::Draft) {
                        Ok(resp) => response_json(&resp),
                        Err(e) => json!({
                            "model_status": "unavailable", "measured": false, "source": "draft",
                            "channel": channel.label(), "block_index": channel.block_index(),
                            "error": e.to_string(),
                            "traces": {"peq_db": [], "hpf_db": [], "lpf_db": [], "combined_db": []},
                            "frequencies_hz": [],
                        }),
                    }
                }
            },
        );
    }
    out
}

fn decode_channel_for_q1(channel: ChannelId, block: &[u8]) -> Value {
    // Reuse the bridge's own Q0 decoder by decoding through its public
    // building blocks via a temporary snapshot-less path: call the crate
    // decoder indirectly through `decode_channel` in lib.rs is private, so
    // rebuild the Q0 shape here from core codecs (same fields).
    use zac009_core::fields::output::decode_output;
    use zac009_core::fields::peq::decode_block as decode_peq;
    let sha = sha256_hex(block);
    let output = decode_output(block);
    let crossover = decode_r32(block);
    let peq = decode_peq(block, Some(channel.block_index()));
    let (gain_db, gain_raw, enabled, inverted, delay_raw, delay_ms, delay_us) = match &output {
        Ok(s) => (
            Some(s.gain.gain_db),
            Some(s.gain.raw),
            s.enable.enabled,
            s.polarity.inverted,
            Some(s.time.raw),
            Some(s.time.inferred_delay_ms),
            Some(s.time.inferred_delay_us),
        ),
        Err(_) => (None, None, None, None, None, None, None),
    };
    let (hpf_hz, lpf_hz) = match &crossover {
        Ok(s) => (Some(s.hpf_freq.hz), Some(s.lpf_freq.hz)),
        Err(_) => (None, None),
    };
    let peq_bands: Vec<Value> = match &peq {
        Ok(d) => d
            .bands
            .iter()
            .map(|band| {
                let octaves = band.bandwidth.octaves;
                let q = if octaves > 0.0 && octaves <= 64.0 {
                    let p = 2.0_f64.powf(octaves);
                    let v = p.sqrt() / (p - 1.0);
                    if v.is_finite() { Some(v) } else { None }
                } else {
                    None
                };
                json!({
                    "index": band.index,
                    "freq_hz": band.freq.hz,
                    "freq_raw": band.freq.raw,
                    "freq_status": evidence_label(band.freq.evidence.class),
                    "freq_runtime_verified_value": band.freq.runtime_verified_value,
                    "gain_db": band.gain.db,
                    "gain_raw": band.gain.raw,
                    "gain_status": evidence_label(band.gain.evidence.class),
                    "gain_runtime_verified_value": band.gain.runtime_verified_value,
                    "bandwidth_octaves": octaves,
                    "bandwidth_raw": band.bandwidth.raw,
                    "bandwidth_encoding_status": band.bandwidth.encoding_status,
                    "bandwidth_status": evidence_label(band.bandwidth.evidence.class),
                    "q": q,
                    "evidence": evidence_label(band.freq.evidence.class),
                    "status": "decoded",
                })
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    json!({
        "key": channel.label(),
        "label": channel.label(),
        "channel_number": channel.number(),
        "block_index": channel.block_index(),
        "data_status": if output.is_ok() && crossover.is_ok() && peq.is_ok() { "decoded" } else { "unknown" },
        "block_sha256": sha,
        "gain_db": gain_db,
        "gain": {"status": if gain_db.is_some() { "decoded" } else { "unknown" }, "value_db": gain_db, "raw": gain_raw},
        "mute": {"status": if enabled.is_some() { "decoded" } else { "unknown" }, "muted": enabled.map(|e| !e), "enabled": enabled},
        "enabled": enabled,
        "muted": enabled.map(|e| !e),
        "polarity": {"status": if inverted.is_some() { "decoded" } else { "unknown" }, "inverted": inverted},
        "inverted": inverted,
        "delay": {"status": if delay_raw.is_some() { "decoded" } else { "unknown" }, "raw": delay_raw, "inferred_delay_ms": delay_ms, "inferred_delay_us": delay_us, "evidence": evidence_label(TIME_ALIGNMENT_ENCODING_CLASSIFICATION)},
        "delay_ms": delay_ms,
        "delay_us": delay_us,
        "hpf": {"status": if hpf_hz.is_some() { "decoded" } else { "unknown" }, "freq_hz": hpf_hz, "type_code_status": "unsupported", "slope_code_status": "unsupported"},
        "lpf": {"status": if lpf_hz.is_some() { "decoded" } else { "unknown" }, "freq_hz": lpf_hz, "type_code_status": "unsupported", "slope_code_status": "unsupported"},
        "hpf_freq_hz": hpf_hz,
        "lpf_freq_hz": lpf_hz,
        "crossover": {"status": if crossover.is_ok() { "decoded" } else { "unknown" }, "hpf_freq_hz": hpf_hz, "lpf_freq_hz": lpf_hz, "filter_toggles_supported": false},
        "peq": peq_bands,
        "peq_status": if peq.is_ok() { "decoded" } else { "unknown" },
        "output": {"status": if output.is_ok() { "decoded" } else { "unknown" }, "record": 31},
        "unknown_records_status": "unsupported",
        "unknown_records_note": "r34..r36 (including limiter-coupled records) are preserved raw only; never writable controls",
    })
}

fn unknown_q1_channel(channel: ChannelId, reason: &str) -> Value {
    let mut v = decode_channel_for_q1(channel, &[0_u8; BLOCK_LEN]);
    if let Some(obj) = v.as_object_mut() {
        obj.insert("data_status".to_owned(), json!("unknown"));
        obj.insert("data_status_reason".to_owned(), json!(reason));
        obj.insert("block_sha256".to_owned(), Value::Null);
        obj.insert("gain_db".to_owned(), Value::Null);
        obj.insert("hpf_freq_hz".to_owned(), Value::Null);
        obj.insert("lpf_freq_hz".to_owned(), Value::Null);
        obj.insert("enabled".to_owned(), Value::Null);
        obj.insert("muted".to_owned(), Value::Null);
        obj.insert("inverted".to_owned(), Value::Null);
        obj.insert("delay_ms".to_owned(), Value::Null);
        obj.insert("delay_us".to_owned(), Value::Null);
        obj.insert("peq".to_owned(), json!([]));
        obj.insert("peq_status".to_owned(), json!("unknown"));
        obj.insert(
            "response".to_owned(),
            json!({
                "model_status": "unavailable", "measured": false, "source": "snapshot",
                "channel": channel.label(), "block_index": channel.block_index(),
                "error": format!("no channel data ({reason})"),
                "traces": {"peq_db": [], "hpf_db": [], "lpf_db": [], "combined_db": []},
                "frequencies_hz": [],
            }),
        );
        obj.insert(
            "routing".to_owned(),
            json!({"channel": channel.label(), "lanes": [], "error": format!("no channel data ({reason})")}),
        );
    }
    v
}

fn globals_json(globals: &[u8; GLOBALS_LEN], has: bool) -> Value {
    if !has {
        return json!({
            "status": "unknown",
            "raw_hex": null, "sha256": null, "size": 24,
            "g0": {"status": "unknown"}, "g1": {"status": "unknown"}, "g2": {"status": "unknown"},
            "note": "globals not present in this snapshot (no full read performed); never synthesised",
        });
    }
    let decoded = zac009_core::fields::globals::decode_globals(globals);
    match decoded {
        Ok(g) => json!({
            "status": "decoded",
            "raw_hex": hex_lower(globals),
            "sha256": sha256_hex(globals),
            "size": 24,
            "g0": {
                "mode_raw": g.g0.mode.raw,
                "mode_label": g.g0.mode.label,
                "mode_evidence": evidence_label(g.g0.mode.evidence.class),
                "mode_editable_in_draft": false,
                "mode_reason": "routing/source mode is UNKNOWN in core; read-only, no mode changes in Q1",
                "flags_raw": g.g0.flags.raw,
                "boot_ready_bit0": g.g0.flags.boot_ready_bit0,
                "peer_status_bit1": g.g0.flags.peer_status_bit1,
                "flags_evidence": evidence_label(g.g0.flags.evidence.class),
            },
            "g1": {
                "master_volume_raw": g.g1.level.raw,
                "master_volume_gain_db_approximation": g.g1.level.gain_db_approximation,
                "master_volume_in_verified_window": g.g1.level.in_runtime_verified_window,
                "master_volume_evidence": evidence_label(g.g1.level.evidence.class),
                "gate_open": g.g1.gate.open,
                "editable_in_draft": false,
                "editable_reason": "core exposes no global device-write path (GLOBAL_DEVICE_WRITES_SUPPORTED=false); read-only in Q1",
            },
            "g2": {"status": "unknown_opaque", "evidence": evidence_label(g.g2.evidence.class)},
            "note": "globals are read-only in Q1; preserved raw in presets/backup",
        }),
        Err(e) => {
            json!({"status": "unknown", "error": e.to_string(), "raw_hex": hex_lower(globals)})
        }
    }
}

fn capabilities_json(state: &BridgeState) -> Value {
    let mode = state.mode.as_str();
    let real_blocked = true;
    json!({
        "q1_schema_version": Q1_SCHEMA_VERSION,
        "schema_version": SCHEMA_VERSION,
        "mode": mode,
        // Hard Q1 invariant, enforced in Rust (not only UI):
        "real_apply_blocked": real_blocked,
        "hardware_write": "blocked_E_H2_NOT_REQUESTED",
        "apply_to_device": {"status": "blocked", "reason": "E_H2_NOT_REQUESTED: H2 physical writes are not requested in Q1; this bridge has no A1/write API"},
        "restore_to_device": {"status": "blocked", "reason": "E_H2_NOT_REQUESTED (restore preview/diff only)"},
        "preset_restore_to_device": {"status": "blocked", "reason": "E_H2_NOT_REQUESTED"},
        "simulator_fallback_on_real_failure": false,
        "live_measurement_capture": {"status": "NOT_IMPLEMENTED", "reason": "no playback/capture adapter exists in the SDK; import/offline analysis only. Never auto-plays on real speakers."},
        "live_measurement_playback": {"status": "NOT_IMPLEMENTED"},
        "measurement_import": {"status": "implemented", "formats": ["csv_frequency_response", "wav_waveform_base64", "demo_csv", "demo_wav_impulse"]},
        "auto_eq": {"status": "implemented_proposal_only", "apply": "preview_into_draft_only"},
        "auto_ta_manual": {"status": "implemented_proposal_only", "raw_encoding": "INFERRED (core48k raw/48000 provisional; dcp680 hypothesis)", "apply": "preview_into_draft_only_with_explicit_opt_in"},
        "auto_ta_acoustic": {"status": "implemented_proposal_only_fail_closed", "apply": "preview_into_draft_only_with_explicit_opt_in"},
        "h1_export": {"status": "implemented_read_only", "blocks": "verified 15-block list (group 0x03 x5 + group 0x04 x10, slot 0)"},
        "routing_mode_change": {"status": "unsupported", "reason": "G0 mode/source semantics UNKNOWN in core; read-only"},
        "limiter_controls": {"status": "unsupported_read_only", "reason": "r34..r36 limiter/unknown records are never writable controls (core LIMITER_CONTROLS_WRITABLE=false)"},
        "peq_band_bypass": {"status": "unsupported", "reason": "r31[6] is UNKNOWN and is NOT an EQ bypass/enable (PEQ_R31_6_NOTE); band bypass disabled with reason"},
        "crossover_type_slope": {"status": "unsupported_read_only", "reason": "type/slope/filter codes are DCP680 candidates only (UNKNOWN/INFERRED for ZAC); frequency words only are draft-editable"},
        "globals_edit": {"status": "unsupported_read_only", "reason": "core GLOBAL_DEVICE_WRITES_SUPPORTED=false"},
        "fields": {
            "peq": {
                "bands_per_channel": 31,
                "editable": ["freq_hz (20..=20000 Hz candidate)", "gain_db (raw 0..=1200, db=raw*0.1-60 INFERRED)", "bandwidth_octaves (raw 0..=1000, oct=raw*0.01+0.05 INFERRED)"],
                "derived_q": "Q = sqrt(2^N)/(2^N-1) from octave bandwidth (documented conversion, not raw/100)",
                "bypass": "unsupported (see peq_band_bypass)",
                "duplicate_frequencies": "allowed; never normalised/sorted",
                "unknown_pad_bytes": "bytes +6..+7 preserved exactly"
            },
            "output": {
                "gain_db": "raw 480..=600 verified window (-12.0..=0.0 dB, evidence-scoped); wider raw rejected in draft edit",
                "enabled": "raw 0/1 (enable byte; mute = !enabled; distinct semantics)",
                "polarity_inverted": "raw 0/1 (Normal/Reverse)",
                "delay_raw": "u16 transport; H3-tested set {0,5,10,20}; other values accepted in draft ONLY as explicitly provisional (raw/48000 INFERRED) edits — see set_delay_raw"
            },
            "crossover": {"hpf_freq_hz": "1..=20000 Hz draft-editable (core R32)", "lpf_freq_hz": "1..=20000 Hz draft-editable", "type_slopes_family": "unsupported_read_only"},
            "routing": {"lanes": "8 per channel (r33); draft edits restricted to 0x00/0x64 by core conservative policy; lanes outside verified values are read-only", "side_semantics": "INFERRED hypothesis only"}
        },
        "evidence": {
            "ack_verified": false,
            "ram_readback_verified": state.connection == ConnectionStateLabel::Ready,
            "dsp_effect_verified": false,
            "persisted_verified": false,
            "note": "ACK, RAM readback, measured audio effect and verified EEPROM persistence are distinct states; only RAM readback of a successful read is claimed"
        }
    })
}

// ---------------------------------------------------------------------------
// State document (zac_q1_state_json / get_state)
// ---------------------------------------------------------------------------

fn state_document(state: &BridgeState) -> Value {
    let q1 = &state.q1;
    let simulated = state.mode == BridgeMode::Simulator;
    let (snap_channels, globals_v, snapshot_meta) = match &q1.snapshot {
        Some(snap) => {
            let chans: Vec<Value> = (0..10_usize)
                .map(|idx| {
                    let ch = ChannelId::new((idx + 1) as u8).expect("1..=10");
                    decoded_channel_json(ch, &snap.bank04[idx], ResponseSource::Snapshot, None)
                })
                .collect();
            let meta = json!({
                "present": true,
                "generation": snap.generation,
                "mode": snap.mode,
                "firmware": snap.firmware,
                "vid_pid": snap.vid_pid,
                "serial": snap.serial,
                "source": snap.source,
                "simulated": snap.simulated,
                "connected_at_unix_ms": snap.connected_at_unix_ms,
                "bank04_sha256": bank_digest(&snap.bank04),
                "bank03_sha256": if snap.has_bank03 { Some(sha256_hex(&snap.bank03.concat())) } else { None },
                "globals_sha256": if snap.has_globals { Some(sha256_hex(&snap.globals)) } else { None },
                "has_h1_export_data": q1.has_h1_export_data,
                "channels_data_status": q1.channels_data_status,
            });
            (chans, globals_json(&snap.globals, snap.has_globals), meta)
        }
        None => {
            let chans: Vec<Value> = (1..=10_u8)
                .filter_map(|n| ChannelId::new(n).ok())
                .map(|ch| unknown_q1_channel(ch, "no_session"))
                .collect();
            (
                chans,
                globals_json(&[0_u8; GLOBALS_LEN], false),
                json!({"present": false, "generation": state.snapshot_generation, "has_h1_export_data": false}),
            )
        }
    };
    let (draft_v, dirty_count) = match &q1.draft {
        Some(draft) => {
            let chans: Vec<Value> = (0..10_usize)
                .map(|idx| {
                    let ch = ChannelId::new((idx + 1) as u8).expect("1..=10");
                    decoded_channel_json(ch, &draft.bank04[idx], ResponseSource::Draft, None)
                })
                .collect();
            let (n, per) = q1.dirty_summary();
            (
                json!({
                    "present": true,
                    "source_snapshot_generation": draft.source_generation,
                    "origin": draft.origin,
                    "dirty_count": n,
                    "per_channel_changed_fields": per,
                    "field_origins": draft.field_origins,
                    "bank04_sha256": bank_digest(&draft.bank04),
                    "channels": chans,
                    "history": {
                        "undo_depth": q1.undo_stack.len(),
                        "redo_depth": q1.redo_stack.len(),
                        "undo_labels": q1.undo_labels,
                        "redo_labels": q1.redo_labels,
                        "max_depth": MAX_HISTORY,
                    },
                }),
                n,
            )
        }
        None => (
            json!({"present": false, "dirty_count": 0, "per_channel_changed_fields": [], "channels": []}),
            0,
        ),
    };
    json!({
        "ok": true,
        "q1_schema_version": Q1_SCHEMA_VERSION,
        "schema_version": SCHEMA_VERSION,
        "command": "get_state",
        "mode": state.mode.as_str(),
        "simulated": simulated,
        "connection": {
            "state": state.connection.as_str(),
            "error": state.error.clone(),
            "vid_pid": state.vid_pid.clone(),
            "serial": state.serial.clone(),
            "transport": state.transport_label.clone(),
            "firmware": state.firmware.clone(),
            "read_only": true,
            "connection_id": q1.connection_id,
            "connected_at_unix_ms": q1.connected_at_unix_ms,
        },
        "source": state.source_label.clone().unwrap_or_default(),
        "snapshot_generation": state.snapshot_generation,
        "snapshot": snapshot_meta,
        "globals": globals_v,
        "channels": snap_channels,
        "draft": draft_v,
        "dirty_count": dirty_count,
        "selected_channel": null,
        "capabilities": capabilities_json(state),
        "events": state.events.iter().map(|e| e.to_json()).collect::<Vec<_>>(),
        "log_text": state.log_text(),
        "read_only_hardware": true,
        "real_apply_blocked": true,
        "evidence": {
            "ack_verified": false,
            "ram_readback_verified": state.connection == ConnectionStateLabel::Ready,
            "dsp_effect_verified": false,
            "persisted_verified": false,
        },
    })
}

/// Q1-07 High-1 + Q1-09 R2-1: generation guard for MUTATING commands.
///
/// Once a real generation exists (`snapshot_generation >= 1`),
/// `expected_generation` is MANDATORY: absent or zero is refused with
/// `E_MISSING_GENERATION` (fail-closed; the explicit zero is never a
/// "don't care" value), a mismatched value with `E_STALE_GENERATION`.
/// Read-only commands never call this.
///
/// Generation 0 is the never-connected/offline-only bootstrap state (a
/// fresh `BridgeState`, before the first connect/disconnect/fail bumps
/// the generation to >= 1). There is no connected snapshot or draft yet
/// to protect, so absent/zero is accepted as the explicit bootstrapped
/// generation and the documented offline flows work on a fresh launch
/// (`preset_load`, `preset_import`, `measurement_demo`/CSV import). Any
/// nonzero expectation mismatching 0 is still refused as stale.
fn check_generation(state: &BridgeState, args: &Value, command: &str) -> Result<(), Value> {
    let expected = arg_u64(args, "expected_generation");
    if state.snapshot_generation == 0 {
        match expected {
            None | Some(0) => return Ok(()),
            Some(expected) => {
                return Err(err_named(
                    command,
                    "E_STALE_GENERATION",
                    format!(
                        "stale generation: expected {expected}, current 0 (never-connected bootstrap) — re-read state first"
                    ),
                ));
            }
        }
    }
    let Some(expected) = expected else {
        return Err(err_named(
            command,
            "E_MISSING_GENERATION",
            "expected_generation is required for mutating commands (re-read state first)",
        ));
    };
    if expected == 0 {
        return Err(err_named(
            command,
            "E_MISSING_GENERATION",
            "expected_generation=0 is invalid for mutating commands (no snapshot generation 0 exists)",
        ));
    }
    if expected != state.snapshot_generation {
        return Err(err_named(
            command,
            "E_STALE_GENERATION",
            format!(
                "stale generation: expected {expected}, current {} — re-read state first",
                state.snapshot_generation
            ),
        ));
    }
    Ok(())
}

fn require_draft<'a>(state: &'a BridgeState, command: &str) -> Result<&'a DraftModel, Value> {
    state.q1.draft.as_ref().ok_or_else(|| {
        err_named(
            command,
            "E_NO_DRAFT",
            "no draft (connect and take a snapshot first; edits never touch the snapshot)",
        )
    })
}

fn channel_index(channel: ChannelId) -> usize {
    usize::from(channel.block_index())
}

#[allow(clippy::too_many_arguments)]
fn mutate_channel<F>(
    state: &mut BridgeState,
    args: &Value,
    command: &str,
    label: &str,
    field_key: &str,
    f: F,
) -> CmdResult
where
    F: FnOnce(&[u8; BLOCK_LEN]) -> Result<[u8; BLOCK_LEN], String>,
{
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    let idx = channel_index(channel);
    let new_block = {
        let draft = require_draft(state, command)?;
        f(&draft.bank04[idx]).map_err(|m| err_named(command, "E_VALIDATION", m))?
    };
    // Validate through core safety policy for the touched records before
    // committing (unknown bytes preserved by the core patchers; this is a
    // second, independent guard).
    state.q1.push_history(label.to_owned());
    {
        let draft = state.q1.draft.as_mut().expect("draft exists");
        draft.bank04[idx] = new_block;
        draft
            .field_origins
            .insert(field_key.to_owned(), label.to_owned());
    }
    state.record(BridgeEvent::info(format!(
        "draft edit ({label}) on {} — snapshot untouched, no hardware write",
        channel.label()
    )));
    Ok(state_document(state))
}

fn patch_response_note() -> Value {
    json!({"note": "draft response recomputed by Rust nominal model (source=draft, measured=false)"})
}

// ---------------------------------------------------------------------------
// Edit commands
// ---------------------------------------------------------------------------

fn cmd_set_peq_band(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "set_peq_band";
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    let band = args
        .get("band")
        .and_then(Value::as_u64)
        .ok_or_else(|| err_named(command, "E_VALIDATION", "band (0..=30) is required"))?;
    if band > 30 {
        return fail(
            command,
            "E_VALIDATION",
            format!("band {band} outside 0..=30"),
        );
    }
    let work = |block: &[u8; BLOCK_LEN]| -> Result<[u8; BLOCK_LEN], String> {
        let mut cur: [u8; BLOCK_LEN] = *block;
        let mut any = false;
        if let Some(v) = args.get("freq_hz") {
            let hz = v.as_i64().ok_or("freq_hz must be an integer Hz value")?;
            cur = patch_peq_block(
                &cur,
                i64::try_from(band).map_err(|_| "band")?,
                PeqField::Freq,
                hz,
            )
            .map_err(|e| e.to_string())?;
            any = true;
        }
        if let Some(v) = args.get("gain_db") {
            let db = v.as_f64().ok_or("gain_db must be a number")?;
            if !db.is_finite() {
                return Err("gain_db must be finite".to_owned());
            }
            let raw = zac009_core::fields::peq::gain_db_to_raw_candidate(db)
                .map_err(|e| e.to_string())?;
            cur = patch_peq_block(
                &cur,
                i64::try_from(band).map_err(|_| "band")?,
                PeqField::Gain,
                i64::from(raw),
            )
            .map_err(|e| e.to_string())?;
            any = true;
        }
        if let Some(v) = args.get("bandwidth_octaves") {
            let oct = v.as_f64().ok_or("bandwidth_octaves must be a number")?;
            if !oct.is_finite() {
                return Err("bandwidth_octaves must be finite".to_owned());
            }
            let raw =
                zac009_core::fields::peq::bandwidth_oct_to_raw(oct).map_err(|e| e.to_string())?;
            cur = patch_peq_block(
                &cur,
                i64::try_from(band).map_err(|_| "band")?,
                PeqField::Q,
                i64::from(raw),
            )
            .map_err(|e| e.to_string())?;
            any = true;
        }
        if args.get("q").is_some() {
            return Err("q is derived from octave bandwidth (Q = sqrt(2^N)/(2^N-1)); edit bandwidth_octaves instead".to_owned());
        }
        if args.get("bypass").is_some()
            || args.get("enabled").is_some()
                && args.get("bandwidth_octaves").is_none()
                && args.get("gain_db").is_none()
                && args.get("freq_hz").is_none()
        {
            return Err("PEQ band bypass/enable is unsupported: r31[6] is UNKNOWN and is NOT a bypass (core PEQ_R31_6_NOTE)".to_owned());
        }
        if !any {
            return Err(
                "at least one of freq_hz, gain_db, bandwidth_octaves is required".to_owned(),
            );
        }
        // Safety guard: unknown pad bytes + tail preserved.
        let s = (band as usize) * 8;
        if cur[s + 6] != block[s + 6] || cur[s + 7] != block[s + 7] {
            return Err("internal: unknown pad bytes would change (refused)".to_owned());
        }
        if cur[248..296] != block[248..296] {
            return Err("internal: tail outside PEQ would change (refused)".to_owned());
        }
        Ok(cur)
    };
    let field_key = format!("{}.peq[{band}]", channel.label());
    let mut doc = mutate_channel(
        state,
        args,
        command,
        &format!("set_peq_band {field_key}"),
        &field_key,
        work,
    )?;
    if let Some(o) = doc.as_object_mut() {
        o.insert("applied".to_owned(), json!(true));
        o.insert("hardware_write".to_owned(), json!(false));
        o.insert("patch_note".to_owned(), patch_response_note());
    }
    Ok(doc)
}

fn cmd_set_output(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "set_output";
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    let work = |block: &[u8; BLOCK_LEN]| -> Result<[u8; BLOCK_LEN], String> {
        let mut cur: [u8; BLOCK_LEN] = *block;
        let mut any = false;
        if let Some(v) = args.get("enabled") {
            let b = v.as_bool().ok_or("enabled must be a boolean")?;
            cur = patch_r31_block(&cur, OutputField::Enable, i64::from(b))
                .map_err(|e| e.to_string())?;
            any = true;
        }
        if let Some(v) = args.get("muted") {
            let b = v.as_bool().ok_or("muted must be a boolean")?;
            cur = patch_r31_block(&cur, OutputField::Enable, i64::from(!b))
                .map_err(|e| e.to_string())?;
            any = true;
        }
        if let Some(v) = args.get("polarity_inverted") {
            let b = v.as_bool().ok_or("polarity_inverted must be a boolean")?;
            cur = patch_r31_block(&cur, OutputField::Polarity, i64::from(b))
                .map_err(|e| e.to_string())?;
            any = true;
        }
        if let Some(v) = args.get("gain_db") {
            let db = v.as_f64().ok_or("gain_db must be a number")?;
            if !db.is_finite() {
                return Err("gain_db must be finite".to_owned());
            }
            let raw = zac009_core::fields::output::output_gain_db_to_raw_verified(db)
                .map_err(|e| e.to_string())?;
            cur = patch_r31_block(&cur, OutputField::Level, i64::from(raw))
                .map_err(|e| e.to_string())?;
            any = true;
        }
        if let Some(v) = args.get("gain_raw") {
            let raw = v.as_i64().ok_or("gain_raw must be an integer")?;
            if !(i64::from(R31_GAIN_RAW_MIN)..=i64::from(R31_GAIN_RAW_MAX)).contains(&raw) {
                return Err(format!(
                    "gain_raw {raw} outside verified window {}..={} (draft policy; wider values refused, never clamped)",
                    R31_GAIN_RAW_MIN, R31_GAIN_RAW_MAX
                ));
            }
            cur = patch_r31_block(&cur, OutputField::Level, raw).map_err(|e| e.to_string())?;
            any = true;
        }
        if cur[248 + 6] != block[248 + 6] || cur[248 + 7] != block[248 + 7] {
            return Err("internal: r31 unknown bytes 6..7 would change (refused)".to_owned());
        }
        if !any {
            return Err(
                "at least one of enabled/muted/polarity_inverted/gain_db/gain_raw is required"
                    .to_owned(),
            );
        }
        Ok(cur)
    };
    let field_key = format!("{}.output", channel.label());
    let mut doc = mutate_channel(
        state,
        args,
        command,
        &format!("set_output {field_key}"),
        &field_key,
        work,
    )?;
    if let Some(o) = doc.as_object_mut() {
        o.insert("applied".to_owned(), json!(true));
        o.insert("hardware_write".to_owned(), json!(false));
        o.insert("semantics".to_owned(), json!({
            "mute_vs_enable": "mute is derived as !enabled (single r31 enable byte 0x00/0x01); they are not independent controls",
            "gain_window": format!("raw {}..={} (-12.0..=0.0 dB), TEST-006 verified window only", R31_GAIN_RAW_MIN, R31_GAIN_RAW_MAX),
        }));
    }
    Ok(doc)
}

fn cmd_set_delay_raw(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "set_delay_raw";
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    let raw = args
        .get("delay_raw")
        .and_then(Value::as_i64)
        .ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                "delay_raw (integer 0..=65535) is required",
            )
        })?;
    if !(0..=65535).contains(&raw) {
        return fail(
            command,
            "E_VALIDATION",
            format!("delay_raw {raw} outside u16 transport 0..=65535"),
        );
    }
    let provisional = arg_bool(args, "provisional", false);
    let verified: Vec<i64> = TIME_ALIGNMENT_VERIFIED_RAW_VALUES
        .iter()
        .map(|v| i64::from(*v))
        .collect();
    if !verified.contains(&raw) && !provisional {
        return Err(err_named(
            command,
            "E_PROVISIONAL_ENCODING_REQUIRED",
            format!(
                "delay_raw {raw} is outside the H3-tested set {verified:?}; \
                 provisional encoding raw/48000 is INFERRED — pass provisional:true to edit the draft explicitly"
            ),
        ));
    }
    let work = |block: &[u8; BLOCK_LEN]| -> Result<[u8; BLOCK_LEN], String> {
        let cur = patch_r31_block(block, OutputField::Time, raw).map_err(|e| e.to_string())?;
        if cur[248 + 6] != block[248 + 6] || cur[248 + 7] != block[248 + 7] {
            return Err("internal: r31 unknown bytes would change (refused)".to_owned());
        }
        Ok(cur)
    };
    let field_key = format!("{}.output.delay_raw", channel.label());
    let mut doc = mutate_channel(
        state,
        args,
        command,
        &format!("set_delay_raw {field_key}={raw}"),
        &field_key,
        work,
    )?;
    if let Some(o) = doc.as_object_mut() {
        o.insert("applied".to_owned(), json!(true));
        o.insert("hardware_write".to_owned(), json!(false));
        o.insert(
            "provisional_encoding".to_owned(),
            json!(provisional && !verified.contains(&raw)),
        );
        o.insert("encoding".to_owned(), json!({
            "model": "raw / 48000 (INFERRED)",
            "evidence": evidence_label(TIME_ALIGNMENT_ENCODING_CLASSIFICATION),
            "delay_ms_provisional": num_or_null(raw_from_delay_ms(0.0).map(|_| (raw as f64) / 48.0).unwrap_or(f64::NAN)),
            "verified_raw_values": verified,
            "note": "raw/48000 is a PROVISIONAL INFERRED encoding, not a verified hardware mapping; max delay UNKNOWN",
        }));
    }
    Ok(doc)
}

fn cmd_set_crossover_freq(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "set_crossover_freq";
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    for bad in [
        "family",
        "filter_family",
        "order",
        "slope",
        "type_code",
        "slope_code",
        "hpf_type",
        "lpf_type",
        "hpf_slope",
        "lpf_slope",
        "hpf_enabled",
        "lpf_enabled",
        "enabled",
    ] {
        if args.get(bad).is_some() {
            return fail(
                command,
                "E_UNSUPPORTED_FIELD",
                format!(
                    "{bad} is unsupported: crossover family/order/slope/toggles are UNKNOWN for ZAC-009 \
                 (DCP680 candidates only; core CROSSOVER_TOGGLES_SUPPORTED=false). Only cutoff Hz is draft-editable."
                ),
            );
        }
    }
    let work = |block: &[u8; BLOCK_LEN]| -> Result<[u8; BLOCK_LEN], String> {
        let mut cur: [u8; BLOCK_LEN] = *block;
        let mut any = false;
        if let Some(v) = args.get("hpf_freq_hz") {
            let hz = v.as_i64().ok_or("hpf_freq_hz must be an integer")?;
            cur = patch_r32_block(&cur, CrossoverField::HpfFreq, hz).map_err(|e| e.to_string())?;
            any = true;
        }
        if let Some(v) = args.get("lpf_freq_hz") {
            let hz = v.as_i64().ok_or("lpf_freq_hz must be an integer")?;
            cur = patch_r32_block(&cur, CrossoverField::LpfFreq, hz).map_err(|e| e.to_string())?;
            any = true;
        }
        if !any {
            return Err(
                "at least one of hpf_freq_hz / lpf_freq_hz (1..=20000) is required".to_owned(),
            );
        }
        // Code bytes 2,3,6,7 preserved.
        for off in [258_usize, 259, 262, 263] {
            if cur[off] != block[off] {
                return Err("internal: crossover code byte would change (refused)".to_owned());
            }
        }
        Ok(cur)
    };
    let field_key = format!("{}.crossover", channel.label());
    let mut doc = mutate_channel(
        state,
        args,
        command,
        &format!("set_crossover_freq {field_key}"),
        &field_key,
        work,
    )?;
    if let Some(o) = doc.as_object_mut() {
        o.insert("applied".to_owned(), json!(true));
        o.insert("hardware_write".to_owned(), json!(false));
        o.insert("unsupported".to_owned(), json!({
            "family_order_slope": "unsupported_read_only (UNKNOWN for ZAC; DCP680 candidates only)",
            "toggles": "unsupported (CROSSOVER_TOGGLES_SUPPORTED=false)",
        }));
    }
    Ok(doc)
}

fn cmd_set_routing_lane(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "set_routing_lane";
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    let lane = args
        .get("lane")
        .and_then(Value::as_i64)
        .ok_or_else(|| err_named(command, "E_VALIDATION", "lane (0..=7) is required"))?;
    if !(0..=7).contains(&lane) {
        return fail(
            command,
            "E_VALIDATION",
            format!("lane {lane} outside 0..=7"),
        );
    }
    let value = args.get("value").and_then(Value::as_i64).ok_or_else(|| {
        err_named(
            command,
            "E_VALIDATION",
            "value is required (0x00=0 or 0x64=100 only)",
        )
    })?;
    if value != 0 && value != 100 {
        return fail(
            command,
            "E_VALIDATION",
            format!(
                "routing lane value {value} refused: draft edits allow only 0x00 (0) / 0x64 (100) \
             (core conservative verified values); never clamped"
            ),
        );
    }
    // Also refuse when the RESULTING row would contain non-conservative
    // values elsewhere (core patch_r33_block_conservative enforces this).
    let work = |block: &[u8; BLOCK_LEN]| -> Result<[u8; BLOCK_LEN], String> {
        patch_r33_block_conservative(block, lane, value).map_err(|e| e.to_string())
    };
    let field_key = format!("{}.routing.lane[{lane}]", channel.label());
    let mut doc = mutate_channel(
        state,
        args,
        command,
        &format!("set_routing_lane {field_key}={value}"),
        &field_key,
        work,
    )?;
    if let Some(o) = doc.as_object_mut() {
        o.insert("applied".to_owned(), json!(true));
        o.insert("hardware_write".to_owned(), json!(false));
        o.insert(
            "routing_mode_change".to_owned(),
            json!("unsupported: no routing mode/source changes in Q1"),
        );
    }
    Ok(doc)
}

fn cmd_copy_channel(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "copy_channel";
    check_generation(state, args, command)?;
    let from = parse_channel_arg(&json!({"channel": args.get("from_channel")}), command).map_err(
        |_| {
            err_named(
                command,
                "E_VALIDATION",
                "from_channel (H1..H10) is required",
            )
        },
    )?;
    let to = parse_channel_arg(&json!({"channel": args.get("to_channel")}), command)
        .map_err(|_| err_named(command, "E_VALIDATION", "to_channel (H1..H10) is required"))?;
    if from == to {
        return fail(
            command,
            "E_VALIDATION",
            "from_channel and to_channel must differ (explicit pair required)",
        );
    }
    let fields: Vec<String> = args
        .get("fields")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_else(|| {
            vec![
                "peq".to_owned(),
                "crossover".to_owned(),
                "output".to_owned(),
                "routing".to_owned(),
            ]
        });
    for f in &fields {
        if !matches!(f.as_str(), "peq" | "crossover" | "output" | "routing") {
            return fail(
                command,
                "E_VALIDATION",
                format!("unknown copy field {f:?} (allowed: peq, crossover, output, routing)"),
            );
        }
    }
    require_draft(state, command)?;
    let src = state.q1.draft.as_ref().expect("checked").bank04[channel_index(from)];
    let mut dst = state.q1.draft.as_ref().expect("checked").bank04[channel_index(to)];
    if fields.iter().any(|f| f == "peq") {
        dst[0..248].copy_from_slice(&src[0..248]);
    }
    if fields.iter().any(|f| f == "output") {
        // r31 bytes 0..5 only; unknown 6..7 of the TARGET are preserved.
        dst[248..254].copy_from_slice(&src[248..254]);
    }
    if fields.iter().any(|f| f == "crossover") {
        // r32 freq words only; code bytes of target preserved.
        dst[256..258].copy_from_slice(&src[256..258]);
        dst[260..262].copy_from_slice(&src[260..262]);
    }
    if fields.iter().any(|f| f == "routing") {
        dst[264..272].copy_from_slice(&src[264..272]);
    }
    let label = format!("copy_channel {}->{} {:?}", from.label(), to.label(), fields);
    let field_key = format!("{}.copy_from_{}", to.label(), from.label());
    state.q1.push_history(label.clone());
    if let Some(draft) = state.q1.draft.as_mut() {
        draft.bank04[channel_index(to)] = dst;
        draft.field_origins.insert(field_key, label);
    }
    Ok(state_document(state))
}

fn cmd_revert(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "revert_draft";
    check_generation(state, args, command)?;
    require_draft(state, command)?;
    let all = arg_bool(args, "all", false);
    if all {
        let snap = state
            .q1
            .snapshot
            .clone()
            .ok_or_else(|| err_named(command, "E_NO_SNAPSHOT", "no snapshot to revert to"))?;
        state.q1.push_history("revert_draft all".to_owned());
        if let Some(draft) = state.q1.draft.as_mut() {
            draft.bank04 = snap.bank04.clone();
            draft.field_origins.clear();
            draft.field_origins.insert(
                "revert".to_owned(),
                "all channels reset to snapshot".to_owned(),
            );
        }
        state.record(BridgeEvent::info(
            "draft reverted to snapshot (all channels; history kept for undo)",
        ));
        return Ok(state_document(state));
    }
    let channel = parse_channel_arg(args, command)?;
    let snap = state
        .q1
        .snapshot
        .clone()
        .ok_or_else(|| err_named(command, "E_NO_SNAPSHOT", "no snapshot to revert to"))?;
    let idx = channel_index(channel);
    state
        .q1
        .push_history(format!("revert_draft {}", channel.label()));
    if let Some(draft) = state.q1.draft.as_mut() {
        draft.bank04[idx] = snap.bank04[idx];
        draft
            .field_origins
            .retain(|k, _| !k.starts_with(&format!("{}.", channel.label())));
        draft.field_origins.insert(
            format!("{}.revert", channel.label()),
            "channel reset to snapshot".to_owned(),
        );
    }
    Ok(state_document(state))
}

fn cmd_reset_draft(state: &mut BridgeState, args: &Value) -> CmdResult {
    let mut a = args.clone();
    if let Some(o) = a.as_object_mut() {
        o.insert("all".to_string(), json!(true));
    }
    cmd_revert(state, &a)
}

fn cmd_undo_redo(state: &mut BridgeState, args: &Value, command: &str) -> CmdResult {
    check_generation(state, args, command)?;
    require_draft(state, command)?;
    if command == "undo_draft" {
        let prev = state
            .q1
            .undo_stack
            .pop()
            .ok_or_else(|| err_named(command, "E_NOTHING_TO_UNDO", "undo history is empty"))?;
        let label = state
            .q1
            .undo_labels
            .pop()
            .unwrap_or_else(|| "undo".to_owned());
        let current = state.q1.draft.as_ref().expect("checked").bank04.clone();
        state.q1.redo_stack.push(current);
        state.q1.redo_labels.push(label.clone());
        if state.q1.redo_stack.len() > MAX_HISTORY {
            state.q1.redo_stack.remove(0);
            state.q1.redo_labels.remove(0);
        }
        state.q1.restore_history(prev, &format!("undo:{label}"));
    } else {
        let next = state
            .q1
            .redo_stack
            .pop()
            .ok_or_else(|| err_named(command, "E_NOTHING_TO_REDO", "redo history is empty"))?;
        let label = state
            .q1
            .redo_labels
            .pop()
            .unwrap_or_else(|| "redo".to_owned());
        let current = state.q1.draft.as_ref().expect("checked").bank04.clone();
        state.q1.undo_stack.push(current);
        state.q1.undo_labels.push(label.clone());
        if state.q1.undo_stack.len() > MAX_HISTORY {
            state.q1.undo_stack.remove(0);
            state.q1.undo_labels.remove(0);
        }
        state.q1.restore_history(next, &format!("redo:{label}"));
    }
    Ok(state_document(state))
}

// ---------------------------------------------------------------------------
// Measurement import / preview / demo fixtures
// ---------------------------------------------------------------------------

const DEMO_CSV: &str = "# source: DEMO synthetic measurement (fixture, not a real capture)\n\
# provenance: deterministic demo curve with a +3 dB bump near 500 Hz (labelled DEMO)\n\
# sample_rate_hz: 48000\n\
# mic: DEMO (no real microphone; calibration not validated)\n\
frequency_hz,magnitude_db\n\
20,3.0\n50,3.0\n100,3.0\n200,2.5\n316,2.0\n500,3.0\n630,2.0\n1000,0.0\n2000,0.0\n4000,0.0\n8000,0.0\n16000,0.0\n20000,0.0\n";

fn demo_measurement() -> Measurement {
    parse_measurement_csv(DEMO_CSV).expect("embedded DEMO csv is valid")
}

fn demo_wav_impulses() -> Vec<(String, Vec<f64>)> {
    // Deterministic clean delta impulses (DEMO-labelled synthetic traces).
    let len = 512_usize;
    let mut reference = vec![0.0_f64; len];
    reference[200] = 1.0;
    let mut speaker = vec![0.0_f64; len];
    speaker[192] = 0.9; // arrives 8 samples earlier => +8/48000 s electronic delay
    speaker[191] = 0.18;
    speaker[193] = 0.18;
    vec![("H1".to_owned(), reference), ("H2".to_owned(), speaker)]
}

fn measurement_summary(
    id: &str,
    stored: &StoredMeasurement,
    channel_label: &Option<String>,
) -> Value {
    match stored {
        StoredMeasurement::Csv(m) => json!({
            "measurement_id": id,
            "kind": stored.kind_label(),
            "channel_label": channel_label,
            "source": m.metadata.source,
            "provenance": m.metadata.provenance,
            "sample_rate_hz": m.metadata.sample_rate_hz,
            "microphone": m.metadata.microphone,
            "calibration": m.metadata.calibration,
            "spl_calibrated": false,
            "magnitude_unit": match m.magnitude_unit { zac009_analysis::measurement::MagnitudeUnit::Db => "dB", zac009_analysis::measurement::MagnitudeUnit::Linear => "linear" },
            "points": m.frequencies_hz.len(),
            "warnings": m.warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "measured": true,
            "calibrated_spl": false,
            "note": "imported measurement data (relative/uncalibrated unless a validated chain is supplied by the caller; never claimed here)",
        }),
        StoredMeasurement::Wav(w) => json!({
            "measurement_id": id,
            "kind": stored.kind_label(),
            "channel_label": channel_label,
            "source": "imported-wav",
            "sample_rate_hz": w.sample_rate_hz,
            "channels": w.channels,
            "frames": w.frames,
            "bits_per_sample": w.bits_per_sample,
            "encoding": format!("{:?}", w.encoding),
            "spl_calibrated": false,
            "calibrated_spl": false,
            "warnings": w.warnings.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>(),
            "note": "WAV waveform import (raw/normalised samples, uncalibrated; no capture/playback performed)",
        }),
    }
}

fn store_measurement(
    state: &mut BridgeState,
    stored: StoredMeasurement,
    channel_label: Option<String>,
) -> Result<String, Value> {
    if state.q1.measurements.len() >= MAX_MEASUREMENTS {
        return Err(err_named(
            "measurement_import",
            "E_VALIDATION",
            format!("measurement library full ({MAX_MEASUREMENTS} entries); delete one first"),
        ));
    }
    state.q1.measurement_seq += 1;
    let id = format!("m{}", state.q1.measurement_seq);
    state
        .q1
        .measurements
        .push((id.clone(), stored, channel_label));
    Ok(id)
}

fn find_measurement<'a>(
    state: &'a BridgeState,
    id: &str,
) -> Option<&'a (String, StoredMeasurement, Option<String>)> {
    state.q1.measurements.iter().find(|(mid, _, _)| mid == id)
}

fn cmd_measurement_import_csv(state: &mut BridgeState, args: &Value, demo: bool) -> CmdResult {
    let command = if demo {
        "measurement_demo"
    } else {
        "measurement_import_csv"
    };
    check_generation(state, args, command)?;
    let text: String = if demo {
        DEMO_CSV.to_owned()
    } else {
        arg_str(args, "content")
            .ok_or_else(|| err_named(command, "E_VALIDATION", "content (CSV text) is required"))?
            .to_owned()
    };
    let measurement = parse_measurement_csv(&text).map_err(|e| {
        err_named(
            command,
            "E_MEASUREMENT_IMPORT",
            format!("CSV measurement rejected: {e}"),
        )
    })?;
    let channel_label = arg_str(args, "channel_label").map(ToOwned::to_owned);
    let id = store_measurement(state, StoredMeasurement::Csv(measurement), channel_label)?;
    let stored = find_measurement(state, &id).expect("just stored");
    let summary = measurement_summary(&id, &stored.1, &stored.2);
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "measurement": summary,
        "demo_label": if demo { json!("DEMO synthetic fixture — not a real capture") } else { Value::Null },
        "hardware_write": false, "offline_analysis": true,
    }))
}

fn cmd_measurement_import_wav(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "measurement_import_wav";
    check_generation(state, args, command)?;
    let b64 = arg_str(args, "content_base64")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "content_base64 is required"))?;
    let bytes = base64_decode_strict(b64).ok_or_else(|| {
        err_named(
            command,
            "E_MEASUREMENT_IMPORT",
            "invalid base64 WAV content",
        )
    })?;
    let file = parse_wav(&bytes).map_err(|e| {
        err_named(
            command,
            "E_MEASUREMENT_IMPORT",
            format!("WAV rejected: {e}"),
        )
    })?;
    let channel_label = arg_str(args, "channel_label").map(ToOwned::to_owned);
    let id = store_measurement(state, StoredMeasurement::Wav(file), channel_label)?;
    let stored = find_measurement(state, &id).expect("just stored");
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "measurement": measurement_summary(&id, &stored.1, &stored.2),
        "hardware_write": false, "offline_analysis": true,
        "live_capture": "NOT_IMPLEMENTED (import only; no playback/capture is ever started)",
    }))
}

fn cmd_measurement_list(state: &BridgeState) -> CmdResult {
    let items: Vec<Value> = state
        .q1
        .measurements
        .iter()
        .map(|(id, s, ch)| measurement_summary(id, s, ch))
        .collect();
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": "measurement_list", "measurements": items,
        "capabilities": {
            "live_capture": "NOT_IMPLEMENTED",
            "live_playback": "NOT_IMPLEMENTED",
            "note": "No safe capture/playback adapter exists in the SDK; the bridge never auto-plays on real speakers.",
        },
    }))
}

fn cmd_measurement_preview(state: &BridgeState, args: &Value) -> CmdResult {
    let command = "measurement_preview";
    let id = arg_str(args, "measurement_id")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "measurement_id is required"))?;
    let (_, stored, _) = find_measurement(state, id).ok_or_else(|| {
        err_named(
            command,
            "E_NOT_FOUND",
            format!("measurement {id} not found"),
        )
    })?;
    let max_points = args
        .get("max_points")
        .and_then(Value::as_u64)
        .unwrap_or(256)
        .min(1024) as usize;
    match stored {
        StoredMeasurement::Csv(m) => {
            let total = m.frequencies_hz.len();
            let step = (total + max_points - 1).max(1) / max_points.max(1);
            let points: Vec<Value> = m
                .frequencies_hz
                .iter()
                .zip(m.magnitude_db().iter())
                .step_by(step.max(1))
                .map(|(f, db)| json!({"frequency_hz": f, "magnitude_db": num_or_null(*db)}))
                .collect();
            Ok(json!({
                "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                "command": command, "measurement_id": id,
                "kind": "frequency_response", "measured": true, "modeled": false,
                "source": m.metadata.source, "sample_rate_hz": m.metadata.sample_rate_hz,
                "spl_calibrated": false, "magnitude_unit": "dB (relative, uncalibrated)",
                "total_points": total, "returned_points": points.len(), "decimated": step > 1,
                "points": points,
                "warnings": m.warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
            }))
        }
        StoredMeasurement::Wav(w) => {
            let ch_idx = args
                .get("channel_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let samples = w.channel(ch_idx).ok_or_else(|| {
                err_named(
                    command,
                    "E_VALIDATION",
                    format!(
                        "channel_index {ch_idx} outside WAV channels 0..{}",
                        w.channels
                    ),
                )
            })?;
            let total = samples.len();
            let step = ((total + max_points - 1).max(1) / max_points.max(1)).max(1);
            let points: Vec<Value> = samples.iter().step_by(step).map(|s| json!(s)).collect();
            Ok(json!({
                "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                "command": command, "measurement_id": id,
                "kind": "waveform", "measured": true, "modeled": false,
                "sample_rate_hz": w.sample_rate_hz, "channel_index": ch_idx,
                "total_points": total, "returned_points": points.len(), "decimated": step > 1,
                "points": points, "spl_calibrated": false,
                "note": "waveform samples (imported, uncalibrated); distinct from a frequency-response measurement",
            }))
        }
    }
}

fn cmd_measurement_delete(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "measurement_delete";
    check_generation(state, args, command)?;
    let id = arg_str(args, "measurement_id")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "measurement_id is required"))?;
    let pos = state
        .q1
        .measurements
        .iter()
        .position(|(mid, _, _)| mid == id)
        .ok_or_else(|| {
            err_named(
                command,
                "E_NOT_FOUND",
                format!("measurement {id} not found"),
            )
        })?;
    state.q1.measurements.remove(pos);
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "deleted": id, "remaining": state.q1.measurements.len(),
    }))
}

fn demo_csv_measurement() -> Measurement {
    demo_measurement()
}

// ---------------------------------------------------------------------------
// Auto EQ (proposal-only; predicted curve is modelled, never re-measured)
// ---------------------------------------------------------------------------

fn resolve_measurement_for_analysis(
    state: &BridgeState,
    args: &Value,
    command: &str,
) -> Result<(Measurement, Option<String>), Value> {
    if arg_bool(args, "demo", false) {
        return Ok((demo_csv_measurement(), Some("DEMO".to_owned())));
    }
    if let Some(id) = arg_str(args, "measurement_id") {
        let (_, stored, ch) = find_measurement(state, id).ok_or_else(|| {
            err_named(
                command,
                "E_NOT_FOUND",
                format!("measurement {id} not found"),
            )
        })?;
        return match stored {
            StoredMeasurement::Csv(m) => Ok((m.clone(), ch.clone())),
            StoredMeasurement::Wav(_) => Err(err_named(
                command,
                "E_VALIDATION",
                "Auto EQ needs a CSV frequency-response measurement, not a WAV waveform import",
            )),
        };
    }
    if let Some(text) = arg_str(args, "csv_content") {
        let m = parse_measurement_csv(text).map_err(|e| {
            err_named(
                command,
                "E_MEASUREMENT_IMPORT",
                format!("CSV rejected: {e}"),
            )
        })?;
        return Ok((m, None));
    }
    Err(err_named(
        command,
        "E_VALIDATION",
        "measurement_id, csv_content, or demo:true is required",
    ))
}

fn cmd_auto_eq_propose(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "auto_eq_propose";
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    if state.q1.snapshot.is_none() {
        return fail(
            command,
            "E_NO_SNAPSHOT",
            "no snapshot: Auto EQ requires a coherent snapshot (fail closed, never fabricated)",
        );
    }
    // Calibration self-declarations are refused (no validation workflow).
    if arg_bool(args, "calibrated_spl", false) || arg_bool(args, "calibration_validated", false) {
        return fail(
            command,
            "E_UNSUPPORTED_FIELD",
            "calibrated_spl/calibration_validated claims are refused: no microphone/SPL calibration-chain validation exists in this bridge (relative measurements accepted, always labelled uncalibrated)",
        );
    }
    let (measurement, demo_label) = resolve_measurement_for_analysis(state, args, command)?;
    if measurement.magnitude_unit != zac009_analysis::measurement::MagnitudeUnit::Db {
        return fail(
            command,
            "E_VALIDATION",
            "Auto EQ refuses non-dB (linear) magnitude units; convert to dB explicitly",
        );
    }
    // Draft must exist for preview; proposal itself does not touch it.
    require_draft(state, command)?;

    let position = zac009_analysis::MeasurementPosition::from_measurement_db(&measurement)
        .map_err(|e| {
            err_named(
                command,
                "E_VALIDATION",
                format!("measurement rejected: {e}"),
            )
        })?;

    let target_db = arg_f64(args, "target_db").unwrap_or(0.0);
    let freq_min = arg_f64(args, "freq_min_hz").unwrap_or(20.0);
    let freq_max = arg_f64(args, "freq_max_hz").unwrap_or(20_000.0);
    let grid: Vec<f64> = zac009_analysis::log_spaced_frequencies(freq_min, freq_max, 64)
        .map_err(|e| err_named(command, "E_VALIDATION", format!("grid: {e}")))?;

    let mut constraints = zac009_analysis::AutoEqConstraints::default();
    if let Some(v) = arg_f64(args, "max_boost_db") {
        constraints.max_boost_db = v;
    }
    if let Some(v) = arg_f64(args, "max_cut_db") {
        constraints.max_cut_db = v;
    }
    if let Some(v) = args.get("cuts_only").and_then(Value::as_bool) {
        constraints.cuts_only = v;
    }
    if let Some(v) = arg_f64(args, "max_total_boost_db") {
        constraints.max_total_boost_db = v;
    }
    if let Some(v) = arg_f64(args, "max_predicted_boost_db") {
        constraints.max_predicted_boost_db = v;
    }
    if let Some(v) = args.get("max_filter_count").and_then(Value::as_u64) {
        constraints.max_filter_count = usize::try_from(v).unwrap_or(usize::MAX);
    }
    if let Some(v) = arg_f64(args, "min_frequency_hz") {
        constraints.min_frequency_hz = v;
    }
    if let Some(v) = arg_f64(args, "max_frequency_hz") {
        constraints.max_frequency_hz = v;
    }
    if let Some(v) = arg_f64(args, "convergence_tolerance_db") {
        constraints.convergence_tolerance_db = v;
    }

    let flags = zac009_analysis::MeasurementFlags {
        phone_mic: arg_bool(args, "phone_mic", false),
        clipping_detected: arg_bool(args, "clipping_detected", false),
        low_snr_or_noise_floor_failure: arg_bool(args, "low_snr_or_noise_floor_failure", false),
        units: zac009_analysis::MeasurementUnits::Decibels,
        sample_rate_hz: measurement.metadata.sample_rate_hz,
        ..Default::default()
    };

    let input = zac009_analysis::AutoEqInput {
        channel_label: Some(channel.label().to_owned()),
        sample_rate_hz: 48_000.0,
        measurement: zac009_analysis::MeasurementInput {
            positions: vec![position],
            flags,
            averaging: zac009_analysis::PositionAveraging::PowerEnergy,
        },
        target: zac009_analysis::TargetSpec {
            curve: zac009_analysis::TargetCurve::PerGrid {
                values_db: vec![target_db; grid.len()],
            },
            source: zac009_analysis::TargetSource::Global,
            label: Some("flat (0 dB relative target)".to_owned()),
        },
        grid_hz: grid,
        constraints,
        weights: None,
    };

    match zac009_analysis::optimize_auto_eq(&input) {
        zac009_analysis::AutoEqResult::Proposal(proposal) => {
            let bands: Vec<Value> = proposal
                .bands
                .iter()
                .map(|b| {
                    json!({
                        "proposed_slot": b.proposed_slot,
                        "frequency_hz": b.frequency_hz,
                        "gain_db": b.gain_db,
                        "bandwidth_octaves": b.bandwidth_oct,
                        "q_derived": b.q,
                        "direction": b.direction.as_str(),
                    })
                })
                .collect();
            Ok(json!({
                "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                "command": command, "channel": channel.label(),
                "status": "proposal",
                "proposal_version": proposal.proposal_version,
                "classification": proposal.classification,
                "label": proposal.label,
                "proposal_only": true,
                "requires_user_review": true,
                "auto_apply": false,
                "hardware_gate_required": true,
                "measured_before_after": false,
                "dsp_effect_verified": false,
                "hardware_validated": false,
                "demo_label": demo_label,
                "measurement_source": measurement.metadata.source,
                "measurement_points": measurement.frequencies_hz.len(),
                "spl_calibrated": false,
                "uncalibrated_relative": true,
                "status_detail": proposal.status.as_str(),
                "stop_reason": proposal.stop_reason.as_str(),
                "bands": bands,
                "filter_count": proposal.filter_count,
                "warnings": proposal.warnings.iter().map(|w| w.as_str()).collect::<Vec<_>>(),
                "confidence": proposal.uncertainty.confidence.as_str(),
                "uncertainty": {
                    "supplied": proposal.uncertainty.supplied,
                    "max_uncertainty_db": proposal.uncertainty.max_uncertainty_db,
                    "points_within_uncertainty": proposal.uncertainty.points_within_uncertainty,
                    "points_beyond_uncertainty": proposal.uncertainty.points_beyond_uncertainty,
                },
                "metrics": {
                    "baseline_weighted_rms_error_db": proposal.metrics.baseline.weighted_rms_error_db,
                    "proposed_weighted_rms_error_db": proposal.metrics.proposed.weighted_rms_error_db,
                    "weighted_rms_improvement_db": proposal.metrics.weighted_rms_improvement_db,
                    "baseline_max_abs_error_db": proposal.metrics.baseline.max_abs_error_db,
                    "proposed_max_abs_error_db": proposal.metrics.proposed.max_abs_error_db,
                },
                "predicted_curve": {
                    "label": "ESTIMATED/MODELED prediction (nominal RBJ model applied to the measured curve) — NOT a re-measurement",
                    "estimated": true, "re_measured": false, "measured": false,
                    "grid_hz": proposal.analysis_grid_hz,
                    "baseline_db": proposal.metrics.baseline_modeled_db,
                    "proposed_db": proposal.metrics.proposed_modeled_db,
                    "correction_db": proposal.metrics.correction_db,
                    "target_db": proposal.target_used.target_db,
                },
                "constraints_used": {
                    "min_frequency_hz": proposal.constraints.min_frequency_hz,
                    "max_frequency_hz": proposal.constraints.max_frequency_hz,
                    "max_boost_db": proposal.constraints.max_boost_db,
                    "max_cut_db": proposal.constraints.max_cut_db,
                    "cuts_only": proposal.constraints.cuts_only,
                    "max_filter_count": proposal.constraints.max_filter_count,
                    "max_total_boost_db": proposal.constraints.max_total_boost_db,
                    "max_predicted_boost_db": proposal.constraints.max_predicted_boost_db,
                },
                "residual_issues": proposal.residual_issues.iter().map(|r| json!({
                    "frequency_hz": r.frequency_hz, "residual_db": r.residual_db,
                    "magnitude_db": r.magnitude_db, "reason": r.reason.as_str(),
                })).collect::<Vec<_>>(),
                "policy_note": proposal.policy_note,
                "preview_command": "auto_eq_preview_to_draft",
                "preview_note": "Call auto_eq_preview_to_draft (with this result's bands / channel) to preview into the draft only. Undo via undo_draft. No-null-fill: deep cancellations stay unfilled (see residual_issues).",
                "hardware_write": false,
            }))
        }
        zac009_analysis::AutoEqResult::Refused(refusal) => Err(err_named(
            command,
            "E_AUTO_EQ_REFUSED",
            format!(
                "Auto EQ refused (no fit fabricated): {}",
                refusal
                    .reasons
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )),
    }
}

fn cmd_auto_eq_preview(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "auto_eq_preview_to_draft";
    check_generation(state, args, command)?;
    let channel = parse_channel_arg(args, command)?;
    let bands = args.get("bands").and_then(Value::as_array).ok_or_else(|| {
        err_named(command, "E_VALIDATION", "bands (array of {frequency_hz, gain_db, bandwidth_octaves}) from an auto_eq_propose result is required")
    })?;
    if bands.len() > 31 {
        return fail(
            command,
            "E_VALIDATION",
            format!("{} proposed bands exceed the 31 PEQ slots", bands.len()),
        );
    }
    // Validate all bands first (core candidate ranges), then commit.
    let mut patched: Vec<(usize, i64, i64, i64)> = Vec::new(); // band, freq_hz, gain_raw, bw_raw
    for (i, b) in bands.iter().enumerate() {
        let freq = b
            .get("frequency_hz")
            .and_then(Value::as_f64)
            .ok_or_else(|| {
                err_named(
                    command,
                    "E_VALIDATION",
                    format!("bands[{i}].frequency_hz required"),
                )
            })?;
        let gain = b.get("gain_db").and_then(Value::as_f64).ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                format!("bands[{i}].gain_db required"),
            )
        })?;
        let bw = b
            .get("bandwidth_octaves")
            .and_then(Value::as_f64)
            .ok_or_else(|| {
                err_named(
                    command,
                    "E_VALIDATION",
                    format!("bands[{i}].bandwidth_octaves required"),
                )
            })?;
        let freq_i = freq.round() as i64;
        let gain_raw = zac009_core::fields::peq::gain_db_to_raw_candidate(gain)
            .map_err(|e| err_named(command, "E_VALIDATION", format!("bands[{i}] gain: {e}")))?;
        let bw_raw = zac009_core::fields::peq::bandwidth_oct_to_raw(bw).map_err(|e| {
            err_named(
                command,
                "E_VALIDATION",
                format!("bands[{i}] bandwidth: {e}"),
            )
        })?;
        // freq range validated by patch below
        patched.push((i, freq_i, i64::from(gain_raw), i64::from(bw_raw)));
    }
    let idx = channel_index(channel);
    let new_block = {
        let draft = require_draft(state, command)?;
        let mut cur = draft.bank04[idx];
        for (band_pos, freq_i, gain_raw, bw_raw) in &patched {
            cur =
                patch_peq_block(&cur, *band_pos as i64, PeqField::Freq, *freq_i).map_err(|e| {
                    err_named(
                        command,
                        "E_VALIDATION",
                        format!("band {band_pos} freq: {e}"),
                    )
                })?;
            cur = patch_peq_block(&cur, *band_pos as i64, PeqField::Gain, *gain_raw).map_err(
                |e| {
                    err_named(
                        command,
                        "E_VALIDATION",
                        format!("band {band_pos} gain: {e}"),
                    )
                },
            )?;
            cur = patch_peq_block(&cur, *band_pos as i64, PeqField::Q, *bw_raw).map_err(|e| {
                err_named(
                    command,
                    "E_VALIDATION",
                    format!("band {band_pos} bandwidth: {e}"),
                )
            })?;
        }
        cur
    };
    let label = format!("auto_eq_preview {}", channel.label());
    let field_key = format!("{}.auto_eq_preview", channel.label());
    state.q1.push_history(label.clone());
    if let Some(draft) = state.q1.draft.as_mut() {
        draft.bank04[idx] = new_block;
        draft.field_origins.insert(field_key, label);
    }
    let mut doc = state_document(state);
    if let Some(o) = doc.as_object_mut() {
        o.insert("applied_to_draft".to_owned(), json!(true));
        o.insert("hardware_write".to_owned(), json!(false));
        o.insert("note".to_owned(), json!("preview into draft only; undo via undo_draft; predicted curve remains an estimate, not a re-measurement"));
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------
// Auto TA: manual + acoustic (proposal-only; provisional raw preview opt-in)
// ---------------------------------------------------------------------------

fn distance_unit_parse(
    text: &str,
    command: &str,
) -> Result<(zac009_analysis::auto_ta::DistanceUnit, f64), Value> {
    use zac009_analysis::auto_ta::DistanceUnit;
    // Analysis DistanceUnit supports only cm/in. m/mm/ft inputs are
    // converted to cm here (exact factors), never silently reinterpreted.
    match text.to_ascii_lowercase().as_str() {
        "m" | "meter" | "meters" | "metre" | "metres" => Ok((DistanceUnit::Centimeters, 100.0)),
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => {
            Ok((DistanceUnit::Centimeters, 1.0))
        }
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => {
            Ok((DistanceUnit::Centimeters, 0.1))
        }
        "in" | "inch" | "inches" => Ok((DistanceUnit::Inches, 1.0)),
        "ft" | "foot" | "feet" => Ok((DistanceUnit::Inches, 12.0)),
        other => Err(err_named(
            command,
            "E_VALIDATION",
            format!("unsupported distance unit {other:?} (m/cm/mm/in/ft)"),
        )),
    }
}

fn cmd_auto_ta_manual(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "auto_ta_manual";
    check_generation(state, args, command)?;
    if state.q1.snapshot.is_none() {
        return fail(command, "E_NO_SNAPSHOT", "no snapshot (fail closed)");
    }
    let unit_text = arg_str(args, "distance_unit").unwrap_or("cm");
    let (distance_unit, unit_scale_to_unit) = distance_unit_parse(unit_text, command)?;
    let temperature = arg_f64(args, "temperature_c").unwrap_or(20.0);
    let reference_text = arg_str(args, "reference_channel");
    let encoding = match arg_str(args, "encoding_model").unwrap_or("core48k") {
        "core48k" | "core_48k" => zac009_analysis::TimeEncodingModel::Core48k,
        "dcp680" | "dcp680_formatter" => zac009_analysis::TimeEncodingModel::Dcp680Formatter,
        other => {
            return fail(
                command,
                "E_VALIDATION",
                format!("unsupported encoding_model {other:?} (core48k|dcp680)"),
            );
        }
    };
    let rows = args
        .get("channels")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                "channels: [{channel, distance}] is required",
            )
        })?;
    let mut channels = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let label = row.get("channel").and_then(Value::as_str).ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                format!("channels[{i}].channel required"),
            )
        })?;
        let dist = row
            .get("distance")
            .and_then(Value::as_f64)
            .map(|v| v * unit_scale_to_unit);
        channels.push(zac009_analysis::ManualChannelDistance {
            channel: label.to_owned(),
            distance: dist,
        });
    }
    let input = zac009_analysis::ManualTimeAlignmentInput {
        channels,
        distance_unit,
        display_unit: zac009_analysis::DelayDisplayUnit::Milliseconds,
        temperature_c: temperature,
        reference: match reference_text {
            Some(r) => zac009_analysis::ManualReference::Channel(r.to_owned()),
            None => zac009_analysis::ManualReference::AutoFarthest,
        },
        encoding_model: encoding,
        rounding: zac009_analysis::DisplayRounding::default(),
    };
    let result = zac009_analysis::calculate_manual_time_alignment(&input);
    match result {
        zac009_analysis::ManualTaResult::Proposal(p) => {
            let rows_json: Vec<Value> = p.channels.iter().map(|c| json!({
                "channel": c.channel,
                "is_reference": c.is_reference,
                "input_distance": c.input_distance_value,
                "input_distance_unit": c.input_distance_unit.as_str(),
                "distance_m": c.distance_m,
                "proposed_electronic_delay_ms": c.proposed_electronic_delay_ms,
                "acoustic_arrival_offset_vs_reference_ms": c.acoustic_arrival_offset_vs_reference_ms,
                "selected_raw": c.selected_raw.raw,
                "selected_raw_in_transport_range": c.selected_raw.raw_in_transport_range,
                "selected_raw_issues": c.selected_raw.issue_messages(),
                "core48k_raw": c.core_48k_raw.raw,
                "dcp680_raw": c.dcp680_raw.raw,
                "apply_policy_valid": c.apply_policy_valid,
            })).collect();
            let mut doc = json!({
                "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                "command": command, "status": "proposal",
                "proposal_version": p.proposal_version,
                "classification": p.classification,
                "label": p.label,
                "policy_note": p.policy_note,
                "proposal_only": true,
                "reference_channel": p.reference_channel,
                "reference_distance_m": p.reference_distance_m,
                "temperature_c": p.temperature_c,
                "speed_of_sound_mps": p.speed_of_sound_mps,
                "speed_of_sound_formula": p.speed_of_sound_formula,
                "distance_unit": p.distance_unit.as_str(),
                "encoding_model": p.encoding_model.as_str(),
                "encoding_model_label": p.encoding_model_label,
                "verified_raw_values": p.verified_raw_values,
                "raw_policy_note": p.raw_policy_note,
                "semantics": {
                    "electronic_delay": p.semantics.electronic_delay_note,
                    "acoustic_arrival": p.semantics.acoustic_arrival_note,
                    "crossover_group_delay": p.semantics.crossover_group_delay_note,
                    "distance_hypothesis": p.semantics.distance_hypothesis_note,
                },
                "channels": rows_json,
                "all_channels_apply_policy_valid": p.all_channels_apply_policy_valid,
                "warnings": p.warnings.iter().map(|w| w.as_str()).collect::<Vec<_>>(),
                "units_honest": "physical distance (input) vs computed electronic delay (ms) vs INFERRED raw mapping are reported separately; no raw is verified hardware mapping",
                "preview": "auto_ta_preview_to_draft with provisional:true (raw/48000 INFERRED) only",
                "hardware_write": false,
            });
            // Optional direct preview in the same call (explicit opt-in only).
            if arg_bool(args, "preview_to_draft", false) {
                let provisional = arg_bool(args, "provisional", false);
                let previewed = preview_ta_rows(
                    state,
                    args,
                    command,
                    &p.channels
                        .iter()
                        .map(|c| {
                            (
                                c.channel.clone(),
                                c.proposed_electronic_delay_ms,
                                c.selected_raw.raw,
                            )
                        })
                        .collect::<Vec<_>>(),
                    provisional,
                )?;
                if let Some(o) = doc.as_object_mut() {
                    o.insert("previewed".to_owned(), json!(true));
                    o.insert("preview_detail".to_owned(), previewed);
                }
            }
            Ok(doc)
        }
        zac009_analysis::ManualTaResult::Refused(r) => Err(err_named(
            command,
            "E_AUTO_TA_REFUSED",
            format!(
                "manual TA refused (no clamped/guessed delay): {}",
                r.reasons
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )),
    }
}

fn preview_ta_rows(
    state: &mut BridgeState,
    args: &Value,
    command: &str,
    rows: &[(String, f64, Option<u16>)],
    provisional: bool,
) -> Result<Value, Value> {
    // Require draft exists (TA preview is draft-only).
    require_draft(state, command)?;
    if !provisional {
        return Err(err_named(
            command,
            "E_PROVISIONAL_ENCODING_REQUIRED",
            "preview into draft delay uses the PROVISIONAL INFERRED encoding raw/48000; pass provisional:true explicitly — otherwise the proposal is shown only",
        ));
    }
    let mut applied = Vec::new();
    let mut skipped = Vec::new();
    for (label, delay_ms, selected_raw) in rows {
        let ch = ChannelId::parse(label).map_err(|_| {
            err_named(
                command,
                "E_VALIDATION",
                format!("TA channel {label:?} is not H1..H10; cannot preview"),
            )
        })?;
        let raw: u16 = match selected_raw {
            Some(r) => *r,
            None => match raw_from_delay_ms(*delay_ms) {
                Ok(r) => r,
                Err(e) => {
                    skipped.push(json!({"channel": label, "reason": e.to_string()}));
                    continue;
                }
            },
        };
        let idx = channel_index(ch);
        let draft_block = state.q1.draft.as_ref().expect("checked").bank04[idx];
        let new_block = patch_r31_block(&draft_block, OutputField::Time, i64::from(raw))
            .map_err(|e| err_named(command, "E_VALIDATION", e.to_string()))?;
        if new_block[248 + 6] != draft_block[248 + 6] || new_block[248 + 7] != draft_block[248 + 7]
        {
            return Err(err_named(
                command,
                "E_VALIDATION",
                "internal: r31 unknown bytes would change",
            ));
        }
        applied.push((idx, new_block, label.clone(), raw, *delay_ms));
    }
    if applied.is_empty() {
        return Err(err_named(
            command,
            "E_AUTO_TA_REFUSED",
            "no channels could be previewed (all skipped)",
        ));
    }
    state.q1.push_history(format!(
        "{command} preview (provisional raw/48000 INFERRED)"
    ));
    let mut detail = Vec::new();
    if let Some(draft) = state.q1.draft.as_mut() {
        for (idx, block, label, raw, delay_ms) in &applied {
            draft.bank04[*idx] = *block;
            let ch = ChannelId::parse(label).unwrap_or(ChannelId::new(1).expect("H1"));
            draft.field_origins.insert(
                format!("{}.output.delay_raw", ch.label()),
                format!("TA preview provisional raw={raw} delay_ms={delay_ms:.4}"),
            );
            detail.push(json!({
                "channel": label, "delay_raw": raw, "delay_ms": delay_ms,
                "encoding": "raw/48000 INFERRED (provisional)",
            }));
        }
    }
    let _ = args;
    Ok(
        json!({"applied": detail, "skipped": skipped, "encoding": "PROVISIONAL INFERRED raw/48000 — not a verified hardware mapping"}),
    )
}

fn cmd_auto_ta_acoustic(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "auto_ta_acoustic";
    check_generation(state, args, command)?;
    if state.q1.snapshot.is_none() {
        return fail(command, "E_NO_SNAPSHOT", "no snapshot (fail closed)");
    }
    require_draft(state, command)?;
    let sample_rate = arg_f64(args, "sample_rate_hz").unwrap_or(48_000.0);
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return fail(
            command,
            "E_VALIDATION",
            "sample_rate_hz must be positive finite",
        );
    }
    let reference = arg_str(args, "reference_channel")
        .unwrap_or("H1")
        .to_owned();

    // Build channels: demo impulses, or caller traces [{channel, samples:[...]}],
    // or WAV measurement ids (first channel, mono samples).
    let mut channels: Vec<zac009_analysis::AcousticChannelInput> = Vec::new();
    if arg_bool(args, "demo", false) {
        for (label, samples) in demo_wav_impulses() {
            channels.push(zac009_analysis::AcousticChannelInput {
                channel: label,
                repeats: vec![zac009_analysis::AcousticRepeat::impulse_response(
                    sample_rate,
                    samples,
                )],
            });
        }
    } else if let Some(traces) = args.get("traces").and_then(Value::as_array) {
        if traces.is_empty() {
            return fail(command, "E_VALIDATION", "traces is empty");
        }
        for (i, t) in traces.iter().enumerate() {
            let label = t.get("channel").and_then(Value::as_str).ok_or_else(|| {
                err_named(
                    command,
                    "E_VALIDATION",
                    format!("traces[{i}].channel required"),
                )
            })?;
            let samples: Vec<f64> = t
                .get("samples")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    err_named(
                        command,
                        "E_VALIDATION",
                        format!("traces[{i}].samples[] required"),
                    )
                })?
                .iter()
                .map(|v| v.as_f64().unwrap_or(f64::NAN))
                .collect();
            channels.push(zac009_analysis::AcousticChannelInput {
                channel: label.to_owned(),
                repeats: vec![zac009_analysis::AcousticRepeat::impulse_response(
                    sample_rate,
                    samples,
                )],
            });
        }
    } else if let Some(ids) = args.get("measurement_ids").and_then(Value::as_array) {
        // WAV ids in order; channel labels from request channels[] or H1.. in order.
        let labels: Vec<String> = args
            .get("channels")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        for (i, idv) in ids.iter().enumerate() {
            let id = idv.as_str().ok_or_else(|| {
                err_named(
                    command,
                    "E_VALIDATION",
                    "measurement_ids entries must be strings",
                )
            })?;
            let (_, stored, _) = find_measurement(state, id).ok_or_else(|| {
                err_named(
                    command,
                    "E_NOT_FOUND",
                    format!("measurement {id} not found"),
                )
            })?;
            match stored {
                StoredMeasurement::Wav(w) => {
                    let samples = w.channel(0).ok_or_else(|| {
                        err_named(command, "E_VALIDATION", "WAV has no channel 0")
                    })?;
                    let label = labels
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| format!("H{}", i + 1));
                    if f64::from(w.sample_rate_hz) != sample_rate {
                        return fail(
                            command,
                            "E_VALIDATION",
                            format!(
                                "WAV {id} sample rate {} != requested {sample_rate} (fail closed)",
                                w.sample_rate_hz
                            ),
                        );
                    }
                    channels.push(zac009_analysis::AcousticChannelInput {
                        channel: label,
                        repeats: vec![zac009_analysis::AcousticRepeat::impulse_response(
                            sample_rate,
                            samples,
                        )],
                    });
                }
                StoredMeasurement::Csv(_) => {
                    return fail(
                        command,
                        "E_VALIDATION",
                        "acoustic TA needs WAV/impulse traces, not CSV frequency responses",
                    );
                }
            }
        }
        if channels.is_empty() {
            return fail(command, "E_VALIDATION", "no traces supplied");
        }
    } else {
        return fail(
            command,
            "E_VALIDATION",
            "demo:true, traces[], or measurement_ids[] (WAV) is required",
        );
    }

    let calibration = zac009_analysis::AcousticCalibration {
        loopback_calibrated: arg_bool(args, "loopback_calibrated", false),
        loopback_latency_ms: arg_f64(args, "loopback_latency_ms"),
        reference_validated: arg_bool(args, "reference_validated", false),
        common_clock_session: arg_bool(args, "common_clock_session", false),
        sequential_capture: arg_bool(args, "sequential_capture", false),
        sequential_drift_bound_ms: arg_f64(args, "sequential_drift_bound_ms"),
        latency_uncertainty_ms: arg_f64(args, "latency_uncertainty_ms"),
        bluetooth_path: arg_bool(args, "bluetooth_path", false),
    };
    let encoding = match arg_str(args, "encoding_model").unwrap_or("core48k") {
        "core48k" | "core_48k" => zac009_analysis::TimeEncodingModel::Core48k,
        "dcp680" | "dcp680_formatter" => zac009_analysis::TimeEncodingModel::Dcp680Formatter,
        other => {
            return fail(
                command,
                "E_VALIDATION",
                format!("unsupported encoding_model {other:?}"),
            );
        }
    };
    let config = zac009_analysis::AutoTaConfig {
        encoding_model: encoding,
        ..Default::default()
    };
    let input = zac009_analysis::AutoTaInput {
        sample_rate_hz: sample_rate,
        reference_channel: reference.clone(),
        channels,
        calibration,
        validation: zac009_analysis::AcousticValidationFlags::default(),
        config,
    };
    let demo_label = if arg_bool(args, "demo", false) {
        Some("DEMO synthetic impulses — not a real acoustic capture")
    } else {
        None
    };
    match zac009_analysis::estimate_auto_time_alignment(&input) {
        zac009_analysis::AutoTaResult::Proposal(p) => {
            let rows_json: Vec<Value> = p.channels.iter().map(|c| json!({
                "channel": c.channel,
                "is_reference": c.is_reference,
                "repeat_count": c.repeat_count,
                "estimated_relative_delay_ms": c.estimated_relative_delay_ms,
                "proposed_electronic_delay_ms": c.proposed_electronic_delay_ms,
                "acoustic_arrival_offset_vs_reference_ms": c.acoustic_arrival_offset_vs_reference_ms,
                "equivalent_distance_m": c.equivalent_distance_m,
                "selected_raw": c.selected_raw.raw,
                "selected_raw_in_transport_range": c.selected_raw.raw_in_transport_range,
                "apply_policy_valid": c.apply_policy_valid,
                "confidence_peak_correlation_abs_mean": c.confidence.as_ref().map(|x| x.mean_peak_correlation_abs),
                "confidence_snr_db_min_reference": c.confidence.as_ref().and_then(|x| x.min_reference_effective_snr_db),
            })).collect();
            let mut doc = json!({
                "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                "command": command, "status": "proposal",
                "proposal_version": p.proposal_version,
                "classification": p.classification,
                "label": p.label,
                "policy_note": p.policy_note,
                "proposal_only": true,
                "requires_user_review": true,
                "auto_apply": false,
                "hardware_gate_required": true,
                "measured_before_after": false,
                "dsp_effect_verified": false,
                "hardware_validated": false,
                "demo_label": demo_label,
                "reference_channel": p.reference_channel,
                "sample_rate_hz": p.sample_rate_hz,
                "encoding_model": p.encoding_model.as_str(),
                "verified_raw_values": p.verified_raw_values,
                "raw_policy_note": p.raw_policy_note,
                "semantics_note": p.semantics_note,
                "measurement_context_note": p.measurement_context_note,
                "channels": rows_json,
                "all_channels_apply_policy_valid": p.all_channels_apply_policy_valid,
                "warnings": p.warnings.iter().map(|w| w.as_str()).collect::<Vec<_>>(),
                "honest_limits": "relative arrival only under a validated common timebase; crossover group delay is NOT separated; no absolute accuracy/SPL claim; no acoustic truth claimed",
                "hardware_write": false,
            });
            if arg_bool(args, "preview_to_draft", false) {
                let provisional = arg_bool(args, "provisional", false);
                let previewed = preview_ta_rows(
                    state,
                    args,
                    command,
                    &p.channels
                        .iter()
                        .map(|c| {
                            (
                                c.channel.clone(),
                                c.proposed_electronic_delay_ms,
                                c.selected_raw.raw,
                            )
                        })
                        .collect::<Vec<_>>(),
                    provisional,
                )?;
                if let Some(o) = doc.as_object_mut() {
                    o.insert("previewed".to_owned(), json!(true));
                    o.insert("preview_detail".to_owned(), previewed);
                }
            }
            Ok(doc)
        }
        zac009_analysis::AutoTaResult::Refused(r) => Err(err_named(
            command,
            "E_AUTO_TA_REFUSED",
            format!(
                "acoustic TA refused (fail closed; no guessed delay): {}",
                r.reasons
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )),
    }
}

fn cmd_auto_ta_preview(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "auto_ta_preview_to_draft";
    check_generation(state, args, command)?;
    let provisional = arg_bool(args, "provisional", false);
    if !provisional {
        return fail(
            command,
            "E_PROVISIONAL_ENCODING_REQUIRED",
            "TA preview into draft delay requires provisional:true (raw/48000 INFERRED encoding, explicitly labelled provisional); otherwise show the proposal only",
        );
    }
    let rows = args
        .get("channels")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                "channels: [{channel, delay_ms|proposed_electronic_delay_ms}] is required",
            )
        })?;
    let mut parsed: Vec<(String, f64, Option<u16>)> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let label = r.get("channel").and_then(Value::as_str).ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                format!("channels[{i}].channel required"),
            )
        })?;
        let delay = r
            .get("proposed_electronic_delay_ms")
            .and_then(Value::as_f64)
            .or_else(|| r.get("delay_ms").and_then(Value::as_f64))
            .ok_or_else(|| {
                err_named(
                    command,
                    "E_VALIDATION",
                    format!("channels[{i}].proposed_electronic_delay_ms/delay_ms required"),
                )
            })?;
        let raw = r
            .get("delay_raw")
            .and_then(Value::as_u64)
            .and_then(|v| u16::try_from(v).ok());
        parsed.push((label.to_owned(), delay, raw));
    }
    let detail = preview_ta_rows(state, args, command, &parsed, true)?;
    let mut doc = state_document(state);
    if let Some(o) = doc.as_object_mut() {
        o.insert("applied_to_draft".to_owned(), json!(true));
        o.insert("hardware_write".to_owned(), json!(false));
        o.insert("ta_preview_detail".to_owned(), detail);
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------
// Presets (own store; Tauri-compatible JSON shape, separate directory)
// ---------------------------------------------------------------------------

fn preset_root(state: &BridgeState) -> PathBuf {
    state.q1.preset_dir.clone()
}

fn scan_preset_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    check_root_dir(root, false)?;
    if std::fs::symlink_metadata(root).is_err() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(root).map_err(|e| format!("list failed ({})", io_label(&e)))?;
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("entry failed ({})", io_label(&e)))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') {
            continue; // atomic temp files
        }
        if let Some(id) = name.strip_suffix(".json")
            && is_safe_id(id)
        {
            out.push(entry.path());
        }
    }
    out.sort();
    Ok(out)
}

fn read_preset_file(path: &Path) -> Result<(Value, Vec<u8>), String> {
    let md = std::fs::symlink_metadata(path).map_err(|e| format!("stat ({})", io_label(&e)))?;
    if md.file_type().is_symlink() {
        return Err("symlink_rejected".to_owned());
    }
    if !md.file_type().is_file() {
        return Err("not_regular_file".to_owned());
    }
    if md.len() > MAX_QT_PRESET_BYTES as u64 {
        return Err("file_too_large".to_owned());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("read ({})", io_label(&e)))?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid_json".to_owned())?;
    Ok((value, bytes))
}

#[allow(clippy::type_complexity)]
fn validate_bank_snapshots(
    record: &Value,
) -> Result<(Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<u8>), String> {
    let snap = record.get("snapshot").ok_or("missing snapshot")?;
    let decode_bank =
        |key: &str, group: u8, blocks: usize, block_size: usize| -> Result<Vec<Vec<u8>>, String> {
            let bank = snap.get(key).ok_or_else(|| format!("missing {key}"))?;
            if bank.get("group").and_then(Value::as_u64) != Some(u64::from(group)) {
                return Err(format!("{key}.group mismatch"));
            }
            let arr = bank
                .get("blocks")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{key}.blocks missing"))?;
            if arr.len() != blocks {
                return Err(format!("{key} block count {} != {blocks}", arr.len()));
            }
            let mut out = Vec::new();
            let mut concat = Vec::new();
            for (i, b) in arr.iter().enumerate() {
                if b.get("block").and_then(Value::as_u64) != Some(i as u64) {
                    return Err(format!("{key} block {i} index mismatch"));
                }
                let hex = b
                    .get("raw_hex")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("{key} block {i} raw_hex missing"))?;
                let raw = decode_hex(hex).ok_or_else(|| format!("{key} block {i} invalid hex"))?;
                if raw.len() != block_size {
                    return Err(format!(
                        "{key} block {i} size {} != {block_size}",
                        raw.len()
                    ));
                }
                if b.get("size").and_then(Value::as_u64) != Some(block_size as u64) {
                    return Err(format!("{key} block {i} size field mismatch"));
                }
                if b.get("sha256").and_then(Value::as_str) != Some(sha256_hex(&raw).as_str()) {
                    return Err(format!("{key} block {i} sha256 mismatch"));
                }
                concat.extend_from_slice(&raw);
                out.push(raw);
            }
            if bank.get("size").and_then(Value::as_u64) != Some(concat.len() as u64) {
                return Err(format!("{key}.size mismatch"));
            }
            if bank.get("sha256").and_then(Value::as_str) != Some(sha256_hex(&concat).as_str()) {
                return Err(format!("{key} sha256 mismatch"));
            }
            Ok(out)
        };
    let bank03 = decode_bank("bank03", 3, 5, BANK03_BLOCK_LEN)?;
    let bank04_raw = decode_bank("bank04", 4, 10, BLOCK_LEN)?;
    let mut bank04 = Vec::new();
    for raw in &bank04_raw {
        let mut b = [0_u8; BLOCK_LEN];
        b.copy_from_slice(raw);
        bank04.push(b);
    }
    let globals_obj = snap.get("globals").ok_or("missing globals")?;
    let ghex = globals_obj
        .get("raw_hex")
        .and_then(Value::as_str)
        .ok_or("globals.raw_hex missing")?;
    let globals = decode_hex(ghex).ok_or("globals invalid hex")?;
    if globals.len() != GLOBALS_LEN {
        return Err(format!("globals size {} != {GLOBALS_LEN}", globals.len()));
    }
    if globals_obj.get("sha256").and_then(Value::as_str) != Some(sha256_hex(&globals).as_str()) {
        return Err("globals sha256 mismatch".to_owned());
    }
    Ok((bank03, bank04_raw, globals))
}

#[allow(clippy::type_complexity)]
fn validate_preset_record(
    record: &Value,
    expected_id: Option<&str>,
) -> Result<(Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<u8>, String), String> {
    if record.get("schema_version").and_then(Value::as_u64)
        != Some(u64::from(QT_PRESET_SCHEMA_VERSION))
    {
        return Err("unsupported_schema_version".to_owned());
    }
    if record.get("record_kind").and_then(Value::as_str) != Some(QT_PRESET_RECORD_KIND) {
        return Err("invalid_record_kind".to_owned());
    }
    if record.get("protocol_version").and_then(Value::as_u64) != Some(1) {
        return Err("unsupported_protocol_version".to_owned());
    }
    let id = record
        .get("preset_id")
        .and_then(Value::as_str)
        .ok_or("missing preset_id")?
        .to_owned();
    if !is_safe_id(&id) {
        return Err("invalid_preset_id".to_owned());
    }
    if let Some(exp) = expected_id
        && exp != id
    {
        return Err("preset_id_mismatch".to_owned());
    }
    let firmware = record
        .get("identity")
        .and_then(|i| i.get("firmware"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if firmware != EXPECTED_FIRMWARE && !firmware.is_empty() {
        return Err(format!("unsupported_firmware:{firmware}"));
    }
    let (b03, b04, globals) = validate_bank_snapshots(record)?;
    Ok((b03, b04, globals, id))
}

fn build_preset_record(
    state: &BridgeState,
    preset_id: &str,
    name: &str,
    description: Option<&str>,
    source_label: &str,
    bank03: &[Vec<u8>],
    bank04: &[[u8; BLOCK_LEN]],
    globals: &[u8; GLOBALS_LEN],
    has_bank03: bool,
) -> Value {
    let bank_obj = |group: u8, blocks: &[Vec<u8>]| -> Value {
        let mut concat = Vec::new();
        let block_objs: Vec<Value> = blocks
            .iter()
            .enumerate()
            .map(|(i, raw)| {
                concat.extend_from_slice(raw);
                json!({
                    "block": i,
                    "size": raw.len(),
                    "sha256": sha256_hex(raw),
                    "raw_hex": hex_lower(raw),
                })
            })
            .collect();
        json!({
            "group": group,
            "size": concat.len(),
            "sha256": sha256_hex(&concat),
            "blocks": block_objs,
        })
    };
    let bank03_vec: Vec<Vec<u8>> = if has_bank03 {
        bank03.to_vec()
    } else {
        vec![vec![0_u8; BANK03_BLOCK_LEN]; 5]
    };
    let bank04_vec: Vec<Vec<u8>> = bank04.iter().map(|b| b.to_vec()).collect();
    let typed_channels: Vec<Value> = (0..10_usize)
        .map(|idx| {
            let ch = ChannelId::new((idx + 1) as u8).expect("1..=10");
            let decoded = decode_channel_for_q1(ch, &bank04[idx]);
            json!({
                "channel": ch.label(),
                "block_index": ch.block_index(),
                "gain_db": decoded["gain_db"],
                "enabled": decoded["enabled"],
                "polarity_inverted": decoded["inverted"],
                "delay_raw": decoded["delay"]["raw"],
                "hpf_freq_hz": decoded["hpf_freq_hz"],
                "lpf_freq_hz": decoded["lpf_freq_hz"],
                "peq": decoded["peq"],
            })
        })
        .collect();
    let digest = {
        let mut cat = bank03_vec.concat();
        for b in &bank04_vec {
            cat.extend_from_slice(b);
        }
        cat.extend_from_slice(globals);
        sha256_hex(&cat)
    };
    json!({
        "schema_version": QT_PRESET_SCHEMA_VERSION,
        "record_kind": QT_PRESET_RECORD_KIND,
        "protocol_version": 1,
        "preset_id": preset_id,
        "series_id": preset_id,
        "version": 1,
        "name": name,
        "description": description,
        "created_at": now_unix_ms(),
        "source": source_label,
        "identity": {
            "identity": state.vid_pid.clone().unwrap_or_else(|| "0483:5750".to_owned()),
            "vendor_id": 0x0483,
            "product_id": 0x5750,
            "firmware": state.firmware.clone().unwrap_or_else(|| EXPECTED_FIRMWARE.to_owned()),
            "serial": state.serial.clone().unwrap_or_default(),
            "mode": null,
            "mode_status": "unknown",
        },
        "provenance": {
            "fixture_source": state.source_label.clone().unwrap_or_default(),
            "fixtures": [],
            "origin": "qt-bridge snapshot/backup (raw bytes authoritative; typed fields re-decoded on load)",
        },
        "source_snapshot_id": format!("snap_{digest}"),
        "source_captured_at": now_unix_ms(),
        "snapshot": {
            "bank03": bank_obj(3, &bank03_vec),
            "bank04": bank_obj(4, &bank04_vec),
            "globals": {
                "source": if state.mode == BridgeMode::Simulator { "simulator-live" } else { "device-read" },
                "not_device_capture": state.mode == BridgeMode::Simulator,
                "raw_hex": hex_lower(globals),
                "size": GLOBALS_LEN,
                "sha256": sha256_hex(globals),
            },
        },
        "typed_fields": {
            "channels": typed_channels,
            "note": "Typed fields decoded with core codecs; numerical encodings remain INFERRED and unknown records r34..r36 / padding bytes remain opaque UNKNOWN read-only data. Raw snapshot bytes are authoritative; typed fields are re-decoded on load.",
        },
        "warnings": [],
        "limitations": [
            "Qt preset store (zac009.qt-preset.v1): compatible JSON shape with the Tauri preset schema, separate directory (never overwrites Tauri files).",
            "Load goes to draft only; hardware restore is blocked (E_H2_NOT_REQUESTED).",
        ],
        "hardware_write": false,
    })
}

fn typed_channels_from_record(record: &Value) -> Result<Vec<Value>, String> {
    let (_, b04raw, _, _) = validate_preset_record(record, None)?;
    let mut out = Vec::new();
    for (idx, raw) in b04raw.iter().enumerate() {
        let ch = ChannelId::new((idx + 1) as u8).map_err(|e| e.to_string())?;
        let decoded = decode_channel_for_q1(ch, raw);
        out.push(json!({
            "channel": ch.label(),
            "block_index": ch.block_index(),
            "gain_db": decoded["gain_db"],
            "enabled": decoded["enabled"],
            "polarity_inverted": decoded["inverted"],
            "delay_raw": decoded["delay"]["raw"],
            "hpf_freq_hz": decoded["hpf_freq_hz"],
            "lpf_freq_hz": decoded["lpf_freq_hz"],
            "peq": decoded["peq"],
        }));
    }
    Ok(out)
}

fn preset_summary(record: &Value) -> Value {
    let snap = record.get("snapshot");
    json!({
        "preset_id": record.get("preset_id"),
        "series_id": record.get("series_id"),
        "version": record.get("version"),
        "name": record.get("name"),
        "description": record.get("description"),
        "created_at": record.get("created_at"),
        "schema_version": record.get("schema_version"),
        "record_kind": record.get("record_kind"),
        "source": record.get("source"),
        "firmware": record.pointer("/identity/firmware").cloned().unwrap_or(Value::Null),
        "source_snapshot_id": record.get("source_snapshot_id"),
        "bank03_sha256": snap.and_then(|s| s.pointer("/bank03/sha256")).cloned().unwrap_or(Value::Null),
        "bank04_sha256": snap.and_then(|s| s.pointer("/bank04/sha256")).cloned().unwrap_or(Value::Null),
        "globals_sha256": snap.and_then(|s| s.pointer("/globals/sha256")).cloned().unwrap_or(Value::Null),
    })
}

fn cmd_preset_save(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "preset_save";
    check_generation(state, args, command)?;
    let name = arg_str(args, "name")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "name is required"))?;
    if !valid_display_name(name) {
        return fail(
            command,
            "E_VALIDATION",
            "preset name must be 1..=120 chars without control characters",
        );
    }
    let description = arg_str(args, "description").map(ToOwned::to_owned);
    if description
        .as_ref()
        .is_some_and(|d| d.chars().count() > 2000)
    {
        return fail(command, "E_VALIDATION", "description exceeds 2000 chars");
    }
    let preset_id = match arg_str(args, "preset_id") {
        Some(id) => {
            if !is_safe_id(id) {
                return fail(
                    command,
                    "E_VALIDATION",
                    "preset_id must match [A-Za-z0-9_-]{1,128}",
                );
            }
            id.to_owned()
        }
        None => slugify_name(name).ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                "could not derive a safe preset_id from name; pass preset_id",
            )
        })?,
    };
    let overwrite = arg_bool(args, "overwrite", false);
    let (bank03, bank04, globals, has_bank03, source_label) = {
        let snap = state.q1.snapshot.as_ref().ok_or_else(|| {
            err_named(
                command,
                "E_NO_SNAPSHOT",
                "no snapshot to save (connect first)",
            )
        })?;
        // Prefer draft bytes if a draft exists? No: presets save the SNAPSHOT
        // (device/backup truth). Draft is saved only via explicit include_draft.
        let include_draft = arg_bool(args, "include_draft", false);
        let b04 = if include_draft {
            state
                .q1
                .draft
                .as_ref()
                .map(|d| d.bank04.clone())
                .unwrap_or_else(|| snap.bank04.clone())
        } else {
            snap.bank04.clone()
        };
        (
            snap.bank03.clone(),
            b04,
            snap.globals,
            snap.has_bank03,
            if include_draft {
                "qt-draft"
            } else {
                "qt-snapshot"
            }
            .to_owned(),
        )
    };
    let record = build_preset_record(
        state,
        &preset_id,
        name.trim(),
        description.as_deref(),
        &source_label,
        &bank03,
        &bank04,
        &globals,
        has_bank03,
    );
    let bytes = serde_json::to_vec_pretty(&record)
        .map_err(|_| err_named(command, "E_VALIDATION", "serialize failed"))?;
    if bytes.len() > MAX_QT_PRESET_BYTES {
        return fail(command, "E_VALIDATION", "preset record too large");
    }
    let root = preset_root(state);
    let target = root.join(format!("{preset_id}.json"));
    match write_atomic(&root, &target, &bytes, overwrite) {
        Ok(()) => {}
        Err(e) if e == "already_exists" => {
            return Err(err_named(
                command,
                "E_PRESET_EXISTS",
                format!(
                    "preset {preset_id} already exists; pass overwrite:true explicitly or choose another name"
                ),
            ));
        }
        Err(e) => {
            return fail(
                command,
                "E_PRESET_STORE",
                format!("preset save failed: {e}"),
            );
        }
    }
    state.record(BridgeEvent::info(format!(
        "preset saved: {preset_id} (local file only, no hardware write)"
    )));
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "preset_id": preset_id, "preset": record,
        "summary": preset_summary(&record),
        "hardware_write": false, "local_library_operation": true,
    }))
}

fn cmd_preset_list(state: &BridgeState) -> CmdResult {
    let command = "preset_list";
    let root = preset_root(state);
    let files = match scan_preset_files(&root) {
        Ok(f) => f,
        Err(e) => return fail(command, "E_PRESET_STORE", e),
    };
    let mut summaries = Vec::new();
    let mut errors = Vec::new();
    for path in files {
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("?")
            .to_owned();
        match read_preset_file(&path) {
            Ok((value, _)) => match validate_preset_record(&value, None) {
                Ok(_) => summaries.push(preset_summary(&value)),
                Err(reason) => errors.push(json!({"file": fname, "reason": reason, "message": "Preset file could not be loaded and was skipped."})),
            },
            Err(reason) => errors.push(json!({"file": fname, "reason": reason, "message": "Preset file could not be loaded and was skipped."})),
        }
    }
    summaries.sort_by(|a, b| {
        a["preset_id"]
            .as_str()
            .unwrap_or("")
            .cmp(b["preset_id"].as_str().unwrap_or(""))
    });
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "presets": summaries, "errors": errors,
        "preset_dir_label": "qt-presets",
        "note": "Separate Qt store; Tauri preset files are never read or overwritten here.",
        "hardware_write": false,
    }))
}

fn cmd_preset_get(state: &BridgeState, args: &Value) -> CmdResult {
    let command = "preset_get";
    let id = arg_str(args, "preset_id")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "preset_id is required"))?;
    if !is_safe_id(id) {
        return fail(command, "E_VALIDATION", "invalid preset_id");
    }
    let root = preset_root(state);
    let path = root.join(format!("{id}.json"));
    let (value, _bytes) = read_preset_file(&path)
        .map_err(|e| err_named(command, "E_PRESET_NOT_FOUND", format!("preset {id}: {e}")))?;
    let (b03, b04raw, globals, rid) = validate_preset_record(&value, Some(id)).map_err(|e| {
        err_named(
            command,
            "E_PRESET_CORRUPT",
            format!("preset {id} corrupted: {e}"),
        )
    })?;
    let mut record = value.clone();
    // Re-decode typed fields from raw bytes (never trust stored summaries).
    if let Ok(typed) = typed_channels_from_record(&record)
        && let Some(tf) = record
            .get_mut("typed_fields")
            .and_then(Value::as_object_mut)
    {
        tf.insert("channels".to_owned(), json!(typed));
    }
    let _ = rid;
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "preset_id": id, "preset": record,
        "summary": preset_summary(&record),
        "bank03_sha256": sha256_hex(&b03.concat()),
        "bank04_sha256": sha256_hex(&b04raw.concat()),
        "globals_sha256": sha256_hex(&globals),
        "hardware_write": false,
    }))
}

fn load_preset_into_draft(
    state: &mut BridgeState,
    args: &Value,
    command: &str,
    origin_label: &str,
) -> CmdResult {
    check_generation(state, args, command)?;
    let id = arg_str(args, "preset_id")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "preset_id is required"))?;
    if !is_safe_id(id) {
        return fail(command, "E_VALIDATION", "invalid preset_id");
    }
    // Offline-capable: loading a preset creates a draft even with no session.
    let root = preset_root(state);
    let path = root.join(format!("{id}.json"));
    let (value, _bytes) = read_preset_file(&path)
        .map_err(|e| err_named(command, "E_PRESET_NOT_FOUND", format!("preset {id}: {e}")))?;
    let (_b03, b04raw, _globals, _rid) = validate_preset_record(&value, Some(id)).map_err(|e| {
        err_named(
            command,
            "E_PRESET_CORRUPT",
            format!("preset {id} corrupted: {e}"),
        )
    })?;
    let mut bank04 = Vec::new();
    for raw in &b04raw {
        let mut b = [0_u8; BLOCK_LEN];
        b.copy_from_slice(raw);
        bank04.push(b);
    }
    // Draft source generation = current snapshot generation (0 if offline).
    let source_gen = state.snapshot_generation;
    if let Some(draft) = state.q1.draft.as_mut() {
        draft.bank04 = bank04;
        draft.source_generation = source_gen;
        draft.origin = origin_label.to_owned();
        draft.field_origins.clear();
        draft
            .field_origins
            .insert("preset_load".to_owned(), format!("{origin_label}:{id}"));
    } else {
        state.q1.draft = Some(DraftModel {
            source_generation: source_gen,
            origin: origin_label.to_owned(),
            bank04,
            field_origins: BTreeMap::from([(
                "preset_load".to_owned(),
                format!("{origin_label}:{id}"),
            )]),
        });
    }
    state.q1.undo_stack.clear();
    state.q1.redo_stack.clear();
    state.q1.undo_labels.clear();
    state.q1.redo_labels.clear();
    state.record(BridgeEvent::info(format!(
        "preset loaded into draft: {id} (draft only; no hardware write)"
    )));
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(id)
        .to_owned();
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "preset_id": id, "name": name,
        "loaded_into": "draft",
        "hardware_write": false,
        "restore_to_device": "blocked_E_H2_NOT_REQUESTED",
        "state": state_document(state),
    }))
}

fn cmd_preset_load(state: &mut BridgeState, args: &Value) -> CmdResult {
    load_preset_into_draft(state, args, "preset_load", "preset_load")
}

fn cmd_preset_delete(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "preset_delete";
    check_generation(state, args, command)?;
    let id = arg_str(args, "preset_id")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "preset_id is required"))?;
    if !is_safe_id(id) {
        return fail(command, "E_VALIDATION", "invalid preset_id");
    }
    let root = preset_root(state);
    let path = root.join(format!("{id}.json"));
    let md = std::fs::symlink_metadata(&path).map_err(|_| {
        err_named(
            command,
            "E_PRESET_NOT_FOUND",
            format!("preset {id} not found"),
        )
    })?;
    if md.file_type().is_symlink() {
        return fail(
            command,
            "E_PRESET_STORE",
            "preset file is a symlink (rejected)",
        );
    }
    std::fs::remove_file(&path).map_err(|e| {
        err_named(
            command,
            "E_PRESET_STORE",
            format!("delete failed ({})", io_label(&e)),
        )
    })?;
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "deleted": id, "hardware_write": false,
    }))
}

fn cmd_preset_rename(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "preset_rename";
    check_generation(state, args, command)?;
    let id = arg_str(args, "preset_id")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "preset_id is required"))?;
    let new_name = arg_str(args, "new_name")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "new_name is required"))?;
    if !is_safe_id(id) || !valid_display_name(new_name) {
        return fail(command, "E_VALIDATION", "invalid preset_id or new_name");
    }
    let new_id_opt = arg_str(args, "new_preset_id");
    let root = preset_root(state);
    let path = root.join(format!("{id}.json"));
    let (mut value, _bytes) = read_preset_file(&path)
        .map_err(|e| err_named(command, "E_PRESET_NOT_FOUND", format!("preset {id}: {e}")))?;
    let _ = validate_preset_record(&value, Some(id)).map_err(|e| {
        err_named(
            command,
            "E_PRESET_CORRUPT",
            format!("preset {id} corrupted: {e}"),
        )
    })?;
    let new_id = match new_id_opt {
        Some(nid) => {
            if !is_safe_id(nid) {
                return fail(
                    command,
                    "E_VALIDATION",
                    "new_preset_id must match [A-Za-z0-9_-]{1,128}",
                );
            }
            nid.to_owned()
        }
        None => id.to_owned(),
    };
    if let Some(o) = value.as_object_mut() {
        o.insert("name".to_owned(), json!(new_name.trim()));
        o.insert("preset_id".to_owned(), json!(new_id));
    }
    let bytes = serde_json::to_vec_pretty(&value)
        .map_err(|_| err_named(command, "E_VALIDATION", "serialize failed"))?;
    if new_id == id {
        write_atomic(&root, &path, &bytes, true)
            .map_err(|e| err_named(command, "E_PRESET_STORE", format!("rename failed: {e}")))?;
    } else {
        let new_path = root.join(format!("{new_id}.json"));
        if new_path.exists() {
            return fail(
                command,
                "E_PRESET_EXISTS",
                format!("preset {new_id} already exists"),
            );
        }
        write_atomic(&root, &new_path, &bytes, false)
            .map_err(|e| err_named(command, "E_PRESET_STORE", format!("rename failed: {e}")))?;
        std::fs::remove_file(&path).map_err(|e| {
            err_named(
                command,
                "E_PRESET_STORE",
                format!("rename cleanup failed ({})", io_label(&e)),
            )
        })?;
    }
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "preset_id": new_id, "previous_preset_id": id,
        "name": new_name.trim(), "hardware_write": false,
        "summary": preset_summary(&value),
    }))
}

fn cmd_preset_export(state: &BridgeState, args: &Value) -> CmdResult {
    let command = "preset_export";
    let id = arg_str(args, "preset_id")
        .ok_or_else(|| err_named(command, "E_VALIDATION", "preset_id is required"))?;
    if !is_safe_id(id) {
        return fail(command, "E_VALIDATION", "invalid preset_id");
    }
    let root = preset_root(state);
    let path = root.join(format!("{id}.json"));
    let (value, bytes) = read_preset_file(&path)
        .map_err(|e| err_named(command, "E_PRESET_NOT_FOUND", format!("preset {id}: {e}")))?;
    let _ = validate_preset_record(&value, Some(id)).map_err(|e| {
        err_named(
            command,
            "E_PRESET_CORRUPT",
            format!("preset {id} corrupted: {e}"),
        )
    })?;
    let out_path_raw = arg_str(args, "path");
    let mut result = json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "preset_id": id, "preset": value,
        "export_json": String::from_utf8_lossy(&bytes).into_owned(),
        "hardware_write": false,
    });
    if let Some(raw_path) = out_path_raw {
        let dest = validate_export_path(raw_path).map_err(|e| {
            err_named(
                command,
                "E_VALIDATION",
                format!("export path rejected: {e}"),
            )
        })?;
        let dest_root = dest
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| root.clone());
        write_atomic(
            &dest_root,
            &dest,
            &bytes,
            arg_bool(args, "overwrite", false),
        )
        .map_err(|e| {
            if e == "already_exists" {
                err_named(
                    command,
                    "E_PRESET_EXISTS",
                    "export target already exists; pass overwrite:true".to_string(),
                )
            } else {
                err_named(
                    command,
                    "E_PRESET_STORE",
                    format!("export write failed: {e}"),
                )
            }
        })?;
        if let Some(o) = result.as_object_mut() {
            o.insert(
                "written_path".to_owned(),
                json!(dest.file_name().and_then(|n| n.to_str()).unwrap_or("")),
            );
            o.insert("written".to_owned(), json!(true));
        }
    }
    Ok(result)
}

fn cmd_preset_import(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "preset_import";
    check_generation(state, args, command)?;
    // Accepts inline content or an explicit absolute path (validated).
    let bytes: Vec<u8> = if let Some(text) = arg_str(args, "content") {
        if text.len() > MAX_QT_PRESET_BYTES {
            return fail(command, "E_VALIDATION", "import content too large");
        }
        text.as_bytes().to_vec()
    } else if let Some(raw_path) = arg_str(args, "path") {
        let path = validate_export_path(raw_path).map_err(|e| {
            err_named(
                command,
                "E_VALIDATION",
                format!("import path rejected: {e}"),
            )
        })?;
        let md = std::fs::symlink_metadata(&path)
            .map_err(|_| err_named(command, "E_PRESET_NOT_FOUND", "import file not found"))?;
        if md.file_type().is_symlink() || !md.file_type().is_file() {
            return fail(
                command,
                "E_VALIDATION",
                "import path must be a regular file (not a symlink)",
            );
        }
        if md.len() > MAX_QT_PRESET_BYTES as u64 {
            return fail(command, "E_VALIDATION", "import file too large");
        }
        std::fs::read(&path).map_err(|e| {
            err_named(
                command,
                "E_PRESET_STORE",
                format!("read failed ({})", io_label(&e)),
            )
        })?
    } else {
        return fail(command, "E_VALIDATION", "content or path is required");
    };
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| err_named(command, "E_PRESET_CORRUPT", "import rejected: invalid JSON"))?;
    let (_b03, _b04, _g, rid) = validate_preset_record(&value, None)
        .map_err(|e| err_named(command, "E_PRESET_CORRUPT", format!("import rejected: {e}")))?;
    // Optional target id override (must differ or overwrite explicitly).
    let target_id = arg_str(args, "preset_id").unwrap_or(&rid).to_owned();
    if !is_safe_id(&target_id) {
        return fail(command, "E_VALIDATION", "invalid target preset_id");
    }
    let mut record = value.clone();
    if let Some(o) = record.as_object_mut() {
        o.insert("preset_id".to_owned(), json!(target_id.clone()));
    }
    let out_bytes = serde_json::to_vec_pretty(&record)
        .map_err(|_| err_named(command, "E_VALIDATION", "serialize failed"))?;
    let root = preset_root(state);
    let target = root.join(format!("{target_id}.json"));
    write_atomic(
        &root,
        &target,
        &out_bytes,
        arg_bool(args, "overwrite", false),
    )
    .map_err(|e| {
        if e == "already_exists" {
            err_named(
                command,
                "E_PRESET_EXISTS",
                format!("preset {target_id} already exists; pass overwrite:true"),
            )
        } else {
            err_named(
                command,
                "E_PRESET_STORE",
                format!("import write failed: {e}"),
            )
        }
    })?;
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command, "preset_id": target_id, "summary": preset_summary(&record),
        "imported_into": "preset_store (load with preset_load to draft; no hardware write)",
        "hardware_write": false,
    }))
}

/// Q1-12: reserved `preset_compare` references. `"snapshot"` = the current
/// immutable connected-device snapshot (never the draft, never a simulator
/// fallback); `"draft"` = the current editable draft. Checked before any
/// filesystem access, so a stored preset literally named `snapshot`/`draft`
/// is shadowed for compare only (still reachable via get/load/export).
const RESERVED_SNAPSHOT_REF: &str = "snapshot";
const RESERVED_DRAFT_REF: &str = "draft";

fn cmd_preset_compare(state: &BridgeState, args: &Value) -> CmdResult {
    let command = "preset_compare";
    // Q1-07 Medium-1: both ids are validated with `is_safe_id` BEFORE any
    // path join (the old live closure joined unvalidated ids, allowing
    // `../` traversal out of the preset store).
    // Q1-12: generation-independent read-only compare (no
    // `check_generation`, no mutation, no hardware write). Returns
    // `(blocks, globals, resolved_kind)` where kind is
    // `preset|snapshot|draft` for the response echo.
    #[allow(clippy::type_complexity)]
    let load_raw = |which: &str| -> Result<(Vec<Vec<u8>>, Vec<u8>, &'static str), Value> {
        let id = arg_str(args, which).ok_or_else(|| {
            err_named(
                command,
                "E_VALIDATION",
                format!("{which} (preset_id) is required"),
            )
        })?;
        if !is_safe_id(id) {
            return fail(command, "E_VALIDATION", "invalid preset_id");
        }
        if id == RESERVED_SNAPSHOT_REF {
            let snap = state.q1.snapshot.as_ref().ok_or_else(|| {
                err_named(
                    command,
                    "E_NO_SNAPSHOT",
                    "no current snapshot to compare against (connect and take a snapshot first; \
                     offline/never-connected compares never fall back to simulator or draft)",
                )
            })?;
            let blocks: Vec<Vec<u8>> = snap.bank04.iter().map(|b| b.to_vec()).collect();
            return Ok((blocks, snap.globals.to_vec(), "snapshot"));
        }
        if id == RESERVED_DRAFT_REF {
            let draft = state.q1.draft.as_ref().ok_or_else(|| {
                err_named(
                    command,
                    "E_NO_DRAFT",
                    "no current draft to compare against (connect, take a snapshot, or load a preset into the draft first; \
                     offline/never-connected compares never fall back to simulator or snapshot)",
                )
            })?;
            // Globals are snapshot-owned (the draft model carries bank04
            // only); echo that explicitly in the response so
            // globals_equal is never misread as a draft comparison.
            let globals = state
                .q1
                .snapshot
                .as_ref()
                .map(|s| s.globals.to_vec())
                .unwrap_or_default();
            let blocks: Vec<Vec<u8>> = draft.bank04.iter().map(|b| b.to_vec()).collect();
            return Ok((blocks, globals, "draft"));
        }
        let root = preset_root(state);
        let (value, _) = read_preset_file(&root.join(format!("{id}.json")))
            .map_err(|e| err_named(command, "E_PRESET_NOT_FOUND", e))?;
        let (b03, b04r, globals, _) = validate_preset_record(&value, Some(id))
            .map_err(|e| err_named(command, "E_PRESET_CORRUPT", e))?;
        let _ = b03;
        Ok((b04r, globals, "preset"))
    };
    let (a_blocks, a_globals, a_kind) = load_raw("preset_id_a")?;
    let (b_blocks, b_globals, b_kind) = load_raw("preset_id_b")?;
    let mut channels = Vec::new();
    for idx in 0..10_usize {
        let ch = ChannelId::new((idx + 1) as u8).expect("1..=10");
        let fields = changed_fields(
            &a_blocks[idx]
                .clone()
                .try_into()
                .unwrap_or([0_u8; BLOCK_LEN]),
            &b_blocks[idx]
                .clone()
                .try_into()
                .unwrap_or([0_u8; BLOCK_LEN]),
        );
        channels.push(json!({
            "channel": ch.label(), "block_index": ch.block_index(),
            "equal": fields.is_empty(), "changed_fields": fields,
        }));
    }
    Ok(json!({
        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
        "command": command,
        "preset_id_a": args.get("preset_id_a"), "preset_id_b": args.get("preset_id_b"),
        "reference_a": a_kind, "reference_b": b_kind,
        "reserved_references": {
            "snapshot": "current immutable connected-device snapshot (E_NO_SNAPSHOT when none; never simulator/draft fallback)",
            "draft": "current editable draft (E_NO_DRAFT when none; globals are snapshot-owned, see globals_note)"
        },
        "globals_note": if a_kind == "preset" && b_kind == "preset" {
            "stored preset globals compared"
        } else if a_kind == "draft" || b_kind == "draft" {
            "a draft side carries no globals of its own: the snapshot globals (or empty when no snapshot) are used, so globals_equal against a draft side only reflects the snapshot side"
        } else {
            "snapshot globals compared"
        },
        "bank04_equal": a_blocks == b_blocks,
        "globals_equal": a_globals == b_globals,
        "channels": channels,
        "snapshot_generation": state.snapshot_generation,
        "note": "restore preview/diff only; actual hardware restore is blocked (E_H2_NOT_REQUESTED)",
        "hardware_write": false,
    }))
}

// ---------------------------------------------------------------------------
// Dispatcher
// ---------------------------------------------------------------------------

const FORBIDDEN_COMMANDS: &[&str] = &[
    "apply_to_device",
    "apply",
    "write",
    "write_to_device",
    "restore_to_device",
    "restore",
    "preset_restore_to_device",
    "execute_plan",
    "plan_apply",
    "firmware_flash",
    "reset_device",
    "factory_reset",
    "set_globals",
    "set_routing_mode",
];

impl BridgeState {
    /// Q1-02 generic JSON command entry point (Rust-facing; the C ABI
    /// `zac_q1_command_json` wraps this). Never panics on bad input:
    /// malformed JSON / unknown commands return structured error JSON.
    pub fn q1_command(&mut self, request: &Value) -> Value {
        let command = request
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let args = request.get("args").cloned().unwrap_or_else(|| json!({}));
        let args_obj = if args.is_object() {
            &args
        } else {
            return err_named(&command, "E_INVALID_REQUEST", "args must be a JSON object");
        };
        let result: CmdResult = (|| -> CmdResult {
            match command.as_str() {
                "" => fail(&command, "E_INVALID_REQUEST", "command is required"),
                "get_state" | "state" => Ok(state_document(self)),
                "get_capabilities" | "capabilities" => Ok(json!({
                    "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                    "command": command.as_str(), "capabilities": capabilities_json(self),
                    "snapshot_generation": self.snapshot_generation,
                    "read_only_hardware": true, "real_apply_blocked": true,
                })),
                "connect" => cmd_connect(self, args_obj),
                "disconnect" => {
                    // Q1-09 R2-L2: a stale nonzero expectation IS refused
                    // at this Q1 layer (E_STALE_GENERATION below). The UI
                    // disconnect path does not use this command: the C++
                    // Backend calls the Q0 disconnect on the worker thread
                    // directly (backend.cpp `requestDisconnect`), so the
                    // user-visible disconnect never blocks on generation.
                    // Absent/zero = plain disconnect.
                    if let Some(expected) = arg_u64(args_obj, "expected_generation")
                        && expected != 0
                        && expected != self.snapshot_generation
                    {
                        return Err(err_named(
                            &command,
                            "E_STALE_GENERATION",
                            format!(
                                "stale generation: expected {expected}, current {} — re-read state first",
                                self.snapshot_generation
                            ),
                        ));
                    }
                    Ok(self.disconnect())
                }
                "refresh_snapshot" | "take_snapshot" => cmd_take_snapshot(self, args_obj),
                "set_peq_band" => cmd_set_peq_band(self, args_obj),
                "set_output" => cmd_set_output(self, args_obj),
                "set_delay_raw" => cmd_set_delay_raw(self, args_obj),
                "set_crossover_freq" => cmd_set_crossover_freq(self, args_obj),
                "set_routing_lane" => cmd_set_routing_lane(self, args_obj),
                "copy_channel" => cmd_copy_channel(self, args_obj),
                "revert_draft" => cmd_revert(self, args_obj),
                "reset_draft" => cmd_reset_draft(self, args_obj),
                "undo_draft" => cmd_undo_redo(self, args_obj, "undo_draft"),
                "redo_draft" => cmd_undo_redo(self, args_obj, "redo_draft"),
                "get_draft" => {
                    require_draft(self, &command)?;
                    Ok(state_document(self))
                }
                "get_routing" => {
                    let channel = parse_channel_arg(args_obj, &command)?;
                    let idx = channel_index(channel);
                    let block = match (&self.q1.snapshot, &self.q1.draft) {
                        (_, Some(d)) if arg_bool(args_obj, "draft", false) => d.bank04[idx],
                        (Some(s), _) => s.bank04[idx],
                        _ => {
                            return fail(
                                &command,
                                "E_NO_SNAPSHOT",
                                "no snapshot/draft routing data",
                            );
                        }
                    };
                    Ok(json!({
                        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                        "command": command.as_str(), "routing": routing_json_for_block(channel, &block),
                        "snapshot_generation": self.snapshot_generation,
                    }))
                }
                "export_h1" => {
                    // Read-only export; intentionally NO generation guard
                    // (the export itself bumps the generation counter).
                    let doc = self.export_h1_json();
                    Ok(doc)
                }
                "measurement_import_csv" => cmd_measurement_import_csv(self, args_obj, false),
                "measurement_import_wav" => cmd_measurement_import_wav(self, args_obj),
                "measurement_demo" => cmd_measurement_import_csv(self, args_obj, true),
                "measurement_list" => cmd_measurement_list(self),
                "measurement_preview" => cmd_measurement_preview(self, args_obj),
                "measurement_delete" => cmd_measurement_delete(self, args_obj),
                "auto_eq_propose" => cmd_auto_eq_propose(self, args_obj),
                "auto_eq_preview_to_draft" => cmd_auto_eq_preview(self, args_obj),
                "auto_ta_manual" => cmd_auto_ta_manual(self, args_obj),
                "auto_ta_acoustic" => cmd_auto_ta_acoustic(self, args_obj),
                "auto_ta_preview_to_draft" => cmd_auto_ta_preview(self, args_obj),
                "preset_save" => cmd_preset_save(self, args_obj),
                "preset_list" => cmd_preset_list(self),
                "preset_get" => cmd_preset_get(self, args_obj),
                "preset_load" => cmd_preset_load(self, args_obj),
                "preset_delete" => cmd_preset_delete(self, args_obj),
                "preset_rename" => cmd_preset_rename(self, args_obj),
                "preset_export" => cmd_preset_export(self, args_obj),
                "preset_import" => cmd_preset_import(self, args_obj),
                "preset_compare" => cmd_preset_compare(self, args_obj),
                "validate_path" => cmd_validate_path(self, args_obj),
                "read_file_text" => cmd_read_file_text(self, args_obj),
                "write_file_text" => cmd_write_file_text(self, args_obj),
                "diagnostics" => Ok(self.diagnostics_json()),
                "channel_response" => {
                    let channel = parse_channel_arg(args_obj, &command)?;
                    let idx = channel_index(channel);
                    let use_draft = arg_bool(args_obj, "draft", false);
                    let block = match (&self.q1.snapshot, &self.q1.draft, use_draft) {
                        (_, Some(d), true) => (d.bank04[idx], ResponseSource::Draft),
                        (Some(s), _, _) => (s.bank04[idx], ResponseSource::Snapshot),
                        _ => {
                            return fail(
                                &command,
                                "E_NO_SNAPSHOT",
                                "no snapshot for channel response",
                            );
                        }
                    };
                    let response = match block.1 {
                        ResponseSource::Snapshot => response_json_for_block(channel, &block.0),
                        ResponseSource::Draft => {
                            match response_for_block(channel, &block.0, ResponseSource::Draft) {
                                Ok(r) => response_json(&r),
                                Err(e) => {
                                    json!({"model_status": "unavailable", "measured": false, "source": "draft", "error": e.to_string(), "traces": {"peq_db": [], "hpf_db": [], "lpf_db": [], "combined_db": []}, "frequencies_hz": []})
                                }
                            }
                        }
                    };
                    Ok(json!({
                        "ok": true, "q1_schema_version": Q1_SCHEMA_VERSION, "schema_version": SCHEMA_VERSION,
                        "command": command.as_str(), "channel": channel.label(),
                        "block_index": channel.block_index(),
                        "snapshot_generation": self.snapshot_generation,
                        "source": block.1.as_str(), "response": response,
                    }))
                }
                _ if FORBIDDEN_COMMANDS.contains(&command.as_str()) => Err(err_named(
                    &command,
                    "E_H2_NOT_REQUESTED",
                    format!(
                        "command {command:?} is a physical commit and is always refused in Q1 (H2 NOT_REQUESTED); \
                         this bridge has no A1/write API. Editing is draft-only (simulator+REAL preview)."
                    ),
                )),
                other => Err(err_named(
                    &command,
                    "E_UNKNOWN_COMMAND",
                    format!(
                        "unknown command {other:?}; no arbitrary command console exists (see get_capabilities)"
                    ),
                )),
            }
        })();
        match result {
            Ok(mut v) => {
                if let Some(o) = v.as_object_mut() {
                    o.entry("snapshot_generation".to_owned())
                        .or_insert(json!(self.snapshot_generation));
                }
                v
            }
            Err(e) => e,
        }
    }

    /// Convenience: parse a JSON text request and dispatch (never panics).
    pub fn q1_command_text(&mut self, text: &str) -> Value {
        match serde_json::from_str::<Value>(text) {
            Ok(v) => self.q1_command(&v),
            Err(e) => err_named(
                "",
                "E_INVALID_REQUEST",
                format!("invalid JSON request: {e}"),
            ),
        }
    }
}

fn cmd_connect(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "connect";
    let mode = arg_str(args, "mode").ok_or_else(|| {
        err_named(
            command,
            "E_INVALID_REQUEST",
            "mode (\"simulator\"|\"real\") is required",
        )
    })?;
    let value = match mode {
        "simulator" => state.connect_simulator(),
        "real" => state.connect_real(),
        other => {
            return fail(
                command,
                "E_INVALID_REQUEST",
                format!("unknown mode {other:?} (simulator|real); no automatic fallback exists"),
            );
        }
    };
    Ok(value)
}

fn cmd_take_snapshot(state: &mut BridgeState, args: &Value) -> CmdResult {
    let command = "take_snapshot";
    // take_snapshot is the generation-CREATING command: an absent or zero
    // expectation means "take a fresh snapshot" (startup/reconnect path).
    // A present nonzero expectation must still match (stale callers fail).
    if let Some(expected) = arg_u64(args, "expected_generation")
        && expected != 0
        && expected != state.snapshot_generation
    {
        return Err(err_named(
            command,
            "E_STALE_GENERATION",
            format!(
                "stale generation: expected {expected}, current {} — re-read state first",
                state.snapshot_generation
            ),
        ));
    }
    if state.session.is_none() || state.connection != ConnectionStateLabel::Ready {
        return fail(
            command,
            "E_NO_SESSION",
            "no ready session (connect first; real failure never falls back to simulator)",
        );
    }
    // Full coherent read via the holder (channels + globals + bank03).
    let full = {
        let holder = state.session.as_mut().expect("checked");
        holder.read_full_snapshot()
    };
    let (channels, globals, bank03) = match full {
        Ok(v) => v,
        Err(m) => {
            return Err(state.fail(ConnectionStateLabel::Error, m));
        }
    };
    let generation = state.next_generation();
    state.channels = channels;
    state.q1.connection_id += 1;
    if state.q1.connected_at_unix_ms.is_none() {
        state.q1.connected_at_unix_ms = Some(now_unix_ms());
    }
    let snap = SnapshotModel {
        generation,
        mode: state.mode.as_str().to_owned(),
        firmware: state.firmware.clone(),
        vid_pid: state.vid_pid.clone(),
        serial: state.serial.clone(),
        source: state.source_label.clone().unwrap_or_default(),
        simulated: state.mode == BridgeMode::Simulator,
        connected_at_unix_ms: state.q1.connected_at_unix_ms.unwrap_or_else(now_unix_ms),
        bank03: bank03.clone(),
        bank04: state.channels.iter().map(|c| c.raw_block).collect(),
        globals,
        has_globals: true,
        has_bank03: true,
    };
    state.q1.has_h1_export_data = true;
    state.q1.channels_data_status = snap
        .bank04
        .iter()
        .map(|b| {
            if decode_output(b).is_ok() && decode_r32(b).is_ok() {
                "decoded".to_owned()
            } else {
                "unknown".to_owned()
            }
        })
        .collect();
    state.q1.snapshot = Some(snap.clone());
    state.q1.draft = Some(DraftModel {
        source_generation: generation,
        origin: "connect".to_owned(),
        bank04: snap.bank04.clone(),
        field_origins: BTreeMap::new(),
    });
    state.q1.undo_stack.clear();
    state.q1.redo_stack.clear();
    state.q1.undo_labels.clear();
    state.q1.redo_labels.clear();
    state.record(BridgeEvent::info(format!(
        "Q1 snapshot taken (generation {generation}, read-only; draft initialised from snapshot)"
    )));
    Ok(state_document(state))
}

// ---------------------------------------------------------------------------
// C ABI (Q1): zac_q1_command_json / zac_q1_state_json
// Free returned strings with zac_q0_free (same allocator).
// ---------------------------------------------------------------------------

/// Generic Q1 JSON command dispatch. Request: `{"command":"...","args":{...}}`.
/// Always returns heap JSON (structured errors included) or NULL only on
/// allocation failure/panic. Free with `zac_q0_free`.
///
/// # Safety
///
/// `request_json` must be NULL or a NUL-terminated UTF-8 string valid for
/// the call.
#[unsafe(no_mangle)]
pub extern "C" fn zac_q1_command_json(
    request_json: *const std::os::raw::c_char,
) -> *mut std::os::raw::c_char {
    let request_text = crate::c_str_to_string(request_json);
    crate::run_guarded(move || {
        let value = crate::with_state(|state| match request_text.as_deref() {
            Some(text) => state.q1_command_text(text),
            None => err_named("", "E_INVALID_REQUEST", "null/invalid request"),
        });
        value.to_string()
    })
}

/// Full Q1 state document (snapshot + draft + capabilities + diagnostics).
///
/// # Safety
///
/// No pointers are taken; returns heap JSON or NULL on failure.
#[unsafe(no_mangle)]
pub extern "C" fn zac_q1_state_json() -> *mut std::os::raw::c_char {
    crate::run_guarded(move || {
        let value = crate::with_state(|state| state_document(state));
        value.to_string()
    })
}
