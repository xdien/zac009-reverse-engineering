#![allow(clippy::too_many_lines)]

mod common;

use std::time::Duration;

use common::{TEST_ADDRESS, device_with_pattern, proposed_peq_gain_flip, to_hex, write_frame};
use zac009_core::{
    ApplyError, ApplyFailureCause, ApplyStage, PlanError, PlanKind, Session, SessionConfig,
    SessionError, VerificationFlags, WritePolicy, WriteRecoveryState,
};
use zac009_protocol::{BankGroup, GlobalIndex, ProtocolError};
use zac009_simulator::{
    DEFAULT_GLOBALS, FaultKind, FaultParams, FaultTarget, LogDirection, SimulatorDevice,
    SimulatorTransport,
};
use zac009_transport::{ConnectionState, Transport, TransportError};

const VERSION_REQUEST_HEX: &str = "777777eea2010009040000000000aeaa";
const VERSION_RESPONSE_HEX: &str = "777777ee53010009040000000b004d4c50482d4556312e30336faa";

fn session_config(allow_writes: bool) -> SessionConfig {
    let config = SessionConfig::new(TEST_ADDRESS, Duration::from_millis(5));
    if allow_writes {
        config.allow_writes()
    } else {
        config
    }
}

fn open_session(device: &SimulatorDevice, allow_writes: bool) -> Session<SimulatorTransport> {
    let transport = SimulatorTransport::new(device.clone());
    match Session::open(transport, session_config(allow_writes)) {
        Ok(session) => session,
        Err(error) => panic!("session open failed: {error}"),
    }
}

fn write_requests(device: &SimulatorDevice) -> usize {
    device
        .log()
        .iter()
        .filter(|entry| entry.direction == LogDirection::Request && entry.kind == Some(0xA1))
        .count()
}

fn all_requests(device: &SimulatorDevice) -> usize {
    device
        .log()
        .iter()
        .filter(|entry| entry.direction == LogDirection::Request)
        .count()
}

fn slice_record(block: &[u8], record: u8) -> [u8; 8] {
    let start = usize::from(record) * 8;
    block[start..start + 8].try_into().expect("record slice")
}

#[test]
fn open_is_version_only_and_read_only_default_with_full_reads() {
    let device = device_with_pattern(1);
    let bank04 = device.read_bank4();
    let bank03 = device.read_bank3();
    let globals = device.read_globals_raw();

    let mut session = open_session(&device, false);
    assert!(session.is_verified());
    assert_eq!(session.firmware_version(), Some("MLPH-EV1.03"));
    assert_eq!(session.version_bytes(), Some(*b"MLPH-EV1.03"));
    assert_eq!(session.write_policy(), WritePolicy::ReadOnly);
    assert!(session.is_device_identity_verified());
    assert_eq!(session.address(), TEST_ADDRESS);
    assert_eq!(session.device_identity().vendor_id, Some(0x0483));
    assert_eq!(session.device_identity().product_id, Some(0x5750));
    assert_eq!(
        session.device_identity().serial.as_deref(),
        Some("ZAC009-SIMULATOR")
    );
    assert_eq!(
        session.device_identity().firmware.as_deref(),
        Some("MLPH-EV1.03")
    );
    assert!(!session.dsp_effect_verified());
    assert!(!session.persisted_verified());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert!(!session.is_faulted());
    assert!(!session.is_closed());

    // Open performs exactly one version read and no other operation.
    let log = device.log();
    let directions: Vec<LogDirection> = log.iter().map(|entry| entry.direction).collect();
    assert_eq!(
        directions,
        vec![
            LogDirection::WireTx,
            LogDirection::Request,
            LogDirection::Reply,
            LogDirection::WireRx,
        ]
    );
    assert_eq!(log[1].hex, VERSION_REQUEST_HEX);
    assert_eq!(log[2].hex, VERSION_RESPONSE_HEX);
    assert_eq!(write_requests(&device), 0);
    assert_eq!(device.read_bank4(), bank04);
    assert_eq!(device.read_bank3(), bank03);
    assert_eq!(device.read_globals_raw(), globals);
    assert_eq!(device.eeprom_bank4(), bank04);
    assert_eq!(device.eeprom_globals_raw(), globals);
    assert_eq!(device.dirty_mask(), 0);
    assert!(!device.globals_dirty());
    assert!(!device.pending_flush());

    // Explicit version re-read.
    assert_eq!(session.read_version().expect("version"), *b"MLPH-EV1.03");
    assert_eq!(device.log_len(), 8);

    // Globals G0/G1/G2.
    for (index, expected) in [
        (GlobalIndex::G0, [0x04, 0, 0x01, 0, 0, 0, 0, 0]),
        (GlobalIndex::G1, [0x3c, 0, 0x19, 0, 0, 0x32, 0x01, 0]),
        (GlobalIndex::G2, [0x06, 0x0c, 0x0f, 0x12, 0x16, 0x17, 0, 0]),
    ] {
        let data = session.read_global(index).expect("global");
        assert_eq!(data.index, index);
        assert_eq!(data.bytes, expected);
    }

    // All Bank04 and diagnostic Bank03 blocks.
    for block in 0_u8..10 {
        let read = session
            .read_block(BankGroup::Bank4, block)
            .expect("bank4 block");
        assert_eq!(read.group, BankGroup::Bank4);
        assert_eq!(read.block, block);
        let start = usize::from(block) * 296;
        assert_eq!(read.bytes, bank04[start..start + 296]);
    }
    for block in 0_u8..5 {
        let read = session
            .read_block(BankGroup::Bank3, block)
            .expect("bank3 block");
        assert_eq!(read.group, BankGroup::Bank3);
        assert_eq!(read.block, block);
        let start = usize::from(block) * 288;
        assert_eq!(read.bytes, bank03[start..start + 288]);
    }

    // Typed record read and snapshots.
    let record = session.read_record(7, 31).expect("record");
    assert_eq!(record.block, 7);
    assert_eq!(record.record, 31);
    assert_eq!(
        record.record_bytes,
        slice_record(&bank04[7 * 296..8 * 296], 31)
    );
    assert_eq!(record.block_data.bytes, bank04[7 * 296..8 * 296]);

    let snapshot = session.snapshot_block(7).expect("block snapshot");
    assert_eq!(snapshot.address(), TEST_ADDRESS);
    assert_eq!(snapshot.device(), session.device_identity());
    assert_eq!(snapshot.firmware_version(), "MLPH-EV1.03");
    assert_eq!(snapshot.group(), BankGroup::Bank4);
    assert_eq!(snapshot.block(), 7);
    assert_eq!(snapshot.bytes(), &bank04[7 * 296..8 * 296]);
    assert_eq!(snapshot.mode(), None);
    assert_eq!(snapshot.sha256_hex().len(), 64);

    let device_snapshot = session
        .snapshot_device(&[7], true)
        .expect("device snapshot");
    assert_eq!(device_snapshot.blocks().len(), 1);
    assert_eq!(device_snapshot.bank4_block(7), Some(&snapshot));
    assert_eq!(device_snapshot.mode(), None);
    let mut expected_globals = [0_u8; 24];
    expected_globals.copy_from_slice(&DEFAULT_GLOBALS);
    assert_eq!(device_snapshot.globals(), Some(&expected_globals));

    // Invalid requests are rejected before any I/O.
    let log_len = device.log_len();
    assert_eq!(
        session.read_record(7, 37),
        Err(SessionError::InvalidRecord { record: 37 })
    );
    assert!(matches!(
        session.read_block(BankGroup::Bank4, 10),
        Err(SessionError::Request(_))
    ));
    assert_eq!(device.log_len(), log_len);

    // Read-only policy rejects planning without sending anything.
    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let log_len = device.log_len();
    assert_eq!(
        session.plan_record_write(&block, 0, proposed),
        Err(PlanError::WritePolicyDenied)
    );
    assert_eq!(device.log_len(), log_len);
    assert_eq!(write_requests(&device), 0);
    assert_eq!(device.read_bank4(), bank04);
    assert_eq!(device.eeprom_bank4(), bank04);
    assert_eq!(device.dirty_mask(), 0);

    session.close().expect("close");
    assert!(session.is_closed());
    assert_eq!(
        session.read_block(BankGroup::Bank4, 7),
        Err(SessionError::Closed)
    );
    assert_eq!(device.log_len(), log_len);
    assert_eq!(device.read_bank4(), bank04);
    assert_eq!(device.eeprom_bank4(), bank04);
}

#[test]
fn apply_flow_flags_readback_and_explicit_eeprom_lifecycle() {
    let mut device = device_with_pattern(2);
    let original_bank4 = device.read_bank4();
    let mut session = open_session(&device, true);
    assert_eq!(session.write_policy(), WritePolicy::AllowWrites);

    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let plan = session
        .plan_record_write(&block, 0, proposed)
        .expect("plan");
    assert_eq!(plan.kind(), PlanKind::RecordUpdate);
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    let writes_before = write_requests(&device);
    let outcome = session.apply(plan, Some(confirmation)).expect("apply");
    assert_eq!(
        write_requests(&device),
        writes_before + 1,
        "single write frame"
    );
    assert_eq!(outcome.kind, PlanKind::RecordUpdate);
    assert_eq!(outcome.block, 7);
    assert_eq!(outcome.record, 0);
    assert_eq!(
        outcome.flags,
        VerificationFlags {
            ack_received: true,
            readback_matches: true,
            dsp_effect_verified: false,
            persisted_verified: false,
        }
    );
    assert_eq!(outcome.ack.kind, 0x51);
    assert_eq!(outcome.ack.address, TEST_ADDRESS);
    assert_eq!(outcome.ack.slot, 0);
    assert_eq!(outcome.ack.group, 4);
    assert_eq!(outcome.ack.index, 7);
    assert_eq!(outcome.ack.selector, 0);
    assert_eq!(outcome.ack.echo, [0, 0]);
    assert_eq!(outcome.ack.payload_length, 0);
    assert!(!outcome.ack.persisted_verified());
    assert!(!outcome.ack.dsp_applied_verified());
    assert_eq!(outcome.readback_block[..8], proposed);
    assert_eq!(outcome.readback_block[8..], block.bytes[8..]);
    assert_eq!(
        outcome.block_sha256_before,
        zac009_simulator::sha256(&block.bytes)[..]
    );
    assert_eq!(
        outcome.block_sha256_after,
        zac009_simulator::sha256(&outcome.readback_block)[..]
    );
    assert!(!session.dsp_effect_verified());
    assert!(!session.persisted_verified());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);

    // Live RAM changed immediately; committed EEPROM did not.
    let live_after = device.read_bank4();
    assert_eq!(live_after[7 * 296..7 * 296 + 8], proposed);
    assert_eq!(live_after[7 * 296 + 8..8 * 296], block.bytes[8..]);
    assert_eq!(live_after[..7 * 296], original_bank4[..7 * 296]);
    assert_eq!(live_after[8 * 296..], original_bank4[8 * 296..]);
    assert_eq!(device.eeprom_bank4(), original_bank4);
    assert_eq!(device.dirty_mask(), 1_u16 << 7);
    assert!(device.pending_flush());

    // Explicit flush commits; reload preserves committed value.
    let report = device.flush_eeprom();
    assert_eq!(
        report,
        zac009_simulator::FlushReport {
            blocks: vec![7],
            globals: false,
        }
    );
    assert!(!device.pending_flush());
    assert_eq!(device.eeprom_bank4(), live_after);
    device.reload_from_eeprom();
    assert_eq!(device.read_bank4(), live_after);
    assert_eq!(
        session
            .read_block(BankGroup::Bank4, 7)
            .expect("read after flush")
            .bytes,
        live_after[7 * 296..8 * 296]
    );

    // A new write without flush is lost on simulated power cycle.
    let block_after = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed2 = proposed_peq_gain_flip(&block_after.bytes, 0);
    let plan2 = session
        .plan_record_write(&block_after, 0, proposed2)
        .expect("plan2");
    let confirmation2 = session.confirm_plan(&plan2).expect("confirm2");
    let outcome2 = session.apply(plan2, Some(confirmation2)).expect("apply2");
    assert_eq!(outcome2.readback_block[..8], proposed2);
    assert_ne!(device.eeprom_bank4(), device.read_bank4());
    assert!(device.pending_flush());
    device.reload_from_eeprom();
    assert_eq!(device.read_bank4(), live_after);
    assert_eq!(
        session
            .read_block(BankGroup::Bank4, 7)
            .expect("read after power cycle")
            .bytes,
        block_after.bytes
    );
    assert!(!device.pending_flush());

    // Missing confirmation is rejected before any write I/O.
    let current = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed3 = proposed_peq_gain_flip(&current.bytes, 1);
    let plan3 = session
        .plan_record_write(&current, 1, proposed3)
        .expect("plan3");
    let writes_before = write_requests(&device);
    let log_len = device.log_len();
    assert_eq!(
        session.apply(plan3, None),
        Err(ApplyError::ConfirmationMissing)
    );
    assert_eq!(device.log_len(), log_len);
    assert_eq!(write_requests(&device), writes_before);
    assert!(!session.is_faulted());

    // No-op plan rejected.
    let same = slice_record(&current.bytes, 0);
    assert_eq!(
        session.plan_record_write(&current, 0, same),
        Err(PlanError::NoChange)
    );
    assert_eq!(device.dirty_mask(), 0);
}

#[test]
fn stale_plan_is_rejected_without_sending_a_write() {
    let mut device = device_with_pattern(3);
    let mut session = open_session(&device, true);

    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let plan = session
        .plan_record_write(&block, 0, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    // External change to live RAM between plan and apply.
    let mut other = slice_record(&block.bytes, 0);
    other[2] ^= 0x01;
    let direct = device.dispatch_frame(&write_frame(7, 0, &other, [0, 0]));
    assert_eq!(direct[0].kind, 0x51);

    let writes_before = write_requests(&device);
    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("stale plan must fail");
    match error {
        ApplyError::StalePlan {
            block: stale_block,
            record: stale_record,
            expected_block,
            actual_block,
        } => {
            assert_eq!(stale_block, 7);
            assert_eq!(stale_record, 0);
            assert_eq!(expected_block, block.bytes);
            assert_eq!(&actual_block[..8], &other);
            assert_eq!(&actual_block[8..], &block.bytes[8..]);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(write_requests(&device), writes_before, "no A1 frame sent");
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    // Live state still reflects the external direct mutation, not proposed.
    assert_eq!(device.read_bank4_block(7).expect("block")[..8], other);
}

#[test]
fn stepwise_multi_record_restore_roundtrip_and_completion_report() {
    let mut device = device_with_pattern(4);
    let mut session = open_session(&device, true);
    let snapshot = session.snapshot_block(7).expect("snapshot");
    let original_block = snapshot.bytes().to_vec();
    let old_r0 = slice_record(&original_block, 0);
    let old_r1 = slice_record(&original_block, 1);

    for record in [0_u8, 1_u8] {
        let block = session.read_block(BankGroup::Bank4, 7).expect("block");
        let proposed = proposed_peq_gain_flip(&block.bytes, record);
        let plan = session
            .plan_record_write(&block, record, proposed)
            .expect("plan");
        let confirmation = session.confirm_plan(&plan).expect("confirm");
        let outcome = session.apply(plan, Some(confirmation)).expect("apply");
        assert_eq!(outcome.record, record);
        assert_eq!(
            outcome.flags,
            VerificationFlags {
                ack_received: true,
                readback_matches: true,
                dsp_effect_verified: false,
                persisted_verified: false,
            }
        );
    }

    let changed = session.read_block(BankGroup::Bank4, 7).expect("block");
    assert_ne!(changed.bytes, original_block);
    let status = session
        .restore_block_status(&snapshot, &changed)
        .expect("status");
    assert_eq!(status.block, 7);
    assert_eq!(status.pending_records, vec![0, 1]);
    assert!(status.matching_records.contains(&31));
    assert!(!status.is_complete());

    let mut restored_records = Vec::new();
    while let Some(plan) = session
        .plan_next_restore_block(&snapshot)
        .expect("next restore plan")
    {
        assert_eq!(plan.kind(), PlanKind::Restore);
        assert!(plan.is_restore());
        assert_eq!(plan.block(), 7);
        let record = plan.record();
        let confirmation = session.confirm_plan(&plan).expect("confirm restore");
        let outcome = session
            .apply_restore(plan, Some(confirmation))
            .expect("apply restore");
        assert_eq!(outcome.kind, PlanKind::Restore);
        assert_eq!(outcome.record, record);
        assert_eq!(
            outcome.flags,
            VerificationFlags {
                ack_received: true,
                readback_matches: true,
                dsp_effect_verified: false,
                persisted_verified: false,
            }
        );
        restored_records.push(record);
    }
    assert_eq!(restored_records, vec![0, 1]);
    assert_eq!(
        write_requests(&device),
        4,
        "two updates + two explicit restores"
    );
    assert_eq!(
        session
            .read_block(BankGroup::Bank4, 7)
            .expect("block")
            .bytes,
        original_block
    );
    let live_block = device.read_bank4_block(7).expect("block");
    assert_eq!(slice_record(&live_block, 0), old_r0);
    assert_eq!(slice_record(&live_block, 1), old_r1);
    let restored_block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let done = session
        .restore_block_status(&snapshot, &restored_block)
        .expect("status");
    assert!(done.is_complete());
    assert_eq!(done.pending_records, Vec::<u8>::new());
    assert_eq!(done.matching_records, (0_u8..=36).collect::<Vec<_>>());
    assert!(
        session
            .plan_next_restore_block(&snapshot)
            .expect("next restore plan")
            .is_none()
    );
    // Restore wrote live RAM; explicit flush is still required to commit.
    assert!(device.pending_flush());
    assert_eq!(device.dirty_mask(), 1_u16 << 7);
    let report = device.flush_eeprom();
    assert_eq!(report.blocks, vec![7]);
    assert!(!device.pending_flush());
}

#[test]
fn timeout_on_write_is_unknown_then_explicit_readback_recovery() {
    let mut device = device_with_pattern(5);
    let original_bank4 = device.read_bank4();
    let original_block7 = original_bank4[7 * 296..8 * 296].to_vec();
    let mut session = open_session(&device, true);

    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let plan = session
        .plan_record_write(&block, 0, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    device.inject_fault(
        FaultKind::Timeout,
        FaultParams::new().with_target(FaultTarget::Write),
    );
    let writes_before = write_requests(&device);
    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("timeout");
    assert_eq!(
        write_requests(&device),
        writes_before + 1,
        "exactly one write attempt"
    );
    assert_eq!(
        error,
        ApplyError::WriteUnknownAfterTimeout {
            stage: ApplyStage::AckReceive,
            flags: VerificationFlags::default(),
            cause: ApplyFailureCause::Transport(TransportError::Timeout),
        }
    );
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: 7,
            record: 0,
        }
    );
    assert!(session.is_faulted());
    // Python `timeout` is pre-dispatch: live and committed state unchanged.
    assert_eq!(device.read_bank4(), original_bank4);
    assert_eq!(device.eeprom_bank4(), original_bank4);
    assert_eq!(device.dirty_mask(), 0);
    assert!(!device.pending_flush());

    // No blind retry and no new plan while unknown.
    let log_len = device.log_len();
    assert_eq!(
        session.plan_record_write(&block, 0, proposed),
        Err(PlanError::WriteStateUnknown {
            block: 7,
            record: 0,
        })
    );
    assert_eq!(
        session.read_block(BankGroup::Bank4, 7),
        Err(SessionError::WriteStateUnknown {
            block: 7,
            record: 0,
        })
    );
    assert_eq!(
        session.recover_by_readback(0),
        Err(SessionError::RecoveryBlockMismatch {
            requested: 0,
            expected: 7,
        })
    );
    assert_eq!(device.log_len(), log_len, "blocked calls perform no I/O");
    assert_eq!(write_requests(&device), writes_before + 1);

    let recovered = session.recover_by_readback(7).expect("recover block 7");
    assert_eq!(recovered.bytes, original_block7);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert_eq!(
        session
            .read_block(BankGroup::Bank4, 7)
            .expect("read after recovery")
            .bytes,
        original_block7
    );
    assert_eq!(device.read_bank4(), original_bank4);
    assert_eq!(device.dirty_mask(), 0);
}

#[test]
fn drop_report_write_mutates_then_unknown_and_explicit_restore() {
    let mut device = device_with_pattern(6);
    let source_bank4 = device.read_bank4();
    let mut session = open_session(&device, true);
    let snapshot = session.snapshot_block(7).expect("snapshot");
    let original_block = snapshot.bytes().to_vec();

    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let plan = session
        .plan_record_write(&block, 0, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    device.inject_fault(
        FaultKind::DropReport,
        FaultParams::new().with_target(FaultTarget::Write),
    );
    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("lost ACK");
    assert_eq!(
        error,
        ApplyError::WriteUnknownAfterTimeout {
            stage: ApplyStage::AckReceive,
            flags: VerificationFlags::default(),
            cause: ApplyFailureCause::Transport(TransportError::Timeout),
        }
    );
    assert_eq!(write_requests(&device), 1, "single write, no blind retry");
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: 7,
            record: 0,
        }
    );

    // Dispatch happened before the reply report was dropped.
    let live_block = device.read_bank4_block(7).expect("block");
    assert_eq!(live_block[..8], proposed);
    assert_eq!(live_block[8..], original_block[8..]);
    assert_eq!(device.dirty_mask(), 1_u16 << 7);
    assert!(device.pending_flush());
    assert_eq!(device.eeprom_bank4(), source_bank4);
    assert_eq!(device.eeprom_bank4()[7 * 296..8 * 296], original_block[..]);

    // Blocked until explicit readback recovery.
    let log_len = device.log_len();
    assert_eq!(
        session.read_block(BankGroup::Bank4, 7),
        Err(SessionError::WriteStateUnknown {
            block: 7,
            record: 0,
        })
    );
    assert_eq!(device.log_len(), log_len);
    assert_eq!(write_requests(&device), 1);
    let recovered = session.recover_by_readback(7).expect("recover");
    assert_eq!(recovered.bytes, live_block);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);

    // Explicit stepwise restore from snapshot brings original back.
    let restore_plan = session
        .plan_next_restore_block(&snapshot)
        .expect("restore plan")
        .expect("some restore plan");
    assert_eq!(restore_plan.kind(), PlanKind::Restore);
    assert_eq!(restore_plan.record(), 0);
    let restore_confirmation = session
        .confirm_plan(&restore_plan)
        .expect("confirm restore");
    let outcome = session
        .apply_restore(restore_plan, Some(restore_confirmation))
        .expect("restore");
    assert_eq!(outcome.record, 0);
    assert_eq!(
        outcome.flags,
        VerificationFlags {
            ack_received: true,
            readback_matches: true,
            dsp_effect_verified: false,
            persisted_verified: false,
        }
    );
    assert_eq!(outcome.readback_block, original_block);
    assert_eq!(device.read_bank4_block(7).expect("block"), original_block);
    assert_eq!(write_requests(&device), 2);
    assert!(
        session
            .plan_next_restore_block(&snapshot)
            .expect("next restore plan")
            .is_none()
    );
    assert_eq!(device.eeprom_bank4(), source_bank4);
}

#[test]
fn corrupted_ack_after_mutation_is_rejected_and_unknown_until_recovery() {
    for kind in [
        FaultKind::BadChecksum,
        FaultKind::BadEcho,
        FaultKind::MalformedLength,
    ] {
        let mut device = device_with_pattern(7);
        let source_bank4 = device.read_bank4();
        let mut session = open_session(&device, true);
        let block = session.read_block(BankGroup::Bank4, 7).expect("block");
        let proposed = proposed_peq_gain_flip(&block.bytes, 0);
        let plan = session
            .plan_record_write(&block, 0, proposed)
            .expect("plan");
        let confirmation = session.confirm_plan(&plan).expect("confirm");
        device.inject_fault(kind, FaultParams::new().with_target(FaultTarget::Write));

        let error = session
            .apply(plan, Some(confirmation))
            .expect_err("bad ACK");
        match error {
            ApplyError::AckRejected { flags, protocol } => {
                assert_eq!(flags, VerificationFlags::default());
                match (kind, protocol) {
                    (FaultKind::BadChecksum, ProtocolError::InvalidChecksum { .. })
                    | (FaultKind::BadEcho, ProtocolError::ResponseHeaderMismatch { .. }) => {}
                    (FaultKind::MalformedLength, ProtocolError::NonZeroAckLength { length }) => {
                        assert_eq!(length, 255);
                    }
                    (kind, protocol) => panic!("unexpected {kind:?}: {protocol:?}"),
                }
            }
            other => panic!("unexpected error for {kind:?}: {other:?}"),
        }
        assert_eq!(
            session.write_recovery_state(),
            WriteRecoveryState::WriteUnknownAfterTimeout {
                block: 7,
                record: 0,
            }
        );
        assert_eq!(write_requests(&device), 1, "{kind:?}: no blind retry");
        // Dispatch occurred before ACK corruption.
        let live_block = device.read_bank4_block(7).expect("block");
        assert_eq!(live_block[..8], proposed, "{kind:?}");
        assert_eq!(device.dirty_mask(), 1_u16 << 7, "{kind:?}");
        assert_eq!(device.eeprom_bank4(), source_bank4, "{kind:?}");

        let log_len = device.log_len();
        assert_eq!(
            session.read_block(BankGroup::Bank4, 7),
            Err(SessionError::WriteStateUnknown {
                block: 7,
                record: 0,
            })
        );
        assert_eq!(device.log_len(), log_len);
        let recovered = session.recover_by_readback(7).expect("recover");
        assert_eq!(recovered.bytes, live_block);
        assert!(!session.is_faulted());
        assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    }
}

#[test]
fn corrupt_readback_after_write_reports_mismatch_and_unknown_state() {
    let mut device = device_with_pattern(8);
    let source_bank4 = device.read_bank4();
    let mut session = open_session(&device, true);
    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let plan = session
        .plan_record_write(&block, 0, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    device.inject_fault(
        FaultKind::CorruptRead,
        FaultParams::new()
            .with_target(FaultTarget::Read)
            .with_after_write()
            .with_corrupt_read(0, 0xFF),
    );

    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("mismatch");
    match error {
        ApplyError::ReadbackMismatch {
            flags,
            block: mismatch_block,
            record,
            expected_block,
            actual_block,
            diff,
        } => {
            assert_eq!(
                flags,
                VerificationFlags {
                    ack_received: true,
                    readback_matches: false,
                    dsp_effect_verified: false,
                    persisted_verified: false,
                }
            );
            assert_eq!(mismatch_block, 7);
            assert_eq!(record, 0);
            assert_eq!(expected_block[..8], proposed);
            assert_eq!(expected_block[8..], block.bytes[8..]);
            let mut expected_actual = expected_block.clone();
            expected_actual[0] ^= 0xFF;
            assert_eq!(actual_block, expected_actual);
            assert_eq!(diff.len(), 1);
            assert_eq!(diff[0].offset, 0);
            assert_eq!(diff[0].expected, expected_block[0]);
            assert_eq!(diff[0].actual, actual_block[0]);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: 7,
            record: 0,
        }
    );
    assert_eq!(write_requests(&device), 1);
    let live_block = device.read_bank4_block(7).expect("block");
    assert_eq!(live_block[..8], proposed);
    assert_eq!(live_block[8..], block.bytes[8..]);
    assert_eq!(device.dirty_mask(), 1_u16 << 7);
    assert_eq!(device.eeprom_bank4(), source_bank4);

    let log_len = device.log_len();
    assert_eq!(
        session.read_block(BankGroup::Bank4, 7),
        Err(SessionError::WriteStateUnknown {
            block: 7,
            record: 0,
        })
    );
    assert_eq!(device.log_len(), log_len);
    let recovered = session.recover_by_readback(7).expect("recover");
    assert_eq!(recovered.bytes, live_block);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
}

#[test]
fn precondition_read_failure_sends_no_write_and_recovers() {
    let mut device = device_with_pattern(9);
    let original_bank4 = device.read_bank4();
    let mut session = open_session(&device, true);
    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let plan = session
        .plan_record_write(&block, 0, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    device.inject_fault(
        FaultKind::DropReport,
        FaultParams::new().with_target(FaultTarget::Read),
    );

    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("precondition");
    match error {
        ApplyError::PreconditionReadFailed { source } => {
            assert_eq!(source, SessionError::Transport(TransportError::Timeout));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(write_requests(&device), 0, "no write was sent");
    assert!(session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert_eq!(device.read_bank4(), original_bank4);
    assert_eq!(device.eeprom_bank4(), original_bank4);
    assert_eq!(device.dirty_mask(), 0);

    let recovered = session.recover_by_readback(7).expect("recover");
    assert_eq!(recovered.bytes, block.bytes);
    assert!(!session.is_faulted());
    assert_eq!(device.read_bank4(), original_bank4);
}

#[test]
fn disconnect_faults_block_io_and_failed_open_cannot_write() {
    // Disconnect on write send -> unknown-after-timeout at Send stage.
    let mut device = device_with_pattern(10);
    let original_bank4 = device.read_bank4();
    let mut session = open_session(&device, true);
    let block = session.read_block(BankGroup::Bank4, 7).expect("block");
    let proposed = proposed_peq_gain_flip(&block.bytes, 0);
    let plan = session
        .plan_record_write(&block, 0, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    device.inject_fault(
        FaultKind::Disconnect,
        FaultParams::new().with_target(FaultTarget::Write),
    );
    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("disconnect");
    assert_eq!(
        error,
        ApplyError::WriteUnknownAfterTimeout {
            stage: ApplyStage::Send,
            flags: VerificationFlags::default(),
            cause: ApplyFailureCause::Transport(TransportError::Disconnected),
        }
    );
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: 7,
            record: 0,
        }
    );
    assert_eq!(device.read_bank4(), original_bank4);
    assert_eq!(device.dirty_mask(), 0);
    assert_eq!(device.eeprom_bank4(), original_bank4);
    let log_len = device.log_len();
    assert_eq!(
        session.read_block(BankGroup::Bank4, 7),
        Err(SessionError::WriteStateUnknown {
            block: 7,
            record: 0,
        })
    );
    assert_eq!(
        session.recover_by_readback(7),
        Err(SessionError::Disconnected)
    );
    assert_eq!(
        device.log_len(),
        log_len,
        "disconnected session performs no I/O"
    );

    // Disconnect on read path.
    let mut device = device_with_pattern(11);
    let mut session = open_session(&device, false);
    device.inject_fault(
        FaultKind::Disconnect,
        FaultParams::new().with_target(FaultTarget::Read),
    );
    assert_eq!(
        session.read_global(GlobalIndex::G0),
        Err(SessionError::Transport(TransportError::Disconnected))
    );
    assert!(session.is_faulted());
    let log_len = device.log_len();
    assert_eq!(
        session.read_global(GlobalIndex::G0),
        Err(SessionError::Faulted)
    );
    assert_eq!(device.log_len(), log_len);

    // Disconnect during open fails without any write and leaves state clean.
    let mut device = SimulatorDevice::new();
    let original_bank4 = device.read_bank4();
    device.inject_fault(
        FaultKind::Disconnect,
        FaultParams::new().with_target(FaultTarget::Read),
    );
    let transport = SimulatorTransport::new(device.clone());
    let result = Session::open(transport, session_config(true));
    match result {
        Err(error) => assert_eq!(error, SessionError::Transport(TransportError::Disconnected)),
        Ok(_) => panic!("disconnect during open must fail"),
    }
    assert_eq!(write_requests(&device), 0);
    assert_eq!(device.read_bank4(), original_bank4);
    assert_eq!(device.dirty_mask(), 0);
    assert!(!device.pending_flush());
}

#[test]
fn read_reply_corruption_faults_session_without_blind_retry() {
    for kind in [
        FaultKind::BadChecksum,
        FaultKind::BadEcho,
        FaultKind::MalformedLength,
        FaultKind::DropReport,
    ] {
        let mut device = SimulatorDevice::new();
        let mut session = open_session(&device, false);
        device.inject_fault(kind, FaultParams::new().with_target(FaultTarget::Read));
        let requests_before = all_requests(&device);
        let error = session
            .read_global(GlobalIndex::G0)
            .expect_err("read fault");
        match (kind, error) {
            (
                FaultKind::BadChecksum,
                SessionError::Protocol(ProtocolError::InvalidChecksum { .. }),
            )
            | (
                FaultKind::BadEcho,
                SessionError::Protocol(ProtocolError::ResponseHeaderMismatch { .. }),
            )
            | (FaultKind::DropReport, SessionError::Transport(TransportError::Timeout)) => {}
            (
                FaultKind::MalformedLength,
                SessionError::Protocol(ProtocolError::PayloadLengthMismatch { expected, actual }),
            ) => {
                assert_eq!(expected, 8);
                assert_eq!(actual, 255);
            }
            (kind, error) => panic!("unexpected {kind:?}: {error:?}"),
        }
        assert_eq!(
            all_requests(&device),
            requests_before + 1,
            "{kind:?}: one request"
        );
        assert!(session.is_faulted());
        let log_len = device.log_len();
        assert_eq!(
            session.read_global(GlobalIndex::G0),
            Err(SessionError::Faulted)
        );
        assert_eq!(device.log_len(), log_len, "{kind:?}: no blind retry");
        assert_eq!(all_requests(&device), requests_before + 1);
        assert_eq!(device.read_globals_raw(), DEFAULT_GLOBALS);
        assert_eq!(device.dirty_mask(), 0);
        assert_eq!(write_requests(&device), 0);
    }

    // corrupt_read produces a protocol-valid but wrong payload; the session
    // cannot detect it, so callers must verify data/readback separately.
    let mut device = SimulatorDevice::new();
    let mut session = open_session(&device, false);
    device.inject_fault(FaultKind::CorruptRead, FaultParams::new());
    let data = session
        .read_global(GlobalIndex::G0)
        .expect("corrupted read succeeds");
    assert_eq!(data.bytes[0], 0x04 ^ 0xFF);
    assert_eq!(&data.bytes[1..], &[0, 0x01, 0, 0, 0, 0, 0]);
    assert!(!session.is_faulted());
    assert_eq!(device.read_globals_raw(), DEFAULT_GLOBALS);
}

#[test]
fn close_and_identity_are_reported_for_diagnostics() {
    let device = device_with_pattern(12);
    let transport = SimulatorTransport::new(device.clone());
    assert_eq!(transport.state(), ConnectionState::Ready);
    assert_eq!(transport.identity().vendor_id, Some(0x0483));
    assert_eq!(transport.identity().product_id, Some(0x5750));
    assert_eq!(
        transport.identity().serial.as_deref(),
        Some("ZAC009-SIMULATOR")
    );
    assert_eq!(
        transport.identity().firmware.as_deref(),
        Some("MLPH-EV1.03")
    );
    assert!(transport.is_simulator());

    let mut session = open_session(&device, false);
    let identity = session.identity();
    assert_eq!(identity.address, TEST_ADDRESS);
    assert_eq!(identity.firmware_version, "MLPH-EV1.03");
    assert_eq!(identity.device.serial.as_deref(), Some("ZAC009-SIMULATOR"));
    assert_eq!(identity.session_id, session.session_id());
    // Log uses exact golden frames and no A1 writes on read-only session.
    let log = device.log();
    assert_eq!(to_hex(&[0x77, 0x77, 0x77, 0xee]), "777777ee");
    assert_eq!(log[1].hex, VERSION_REQUEST_HEX);
    assert_eq!(log[2].hex, VERSION_RESPONSE_HEX);
    assert_eq!(write_requests(&device), 0);

    session.close().expect("close");
    assert!(session.is_closed());
}
