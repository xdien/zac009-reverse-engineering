//! Offline H2 harness tests (emulator only; no `/dev/hidraw`, no real USB).
//!
//! Proves: disarmed runs emit zero A1 frames; every verified matrix case
//! PASSes end-to-end (apply → readback → restore → hash identity); fault
//! drills FAIL closed with rollback and full A1 accounting; unsupported
//! records (r34..r36 / limiter) are refused by core policy before any
//! frame; and the shipped Qt bridge still returns `E_H2_NOT_REQUESTED`
//! for every physical-commit command (guard unchanged).

use serde_json::{Value, json};
use zac009_core::{Session, SessionConfig, validate_record_mutation};
use zac009_h2_harness::arming::HarnessArming;
use zac009_h2_harness::backup::capture_backup;
use zac009_h2_harness::evidence::{HarnessResult, frame_counts};
use zac009_h2_harness::matrix::VERIFIED_PARAMETER_MATRIX;
use zac009_h2_harness::runner::{
    FaultDrill, deterministic_device, run_offline_suite, run_parameter_case,
};
use zac009_protocol::BankGroup;
use zac009_qtbridge::BridgeState;
use zac009_simulator::{SimulatorDevice, SimulatorTransport, sha256_hex};

fn open(device: &SimulatorDevice) -> Session<SimulatorTransport> {
    Session::open(
        SimulatorTransport::new(device.clone()),
        SessionConfig::new(1, std::time::Duration::from_secs(1))
            .with_expected_usb_identity(
                zac009_simulator::SIMULATOR_VENDOR_ID,
                zac009_simulator::SIMULATOR_PRODUCT_ID,
            )
            .allow_writes(),
    )
    .expect("emulator session opens")
}

fn err_code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("<none>")
}

#[test]
fn disarmed_suite_is_blocked_with_zero_a1_frames() {
    let (evidence, _backup, device) = zac009_h2_harness::run_offline_suite_with_arming(
        &HarnessArming::disarmed(),
        "2026-12-31T00:00:00Z",
        "2026-12-31T00:00:01Z",
    )
    .expect("disarmed suite returns evidence");
    assert_eq!(evidence.total_a1_frames, 0);
    assert_eq!(frame_counts(&device).a1_write_requests, 0);
    assert!(
        evidence
            .parameters
            .iter()
            .all(|p| p.result == HarnessResult::Blocked)
    );
    assert_eq!(evidence.parameters.len(), VERIFIED_PARAMETER_MATRIX.len());
}

#[test]
fn armed_suite_passes_all_verified_cases_and_rolls_back_drills() {
    let (evidence, backup, device) =
        run_offline_suite("2026-12-31T00:00:00Z", "2026-12-31T00:00:05Z")
            .expect("armed suite runs");
    let doc = evidence.to_json();
    assert_eq!(doc["transport"], "simulator_emulator");
    assert_eq!(doc["is_real_hardware"], false);
    assert_eq!(doc["h2_authorized_on_real_hardware"], false);
    assert_eq!(doc["real_device_write_guard"], "E_H2_NOT_REQUESTED");

    // First 10 rows = clean matrix cases: all PASS, 2 A1 each (apply+restore).
    let clean = &evidence.parameters[..VERIFIED_PARAMETER_MATRIX.len()];
    assert_eq!(clean.len(), 10);
    for row in clean {
        assert_eq!(
            row.result,
            HarnessResult::Pass,
            "{}: {:?}",
            row.parameter_id,
            row.notes
        );
        assert!(row.ack_received, "{}", row.parameter_id);
        assert!(row.ram_readback_matches, "{}", row.parameter_id);
        assert!(row.restored_to_baseline, "{}", row.parameter_id);
        assert_eq!(row.a1_frames_attributable, 2, "{}", row.parameter_id);
        assert_eq!(
            row.block_sha256_before, row.block_sha256_restored,
            "{} restored hash must equal baseline",
            row.parameter_id
        );
        assert_ne!(
            row.block_sha256_before, row.block_sha256_after,
            "{} applied hash must differ from baseline",
            row.parameter_id
        );
        // Diff confinement: changed offsets inside the field only.
        let start = usize::from(row.record) * 8 + row.field_offset_in_record;
        for off in &row.changed_block_offsets {
            assert!(
                *off >= start && *off < start + 4,
                "{} changed offset {off} escapes field at {start}",
                row.parameter_id
            );
        }
    }

    // Remaining rows = fault drills: never PASS, always rollback-attempted,
    // A1 attributable exactly.
    let drills = &evidence.parameters[VERIFIED_PARAMETER_MATRIX.len()..];
    assert_eq!(drills.len(), 6);
    for row in drills {
        assert_ne!(
            row.result,
            HarnessResult::Pass,
            "drill {}",
            row.parameter_id
        );
        assert!(row.rollback_performed, "drill {}", row.parameter_id);
        assert!(
            row.a1_frames_attributable >= 1 || row.parameter_id.contains("lane0"),
            "drill {} a1={}",
            row.parameter_id,
            row.a1_frames_attributable
        );
    }
    // NACK / timeout / corrupt-readback / drop-ack / bad-checksum drills all
    // restored the device to baseline identity; the disconnect drill is
    // recorded honestly (restored=false) because its transport died.
    let restored_drills = drills.iter().filter(|r| r.restored_to_baseline).count();
    assert_eq!(restored_drills, 5, "five drills roll back to baseline");

    // Whole-device identity: after the suite, live RAM == baseline backup.
    // (SimulatorDevice clones share state; the disconnect drill's fault is
    // pre-dispatch, so RAM was never mutated and identity holds.)
    assert_eq!(sha256_hex(&device.read_bank4()), backup.bank04_sha256);
    assert_eq!(device.read_globals_raw(), backup.globals);
    // 10 clean cases x2 (apply+restore) + drills (1+1+2+2+2 on the main
    // device; disconnect drill: 1 A1 on its cloned device) = 28 on main.
    assert_eq!(frame_counts(&device).a1_write_requests, 28);
    assert_eq!(evidence.total_a1_frames, 28);
}

#[test]
fn single_case_flow_restores_and_accounts_frames() {
    let mut device = deterministic_device();
    let backup = {
        let mut s = open(&device);
        let b = capture_backup(&mut s).expect("backup");
        let _ = s.close();
        b
    };
    let mut session = open(&device);
    let case = VERIFIED_PARAMETER_MATRIX
        .iter()
        .find(|c| c.id == "output.gain.h8")
        .expect("gain case");
    let row = run_parameter_case(
        &mut session,
        &mut device,
        &backup,
        case,
        &HarnessArming::grant_test_token(),
        FaultDrill::None,
        "2026-12-31T00:00:00Z",
    )
    .expect("case runs");
    assert_eq!(row.result, HarnessResult::Pass);
    assert_eq!(row.baseline_raw, Some(480));
    assert_eq!(row.alternate_raw, Some(600));
    assert_eq!(row.a1_frames_attributable, 2);
    assert_eq!(sha256_hex(&device.read_bank4()), backup.bank04_sha256);
    let _ = session.close();
}

#[test]
fn disarmed_single_case_emits_zero_a1() {
    let mut device = deterministic_device();
    let backup = {
        let mut s = open(&device);
        let b = capture_backup(&mut s).expect("backup");
        let _ = s.close();
        b
    };
    let mut session = open(&device);
    let before = frame_counts(&device).a1_write_requests;
    let row = run_parameter_case(
        &mut session,
        &mut device,
        &backup,
        &VERIFIED_PARAMETER_MATRIX[0],
        &HarnessArming::disarmed(),
        FaultDrill::None,
        "2026-12-31T00:00:00Z",
    )
    .expect("case returns blocked row");
    assert_eq!(row.result, HarnessResult::Blocked);
    assert_eq!(frame_counts(&device).a1_write_requests, before);
    let _ = session.close();
}

#[test]
fn unsupported_records_refused_before_any_a1() {
    // Core policy: r34/r35/r36 (incl. limiter candidates) are read-only.
    let predecessor = [0_u8; 8];
    let proposed = [1_u8, 2, 3, 4, 5, 6, 7, 8];
    for record in [34_u8, 35, 36] {
        assert!(
            validate_record_mutation(record, &predecessor, &proposed).is_err(),
            "r{record} must be refused"
        );
    }
    // No such record appears in the harness matrix.
    assert!(
        VERIFIED_PARAMETER_MATRIX
            .iter()
            .all(|c| ![34, 35, 36].contains(&c.record))
    );

    // And via a live session plan: refused with zero A1 frames.
    let device = deterministic_device();
    let mut session = open(&device);
    let block = session.read_block(BankGroup::Bank4, 2).expect("block read");
    let before = frame_counts(&device).a1_write_requests;
    let err = session.plan_record_write(&block, 34, proposed);
    assert!(err.is_err(), "r34 plan must be refused: {err:?}");
    assert_eq!(frame_counts(&device).a1_write_requests, before);
    let _ = session.close();
}

#[test]
fn qt_bridge_guard_unchanged_e_h2_not_requested() {
    let mut state = BridgeState::new();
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
        let r = state.q1_command(&json!({"command": forbidden, "args": {"channel": "H1"}}));
        assert_eq!(r["ok"], false, "{forbidden}: {r}");
        assert_eq!(err_code(&r), "E_H2_NOT_REQUESTED", "{forbidden}");
        assert_eq!(r["read_only_hardware"], true, "{forbidden}");
        assert_eq!(r["real_apply_blocked"], true, "{forbidden}");
    }
    let caps = state.q1_command(&json!({"command": "get_capabilities", "args": {}}));
    assert_eq!(
        caps["capabilities"]["hardware_write"],
        "blocked_E_H2_NOT_REQUESTED"
    );
    assert_eq!(caps["capabilities"]["real_apply_blocked"], true);
}
