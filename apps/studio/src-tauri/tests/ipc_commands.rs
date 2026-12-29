//! Real Tauri IPC/command-layer tests over the mock runtime.
//!
//! These tests build the actual registered `generate_handler!` app with the
//! managed `StudioService` and the in-memory simulator, then invoke commands
//! through `tauri::test::get_ipc_response` (real command argument
//! deserialization + serialization path). Faults are injected into the test
//! service only to prove fault/partial/unknown accounting crosses the real IPC
//! boundary; no hardware or network path exists.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tauri::Manager;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use zac_studio_lib::service::StudioService;
use zac009_simulator::{FaultKind, FaultParams, FaultTarget};

static UNIQUE: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let counter = UNIQUE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "zac-studio-ipc-{tag}-{}-{nanos}-{counter}",
        std::process::id()
    ))
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

struct Harness {
    app: tauri::App<MockRuntime>,
    window: tauri::WebviewWindow<MockRuntime>,
    preset_dir: PathBuf,
}

impl Harness {
    fn from_service(preset_dir: PathBuf, service: StudioService) -> Self {
        let app = zac_studio_lib::register_commands(mock_builder())
            .manage(service)
            .build(mock_context(noop_assets()))
            .expect("build mock Tauri app");
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("build mock webview window");
        Self {
            app,
            window,
            preset_dir,
        }
    }

    fn new(tag: &str) -> Self {
        let preset_dir = unique_temp_dir(tag);
        let service = StudioService::with_preset_dir(&preset_dir);
        Self::from_service(preset_dir, service)
    }

    fn service(&self) -> tauri::State<'_, StudioService> {
        self.app.state::<StudioService>()
    }

    fn invoke(&self, cmd: &str, args: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: cmd.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().expect("valid invoke url"),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        get_ipc_response(&self.window, request)
            .map(|body| body.deserialize::<Value>().expect("success JSON body"))
    }

    fn invoke_ok(&self, cmd: &str, args: Value) -> Value {
        match self.invoke(cmd, args) {
            Ok(value) => value,
            Err(error) => panic!("command {cmd} failed over IPC: {error}"),
        }
    }

    fn invoke_err(&self, cmd: &str, args: Value) -> Value {
        match self.invoke(cmd, args) {
            Ok(value) => panic!("command {cmd} unexpectedly succeeded over IPC: {value}"),
            Err(error) => error,
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        cleanup(&self.preset_dir);
    }
}

fn h3_gain_plan_args(gain_raw: u16) -> Value {
    json!({
        "request": {
            "channel": "H3",
            "changes": {
                "peqBands": [{"band": 17, "gainRaw": gain_raw}]
            }
        }
    })
}

#[test]
fn ipc_command_layer_connection_plan_execute_verify_restore_flow() {
    let harness = Harness::new("flow");
    let service = harness.service();

    // studio_connection through real IPC.
    let connection = harness.invoke_ok("studio_connection", json!({}));
    assert_eq!(connection["ok"], json!(true));
    assert_eq!(connection["simulated"], json!(true));
    assert_eq!(connection["readOnly"], json!(true));
    assert_eq!(connection["fixtureSource"], json!("default-export-01"));
    assert_eq!(connection["device"]["identity"], json!("0483:5750"));
    assert_eq!(connection["device"]["firmware"], json!("MLPH-EV1.03"));
    assert_eq!(connection["device"]["mode"], Value::Null);
    assert_eq!(
        connection["verification"]["persistedVerified"],
        json!(false)
    );

    // studio_read_channel and studio_overview through IPC.
    let channel = harness.invoke_ok("studio_read_channel", json!({"channel": "H1"}));
    assert_eq!(channel["channel"], json!("H1"));
    assert_eq!(channel["simulated"], json!(true));
    let overview = harness.invoke_ok("studio_overview", json!({}));
    assert_eq!(overview["channels"].as_array().map(Vec::len), Some(10));

    // studio_diagnostics / trace / export through IPC (zero writes).
    let counts_before = service.simulator_frame_counts().expect("frame counts");
    let diagnostics = harness.invoke_ok("studio_diagnostics", json!({}));
    assert_eq!(diagnostics["serviceReady"], json!(true));
    let trace = harness.invoke_ok("studio_diagnostics_trace", json!({}));
    assert_eq!(trace["ok"], json!(true));
    assert_eq!(trace["readOnly"], json!(true));
    assert!(
        trace["operationHistory"]
            .as_array()
            .is_some_and(|entries| !entries.is_empty())
    );
    let export = harness.invoke_ok("studio_diagnostics_export", json!({}));
    assert_eq!(export["ok"], json!(true));
    assert_eq!(export["readOnly"], json!(true));
    assert_eq!(export["mimeType"], json!("application/json"));
    let export_text = export["content"]
        .as_str()
        .expect("export content")
        .to_owned();
    let export_bundle: Value = serde_json::from_str(&export_text).expect("bundle JSON");
    assert_eq!(
        export_bundle["schema"],
        json!("zac-studio-diagnostics-export/1")
    );
    assert_eq!(export_bundle["safety"]["persistedVerified"], json!(false));
    assert!(!export_text.contains("/home/"));
    assert!(!export_text.contains("src-tauri"));
    let counts_after_diagnostics = service.simulator_frame_counts().expect("frame counts");
    assert_eq!(
        counts_after_diagnostics, counts_before,
        "diagnostics/trace/export send zero A1/A2 frames"
    );

    // Snapshot capture through IPC.
    let snapshot = harness.invoke_ok("studio_snapshot_capture", json!({}));
    let snapshot_id = snapshot["snapshotId"]
        .as_str()
        .expect("snapshot id")
        .to_owned();
    assert_eq!(snapshot["simulated"], json!(true));

    // Dry-run studio_plan_apply: zero writes.
    let counts_before_plan = service.simulator_frame_counts().expect("frame counts");
    let plan = harness.invoke_ok("studio_plan_apply", h3_gain_plan_args(593));
    assert_eq!(plan["planKind"], json!("apply"));
    assert_eq!(plan["approvedToApply"], json!(true));
    assert_eq!(plan["writesAttempted"], json!(0));
    assert_eq!(plan["writesPerformed"], json!(false));
    assert_eq!(plan["a1Frames"], json!(0));
    assert_eq!(plan["performsWrites"], json!(false));
    let plan_id = plan["planId"].as_str().expect("plan id").to_owned();
    assert_eq!(
        service.simulator_frame_counts().expect("frame counts").0,
        counts_before_plan.0,
        "dry-run planning sends zero A1 frames"
    );

    // Missing confirmation over IPC => structured zero-write error.
    let missing = harness.invoke_err(
        "studio_execute_plan",
        json!({"request": {"planId": plan_id}}),
    );
    assert_eq!(missing["code"], json!("confirmation_required"));
    assert_eq!(
        service.simulator_frame_counts().expect("frame counts").0,
        counts_before_plan.0,
        "missing confirmation sends zero A1 frames"
    );

    // Mismatched confirmation over IPC.
    let mismatch = harness.invoke_err(
        "studio_execute_plan",
        json!({"request": {"planId": plan_id, "confirmPlanId": "wrong-plan"}}),
    );
    assert_eq!(mismatch["code"], json!("confirmation_mismatch"));

    // Wrong command (restore executes apply plan) => wrong_plan_kind.
    let wrong_kind = harness.invoke_err(
        "studio_execute_restore",
        json!({"request": {"planId": plan_id, "confirmPlanId": plan_id}}),
    );
    assert_eq!(wrong_kind["code"], json!("wrong_plan_kind"));

    // Explicit confirmed apply executes exactly one A1 write and readback.
    let applied = harness.invoke_ok(
        "studio_execute_plan",
        json!({"request": {"planId": plan_id, "confirmPlanId": plan_id}}),
    );
    assert_eq!(applied["ok"], json!(true));
    assert_eq!(applied["planKind"], json!("apply"));
    assert_eq!(applied["result"], json!("applied"));
    assert_eq!(applied["writesAttempted"], json!(1));
    assert_eq!(applied["writesPerformed"], json!(true));
    assert_eq!(applied["a1Frames"], json!(1));
    assert_eq!(applied["stateMutated"], json!(true));
    assert_eq!(applied["verification"]["ackReceived"], json!(true));
    assert_eq!(applied["verification"]["readbackMatches"], json!(true));
    assert_eq!(applied["verification"]["persistedVerified"], json!(false));
    assert_eq!(
        applied["warnings"][0],
        json!(
            "Simulator apply mutates only in-memory live RAM; EEPROM persistence and DSP audio effect are not verified."
        )
    );
    let backup_id = applied["backupSnapshotId"]
        .as_str()
        .expect("backup id")
        .to_owned();

    // Replay is rejected without another write.
    let replay = harness.invoke_err(
        "studio_execute_plan",
        json!({"request": {"planId": plan_id, "confirmPlanId": plan_id}}),
    );
    assert_eq!(replay["code"], json!("plan_already_used"));

    // Verify against plan target over IPC: read-only match.
    let counts_before_verify = service.simulator_frame_counts().expect("frame counts");
    let verify_plan = harness.invoke_ok(
        "studio_verify_state",
        json!({"request": {"planId": plan_id}}),
    );
    assert_eq!(verify_plan["matched"], json!(true));
    assert_eq!(verify_plan["a1Frames"], json!(0));
    assert_eq!(verify_plan["writesPerformed"], json!(false));
    assert_eq!(verify_plan["stateMutated"], json!(false));
    assert_eq!(verify_plan["verification"]["ackReceived"], json!(false));
    assert_eq!(verify_plan["verification"]["readbackMatches"], json!(true));
    assert_eq!(
        service.simulator_frame_counts().expect("frame counts").0,
        counts_before_verify.0
    );

    // Verify against original snapshot over IPC: read-only mismatch.
    let verify_snapshot = harness.invoke_ok(
        "studio_verify_state",
        json!({"request": {"snapshotId": snapshot_id}}),
    );
    assert_eq!(verify_snapshot["matched"], json!(false));
    assert_eq!(verify_snapshot["mismatchedRecords"], json!(1));
    assert_eq!(verify_snapshot["a1Frames"], json!(0));

    // Dry-run restore plan over IPC: zero writes.
    let counts_before_restore_plan = service.simulator_frame_counts().expect("frame counts");
    let restore_plan = harness.invoke_ok(
        "studio_plan_restore",
        json!({"request": {"snapshotId": backup_id}}),
    );
    assert_eq!(restore_plan["planKind"], json!("restore"));
    assert_eq!(restore_plan["approvedToApply"], json!(true));
    assert_eq!(restore_plan["a1Frames"], json!(0));
    assert_eq!(restore_plan["writesPerformed"], json!(false));
    let restore_plan_id = restore_plan["planId"]
        .as_str()
        .expect("restore plan id")
        .to_owned();
    assert_eq!(
        service.simulator_frame_counts().expect("frame counts").0,
        counts_before_restore_plan.0
    );

    // Separate explicit restore confirmation + execution over IPC.
    let restored = harness.invoke_ok(
        "studio_execute_restore",
        json!({"request": {"planId": restore_plan_id, "confirmPlanId": restore_plan_id}}),
    );
    assert_eq!(restored["ok"], json!(true));
    assert_eq!(restored["planKind"], json!("restore"));
    assert_eq!(restored["result"], json!("restored"));
    assert_eq!(restored["a1Frames"], json!(1));
    assert_eq!(
        restored["warnings"][0],
        json!(
            "Simulator restore mutates only in-memory live RAM; EEPROM persistence and DSP audio effect are not verified."
        )
    );

    // Final verify against original snapshot matches restored state.
    let verify_restored = harness.invoke_ok(
        "studio_verify_state",
        json!({"request": {"snapshotId": snapshot_id}}),
    );
    assert_eq!(verify_restored["matched"], json!(true));
    assert_eq!(verify_restored["diffs"], json!([]));

    // Trace reflects the whole command-layer history through real IPC.
    let trace_after = harness.invoke_ok("studio_diagnostics_trace", json!({}));
    let history = trace_after["operationHistory"]
        .as_array()
        .expect("history array");
    assert!(history.iter().any(|entry| {
        entry["action"] == json!("execute_plan")
            && entry["result"] == json!("rejected")
            && entry["errorCode"] == json!("confirmation_required")
    }));
    assert!(history.iter().any(|entry| {
        entry["action"] == json!("execute_plan")
            && entry["result"] == json!("applied")
            && entry["a1Frames"] == json!(1)
            && entry["ackReceived"] == json!(true)
            && entry["readbackMatches"] == json!(true)
    }));
    assert!(history.iter().any(|entry| {
        entry["action"] == json!("execute_restore") && entry["result"] == json!("restored")
    }));
    assert!(history.iter().any(|entry| {
        entry["action"] == json!("verify_state") && entry["result"] == json!("mismatch")
    }));
}

#[test]
fn ipc_fault_injection_nack_and_timeout_are_truthful_unknown() {
    // NACK fault on write: ACK is absent, write state unknown, one A1 attempt.
    let harness = Harness::new("nack");
    let service = harness.service();
    let plan = harness.invoke_ok("studio_plan_apply", h3_gain_plan_args(593));
    let plan_id = plan["planId"].as_str().expect("plan id").to_owned();
    service
        .simulator_inject_fault(
            FaultKind::Nack,
            FaultParams::new().with_target(FaultTarget::Write),
        )
        .expect("inject nack");
    let result = harness.invoke_ok(
        "studio_execute_plan",
        json!({"request": {"planId": plan_id, "confirmPlanId": plan_id}}),
    );
    assert_eq!(result["ok"], json!(false));
    assert_eq!(result["result"], json!("unknown_after_write"));
    assert_eq!(result["writesAttempted"], json!(1));
    assert_eq!(result["writesPerformed"], json!(true));
    assert_eq!(result["a1Frames"], json!(1));
    assert_eq!(result["records"][0]["status"], json!("ack_rejected"));
    assert_eq!(result["records"][0]["ackReceived"], json!(false));
    assert_eq!(result["records"][0]["readbackMatches"], json!(false));
    assert_eq!(result["failure"]["code"], json!("ack_rejected"));
    assert_eq!(result["failure"]["writeStateUnknown"], json!(true));
    assert_eq!(result["verification"]["ackReceived"], json!(false));
    assert_eq!(result["verification"]["persistedVerified"], json!(false));
    assert_eq!(
        service.simulator_frame_counts().expect("frame counts").0,
        1,
        "no blind retry: exactly one A1 frame"
    );
    // Trace over IPC records the fault outcome and failure code.
    let trace = harness.invoke_ok("studio_diagnostics_trace", json!({}));
    let history = trace["operationHistory"].as_array().expect("history");
    assert!(history.iter().any(|entry| {
        entry["action"] == json!("execute_plan")
            && entry["result"] == json!("unknown_after_write")
            && entry["errorCode"] == json!("ack_rejected")
            && entry["writesPerformed"] == json!(true)
    }));
    assert!(trace["rawLog"].as_array().is_some_and(|entries| {
        entries
            .iter()
            .any(|entry| entry["direction"] == json!("fault"))
    }));

    // Timeout fault on a fresh harness: unknown_after_write without retry.
    let timeout_harness = Harness::new("timeout");
    let timeout_service = timeout_harness.service();
    let timeout_plan = timeout_harness.invoke_ok("studio_plan_apply", h3_gain_plan_args(591));
    let timeout_plan_id = timeout_plan["planId"]
        .as_str()
        .expect("timeout plan id")
        .to_owned();
    timeout_service
        .simulator_inject_fault(
            FaultKind::Timeout,
            FaultParams::new().with_target(FaultTarget::Write),
        )
        .expect("inject timeout");
    let timeout_result = timeout_harness.invoke_ok(
        "studio_execute_plan",
        json!({"request": {"planId": timeout_plan_id, "confirmPlanId": timeout_plan_id}}),
    );
    assert_eq!(timeout_result["ok"], json!(false));
    assert_eq!(timeout_result["result"], json!("unknown_after_write"));
    assert_eq!(timeout_result["a1Frames"], json!(1));
    assert_eq!(timeout_result["writesPerformed"], json!(true));
    assert_eq!(
        timeout_result["records"][0]["status"],
        json!("write_unknown")
    );
    assert_eq!(
        timeout_result["failure"]["code"],
        json!("write_unknown_after_timeout")
    );
    assert_eq!(timeout_result["failure"]["writeStateUnknown"], json!(true));
    assert_eq!(
        timeout_service
            .simulator_frame_counts()
            .expect("frame counts")
            .0,
        1,
        "no blind retry after timeout"
    );
    assert!(
        timeout_harness.invoke_ok("studio_diagnostics_trace", json!({}))["rawLog"]
            .as_array()
            .is_some_and(|entries| entries
                .iter()
                .any(|entry| entry["note"] == json!("timeout (no reply)")))
    );
}

#[test]
fn ipc_partial_apply_reports_partial_and_restore_recovers_over_ipc() {
    let harness = Harness::new("partial");
    let service = harness.service();
    let before = harness.invoke_ok("studio_snapshot_capture", json!({}));
    let before_id = before["snapshotId"].as_str().expect("before id").to_owned();

    // Two-record plan: H3 bands 16 and 17 gain changes.
    let plan = harness.invoke_ok(
        "studio_plan_apply",
        json!({
            "request": {
                "channel": "H3",
                "changes": {
                    "peqBands": [
                        {"band": 16, "gainRaw": 592},
                        {"band": 17, "gainRaw": 593}
                    ]
                }
            }
        }),
    );
    assert_eq!(plan["writeCount"], json!(2));
    let plan_id = plan["planId"].as_str().expect("plan id").to_owned();

    // First write succeeds, second hits NACK -> partial.
    service
        .simulator_inject_fault(
            FaultKind::Nack,
            FaultParams::new()
                .with_target(FaultTarget::Write)
                .with_skip(1),
        )
        .expect("inject partial fault");
    let partial = harness.invoke_ok(
        "studio_execute_plan",
        json!({"request": {"planId": plan_id, "confirmPlanId": plan_id}}),
    );
    assert_eq!(partial["ok"], json!(false));
    assert_eq!(partial["result"], json!("partial"));
    assert_eq!(partial["writesAttempted"], json!(2));
    assert_eq!(partial["writesPerformed"], json!(true));
    assert_eq!(partial["a1Frames"], json!(2));
    assert_eq!(partial["records"][0]["status"], json!("readback_matched"));
    assert_eq!(partial["records"][0]["ackReceived"], json!(true));
    assert_eq!(partial["records"][0]["readbackMatches"], json!(true));
    assert_eq!(partial["records"][1]["status"], json!("ack_rejected"));
    assert_eq!(partial["records"][1]["ackReceived"], json!(false));
    assert_eq!(partial["failure"]["code"], json!("ack_rejected"));
    assert!(
        partial["warnings"]
            .as_array()
            .is_some_and(|warnings| warnings.iter().any(|warning| warning
                .as_str()
                .is_some_and(|text| text.contains("Partial completion"))))
    );
    assert_eq!(
        service.simulator_frame_counts().expect("frame counts").0,
        2,
        "no automatic retry or rollback after partial fault"
    );
    let backup_id = partial["backupSnapshotId"]
        .as_str()
        .expect("backup id")
        .to_owned();

    // Explicit separate restore plan + confirmation over IPC recovers state.
    let restore_plan = harness.invoke_ok(
        "studio_plan_restore",
        json!({"request": {"snapshotId": backup_id}}),
    );
    assert_eq!(restore_plan["planKind"], json!("restore"));
    assert_eq!(restore_plan["approvedToApply"], json!(true));
    assert_eq!(restore_plan["writeCount"], json!(1));
    let restore_plan_id = restore_plan["planId"]
        .as_str()
        .expect("restore plan id")
        .to_owned();
    let restored = harness.invoke_ok(
        "studio_execute_restore",
        json!({"request": {"planId": restore_plan_id, "confirmPlanId": restore_plan_id}}),
    );
    assert_eq!(restored["ok"], json!(true));
    assert_eq!(restored["result"], json!("restored"));
    assert_eq!(restored["a1Frames"], json!(1));
    assert_eq!(restored["records"].as_array().map(Vec::len), Some(1));
    let verify = harness.invoke_ok(
        "studio_verify_state",
        json!({"request": {"snapshotId": before_id}}),
    );
    assert_eq!(verify["matched"], json!(true));
    assert_eq!(verify["diffs"], json!([]));
}

#[test]
fn ipc_preset_load_snapshot_restore_flow_across_service_restart() {
    // First "app session": apply a change, save it as a persisted preset.
    let first_preset_dir = unique_temp_dir("ipc-cross-session");
    let preset_id = {
        let service = StudioService::with_preset_dir(&first_preset_dir);
        let app = zac_studio_lib::register_commands(mock_builder())
            .manage(service)
            .build(mock_context(noop_assets()))
            .expect("build mock app 1");
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("build window 1");
        let invoke = |cmd: &str, args: Value| {
            let request = InvokeRequest {
                cmd: cmd.to_owned(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().expect("url"),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_owned(),
            };
            get_ipc_response(&window, request)
                .map(|body| body.deserialize::<Value>().expect("json"))
                .unwrap_or_else(|error| panic!("{cmd} failed: {error}"))
        };
        let plan = invoke("studio_plan_apply", h3_gain_plan_args(593));
        let plan_id = plan["planId"].as_str().expect("plan id").to_owned();
        let applied = invoke(
            "studio_execute_plan",
            json!({"request": {"planId": plan_id, "confirmPlanId": plan_id}}),
        );
        assert_eq!(applied["result"], json!("applied"));
        let saved = invoke(
            "studio_preset_save",
            json!({"request": {"name": "Cross Session Preset"}}),
        );
        assert_eq!(saved["deviceWrite"], json!(false));
        saved["preset"]["presetId"]
            .as_str()
            .expect("preset id")
            .to_owned()
    };

    // Second "app session": new StudioService with the same preset directory.
    let service = StudioService::with_preset_dir(&first_preset_dir);
    let harness = Harness::from_service(first_preset_dir, service);
    let service = harness.service();
    let before_counts = service.simulator_frame_counts().expect("frame counts");
    let loaded = harness.invoke_ok(
        "studio_preset_load_snapshot",
        json!({"request": {"presetId": preset_id}}),
    );
    assert_eq!(loaded["ok"], json!(true));
    assert_eq!(loaded["deviceWrite"], json!(false));
    assert_eq!(loaded["loadedFromPreset"], json!(true));
    assert_eq!(
        loaded["metadata"]["identity"]["firmware"],
        json!("MLPH-EV1.03")
    );
    let snapshot_id = loaded["snapshotId"]
        .as_str()
        .expect("loaded snapshot id")
        .to_owned();
    assert!(snapshot_id.starts_with("snap_"));
    assert_eq!(
        service.simulator_frame_counts().expect("frame counts"),
        before_counts
    );

    // Fresh simulator state differs from the saved 593 preset => approved plan.
    let restore_plan = harness.invoke_ok(
        "studio_plan_restore",
        json!({"request": {"snapshotId": snapshot_id}}),
    );
    assert_eq!(restore_plan["planKind"], json!("restore"));
    assert_eq!(restore_plan["approvedToApply"], json!(true));
    assert_eq!(restore_plan["writeCount"], json!(1));
    let restore_plan_id = restore_plan["planId"]
        .as_str()
        .expect("restore plan id")
        .to_owned();
    let restored = harness.invoke_ok(
        "studio_execute_restore",
        json!({"request": {"planId": restore_plan_id, "confirmPlanId": restore_plan_id}}),
    );
    assert_eq!(restored["ok"], json!(true));
    assert_eq!(restored["result"], json!("restored"));
    assert_eq!(restored["a1Frames"], json!(1));
    let verify = harness.invoke_ok(
        "studio_verify_state",
        json!({"request": {"snapshotId": snapshot_id}}),
    );
    assert_eq!(verify["matched"], json!(true));
}

#[test]
fn ipc_preset_load_snapshot_rejects_corruption_and_unknown_preset() {
    let harness = Harness::new("ipc-preset-errors");
    let unknown = harness.invoke_err(
        "studio_preset_load_snapshot",
        json!({"request": {"presetId": "does_not_exist"}}),
    );
    assert_eq!(unknown["code"], json!("preset_not_found"));
    let invalid = harness.invoke_err(
        "studio_preset_load_snapshot",
        json!({"request": {"presetId": "../escape"}}),
    );
    assert_eq!(invalid["code"], json!("invalid_preset_id"));
    let extra = harness.invoke_err(
        "studio_preset_load_snapshot",
        json!({"request": {"presetId": "valid_id", "path": "/tmp/evil"}}),
    );
    assert_eq!(extra["code"], json!("invalid_request"));
}

#[test]
fn analysis_and_measurement_commands_cross_ipc_with_zero_device_effects() {
    let harness = Harness::new("analysis-ipc");
    let before = harness.service().diagnostics_trace();
    let csv = "# source: synthetic-ipc\nfrequency_hz,magnitude_db\n100,0.5\n200,1.0\n400,2.0\n800,3.5\n1600,2.5\n3200,1.0\n6400,0.3\n10000,0.0\n";
    let imported = harness.invoke_ok(
        "studio_measurement_import_csv",
        json!({"request": {"content": csv, "sourceName": "/home/someone/ipc.csv", "channelLabel": "H1"}}),
    );
    assert_eq!(imported["measurement"]["measurementId"], "m1");
    assert_eq!(imported["measurement"]["sourceName"], "ipc.csv");
    assert_eq!(imported["writesAttempted"], 0);
    assert_eq!(imported["a1Frames"], 0);

    let invalid_field = harness.invoke_err(
        "studio_measurement_import_csv",
        json!({"request": {"content": csv, "path": "/etc/passwd"}}),
    );
    assert_eq!(invalid_field["code"], "invalid_request");

    let preview = harness.invoke_ok(
        "studio_measurement_preview",
        json!({"request": {"measurementId": "m1"}}),
    );
    assert_eq!(preview["preview"]["kind"], "frequency_response");

    let list = harness.invoke_ok("studio_measurement_list", json!({}));
    assert_eq!(list["count"], 1);

    let wav_error = harness.invoke_err(
        "studio_measurement_import_wav",
        json!({"request": {
            "contentBase64": "AAAA",
            "recordingKind": "impulse_response",
            "sourceName": "bad.wav"
        }}),
    );
    assert_eq!(wav_error["code"], "measurement_import_rejected");

    let auto_eq = harness.invoke_ok(
        "studio_auto_eq_propose",
        json!({"request": {
            "channelLabel": "H1",
            "sampleRateHz": 48000.0,
            "measurementIds": ["m1"],
            "target": {
                "source": "global",
                "label": "flat",
                "curve": "per_grid",
                "valuesDb": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
            },
            "gridHz": [100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 10000.0]
        }}),
    );
    assert_eq!(auto_eq["status"], "proposal");
    assert_eq!(auto_eq["autoApply"], false);
    assert_eq!(auto_eq["writesAttempted"], 0);

    let manual = harness.invoke_ok(
        "studio_auto_ta_manual",
        json!({"request": {
            "channels": [
                {"channel": "H1", "distance": 300.0},
                {"channel": "H2", "distance": 100.0}
            ],
            "distanceUnit": "cm"
        }}),
    );
    assert_eq!(manual["status"], "proposal");
    assert_eq!(manual["a1Frames"], 0);

    let acoustic_err = harness.invoke_err(
        "studio_auto_ta_acoustic",
        json!({"request": {
            "referenceMeasurementId": "m1",
            "channels": [{"label": "H1", "measurementIds": ["m1"]}],
            "calibration": {
                "loopbackCalibrated": false,
                "referenceValidated": false,
                "commonClockSession": false,
                "sequentialCapture": false,
                "bluetoothPath": false
            },
            "validation": {
                "clippingDetected": false,
                "lowSnrOrNoiseFloorFailure": false,
                "referenceUnreliable": false,
                "sampleRateMismatchFlagged": false
            }
        }}),
    );
    assert_eq!(acoustic_err["code"], "incompatible_measurement");

    let not_found = harness.invoke_err(
        "studio_measurement_preview",
        json!({"request": {"measurementId": "m404"}}),
    );
    assert_eq!(not_found["code"], "measurement_not_found");

    let deleted = harness.invoke_ok(
        "studio_measurement_delete",
        json!({"request": {"measurementId": "m1"}}),
    );
    assert_eq!(deleted["deletedMeasurementId"], "m1");
    assert_eq!(deleted["remainingCount"], 0);

    let after = harness.service().diagnostics_trace();
    assert_eq!(before.a1_frames_total, after.a1_frames_total);
    assert_eq!(before.a2_frames_total, after.a2_frames_total);
    assert_eq!(before.history_total, after.history_total);
    assert_eq!(before.log_total, after.log_total);
    for value in [&imported, &preview, &list, &auto_eq, &manual, &deleted] {
        let text = serde_json::to_string(value).expect("serialize IPC response");
        assert!(!text.contains("/home/"), "IPC response leaked host path");
        assert!(
            !text.contains("\\Users\\"),
            "IPC response leaked Windows path"
        );
    }
}

#[test]
fn ipc_lifecycle_invalidate_stales_pending_plan_and_history_records_it() {
    let harness = Harness::new("lifecycle");
    let plan = harness.invoke_ok("studio_plan_apply", h3_gain_plan_args(593));
    let plan_id = plan["planId"].as_str().expect("plan id").to_owned();
    assert_eq!(plan["approvedToApply"], json!(true));

    let invalidated = harness.invoke_ok(
        "studio_lifecycle_invalidate",
        json!({"request": {"reason": "hidden"}}),
    );
    assert_eq!(invalidated["ok"], json!(true));
    assert_eq!(invalidated["simulated"], json!(true));
    assert_eq!(invalidated["lifecycleGeneration"], json!(1));
    assert_eq!(invalidated["invalidatedPending"], json!(1));
    assert_eq!(invalidated["writesPerformed"], json!(false));
    assert_eq!(invalidated["a1Frames"], json!(0));
    assert_eq!(invalidated["verification"]["persistedVerified"], json!(false));

    let error = harness.invoke_err(
        "studio_execute_plan",
        json!({"request": {"planId": plan_id, "confirmPlanId": plan_id}}),
    );
    assert_eq!(error["code"], json!("stale_plan"));
    assert_eq!(error["details"]["reason"], json!("lifecycle_invalidated"));

    // Unknown lifecycle reasons are a structured invalid_request over IPC.
    let rejected = harness.invoke_err(
        "studio_lifecycle_invalidate",
        json!({"request": {"reason": "explode"}}),
    );
    assert_eq!(rejected["code"], json!("invalid_request"));
    assert_eq!(
        rejected["details"]["scope"],
        json!("studio_lifecycle_invalidate")
    );

    // Diagnostics trace records the invalidation and the rejected execution.
    let trace = harness.invoke_ok("studio_diagnostics_trace", json!({}));
    let history = trace["operationHistory"]
        .as_array()
        .expect("history array");
    assert!(history.iter().any(|entry| {
        entry["action"] == json!("lifecycle_invalidate")
            && entry["result"] == json!("invalidated")
            && entry["writesPerformed"] == json!(false)
            && entry["a1Frames"] == json!(0)
    }));
    assert!(history.iter().any(|entry| {
        entry["action"] == json!("execute_plan")
            && entry["result"] == json!("rejected")
            && entry["errorCode"] == json!("stale_plan")
    }));

    // A plan built after invalidation executes in the new generation.
    let fresh = harness.invoke_ok("studio_plan_apply", h3_gain_plan_args(593));
    let fresh_id = fresh["planId"].as_str().expect("fresh plan id").to_owned();
    let executed = harness.invoke_ok(
        "studio_execute_plan",
        json!({"request": {"planId": fresh_id, "confirmPlanId": fresh_id}}),
    );
    assert_eq!(executed["ok"], json!(true));
}
