#![allow(clippy::too_many_lines)]

mod common;

use std::time::Duration;

use common::{
    ScriptedHandle, ScriptedTransport, TEST_ADDRESS, bank4_block_read, decode_report_message,
    open_writable, pattern_block, proposed_r31_with_enable_flip, push_ack, push_bank4_block_read,
    push_version_ok, test_identity,
};
use zac009_core::{
    ApplyError, ApplyStage, BlockSnapshot, MutationError, PlanError, PlanKind, Session,
    SessionConfig, SessionError, WritePolicy, WriteRecoveryState,
};
use zac009_protocol::BankGroup;
use zac009_transport::{ConnectionState, DeviceIdentity, TransportError};

fn count_write_frames(messages: &[Vec<u8>]) -> usize {
    messages
        .iter()
        .filter(|message| message.len() >= 5 && message[4] == 0xA1)
        .count()
}

fn record_of(block: &[u8], record: u8) -> [u8; 8] {
    let start = usize::from(record) * 8;
    block[start..start + 8].try_into().expect("record")
}

fn peq_record(freq: u16, gain: u16, bandwidth: u16, pads: [u8; 2]) -> [u8; 8] {
    let mut record = [0_u8; 8];
    record[0..2].copy_from_slice(&freq.to_le_bytes());
    record[2..4].copy_from_slice(&gain.to_le_bytes());
    record[4..6].copy_from_slice(&bandwidth.to_le_bytes());
    record[6..8].copy_from_slice(&pads);
    record
}

fn r31_record(enable: u8, polarity: u8, gain: u16, time: u16, pads: [u8; 2]) -> [u8; 8] {
    let mut record = [0_u8; 8];
    record[0] = enable;
    record[1] = polarity;
    record[2..4].copy_from_slice(&gain.to_le_bytes());
    record[4..6].copy_from_slice(&time.to_le_bytes());
    record[6..8].copy_from_slice(&pads);
    record
}

/// Policy-valid baseline block with explicit PEQ r17 and output r31 records.
fn base_block() -> Vec<u8> {
    let mut block = pattern_block(23);
    block[17 * 8..18 * 8].copy_from_slice(&peq_record(775, 593, 112, [0x5a, 0xa5]));
    block[31 * 8..32 * 8].copy_from_slice(&r31_record(1, 0, 600, 0, [0x00, 0x06]));
    block
}

fn snapshot_of(block: u8, bytes: &[u8]) -> BlockSnapshot {
    BlockSnapshot::new(
        TEST_ADDRESS,
        test_identity(),
        "MLPH-EV1.03",
        BankGroup::Bank4,
        block,
        bytes.to_vec(),
        None,
    )
    .expect("snapshot")
}

fn open_with_transport(
    handle: &ScriptedHandle,
    transport: ScriptedTransport,
    config: SessionConfig,
) -> Session<ScriptedTransport> {
    push_version_ok(handle);
    let session = Session::open(transport, config).expect("open session");
    handle.clear_sent();
    session
}

fn policy_config() -> SessionConfig {
    SessionConfig::new(TEST_ADDRESS, Duration::from_secs(1)).allow_writes()
}

#[test]
fn policy_rejects_out_of_policy_values_across_all_plan_paths_without_write_frames() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_index = 2;
    let baseline = base_block();
    let current_block = bank4_block_read(block_index, &baseline);
    let valid_snapshot = snapshot_of(block_index, &baseline);

    let numeric_peq = |record, field, value, min, max| MutationError::NumericValueOutOfRange {
        record,
        field,
        value,
        min,
        max,
    };
    let discrete =
        |record, field, value, allowed: &'static [u32]| MutationError::DiscreteValueNotAllowed {
            record,
            field,
            value,
            allowed,
        };

    let bad_cases: Vec<(u8, [u8; 8], MutationError)> = vec![
        (
            17,
            peq_record(19, 593, 112, [0x5a, 0xa5]),
            numeric_peq(17, "eq.freq", 19, 20, 20_000),
        ),
        (
            17,
            peq_record(20_001, 593, 112, [0x5a, 0xa5]),
            numeric_peq(17, "eq.freq", 20_001, 20, 20_000),
        ),
        (
            17,
            peq_record(0, 593, 112, [0x5a, 0xa5]),
            numeric_peq(17, "eq.freq", 0, 20, 20_000),
        ),
        (
            17,
            peq_record(0xFFFF, 593, 112, [0x5a, 0xa5]),
            numeric_peq(17, "eq.freq", 0xFFFF, 20, 20_000),
        ),
        (
            17,
            peq_record(775, 1201, 112, [0x5a, 0xa5]),
            numeric_peq(17, "eq.gain", 1201, 0, 1200),
        ),
        (
            17,
            peq_record(775, 0xFFFF, 112, [0x5a, 0xa5]),
            numeric_peq(17, "eq.gain", 0xFFFF, 0, 1200),
        ),
        (
            17,
            peq_record(775, 593, 1001, [0x5a, 0xa5]),
            numeric_peq(17, "eq.q", 1001, 0, 1000),
        ),
        (
            17,
            peq_record(775, 593, 0xFFFF, [0x5a, 0xa5]),
            numeric_peq(17, "eq.q", 0xFFFF, 0, 1000),
        ),
        (
            17,
            peq_record(775, 593, 112, [0x5b, 0xa5]),
            MutationError::UnsupportedByteMutation {
                record: 17,
                offset: 6,
                predecessor: 0x5a,
                proposed: 0x5b,
            },
        ),
        (
            17,
            peq_record(775, 593, 112, [0x5a, 0xa4]),
            MutationError::UnsupportedByteMutation {
                record: 17,
                offset: 7,
                predecessor: 0xa5,
                proposed: 0xa4,
            },
        ),
        (
            31,
            r31_record(2, 0, 600, 0, [0x00, 0x06]),
            discrete(31, "output.enable", 2, &[0, 1]),
        ),
        (
            31,
            r31_record(0xFF, 0, 600, 0, [0x00, 0x06]),
            discrete(31, "output.enable", 0xFF, &[0, 1]),
        ),
        (
            31,
            r31_record(1, 2, 600, 0, [0x00, 0x06]),
            discrete(31, "output.polarity", 2, &[0, 1]),
        ),
        (
            31,
            r31_record(1, 0xFF, 600, 0, [0x00, 0x06]),
            discrete(31, "output.polarity", 0xFF, &[0, 1]),
        ),
        (
            31,
            r31_record(1, 0, 479, 0, [0x00, 0x06]),
            numeric_peq(31, "output.gain", 479, 480, 600),
        ),
        (
            31,
            r31_record(1, 0, 601, 0, [0x00, 0x06]),
            numeric_peq(31, "output.gain", 601, 480, 600),
        ),
        (
            31,
            r31_record(1, 0, 0xFFFF, 0, [0x00, 0x06]),
            numeric_peq(31, "output.gain", 0xFFFF, 480, 600),
        ),
        (
            31,
            r31_record(1, 0, 600, 1, [0x00, 0x06]),
            discrete(31, "output.time_alignment", 1, &[0, 5, 10, 20]),
        ),
        (
            31,
            r31_record(1, 0, 600, 21, [0x00, 0x06]),
            discrete(31, "output.time_alignment", 21, &[0, 5, 10, 20]),
        ),
        (
            31,
            r31_record(1, 0, 600, 0xFFFF, [0x00, 0x06]),
            discrete(31, "output.time_alignment", 0xFFFF, &[0, 5, 10, 20]),
        ),
        (
            31,
            r31_record(1, 0, 600, 0, [0x01, 0x06]),
            MutationError::UnsupportedByteMutation {
                record: 31,
                offset: 6,
                predecessor: 0x00,
                proposed: 0x01,
            },
        ),
        (
            31,
            r31_record(1, 0, 600, 0, [0x00, 0x07]),
            MutationError::UnsupportedByteMutation {
                record: 31,
                offset: 7,
                predecessor: 0x06,
                proposed: 0x07,
            },
        ),
    ];

    for (record, proposed, expected) in bad_cases {
        let expected_plan = Err(PlanError::UnsupportedMutation(expected.clone()));
        assert_eq!(
            session.plan_record_write(&current_block, record, proposed),
            expected_plan,
            "plan_record_write r{record}"
        );
        assert_eq!(
            session.plan_record_write_from_snapshot(&valid_snapshot, record, proposed),
            expected_plan,
            "plan_record_write_from_snapshot r{record}"
        );

        let mut bad_target = baseline.clone();
        bad_target[usize::from(record) * 8..usize::from(record) * 8 + 8].copy_from_slice(&proposed);
        let bad_snapshot = snapshot_of(block_index, &bad_target);
        assert_eq!(
            session.plan_restore_record(&bad_snapshot, &current_block, record),
            expected_plan,
            "plan_restore_record r{record}"
        );
        assert_eq!(
            session.plan_restore_block(&bad_snapshot, &current_block),
            Err(PlanError::UnsupportedMutation(expected.clone())),
            "plan_restore_block r{record}"
        );

        // Stepwise restore performs only the live block read (A2), never a write.
        push_bank4_block_read(&handle, block_index, &baseline);
        assert_eq!(
            session.plan_next_restore_block(&bad_snapshot),
            Err(SessionError::Plan(PlanError::UnsupportedMutation(expected))),
            "plan_next_restore_block r{record}"
        );
        let sent = handle.sent();
        assert_eq!(count_write_frames(&sent), 0, "no A1 frame for r{record}");
        assert_eq!(sent.len(), 1);
        assert_eq!(decode_report_message(&sent[0]).kind, 0xA2);
        assert!(!session.is_faulted());
        handle.clear_sent();
    }
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
}

#[test]
fn policy_accepts_boundary_values_and_preserves_unknown_and_unrelated_bytes() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_index = 2;
    let baseline = base_block();
    let current_block = bank4_block_read(block_index, &baseline);
    let baseline_snapshot = snapshot_of(block_index, &baseline);

    let peq_cases = [
        peq_record(20, 0, 0, [0x5a, 0xa5]),
        peq_record(20_000, 1200, 1000, [0x5a, 0xa5]),
    ];
    for proposed in peq_cases {
        let plan = session
            .plan_record_write(&current_block, 17, proposed)
            .expect("PEQ boundary plan");
        assert_eq!(plan.proposed_record(), &proposed);
        assert_eq!(record_of(plan.expected_block(), 17), proposed);
        assert_eq!(
            &plan.expected_block()[17 * 8 + 6..17 * 8 + 8],
            &[0x5a, 0xa5]
        );
        for (offset, (expected, predecessor)) in plan
            .expected_block()
            .iter()
            .zip(baseline.iter())
            .enumerate()
        {
            if !(17 * 8..17 * 8 + 8).contains(&offset) {
                assert_eq!(expected, predecessor);
            }
        }
        assert!(
            session
                .plan_record_write_from_snapshot(&baseline_snapshot, 17, proposed)
                .is_ok()
        );
        let mut target = baseline.clone();
        target[17 * 8..18 * 8].copy_from_slice(&proposed);
        let target_snapshot = snapshot_of(block_index, &target);
        let restore = session
            .plan_restore_record(&target_snapshot, &current_block, 17)
            .expect("PEQ restore record");
        assert_eq!(restore.proposed_record(), &proposed);
        assert_eq!(
            session
                .plan_restore_block(&target_snapshot, &current_block)
                .expect("PEQ restore block")
                .len(),
            1
        );
        push_bank4_block_read(&handle, block_index, &baseline);
        let step = session
            .plan_next_restore_block(&target_snapshot)
            .expect("stepwise PEQ restore")
            .expect("pending PEQ record");
        assert_eq!(step.record(), 17);
        assert_eq!(step.proposed_record(), &proposed);
        assert_eq!(count_write_frames(&handle.sent()), 0);
        handle.clear_sent();
    }

    let r31_cases = [
        r31_record(0, 1, 480, 5, [0x00, 0x06]),
        r31_record(1, 0, 480, 10, [0x00, 0x06]),
        r31_record(0, 1, 600, 20, [0x00, 0x06]),
        r31_record(1, 1, 480, 0, [0x00, 0x06]),
    ];
    for proposed in r31_cases {
        let plan = session
            .plan_record_write(&current_block, 31, proposed)
            .expect("r31 boundary plan");
        assert_eq!(plan.proposed_record(), &proposed);
        assert_eq!(record_of(plan.expected_block(), 31), proposed);
        assert_eq!(
            &plan.expected_block()[31 * 8 + 6..31 * 8 + 8],
            &[0x00, 0x06]
        );
        for (offset, (expected, predecessor)) in plan
            .expected_block()
            .iter()
            .zip(baseline.iter())
            .enumerate()
        {
            if !(31 * 8..31 * 8 + 8).contains(&offset) {
                assert_eq!(expected, predecessor);
            }
        }
        assert!(
            session
                .plan_record_write_from_snapshot(&baseline_snapshot, 31, proposed)
                .is_ok()
        );
        let mut target = baseline.clone();
        target[31 * 8..32 * 8].copy_from_slice(&proposed);
        let target_snapshot = snapshot_of(block_index, &target);
        let restore = session
            .plan_restore_record(&target_snapshot, &current_block, 31)
            .expect("r31 restore record");
        assert_eq!(restore.proposed_record(), &proposed);
        assert_eq!(
            session
                .plan_restore_block(&target_snapshot, &current_block)
                .expect("r31 restore block")
                .len(),
            1
        );
        push_bank4_block_read(&handle, block_index, &baseline);
        let step = session
            .plan_next_restore_block(&target_snapshot)
            .expect("stepwise r31 restore")
            .expect("pending r31 record");
        assert_eq!(step.record(), 31);
        assert_eq!(step.proposed_record(), &proposed);
        assert_eq!(count_write_frames(&handle.sent()), 0);
        handle.clear_sent();
    }

    // One boundary plan through the full mock apply path preserves unknowns.
    let proposed = peq_record(20_000, 1200, 1000, [0x5a, 0xa5]);
    let plan = session
        .plan_record_write(&current_block, 17, proposed)
        .expect("apply boundary plan");
    let expected_block = plan.expected_block().to_vec();
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    push_bank4_block_read(&handle, block_index, &baseline);
    push_ack(&handle, block_index, 17);
    push_bank4_block_read(&handle, block_index, &expected_block);
    let outcome = session
        .apply(plan, Some(confirmation))
        .expect("apply PEQ boundary");
    assert!(outcome.flags.ack_received);
    assert!(outcome.flags.readback_matches);
    assert_eq!(outcome.readback_block, expected_block);
    assert_eq!(
        &outcome.readback_block[17 * 8 + 6..17 * 8 + 8],
        &[0x5a, 0xa5]
    );
    let sent = handle.sent();
    assert_eq!(count_write_frames(&sent), 1);
    let write_frame = decode_report_message(&sent[1]);
    assert_eq!(write_frame.kind, 0xA1);
    assert_eq!(write_frame.payload, proposed.to_vec());
}

#[test]
fn transport_read_only_blocks_plan_confirm_and_apply_but_allows_reads_and_recovery() {
    let handle = ScriptedHandle::new();
    handle.set_state(ConnectionState::ReadOnly);
    let transport = handle.transport();
    let mut session = open_with_transport(&handle, transport, policy_config());
    assert_eq!(session.write_policy(), WritePolicy::AllowWrites);
    assert!(session.is_device_identity_verified());

    let baseline = base_block();
    let block = bank4_block_read(0, &baseline);
    let snapshot = snapshot_of(0, &baseline);
    let proposed = proposed_r31_with_enable_flip(&baseline);

    assert_eq!(
        session.plan_record_write(&block, 31, proposed),
        Err(PlanError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    assert_eq!(
        session.plan_record_write_from_snapshot(&snapshot, 31, proposed),
        Err(PlanError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    assert_eq!(
        session.plan_restore_record(&snapshot, &block, 31),
        Err(PlanError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    assert_eq!(
        session.plan_restore_block(&snapshot, &block),
        Err(PlanError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    assert_eq!(
        session.plan_next_restore_block(&snapshot),
        Err(SessionError::Plan(PlanError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        }))
    );

    // Plans/confirmations from a Ready session are still rejected here.
    let ready_handle = ScriptedHandle::new();
    let ready_session = open_writable(&ready_handle);
    let plan = ready_session
        .plan_record_write(&block, 31, proposed)
        .expect("ready plan");
    assert_eq!(
        session.confirm_plan(&plan).expect_err("confirm must fail"),
        PlanError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        }
    );
    let confirmation = ready_session.confirm_plan(&plan).expect("ready confirm");
    assert_eq!(
        session.apply(plan.clone(), Some(confirmation)),
        Err(ApplyError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    let mut restore_current = baseline.clone();
    restore_current[31 * 8..32 * 8].copy_from_slice(&proposed);
    let restore_plan = ready_session
        .plan_restore_record(&snapshot, &bank4_block_read(0, &restore_current), 31)
        .expect("ready restore plan");
    let restore_confirmation = ready_session
        .confirm_plan(&restore_plan)
        .expect("ready restore confirm");
    assert_eq!(
        session.apply_restore(restore_plan, Some(restore_confirmation)),
        Err(ApplyError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    assert_eq!(count_write_frames(&handle.sent()), 0);
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());

    // Reads work in ReadOnly.
    push_bank4_block_read(&handle, 0, &baseline);
    let read = session
        .read_block(BankGroup::Bank4, 0)
        .expect("read allowed in ReadOnly");
    assert_eq!(read.bytes, baseline);
    assert_eq!(count_write_frames(&handle.sent()), 0);

    // Recovery readback works in ReadOnly.
    assert_eq!(
        session.read_block(BankGroup::Bank4, 0),
        Err(SessionError::Transport(TransportError::Timeout))
    );
    assert!(session.is_faulted());
    handle.clear_sent();
    push_bank4_block_read(&handle, 0, &baseline);
    let recovered = session
        .recover_by_readback(0)
        .expect("recovery read allowed in ReadOnly");
    assert_eq!(recovered.bytes, baseline);
    assert!(!session.is_faulted());
    assert_eq!(count_write_frames(&handle.sent()), 0);

    // Disconnected blocks reads and recovery reads.
    handle.set_state(ConnectionState::Disconnected);
    assert_eq!(
        session.read_block(BankGroup::Bank4, 0),
        Err(SessionError::Disconnected)
    );
    handle.set_state(ConnectionState::Ready);
    assert_eq!(
        session.read_block(BankGroup::Bank4, 0),
        Err(SessionError::Transport(TransportError::Timeout))
    );
    handle.set_state(ConnectionState::Disconnected);
    handle.clear_sent();
    push_bank4_block_read(&handle, 0, &baseline);
    assert_eq!(
        session.recover_by_readback(0),
        Err(SessionError::Disconnected)
    );
    assert!(session.is_faulted());
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
}

#[test]
fn transport_transition_to_read_only_after_confirm_blocks_apply_before_send() {
    // Transition after confirm, before apply begins.
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let baseline = base_block();
    let block = bank4_block_read(0, &baseline);
    let proposed = proposed_r31_with_enable_flip(&baseline);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    handle.set_state(ConnectionState::ReadOnly);
    assert_eq!(
        session.apply(plan.clone(), Some(confirmation)),
        Err(ApplyError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);

    // Transition after the precondition read, immediately before the A1 send.
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    push_bank4_block_read(&handle, 0, &baseline);
    handle.set_state_after_next_receive(Some(ConnectionState::ReadOnly));
    assert_eq!(
        session.apply(plan, Some(confirmation)),
        Err(ApplyError::TransportNotReady {
            state: ConnectionState::ReadOnly,
        })
    );
    let sent = handle.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(decode_report_message(&sent[0]).kind, 0xA2);
    assert_eq!(count_write_frames(&sent), 0);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
}

#[test]
fn recovery_requires_ambiguous_write_block() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_index = 6;
    let baseline = base_block();
    let block = bank4_block_read(block_index, &baseline);
    let proposed = proposed_r31_with_enable_flip(&baseline);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    push_bank4_block_read(&handle, block_index, &baseline);
    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("ACK timeout");
    assert!(matches!(
        error,
        ApplyError::WriteUnknownAfterTimeout {
            stage: ApplyStage::AckReceive,
            ..
        }
    ));
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: block_index,
            record: 31,
        }
    );
    let sent_before = handle.sent_count();

    // A different block is rejected without I/O, fault or clearing the state.
    assert_eq!(
        session.recover_by_readback(0),
        Err(SessionError::RecoveryBlockMismatch {
            requested: 0,
            expected: block_index,
        })
    );
    assert_eq!(handle.sent_count(), sent_before);
    assert!(session.is_faulted());
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: block_index,
            record: 31,
        }
    );

    // Only the expected block clears the unknown write state.
    push_bank4_block_read(&handle, block_index, &baseline);
    let recovered = session
        .recover_by_readback(block_index)
        .expect("matching recovery readback");
    assert_eq!(recovered.bytes, baseline);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert!(session.plan_record_write(&block, 31, proposed).is_ok());
}

#[test]
fn unknown_or_wrong_identity_is_forced_read_only_and_refuses_writes() {
    let baseline = base_block();
    let block = bank4_block_read(0, &baseline);
    let snapshot = snapshot_of(0, &baseline);
    let proposed = proposed_r31_with_enable_flip(&baseline);

    // Reference valid plan on a verified identity session.
    let reference_handle = ScriptedHandle::new();
    let reference_session = open_writable(&reference_handle);
    let known_plan = reference_session
        .plan_record_write(&block, 31, proposed)
        .expect("reference plan");

    let wrong_identities = [
        DeviceIdentity::unknown(),
        DeviceIdentity {
            vendor_id: Some(0x1234),
            product_id: Some(0x5678),
            serial: None,
            firmware: None,
        },
        DeviceIdentity {
            vendor_id: Some(0x0483),
            product_id: None,
            serial: Some("SCRIPTED-TEST".to_owned()),
            firmware: Some("MLPH-EV1.03".to_owned()),
        },
    ];

    for identity in wrong_identities {
        let handle = ScriptedHandle::new();
        let transport = handle.transport_with_identity(identity);
        let mut session = open_with_transport(&handle, transport, policy_config());
        assert!(!session.is_device_identity_verified());
        assert_eq!(session.write_policy(), WritePolicy::ReadOnly);

        assert_eq!(
            session.plan_record_write(&block, 31, proposed),
            Err(PlanError::DeviceIdentityUnverified)
        );
        assert_eq!(
            session.plan_record_write_from_snapshot(&snapshot, 31, proposed),
            Err(PlanError::DeviceIdentityUnverified)
        );
        assert_eq!(
            session
                .confirm_plan(&known_plan)
                .expect_err("confirm must fail"),
            PlanError::DeviceIdentityUnverified
        );
        let confirmation = reference_session
            .confirm_plan(&known_plan)
            .expect("reference confirmation");
        assert_eq!(
            session.apply(known_plan.clone(), Some(confirmation)),
            Err(ApplyError::DeviceIdentityUnverified)
        );
        assert_eq!(
            session.plan_next_restore_block(&snapshot),
            Err(SessionError::Plan(PlanError::DeviceIdentityUnverified))
        );
        assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
        assert_eq!(count_write_frames(&handle.sent()), 0);

        // Read-only reads still work with an unverified identity.
        push_bank4_block_read(&handle, 0, &baseline);
        let read = session
            .read_block(BankGroup::Bank4, 0)
            .expect("read with unverified identity");
        assert_eq!(read.bytes, baseline);
        assert_eq!(count_write_frames(&handle.sent()), 0);
    }

    // Matching default 0483:5750 identity allows the mock write path.
    let handle = ScriptedHandle::new();
    let session = open_writable(&handle);
    assert!(session.is_device_identity_verified());
    assert_eq!(session.write_policy(), WritePolicy::AllowWrites);
    assert!(session.plan_record_write(&block, 31, proposed).is_ok());

    // Expected identity is configurable for mock/test transports.
    let custom = DeviceIdentity {
        vendor_id: Some(0x1111),
        product_id: Some(0x2222),
        serial: None,
        firmware: None,
    };
    let handle = ScriptedHandle::new();
    let transport = handle.transport_with_identity(custom);
    let config = policy_config().with_expected_usb_identity(0x1111, 0x2222);
    let session = open_with_transport(&handle, transport, config);
    assert!(session.is_device_identity_verified());
    assert_eq!(session.write_policy(), WritePolicy::AllowWrites);
    assert!(session.plan_record_write(&block, 31, proposed).is_ok());
}

#[test]
fn transport_identity_change_after_open_blocks_plan_and_apply() {
    // Identity changes before planning/apply.
    let handle = ScriptedHandle::new();
    let transport = handle.transport_with_profiles(test_identity(), DeviceIdentity::unknown());
    let mut session = open_with_transport(&handle, transport, policy_config());
    let baseline = base_block();
    let block = bank4_block_read(0, &baseline);
    let proposed = proposed_r31_with_enable_flip(&baseline);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    handle.set_alternate_identity_active(true);
    assert_eq!(
        session.plan_record_write(&block, 31, proposed),
        Err(PlanError::DeviceIdentityChanged)
    );
    assert_eq!(
        session.confirm_plan(&plan).expect_err("confirm must fail"),
        PlanError::DeviceIdentityChanged
    );
    assert_eq!(
        session.apply(plan.clone(), Some(confirmation)),
        Err(ApplyError::DeviceIdentityChanged)
    );
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
    assert!(!session.is_faulted());

    // Identity changes during the precondition read, before the A1 send.
    let handle = ScriptedHandle::new();
    let transport = handle.transport_with_profiles(test_identity(), DeviceIdentity::unknown());
    let mut session = open_with_transport(&handle, transport, policy_config());
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    push_bank4_block_read(&handle, 0, &baseline);
    handle.switch_identity_after_next_receive(true);
    assert_eq!(
        session.apply(plan, Some(confirmation)),
        Err(ApplyError::DeviceIdentityChanged)
    );
    let sent = handle.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(decode_report_message(&sent[0]).kind, 0xA2);
    assert_eq!(count_write_frames(&sent), 0);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
}

fn multi_record_restore_fixture() -> (u8, Vec<u8>, Vec<u8>, BlockSnapshot) {
    let block_index = 2;
    let baseline = base_block();
    let snapshot = snapshot_of(block_index, &baseline);
    let mut current = baseline.clone();
    current[17 * 8..18 * 8].copy_from_slice(&peq_record(1000, 540, 224, [0x5a, 0xa5]));
    current[31 * 8..32 * 8].copy_from_slice(&r31_record(0, 1, 480, 5, [0x00, 0x06]));
    (block_index, baseline, current, snapshot)
}

fn restore_first_record_in_steps(
    handle: &ScriptedHandle,
    session: &mut Session<ScriptedTransport>,
    block_index: u8,
    current: &[u8],
    baseline: &[u8],
    snapshot: &BlockSnapshot,
) -> Vec<u8> {
    push_bank4_block_read(handle, block_index, current);
    let plan = session
        .plan_next_restore_block(snapshot)
        .expect("stepwise plan")
        .expect("pending record");
    assert_eq!(plan.record(), 17);
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    let mut after = current.to_vec();
    after[17 * 8..18 * 8].copy_from_slice(&baseline[17 * 8..18 * 8]);
    push_bank4_block_read(handle, block_index, current);
    push_ack(handle, block_index, 17);
    push_bank4_block_read(handle, block_index, &after);
    let outcome = session
        .apply_restore(plan, Some(confirmation))
        .expect("restore r17");
    assert!(outcome.flags.readback_matches);
    assert_eq!(outcome.readback_block, after);
    after
}

#[test]
fn stepwise_restore_restores_multiple_records_with_completion_report() {
    let (block_index, baseline, current, snapshot) = multi_record_restore_fixture();
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);

    let initial_status = session
        .restore_block_status(&snapshot, &bank4_block_read(block_index, &current))
        .expect("initial status");
    assert_eq!(initial_status.block, block_index);
    assert!(!initial_status.is_complete());
    assert_eq!(initial_status.pending_records, vec![17, 31]);
    assert_eq!(initial_status.matching_records.len(), 35);
    assert!(!initial_status.matching_records.contains(&17));
    assert!(!initial_status.matching_records.contains(&31));

    let after_first = restore_first_record_in_steps(
        &handle,
        &mut session,
        block_index,
        &current,
        &baseline,
        &snapshot,
    );
    let mid_status = session
        .restore_block_status(&snapshot, &bank4_block_read(block_index, &after_first))
        .expect("mid status");
    assert_eq!(mid_status.pending_records, vec![31]);
    assert!(mid_status.matching_records.contains(&17));
    assert_eq!(mid_status.matching_records.len(), 36);

    push_bank4_block_read(&handle, block_index, &after_first);
    let plan2 = session
        .plan_next_restore_block(&snapshot)
        .expect("stepwise plan 2")
        .expect("pending r31");
    assert_eq!(plan2.kind(), PlanKind::Restore);
    assert_eq!(plan2.record(), 31);
    assert_eq!(plan2.predecessor_block(), after_first.as_slice());
    assert_eq!(plan2.proposed_record(), &record_of(&baseline, 31));
    let confirmation2 = session.confirm_plan(&plan2).expect("confirm 2");
    push_bank4_block_read(&handle, block_index, &after_first);
    push_ack(&handle, block_index, 31);
    push_bank4_block_read(&handle, block_index, &baseline);
    let outcome2 = session
        .apply_restore(plan2, Some(confirmation2))
        .expect("restore r31");
    assert_eq!(outcome2.readback_block, baseline);

    let final_status = session
        .restore_block_status(
            &snapshot,
            &bank4_block_read(block_index, &outcome2.readback_block),
        )
        .expect("final status");
    assert!(final_status.is_complete());
    assert_eq!(final_status.pending_records, Vec::<u8>::new());
    assert_eq!(final_status.matching_records.len(), 37);

    push_bank4_block_read(&handle, block_index, &baseline);
    assert_eq!(
        session
            .plan_next_restore_block(&snapshot)
            .expect("no more plans"),
        None
    );
    assert_eq!(count_write_frames(&handle.sent()), 2);
}

#[test]
fn plan_restore_block_preview_is_not_sequentially_applicable() {
    let (block_index, baseline, current, snapshot) = multi_record_restore_fixture();
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let current_block = bank4_block_read(block_index, &current);

    let preview = session
        .plan_restore_block(&snapshot, &current_block)
        .expect("preview plans");
    assert_eq!(preview.len(), 2);
    assert_eq!(preview[0].record(), 17);
    assert_eq!(preview[1].record(), 31);
    assert_eq!(preview[0].predecessor_block(), current.as_slice());
    assert_eq!(preview[1].predecessor_block(), current.as_slice());

    let plan0 = preview[0].clone();
    let mut after_first = current.clone();
    after_first[17 * 8..18 * 8].copy_from_slice(&baseline[17 * 8..18 * 8]);
    let confirmation0 = session.confirm_plan(&plan0).expect("confirm 0");
    push_bank4_block_read(&handle, block_index, &current);
    push_ack(&handle, block_index, 17);
    push_bank4_block_read(&handle, block_index, &after_first);
    let outcome0 = session
        .apply_restore(plan0, Some(confirmation0))
        .expect("apply plan 0");
    assert_eq!(outcome0.readback_block, after_first);

    // The second preview plan still carries the original predecessor and is
    // rejected as stale; the remaining record stays pending.
    let plan1 = preview[1].clone();
    let confirmation1 = session.confirm_plan(&plan1).expect("confirm 1");
    push_bank4_block_read(&handle, block_index, &after_first);
    assert!(matches!(
        session.apply_restore(plan1, Some(confirmation1)),
        Err(ApplyError::StalePlan { .. })
    ));
    let sent = handle.sent();
    assert_eq!(count_write_frames(&sent), 1);
    assert!(!session.is_faulted());
    let remaining = session
        .restore_block_status(&snapshot, &bank4_block_read(block_index, &after_first))
        .expect("remaining status");
    assert_eq!(remaining.pending_records, vec![31]);
}

#[test]
fn stepwise_restore_partial_failure_leaves_pending_and_unknown_state() {
    let (block_index, baseline, current, snapshot) = multi_record_restore_fixture();
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let after_first = restore_first_record_in_steps(
        &handle,
        &mut session,
        block_index,
        &current,
        &baseline,
        &snapshot,
    );

    push_bank4_block_read(&handle, block_index, &after_first);
    let plan2 = session
        .plan_next_restore_block(&snapshot)
        .expect("stepwise plan 2")
        .expect("pending r31");
    assert_eq!(plan2.record(), 31);
    let confirmation2 = session.confirm_plan(&plan2).expect("confirm 2");
    push_bank4_block_read(&handle, block_index, &after_first);
    // No ACK queued: ACK timeout leaves the second write outcome unknown.
    let error = session
        .apply_restore(plan2, Some(confirmation2))
        .expect_err("ACK timeout");
    assert!(matches!(
        error,
        ApplyError::WriteUnknownAfterTimeout {
            stage: ApplyStage::AckReceive,
            ..
        }
    ));
    assert!(session.is_faulted());
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: block_index,
            record: 31,
        }
    );
    assert_eq!(count_write_frames(&handle.sent()), 2);

    let status = session
        .restore_block_status(&snapshot, &bank4_block_read(block_index, &after_first))
        .expect("pending status");
    assert!(!status.is_complete());
    assert_eq!(status.pending_records, vec![31]);
    assert!(status.matching_records.contains(&17));

    // Further stepwise planning is refused without I/O while state is unknown.
    assert_eq!(
        session.plan_next_restore_block(&snapshot),
        Err(SessionError::Plan(PlanError::WriteStateUnknown {
            block: block_index,
            record: 31,
        }))
    );

    // Wrong-block recovery is rejected; matching recovery clears the state and
    // the remaining record can be re-planned.
    assert_eq!(
        session.recover_by_readback(0),
        Err(SessionError::RecoveryBlockMismatch {
            requested: 0,
            expected: block_index,
        })
    );
    push_bank4_block_read(&handle, block_index, &after_first);
    let recovered = session
        .recover_by_readback(block_index)
        .expect("matching recovery");
    assert_eq!(recovered.bytes, after_first);
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    push_bank4_block_read(&handle, block_index, &after_first);
    let resumed = session
        .plan_next_restore_block(&snapshot)
        .expect("resumed stepwise plan")
        .expect("pending r31");
    assert_eq!(resumed.record(), 31);
    assert_eq!(count_write_frames(&handle.sent()), 2);
}
