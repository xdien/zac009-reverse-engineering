#![allow(clippy::too_many_lines)]

mod common;

use common::{
    ScriptedHandle, TEST_ADDRESS, bank4_block_read, decode_report_message, from_hex, open_writable,
    padded_report_hex, pattern_block, proposed_r31_with_enable_flip, push_ack,
    push_bank4_block_read, push_global_read, test_identity,
};
use zac009_core::evidence::EvidenceClass;
use zac009_core::fields::output::{OutputField, patch_r31};
use zac009_core::{
    ApplyError, ApplyFailureCause, ApplyStage, BlockSnapshot, DeviceSnapshot,
    LIMITER_CONTROLS_WRITABLE, MutationError, PlanError, PlanKind, SessionError, SnapshotError,
    VerificationFlags, WritePolicy, WriteRecoveryState, WriteRisk,
};
use zac009_protocol::{BankGroup, Frame};
use zac009_transport::TransportError;

const BLOCK7_READ_REQUEST: &str = "77 77 77 EE A2 01 00 04 07 77 00 00 00 00 D7 AA";
const BLOCK2_READ_REQUEST: &str = "77 77 77 EE A2 01 00 04 02 77 00 00 00 00 D2 AA";
const TEST004_R33_BLOCK7_WRITE: &str =
    "77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 00 00 00 00 00 00 00 EE AA";

fn count_write_frames(messages: &[Vec<u8>]) -> usize {
    messages
        .iter()
        .filter(|message| message.len() >= 5 && message[4] == 0xA1)
        .count()
}

fn mutation_block() -> Vec<u8> {
    let mut bytes = pattern_block(11);
    bytes[31 * 8..32 * 8].copy_from_slice(&from_hex("0100580200000006"));
    bytes[32 * 8..33 * 8].copy_from_slice(&from_hex("3c000001803e0001"));
    bytes[33 * 8..34 * 8].copy_from_slice(&from_hex("6400000000000000"));
    bytes
}

fn record_of(block: &[u8], record: u8) -> [u8; 8] {
    let start = usize::from(record) * 8;
    block[start..start + 8].try_into().expect("record")
}

#[test]
fn read_only_session_rejects_plan_confirm_and_apply() {
    let read_only_handle = ScriptedHandle::new();
    let mut read_only = common::open_read_only(&read_only_handle);
    let block_bytes = pattern_block(1);
    let block = bank4_block_read(0, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);

    assert_eq!(
        read_only.plan_record_write(&block, 31, proposed),
        Err(PlanError::WritePolicyDenied)
    );

    // Build a valid plan/confirmation on a separate writable session.
    let writable_handle = ScriptedHandle::new();
    let writable = open_writable(&writable_handle);
    let plan = writable
        .plan_record_write(&block, 31, proposed)
        .expect("writable plan");
    let confirmation = writable.confirm_plan(&plan).expect("confirmation");

    assert!(matches!(
        read_only.confirm_plan(&plan),
        Err(PlanError::WritePolicyDenied)
    ));
    assert_eq!(
        read_only.apply(plan, Some(confirmation)),
        Err(ApplyError::WritePolicyDenied)
    );
    assert_eq!(read_only_handle.sent(), Vec::<Vec<u8>>::new());
    assert_eq!(writable_handle.sent(), Vec::<Vec<u8>>::new());
    assert_eq!(read_only.write_policy(), WritePolicy::ReadOnly);
}

#[test]
fn plan_is_dry_run_and_confirmation_is_bound_to_session_plan_and_predecessor() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(7);
    let block = bank4_block_read(0, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);

    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    assert_eq!(
        handle.sent(),
        Vec::<Vec<u8>>::new(),
        "planning must not perform I/O"
    );

    assert_eq!(plan.kind(), PlanKind::RecordUpdate);
    assert!(!plan.is_restore());
    assert_eq!(plan.block(), 0);
    assert_eq!(plan.record(), 31);
    assert_eq!(plan.address(), TEST_ADDRESS);
    assert_eq!(plan.session_id(), session.session_id());
    assert_eq!(plan.group(), BankGroup::Bank4);
    assert_eq!(plan.predecessor_block(), block_bytes.as_slice());
    assert_eq!(plan.predecessor_record(), &record_of(&block_bytes, 31));
    assert_eq!(plan.proposed_record(), &proposed);
    assert_eq!(plan.expected_readback(), plan.expected_block());
    assert_eq!(plan.expected_block()[248..256], proposed);
    for (offset, (expected, predecessor)) in plan
        .expected_block()
        .iter()
        .zip(block_bytes.iter())
        .enumerate()
    {
        if !(248..256).contains(&offset) {
            assert_eq!(expected, predecessor);
        }
    }
    assert_eq!(plan.byte_diff().len(), 1);
    let diff = plan.byte_diff()[0];
    assert_eq!(diff.record_offset, 0);
    assert_eq!(diff.block_offset, 248);
    assert_eq!(diff.predecessor, block_bytes[248]);
    assert_eq!(diff.proposed, proposed[0]);
    assert_eq!(plan.evidence_class(), EvidenceClass::VerifiedRuntime);
    assert!(plan.evidence_scope().contains("r31"));
    assert_eq!(plan.risk(), WriteRisk::ExperimentalUnverified);
    assert_eq!(plan.id().to_hex().len(), 64);
    assert_eq!(plan.assessment().risk, WriteRisk::ExperimentalUnverified);

    // Deterministic plan ID for identical inputs; different contents differ.
    let same_plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("same plan");
    assert_eq!(same_plan.id(), plan.id());
    assert_eq!(same_plan, plan);
    let mut other_proposed = proposed;
    other_proposed[1] ^= 1;
    let other_plan = session
        .plan_record_write(&block, 31, other_proposed)
        .expect("other plan");
    assert_ne!(other_plan.id(), plan.id());
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());

    // Missing confirmation is rejected without I/O.
    assert_eq!(
        session.apply(plan.clone(), None),
        Err(ApplyError::ConfirmationMissing)
    );
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
    assert!(!session.is_faulted());

    // Plan binding mismatch: confirmation for plan A cannot apply plan B.
    let confirmation_a = session.confirm_plan(&plan).expect("confirm A");
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
    assert_eq!(
        session.apply(other_plan.clone(), Some(confirmation_a)),
        Err(ApplyError::ConfirmationMismatch { detail: "plan" })
    );
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());

    // Stale confirmation: a confirmation issued for an older predecessor/plan
    // is rejected for a newer plan.
    let mut changed_predecessor = block_bytes.clone();
    changed_predecessor[0] ^= 0x01;
    let newer_plan = session
        .plan_record_write(&bank4_block_read(0, &changed_predecessor), 31, proposed)
        .expect("newer plan");
    let old_confirmation = session.confirm_plan(&plan).expect("old confirmation");
    assert_eq!(
        session.apply(newer_plan, Some(old_confirmation)),
        Err(ApplyError::ConfirmationMismatch { detail: "plan" })
    );
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());

    // Session identity binding across two independent sessions.
    let handle2 = ScriptedHandle::new();
    let mut session2 = open_writable(&handle2);
    let plan2 = session2
        .plan_record_write(&block, 31, proposed)
        .expect("session2 plan");
    assert_ne!(plan2.id(), plan.id());
    assert!(matches!(
        session.confirm_plan(&plan2),
        Err(PlanError::SessionMismatch)
    ));
    let confirmation2 = session2.confirm_plan(&plan2).expect("session2 confirm");
    assert_eq!(
        session.apply(plan.clone(), Some(confirmation2)),
        Err(ApplyError::ConfirmationMismatch { detail: "session" })
    );
    let confirmation1 = session.confirm_plan(&plan).expect("session1 confirm");
    assert_eq!(
        session2.apply(plan.clone(), Some(confirmation1)),
        Err(ApplyError::SessionMismatch {
            detail: "session ID differs"
        })
    );
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
    assert_eq!(handle2.sent(), Vec::<Vec<u8>>::new());
}

#[test]
fn stale_plan_is_rejected_without_sending_a_write() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(3);
    let block = bank4_block_read(2, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    let mut live_bytes = block_bytes.clone();
    live_bytes[0] ^= 0x40;
    push_bank4_block_read(&handle, 2, &live_bytes);

    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("stale predecessor must reject");
    match error {
        ApplyError::StalePlan {
            block: stale_block,
            record,
            expected_block,
            actual_block,
        } => {
            assert_eq!(stale_block, 2);
            assert_eq!(record, 31);
            assert_eq!(expected_block, block_bytes);
            assert_eq!(actual_block, live_bytes);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let sent = handle.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], padded_report_hex(BLOCK2_READ_REQUEST));
    assert_eq!(count_write_frames(&sent), 0);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
}

#[test]
fn apply_r33_golden_frame_ack_and_readback_report_distinct_flags() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let mut block_bytes = pattern_block(3);
    block_bytes[33 * 8..34 * 8].fill(0);
    let proposed = [0x64_u8, 0, 0, 0, 0, 0, 0, 0];
    let block = bank4_block_read(7, &block_bytes);
    let plan = session
        .plan_record_write(&block, 33, proposed)
        .expect("r33 plan");
    assert_eq!(plan.byte_diff().len(), 1);
    assert_eq!(plan.byte_diff()[0].block_offset, 33 * 8);
    let plan_id = plan.id();
    let expected_block = plan.expected_block().to_vec();
    assert_eq!(&expected_block[264..272], &proposed);

    let confirmation = session.confirm_plan(&plan).expect("confirm");
    push_bank4_block_read(&handle, 7, &block_bytes);
    push_ack(&handle, 7, 33);
    push_bank4_block_read(&handle, 7, &expected_block);

    let outcome = session.apply(plan, Some(confirmation)).expect("apply");
    assert_eq!(outcome.plan_id, plan_id);
    assert_eq!(outcome.kind, PlanKind::RecordUpdate);
    assert_eq!(outcome.block, 7);
    assert_eq!(outcome.record, 33);
    assert_eq!(
        outcome.flags,
        VerificationFlags {
            ack_received: true,
            readback_matches: true,
            dsp_effect_verified: false,
            persisted_verified: false,
        }
    );
    assert_eq!(outcome.ack.response_key(), [1, 0, 4, 7, 0x21, 0, 0]);
    assert!(!outcome.ack.dsp_applied_verified());
    assert!(!outcome.ack.persisted_verified());
    assert_eq!(outcome.readback_block, expected_block);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert!(!session.dsp_effect_verified());
    assert!(!session.persisted_verified());

    // Exact golden write frame + read requests; ACK alone sets neither DSP nor
    // persistence flags.
    let sent = handle.sent();
    assert_eq!(sent.len(), 3);
    let read_request = padded_report_hex(BLOCK7_READ_REQUEST);
    assert_eq!(sent[0], read_request);
    assert_eq!(sent[1], padded_report_hex(TEST004_R33_BLOCK7_WRITE));
    assert_eq!(sent[2], read_request);
    assert_eq!(count_write_frames(&sent), 1);
}

#[test]
fn mutation_policy_rejects_unknown_records_fields_and_nonconservative_values() {
    let handle = ScriptedHandle::new();
    let session = open_writable(&handle);
    let block_bytes = mutation_block();
    let block = bank4_block_read(5, &block_bytes);

    // Record index beyond protocol maximum.
    assert_eq!(
        session.plan_record_write(&block, 0x25, [0; 8]),
        Err(PlanError::InvalidRecord { record: 0x25 })
    );

    // r34/r35/r36 (opaque records + limiter candidate records) are read-only.
    for record in [0x22_u8, 0x23, 0x24] {
        let old = record_of(&block_bytes, record);
        let mut proposed = old;
        proposed[0] ^= 1;
        assert_eq!(
            session.plan_record_write(&block, record, proposed),
            Err(PlanError::UnsupportedMutation(
                MutationError::UnsupportedRecord { record }
            ))
        );
        // Even a no-op plan on an unknown record is refused.
        assert_eq!(
            session.plan_record_write(&block, record, old),
            Err(PlanError::UnsupportedMutation(
                MutationError::UnsupportedRecord { record }
            ))
        );
    }

    // r31 bytes 6 and 7 are UNKNOWN and preserved.
    for offset in [6_usize, 7] {
        let old = record_of(&block_bytes, 31);
        let mut proposed = old;
        proposed[offset] ^= 1;
        assert_eq!(
            session.plan_record_write(&block, 31, proposed),
            Err(PlanError::UnsupportedMutation(
                MutationError::UnsupportedByteMutation {
                    record: 31,
                    offset,
                    predecessor: old[offset],
                    proposed: proposed[offset],
                }
            ))
        );
    }

    // PEQ pad bytes 6 and 7 are UNKNOWN and preserved.
    for offset in [6_usize, 7] {
        let old = record_of(&block_bytes, 17);
        let mut proposed = old;
        proposed[offset] ^= 1;
        assert_eq!(
            session.plan_record_write(&block, 17, proposed),
            Err(PlanError::UnsupportedMutation(
                MutationError::UnsupportedByteMutation {
                    record: 17,
                    offset,
                    predecessor: old[offset],
                    proposed: proposed[offset],
                }
            ))
        );
    }

    // Crossover type/slope/filter-code bytes are unproven and preserved.
    for offset in [2_usize, 3, 6, 7] {
        let old = record_of(&block_bytes, 32);
        let mut proposed = old;
        proposed[offset] ^= 1;
        assert_eq!(
            session.plan_record_write(&block, 32, proposed),
            Err(PlanError::UnsupportedMutation(
                MutationError::CrossoverFilterOrTypeMutation {
                    offset,
                    predecessor: old[offset],
                    proposed: proposed[offset],
                }
            ))
        );
    }

    // Crossover frequency candidate range.
    let old_r32 = record_of(&block_bytes, 32);
    let mut hpf_zero = old_r32;
    hpf_zero[0] = 0;
    hpf_zero[1] = 0;
    assert_eq!(
        session.plan_record_write(&block, 32, hpf_zero),
        Err(PlanError::UnsupportedMutation(
            MutationError::CrossoverFrequencyOutOfRange {
                field: "hpf_freq",
                value: 0,
            }
        ))
    );
    let mut lpf_high = old_r32;
    lpf_high[4..6].copy_from_slice(&20_001_u16.to_le_bytes());
    assert_eq!(
        session.plan_record_write(&block, 32, lpf_high),
        Err(PlanError::UnsupportedMutation(
            MutationError::CrossoverFrequencyOutOfRange {
                field: "lpf_freq",
                value: 20_001,
            }
        ))
    );

    // Non-conservative routing lanes outside {0x00, 0x64}.
    let old_r33 = record_of(&block_bytes, 33);
    let mut bad_lane = old_r33;
    bad_lane[2] = 0x32;
    assert_eq!(
        session.plan_record_write(&block, 33, bad_lane),
        Err(PlanError::UnsupportedMutation(
            MutationError::NonConservativeRoutingLane {
                lane: 2,
                value: 0x32,
            }
        ))
    );
    let mut bad_last = old_r33;
    bad_last[7] = 0x65;
    assert_eq!(
        session.plan_record_write(&block, 33, bad_last),
        Err(PlanError::UnsupportedMutation(
            MutationError::NonConservativeRoutingLane {
                lane: 7,
                value: 0x65,
            }
        ))
    );

    // No-op mutation rejected.
    assert_eq!(
        session.plan_record_write(&block, 31, record_of(&block_bytes, 31)),
        Err(PlanError::NoChange)
    );

    // Allowed conservative mutations succeed (dry-run only).
    let old_peq = record_of(&block_bytes, 17);
    let mut peq = old_peq;
    peq[0] ^= 1;
    assert!(session.plan_record_write(&block, 17, peq).is_ok());
    let old_r31 = record_of(&block_bytes, 31);
    let mut r31 = old_r31;
    r31[1] ^= 1;
    assert!(session.plan_record_write(&block, 31, r31).is_ok());
    let mut r32 = old_r32;
    r32[0..2].copy_from_slice(&61_u16.to_le_bytes());
    assert!(session.plan_record_write(&block, 32, r32).is_ok());
    let mut r33 = old_r33;
    r33[1] = 0x64;
    assert!(session.plan_record_write(&block, 33, r33).is_ok());
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());
    let limiter_writable = LIMITER_CONTROLS_WRITABLE;
    assert!(!limiter_writable);
}

#[test]
fn rmw_preserves_unrelated_block_bytes_and_sends_exact_record() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(21);
    let block_index = 4;
    let block = bank4_block_read(block_index, &block_bytes);
    let old_r31 = record_of(&block_bytes, 31);
    let target_polarity = i64::from(old_r31[1] == 0);
    let proposed =
        patch_r31(&old_r31, OutputField::Polarity, target_polarity).expect("patch r31 polarity");
    assert_eq!(
        proposed[1],
        u8::try_from(target_polarity).expect("polarity byte")
    );
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let expected_block = plan.expected_block().to_vec();
    assert_eq!(&expected_block[248..256], &proposed);
    for offset in 0..296 {
        if !(248..256).contains(&offset) {
            assert_eq!(
                expected_block[offset], block_bytes[offset],
                "unrelated byte {offset} changed"
            );
        }
    }
    assert_eq!(plan.byte_diff().len(), 1);
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    push_bank4_block_read(&handle, block_index, &block_bytes);
    push_ack(&handle, block_index, 31);
    push_bank4_block_read(&handle, block_index, &expected_block);
    let outcome = session.apply(plan, Some(confirmation)).expect("apply RMW");
    assert_eq!(outcome.readback_block, expected_block);
    assert!(outcome.flags.ack_received);
    assert!(outcome.flags.readback_matches);
    assert!(!outcome.flags.dsp_effect_verified);
    assert!(!outcome.flags.persisted_verified);

    let sent = handle.sent();
    assert_eq!(sent.len(), 3);
    let write_frame = decode_report_message(&sent[1]);
    assert_eq!(write_frame.kind, 0xA1);
    assert_eq!(write_frame.address, TEST_ADDRESS);
    assert_eq!(write_frame.slot, 0);
    assert_eq!(write_frame.group, 4);
    assert_eq!(write_frame.index, block_index);
    assert_eq!(write_frame.selector, 31);
    assert_eq!(write_frame.echo, [0, 0]);
    assert_eq!(write_frame.payload, proposed.to_vec());
    assert_eq!(count_write_frames(&sent), 1);
    // RMW preserved unknown bytes 6..7 and every other record byte-for-byte.
    assert_eq!(outcome.readback_block[254..256], old_r31[6..8]);
    assert_eq!(
        outcome.readback_block[0x22 * 8..0x25 * 8],
        block_bytes[0x22 * 8..0x25 * 8]
    );
}

#[test]
fn timeout_before_send_is_not_unknown_after_write_and_requires_recovery() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(2);
    let block = bank4_block_read(0, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    // Precondition block read times out: no write frame may be sent.
    let error = session
        .apply(plan.clone(), Some(confirmation))
        .expect_err("precondition timeout");
    assert!(matches!(
        &error,
        ApplyError::PreconditionReadFailed {
            source: SessionError::Transport(TransportError::Timeout)
        }
    ));
    let sent = handle.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        decode_report_message(&sent[0]).kind,
        0xA2,
        "only the read precondition request was sent"
    );
    assert_eq!(count_write_frames(&sent), 0);
    assert!(session.is_faulted());
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::Clear,
        "no write was attempted, so state is not UnknownAfterTimeout"
    );

    // Further plan/apply attempts are rejected without I/O until recovery.
    assert_eq!(
        session.plan_record_write(&block, 31, proposed),
        Err(PlanError::SessionFaulted)
    );
    assert_eq!(session.apply(plan, None), Err(ApplyError::SessionFaulted));
    assert_eq!(handle.sent_count(), 1);

    push_bank4_block_read(&handle, 0, &block_bytes);
    let recovered = session.recover_by_readback(0).expect("recover");
    assert_eq!(recovered.bytes, block_bytes);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
}

#[test]
fn timeout_after_send_ack_sets_unknown_after_timeout_no_retry_until_recovery() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(5);
    let block_index = 6;
    let block = bank4_block_read(block_index, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    // Precondition read succeeds; ACK receive times out.
    push_bank4_block_read(&handle, block_index, &block_bytes);
    let error = session
        .apply(plan.clone(), Some(confirmation))
        .expect_err("ACK timeout");
    match error {
        ApplyError::WriteUnknownAfterTimeout {
            stage,
            flags,
            cause,
        } => {
            assert_eq!(stage, ApplyStage::AckReceive);
            assert_eq!(flags, VerificationFlags::default());
            assert_eq!(cause, ApplyFailureCause::Transport(TransportError::Timeout));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let sent = handle.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(decode_report_message(&sent[0]).kind, 0xA2);
    let write_frame = decode_report_message(&sent[1]);
    assert_eq!(write_frame.kind, 0xA1);
    assert_eq!(write_frame.payload, proposed.to_vec());
    assert_eq!(count_write_frames(&sent), 1, "no blind retry");
    assert!(session.is_faulted());
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: block_index,
            record: 31,
        }
    );

    // Further plan/confirm/apply/read attempts are rejected without sends.
    assert_eq!(
        session.plan_record_write(&block, 31, proposed),
        Err(PlanError::WriteStateUnknown {
            block: block_index,
            record: 31,
        })
    );
    assert!(matches!(
        session.confirm_plan(&plan),
        Err(PlanError::WriteStateUnknown {
            block,
            record,
        }) if block == block_index && record == 31
    ));
    assert_eq!(
        session.apply(plan, None),
        Err(ApplyError::WriteStateUnknown {
            block: block_index,
            record: 31,
        })
    );
    assert_eq!(
        session.read_block(BankGroup::Bank4, block_index),
        Err(SessionError::WriteStateUnknown {
            block: block_index,
            record: 31,
        })
    );
    assert_eq!(handle.sent_count(), 2);

    // Failed recovery keeps the unknown state.
    assert_eq!(
        session.recover_by_readback(block_index),
        Err(SessionError::Transport(TransportError::Timeout))
    );
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: block_index,
            record: 31,
        }
    );

    // Explicit safe readback recovery clears the latch.
    push_bank4_block_read(&handle, block_index, &block_bytes);
    let recovered = session
        .recover_by_readback(block_index)
        .expect("recovery readback");
    assert_eq!(recovered.bytes, block_bytes);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert!(session.plan_record_write(&block, 31, proposed).is_ok());
}

#[test]
fn timeout_during_send_sets_unknown_after_timeout_no_retry() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(8);
    let block = bank4_block_read(1, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    // Precondition read send succeeds; the write send itself times out.
    handle.push_send_ok();
    handle.push_send_error(TransportError::Timeout);
    push_bank4_block_read(&handle, 1, &block_bytes);

    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("send timeout");
    match error {
        ApplyError::WriteUnknownAfterTimeout {
            stage,
            flags,
            cause,
        } => {
            assert_eq!(stage, ApplyStage::Send);
            assert_eq!(flags, VerificationFlags::default());
            assert_eq!(cause, ApplyFailureCause::Transport(TransportError::Timeout));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let sent = handle.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(count_write_frames(&sent), 1, "write attempt occurred once");
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: 1,
            record: 31,
        }
    );
    assert!(session.is_faulted());
}

#[test]
fn readback_mismatch_is_structured_no_rollback_and_requires_recovery() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(13);
    let block_index = 3;
    let block = bank4_block_read(block_index, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let expected_block = plan.expected_block().to_vec();
    let mut wrong_readback = expected_block.clone();
    wrong_readback[0] ^= 0x40;
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    push_bank4_block_read(&handle, block_index, &block_bytes);
    push_ack(&handle, block_index, 31);
    push_bank4_block_read(&handle, block_index, &wrong_readback);

    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("readback mismatch");
    match error {
        ApplyError::ReadbackMismatch {
            flags,
            block,
            record,
            expected_block: expected,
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
            assert_eq!(block, block_index);
            assert_eq!(record, 31);
            assert_eq!(expected, expected_block);
            assert_eq!(actual_block, wrong_readback);
            assert_eq!(
                diff,
                vec![zac009_core::ReadbackDiff {
                    offset: 0,
                    expected: expected_block[0],
                    actual: wrong_readback[0],
                }]
            );
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let sent = handle.sent();
    assert_eq!(sent.len(), 3);
    assert_eq!(count_write_frames(&sent), 1, "no automatic rollback");
    assert!(session.is_faulted());
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: block_index,
            record: 31,
        }
    );
}

#[test]
fn readback_failure_reports_ack_received_and_unknown_state() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(14);
    let block = bank4_block_read(2, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");

    push_bank4_block_read(&handle, 2, &block_bytes);
    push_ack(&handle, 2, 31);
    // No readback response queued -> readback times out.

    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("readback timeout");
    match error {
        ApplyError::ReadbackFailed { flags, source } => {
            assert_eq!(
                flags,
                VerificationFlags {
                    ack_received: true,
                    readback_matches: false,
                    dsp_effect_verified: false,
                    persisted_verified: false,
                }
            );
            assert_eq!(source, SessionError::Transport(TransportError::Timeout));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(handle.sent_count(), 3);
    assert_eq!(count_write_frames(&handle.sent()), 1);
    assert!(session.is_faulted());
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: 2,
            record: 31,
        }
    );
}

#[test]
fn ack_rejection_or_mismatched_ack_is_structured_and_not_retried() {
    // Device validation error 0x52.
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let block_bytes = pattern_block(15);
    let block = bank4_block_read(0, &block_bytes);
    let proposed = proposed_r31_with_enable_flip(&block_bytes);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    push_bank4_block_read(&handle, 0, &block_bytes);
    let error_frame = Frame::new(0x52, TEST_ADDRESS, 0, 4, 0, 31, [0, 0], Vec::new())
        .expect("device error frame");
    handle.push_frame_reports(&error_frame);
    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("0x52 must reject");
    assert!(matches!(
        error,
        ApplyError::AckRejected {
            flags: VerificationFlags {
                ack_received: false,
                readback_matches: false,
                dsp_effect_verified: false,
                persisted_verified: false,
            },
            protocol: zac009_protocol::ProtocolError::DeviceValidationError { .. },
        }
    ));
    assert_eq!(handle.sent_count(), 2);
    assert_eq!(count_write_frames(&handle.sent()), 1);
    assert_eq!(
        session.write_recovery_state(),
        WriteRecoveryState::WriteUnknownAfterTimeout {
            block: 0,
            record: 31,
        }
    );

    // Stale/mismatched ACK key.
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let plan = session
        .plan_record_write(&block, 31, proposed)
        .expect("plan");
    let confirmation = session.confirm_plan(&plan).expect("confirm");
    push_bank4_block_read(&handle, 0, &block_bytes);
    let wrong_ack =
        Frame::new(0x51, TEST_ADDRESS, 0, 4, 0, 32, [0, 0], Vec::new()).expect("wrong ACK");
    handle.push_frame_reports(&wrong_ack);
    let error = session
        .apply(plan, Some(confirmation))
        .expect_err("wrong ACK key must reject");
    assert!(matches!(
        error,
        ApplyError::AckRejected {
            protocol: zac009_protocol::ProtocolError::ResponseHeaderMismatch { .. },
            ..
        }
    ));
    assert_eq!(handle.sent_count(), 2);
    assert_eq!(count_write_frames(&handle.sent()), 1);
    assert!(session.is_faulted());
}

#[test]
fn explicit_restore_path_and_snapshot_roundtrip() {
    let handle = ScriptedHandle::new();
    let mut session = open_writable(&handle);
    let original = pattern_block(7);
    let block_index = 7;

    // Capture a session snapshot: only a block read, metadata preserved, mode
    // unknown (None) and never invented.
    push_bank4_block_read(&handle, block_index, &original);
    let snapshot = session.snapshot_block(block_index).expect("snapshot");
    assert_eq!(handle.sent_count(), 1);
    assert_eq!(decode_report_message(&handle.sent()[0]).kind, 0xA2);
    assert_eq!(snapshot.address(), TEST_ADDRESS);
    assert_eq!(snapshot.device(), &test_identity());
    assert_eq!(snapshot.firmware_version(), "MLPH-EV1.03");
    assert_eq!(snapshot.group(), BankGroup::Bank4);
    assert_eq!(snapshot.block(), block_index);
    assert_eq!(snapshot.bytes(), original.as_slice());
    assert_eq!(snapshot.mode(), None);
    assert_eq!(snapshot.sha256_hex().len(), 64);
    assert_eq!(
        snapshot.record(31).expect("record"),
        record_of(&original, 31)
    );

    // Deterministic BlockSnapshot encode/decode roundtrip + integrity checks.
    let encoded = snapshot.encode().expect("encode block snapshot");
    assert_eq!(
        BlockSnapshot::decode(&encoded).expect("decode block snapshot"),
        snapshot
    );
    let mut corrupt = encoded.clone();
    let last = corrupt.len() - 1;
    corrupt[last] ^= 0x01;
    assert_eq!(
        BlockSnapshot::decode(&corrupt),
        Err(SnapshotError::ChecksumMismatch)
    );
    assert_eq!(
        BlockSnapshot::decode(&encoded[..16]),
        Err(SnapshotError::Truncated)
    );

    // DeviceSnapshot capture including raw G0/G1/G2 + encode/decode roundtrip.
    handle.clear_sent();
    push_bank4_block_read(&handle, block_index, &original);
    let g0 = [4, 0, 1, 0, 0, 0, 0, 0];
    let g1 = [0x3c, 0, 0x19, 0, 0, 0x32, 1, 0];
    let g2 = [6, 0x0c, 0x0f, 0x12, 0x16, 0x17, 0, 0];
    push_global_read(&handle, 2, g0);
    push_global_read(&handle, 5, g1);
    push_global_read(&handle, 6, g2);
    let device_snapshot = session
        .snapshot_device(&[block_index], true)
        .expect("device snapshot");
    assert_eq!(device_snapshot.address(), TEST_ADDRESS);
    assert_eq!(device_snapshot.device(), &test_identity());
    assert_eq!(device_snapshot.firmware_version(), "MLPH-EV1.03");
    assert_eq!(device_snapshot.mode(), None);
    assert_eq!(device_snapshot.blocks().len(), 1);
    assert_eq!(device_snapshot.bank4_block(block_index), Some(&snapshot));
    let mut expected_globals = [0_u8; 24];
    expected_globals[0..8].copy_from_slice(&g0);
    expected_globals[8..16].copy_from_slice(&g1);
    expected_globals[16..24].copy_from_slice(&g2);
    assert_eq!(device_snapshot.globals(), Some(&expected_globals));
    let encoded_device = device_snapshot.encode().expect("encode device snapshot");
    assert_eq!(
        DeviceSnapshot::decode(&encoded_device).expect("decode device snapshot"),
        device_snapshot
    );
    let mut corrupt_device = encoded_device;
    let last = corrupt_device.len() - 1;
    corrupt_device[last] ^= 0x01;
    assert_eq!(
        DeviceSnapshot::decode(&corrupt_device),
        Err(SnapshotError::ChecksumMismatch)
    );

    // Snapshot metadata must match the session before planning from it.
    let mismatch = BlockSnapshot::new(
        TEST_ADDRESS,
        test_identity(),
        "MLPH-EV1.04",
        BankGroup::Bank4,
        block_index,
        original.clone(),
        None,
    )
    .expect("mismatch snapshot");
    let proposed = proposed_r31_with_enable_flip(&original);
    assert_eq!(
        session.plan_record_write_from_snapshot(&mismatch, 31, proposed),
        Err(PlanError::SnapshotMismatch {
            detail: "firmware version differs"
        })
    );
    let snapshot_plan = session
        .plan_record_write_from_snapshot(&snapshot, 31, proposed)
        .expect("plan from matching snapshot");
    assert_eq!(snapshot_plan.kind(), PlanKind::RecordUpdate);
    assert_eq!(snapshot_plan.predecessor_block(), snapshot.bytes());
    assert_eq!(snapshot_plan.proposed_record(), &proposed);

    // Current block has a changed r31 relative to the snapshot.
    let old_r31 = record_of(&original, 31);
    let changed_polarity = i64::from(old_r31[1] == 0);
    let current_r31 =
        patch_r31(&old_r31, OutputField::Polarity, changed_polarity).expect("current r31");
    let mut current_bytes = original.clone();
    current_bytes[248..256].copy_from_slice(&current_r31);
    let current_block = bank4_block_read(block_index, &current_bytes);

    handle.clear_sent();
    let restore_plan = session
        .plan_restore_record(&snapshot, &current_block, 31)
        .expect("restore plan");
    assert_eq!(
        handle.sent(),
        Vec::<Vec<u8>>::new(),
        "restore plan is dry-run"
    );
    assert_eq!(restore_plan.kind(), PlanKind::Restore);
    assert!(restore_plan.is_restore());
    assert_eq!(restore_plan.block(), block_index);
    assert_eq!(restore_plan.record(), 31);
    assert_eq!(restore_plan.predecessor_block(), current_bytes.as_slice());
    assert_eq!(restore_plan.predecessor_record(), &current_r31);
    assert_eq!(restore_plan.proposed_record(), &old_r31);
    assert_eq!(restore_plan.expected_block(), original.as_slice());

    // Whole-block restore planning returns per-record explicit plans only.
    let block_restore_plans = session
        .plan_restore_block(&snapshot, &current_block)
        .expect("block restore plans");
    assert_eq!(block_restore_plans.len(), 1);
    assert_eq!(block_restore_plans[0].record(), 31);
    assert!(block_restore_plans[0].is_restore());
    let already_matching = bank4_block_read(block_index, &original);
    let empty_plans = session
        .plan_restore_block(&snapshot, &already_matching)
        .expect("empty restore plans");
    assert_eq!(empty_plans, Vec::<zac009_core::WritePlan>::new());

    // Restore obeys the same safety gates: r34 cannot be restored and r31
    // unknown bytes 6..7 cannot be restored.
    let mut r34_current = original.clone();
    r34_current[0x22 * 8] ^= 1;
    assert_eq!(
        session.plan_restore_record(
            &snapshot,
            &bank4_block_read(block_index, &r34_current),
            0x22
        ),
        Err(PlanError::UnsupportedMutation(
            MutationError::UnsupportedRecord { record: 0x22 }
        ))
    );
    let mut unknown_r31_current = original.clone();
    unknown_r31_current[254] ^= 1;
    assert_eq!(
        session.plan_restore_record(
            &snapshot,
            &bank4_block_read(block_index, &unknown_r31_current),
            31
        ),
        Err(PlanError::UnsupportedMutation(
            MutationError::UnsupportedByteMutation {
                record: 31,
                offset: 6,
                predecessor: unknown_r31_current[254],
                proposed: original[254],
            }
        ))
    );

    // Explicit apply/apply_restore paths are separated.
    let update_proposed = {
        let mut value = current_r31;
        value[0] = u8::from(value[0] != 1);
        value
    };
    let update_plan = session
        .plan_record_write(&current_block, 31, update_proposed)
        .expect("update plan");
    assert_eq!(
        session.apply_restore(update_plan, None),
        Err(ApplyError::WrongPlanKind {
            expected: PlanKind::Restore,
            actual: PlanKind::RecordUpdate,
        })
    );
    let restore_confirmation = session
        .confirm_plan(&restore_plan)
        .expect("confirm restore");
    assert_eq!(
        session.apply(restore_plan.clone(), Some(restore_confirmation)),
        Err(ApplyError::WrongPlanKind {
            expected: PlanKind::RecordUpdate,
            actual: PlanKind::Restore,
        })
    );
    assert_eq!(handle.sent(), Vec::<Vec<u8>>::new());

    // Restore apply performs precondition, write, ACK and full readback.
    let restore_confirmation = session
        .confirm_plan(&restore_plan)
        .expect("confirm restore");
    push_bank4_block_read(&handle, block_index, &current_bytes);
    push_ack(&handle, block_index, 31);
    push_bank4_block_read(&handle, block_index, &original);
    let outcome = session
        .apply_restore(restore_plan.clone(), Some(restore_confirmation))
        .expect("apply restore");
    assert_eq!(outcome.kind, PlanKind::Restore);
    assert_eq!(
        outcome.flags,
        VerificationFlags {
            ack_received: true,
            readback_matches: true,
            dsp_effect_verified: false,
            persisted_verified: false,
        }
    );
    assert_eq!(outcome.readback_block, original);
    let sent = handle.sent();
    assert_eq!(sent.len(), 3);
    assert_eq!(count_write_frames(&sent), 3 - 2);
    let write_frame = decode_report_message(&sent[1]);
    assert_eq!(write_frame.kind, 0xA1);
    assert_eq!(write_frame.payload, old_r31.to_vec());

    // Stale restore is rejected with no write sent.
    handle.clear_sent();
    let restore_confirmation = session
        .confirm_plan(&restore_plan)
        .expect("confirm stale restore");
    push_bank4_block_read(&handle, block_index, &original);
    assert!(matches!(
        session.apply_restore(restore_plan, Some(restore_confirmation)),
        Err(ApplyError::StalePlan { .. })
    ));
    assert_eq!(handle.sent_count(), 1);
    assert_eq!(count_write_frames(&handle.sent()), 0);
}
