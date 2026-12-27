mod common;

use std::time::Duration;

use common::{
    ScriptedHandle, TEST_ADDRESS, from_hex, open_read_only, padded_report_hex, pattern_block,
    push_bank4_block_read, push_global_read, push_version_ok, test_identity,
};
use zac009_core::{
    PlanError, Session, SessionConfig, SessionError, WritePolicy, WriteRecoveryState,
};
use zac009_protocol::{BankGroup, Frame, GlobalIndex, ProtocolError};
use zac009_transport::{ConnectionState, TransportError};

const VERSION_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 09 04 00 00 00 00 00 AE AA";
const VERSION_RESPONSE_FRAME: &str =
    "77 77 77 EE 53 01 00 09 04 00 00 00 0B 00 4D 4C 50 48 2D 45 56 31 2E 30 33 6F AA";
const G0_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 09 02 00 00 00 00 00 A8 AA";
const G1_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 09 05 00 00 00 00 00 AF AA";
const BANK4_BLOCK7_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 04 07 77 00 00 00 00 D7 AA";
const BANK3_BLOCK4_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 03 04 77 00 00 00 00 D3 AA";
// Exact fixture test-009-G1-20261223T142626Z/g1_after_reports.bin.
const TEST009_G1_AFTER_REPORT: &str = "777777ee530100090500000008003c0019000032010040aa00000000000000000000000000000000000000000000000000000000000000000000000000000000";
// Exact fixture test-009-G1-20261223T142626Z/before_readback_reports.bin.
const TEST009_BLOCK7_REPORTS: &str = concat!(
    "777777ee530100040777000028011400e001700000001900e001700000003f00510270000000280071027000000032005802000000003f0058022c0000005000",
    "580200000000c0004e02560000007d00580200000000a000580200000000c800580200000000fa00580200000000204ee00100000000064a060200000000f401",
    "5802000000001a384e027000000020035802000000000703510270000000e2045802000000004006580270000000d007580270000000c4095802000000004e0c",
    "580200000000a00f580270000000203c500270000000d82a530200000000401f580200000000204ee001000000007141010211000000803e690270000000204e",
    "50022701000001005802000000063c000001803e0001640000000000000004003800f4010100a4013800f40100010000000000000000b4aa0000000000000000",
);
const TEST009_BLOCK7_PAYLOAD: &str = concat!(
    "1400e001700000001900e001700000003f00510270000000280071027000000032005802000000003f0058022c0000005000",
    "580200000000c0004e02560000007d00580200000000a000580200000000c800580200000000fa00580200000000204ee00100000000064a060200000000f401",
    "5802000000001a384e027000000020035802000000000703510270000000e2045802000000004006580270000000d007580270000000c4095802000000004e0c",
    "580200000000a00f580270000000203c500270000000d82a530200000000401f580200000000204ee001000000007141010211000000803e690270000000204e",
    "50022701000001005802000000063c000001803e0001640000000000000004003800f4010100a4013800f40100010000000000000000",
);

#[test]
fn open_only_reads_version_and_defaults_read_only() {
    let handle = ScriptedHandle::new();
    handle.push_receive(padded_report_hex(VERSION_RESPONSE_FRAME));
    let session = Session::open(
        handle.transport(),
        SessionConfig::new(TEST_ADDRESS, Duration::from_secs(1)),
    )
    .expect("open");

    assert_eq!(session.session_id().raw(), session.session_id().raw());
    assert_eq!(session.address(), TEST_ADDRESS);
    assert_eq!(session.timeout(), Duration::from_secs(1));
    assert_eq!(session.write_policy(), WritePolicy::ReadOnly);
    assert_eq!(session.device_identity(), &test_identity());
    assert_eq!(session.firmware_version(), Some("MLPH-EV1.03"));
    assert_eq!(session.version_bytes(), Some(*b"MLPH-EV1.03"));
    assert!(session.is_verified());
    assert!(!session.is_faulted());
    assert!(!session.is_closed());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert!(!session.dsp_effect_verified());
    assert!(!session.persisted_verified());
    assert_eq!(session.identity().session_id, session.session_id());

    // Exactly one version read; no auto global/block write, reset or save.
    assert_eq!(
        handle.sent(),
        vec![padded_report_hex(VERSION_REQUEST_FRAME)]
    );
    assert_eq!(handle.sent_count(), 1);

    assert_eq!(SessionConfig::default().write_policy, WritePolicy::ReadOnly);
    assert_eq!(SessionConfig::default().address, 1);
    assert!(SessionConfig::default().timeout > Duration::ZERO);

    // Default (ReadOnly) policy rejects plan construction without I/O.
    let block = common::bank4_block_read(0, &pattern_block(1));
    let proposed = common::proposed_r31_with_enable_flip(&block.bytes);
    assert_eq!(
        session.plan_record_write(&block, 31, proposed),
        Err(PlanError::WritePolicyDenied)
    );
    assert_eq!(handle.sent_count(), 1);
}

#[test]
fn open_rejects_wrong_version_with_only_version_read() {
    let handle = ScriptedHandle::new();
    let wrong = Frame::new(
        0x53,
        TEST_ADDRESS,
        0,
        9,
        4,
        0,
        [0, 0],
        b"MLPH-EV1.04".to_vec(),
    )
    .expect("wrong version frame");
    handle.push_frame_reports(&wrong);
    let Err(error) = Session::open(handle.transport(), SessionConfig::default()) else {
        panic!("wrong firmware version must not open");
    };
    assert_eq!(
        error,
        SessionError::UnsupportedVersion {
            payload: b"MLPH-EV1.04".to_vec()
        }
    );
    assert_eq!(
        handle.sent(),
        vec![padded_report_hex(VERSION_REQUEST_FRAME)]
    );
}

#[test]
fn version_global_and_block_reads_roundtrip_with_golden_frames() {
    let handle = ScriptedHandle::new();
    handle.push_receive(padded_report_hex(VERSION_RESPONSE_FRAME));
    let mut session = Session::open(
        handle.transport(),
        SessionConfig::new(TEST_ADDRESS, Duration::from_secs(1)),
    )
    .expect("open");
    assert_eq!(
        handle.sent(),
        vec![padded_report_hex(VERSION_REQUEST_FRAME)]
    );
    handle.clear_sent();

    // G1 golden response fixture and golden request.
    handle.push_receive(from_hex(TEST009_G1_AFTER_REPORT));
    let global = session.read_global(GlobalIndex::G1).expect("G1 read");
    assert_eq!(global.index, GlobalIndex::G1);
    assert_eq!(
        global.bytes,
        [0x3c, 0x00, 0x19, 0x00, 0x00, 0x32, 0x01, 0x00]
    );
    assert_eq!(handle.sent(), vec![padded_report_hex(G1_REQUEST_FRAME)]);
    handle.clear_sent();

    // Bank04 block 7 fixture response; typed read_record extracts r31.
    let raw_reports = from_hex(TEST009_BLOCK7_REPORTS);
    assert_eq!(raw_reports.len(), 5 * 64);
    for report in raw_reports.chunks_exact(64) {
        handle.push_receive(report.to_vec());
    }
    let record_read = session.read_record(7, 31).expect("record r31 read");
    let expected_payload = from_hex(TEST009_BLOCK7_PAYLOAD);
    assert_eq!(record_read.block, 7);
    assert_eq!(record_read.record, 31);
    assert_eq!(record_read.block_data.bytes, expected_payload);
    assert_eq!(record_read.record_bytes, from_hex("0100580200000006")[..]);
    assert_eq!(
        handle.sent(),
        vec![padded_report_hex(BANK4_BLOCK7_REQUEST_FRAME)]
    );
    handle.clear_sent();

    // Bank03 diagnostic block read uses the golden Bank03 request frame.
    let mut bank3_payload = pattern_block(9);
    bank3_payload.truncate(288);
    push_bank3_block(&handle, 4, &bank3_payload);
    let bank3 = session
        .read_block(BankGroup::Bank3, 4)
        .expect("Bank03 block 4 read");
    assert_eq!(bank3.group, BankGroup::Bank3);
    assert_eq!(bank3.block, 4);
    assert_eq!(bank3.bytes, bank3_payload);
    assert_eq!(
        handle.sent(),
        vec![padded_report_hex(BANK3_BLOCK4_REQUEST_FRAME)]
    );
    handle.clear_sent();

    // Public version re-read uses the golden request/response pair again.
    handle.push_receive(padded_report_hex(VERSION_RESPONSE_FRAME));
    let version = session.read_version().expect("version re-read");
    assert_eq!(version, *b"MLPH-EV1.03");
    assert_eq!(
        handle.sent(),
        vec![padded_report_hex(VERSION_REQUEST_FRAME)]
    );
}

fn push_bank3_block(handle: &ScriptedHandle, block: u8, payload: &[u8]) {
    let frame = Frame::new(
        0x53,
        TEST_ADDRESS,
        0,
        3,
        block,
        0x77,
        [0, 0],
        payload.to_vec(),
    )
    .expect("bank3 response frame");
    handle.push_frame_reports(&frame);
}

#[test]
fn stale_mismatched_response_is_structured_and_faults_without_retry() {
    let handle = ScriptedHandle::new();
    let mut session = open_read_only(&handle);

    // Respond to a G1 request with a G0-keyed reply (stale/mismatched key).
    push_global_read(&handle, 2, [0; 8]);
    let error = session
        .read_global(GlobalIndex::G1)
        .expect_err("mismatched response must fail");
    assert_eq!(
        error,
        SessionError::Protocol(ProtocolError::ResponseHeaderMismatch {
            expected: [1, 0, 9, 5, 0, 0, 0],
            actual: [1, 0, 9, 2, 0, 0, 0],
        })
    );
    assert!(session.is_faulted());
    assert_eq!(handle.sent_count(), 1);
    assert_eq!(handle.sent()[0], padded_report_hex(G1_REQUEST_FRAME));

    // Faulted session rejects further reads without any retry send.
    assert!(matches!(
        session.read_global(GlobalIndex::G1),
        Err(SessionError::Faulted)
    ));
    assert_eq!(handle.sent_count(), 1);
}

#[test]
fn unexpected_response_type_and_device_error_are_structured() {
    let handle = ScriptedHandle::new();
    let mut session = open_read_only(&handle);
    let ack_frame =
        Frame::new(0x51, TEST_ADDRESS, 0, 9, 2, 0, [0, 0], Vec::new()).expect("ACK frame");
    handle.push_frame_reports(&ack_frame);
    assert_eq!(
        session.read_global(GlobalIndex::G0),
        Err(SessionError::Protocol(
            ProtocolError::UnexpectedResponseType {
                expected: 0x53,
                actual: 0x51,
            }
        ))
    );
    assert!(session.is_faulted());
    assert_eq!(handle.sent_count(), 1);

    let handle = ScriptedHandle::new();
    let mut session = open_read_only(&handle);
    let error_frame = Frame::new(0x52, TEST_ADDRESS, 0, 9, 2, 0, [0xAA, 0xBB], Vec::new())
        .expect("device error frame");
    handle.push_frame_reports(&error_frame);
    let error = session
        .read_global(GlobalIndex::G0)
        .expect_err("device error must fail");
    assert!(matches!(
        error,
        SessionError::Protocol(ProtocolError::DeviceValidationError { .. })
    ));
    assert!(session.is_faulted());
    assert_eq!(handle.sent_count(), 1);
}

#[test]
fn read_timeout_faults_and_requires_explicit_readback_recovery() {
    let handle = ScriptedHandle::new();
    let mut session = open_read_only(&handle);

    // No response queued: deterministic timeout, no blind retry.
    assert_eq!(
        session.read_global(GlobalIndex::G0),
        Err(SessionError::Transport(TransportError::Timeout))
    );
    assert_eq!(handle.sent(), vec![padded_report_hex(G0_REQUEST_FRAME)]);
    assert!(session.is_faulted());
    assert!(matches!(
        session.read_global(GlobalIndex::G0),
        Err(SessionError::Faulted)
    ));
    assert_eq!(handle.sent_count(), 1);

    // Recovery is explicit and validated.
    assert_eq!(
        session.recover_by_readback(0),
        Err(SessionError::Transport(TransportError::Timeout))
    );
    assert!(session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);

    let block = pattern_block(4);
    push_bank4_block_read(&handle, 0, &block);
    let recovered = session.recover_by_readback(0).expect("recovery readback");
    assert_eq!(recovered.bytes, block);
    assert!(!session.is_faulted());
    assert_eq!(session.write_recovery_state(), WriteRecoveryState::Clear);
    assert_eq!(
        session.recover_by_readback(0),
        Err(SessionError::RecoveryNotRequired)
    );

    // Session is usable again after explicit recovery.
    push_global_read(&handle, 0x02, [1, 2, 3, 4, 5, 6, 7, 8]);
    let g0 = session
        .read_global(GlobalIndex::G0)
        .expect("G0 after recovery");
    assert_eq!(g0.bytes, [1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn transfer_state_and_close_are_respected() {
    let handle = ScriptedHandle::new();
    push_version_ok(&handle);
    let mut session = Session::open(
        handle.transport(),
        SessionConfig::new(TEST_ADDRESS, Duration::from_secs(1)),
    )
    .expect("open");
    session.close().expect("close");
    assert!(session.is_closed());
    assert_eq!(session.read_version(), Err(SessionError::Closed));
}

#[test]
fn transport_disconnected_state_is_reported() {
    // Build a transport whose state reports Disconnected via a local wrapper.
    struct DisconnectedTransport {
        identity: zac009_transport::DeviceIdentity,
    }
    impl zac009_transport::Transport for DisconnectedTransport {
        fn identity(&self) -> &zac009_transport::DeviceIdentity {
            &self.identity
        }
        fn state(&self) -> ConnectionState {
            ConnectionState::Disconnected
        }
        fn send(&mut self, _message: &[u8], _timeout: Duration) -> Result<(), TransportError> {
            Err(TransportError::Disconnected)
        }
        fn receive(&mut self, _timeout: Duration) -> Result<Vec<u8>, TransportError> {
            Err(TransportError::Disconnected)
        }
    }

    let transport = DisconnectedTransport {
        identity: test_identity(),
    };
    let Err(error) = Session::open(transport, SessionConfig::default()) else {
        panic!("disconnected transport must not open");
    };
    assert_eq!(error, SessionError::Disconnected);
}
