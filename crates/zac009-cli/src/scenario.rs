//! In-process explicit simulator scenarios: `roundtrip` and `faults`.
//!
//! Every scenario runs against a fresh in-memory `SimulatorDevice` built from
//! hash-verified fixtures. No hardware, HID, USB, UART, network or device-node
//! access exists in this module.

use zac009_core::safety::validate_record_mutation;
use zac009_core::{ApplyError, PlanKind, Session, WriteRecoveryState};
use zac009_protocol::BankGroup;
use zac009_simulator::{FaultKind, FaultParams, FaultTarget, SimulatorTransport, sha256_hex};

use crate::error::CliError;
use crate::fixtures::FixtureBundle;
use crate::io::{count_request_kind, hex_encode};
use crate::json::{Json, arr, obj};
use crate::render::{
    add_fixture_context, base_success, plan_json, set_write_accounting, simulator_state_json,
    standard_limitations,
};
use crate::runtime::{
    apply_error, open_simulator_session, plan_error, session_error, write_recovery_state_str,
};

const SCENARIO_BLOCK: u8 = 2;

fn record_offset(record: u8) -> usize {
    usize::from(record) * 8
}

fn choose_conservative_mutation(block_bytes: &[u8]) -> Option<(u8, [u8; 8])> {
    // Prefer the single runtime-verified PEQ band (H3 block 2 r17), then any
    // other PEQ record that accepts a conservative one-step gain change.
    let mut candidates = vec![17_u8];
    candidates.extend((0_u8..=30).filter(|record| *record != 17));
    for record in candidates {
        let offset = record_offset(record);
        if offset + 8 > block_bytes.len() {
            continue;
        }
        let current: [u8; 8] = block_bytes[offset..offset + 8].try_into().ok()?;
        let gain = u16::from_le_bytes([current[2], current[3]]);
        let proposed_gain = if gain < 1200 {
            gain + 1
        } else if gain > 0 {
            gain - 1
        } else {
            continue;
        };
        let mut proposed = current;
        proposed[2..4].copy_from_slice(&proposed_gain.to_le_bytes());
        if proposed == current {
            continue;
        }
        if validate_record_mutation(record, &current, &proposed).is_ok() {
            return Some((record, proposed));
        }
    }
    None
}

fn step(name: &str, extra: Json) -> Json {
    let mut entries = vec![
        ("name".to_owned(), Json::from(name)),
        ("ok".to_owned(), true.into()),
    ];
    if let Json::Object(extra_entries) = extra {
        entries.extend(extra_entries);
    }
    Json::Object(entries)
}

/// Run the explicit read/plan/apply/readback/restore roundtrip scenario.
///
/// # Errors
///
/// Returns a structured error if any workflow step fails unexpectedly.
pub fn run_roundtrip(bundle: &FixtureBundle) -> Result<Json, CliError> {
    let device = bundle.new_device()?;
    let mut session = open_simulator_session(&device, true)?;
    let mut steps = Vec::new();
    steps.push(step(
        "open_session",
        obj([
            (
                "firmware_version",
                session.firmware_version().unwrap_or("").into(),
            ),
            ("write_policy", "allow-writes".into()),
            ("simulated", true.into()),
        ]),
    ));

    let block = session
        .read_block(BankGroup::Bank4, SCENARIO_BLOCK)
        .map_err(session_error)?;
    let (record, proposed) = choose_conservative_mutation(&block.bytes).ok_or_else(|| {
        CliError::protocol(
            "scenario_error",
            "no conservative PEQ mutation candidate exists in the selected fixture",
        )
    })?;
    let offset = record_offset(record);
    let original_record = hex_encode(&block.bytes[offset..offset + 8]);
    let original_block_sha = sha256_hex(&block.bytes);
    steps.push(step(
        "read",
        obj([
            ("block", SCENARIO_BLOCK.into()),
            ("record", record.into()),
            ("original_record_hex", original_record.clone().into()),
            ("block_sha256", original_block_sha.clone().into()),
        ]),
    ));

    let snapshot = session
        .snapshot_block(SCENARIO_BLOCK)
        .map_err(session_error)?;
    steps.push(step(
        "snapshot",
        obj([
            ("format", "ZACBLK01".into()),
            ("block", snapshot.block().into()),
            ("sha256", snapshot.sha256_hex().into()),
            ("mode", Json::Null),
        ]),
    ));

    let plan = session
        .plan_record_write(&block, record, proposed)
        .map_err(plan_error)?;
    let a1_after_plan = count_request_kind(&device, 0xA1);
    steps.push(step(
        "plan",
        obj([
            ("plan_id", plan.id().to_hex().into()),
            ("kind", plan.kind().as_str().into()),
            ("a1_frames_so_far", a1_after_plan.into()),
            ("writes_performed", false.into()),
            ("plan", plan_json(&plan)),
        ]),
    ));

    let confirmation = session.confirm_plan(&plan).map_err(plan_error)?;
    steps.push(step(
        "confirm",
        obj([
            ("plan_id", confirmation.plan_id().to_hex().into()),
            ("explicit", true.into()),
        ]),
    ));

    let outcome = session
        .apply(plan.clone(), Some(confirmation))
        .map_err(apply_error)?;
    if !outcome.flags.ack_received
        || !outcome.flags.readback_matches
        || outcome.flags.dsp_effect_verified
        || outcome.flags.persisted_verified
    {
        return Err(CliError::protocol(
            "scenario_error",
            "unexpected apply verification flags in roundtrip scenario",
        ));
    }
    steps.push(step(
        "apply",
        obj([
            ("plan_id", outcome.plan_id.to_hex().into()),
            ("ack_received", outcome.flags.ack_received.into()),
            ("readback_matches", outcome.flags.readback_matches.into()),
            (
                "dsp_effect_verified",
                outcome.flags.dsp_effect_verified.into(),
            ),
            (
                "persisted_verified",
                outcome.flags.persisted_verified.into(),
            ),
            (
                "block_sha256_before",
                hex_encode(&outcome.block_sha256_before).into(),
            ),
            (
                "block_sha256_after",
                hex_encode(&outcome.block_sha256_after).into(),
            ),
            ("a1_frames_so_far", count_request_kind(&device, 0xA1).into()),
        ]),
    ));

    let after_apply = session
        .read_block(BankGroup::Bank4, SCENARIO_BLOCK)
        .map_err(session_error)?;
    let applied_record = &after_apply.bytes[offset..offset + 8];
    if applied_record != proposed {
        return Err(CliError::protocol(
            "scenario_error",
            "explicit readback after apply did not match proposed record",
        ));
    }
    let state_mutated_observed = true;
    steps.push(step(
        "readback",
        obj([
            ("record_hex", hex_encode(applied_record).into()),
            ("matches_proposed", true.into()),
            ("dsp_effect_verified", false.into()),
            ("persisted_verified", false.into()),
        ]),
    ));

    let restore_plan = session
        .plan_restore_record(&snapshot, &after_apply, record)
        .map_err(plan_error)?;
    if restore_plan.kind() != PlanKind::Restore {
        return Err(CliError::protocol(
            "scenario_error",
            "restore plan did not have restore kind",
        ));
    }
    steps.push(step(
        "restore_plan",
        obj([
            ("plan_id", restore_plan.id().to_hex().into()),
            ("kind", restore_plan.kind().as_str().into()),
            (
                "proposed_record_hex",
                hex_encode(restore_plan.proposed_record()).into(),
            ),
        ]),
    ));

    let restore_confirmation = session.confirm_plan(&restore_plan).map_err(plan_error)?;
    steps.push(step(
        "restore_confirm",
        obj([
            ("plan_id", restore_confirmation.plan_id().to_hex().into()),
            ("explicit", true.into()),
        ]),
    ));

    let restore_outcome = session
        .apply_restore(restore_plan.clone(), Some(restore_confirmation))
        .map_err(apply_error)?;
    if !restore_outcome.flags.ack_received || !restore_outcome.flags.readback_matches {
        return Err(CliError::protocol(
            "scenario_error",
            "restore apply did not receive ACK and readback match",
        ));
    }
    steps.push(step(
        "restore_apply",
        obj([
            ("plan_id", restore_outcome.plan_id.to_hex().into()),
            ("kind", restore_outcome.kind.as_str().into()),
            ("ack_received", restore_outcome.flags.ack_received.into()),
            (
                "readback_matches",
                restore_outcome.flags.readback_matches.into(),
            ),
            (
                "dsp_effect_verified",
                restore_outcome.flags.dsp_effect_verified.into(),
            ),
            (
                "persisted_verified",
                restore_outcome.flags.persisted_verified.into(),
            ),
        ]),
    ));

    let final_block = session
        .read_block(BankGroup::Bank4, SCENARIO_BLOCK)
        .map_err(session_error)?;
    if final_block.bytes != snapshot.bytes() {
        return Err(CliError::protocol(
            "scenario_error",
            "restored block does not match captured snapshot bytes",
        ));
    }
    let final_record = &final_block.bytes[offset..offset + 8];
    steps.push(step(
        "verify",
        obj([
            ("block_matches_snapshot", true.into()),
            ("record_hex", hex_encode(final_record).into()),
            ("original_record_hex", original_record.clone().into()),
            ("record_matches_original", true.into()),
            ("original_block_sha256", original_block_sha.into()),
            ("live_block_sha256", sha256_hex(&final_block.bytes).into()),
            ("persisted_verified", false.into()),
            ("eeprom_flushed", false.into()),
        ]),
    ));

    let _ = session.close();
    let a1_frames = count_request_kind(&device, 0xA1);
    let a2_frames = count_request_kind(&device, 0xA2);
    let writes_performed = a1_frames > 0;
    let mut json = base_success("simulator");
    json.insert("scenario", "roundtrip".into());
    add_fixture_context(&mut json, bundle, &device);
    json.insert("target_block", SCENARIO_BLOCK.into());
    json.insert("target_record", record.into());
    json.insert("steps", arr(steps));
    set_write_accounting(
        &mut json,
        a1_frames,
        a2_frames,
        Some(state_mutated_observed),
    );
    json.insert("state_restored_to_snapshot", true.into());
    json.insert(
        "result",
        obj([
            ("workflow_completed", true.into()),
            ("restored_to_snapshot", true.into()),
            ("ack_received", true.into()),
            ("readback_matches", true.into()),
            ("dsp_effect_verified", false.into()),
            ("persisted_verified", false.into()),
            ("writes_performed", writes_performed.into()),
            ("state_mutated", state_mutated_observed.into()),
            ("a1_frames", a1_frames.into()),
            ("a2_frames", a2_frames.into()),
        ]),
    );
    json.insert("simulator_state", simulator_state_json(&device));
    json.insert("limitations", standard_limitations());
    Ok(json)
}

struct FaultCase {
    name: &'static str,
    description: &'static str,
    fault_kind: FaultKind,
    expected_error: &'static str,
    expected_mutation_observed: bool,
}

fn fault_flags(error: &ApplyError) -> (bool, bool) {
    match error {
        ApplyError::WriteUnknownAfterTimeout { flags, .. }
        | ApplyError::AckRejected { flags, .. }
        | ApplyError::ReadbackFailed { flags, .. }
        | ApplyError::ReadbackMismatch { flags, .. } => {
            (flags.ack_received, flags.readback_matches)
        }
        _ => (false, false),
    }
}

fn error_kind(error: &ApplyError) -> &'static str {
    match error {
        ApplyError::WriteUnknownAfterTimeout { .. } => "WriteUnknownAfterTimeout",
        ApplyError::AckRejected { .. } => "AckRejected",
        ApplyError::ReadbackFailed { .. } => "ReadbackFailed",
        ApplyError::ReadbackMismatch { .. } => "ReadbackMismatch",
        ApplyError::ConfirmationMissing => "ConfirmationMissing",
        ApplyError::ConfirmationMismatch { .. } => "ConfirmationMismatch",
        ApplyError::StalePlan { .. } => "StalePlan",
        ApplyError::UnsupportedMutation(_) => "UnsupportedMutation",
        ApplyError::PreconditionReadFailed { .. } => "PreconditionReadFailed",
        _ => "ApplyError",
    }
}

struct FaultCaseOutcome {
    json: Json,
    a1_frames: usize,
    a2_frames: usize,
    mutation_observed: bool,
    restore_applied: bool,
    final_matches_original: bool,
}

fn run_fault_case(bundle: &FixtureBundle, case: &FaultCase) -> Result<FaultCaseOutcome, CliError> {
    let mut device = bundle.new_device()?;
    let mut session: Session<SimulatorTransport> = open_simulator_session(&device, true)?;

    let block = session
        .read_block(BankGroup::Bank4, SCENARIO_BLOCK)
        .map_err(session_error)?;
    let (record, proposed) = choose_conservative_mutation(&block.bytes).ok_or_else(|| {
        CliError::protocol(
            "scenario_error",
            "no conservative PEQ mutation candidate exists in the selected fixture",
        )
    })?;
    let offset = record_offset(record);
    let original_record = block.bytes[offset..offset + 8].to_vec();
    let snapshot = session
        .snapshot_block(SCENARIO_BLOCK)
        .map_err(session_error)?;
    let plan = session
        .plan_record_write(&block, record, proposed)
        .map_err(plan_error)?;
    let confirmation = session.confirm_plan(&plan).map_err(plan_error)?;
    let a1_before_fault = count_request_kind(&device, 0xA1);

    device.inject_fault(
        case.fault_kind,
        FaultParams::new().with_target(FaultTarget::Write),
    );
    let apply_result = session.apply(plan.clone(), Some(confirmation));
    let error = apply_result.as_ref().err().ok_or_else(|| {
        CliError::protocol(
            "scenario_error",
            format!("fault case {} unexpectedly succeeded", case.name),
        )
    })?;
    let observed_error_kind = error_kind(error);
    let (ack_received, readback_matches) = fault_flags(error);
    let recovery_state_after_error = session.write_recovery_state();
    let was_write_unknown_state = matches!(
        recovery_state_after_error,
        WriteRecoveryState::WriteUnknownAfterTimeout { .. }
    );
    if observed_error_kind != case.expected_error || !was_write_unknown_state {
        return Err(CliError::protocol(
            "scenario_error",
            format!(
                "fault case {} produced {observed_error_kind} with recovery state {} (expected {} + write-unknown state)",
                case.name,
                write_recovery_state_str(recovery_state_after_error),
                case.expected_error
            ),
        ));
    }

    // Explicit readback recovery is the only path back to a healthy session.
    let recovered_block = session
        .recover_by_readback(SCENARIO_BLOCK)
        .map_err(session_error)?;
    let recovered_record = recovered_block.bytes[offset..offset + 8].to_vec();
    let mutation_observed = recovered_record != original_record;
    let state_after_recovery = session.write_recovery_state();
    let recovered_cleanly =
        matches!(state_after_recovery, WriteRecoveryState::Clear) && !session.is_faulted();
    if !recovered_cleanly || mutation_observed != case.expected_mutation_observed {
        return Err(CliError::protocol(
            "scenario_error",
            format!(
                "fault case {} recovery/mutation observation unexpected (mutation_observed={mutation_observed}, expected={})",
                case.name, case.expected_mutation_observed
            ),
        ));
    }

    let mut restore_applied = false;
    let mut restore_flags = (false, false);
    let mut restore_plan_id: Option<String> = None;
    let final_block = if mutation_observed {
        let restore_plan = session
            .plan_restore_record(&snapshot, &recovered_block, record)
            .map_err(plan_error)?;
        restore_plan_id = Some(restore_plan.id().to_hex());
        let restore_confirmation = session.confirm_plan(&restore_plan).map_err(plan_error)?;
        let restore_outcome = session
            .apply_restore(restore_plan, Some(restore_confirmation))
            .map_err(apply_error)?;
        restore_applied = true;
        restore_flags = (
            restore_outcome.flags.ack_received,
            restore_outcome.flags.readback_matches,
        );
        session
            .read_block(BankGroup::Bank4, SCENARIO_BLOCK)
            .map_err(session_error)?
    } else {
        recovered_block
    };
    let final_matches_original = final_block.bytes == snapshot.bytes();
    if !final_matches_original {
        return Err(CliError::protocol(
            "scenario_error",
            format!(
                "fault case {} final block mismatch after recovery/restore",
                case.name
            ),
        ));
    }
    let final_state = session.write_recovery_state();
    let final_clean = matches!(final_state, WriteRecoveryState::Clear) && !session.is_faulted();
    let a1_frames = count_request_kind(&device, 0xA1);
    let a2_frames = count_request_kind(&device, 0xA2);
    let _ = session.close();

    let case_steps = arr(vec![
        step(
            "plan",
            obj([
                ("plan_id", plan.id().to_hex().into()),
                ("a1_frames_before_fault", a1_before_fault.into()),
                ("writes_performed", false.into()),
            ]),
        ),
        step(
            "apply_with_fault",
            obj([
                ("fault", case.fault_kind.as_str().into()),
                ("fault_target", "write".into()),
                ("expected_error", case.expected_error.into()),
                ("observed_error", observed_error_kind.into()),
                ("error_message", error.to_string().into()),
                ("ack_received", ack_received.into()),
                ("readback_matches", readback_matches.into()),
                (
                    "recovery_state_after_error",
                    write_recovery_state_str(recovery_state_after_error).into(),
                ),
            ]),
        ),
        step(
            "explicit_readback_recovery",
            obj([
                ("recovery_method", "recover_by_readback(block)".into()),
                ("block", SCENARIO_BLOCK.into()),
                ("recovered_record_hex", hex_encode(&recovered_record).into()),
                ("original_record_hex", hex_encode(&original_record).into()),
                ("mutation_observed_in_readback", mutation_observed.into()),
                (
                    "recovery_state_after_readback",
                    write_recovery_state_str(state_after_recovery).into(),
                ),
                ("session_healthy", recovered_cleanly.into()),
            ]),
        ),
        step(
            "restore_and_verify",
            obj([
                ("restore_applied", restore_applied.into()),
                (
                    "restore_plan_id",
                    restore_plan_id.map_or(Json::Null, Json::from),
                ),
                ("restore_ack_received", restore_flags.0.into()),
                ("restore_readback_matches", restore_flags.1.into()),
                (
                    "final_block_matches_original",
                    final_matches_original.into(),
                ),
                (
                    "final_recovery_state",
                    write_recovery_state_str(final_state).into(),
                ),
                ("session_healthy", final_clean.into()),
            ]),
        ),
    ]);

    let mut result = obj([
        ("case", case.name.into()),
        ("description", case.description.into()),
        ("fault", case.fault_kind.as_str().into()),
        ("fault_target", "write".into()),
        ("expected_error", case.expected_error.into()),
        ("observed_error", observed_error_kind.into()),
        ("error_kind", observed_error_kind.into()),
        ("error", error.to_string().into()),
        ("ack_received", ack_received.into()),
        ("readback_matches", readback_matches.into()),
        (
            "write_unknown_after_timeout",
            was_write_unknown_state.into(),
        ),
        (
            "recovery_state_after_error",
            write_recovery_state_str(recovery_state_after_error).into(),
        ),
        ("explicit_readback_recovery", true.into()),
        ("mutation_observed_in_readback", mutation_observed.into()),
        ("session_recovered", recovered_cleanly.into()),
        ("restore_applied", restore_applied.into()),
        ("restore_ack_received", restore_flags.0.into()),
        ("restore_readback_matches", restore_flags.1.into()),
        (
            "final_block_matches_original",
            final_matches_original.into(),
        ),
        ("final_session_healthy", final_clean.into()),
        ("dsp_effect_verified", false.into()),
        ("persisted_verified", false.into()),
        ("a1_frames", a1_frames.into()),
        ("a2_frames", a2_frames.into()),
        ("expected_expectations_met", true.into()),
        ("steps", case_steps),
    ]);
    result.insert("simulator_state", simulator_state_json(&device));
    Ok(FaultCaseOutcome {
        json: result,
        a1_frames,
        a2_frames,
        mutation_observed,
        restore_applied,
        final_matches_original,
    })
}

/// Run the fault-injection and explicit readback recovery scenario.
///
/// # Errors
///
/// Returns a structured error if a case does not produce its expected error,
/// state transition or recovery result.
pub fn run_faults(bundle: &FixtureBundle) -> Result<Json, CliError> {
    let cases = [
        FaultCase {
            name: "corrupted_ack_bad_checksum",
            description: "Write dispatches (live RAM mutates), ACK checksum is corrupted; apply must reject ACK and latch write-unknown state until explicit readback recovery.",
            fault_kind: FaultKind::BadChecksum,
            expected_error: "AckRejected",
            expected_mutation_observed: true,
        },
        FaultCase {
            name: "missed_ack_after_mutation_drop_report",
            description: "Write dispatches (live RAM mutates), ACK report is dropped; apply must report WriteUnknownAfterTimeout until explicit readback recovery.",
            fault_kind: FaultKind::DropReport,
            expected_error: "WriteUnknownAfterTimeout",
            expected_mutation_observed: true,
        },
        FaultCase {
            name: "timeout_before_dispatch_no_reply",
            description: "Simulator timeout fault emits no reply and does not dispatch; apply must still report WriteUnknownAfterTimeout (no blind retry) and explicit readback shows no mutation.",
            fault_kind: FaultKind::Timeout,
            expected_error: "WriteUnknownAfterTimeout",
            expected_mutation_observed: false,
        },
    ];
    let mut outcomes = Vec::new();
    let mut summary_steps = Vec::new();
    for case in &cases {
        let outcome = run_fault_case(bundle, case)?;
        summary_steps.push(step(
            "fault_case",
            obj([
                ("case", case.name.into()),
                ("expected_error", case.expected_error.into()),
                ("fault", case.fault_kind.as_str().into()),
                ("recovered", true.into()),
            ]),
        ));
        outcomes.push(outcome);
    }
    let total_a1: usize = outcomes.iter().map(|outcome| outcome.a1_frames).sum();
    let total_a2: usize = outcomes.iter().map(|outcome| outcome.a2_frames).sum();
    let mutation_case_count = outcomes
        .iter()
        .filter(|outcome| outcome.mutation_observed)
        .count();
    let restore_case_count = outcomes
        .iter()
        .filter(|outcome| outcome.restore_applied)
        .count();
    let final_matches_case_count = outcomes
        .iter()
        .filter(|outcome| outcome.final_matches_original)
        .count();
    let writes_performed = total_a1 > 0;
    let state_mutated = mutation_case_count > 0;
    let case_results: Vec<Json> = outcomes.into_iter().map(|outcome| outcome.json).collect();
    let fixture_device = bundle.new_device()?;
    let mut json = base_success("simulator");
    json.insert("scenario", "faults".into());
    add_fixture_context(&mut json, bundle, &fixture_device);
    json.insert("steps", arr(summary_steps));
    json.insert("cases", arr(case_results));
    json.insert("case_count", cases.len().into());
    json.insert("all_expectations_met", true.into());
    set_write_accounting(&mut json, total_a1, total_a2, Some(state_mutated));
    json.insert("mutation_observed_case_count", mutation_case_count.into());
    json.insert("restore_applied_case_count", restore_case_count.into());
    json.insert(
        "final_state_matches_original_case_count",
        final_matches_case_count.into(),
    );
    json.insert(
        "result",
        obj([
            ("faults_exercised", true.into()),
            ("explicit_readback_recovery_exercised", true.into()),
            ("no_blind_retry", true.into()),
            ("dsp_effect_verified", false.into()),
            ("persisted_verified", false.into()),
            ("writes_performed", writes_performed.into()),
            ("state_mutated", state_mutated.into()),
            ("a1_frames", total_a1.into()),
            ("a2_frames", total_a2.into()),
            ("mutation_observed_case_count", mutation_case_count.into()),
            ("restore_applied_case_count", restore_case_count.into()),
        ]),
    );
    json.insert("limitations", standard_limitations());
    Ok(json)
}
