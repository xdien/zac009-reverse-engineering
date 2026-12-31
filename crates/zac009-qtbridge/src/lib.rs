//! Read-only Qt/QML backend bridge for ZAC-009 (`MLPH-EV1.03`).
//!
//! Q0 slice: a thin C ABI JSON bridge between the existing pure-Rust SDK
//! (`zac009-protocol` / `zac009-core` / `zac009-simulator` / `zac009-usb` /
//! `zac009-transport`) and a future Qt 6 QML frontend. Chosen over CXX-Qt
//! because CXX-Qt is not installed, not in the offline crate cache, and the
//! network is offline; a documented C ABI taking complete JSON documents is
//! simpler and reliable enough for a read-only UI. `unsafe` exists only at
//! the FFI pointer boundary (string hand-off in/out); all logic is safe Rust.
//!
//! # Read-only proof
//!
//! The bridge holds a [`Session`] with [`WritePolicy::ReadOnly`] and only
//! ever calls `read_version` / `read_global` / `read_block` (A2 request
//! frames). There is no A1/write API in this crate, no plan/apply path, and
//! no constructor that enables writes. Offline tests wrap the simulator
//! transport in a recording transport and assert that every outgoing frame
//! in connect/snapshot/reconnect/disconnect/error paths is an A2 query.
//!
//! # Modes and labels
//!
//! * `simulator`: explicitly connected against the embedded tracked
//!   export-01 fixtures (`FixtureKind::from_bytes` validation, exactly as
//!   the Tauri adapter does). Values are fixture data, clearly labelled
//!   `simulated: true`; they are not measured hardware readings.
//! * `real`: Linux only. Enumerates hidraw via
//!   [`zac009_usb::LinuxHidrawBackend`], requires the expected
//!   `0483:5750` / interface 0 / 64-byte identity without hardcoding success,
//!   opens [`zac009_usb::HidTransport`], and requires an exact
//!   `MLPH-EV1.03` version reply; anything else closes the session and
//!   reports `unsupported_firmware`/`error`. The hidraw report convention is
//!   unverified until hardware gate H1.
//!
//! Connecting either mode (or disconnecting, or any connect failure) clears
//! the previous snapshot: stale channel data is never shown for a new mode.
//!
//! # C ABI
//!
//! `zac_q0_init`, `zac_q0_free`, `zac_q0_list_devices`,
//! `zac_q0_connect_json`, `zac_q0_disconnect`, `zac_q0_snapshot`,
//! `zac_q0_diagnostics`. All return heap `CString` JSON (free with
//! `zac_q0_free`), or `null` on allocation failure/panic — never crash.
//! See `zac_q0_bridge.h` (also embedded in this crate).
//!
//! # Sanitization
//!
//! Diagnostics events carry `unix_ms`, level and a sanitized message. Host
//! filesystem paths (home directory, workspace paths) are never emitted;
//! device paths are reported as their bare `hidrawN` node name only.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::AssertUnwindSafe;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use zac009_core::ChannelId;
use zac009_core::fields::crossover::decode_r32;
use zac009_core::fields::output::decode_output;
use zac009_core::fields::peq::decode_block as decode_peq_block;
use zac009_core::session::{Session, SessionConfig, WritePolicy};
use zac009_protocol::{BankGroup, GlobalIndex};
use zac009_simulator::{FixtureData, FixtureKind, SimulatorDevice, SimulatorTransport};
use zac009_transport::Transport;
use zac009_usb::{ExpectedUsbConfig, HidError, HidTransport};

pub mod export01;
pub mod h1_audit;
pub mod h1_real;
pub mod q1;
pub use q1::{zac_q1_command_json, zac_q1_state_json};
pub mod response;

#[cfg(target_os = "linux")]
use zac009_usb::LinuxHidrawBackend;

/// Expected firmware string; any other version reply is unsupported.
pub const EXPECTED_FIRMWARE: &str = "MLPH-EV1.03";
/// Bridge schema version emitted as `schema_version`.
pub const SCHEMA_VERSION: u32 = 1;
/// Label for the embedded tracked export-01 fixture bundle.
pub const FIXTURE_SOURCE_LABEL: &str = "embedded export-01 (tracked fixtures, byte-identical copies of apps/studio/src-tauri/fixtures)";
/// Simulator transport kind label.
pub const SIMULATOR_TRANSPORT_LABEL: &str = "simulator";
/// Real transport kind label (from `zac009-usb`).
pub const REAL_TRANSPORT_LABEL: &str = "usb-hid";
const EMBEDDED_EXPORT01_BANK03: &[u8] = include_bytes!("export01-bank-03.bin");
const EMBEDDED_EXPORT01_BANK04: &[u8] = include_bytes!("export01-bank-04.bin");

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Sanitize a diagnostic message: strip home/workspace paths defensively so
/// copied logs never carry host usernames or absolute host directories.
/// Device node names (`hidrawN`) and bare file names are kept.
#[must_use]
pub fn sanitize_message(message: &str) -> String {
    let mut out = message.to_owned();
    if let Some(home) = std::env::var_os("HOME") {
        let home = home.to_string_lossy();
        if !home.is_empty() {
            out = out.replace(home.as_ref(), "~");
        }
    }
    // Any remaining absolute path with >= 3 components is collapsed to its
    // final component (covers workspace checkouts outside $HOME).
    let mut cleaned = String::with_capacity(out.len());
    let mut current = String::new();
    let flush = |segment: &mut String, cleaned: &mut String| {
        if (segment.starts_with('/') || segment.starts_with("~/"))
            && segment.matches('/').count() >= 3
        {
            let last = segment.rsplit('/').next().unwrap_or(segment.as_str());
            cleaned.push_str(last);
        } else {
            cleaned.push_str(segment);
        }
        segment.clear();
    };
    for ch in out.chars() {
        if ch == ' ' || ch == '\'' || ch == '"' || ch == '(' || ch == ')' || ch == ':' {
            flush(&mut current, &mut cleaned);
            cleaned.push(ch);
        } else {
            current.push(ch);
        }
    }
    flush(&mut current, &mut cleaned);
    cleaned
}

/// One sanitized diagnostics event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeEvent {
    /// Unix epoch milliseconds when the event was recorded.
    pub unix_ms: u64,
    /// Level: `info`, `warn` or `error`.
    pub level: &'static str,
    /// Sanitized human-readable message.
    pub message: String,
}

impl BridgeEvent {
    fn info(message: impl Into<String>) -> Self {
        Self {
            unix_ms: now_unix_ms(),
            level: "info",
            message: sanitize_message(&message.into()),
        }
    }

    fn warn(message: impl Into<String>) -> Self {
        Self {
            unix_ms: now_unix_ms(),
            level: "warn",
            message: sanitize_message(&message.into()),
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            unix_ms: now_unix_ms(),
            level: "error",
            message: sanitize_message(&message.into()),
        }
    }

    pub(crate) fn to_json(&self) -> Value {
        json!({
            "unix_ms": self.unix_ms,
            "level": self.level,
            "message": self.message,
        })
    }

    fn log_line(&self) -> String {
        format!("[{}] {}: {}", self.unix_ms, self.level, self.message)
    }
}

/// Connection state surfaced as `connection.state` in JSON.
///
/// Discovered / access-denied / connected-unverified / ready / error are
/// deliberately distinct so the UI never implies verification it lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionStateLabel {
    /// No session; nothing attempted recently (or cleanly disconnected).
    Disconnected,
    /// Enumeration found no matching device.
    NoDevice,
    /// Enumeration found a matching device but it was not (successfully) opened.
    UsbDetected,
    /// OS denied opening the hidraw node.
    AccessDenied,
    /// Device opened but firmware not yet verified (transient/internal).
    ConnectedUnverified,
    /// Session open and firmware verified; reads available.
    Ready,
    /// Last connect/read attempt failed (see `connection.error`).
    Error,
}

impl ConnectionStateLabel {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::NoDevice => "no_device",
            Self::UsbDetected => "usb_detected",
            Self::AccessDenied => "access_denied",
            Self::ConnectedUnverified => "connected_unverified",
            Self::Ready => "ready",
            Self::Error => "error",
        }
    }
}

/// Bridge mode (explicit; never guessed from transport behaviour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeMode {
    /// No explicit connection has been made.
    None,
    /// Explicit simulator connection over embedded fixtures.
    Simulator,
    /// Explicit real Linux hidraw connection.
    Real,
}

impl BridgeMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Simulator => "simulator",
            Self::Real => "real",
        }
    }
}

/// Decoded per-channel snapshot data (one Bank04 block).
#[derive(Debug, Clone)]
pub struct ChannelSnapshot {
    /// Public channel id (`H1`..`H10`).
    pub channel: ChannelId,
    /// SHA-256 hex of the raw 296-byte block.
    pub block_sha256: String,
    /// Exact raw 296-byte Bank04 block (Q1-02 draft/snapshot separation).
    pub raw_block: [u8; 296],
    /// Decoded JSON for this channel (see `channel_json`).
    pub json: Value,
}

/// Mutable bridge state behind the global mutex.
pub struct BridgeState {
    mode: BridgeMode,
    connection: ConnectionStateLabel,
    firmware: Option<String>,
    vid_pid: Option<String>,
    serial: Option<String>,
    transport_label: Option<String>,
    source_label: Option<String>,
    fixture_info: Vec<Value>,
    error: Option<String>,
    events: Vec<BridgeEvent>,
    channels: Vec<ChannelSnapshot>,
    session: Option<Box<dyn SessionHolder>>,
    /// Q1-02 service state (draft/history/measurements); see `q1` module.
    /// Q1-02 service state (draft/history/measurements); see `q1` module.
    pub q1: q1::Q1State,
    /// Monotonic counter bumped on every state-changing snapshot emission
    /// (connect/disconnect/refresh/error). Lets consumers detect stale data.
    snapshot_generation: u64,
}

// `Session<T>` is generic over the transport; the holder trait keeps the
// global state monomorphic-free. Implementations only read.
/// Q1-02 full coherent read result (channels, globals 24 B, Bank03 blocks).
#[allow(clippy::type_complexity)]
pub(crate) type FullSnapshotRead = Result<(Vec<ChannelSnapshot>, [u8; 24], Vec<Vec<u8>>), String>;

trait SessionHolder: Send {
    fn read_snapshot(&mut self) -> Result<Vec<ChannelSnapshot>, String>;
    /// Q1-02: one coherent read = Bank04 H1..H10 + globals G0/G1/G2 (24 B).
    fn read_full_snapshot(&mut self) -> FullSnapshotRead;
    fn read_verified_export(
        &mut self,
        mode: &str,
        simulated: bool,
        source: &str,
        firmware: Option<&str>,
        snapshot_generation: u64,
        started_unix_ms: u64,
    ) -> Value;
    fn close(&mut self);
}

fn export_from_session<T: Transport>(
    session: &mut Session<T>,
    mode: &str,
    simulated: bool,
    source: &str,
    firmware: Option<&str>,
    snapshot_generation: u64,
    started_unix_ms: u64,
) -> Value {
    let (blocks, channels, complete, version_status, version_ascii) =
        export01::read_verified_export(
            session,
            firmware.unwrap_or_default(),
            mode,
            source,
            snapshot_generation,
            started_unix_ms,
            &|channel, bytes| decode_channel(channel, bytes).json,
        );
    export01::export_document(
        mode,
        simulated,
        source,
        firmware,
        snapshot_generation,
        started_unix_ms,
        now_unix_ms(),
        blocks,
        channels,
        complete,
        version_status,
        &version_ascii,
    )
}

struct SimulatorHolder<T: Transport> {
    session: Session<T>,
}

struct RealHolder<T: Transport> {
    session: Session<T>,
}

fn read_full<T: Transport>(session: &mut Session<T>) -> FullSnapshotRead {
    let channels = read_channels(session)?;
    let mut globals = [0_u8; 24];
    for (slot, index) in [GlobalIndex::G0, GlobalIndex::G1, GlobalIndex::G2]
        .into_iter()
        .enumerate()
    {
        let data = session
            .read_global(index)
            .map_err(|e| format!("read global {index:?} failed: {e}"))?;
        globals[slot * 8..slot * 8 + 8].copy_from_slice(&data.bytes);
    }
    let mut bank03 = Vec::with_capacity(5);
    for block in 0..5_u8 {
        let read = session
            .read_block(BankGroup::Bank3, block)
            .map_err(|e| format!("read Bank03 block {block} failed: {e}"))?;
        if read.bytes.len() != 288 {
            return Err(format!(
                "Bank03 block {block} size {} (expected 288)",
                read.bytes.len()
            ));
        }
        bank03.push(read.bytes);
    }
    Ok((channels, globals, bank03))
}

fn read_channels<T: Transport>(session: &mut Session<T>) -> Result<Vec<ChannelSnapshot>, String> {
    let mut channels = Vec::with_capacity(10);
    for number in 1..=10_u8 {
        let channel = ChannelId::new(number).map_err(|e| e.to_string())?;
        let read = session
            .read_block(BankGroup::Bank4, channel.block_index())
            .map_err(|e| format!("read {} failed: {e}", channel.label()))?;
        channels.push(decode_channel(channel, &read.bytes));
    }
    Ok(channels)
}

impl<T: Transport + Send + 'static> SessionHolder for SimulatorHolder<T> {
    fn read_snapshot(&mut self) -> Result<Vec<ChannelSnapshot>, String> {
        read_channels(&mut self.session)
    }

    fn read_full_snapshot(&mut self) -> FullSnapshotRead {
        read_full(&mut self.session)
    }

    fn read_verified_export(
        &mut self,
        mode: &str,
        simulated: bool,
        source: &str,
        firmware: Option<&str>,
        snapshot_generation: u64,
        started_unix_ms: u64,
    ) -> Value {
        export_from_session(
            &mut self.session,
            mode,
            simulated,
            source,
            firmware,
            snapshot_generation,
            started_unix_ms,
        )
    }

    fn close(&mut self) {
        let _ = self.session.close();
    }
}

impl<T: Transport + Send + 'static> SessionHolder for RealHolder<T> {
    fn read_snapshot(&mut self) -> Result<Vec<ChannelSnapshot>, String> {
        read_channels(&mut self.session)
    }

    fn read_full_snapshot(&mut self) -> FullSnapshotRead {
        read_full(&mut self.session)
    }

    fn read_verified_export(
        &mut self,
        mode: &str,
        simulated: bool,
        source: &str,
        firmware: Option<&str>,
        snapshot_generation: u64,
        started_unix_ms: u64,
    ) -> Value {
        export_from_session(
            &mut self.session,
            mode,
            simulated,
            source,
            firmware,
            snapshot_generation,
            started_unix_ms,
        )
    }

    fn close(&mut self) {
        let _ = self.session.close();
    }
}

impl Default for BridgeState {
    fn default() -> Self {
        Self::new()
    }
}

impl BridgeState {
    /// Fresh disconnected bridge state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mode: BridgeMode::None,
            connection: ConnectionStateLabel::Disconnected,
            firmware: None,
            vid_pid: None,
            serial: None,
            transport_label: None,
            source_label: None,
            fixture_info: Vec::new(),
            error: None,
            events: Vec::new(),
            channels: Vec::new(),
            session: None,
            q1: q1::Q1State::new(),
            snapshot_generation: 0,
        }
    }

    pub(crate) fn record(&mut self, event: BridgeEvent) {
        self.events.push(event);
        if self.events.len() > 256 {
            let excess = self.events.len() - 256;
            self.events.drain(..excess);
        }
    }

    /// Drop the current session and ALL channel/fixture data (stale-data
    /// clearing rule for connect/disconnect/switch/error paths).
    fn clear_session_data(&mut self) {
        self.q1.clear_session();
        if let Some(mut holder) = self.session.take() {
            holder.close();
        }
        self.channels.clear();
        self.fixture_info.clear();
        self.firmware = None;
        self.vid_pid = None;
        self.serial = None;
        self.transport_label = None;
        self.source_label = None;
        self.error = None;
    }

    fn fail(&mut self, state: ConnectionStateLabel, message: impl Into<String>) -> Value {
        let message = message.into();
        let _ = self.next_generation();
        self.clear_session_data();
        self.connection = state;
        self.error = Some(message.clone());
        self.record(BridgeEvent::error(message));
        self.snapshot_json()
    }

    /// Connect explicitly to the embedded-fixture simulator (read-only).
    ///
    /// Returns the post-connect snapshot JSON. Any previous session/data is
    /// discarded first.
    pub fn connect_simulator(&mut self) -> Value {
        simulator_connect_with(self, SimulatorTransport::new)
    }

    /// Disconnect: close any session and clear all snapshot data.
    pub fn disconnect(&mut self) -> Value {
        let _ = self.next_generation();
        self.clear_session_data();
        self.mode = BridgeMode::None;
        self.connection = ConnectionStateLabel::Disconnected;
        self.record(BridgeEvent::info("disconnected; snapshot data cleared"));
        self.snapshot_json()
    }

    /// Current snapshot JSON (safe to call in any state; never panics).
    pub fn snapshot_json(&mut self) -> Value {
        self.snapshot_json_inner()
    }

    fn next_generation(&mut self) -> u64 {
        self.snapshot_generation = self.snapshot_generation.wrapping_add(1).max(1);
        self.snapshot_generation
    }

    /// Read-only H1 export of the verified 15-block set from the current
    /// coherent session (see `export01`). When disconnected, returns an
    /// explicit `invalid` document with all blocks `not_attempted` — no
    /// data is synthesised and no stale pre-disconnect bytes are served.
    pub fn export_h1_json(&mut self) -> Value {
        let generation = self.next_generation();
        let started = now_unix_ms();
        let mode = self.mode.as_str();
        if self.session.is_none() || self.connection != ConnectionStateLabel::Ready {
            let blocks: Vec<Value> = export01::verified_export_blocks()
                .iter()
                .map(|spec| {
                    json!({
                        "bank_group": format!("{:02x}", spec.group.wire_byte()),
                        "bank": spec.group.wire_byte(),
                        "index": spec.index,
                        "block": spec.index,
                        "expected_size": spec.size,
                        "live_ram_address": spec.live_ram_address,
                        "channel": if spec.group == BankGroup::Bank4 {
                            ChannelId::new(spec.index + 1).ok().map(|c| c.label().to_owned())
                        } else { None },
                        "actual_size": 0,
                        "sha256": null,
                        "hex": null,
                        "status": "not_attempted",
                        "reason": "no ready session (connect first); nothing read, nothing synthesised",
                    })
                })
                .collect();
            self.record(BridgeEvent::warn(
                "H1 export requested with no ready session: invalid document, no data read",
            ));
            return export01::export_document(
                mode,
                self.mode == BridgeMode::Simulator,
                self.source_label.as_deref().unwrap_or_default(),
                self.firmware.as_deref(),
                generation,
                started,
                now_unix_ms(),
                blocks,
                Vec::new(),
                false,
                json!({"status": "not_attempted"}),
                "",
            );
        }
        let simulated = self.mode == BridgeMode::Simulator;
        let source = self.source_label.clone().unwrap_or_default();
        let firmware = self.firmware.clone();
        let holder = self.session.as_mut().expect("checked above");
        let document = holder.read_verified_export(
            mode,
            simulated,
            &source,
            firmware.as_deref(),
            generation,
            started,
        );
        let status = document["status"].as_str().unwrap_or("invalid").to_owned();
        let ok_count = document["blocks_ok"].as_u64().unwrap_or(0);
        self.record(BridgeEvent::info(format!(
            "H1 export ({status}): {ok_count}/15 blocks read (read-only)"
        )));
        document
    }

    fn snapshot_json_inner(&mut self) -> Value {
        // Refresh channels from the live session when connected so a
        // snapshot always reflects current read-only reads. Failure clears
        // data and reports `error` rather than serving stale channels.
        if self.session.is_some() && self.connection == ConnectionStateLabel::Ready {
            let holder = self.session.as_mut().expect("checked above");
            match holder.read_snapshot() {
                Ok(channels) => {
                    self.channels = channels;
                    // Q1-02: keep the immutable snapshot model coherent with
                    // the Q0 snapshot the UI is displaying (generation-guarded
                    // in `q1`). No-op unless a full snapshot is active.
                    let generation = self.snapshot_generation;
                    let mode = self.mode.as_str().to_owned();
                    let raws: Vec<[u8; 296]> = self.channels.iter().map(|c| c.raw_block).collect();
                    self.q1.sync_from_channels(
                        generation,
                        &mode,
                        &raws,
                        self.q1.preset_dir.clone(),
                    );
                }
                Err(message) => {
                    return self.fail(ConnectionStateLabel::Error, message);
                }
            }
        }
        let simulated = self.mode == BridgeMode::Simulator;
        let channels_json: Vec<Value> =
            if self.session.is_some() && self.connection == ConnectionStateLabel::Ready {
                self.channels.iter().map(|c| c.json.clone()).collect()
            } else {
                (1..=10_u8)
                    .filter_map(|n| ChannelId::new(n).ok())
                    .map(|channel| unknown_channel_json(channel, "no_session"))
                    .collect()
            };
        json!({
            "schema_version": SCHEMA_VERSION,
            "snapshot_generation": self.snapshot_generation,
            "mode": self.mode.as_str(),
            "simulated": simulated,
            "source": self.source_label.clone().unwrap_or_default(),
            "fixture_source": if simulated { Some(FIXTURE_SOURCE_LABEL) } else { None },
            "fixtures": self.fixture_info.clone(),
            "connection": {
                "state": self.connection.as_str(),
                "error": self.error.clone(),
                "vid_pid": self.vid_pid.clone(),
                "serial": self.serial.clone(),
                "transport": self.transport_label.clone(),
                "firmware": self.firmware.clone(),
                "read_only": true,
            },
            "vid_pid": self.vid_pid.clone(),
            "serial": self.serial.clone(),
            "transport": self.transport_label.clone(),
            "firmware": self.firmware.clone(),
            "read_only": true,
            "write_policy": "read_only",
            "evidence": {
                "ack_verified": false,
                "ram_readback_verified": self.connection == ConnectionStateLabel::Ready,
                "dsp_effect_verified": false,
                "persisted_verified": false,
            },
            "limitations": limitations(),
            "warnings": warnings_for(self.mode, self.connection),
            "events": self.events.iter().map(BridgeEvent::to_json).collect::<Vec<_>>(),
            "log_text": self.log_text(),
            "channels": channels_json,
        })
    }

    pub(crate) fn log_text(&self) -> String {
        self.events
            .iter()
            .map(BridgeEvent::log_line)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn limitations() -> Vec<&'static str> {
    vec![
        "read-only bridge: no A1/write frames are ever sent; ACK, RAM readback, measured audio effect and EEPROM persistence are distinct states and only RAM readback of a successful read is claimed",
        "real hidraw path is unverified until hardware gate H1 (report-ID byte, interface number, OS permissions)",
        "limiter and unknown records (r34..r36) are never exposed as writable controls",
    ]
}

fn warnings_for(mode: BridgeMode, state: ConnectionStateLabel) -> Vec<&'static str> {
    let mut warnings = Vec::new();
    if mode == BridgeMode::Simulator {
        warnings.push(
            "SIMULATOR: values come from tracked export-01 fixture bytes, not from a connected device; do not treat as measured readings",
        );
    }
    if mode == BridgeMode::Real {
        warnings.push(
            "REAL device over Linux hidraw: report convention unverified until hardware gate H1",
        );
    }
    if state == ConnectionStateLabel::ConnectedUnverified {
        warnings.push("connected but firmware not yet verified");
    }
    warnings
}

fn owner_note(channel: ChannelId) -> Option<&'static str> {
    match channel.number() {
        9 => Some("Sub (owner-observed label; not manufacturer-confirmed)"),
        10 => Some("Center (owner-observed label; not manufacturer-confirmed)"),
        _ => None,
    }
}

fn unknown_fields() -> Value {
    json!({
        "status": "unknown",
        "value": null,
    })
}

fn unknown_channel_json(channel: ChannelId, reason: &str) -> Value {
    json!({
        "key": channel.label(),
        "label": channel.label(),
        "channel_number": channel.number(),
        "block_index": channel.block_index(),
        "owner_note": owner_note(channel),
        "data_status": "unknown",
        "data_status_reason": reason,
        "block_sha256": null,
        "gain_db": null,
        "gain": unknown_fields(),
        "mute": unknown_fields(),
        "enabled": null,
        "polarity": unknown_fields(),
        "inverted": null,
        "delay": unknown_fields(),
        "delay_ms": null,
        "delay_us": null,
        "hpf": unknown_fields(),
        "lpf": unknown_fields(),
        "hpf_freq_hz": null,
        "lpf_freq_hz": null,
        "crossover": unknown_fields(),
        "peq": [],
        "peq_status": "unknown",
        "response": {
            "model_status": "unavailable",
            "measured": false,
            "channel": channel.label(),
            "block_index": channel.block_index(),
            "error": format!("no channel data ({reason})"),
            "traces": { "peq_db": [], "hpf_db": [], "lpf_db": [], "combined_db": [] },
            "frequencies_hz": [],
        },
        "output": unknown_fields(),
        "unknown_records_status": "unknown",
    })
}

fn evidence_label(evidence: &zac009_core::evidence::FieldEvidence) -> String {
    evidence.class.as_str().to_owned()
}

fn peq_band_json(band: &zac009_core::fields::peq::PeqBand) -> Value {
    let octaves = band.bandwidth.octaves;
    let q = if octaves > 0.0 && octaves <= 64.0 {
        let p = 2.0_f64.powf(octaves);
        let value = p.sqrt() / (p - 1.0);
        if value.is_finite() { Some(value) } else { None }
    } else {
        None
    };
    json!({
        "index": band.index,
        "freq_hz": band.freq.hz,
        "freq_raw": band.freq.raw,
        "freq_status": evidence_label(band.freq.evidence),
        "freq_runtime_verified_value": band.freq.runtime_verified_value,
        "gain_db": band.gain.db,
        "gain_raw": band.gain.raw,
        "gain_status": evidence_label(band.gain.evidence),
        "gain_runtime_verified_value": band.gain.runtime_verified_value,
        "bandwidth_octaves": octaves,
        "bandwidth_raw": band.bandwidth.raw,
        "bandwidth_encoding_status": band.bandwidth.encoding_status,
        "bandwidth_status": evidence_label(band.bandwidth.evidence),
        "q": q,
        "evidence": evidence_label(band.freq.evidence),
        "status": "decoded",
    })
}

fn decode_channel(channel: ChannelId, block: &[u8]) -> ChannelSnapshot {
    let sha = zac009_simulator::sha256_hex(block);
    let output = decode_output(block);
    let crossover = decode_r32(block);
    let peq = decode_peq_block(block, Some(channel.block_index()));

    let (gain_db, gain_status, gain_raw, panel_level, gain_in_verified) = match &output {
        Ok(state) => (
            Some(state.gain.gain_db),
            "decoded",
            Some(state.gain.raw),
            Some(state.gain.panel_level),
            state.gain.in_verified_window,
        ),
        Err(_) => (None, "unknown", None, None, false),
    };
    let (enabled, mute_status, polarity_label, inverted, polarity_status) = match &output {
        Ok(state) => (
            state.enable.enabled,
            if state.enable.enabled.is_some() {
                "decoded"
            } else {
                "unknown"
            },
            "decoded",
            state.polarity.inverted,
            if state.polarity.inverted.is_some() {
                "decoded"
            } else {
                "unknown"
            },
        ),
        Err(_) => (None, "unknown", "unknown", None, "unknown"),
    };
    let _ = polarity_label;
    let muted = enabled.map(|e| !e);
    let (delay_ms_inferred, delay_us_inferred, delay_raw, delay_status, delay_dcp680_ms) =
        match &output {
            Ok(state) => (
                Some(state.time.inferred_delay_ms),
                Some(state.time.inferred_delay_us),
                Some(state.time.raw),
                "decoded",
                Some(state.time.dcp680_hypothesis_ms),
            ),
            Err(_) => (None, None, None, "unknown", None),
        };
    let (hpf_hz, hpf_status, lpf_hz, lpf_status, hpf_evidence, lpf_evidence) = match &crossover {
        Ok(state) => (
            Some(state.hpf_freq.hz),
            "decoded",
            Some(state.lpf_freq.hz),
            "decoded",
            evidence_label(state.hpf_freq.evidence),
            evidence_label(state.lpf_freq.evidence),
        ),
        Err(_) => (
            None,
            "unknown",
            None,
            "unknown",
            "UNKNOWN".to_owned(),
            "UNKNOWN".to_owned(),
        ),
    };

    let peq_bands: Vec<Value> = match &peq {
        Ok(decoded) => decoded.bands.iter().map(peq_band_json).collect(),
        Err(_) => Vec::new(),
    };
    let peq_status = if peq.is_ok() { "decoded" } else { "unknown" };

    let json_value = json!({
        "key": channel.label(),
        "label": channel.label(),
        "channel_number": channel.number(),
        "block_index": channel.block_index(),
        "owner_note": owner_note(channel),
        "data_status": "decoded",
        "block_sha256": sha,
        "gain_db": gain_db,
        "gain": {
            "status": gain_status,
            "value_db": gain_db,
            "raw": gain_raw,
            "panel_level": panel_level,
            "in_verified_window": gain_in_verified,
            "evidence": output.as_ref().map_or_else(|_| "UNKNOWN".to_owned(), |s| evidence_label(s.gain.evidence)),
        },
        "mute": {
            "status": mute_status,
            "muted": muted,
            "enabled": enabled,
            "evidence": output.as_ref().map_or_else(|_| "UNKNOWN".to_owned(), |s| evidence_label(s.enable.evidence)),
        },
        "enabled": enabled,
        "muted": muted,
        "polarity": {
            "status": polarity_status,
            "inverted": inverted,
            "label": output.as_ref().map_or("UNKNOWN", |s| s.polarity.label),
            "evidence": output.as_ref().map_or_else(|_| "UNKNOWN".to_owned(), |s| evidence_label(s.polarity.evidence)),
        },
        "inverted": inverted,
        "delay": {
            "status": delay_status,
            "raw": delay_raw,
            "inferred_delay_ms": delay_ms_inferred,
            "inferred_delay_us": delay_us_inferred,
            "dcp680_hypothesis_ms": delay_dcp680_ms,
            "evidence": output.as_ref().map_or_else(|_| "UNKNOWN".to_owned(), |s| evidence_label(s.time.functional_evidence)),
            "encoding_evidence": output.as_ref().map_or_else(|_| "UNKNOWN".to_owned(), |s| evidence_label(s.time.encoding_evidence)),
        },
        "delay_ms": delay_ms_inferred,
        "delay_us": delay_us_inferred,
        "hpf": {
            "status": hpf_status,
            "freq_hz": hpf_hz,
            "evidence": hpf_evidence.clone(),
            "type_code_status": "unsupported",
            "slope_code_status": "unsupported",
        },
        "lpf": {
            "status": lpf_status,
            "freq_hz": lpf_hz,
            "evidence": lpf_evidence.clone(),
            "type_code_status": "unsupported",
            "slope_code_status": "unsupported",
        },
        "hpf_freq_hz": hpf_hz,
        "lpf_freq_hz": lpf_hz,
        "crossover": {
            "status": if crossover.is_ok() { "decoded" } else { "unknown" },
            "hpf_freq_hz": hpf_hz,
            "lpf_freq_hz": lpf_hz,
            "hpf_evidence": hpf_evidence,
            "lpf_evidence": lpf_evidence,
            "filter_toggles_supported": false,
            "note": "type/slope codes are DCP680 candidates only; ZAC semantics UNKNOWN and not exposed as controls",
        },
        "peq": peq_bands,
        "peq_status": peq_status,
        "response": response::response_json_for_block(channel, block),
        "output": {
            "status": if output.is_ok() { "decoded" } else { "unknown" },
            "record": 31,
            "unknown_bytes_status": "unknown",
            "note": "r31 bytes 6..7 are UNKNOWN and never exposed as EQ/limiter controls",
        },
        "unknown_records_status": "unsupported",
        "unknown_records_note": "r34..r36 (including limiter-coupled records) are preserved raw only; never writable controls",
    });

    ChannelSnapshot {
        channel,
        block_sha256: sha,
        raw_block: block.try_into().unwrap_or([0_u8; 296]),
        json: json_value,
    }
}

fn fixture_json(metadata: &zac009_simulator::FixtureMetadata) -> Value {
    json!({
        "kind": format!("{:?}", metadata.kind),
        "relative_path": metadata.path.as_ref().map_or_else(|| metadata.kind.relative_path().to_owned(), |p| p.to_string_lossy().into_owned()),
        "size": metadata.size,
        "sha256": metadata.sha256,
        "expected_sha256": metadata.expected_sha256,
        "evidence_class": metadata.evidence_class,
        "mode": metadata.mode,
        "firmware_version": metadata.firmware_version,
        "limitations": metadata.limitations,
    })
}

fn vid_pid_string(vendor: u16, product: u16) -> String {
    format!("{vendor:04x}:{product:04x}")
}

fn session_error_label(error: &zac009_core::SessionError) -> String {
    use zac009_core::SessionError;
    match error {
        SessionError::UnsupportedVersion { .. } => "unsupported_firmware".to_owned(),
        SessionError::Disconnected => "disconnected".to_owned(),
        SessionError::Transport(transport) => transport.to_string(),
        other => other.to_string(),
    }
}

fn hid_error_label(error: &HidError) -> (ConnectionStateLabel, String) {
    match error {
        HidError::AccessDenied { path } => (
            ConnectionStateLabel::AccessDenied,
            format!("access denied opening {}", bare_node(path)),
        ),
        HidError::NoMatchingDevice => (
            ConnectionStateLabel::NoDevice,
            "no matching ZAC-009 USB HID device found (VID 0483:5750, interface 0)".to_owned(),
        ),
        HidError::MultipleMatchingDevices { count } => (
            ConnectionStateLabel::Error,
            format!(
                "{count} matching ZAC-009 devices found; select one explicitly by path or serial (no automatic choice)"
            ),
        ),
        HidError::Unsupported(message) => (
            ConnectionStateLabel::Error,
            format!("unsupported native backend/platform: {message}"),
        ),
        other => (ConnectionStateLabel::Error, other.to_string()),
    }
}

fn bare_node(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

// ---------------------------------------------------------------------------
// Real (Linux hidraw) connect. Kept separate so non-Linux builds stay honest.
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
fn real_connect(state: &mut BridgeState) -> Value {
    use zac009_usb::{enumerate_matching, select_unique_device};

    state.clear_session_data();
    state.mode = BridgeMode::Real;
    state.connection = ConnectionStateLabel::Disconnected;
    state.transport_label = Some(REAL_TRANSPORT_LABEL.to_owned());
    state.source_label = Some("linux hidraw (real device, unverified until H1)".to_owned());

    let config = ExpectedUsbConfig::default();
    let mut backend = LinuxHidrawBackend::new();
    let matched = match enumerate_matching(&mut backend, &config) {
        Ok(devices) => devices,
        Err(error) => {
            let (label, message) = hid_error_label(&error);
            state.record(BridgeEvent::error(format!("enumeration failed: {message}")));
            return state.fail(label, message);
        }
    };
    let info = match select_unique_device(matched) {
        Ok(info) => info,
        Err(error) => {
            let (label, message) = hid_error_label(&error);
            state.record(BridgeEvent::error(format!(
                "device selection failed: {message}"
            )));
            return state.fail(label, message);
        }
    };
    let node = bare_node(&info.path);
    state.vid_pid = Some(vid_pid_string(info.vendor_id, info.product_id));
    state.serial = info.serial_number.clone();
    state.record(BridgeEvent::info(format!(
        "USB HID device discovered: {} interface {} node {}",
        state.vid_pid.as_deref().unwrap_or_default(),
        info.interface_number,
        node
    )));
    state.connection = ConnectionStateLabel::UsbDetected;

    let transport = match HidTransport::open(backend, info.clone(), config) {
        Ok(transport) => transport,
        Err(error) => {
            let (label, message) = hid_error_label(&error);
            state.record(BridgeEvent::error(format!("open failed: {message}")));
            return state.fail(label, message);
        }
    };
    state.connection = ConnectionStateLabel::ConnectedUnverified;
    state.record(BridgeEvent::info(format!(
        "hidraw node {node} opened; verifying firmware (read-only)"
    )));

    let session_config = SessionConfig::default()
        .with_write_policy(WritePolicy::ReadOnly)
        .read_only();
    let mut session = match Session::open(transport, session_config) {
        Ok(session) => session,
        Err(error) => {
            let label = session_error_label(&error);
            let message = if label == "unsupported_firmware" {
                format!("unsupported firmware: expected {EXPECTED_FIRMWARE}")
            } else {
                format!("firmware verification failed: {error}")
            };
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    };
    let version = session
        .read_version()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let verified = session.is_verified()
        && version.as_ref().map(String::as_str).ok() == Some(EXPECTED_FIRMWARE);
    if !verified {
        let _ = session.close();
        let message = format!(
            "unsupported firmware: expected {EXPECTED_FIRMWARE}, got {}",
            version.as_deref().unwrap_or("<unreadable>")
        );
        state.record(BridgeEvent::error(message.clone()));
        return state.fail(ConnectionStateLabel::Error, message);
    }
    state.firmware = Some(EXPECTED_FIRMWARE.to_owned());
    state.connection = ConnectionStateLabel::Ready;
    let _ = state.next_generation();
    state.record(BridgeEvent::info(format!(
        "connected (real, read-only); firmware {EXPECTED_FIRMWARE} verified by A2 read"
    )));
    state.session = Some(Box::new(RealHolder { session }));
    state.snapshot_json_inner()
}

#[cfg(not(target_os = "linux"))]
fn real_connect(state: &mut BridgeState) -> Value {
    state.clear_session_data();
    state.mode = BridgeMode::Real;
    state.record(BridgeEvent::error(
        "real mode requires Linux hidraw; this platform has no native backend",
    ));
    state.fail(
        ConnectionStateLabel::Error,
        "unsupported platform: real mode requires the Linux hidraw backend",
    )
}

// ---------------------------------------------------------------------------
// Simulator connect (production path over SimulatorTransport).
// ---------------------------------------------------------------------------

fn build_simulator_device() -> Result<(SimulatorDevice, Vec<FixtureData>), String> {
    let fixtures = vec![
        FixtureKind::Export01Bank04
            .from_bytes(EMBEDDED_EXPORT01_BANK04)
            .map_err(|e| format!("embedded export-01 Bank04 fixture invalid: {e}"))?,
        FixtureKind::Export01Bank03
            .from_bytes(EMBEDDED_EXPORT01_BANK03)
            .map_err(|e| format!("embedded export-01 Bank03 fixture invalid: {e}"))?,
    ];
    let (device, _) = SimulatorDevice::from_fixtures(&fixtures)
        .map_err(|e| format!("embedded fixture bundle invalid: {e}"))?;
    Ok((device, fixtures))
}

fn simulator_connect_with<T: Transport + Send + 'static>(
    state: &mut BridgeState,
    make_transport: impl FnOnce(SimulatorDevice) -> T,
) -> Value {
    state.clear_session_data();
    state.mode = BridgeMode::Simulator;
    state.connection = ConnectionStateLabel::Disconnected;
    state.transport_label = Some(SIMULATOR_TRANSPORT_LABEL.to_owned());
    state.source_label = Some(FIXTURE_SOURCE_LABEL.to_owned());
    state.vid_pid = Some(vid_pid_string(
        zac009_simulator::SIMULATOR_VENDOR_ID,
        zac009_simulator::SIMULATOR_PRODUCT_ID,
    ));
    state.serial = Some(zac009_simulator::SIMULATOR_SERIAL.to_owned());

    let (device, fixtures) = match build_simulator_device() {
        Ok(pair) => pair,
        Err(message) => {
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    };
    state.fixture_info = fixtures
        .iter()
        .map(|f| fixture_json(f.metadata()))
        .collect();

    let transport = make_transport(device);
    let session_config = SessionConfig::default()
        .with_write_policy(WritePolicy::ReadOnly)
        .read_only();
    let mut session = match Session::open(transport, session_config) {
        Ok(session) => session,
        Err(error) => {
            let message = format!("simulator session open failed: {error}");
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    };
    // Session::open already verified the exact version string; re-reading via
    // the public read API keeps the bridge honest about what it queried.
    match session.read_version() {
        Ok(bytes) => {
            let version = String::from_utf8_lossy(&bytes).into_owned();
            if version != EXPECTED_FIRMWARE {
                let _ = session.close();
                let message =
                    format!("unsupported firmware: expected {EXPECTED_FIRMWARE}, got {version}");
                state.record(BridgeEvent::error(message.clone()));
                return state.fail(ConnectionStateLabel::Error, message);
            }
        }
        Err(error) => {
            let message = format!("firmware verification failed: {error}");
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    }
    state.firmware = Some(EXPECTED_FIRMWARE.to_owned());
    state.connection = ConnectionStateLabel::Ready;
    let _ = state.next_generation();
    state.record(BridgeEvent::info(
        "connected (simulator, read-only) over embedded export-01 fixtures; values are fixture data, not measured readings",
    ));
    state.session = Some(Box::new(SimulatorHolder { session }));
    state.snapshot_json_inner()
}

// ---------------------------------------------------------------------------
// Public Rust API (used by tests and future Qt binding code).
// ---------------------------------------------------------------------------

impl BridgeState {
    /// Connect the real Linux hidraw device (read-only, firmware-gated).
    pub fn connect_real(&mut self) -> Value {
        real_connect(self)
    }

    /// List enumerated real devices without opening anything (Linux only;
    /// other platforms report an explicit unsupported error value).
    pub fn list_devices_json(&mut self) -> Value {
        #[cfg(target_os = "linux")]
        {
            match zac009_usb::enumerate_matching(
                &mut LinuxHidrawBackend::new(),
                &ExpectedUsbConfig::default(),
            ) {
                Ok(devices) => {
                    let items: Vec<Value> = devices
                        .iter()
                        .map(|d| {
                            json!({
                                "vid_pid": vid_pid_string(d.vendor_id, d.product_id),
                                "vendor_id": d.vendor_id,
                                "product_id": d.product_id,
                                "interface": d.interface_number,
                                "node": bare_node(&d.path),
                                "report_size": d.report_size,
                                "serial": d.serial_number,
                                "match": true,
                            })
                        })
                        .collect();
                    if items.is_empty() {
                        self.record(BridgeEvent::warn(
                            "USB discovery: no matching ZAC-009 hidraw device found",
                        ));
                    } else {
                        self.record(BridgeEvent::info(format!(
                            "USB discovery: {} matching hidraw device(s) enumerated (not opened)",
                            items.len()
                        )));
                    }
                    json!({
                        "ok": true,
                        "mode": "real",
                        "devices": items,
                        "error": null,
                        "note": "enumeration is read-only sysfs/uevent inspection; nothing was opened",
                    })
                }
                Err(error) => {
                    let (label, message) = hid_error_label(&error);
                    self.record(BridgeEvent::error(format!("enumeration failed: {message}")));
                    self.connection = label;
                    self.error = Some(message.clone());
                    json!({
                        "ok": false,
                        "mode": "real",
                        "devices": [],
                        "error": {"code": label.as_str(), "message": message},
                    })
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.record(BridgeEvent::error(
                "device listing requires Linux hidraw; unsupported on this platform",
            ));
            json!({
                "ok": false,
                "mode": "real",
                "devices": [],
                "error": {"code": "unsupported", "message": "real device listing requires Linux hidraw"},
            })
        }
    }

    /// Diagnostics JSON: sanitized events, copyable log text, connection facts.
    pub fn diagnostics_json(&mut self) -> Value {
        let snapshot = self.snapshot_json_inner();
        json!({
            "schema_version": SCHEMA_VERSION,
            "mode": self.mode.as_str(),
            "simulated": self.mode == BridgeMode::Simulator,
            "connection_state": self.connection.as_str(),
            "vid_pid": self.vid_pid.clone(),
            "serial": self.serial.clone(),
            "transport": self.transport_label.clone(),
            "firmware": self.firmware.clone(),
            "read_only": true,
            "error": self.error.clone(),
            "events": self.events.iter().map(BridgeEvent::to_json).collect::<Vec<_>>(),
            "log_text": self.log_text(),
            "snapshot": snapshot,
        })
    }
}

// ---------------------------------------------------------------------------
// Global state + C ABI.
// ---------------------------------------------------------------------------

static BRIDGE: Mutex<Option<BridgeState>> = Mutex::new(None);

pub(crate) fn with_state<R>(f: impl FnOnce(&mut BridgeState) -> R) -> R {
    let mut guard = BRIDGE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let state = guard.get_or_insert_with(BridgeState::new);
    f(state)
}

fn to_cstring(json_text: &str) -> *mut c_char {
    match CString::new(json_text) {
        Ok(text) => text.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

pub(crate) fn run_guarded(f: impl FnOnce() -> String) -> *mut c_char {
    match std::panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(text) => to_cstring(&text),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Initialize the bridge (optional; state is created lazily).
///
/// # Safety
///
/// No pointers are taken; safe to call from C at any time. Returns `1` on
/// success (always, unless the process is already panicking).
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_init() -> i32 {
    let _ = std::panic::catch_unwind(|| {
        with_state(|_| {});
    });
    1
}

/// Free a string returned by any `zac_q0_*` function. `NULL` is a no-op.
///
/// # Safety
///
/// `ptr` must be `NULL` or a pointer previously returned by a `zac_q0_*`
/// function in this process and not yet freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zac_q0_free(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: caller guarantees ptr came from CString::into_raw above.
    unsafe {
        drop(CString::from_raw(ptr));
    }
}

pub(crate) fn c_str_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: caller guarantees a NUL-terminated UTF-8 C string.
    let text = unsafe { CStr::from_ptr(ptr) }.to_str().ok()?;
    Some(text.to_owned())
}

/// List enumerated real Linux hidraw devices (read-only; nothing opened).
///
/// # Safety
///
/// No pointers are taken; returns a heap JSON string or `NULL` on failure.
/// Free with [`zac_q0_free`].
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_list_devices() -> *mut c_char {
    run_guarded(|| {
        let value = with_state(|state| state.list_devices_json());
        value.to_string()
    })
}

/// Connect from a JSON request object:
/// `{"mode":"simulator"}` or `{"mode":"real"}` (real is Linux-only and
/// firmware-gated). Unknown/missing mode yields a structured JSON error
/// snapshot, never a crash. Null/invalid input likewise yields JSON.
///
/// # Safety
///
/// `request_json` must be `NULL` or a NUL-terminated UTF-8 string valid for
/// the call. Returns heap JSON or `NULL` on allocation failure/panic.
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_connect_json(request_json: *const c_char) -> *mut c_char {
    // SAFETY is confined to reading the optional C string argument.
    let request_text = c_str_to_string(request_json);
    run_guarded(move || {
        let value = with_state(|state| {
            let parsed: Option<Value> = request_text
                .as_deref()
                .and_then(|text| serde_json::from_str(text).ok());
            match parsed
                .as_ref()
                .and_then(|v| v.get("mode"))
                .and_then(Value::as_str)
            {
                Some("simulator") => state.connect_simulator(),
                Some("real") => state.connect_real(),
                _ => {
                    state.record(BridgeEvent::error(
                        "connect rejected: mode must be \"simulator\" or \"real\"",
                    ));
                    state.fail(
                        ConnectionStateLabel::Error,
                        "invalid connect request: expected {\"mode\":\"simulator\"} or {\"mode\":\"real\"}",
                    )
                }
            }
        });
        value.to_string()
    })
}

/// Disconnect and clear all snapshot data.
///
/// # Safety
///
/// No pointers are taken; returns heap JSON or `NULL` on failure.
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_disconnect() -> *mut c_char {
    run_guarded(|| with_state(|state| state.disconnect().to_string()))
}

/// Current snapshot JSON (channels decoded only while connected+ready;
/// otherwise explicit unknown channels, never dummy zeros).
///
/// # Safety
///
/// No pointers are taken; returns heap JSON or `NULL` on failure.
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_snapshot() -> *mut c_char {
    run_guarded(|| with_state(|state| state.snapshot_json().to_string()))
}

/// Q1-01 nominal response JSON for the currently selected channel of the
/// live snapshot: `{schema_version, snapshot_generation, channel, block_index,
/// response:{...traces...}}`. Traces come from `zac009-analysis::response`
/// over that channel's decoded block only. Returns explicit-unavailable
/// JSON when disconnected or the channel index is out of range (0..=9
/// expected) — never a neighbouring channel's curve.
///
/// # Safety
///
/// `channel_index` is a plain integer (no pointer); returns heap JSON or
/// `NULL` on allocation failure/panic. Free with [`zac_q0_free`].
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_channel_response_json(channel_index: i32) -> *mut c_char {
    run_guarded(move || {
        let value = with_state(|state| {
            let generation = state.snapshot_generation;
            if state.session.is_none() || state.connection != ConnectionStateLabel::Ready {
                return json!({
                    "schema_version": SCHEMA_VERSION,
                    "snapshot_generation": generation,
                    "channel": null,
                    "block_index": channel_index,
                    "response": {
                        "model_status": "unavailable",
                        "measured": false,
                        "error": "no ready session (connect first)",
                        "traces": { "peq_db": [], "hpf_db": [], "lpf_db": [], "combined_db": [] },
                        "frequencies_hz": [],
                    },
                });
            }
            // Refresh once so the response always matches the live snapshot
            // generation the UI is displaying (Q1-01 coherence).
            let snapshot = state.snapshot_json_inner();
            let index = usize::try_from(channel_index).unwrap_or(usize::MAX);
            let channel_json = snapshot["channels"]
                .as_array()
                .and_then(|channels| channels.get(index));
            match channel_json {
                Some(channel) => json!({
                    "schema_version": SCHEMA_VERSION,
                    "snapshot_generation": snapshot["snapshot_generation"],
                    "channel": channel["key"],
                    "block_index": channel["block_index"],
                    "response": channel["response"],
                }),
                None => json!({
                    "schema_version": SCHEMA_VERSION,
                    "snapshot_generation": snapshot["snapshot_generation"],
                    "channel": null,
                    "block_index": channel_index,
                    "response": {
                        "model_status": "unavailable",
                        "measured": false,
                        "error": format!("channel index {channel_index} out of range 0..=9"),
                        "traces": { "peq_db": [], "hpf_db": [], "lpf_db": [], "combined_db": [] },
                        "frequencies_hz": [],
                    },
                }),
            }
        });
        value.to_string()
    })
}

/// Q1-01 read-only H1 export JSON: the verified 15-block set from the
/// current coherent session (group 0x03 blocks 0..=4 + group 0x04 blocks
/// 0..=9, slot 0), with raw hex, per-block SHA-256, decoded channels and
/// nominal responses. When disconnected, returns an explicit `invalid`
/// document (all blocks `not_attempted`). Never sends a write frame.
///
/// # Safety
///
/// No pointers are taken; returns heap JSON or `NULL` on failure.
/// Free with [`zac_q0_free`].
#[unsafe(no_mangle)]
pub extern "C" fn zac_q1_export_h1_json() -> *mut c_char {
    run_guarded(|| with_state(|state| state.export_h1_json().to_string()))
}

/// Alias matching the Q1-01 task naming; identical to
/// [`zac_q1_export_h1_json`].
///
/// # Safety
///
/// No pointers are taken; returns heap JSON or `NULL` on failure.
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_export_h1_json() -> *mut c_char {
    zac_q1_export_h1_json()
}

/// Diagnostics JSON with sanitized events and copyable `log_text`.
///
/// # Safety
///
/// No pointers are taken; returns heap JSON or `NULL` on failure.
#[unsafe(no_mangle)]
pub extern "C" fn zac_q0_diagnostics() -> *mut c_char {
    run_guarded(|| with_state(|state| state.diagnostics_json().to_string()))
}

/// Test seam: connect the embedded-fixture simulator over a caller-supplied
/// transport factory (e.g. a recording wrapper) using the same read-only
/// session policy and firmware gate as production.
///
/// The factory receives the validated embedded-fixture device; trace
/// assertions in tests prove the bridge only ever sends A2 query frames.
pub fn connect_simulator_with<T, F>(state: &mut BridgeState, make_transport: F) -> Value
where
    T: Transport + Send + 'static,
    F: FnOnce(SimulatorDevice) -> T,
{
    simulator_connect_with(state, make_transport)
}

/// Test seam: connect a caller-built read-only session directly (mock real
/// transports: unsupported firmware, access-denied identity, etc.).
pub fn connect_session_with<T>(
    state: &mut BridgeState,
    transport: T,
    mode_label: &'static str,
) -> Value
where
    T: Transport + Send + 'static,
{
    state.clear_session_data();
    state.mode = if mode_label == "real" {
        BridgeMode::Real
    } else {
        BridgeMode::Simulator
    };
    state.transport_label = Some(mode_label.to_owned());
    state.source_label = Some("mock transport (test seam)".to_owned());
    let session_config = SessionConfig::default()
        .with_write_policy(WritePolicy::ReadOnly)
        .read_only();
    let mut session = match Session::open(transport, session_config) {
        Ok(session) => session,
        Err(error) => {
            let label = session_error_label(&error);
            let message = if label == "unsupported_firmware" {
                format!("unsupported firmware: expected {EXPECTED_FIRMWARE}")
            } else {
                format!("session open failed [{label}]: {error}")
            };
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    };
    match session.read_version() {
        Ok(bytes) => {
            let version = String::from_utf8_lossy(&bytes).into_owned();
            if version != EXPECTED_FIRMWARE || !session.is_verified() {
                let _ = session.close();
                let message =
                    format!("unsupported firmware: expected {EXPECTED_FIRMWARE}, got {version}");
                state.record(BridgeEvent::error(message.clone()));
                return state.fail(ConnectionStateLabel::Error, message);
            }
        }
        Err(error) => {
            let message = format!("firmware verification failed: {error}");
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    }
    state.firmware = Some(EXPECTED_FIRMWARE.to_owned());
    state.connection = ConnectionStateLabel::Ready;
    let _ = state.next_generation();
    state.record(BridgeEvent::info(
        "connected (mock seam, read-only); firmware verified",
    ));
    state.session = Some(Box::new(SimulatorHolder { session }));
    state.snapshot_json_inner()
}

// ---------------------------------------------------------------------------
// Q1-01 test seam: synthetic distinct-channel simulator session.
// ---------------------------------------------------------------------------

/// Build a deterministic synthetic Bank04 image in which every channel has
/// an intentionally distinct signature (gain, PEQ centre/gain/BW, HPF/LPF
/// cutoffs), derived from the tracked export-01 fixture bytes by patching
/// only known codec words (`zac009-core` patchers). Used by offline tests
/// to prove channel selection really switches the decoded block and the
/// nominal response — expectations are written against the *known patched
/// values*, not against another consumer of the same index.
#[must_use]
pub fn synthetic_distinct_bank04() -> Vec<u8> {
    use zac009_core::fields::crossover::{self as xover, CrossoverField};
    use zac009_core::fields::output::OutputField;
    use zac009_core::fields::output::patch_r31_block;
    use zac009_core::fields::peq::{self as peq, PeqField};

    let mut bank04 = EMBEDDED_EXPORT01_BANK04.to_vec();
    for block in 0..10_usize {
        let offset = block * 296;
        let slice: Vec<u8> = bank04[offset..offset + 296].to_vec();
        let mut patched = slice;
        // Distinct output gain: -12.0 + block * 1.0 dB (raw 480..570 window).
        let gain_db = -12.0 + f64::from(block as u8);
        if let Ok(record) = patch_r31_block(
            &patched,
            OutputField::Level,
            (600.0 + gain_db * 10.0) as i64,
        ) {
            patched.copy_from_slice(&record);
        }
        // Distinct HPF/LPF cutoffs for every channel (incl. H9/H10).
        let hpf = 20 + 15 * block as i64;
        let lpf = 16_000 - 1_500 * block as i64;
        if let Ok(record) = xover::patch_r32_block(&patched, CrossoverField::HpfFreq, hpf) {
            patched.copy_from_slice(&record);
        }
        if let Ok(record) = xover::patch_r32_block(&patched, CrossoverField::LpfFreq, lpf) {
            patched.copy_from_slice(&record);
        }
        // Zero all PEQ gains first, then give each channel one loud band at
        // a distinct centre frequency and a distinct cut band.
        for band in 0..31_u8 {
            let start = usize::from(band) * 8;
            if let Ok(record) = peq::patch_record(&patched[start..start + 8], PeqField::Gain, 600) {
                patched[start..start + 8].copy_from_slice(&record);
            }
        }
        let peak_band = (block * 3) % 31;
        let (peak_freq, peak_gain_raw) = (100_i64 + 250 * block as i64, 660 + 10 * block as i64);
        let start = peak_band * 8;
        if let Ok(record) = peq::patch_record(&patched[start..start + 8], PeqField::Freq, peak_freq)
        {
            patched[start..start + 8].copy_from_slice(&record);
        }
        if let Ok(record) =
            peq::patch_record(&patched[start..start + 8], PeqField::Gain, peak_gain_raw)
        {
            patched[start..start + 8].copy_from_slice(&record);
        }
        // Distinct bandwidth raw (octaves = raw*0.01+0.05): 60..150 step 10.
        let bw_raw = 60 + 10 * block as i64;
        if let Ok(record) = peq::patch_record(&patched[start..start + 8], PeqField::Q, bw_raw) {
            patched[start..start + 8].copy_from_slice(&record);
        }
        let cut_band = (peak_band + 7) % 31;
        let start = cut_band * 8;
        if let Ok(record) = peq::patch_record(&patched[start..start + 8], PeqField::Gain, 540) {
            patched[start..start + 8].copy_from_slice(&record);
        }
        bank04[offset..offset + 296].copy_from_slice(&patched);
    }
    bank04
}

/// Test seam: connect a simulator session built from caller-supplied
/// Bank04/Bank03 bytes (e.g. [`synthetic_distinct_bank04`]) using the same
/// read-only session policy and firmware gate as production.
pub fn connect_simulator_bank_with<T, F>(
    state: &mut BridgeState,
    bank04: &[u8],
    bank03: &[u8],
    make_transport: F,
) -> Value
where
    T: Transport + Send + 'static,
    F: FnOnce(SimulatorDevice) -> T,
{
    state.clear_session_data();
    state.mode = BridgeMode::Simulator;
    state.connection = ConnectionStateLabel::Disconnected;
    state.transport_label = Some(SIMULATOR_TRANSPORT_LABEL.to_owned());
    state.source_label = Some("synthetic distinct-channel fixture (test seam)".to_owned());
    state.vid_pid = Some(vid_pid_string(
        zac009_simulator::SIMULATOR_VENDOR_ID,
        zac009_simulator::SIMULATOR_PRODUCT_ID,
    ));
    state.serial = Some(zac009_simulator::SIMULATOR_SERIAL.to_owned());
    let device =
        match SimulatorDevice::from_parts(bank04, bank03, &zac009_simulator::DEFAULT_GLOBALS) {
            Ok(device) => device,
            Err(error) => {
                let message = format!("synthetic fixture invalid: {error}");
                state.record(BridgeEvent::error(message.clone()));
                return state.fail(ConnectionStateLabel::Error, message);
            }
        };
    let transport = make_transport(device);
    let session_config = SessionConfig::default()
        .with_write_policy(WritePolicy::ReadOnly)
        .read_only();
    let mut session = match Session::open(transport, session_config) {
        Ok(session) => session,
        Err(error) => {
            let message = format!("synthetic simulator session open failed: {error}");
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    };
    match session.read_version() {
        Ok(bytes) if String::from_utf8_lossy(&bytes) == EXPECTED_FIRMWARE => {}
        Ok(bytes) => {
            let version = String::from_utf8_lossy(&bytes).into_owned();
            let _ = session.close();
            let message =
                format!("unsupported firmware: expected {EXPECTED_FIRMWARE}, got {version}");
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
        Err(error) => {
            let message = format!("firmware verification failed: {error}");
            state.record(BridgeEvent::error(message.clone()));
            return state.fail(ConnectionStateLabel::Error, message);
        }
    }
    state.firmware = Some(EXPECTED_FIRMWARE.to_owned());
    state.connection = ConnectionStateLabel::Ready;
    let _ = state.next_generation();
    state.record(BridgeEvent::info(
        "connected (synthetic simulator, read-only); values are test-seam fixture data",
    ));
    state.session = Some(Box::new(SimulatorHolder { session }));
    state.snapshot_json_inner()
}
