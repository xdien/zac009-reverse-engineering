//! Q1-02 shared-service tests (offline; no hardware, no `/dev`).
//!
//! Covers: lifecycle/generation guards, draft isolation/history/revert,
//! every editable-field bound, routing safety, TA manual/acoustic
//! provisional rules, measurement import/validation, Auto EQ demo +
//! prediction labels, preset persistence (temp dir) incl. corrupt/duplicate/
//! atomic/symlink safety, H1 export via the generic command, and the
//! forbidden-write proof: a recording transport asserts ZERO A1/write frames
//! across every Q1 command (simulator + mock-real), including all
//! `apply_to_device`-style attacks.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use zac009_protocol::{Frame, HID_SYNC, QUERY_KIND, WRITE_KIND};
use zac009_qtbridge::q1::{Q1_SCHEMA_VERSION, default_qt_preset_dir};
use zac009_qtbridge::{
    BridgeState, connect_simulator_with, zac_q0_free, zac_q1_command_json, zac_q1_state_json,
};
use zac009_simulator::{SimulatorDevice, SimulatorTransport};
use zac009_transport::{DeviceIdentity, Transport, TransportError};

// ---------------------------------------------------------------------------
// Recording transport (zero-A1 proof)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct RecordingTransport {
    inner: Arc<Mutex<RecordingInner>>,
}
struct RecordingInner {
    transport: SimulatorTransport,
    sent: Vec<[u8; 64]>,
}
impl RecordingTransport {
    fn wrapping(device: SimulatorDevice) -> Self {
        Self {
            inner: Arc::new(Mutex::new(RecordingInner {
                transport: SimulatorTransport::new(device),
                sent: Vec::new(),
            })),
        }
    }
    fn frames(&self) -> Vec<Frame> {
        let sent = self.inner.lock().expect("lock").sent.clone();
        reassemble(&sent)
    }
}
fn reassemble(reports: &[[u8; 64]]) -> Vec<Frame> {
    let mut stream: Vec<u8> = Vec::new();
    for r in reports {
        stream.extend_from_slice(r);
    }
    let mut frames = Vec::new();
    let mut offset = 0_usize;
    while offset + 16 <= stream.len() {
        if stream[offset..offset + 4] != HID_SYNC {
            break;
        }
        let payload_len = u16::from_le_bytes([stream[offset + 12], stream[offset + 13]]) as usize;
        let total = payload_len + 16;
        if offset + total > stream.len() {
            break;
        }
        match Frame::decode(&stream[offset..offset + total]) {
            Ok(f) => frames.push(f),
            Err(_) => break,
        }
        offset += total.div_ceil(64) * 64;
    }
    frames
}
fn assert_zero_a1(frames: &[Frame], context: &str) {
    assert!(
        !frames.is_empty(),
        "{context}: expected at least one A2 frame"
    );
    for f in frames {
        assert_eq!(
            f.kind, QUERY_KIND,
            "{context}: non-A2 frame kind {:#x}",
            f.kind
        );
        assert_ne!(f.kind, WRITE_KIND, "{context}: A1 write frame emitted!");
    }
}
fn sim_identity() -> &'static DeviceIdentity {
    use std::sync::OnceLock;
    static ID: OnceLock<DeviceIdentity> = OnceLock::new();
    ID.get_or_init(|| DeviceIdentity {
        vendor_id: Some(zac009_simulator::SIMULATOR_VENDOR_ID),
        product_id: Some(zac009_simulator::SIMULATOR_PRODUCT_ID),
        serial: Some(zac009_simulator::SIMULATOR_SERIAL.to_owned()),
        firmware: Some(zac009_simulator::SIMULATOR_FIRMWARE.to_owned()),
    })
}
impl Transport for RecordingTransport {
    fn identity(&self) -> &DeviceIdentity {
        sim_identity()
    }
    fn state(&self) -> zac009_transport::ConnectionState {
        self.inner.lock().expect("lock").transport.state()
    }
    fn send(&mut self, message: &[u8], timeout: Duration) -> Result<(), TransportError> {
        {
            let mut inner = self.inner.lock().expect("lock");
            let mut report = [0_u8; 64];
            let n = message.len().min(64);
            report[..n].copy_from_slice(&message[..n]);
            inner.sent.push(report);
        }
        self.inner
            .lock()
            .expect("lock")
            .transport
            .send(message, timeout)
    }
    fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        self.inner.lock().expect("lock").transport.receive(timeout)
    }
    fn close(&mut self) -> Result<(), TransportError> {
        self.inner.lock().expect("lock").transport.close()
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn temp_dir(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("zac-q1-test-{}-{tag}-{}", std::process::id(), {
        static C: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        C.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("temp dir");
    base
}

/// Commands that mutate draft/preset/measurement state and therefore
/// REQUIRE `expected_generation` (Q1-07 High-1).
const MUTATING_COMMANDS: &[&str] = &[
    "set_peq_band",
    "set_output",
    "set_delay_raw",
    "set_crossover_freq",
    "set_routing_lane",
    "copy_channel",
    "revert_draft",
    "reset_draft",
    "undo_draft",
    "redo_draft",
    "measurement_import_csv",
    "measurement_import_wav",
    "measurement_demo",
    "measurement_delete",
    "auto_eq_propose",
    "auto_eq_preview_to_draft",
    "auto_ta_manual",
    "auto_ta_acoustic",
    "auto_ta_preview_to_draft",
    "preset_save",
    "preset_load",
    "preset_delete",
    "preset_rename",
    "preset_import",
];

/// Dispatch a command the way production C++ does (Q1-07): for mutating
/// commands the CURRENT snapshot generation is injected as
/// `expected_generation` unless the caller already supplied one (the
/// lifecycle test exercises stale/missing explicitly). Read commands are
/// passed through untouched.
fn cmd(state: &mut BridgeState, command: &str, mut args: Value) -> Value {
    if MUTATING_COMMANDS.contains(&command) && args.get("expected_generation").is_none() {
        let generation =
            state.q1_command(&json!({"command": "get_state", "args": {}}))["snapshot_generation"]
                .as_u64()
                .unwrap_or(0);
        if let Some(obj) = args.as_object_mut() {
            obj.insert("expected_generation".to_owned(), generation.into());
        }
    }
    state.q1_command(&json!({"command": command, "args": args}))
}

/// Dispatch WITHOUT generation injection (to prove missing/stale refusal).
fn cmd_raw(state: &mut BridgeState, command: &str, args: Value) -> Value {
    state.q1_command(&json!({"command": command, "args": args}))
}

fn connect_snapshot(state: &mut BridgeState) -> (Value, RecordingTransport) {
    #[allow(unused_assignments)]
    let mut slot: Option<RecordingTransport> = None;
    let _ = connect_simulator_with(state, |device| {
        let r = RecordingTransport::wrapping(device);
        slot = Some(r.clone());
        r
    });
    let recorder = slot.expect("factory ran");
    let snap = cmd(state, "take_snapshot", json!({}));
    assert_eq!(snap["ok"], true, "take_snapshot: {snap}");
    (snap, recorder)
}

fn channel_of<'a>(doc: &'a Value, key: &str) -> &'a Value {
    doc["channels"]
        .as_array()
        .expect("channels")
        .iter()
        .find(|c| c["key"] == key)
        .unwrap_or_else(|| panic!("channel {key}"))
}
fn draft_channel_of<'a>(doc: &'a Value, key: &str) -> &'a Value {
    doc["draft"]["channels"]
        .as_array()
        .expect("draft channels")
        .iter()
        .find(|c| c["key"] == key)
        .unwrap_or_else(|| panic!("draft channel {key}"))
}

fn err_code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("<none>")
}

// ---------------------------------------------------------------------------
// Lifecycle + generations + capabilities
// ---------------------------------------------------------------------------

#[test]
fn lifecycle_connect_snapshot_disconnect_and_stale_generation() {
    let mut state = BridgeState::new();
    // Disconnected: edits fail closed.
    let e = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H1", "band": 0, "gain_db": 1.0}),
    );
    assert_eq!(e["ok"], false);
    // Q1-09 R2-1: a never-connected state (generation 0) passes the
    // generation guard, so the refusal now comes from the draft check —
    // fail-closed either way, but with the correct reason.
    assert_eq!(err_code(&e), "E_NO_DRAFT");

    let (snap, recorder) = connect_snapshot(&mut state);
    assert_eq!(snap["snapshot"]["present"], true);
    assert!(snap["snapshot"]["generation"].as_u64().unwrap() >= 1);
    assert_eq!(snap["globals"]["status"], "decoded");
    assert_eq!(snap["capabilities"]["real_apply_blocked"], true);
    assert_eq!(
        snap["capabilities"]["hardware_write"],
        "blocked_E_H2_NOT_REQUESTED"
    );
    assert_eq!(
        snap["capabilities"]["live_measurement_capture"]["status"],
        "NOT_IMPLEMENTED"
    );
    assert_eq!(
        snap["capabilities"]["limiter_controls"]["status"],
        "unsupported_read_only"
    );
    assert_eq!(snap["draft"]["present"], true);
    assert_eq!(snap["draft"]["dirty_count"], 0);
    assert_eq!(snap["channels"].as_array().unwrap().len(), 10);
    assert!(
        channel_of(&snap, "H9")["routing"]["lanes"]
            .as_array()
            .unwrap()
            .len()
            == 8
    );

    // Stale generation rejected, state uncorrupted.
    let generation0 = snap["snapshot_generation"].as_u64().unwrap();
    let e = cmd(
        &mut state,
        "set_peq_band",
        json!({
            "channel": "H1", "band": 0, "gain_db": 2.0, "expected_generation": generation0 + 99
        }),
    );
    assert_eq!(err_code(&e), "E_STALE_GENERATION");
    assert_eq!(
        draft_channel_of(&cmd(&mut state, "get_state", json!({})), "H1")["peq"][0]["gain_db"],
        channel_of(&snap, "H1")["peq"][0]["gain_db"]
    );

    // Correct generation works.
    let ok = cmd(
        &mut state,
        "set_peq_band",
        json!({
            "channel": "H1", "band": 0, "gain_db": 0.0, "expected_generation": generation0
        }),
    );
    assert_eq!(ok["ok"], true, "{ok}");

    // Disconnect clears snapshot+draft; generation bumps.
    let disc = cmd(&mut state, "disconnect", json!({}));
    assert_eq!(disc["connection"]["state"], "disconnected");
    assert!(disc["snapshot_generation"].as_u64().unwrap() > generation0);
    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(st["snapshot"]["present"], false);
    assert_eq!(st["draft"]["present"], false);
    assert_eq!(st["channels"][0]["data_status"], "unknown");

    // Reconnect recovers cleanly with a fresh generation.
    let (snap2, _) = connect_snapshot(&mut state);
    assert_eq!(snap2["snapshot"]["present"], true);
    assert!(snap2["snapshot_generation"].as_u64().unwrap() > generation0);
    assert_zero_a1(&recorder.frames(), "lifecycle");
}

#[test]
fn forbidden_write_commands_always_refused_without_frames() {
    let mut state = BridgeState::new();
    let (_, recorder) = connect_snapshot(&mut state);
    for forbidden in [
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
    ] {
        let before = recorder.frames().len();
        let r = cmd(&mut state, forbidden, json!({"channel": "H1"}));
        assert_eq!(r["ok"], false, "{forbidden}: {r}");
        assert_eq!(err_code(&r), "E_H2_NOT_REQUESTED", "{forbidden}");
        let after = recorder.frames();
        assert_eq!(after.len(), before, "{forbidden} must not emit any frame");
    }
    assert_zero_a1(&recorder.frames(), "forbidden commands");
}

#[test]
fn unknown_and_malformed_commands_fail_closed() {
    let mut state = BridgeState::new();
    let _ = connect_snapshot(&mut state);
    let r = cmd(&mut state, "drop_table", json!({}));
    assert_eq!(err_code(&r), "E_UNKNOWN_COMMAND");
    let r = state.q1_command_text("not json at all");
    assert_eq!(err_code(&r), "E_INVALID_REQUEST");
    let r = state.q1_command(&json!({"args": {}}));
    assert_eq!(err_code(&r), "E_INVALID_REQUEST");
}

// ---------------------------------------------------------------------------
// Draft isolation, bounds, history
// ---------------------------------------------------------------------------

#[test]
fn draft_isolation_bounds_and_history() {
    let mut state = BridgeState::new();
    let (snap, recorder) = connect_snapshot(&mut state);
    let h1_gain0 = channel_of(&snap, "H1")["gain_db"].as_f64().unwrap();
    let h1_band0_gain0 = channel_of(&snap, "H1")["peq"][0]["gain_db"]
        .as_f64()
        .unwrap();

    // Valid PEQ edit: draft changes, snapshot does not.
    let r = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H1", "band": 0, "gain_db": 3.0, "freq_hz": 1000}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(draft_channel_of(&r, "H1")["peq"][0]["gain_db"], 3.0);
    assert_eq!(draft_channel_of(&r, "H1")["peq"][0]["freq_hz"], 1000);
    assert_eq!(
        channel_of(&r, "H1")["peq"][0]["gain_db"],
        h1_band0_gain0,
        "snapshot untouched"
    );
    assert!(r["draft"]["dirty_count"].as_u64().unwrap() >= 1);
    // Response updates immediately (draft source).
    let resp = cmd(
        &mut state,
        "channel_response",
        json!({"channel": "H1", "draft": true}),
    );
    assert_eq!(resp["response"]["source"], "draft");
    assert_eq!(resp["response"]["measured"], false);
    assert_eq!(
        resp["response"]["traces"]["combined_db"]
            .as_array()
            .unwrap()
            .len(),
        121
    );

    // Invalid edits rejected without corrupting state.
    for (args, why) in [
        (
            json!({"channel": "H1", "band": 31, "gain_db": 1.0}),
            "band range",
        ),
        (
            json!({"channel": "H1", "band": 0, "gain_db": 999.0}),
            "gain range",
        ),
        (
            json!({"channel": "H1", "band": 0, "freq_hz": 10}),
            "freq candidate range",
        ),
        (
            json!({"channel": "H1", "band": 0, "freq_hz": 99999}),
            "freq max",
        ),
        (json!({"channel": "H1", "band": 0}), "no field"),
        (
            json!({"channel": "H99", "band": 0, "gain_db": 1.0}),
            "channel",
        ),
        (
            json!({"channel": "H1", "band": 0, "gain_db": null}),
            "gain type",
        ),
    ] {
        let e = cmd(&mut state, "set_peq_band", args);
        assert_eq!(e["ok"], false, "{why}: {e}");
    }
    // Non-finite via raw JSON text path (serde_json numbers can't be inf via f64 here,
    // but a string gain must be rejected).
    let e = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H1", "band": 0, "gain_db": "loud"}),
    );
    assert_eq!(e["ok"], false);
    // State still holds the good edit.
    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(draft_channel_of(&st, "H1")["peq"][0]["gain_db"], 3.0);

    // Bypass is explicitly unsupported with reason.
    let e = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H1", "band": 0, "bypass": true}),
    );
    assert_eq!(e["ok"], false);
    assert!(
        e["error"]["message"].as_str().unwrap().contains("bypass"),
        "{e}"
    );

    // Bandwidth via octaves; q direct rejected.
    let r = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H2", "band": 5, "bandwidth_octaves": 1.0}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let e = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H2", "band": 5, "q": 2.0}),
    );
    assert_eq!(e["ok"], false);
    let e = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H2", "band": 5, "bandwidth_octaves": 99.0}),
    );
    assert_eq!(e["ok"], false);

    // Duplicate frequencies allowed (no normalisation).
    let r = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H3", "band": 1, "freq_hz": 1000}),
    );
    assert_eq!(r["ok"], true);
    let r = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H3", "band": 2, "freq_hz": 1000}),
    );
    assert_eq!(r["ok"], true);
    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(draft_channel_of(&st, "H3")["peq"][1]["freq_hz"], 1000);
    assert_eq!(draft_channel_of(&st, "H3")["peq"][2]["freq_hz"], 1000);

    // Undo/redo.
    let r = cmd(&mut state, "undo_draft", json!({}));
    assert_eq!(r["ok"], true, "{r}");
    let r = cmd(&mut state, "redo_draft", json!({}));
    assert_eq!(r["ok"], true, "{r}");
    let e = cmd(&mut state, "redo_draft", json!({}));
    assert_eq!(err_code(&e), "E_NOTHING_TO_REDO");

    // Revert channel, then all.
    let r = cmd(&mut state, "revert_draft", json!({"channel": "H1"}));
    assert_eq!(r["ok"], true);
    assert_eq!(
        draft_channel_of(&r, "H1")["peq"][0]["gain_db"],
        h1_band0_gain0
    );
    let r = cmd(&mut state, "reset_draft", json!({}));
    assert_eq!(r["ok"], true);
    assert_eq!(r["draft"]["dirty_count"], 0);
    assert_eq!(draft_channel_of(&r, "H1")["gain_db"], h1_gain0);
    assert_zero_a1(&recorder.frames(), "draft edits");
}

#[test]
fn output_crossover_routing_bounds() {
    let mut state = BridgeState::new();
    let (_snap, recorder) = connect_snapshot(&mut state);

    // Output gain verified window only.
    let r = cmd(
        &mut state,
        "set_output",
        json!({"channel": "H4", "gain_db": -6.0}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(draft_channel_of(&r, "H4")["gain_db"], -6.0);
    let e = cmd(
        &mut state,
        "set_output",
        json!({"channel": "H4", "gain_db": 2.0}),
    );
    assert_eq!(e["ok"], false, "above verified window refused: {e}");
    let e = cmd(
        &mut state,
        "set_output",
        json!({"channel": "H4", "gain_db": -20.0}),
    );
    assert_eq!(e["ok"], false);
    let e = cmd(
        &mut state,
        "set_output",
        json!({"channel": "H4", "gain_raw": 700}),
    );
    assert_eq!(e["ok"], false);

    // Enable/mute/polarity semantics.
    let r = cmd(
        &mut state,
        "set_output",
        json!({"channel": "H4", "muted": true}),
    );
    assert_eq!(r["ok"], true);
    assert_eq!(draft_channel_of(&r, "H4")["enabled"], false);
    assert_eq!(draft_channel_of(&r, "H4")["muted"], true);
    let r = cmd(
        &mut state,
        "set_output",
        json!({"channel": "H4", "enabled": true, "polarity_inverted": true}),
    );
    assert_eq!(r["ok"], true);
    assert_eq!(draft_channel_of(&r, "H4")["inverted"], true);

    // Delay raw: verified set without provisional; others need provisional:true.
    let e = cmd(
        &mut state,
        "set_delay_raw",
        json!({"channel": "H4", "delay_raw": 120}),
    );
    assert_eq!(err_code(&e), "E_PROVISIONAL_ENCODING_REQUIRED");
    let r = cmd(
        &mut state,
        "set_delay_raw",
        json!({"channel": "H4", "delay_raw": 10}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let r = cmd(
        &mut state,
        "set_delay_raw",
        json!({"channel": "H4", "delay_raw": 120, "provisional": true}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["provisional_encoding"], true);
    assert!(
        r["encoding"]["model"]
            .as_str()
            .unwrap()
            .contains("INFERRED")
    );
    let e = cmd(
        &mut state,
        "set_delay_raw",
        json!({"channel": "H4", "delay_raw": 70000, "provisional": true}),
    );
    assert_eq!(e["ok"], false);

    // Crossover freq editable; family/slope/toggles refused.
    let r = cmd(
        &mut state,
        "set_crossover_freq",
        json!({"channel": "H5", "hpf_freq_hz": 80, "lpf_freq_hz": 12000}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(draft_channel_of(&r, "H5")["hpf_freq_hz"], 80);
    for bad in [
        "family",
        "filter_family",
        "order",
        "slope",
        "type_code",
        "slope_code",
        "hpf_enabled",
    ] {
        let e = cmd(
            &mut state,
            "set_crossover_freq",
            json!({"channel": "H5", bad: 1}),
        );
        assert_eq!(e["ok"], false, "{bad} must be refused: {e}");
        assert_eq!(err_code(&e), "E_UNSUPPORTED_FIELD");
    }
    let e = cmd(
        &mut state,
        "set_crossover_freq",
        json!({"channel": "H5", "hpf_freq_hz": 0}),
    );
    assert_eq!(e["ok"], false);
    let e = cmd(
        &mut state,
        "set_crossover_freq",
        json!({"channel": "H5", "hpf_freq_hz": 50000}),
    );
    assert_eq!(e["ok"], false);

    // Routing: only 0/100; lane 8 refused; row with non-conservative lane blocks.
    let e = cmd(
        &mut state,
        "set_routing_lane",
        json!({"channel": "H1", "lane": 0, "value": 50}),
    );
    assert_eq!(e["ok"], false);
    let e = cmd(
        &mut state,
        "set_routing_lane",
        json!({"channel": "H1", "lane": 8, "value": 100}),
    );
    assert_eq!(e["ok"], false);
    let r = cmd(
        &mut state,
        "set_routing_lane",
        json!({"channel": "H1", "lane": 0, "value": 100}),
    );
    // Fixture row may contain non-conservative values on some lanes; if the
    // core conservative patch refuses because OTHER lanes are outside the
    // verified set, that is also a correct fail-closed outcome.
    if r["ok"] == true {
        assert_eq!(
            draft_channel_of(&r, "H1")["routing"]["lanes"][0]["raw"],
            100
        );
        assert!(
            r["routing_mode_change"]
                .as_str()
                .unwrap_or("")
                .contains("unsupported")
        );
    } else {
        assert!(
            r["error"]["message"]
                .as_str()
                .unwrap()
                .contains("conservative"),
            "{r}"
        );
    }
    assert_zero_a1(&recorder.frames(), "output/crossover/routing");
}

#[test]
fn copy_channel_explicit_pairs_only() {
    let mut state = BridgeState::new();
    let (_s, recorder) = connect_snapshot(&mut state);
    let r = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H1", "band": 3, "gain_db": 4.5}),
    );
    assert_eq!(r["ok"], true);
    let r = cmd(
        &mut state,
        "copy_channel",
        json!({"from_channel": "H1", "to_channel": "H2", "fields": ["peq"]}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(draft_channel_of(&r, "H2")["peq"][3]["gain_db"], 4.5);
    // Same-channel and partial args refused; unknown field refused.
    assert_eq!(
        cmd(
            &mut state,
            "copy_channel",
            json!({"from_channel": "H1", "to_channel": "H1"})
        )["ok"],
        false
    );
    assert_eq!(
        cmd(&mut state, "copy_channel", json!({"from_channel": "H1"}))["ok"],
        false
    );
    assert_eq!(
        cmd(
            &mut state,
            "copy_channel",
            json!({"from_channel": "H1", "to_channel": "H2", "fields": ["limiter"]})
        )["ok"],
        false
    );
    assert_zero_a1(&recorder.frames(), "copy");
}

// ---------------------------------------------------------------------------
// Measurement / Auto EQ / Auto TA
// ---------------------------------------------------------------------------

#[test]
fn measurement_import_preview_delete_and_demo() {
    let mut state = BridgeState::new();
    let (_s, recorder) = connect_snapshot(&mut state);

    let csv = "# source: test-import\nfrequency_hz,magnitude_db\n20,1.0\n100,2.0\n1000,0.0\n";
    let r = cmd(
        &mut state,
        "measurement_import_csv",
        json!({"content": csv, "channel_label": "H1"}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let id = r["measurement"]["measurement_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(r["measurement"]["spl_calibrated"], false);
    assert_eq!(r["measurement"]["points"], 3);

    let r = cmd(
        &mut state,
        "measurement_preview",
        json!({"measurement_id": id}),
    );
    assert_eq!(r["ok"], true);
    assert_eq!(r["kind"], "frequency_response");
    assert_eq!(r["measured"], true);
    assert_eq!(r["modeled"], false);
    assert_eq!(r["points"].as_array().unwrap().len(), 3);

    // Invalid CSVs fail closed.
    for bad in [
        "frequency_hz,magnitude_db\n100,0\n50,0\n", // non-monotonic
        "frequency_hz,magnitude_db\n0,0\n",         // non-positive freq
        "nonsense\n1,2\n",                          // bad header
        "frequency_hz,magnitude_db\n",              // no rows
        "frequency_hz,magnitude_db\n100,NaN\n",     // non-finite handled by parser
    ] {
        let e = cmd(
            &mut state,
            "measurement_import_csv",
            json!({"content": bad}),
        );
        assert_eq!(e["ok"], false, "bad csv must fail: {bad:?} -> {e}");
    }

    // Demo fixture labelled DEMO.
    let r = cmd(&mut state, "measurement_demo", json!({}));
    assert_eq!(r["ok"], true, "{r}");
    assert!(r["demo_label"].as_str().unwrap().contains("DEMO"));

    // List + delete + not-found.
    let list = cmd(&mut state, "measurement_list", json!({}));
    assert_eq!(list["capabilities"]["live_capture"], "NOT_IMPLEMENTED");
    assert!(list["measurements"].as_array().unwrap().len() >= 2);
    let r = cmd(
        &mut state,
        "measurement_delete",
        json!({"measurement_id": id}),
    );
    assert_eq!(r["ok"], true);
    let e = cmd(
        &mut state,
        "measurement_preview",
        json!({"measurement_id": id}),
    );
    assert_eq!(err_code(&e), "E_NOT_FOUND");
    assert_zero_a1(&recorder.frames(), "measurement");
}

#[test]
fn measurement_wav_import_validation() {
    let mut state = BridgeState::new();
    let _ = connect_snapshot(&mut state);
    // Minimal valid mono 16-bit WAV built by hand (4 samples).
    let mut wav: Vec<u8> = Vec::new();
    let data_len: u32 = 8;
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&48000_u32.to_le_bytes());
    wav.extend_from_slice(&96000_u32.to_le_bytes()); // byte rate
    wav.extend_from_slice(&2_u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16_u16.to_le_bytes()); // bits
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for s in [0_i16, 16384, -16384, 8192] {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    let b64 = base64_encode(&wav);
    let r = cmd(
        &mut state,
        "measurement_import_wav",
        json!({"content_base64": b64, "channel_label": "H2"}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["measurement"]["kind"], "wav_waveform");
    let id = r["measurement"]["measurement_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let p = cmd(
        &mut state,
        "measurement_preview",
        json!({"measurement_id": id}),
    );
    assert_eq!(p["kind"], "waveform");
    assert_eq!(p["total_points"], 4);
    // Garbage rejected.
    let e = cmd(
        &mut state,
        "measurement_import_wav",
        json!({"content_base64": "!!!not-base64!!!"}),
    );
    assert_eq!(e["ok"], false);
    let e = cmd(
        &mut state,
        "measurement_import_wav",
        json!({"content_base64": base64_encode(b"not a wav file at all......")}),
    );
    assert_eq!(e["ok"], false);
}

fn base64_encode(bytes: &[u8]) -> String {
    const ALPHA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHA[((n >> 18) & 63) as usize] as char);
        out.push(ALPHA[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHA[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHA[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[test]
fn auto_eq_demo_proposal_labels_preview_and_refusals() {
    let mut state = BridgeState::new();
    let (_s, recorder) = connect_snapshot(&mut state);

    let r = cmd(
        &mut state,
        "auto_eq_propose",
        json!({"channel": "H1", "demo": true}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["proposal_only"], true);
    assert_eq!(r["auto_apply"], false);
    assert_eq!(r["measured_before_after"], false);
    assert_eq!(r["demo_label"], "DEMO");
    assert_eq!(r["predicted_curve"]["estimated"], true);
    assert_eq!(r["predicted_curve"]["re_measured"], false);
    assert_eq!(r["predicted_curve"]["measured"], false);
    assert!(
        r["predicted_curve"]["label"]
            .as_str()
            .unwrap()
            .contains("NOT a re-measurement")
    );
    let bands = r["bands"].as_array().unwrap().clone();
    assert!(!bands.is_empty(), "demo bump should produce bands: {r}");
    // No-null-fill: deep cancellation handling is reported, bands respect caps.
    for b in &bands {
        assert!(b["gain_db"].as_f64().unwrap().abs() <= 12.0);
    }
    // Preview into draft + undo.
    let before = cmd(&mut state, "get_state", json!({}));
    let before_peq = draft_channel_of(&before, "H1")["peq"].clone();
    let r2 = cmd(
        &mut state,
        "auto_eq_preview_to_draft",
        json!({"channel": "H1", "bands": bands}),
    );
    assert_eq!(r2["ok"], true, "{r2}");
    assert_eq!(r2["applied_to_draft"], true);
    assert_ne!(draft_channel_of(&r2, "H1")["peq"], before_peq);
    let r3 = cmd(&mut state, "undo_draft", json!({}));
    assert_eq!(r3["ok"], true);
    assert_eq!(draft_channel_of(&r3, "H1")["peq"], before_peq);

    // Refusals: calibration claim refused; missing measurement refused;
    // linear units refused; clipping flagged -> optimizer refusal surfaced.
    let e = cmd(
        &mut state,
        "auto_eq_propose",
        json!({"channel": "H1", "demo": true, "calibrated_spl": true}),
    );
    assert_eq!(e["ok"], false);
    assert_eq!(err_code(&e), "E_UNSUPPORTED_FIELD");
    let e = cmd(&mut state, "auto_eq_propose", json!({"channel": "H1"}));
    assert_eq!(e["ok"], false);
    let e = cmd(
        &mut state,
        "auto_eq_propose",
        json!({"channel": "H1", "demo": true, "clipping_detected": true}),
    );
    assert_eq!(e["ok"], false, "clipping must refuse/no-fit: {e}");
    assert_zero_a1(&recorder.frames(), "auto eq");
}

#[test]
fn auto_ta_manual_units_provisional_and_refusals() {
    let mut state = BridgeState::new();
    let (_s, recorder) = connect_snapshot(&mut state);

    // cm distances, auto-farthest reference = H1 (200 cm).
    let r = cmd(
        &mut state,
        "auto_ta_manual",
        json!({
            "distance_unit": "cm", "temperature_c": 20.0,
            "channels": [
                {"channel": "H1", "distance": 200.0},
                {"channel": "H2", "distance": 150.0},
                {"channel": "H3", "distance": 100.0}
            ]
        }),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["reference_channel"], "H1");
    let h2 = r["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["channel"] == "H2")
        .unwrap();
    // 50 cm nearer => ~1.457 ms electronic delay at 343 m/s.
    let d = h2["proposed_electronic_delay_ms"].as_f64().unwrap();
    assert!((d - 1.457).abs() < 0.01, "delay {d}");
    assert!(r["units_honest"].as_str().unwrap().contains("INFERRED"));
    assert_eq!(r["hardware_write"], false);

    // m / in / ft inputs accepted and converted (same geometry).
    let r_m = cmd(
        &mut state,
        "auto_ta_manual",
        json!({
            "distance_unit": "m",
            "channels": [{"channel": "H1", "distance": 2.0}, {"channel": "H2", "distance": 1.5}]
        }),
    );
    assert_eq!(r_m["ok"], true, "{r_m}");
    let r_ft = cmd(
        &mut state,
        "auto_ta_manual",
        json!({
            "distance_unit": "ft",
            "channels": [{"channel": "H1", "distance": 6.56168}, {"channel": "H2", "distance": 4.92126}]
        }),
    );
    assert_eq!(r_ft["ok"], true, "{r_ft}");

    // Explicit reference + negative delay flagged by analysis (refused for apply, not clamped):
    // proposal still returned with issues when a channel is farther than explicit ref.
    let r = cmd(
        &mut state,
        "auto_ta_manual",
        json!({
            "distance_unit": "cm", "reference_channel": "H3",
            "channels": [{"channel": "H1", "distance": 200.0}, {"channel": "H3", "distance": 100.0}]
        }),
    );
    assert_eq!(r["ok"], true, "{r}");
    let h1 = r["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["channel"] == "H1")
        .unwrap();
    assert!(h1["proposed_electronic_delay_ms"].as_f64().unwrap() < 0.0);

    // Refusals: missing/negative distance, unknown reference, bad temp/unit.
    for args in [
        json!({"channels": [{"channel": "H1"}]}),
        json!({"channels": [{"channel": "H1", "distance": -5.0}]}),
        json!({"channels": [{"channel": "H1", "distance": 100.0}], "reference_channel": "H9"}),
        json!({"channels": [{"channel": "H1", "distance": 100.0}], "temperature_c": -300.0}),
        json!({"channels": [{"channel": "H1", "distance": 100.0}], "distance_unit": "parsecs"}),
        json!({"channels": []}),
    ] {
        let e = cmd(&mut state, "auto_ta_manual", args);
        assert_eq!(e["ok"], false, "must refuse: {e}");
    }

    // Preview without provisional refused; with provisional applied to draft.
    let e = cmd(
        &mut state,
        "auto_ta_preview_to_draft",
        json!({
            "channels": [{"channel": "H2", "proposed_electronic_delay_ms": 1.457}]
        }),
    );
    assert_eq!(err_code(&e), "E_PROVISIONAL_ENCODING_REQUIRED");
    let r = cmd(
        &mut state,
        "auto_ta_preview_to_draft",
        json!({
            "provisional": true,
            "channels": [{"channel": "H2", "proposed_electronic_delay_ms": 1.457}]
        }),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["applied_to_draft"], true);
    assert!(draft_channel_of(&r, "H2")["delay"]["raw"].as_u64().unwrap() > 0);
    assert_zero_a1(&recorder.frames(), "auto ta manual");
}

#[test]
fn auto_ta_acoustic_demo_and_fail_closed() {
    let mut state = BridgeState::new();
    let (_s, recorder) = connect_snapshot(&mut state);

    // Without calibration gates the acoustic estimator must refuse (fail closed).
    let e = cmd(
        &mut state,
        "auto_ta_acoustic",
        json!({"demo": true, "reference_channel": "H1"}),
    );
    assert_eq!(e["ok"], false, "uncalibrated acoustic must refuse: {e}");

    // With explicit loopback calibration + validated reference/common clock, DEMO proposes.
    let r = cmd(
        &mut state,
        "auto_ta_acoustic",
        json!({
            "demo": true, "reference_channel": "H1",
            "loopback_calibrated": true, "loopback_latency_ms": 0.5,
            "reference_validated": true, "common_clock_session": true,
            "latency_uncertainty_ms": 0.1
        }),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert!(r["demo_label"].as_str().unwrap().contains("DEMO"));
    assert_eq!(r["proposal_only"], true);
    assert!(
        r["honest_limits"]
            .as_str()
            .unwrap()
            .contains("NOT separated")
    );
    let h2 = r["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["channel"] == "H2")
        .unwrap();
    // Speaker 8 samples earlier at 48 kHz => ~0.167 ms.
    let d = h2["proposed_electronic_delay_ms"].as_f64().unwrap();
    assert!((d - 0.167).abs() < 0.05, "demo delay {d}");

    // Preview needs provisional opt-in.
    let r2 = cmd(
        &mut state,
        "auto_ta_acoustic",
        json!({
            "demo": true, "reference_channel": "H1",
            "loopback_calibrated": true, "loopback_latency_ms": 0.5,
            "reference_validated": true, "common_clock_session": true,
            "latency_uncertainty_ms": 0.1,
            "preview_to_draft": true, "provisional": true
        }),
    );
    assert_eq!(r2["ok"], true, "{r2}");
    assert_eq!(r2["previewed"], true);
    assert_zero_a1(&recorder.frames(), "auto ta acoustic");
}

// ---------------------------------------------------------------------------
// Presets: save/load/restart/rename/delete/export/import/corrupt/duplicate
// ---------------------------------------------------------------------------

#[test]
fn presets_full_lifecycle_with_restart() {
    let dir = temp_dir("presets");
    let mut state = BridgeState::new();
    state.q1.set_preset_dir(dir.clone());
    let (_s, recorder) = connect_snapshot(&mut state);

    // Make a draft edit; preset_save (snapshot) must NOT include it by default.
    let _ = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H1", "band": 0, "gain_db": 5.0}),
    );

    let r = cmd(&mut state, "preset_save", json!({"name": "My Tune 1"}));
    assert_eq!(r["ok"], true, "{r}");
    let pid = r["preset_id"].as_str().unwrap().to_owned();
    assert!(pid.contains("my-tune-1"), "slug id: {pid}");
    assert_eq!(r["preset"]["identity"]["firmware"], "MLPH-EV1.03");

    // Duplicate name/id without overwrite refused.
    let e = cmd(&mut state, "preset_save", json!({"name": "My Tune 1"}));
    assert_eq!(err_code(&e), "E_PRESET_EXISTS");
    // Explicit overwrite works.
    let r = cmd(
        &mut state,
        "preset_save",
        json!({"name": "My Tune 1", "overwrite": true}),
    );
    assert_eq!(r["ok"], true);

    // Unsanitary names/ids refused.
    assert_eq!(
        cmd(&mut state, "preset_save", json!({"name": ""}))["ok"],
        false
    );
    assert_eq!(
        cmd(
            &mut state,
            "preset_save",
            json!({"name": "ok", "preset_id": "../evil"})
        )["ok"],
        false
    );
    assert_eq!(
        cmd(
            &mut state,
            "preset_save",
            json!({"name": "ok", "preset_id": "a/b"})
        )["ok"],
        false
    );
    assert_eq!(
        cmd(
            &mut state,
            "preset_save",
            json!({"name": "ok", "preset_id": ".."})
        )["ok"],
        false
    );

    // List.
    let list = cmd(&mut state, "preset_list", json!({}));
    assert_eq!(list["ok"], true, "{list}");
    assert!(
        list["presets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["preset_id"] == pid)
    );

    // Get re-decodes typed fields; snapshot gain (not draft edit) is saved.
    let got = cmd(&mut state, "preset_get", json!({"preset_id": pid}));
    assert_eq!(got["ok"], true);
    let saved_band0 = got["preset"]["typed_fields"]["channels"][0]["peq"][0]["gain_db"]
        .as_f64()
        .unwrap();
    assert_ne!(
        saved_band0, 5.0,
        "preset holds snapshot, not the draft edit"
    );

    // Export (inline + file), then import into a fresh id.
    let exp = cmd(&mut state, "preset_export", json!({"preset_id": pid}));
    assert_eq!(exp["ok"], true, "{exp}");
    let export_text = exp["export_json"].as_str().unwrap().to_owned();
    let imp = cmd(
        &mut state,
        "preset_import",
        json!({"content": export_text, "preset_id": "imported-copy"}),
    );
    assert_eq!(imp["ok"], true, "{imp}");
    assert_eq!(imp["preset_id"], "imported-copy");
    // Duplicate import refused without overwrite.
    let imp2 = cmd(
        &mut state,
        "preset_import",
        json!({"content": exp["export_json"].as_str().unwrap(), "preset_id": "imported-copy"}),
    );
    assert_eq!(err_code(&imp2), "E_PRESET_EXISTS");

    // Export to explicit absolute path + import from path.
    let out_file = dir.join("exported-preset.json");
    let exp2 = cmd(
        &mut state,
        "preset_export",
        json!({"preset_id": pid, "path": out_file.to_str().unwrap()}),
    );
    assert_eq!(exp2["ok"], true, "{exp2}");
    assert!(out_file.exists());
    let imp3 = cmd(
        &mut state,
        "preset_import",
        json!({"path": out_file.to_str().unwrap(), "preset_id": "from-path"}),
    );
    assert_eq!(imp3["ok"], true, "{imp3}");
    // Path traversal / relative / symlink-ish names refused.
    assert_eq!(
        cmd(
            &mut state,
            "preset_export",
            json!({"preset_id": pid, "path": "relative.json"})
        )["ok"],
        false
    );
    assert_eq!(
        cmd(
            &mut state,
            "preset_import",
            json!({"path": "/nonexistent/nope.json"})
        )["ok"],
        false
    );

    // Load into draft (never hardware): draft becomes preset content.
    let loaded = cmd(&mut state, "preset_load", json!({"preset_id": "from-path"}));
    assert_eq!(loaded["ok"], true, "{loaded}");
    assert_eq!(loaded["loaded_into"], "draft");
    assert_eq!(
        draft_channel_of(&loaded["state"], "H1")["peq"][0]["gain_db"],
        saved_band0
    );

    // Compare.
    let cmp = cmd(
        &mut state,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "from-path"}),
    );
    assert_eq!(cmp["ok"], true, "{cmp}");
    assert_eq!(cmp["bank04_equal"], true);

    // Rename (display name only, then id move).
    let ren = cmd(
        &mut state,
        "preset_rename",
        json!({"preset_id": "from-path", "new_name": "Renamed Tune"}),
    );
    assert_eq!(ren["ok"], true, "{ren}");
    assert_eq!(ren["name"], "Renamed Tune");
    let ren2 = cmd(
        &mut state,
        "preset_rename",
        json!({"preset_id": "from-path", "new_name": "Renamed Tune", "new_preset_id": "renamed-tune"}),
    );
    assert_eq!(ren2["ok"], true, "{ren2}");
    assert_eq!(ren2["preset_id"], "renamed-tune");

    // Restart: a brand-new BridgeState over the same dir sees the same presets.
    let mut state2 = BridgeState::new();
    state2.q1.set_preset_dir(dir.clone());
    let list2 = cmd(&mut state2, "preset_list", json!({}));
    let ids: Vec<&str> = list2["presets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["preset_id"].as_str())
        .collect();
    assert!(
        ids.contains(&pid.as_str())
            && ids.contains(&"renamed-tune")
            && ids.contains(&"imported-copy"),
        "restart list: {ids:?}"
    );
    // Offline load without any connection (preset -> draft only).
    let _ = connect_snapshot(&mut state2);
    let _ = cmd(&mut state2, "disconnect", json!({}));
    let loaded2 = cmd(
        &mut state2,
        "preset_load",
        json!({"preset_id": "renamed-tune"}),
    );
    assert_eq!(loaded2["ok"], true, "offline preset load: {loaded2}");

    // Delete.
    let del = cmd(
        &mut state2,
        "preset_delete",
        json!({"preset_id": "renamed-tune"}),
    );
    assert_eq!(del["ok"], true);
    assert_eq!(
        cmd(
            &mut state2,
            "preset_get",
            json!({"preset_id": "renamed-tune"})
        )["ok"],
        false
    );
    assert_eq!(
        cmd(
            &mut state2,
            "preset_delete",
            json!({"preset_id": "no-such"})
        )["ok"],
        false
    );

    assert_zero_a1(&recorder.frames(), "presets");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn presets_corrupt_and_tamper_rejected_and_symlink_safe() {
    let dir = temp_dir("presets-corrupt");
    let mut state = BridgeState::new();
    state.q1.set_preset_dir(dir.clone());
    let _ = connect_snapshot(&mut state);
    let r = cmd(&mut state, "preset_save", json!({"name": "Victim"}));
    let pid = r["preset_id"].as_str().unwrap().to_owned();

    // Corrupt JSON file.
    std::fs::write(dir.join("broken-one.json"), "{not json").unwrap();
    // Tamper with a real preset's hex (hash mismatch).
    let good_path = dir.join(format!("{pid}.json"));
    let mut text = std::fs::read_to_string(&good_path).unwrap();
    let pos = text.find("\"raw_hex\": \"").unwrap() + "\"raw_hex\": \"".len();
    let ch = text[pos..].chars().next().unwrap();
    let replacement = if ch == '0' { '1' } else { '0' };
    text.replace_range(pos..pos + 1, &replacement.to_string());
    std::fs::write(dir.join("tampered-one.json"), &text).unwrap();
    // Wrong schema version.
    std::fs::write(dir.join("future-one.json"), "{\"schema_version\":99}").unwrap();

    let listed = cmd(&mut state, "preset_list", json!({}));
    assert_eq!(listed["ok"], true);
    let files: Vec<&str> = listed["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["file"].as_str())
        .collect();
    assert!(
        files
            .iter()
            .any(|f| f.contains("broken") || f.contains("tampered") || f.contains("future")),
        "errors listed: {files:?} {listed}"
    );
    assert_eq!(
        cmd(
            &mut state,
            "preset_get",
            json!({"preset_id": "tampered-one"})
        )["ok"],
        false
    );
    assert_eq!(
        cmd(
            &mut state,
            "preset_load",
            json!({"preset_id": "broken-one"})
        )["ok"],
        false
    );

    // Symlinked preset file rejected on read/list/delete.
    #[cfg(unix)]
    {
        let link = dir.join("linked-one.json");
        let _ = std::os::unix::fs::symlink(&good_path, &link);
        let e = cmd(&mut state, "preset_get", json!({"preset_id": "linked-one"}));
        assert_eq!(e["ok"], false, "symlink get must reject: {e}");
        let e = cmd(
            &mut state,
            "preset_delete",
            json!({"preset_id": "linked-one"}),
        );
        assert_eq!(e["ok"], false, "symlink delete must reject: {e}");
        assert!(good_path.exists(), "symlink target untouched");
    }
    // No temp residue after operations.
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().and_then(|e| e.file_name().into_string().ok()))
        .collect();
    assert!(
        names.iter().all(|n| !n.starts_with(".tmp")),
        "no temp residue: {names:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// H1 export via generic command + real-mode mock + no fallback
// ---------------------------------------------------------------------------

#[test]
fn h1_export_via_generic_command() {
    let mut state = BridgeState::new();
    let (_s, recorder) = connect_snapshot(&mut state);
    let doc = cmd(&mut state, "export_h1", json!({}));
    assert_eq!(doc["schema"], "zac009-h1-export-v1");
    assert_eq!(doc["status"], "complete", "{doc}");
    assert_eq!(doc["blocks_ok"], 15);
    assert_eq!(doc["channels"].as_array().unwrap().len(), 10);
    assert_eq!(doc["read_only"], true);
    assert_zero_a1(&recorder.frames(), "h1 export");

    // Disconnected export: explicit invalid, nothing synthesised.
    let _ = cmd(&mut state, "disconnect", json!({}));
    let doc2 = cmd(&mut state, "export_h1", json!({}));
    assert_eq!(doc2["status"], "invalid");
    assert_eq!(doc2["blocks_ok"], 0);
    assert!(
        doc2["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["hex"].is_null())
    );
}

#[test]
fn real_mode_mock_draft_preview_only_and_no_fallback() {
    // Mock "real" transport = simulator device presented as real mode.
    // Draft editing is allowed (preview), physical apply always refused,
    // and a failing real connect never falls back to simulator data.
    let mut state = BridgeState::new();
    #[allow(unused_assignments)]
    let mut slot: Option<RecordingTransport> = None;
    let v = zac009_qtbridge::connect_session_with(
        &mut state,
        {
            // Build via simulator factory shape: wrap device in recorder first.
            // connect_session_with takes the transport directly; construct now.
            let fixtures = zac009_simulator::FixtureKind::Export01Bank04
                .from_bytes(include_bytes!("../src/export01-bank-04.bin"))
                .unwrap();
            let fixtures3 = zac009_simulator::FixtureKind::Export01Bank03
                .from_bytes(include_bytes!("../src/export01-bank-03.bin"))
                .unwrap();
            let (device, _) = SimulatorDevice::from_fixtures(&[fixtures, fixtures3]).unwrap();
            let r = RecordingTransport::wrapping(device);
            slot = Some(r.clone());
            r
        },
        "real",
    );
    assert_eq!(v["mode"], "real");
    let recorder = slot.expect("recorder");
    let snap = cmd(&mut state, "take_snapshot", json!({}));
    assert_eq!(snap["ok"], true, "{snap}");
    assert_eq!(snap["mode"], "real");
    assert_eq!(snap["simulated"], false);
    // Draft edit works as preview in REAL mode.
    let r = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H9", "band": 0, "gain_db": 2.0}),
    );
    assert_eq!(r["ok"], true, "{r}");
    // Apply refused in Rust, zero frames.
    let before = recorder.frames().len();
    let e = cmd(&mut state, "apply_to_device", json!({}));
    assert_eq!(err_code(&e), "E_H2_NOT_REQUESTED");
    assert_eq!(recorder.frames().len(), before);
    assert_zero_a1(&recorder.frames(), "real mock");

    // Wrong-firmware real connect clears data and does NOT fall back.
    let failed =
        zac009_qtbridge::connect_session_with(&mut state, WrongFirmware::default(), "real");
    assert_eq!(failed["connection"]["state"], "error");
    assert_eq!(failed["mode"], "real");
    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(st["snapshot"]["present"], false);
    assert_eq!(st["channels"][0]["data_status"], "unknown");
}

#[derive(Default)]
struct WrongFirmware {
    queued: Vec<Vec<u8>>,
}
impl Transport for WrongFirmware {
    fn identity(&self) -> &DeviceIdentity {
        sim_identity()
    }
    fn state(&self) -> zac009_transport::ConnectionState {
        zac009_transport::ConnectionState::Ready
    }
    fn send(&mut self, message: &[u8], _t: Duration) -> Result<(), TransportError> {
        if message.len() >= 5 && message[0..4] == HID_SYNC {
            let request = Frame::decode(&message[..16.min(message.len())]).unwrap_or(Frame {
                kind: QUERY_KIND,
                address: 1,
                slot: 0,
                group: 9,
                index: 4,
                selector: 0,
                echo: [0, 0],
                payload: Vec::new(),
            });
            let reply = Frame {
                kind: zac009_protocol::READ_KIND,
                address: request.address,
                slot: request.slot,
                group: request.group,
                index: request.index,
                selector: request.selector,
                echo: request.echo,
                payload: b"MLPH-EV9.99".to_vec(),
            };
            self.queued = reply
                .encode_reports()
                .map_err(|e| TransportError::Protocol(e.to_string()))?
                .iter()
                .map(|r| r.to_vec())
                .collect();
        }
        Ok(())
    }
    fn receive(&mut self, _t: Duration) -> Result<Vec<u8>, TransportError> {
        if self.queued.is_empty() {
            Err(TransportError::Timeout)
        } else {
            Ok(self.queued.remove(0))
        }
    }
    fn close(&mut self) -> Result<(), TransportError> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// C ABI smoke (global state; serialized by a static lock within this test)
// ---------------------------------------------------------------------------

static GLOBAL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn c_abi_q1_command_and_state_smoke() {
    let _g = GLOBAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = temp_dir("cabi");
    // Point the global bridge at the temp preset dir via a command? The C ABI
    // has no setter; preset_save over the global would write to the default
    // dir. Instead exercise read paths + a draft edit, and preset_list only.
    let req =
        std::ffi::CString::new(r#"{"command":"connect","args":{"mode":"simulator"}}"#).unwrap();
    let ptr = zac_q1_command_json(req.as_ptr());
    assert!(!ptr.is_null(), "connect returns JSON");
    let text = unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_str()
        .unwrap()
        .to_owned();
    unsafe { zac_q0_free(ptr) };
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["mode"], "simulator");

    let req = std::ffi::CString::new(r#"{"command":"take_snapshot","args":{}}"#).unwrap();
    let ptr = zac_q1_command_json(req.as_ptr());
    assert!(!ptr.is_null());
    let text = unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_str()
        .unwrap()
        .to_owned();
    unsafe { zac_q0_free(ptr) };
    assert!(text.contains("\"q1_schema_version\""), "{text}");

    let ptr = zac_q1_state_json();
    assert!(!ptr.is_null());
    let text = unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_str()
        .unwrap()
        .to_owned();
    unsafe { zac_q0_free(ptr) };
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["q1_schema_version"], Q1_SCHEMA_VERSION);
    assert_eq!(v["capabilities"]["real_apply_blocked"], true);

    // Forbidden write over C ABI refused.
    let req = std::ffi::CString::new(r#"{"command":"apply_to_device","args":{}}"#).unwrap();
    let ptr = zac_q1_command_json(req.as_ptr());
    assert!(!ptr.is_null());
    let text = unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_str()
        .unwrap()
        .to_owned();
    unsafe { zac_q0_free(ptr) };
    assert!(text.contains("E_H2_NOT_REQUESTED"), "{text}");

    // Null request -> structured JSON, no crash.
    let ptr = zac_q1_command_json(std::ptr::null());
    assert!(!ptr.is_null());
    unsafe { zac_q0_free(ptr) };
    let _ = std::fs::remove_dir_all(&dir);
    let _ = default_qt_preset_dir();
}

#[test]
fn raw_roundtrip_preserves_unknown_bytes() {
    // Editing supported fields must preserve every unknown byte exactly:
    // validate by decoding draft bytes via core-equivalent roundtrip:
    // snapshot raw == draft raw outside edited words.
    let mut state = BridgeState::new();
    let (_s, _r) = connect_snapshot(&mut state);
    let st0 = cmd(&mut state, "get_state", json!({}));
    let snap_h1_peq = channel_of(&st0, "H1")["peq"].clone();
    // Edit a few fields across records on H1.
    assert_eq!(
        cmd(
            &mut state,
            "set_peq_band",
            json!({"channel": "H1", "band": 7, "gain_db": -3.0, "freq_hz": 250})
        )["ok"],
        true
    );
    assert_eq!(
        cmd(
            &mut state,
            "set_output",
            json!({"channel": "H1", "gain_db": -3.0})
        )["ok"],
        true
    );
    assert_eq!(
        cmd(
            &mut state,
            "set_crossover_freq",
            json!({"channel": "H1", "hpf_freq_hz": 40})
        )["ok"],
        true
    );
    let st = cmd(&mut state, "get_state", json!({}));
    // Untouched bands identical to snapshot (raw roundtrip, no normalisation).
    for band in [0_usize, 1, 31 - 1] {
        assert_eq!(
            draft_channel_of(&st, "H1")["peq"][band],
            snap_h1_peq[band],
            "band {band} preserved"
        );
    }
    // Edited band differs only where expected.
    assert_eq!(draft_channel_of(&st, "H1")["peq"][7]["freq_hz"], 250);
    // Unknown records remain unsupported/read-only in JSON.
    assert_eq!(
        draft_channel_of(&st, "H1")["unknown_records_status"],
        "unsupported"
    );
    // Dirty summary names the touched fields.
    let dirty = draft_dirty_fields(&st, "H1");
    assert!(dirty.iter().any(|f| f.contains("peq[7]")), "{dirty:?}");
    assert!(dirty.iter().any(|f| f.contains("output")), "{dirty:?}");
    assert!(dirty.iter().any(|f| f.contains("crossover")), "{dirty:?}");
    assert!(
        !dirty.iter().any(|f| f.contains("unknown_tail")),
        "{dirty:?}"
    );
}

fn draft_dirty_fields(doc: &Value, channel: &str) -> Vec<String> {
    let per = doc["draft"]["per_channel_changed_fields"]
        .as_array()
        .expect("per-channel");
    let entry = per
        .iter()
        .find(|e| e["channel"] == channel)
        .expect("channel entry");
    entry["changed_fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect()
}

// ---------------------------------------------------------------------------
// Q1-07 regression tests (High-1/High-2, Medium-1/Medium-2, L1)
// ---------------------------------------------------------------------------

#[test]
fn missing_and_zero_generation_refused_for_every_mutating_command() {
    // Q1-07 High-1: absent and explicit-zero expected_generation are
    // refused with E_MISSING_GENERATION on EVERY mutating command; reads
    // stay unaffected.
    let mut state = BridgeState::new();
    let (snap, _rec) = connect_snapshot(&mut state);
    let generation = snap["snapshot_generation"].as_u64().unwrap();
    for command in MUTATING_COMMANDS {
        let e = cmd_raw(
            &mut state,
            command,
            json!({"channel": "H1", "band": 0, "gain_db": 1.0}),
        );
        assert_eq!(
            err_code(&e),
            "E_MISSING_GENERATION",
            "{command} absent: {e}"
        );
        let mut args = json!({"channel": "H1", "band": 0, "gain_db": 1.0});
        args["expected_generation"] = json!(0);
        let e = cmd_raw(&mut state, command, args);
        assert_eq!(err_code(&e), "E_MISSING_GENERATION", "{command} zero: {e}");
        let mut args = json!({"channel": "H1", "band": 0, "gain_db": 1.0});
        args["expected_generation"] = json!(generation + 500);
        let e = cmd_raw(&mut state, command, args);
        assert_eq!(err_code(&e), "E_STALE_GENERATION", "{command} stale: {e}");
    }
    // Reads are unaffected by absent generation.
    for command in [
        "get_state",
        "preset_list",
        "measurement_list",
        "get_capabilities",
    ] {
        let r = cmd_raw(&mut state, command, json!({}));
        assert_eq!(r["ok"], true, "read {command}: {r}");
    }
    // Draft untouched by all refused attempts.
    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(st["draft"]["dirty_count"], 0);
}

#[test]
fn q0_refresh_never_mutates_q1_snapshot_or_draft() {
    // Q1-07 High-2: take snapshot -> dirty draft -> Q0 snapshot /
    // diagnostics / channel_response refreshes must leave Q1 snapshot
    // bytes+hash, generation, dirty count and draft bytes unchanged.
    let mut state = BridgeState::new();
    let device_slot2: std::sync::Arc<std::sync::Mutex<Option<SimulatorDevice>>> =
        std::sync::Arc::new(std::sync::Mutex::new(None));
    {
        let slot = device_slot2.clone();
        connect_simulator_with(&mut state, |device| {
            *slot.lock().unwrap() = Some(device.clone());
            SimulatorTransport::new(device)
        });
    }
    let mut device = device_slot2.lock().unwrap().clone().expect("device");
    let snap = cmd(&mut state, "take_snapshot", json!({}));
    assert_eq!(snap["ok"], true, "{snap}");
    let generation = snap["snapshot_generation"].as_u64().unwrap();
    let snap_hash = snap["snapshot"]["bank04_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    // Dirty the draft.
    let r = cmd(
        &mut state,
        "set_peq_band",
        json!({"channel": "H1", "band": 0, "gain_db": 3.0}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let draft_hash = r["draft"]["bank04_sha256"].as_str().unwrap().to_owned();
    let dirty = r["draft"]["dirty_count"].as_u64().unwrap();
    assert!(dirty > 0);

    // Mutate the LIVE simulator device behind the bridge (an A1 write
    // frame straight to the device, as a device-side change would look):
    // H1 block 0 gain word changes on the device only.
    {
        let mut block = device.read_bank4_block(0).expect("block");
        block[2] ^= 0xFF;
        let frame = Frame::new(WRITE_KIND, 1, 0, 4, 0, 0, [0, 0], block[0..8].to_vec())
            .expect("write frame");
        let _replies = device.dispatch_frame(&frame);
    }

    // Q0 refresh paths (each re-reads the device):
    let _q0snap = state.snapshot_json();
    let _diag = state.diagnostics_json();
    let _resp = cmd(&mut state, "channel_response", json!({"channel": "H1"}));

    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(
        st["snapshot_generation"].as_u64().unwrap(),
        generation,
        "generation frozen"
    );
    assert_eq!(
        st["snapshot"]["bank04_sha256"].as_str().unwrap(),
        snap_hash,
        "snapshot frozen"
    );
    assert_eq!(
        st["draft"]["bank04_sha256"].as_str().unwrap(),
        draft_hash,
        "draft frozen"
    );
    assert_eq!(
        st["draft"]["dirty_count"].as_u64().unwrap(),
        dirty,
        "dirty count stable"
    );
    assert_eq!(
        st["draft"]["source_snapshot_generation"].as_u64().unwrap(),
        generation
    );
}

#[test]
fn preset_id_traversal_refused_everywhere() {
    // Q1-07 Medium-1: traversal-shaped ids are refused by compare/get/
    // load/delete/export/rename/import BEFORE any path join.
    let mut state = BridgeState::new();
    state.q1.set_preset_dir(temp_dir("traversal"));
    let _ = connect_snapshot(&mut state);
    let saved = cmd(
        &mut state,
        "preset_save",
        json!({"name": "Traversal Victim"}),
    );
    assert_eq!(saved["ok"], true, "{saved}");
    let pid = saved["preset_id"].as_str().unwrap().to_owned();

    let bad_ids = [
        "../victim",
        "../../etc/passwd",
        "..\\victim",
        "/absolute/path",
        "a/b",
        "a\\b",
        "with space",
        "dot.name",
        "",
    ];
    for bad in bad_ids {
        for (command, args) in [
            (
                "preset_compare",
                json!({"preset_id_a": bad, "preset_id_b": pid}),
            ),
            (
                "preset_compare",
                json!({"preset_id_a": pid, "preset_id_b": bad}),
            ),
            ("preset_get", json!({"preset_id": bad})),
            ("preset_load", json!({"preset_id": bad})),
            ("preset_delete", json!({"preset_id": bad})),
            ("preset_export", json!({"preset_id": bad})),
            ("preset_rename", json!({"preset_id": bad, "new_name": "X"})),
            (
                "preset_rename",
                json!({"preset_id": pid, "new_name": "X", "new_preset_id": bad}),
            ),
        ] {
            // cmd() injects the current generation for mutating commands
            // so the ID validation (not the generation guard) is exercised.
            let r = cmd(&mut state, command, args);
            assert_eq!(r["ok"], false, "{command} bad={bad:?}: {r}");
            assert_eq!(err_code(&r), "E_VALIDATION", "{command} bad={bad:?}: {r}");
        }
    }
    // Null byte in id (JSON string with \u0000) refused too.
    let r = cmd_raw(&mut state, "preset_get", json!({"preset_id": "a\u{0}b"}));
    assert_eq!(err_code(&r), "E_VALIDATION", "{r}");
    // preset_import target id traversal refused (generation comes from cmd).
    let exp = cmd(&mut state, "preset_export", json!({"preset_id": pid}));
    assert_eq!(exp["ok"], true, "{exp}");
    let content = exp["export_json"].as_str().unwrap();
    let r = cmd(
        &mut state,
        "preset_import",
        json!({"content": content, "preset_id": "../evil"}),
    );
    assert_eq!(err_code(&r), "E_VALIDATION", "{r}");
    // Victim preset untouched (no delete/rename slipped through).
    assert_eq!(
        cmd(&mut state, "preset_get", json!({"preset_id": pid}))["ok"],
        true
    );
}

#[test]
fn validated_file_io_commands_enforce_path_policy() {
    // Q1-07 Medium-2: read/write/validate go through Rust path validation.
    let mut state = BridgeState::new();
    let dir = temp_dir("fileio");
    let file = dir.join("note.json");
    std::fs::write(&file, "{\"hello\":true}").unwrap();

    let r = cmd(
        &mut state,
        "read_file_text",
        json!({"path": file.to_str().unwrap()}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["content"], "{\"hello\":true}");

    // Relative path refused.
    let r = cmd(&mut state, "read_file_text", json!({"path": "note.json"}));
    assert_eq!(err_code(&r), "E_VALIDATION", "{r}");
    // Directory refused (not a regular file).
    let r = cmd(
        &mut state,
        "read_file_text",
        json!({"path": dir.to_str().unwrap()}),
    );
    assert_eq!(r["ok"], false, "{r}");
    // Symlink refused.
    #[cfg(unix)]
    {
        let link = dir.join("link.json");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let r = cmd(
            &mut state,
            "read_file_text",
            json!({"path": link.to_str().unwrap()}),
        );
        assert_eq!(r["ok"], false, "symlink read must refuse: {r}");
        let r = cmd(
            &mut state,
            "write_file_text",
            json!({"path": link.to_str().unwrap(), "content": "x", "overwrite": true}),
        );
        assert_eq!(r["ok"], false, "symlink write must refuse: {r}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"hello\":true}");
    }
    // Write new file; overwrite needs the explicit flag.
    let out = dir.join("out.json");
    let r = cmd(
        &mut state,
        "write_file_text",
        json!({"path": out.to_str().unwrap(), "content": "abc"}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let r = cmd(
        &mut state,
        "write_file_text",
        json!({"path": out.to_str().unwrap(), "content": "def"}),
    );
    assert_eq!(err_code(&r), "E_EXISTS", "{r}");
    let r = cmd(
        &mut state,
        "write_file_text",
        json!({"path": out.to_str().unwrap(), "content": "def", "overwrite": true}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "def");
    // Unsafe name / nonexistent parent refused.
    let r = cmd(
        &mut state,
        "write_file_text",
        json!({"path": dir.join(".hidden").to_str().unwrap(), "content": "x"}),
    );
    assert_eq!(err_code(&r), "E_VALIDATION", "{r}");
    let r = cmd(
        &mut state,
        "validate_path",
        json!({"path": "relative.json"}),
    );
    assert_eq!(err_code(&r), "E_VALIDATION", "{r}");
    let r = cmd(
        &mut state,
        "validate_path",
        json!({"path": out.to_str().unwrap()}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Q1-09 regression tests (R2-1 fresh-launch generation-0)
// ---------------------------------------------------------------------------

#[test]
fn fresh_state_generation_zero_offline_flows_succeed() {
    // Q1-09 R2-1: a fresh BridgeState (generation 0, never connected) must
    // accept absent/zero expected_generation for the documented offline
    // mutating flows, and refuse any nonzero mismatch as stale. Driven
    // through the production-shaped helper (cmd injects the current
    // generation, which is 0 here; cmd_raw proves explicit absent/zero).
    //
    // preset_save requires a connected snapshot by design, so first save
    // a preset from a connected state, then prove the offline flows on a
    // BRAND-NEW BridgeState over the same dir (no connect/disconnect).
    let dir = temp_dir("fresh-gen0");
    let export_text = {
        let mut seed = BridgeState::new();
        seed.q1.set_preset_dir(dir.clone());
        let _ = connect_snapshot(&mut seed);
        let saved = cmd(&mut seed, "preset_save", json!({"name": "Fresh Seed"}));
        assert_eq!(saved["ok"], true, "{saved}");
        let pid = saved["preset_id"].as_str().unwrap().to_owned();
        let exp = cmd(&mut seed, "preset_export", json!({"preset_id": pid}));
        assert_eq!(exp["ok"], true, "{exp}");
        exp["export_json"].as_str().unwrap().to_owned()
    };

    let mut state = BridgeState::new();
    state.q1.set_preset_dir(dir.clone());
    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(st["snapshot_generation"], 0, "fresh generation: {st}");

    // preset_load offline at generation 0: absent, explicit zero, and the
    // production-shaped helper (injects current 0). Lands in a draft.
    let loaded = cmd_raw(
        &mut state,
        "preset_load",
        json!({"preset_id": "fresh-seed"}),
    );
    assert_eq!(loaded["ok"], true, "absent-gen load: {loaded}");
    assert_eq!(loaded["loaded_into"], "draft");
    assert_eq!(
        loaded["state"]["draft"]["source_snapshot_generation"], 0,
        "offline draft source generation: {loaded}"
    );
    let loaded = cmd_raw(
        &mut state,
        "preset_load",
        json!({"preset_id": "fresh-seed", "expected_generation": 0}),
    );
    assert_eq!(loaded["ok"], true, "zero-gen load: {loaded}");
    let loaded = cmd(
        &mut state,
        "preset_load",
        json!({"preset_id": "fresh-seed"}),
    );
    assert_eq!(loaded["ok"], true, "helper load: {loaded}");

    // Nonzero wrong expected at generation 0 is STALE (not accepted).
    let e = cmd_raw(
        &mut state,
        "preset_load",
        json!({"preset_id": "fresh-seed", "expected_generation": 99}),
    );
    assert_eq!(err_code(&e), "E_STALE_GENERATION", "{e}");

    // measurement_demo + measurement_import_csv offline at generation 0.
    let demo = cmd_raw(&mut state, "measurement_demo", json!({}));
    assert_eq!(demo["ok"], true, "absent-gen demo: {demo}");
    assert!(demo["demo_label"].as_str().unwrap().contains("DEMO"));
    let csv = "# source: fresh-import\nfrequency_hz,magnitude_db\n20,1.0\n100,2.0\n1000,0.0\n";
    let imp = cmd_raw(
        &mut state,
        "measurement_import_csv",
        json!({"content": csv, "channel_label": "H1"}),
    );
    assert_eq!(imp["ok"], true, "absent-gen import_csv: {imp}");

    // preset_import offline at generation 0 (fresh id, same content).
    let pimp = cmd_raw(
        &mut state,
        "preset_import",
        json!({"content": export_text, "preset_id": "fresh-imported"}),
    );
    assert_eq!(pimp["ok"], true, "absent-gen preset_import: {pimp}");
    assert_eq!(pimp["preset_id"], "fresh-imported");

    // Generation is STILL 0: offline flows never bump it, and the offline
    // draft has no snapshot, so dirty stays 0 (no snapshot to diff).
    let st = cmd(&mut state, "get_state", json!({}));
    assert_eq!(
        st["snapshot_generation"], 0,
        "offline flows keep gen 0: {st}"
    );
    assert_eq!(st["draft"]["dirty_count"], 0);

    // Connect after an offline-loaded draft: connect clears the session
    // (incl. the offline draft) and bumps generation to >= 1; strict
    // absent/zero refusal applies from then on.
    let snap = {
        state.q1_command(&json!({"command": "connect", "args": {"mode": "simulator"}}));
        let s = cmd(&mut state, "take_snapshot", json!({}));
        assert_eq!(s["ok"], true, "take_snapshot after offline draft: {s}");
        s
    };
    let cur_gen = snap["snapshot_generation"].as_u64().unwrap();
    assert!(cur_gen >= 1);
    for command in ["preset_load", "measurement_demo"] {
        let mut args = json!({"preset_id": "fresh-seed"});
        if command == "measurement_demo" {
            args = json!({});
        }
        let e = cmd_raw(&mut state, command, args.clone());
        assert_eq!(
            err_code(&e),
            "E_MISSING_GENERATION",
            "{command} absent after connect: {e}"
        );
        args["expected_generation"] = json!(0);
        let e = cmd_raw(&mut state, command, args.clone());
        assert_eq!(
            err_code(&e),
            "E_MISSING_GENERATION",
            "{command} zero after connect: {e}"
        );
        args["expected_generation"] = json!(cur_gen + 500);
        let e = cmd_raw(&mut state, command, args);
        assert_eq!(
            err_code(&e),
            "E_STALE_GENERATION",
            "{command} stale after connect: {e}"
        );
    }
    // Untouched by refused attempts; disconnect -> gen >= 1 strict too.
    state.disconnect();
    let st2 = cmd(&mut state, "get_state", json!({}));
    assert!(st2["snapshot_generation"].as_u64().unwrap() >= 1);
    let e = cmd_raw(
        &mut state,
        "preset_load",
        json!({"preset_id": "fresh-seed"}),
    );
    assert_eq!(err_code(&e), "E_MISSING_GENERATION", "{e}");

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Q1-12 regression tests (QML->Rust argument mismatches: Rename, Compare)
// ---------------------------------------------------------------------------

#[test]
fn preset_compare_reserved_snapshot_and_draft_refs() {
    // Q1-12: QML sends preset_compare {preset_id_a, preset_id_b:"snapshot"}.
    // The reserved id must resolve to the live snapshot model (not a
    // snapshot.json file), "draft" to the live draft, offline must refuse
    // explicitly, traversal must stay refused, and generation is not
    // consulted (read-only). preset-vs-preset stays intact.
    let dir = temp_dir("compare-reserved");
    let mut state = BridgeState::new();
    state.q1.set_preset_dir(dir.clone());
    let (_snap, recorder) = connect_snapshot(&mut state);

    // Save a snapshot preset, then dirty the draft.
    let saved = cmd(&mut state, "preset_save", json!({"name": "Compare Seed"}));
    assert_eq!(saved["ok"], true, "{saved}");
    let pid = saved["preset_id"].as_str().unwrap().to_owned();
    // Simulator default may already have H1 disabled; flip gain instead so
    // the draft provably differs whatever the fixture default is.
    let edited = cmd(
        &mut state,
        "set_output",
        json!({"channel": "H1", "gain_db": -3.0}),
    );
    assert_eq!(edited["ok"], true, "{edited}");

    // preset vs snapshot: equal (preset saved the snapshot).
    let cmp = cmd_raw(
        &mut state,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "snapshot"}),
    );
    assert_eq!(cmp["ok"], true, "{cmp}");
    assert_eq!(cmp["reference_b"], "snapshot");
    assert_eq!(cmp["bank04_equal"], true, "{cmp}");
    assert_eq!(cmp["globals_equal"], true, "{cmp}");
    assert!(
        cmp["channels"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["equal"] == true)
    );

    // preset vs draft: differs on H1 output.gain.
    let cmpd = cmd_raw(
        &mut state,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "draft"}),
    );
    assert_eq!(cmpd["ok"], true, "{cmpd}");
    assert_eq!(cmpd["reference_b"], "draft");
    assert_eq!(cmpd["bank04_equal"], false, "{cmpd}");
    let h1 = cmpd["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["channel"] == "H1")
        .expect("H1 row");
    assert_eq!(h1["equal"], false, "{h1}");
    assert!(
        h1["changed_fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "output.gain")
    );

    // snapshot vs draft (both reserved): same H1 diff.
    let cmpsd = cmd_raw(
        &mut state,
        "preset_compare",
        json!({"preset_id_a": "snapshot", "preset_id_b": "draft"}),
    );
    assert_eq!(cmpsd["ok"], true, "{cmpsd}");
    assert_eq!(cmpsd["bank04_equal"], false, "{cmpsd}");

    // preset vs preset unchanged.
    let exp = cmd(&mut state, "preset_export", json!({"preset_id": pid}));
    assert_eq!(exp["ok"], true, "{exp}");
    let imp2 = cmd(
        &mut state,
        "preset_import",
        json!({"content": exp["export_json"].as_str().unwrap(), "preset_id": "compare-copy"}),
    );
    assert_eq!(imp2["ok"], true, "{imp2}");
    let cmpp = cmd_raw(
        &mut state,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "compare-copy"}),
    );
    assert_eq!(cmpp["ok"], true, "{cmpp}");
    assert_eq!(cmpp["reference_a"], "preset");
    assert_eq!(cmpp["bank04_equal"], true, "{cmpp}");

    // Traversal still refused before any reserved/file resolution.
    for bad in ["../victim", "a/b"] {
        let r = cmd_raw(
            &mut state,
            "preset_compare",
            json!({"preset_id_a": pid, "preset_id_b": bad}),
        );
        assert_eq!(err_code(&r), "E_VALIDATION", "bad={bad:?}: {r}");
    }

    // Generation independence: a stale expectation is simply ignored.
    let generation =
        state.q1_command(&json!({"command": "get_state", "args": {}}))["snapshot_generation"]
            .as_u64()
            .unwrap();
    let stale = cmd_raw(
        &mut state,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "snapshot",
                "expected_generation": generation + 99}),
    );
    assert_eq!(stale["ok"], true, "{stale}");

    // Compare mutated nothing: draft still dirty, generation unchanged.
    let st = cmd_raw(&mut state, "get_state", json!({}));
    assert_eq!(st["snapshot_generation"].as_u64().unwrap(), generation);
    assert!(st["draft"]["dirty_count"].as_u64().unwrap() > 0, "{st}");

    // Offline/never-connected: explicit refusals, no simulator/draft fallback.
    let mut fresh = BridgeState::new();
    fresh.q1.set_preset_dir(dir.clone());
    let off = cmd_raw(
        &mut fresh,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "snapshot"}),
    );
    assert_eq!(err_code(&off), "E_NO_SNAPSHOT", "{off}");
    let offd = cmd_raw(
        &mut fresh,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "draft"}),
    );
    assert_eq!(err_code(&offd), "E_NO_DRAFT", "{offd}");
    // A preset literally named "snapshot" is shadowed for compare only.
    let shadow_save = {
        let exp = cmd(&mut fresh, "preset_export", json!({"preset_id": pid}));
        assert_eq!(exp["ok"], true, "{exp}");
        let r = cmd(
            &mut fresh,
            "preset_import",
            json!({"content": exp["export_json"].as_str().unwrap(),
                   "preset_id": "snapshot", "overwrite": true}),
        );
        assert_eq!(r["ok"], true, "{r}");
        r
    };
    assert_eq!(shadow_save["ok"], true);
    let still = cmd_raw(
        &mut fresh,
        "preset_compare",
        json!({"preset_id_a": pid, "preset_id_b": "snapshot"}),
    );
    assert_eq!(err_code(&still), "E_NO_SNAPSHOT", "{still}");

    assert_zero_a1(&recorder.frames(), "preset_compare_reserved");
    let _ = std::fs::remove_dir_all(&dir);
}
