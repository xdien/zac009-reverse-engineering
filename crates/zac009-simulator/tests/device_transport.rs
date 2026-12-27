#![allow(clippy::too_many_lines)]

mod common;

use std::str::FromStr;
use std::time::Duration;

use common::{
    TEST_ADDRESS, default_globals, from_hex, global_request, global_write_frame, pattern_block,
    request_report, to_hex, version_request, write_frame,
};
use zac009_protocol::{
    Frame, GlobalIndex, HID_REPORT_SIZE, ProtocolError, ReadRequest, VersionRead,
    decode_read_response,
};
use zac009_simulator::{
    APP_VERSION_BYTES, APP_VERSION_STR, BANK03_BLOCK_SIZE, BANK03_TOTAL_SIZE, BANK04_BLOCK_SIZE,
    BANK04_TOTAL_SIZE, DEFAULT_GLOBALS, FaultKind, FaultParams, LogDirection, LogEntry,
    SimulatorDevice, SimulatorError, SimulatorTransport, SimulatorTransportConfig, sha256_hex,
};
use zac009_transport::{ConnectionState, Transport};

const VERSION_REQUEST_HEX: &str = "777777eea2010009040000000000aeaa";
const VERSION_RESPONSE_HEX: &str = "777777ee53010009040000000b004d4c50482d4556312e30336faa";

#[test]
fn defaults_and_explicit_constructor_validation() {
    let device = SimulatorDevice::new();
    assert_eq!(device.version(), "MLPH-EV1.03");
    assert_eq!(device.version(), APP_VERSION_STR);
    assert_eq!(device.version_bytes(), *b"MLPH-EV1.03");
    assert_eq!(device.version_bytes(), APP_VERSION_BYTES);
    assert_eq!(device.read_bank4(), vec![0_u8; BANK04_TOTAL_SIZE]);
    assert_eq!(device.read_bank3(), vec![0_u8; BANK03_TOTAL_SIZE]);
    assert_eq!(device.read_globals_raw(), DEFAULT_GLOBALS);
    assert_eq!(
        device.read_global(GlobalIndex::G0),
        from_hex("0400010000000000")[..]
    );
    assert_eq!(
        device.read_global(GlobalIndex::G1),
        from_hex("3c00190000320100")[..]
    );
    assert_eq!(
        device.read_global(GlobalIndex::G2),
        from_hex("060c0f1216170000")[..]
    );
    assert_eq!(device.eeprom_bank4(), vec![0_u8; BANK04_TOTAL_SIZE]);
    assert_eq!(device.eeprom_globals_raw(), DEFAULT_GLOBALS);
    assert_eq!(device.dirty_mask(), 0);
    assert!(!device.globals_dirty());
    assert!(!device.pending_flush());
    assert_eq!(device.log_len(), 0);

    let mut bank04 = vec![0_u8; BANK04_TOTAL_SIZE];
    bank04[..296].copy_from_slice(&pattern_block(3));
    let bank03 = vec![0x5A_u8; BANK03_TOTAL_SIZE];
    let globals = from_hex("0400010000000000 3c00190000320105 060c0f12161700ff");
    let custom = SimulatorDevice::from_parts(&bank04, &bank03, &globals).expect("custom device");
    assert_eq!(custom.read_bank4_block(0).expect("block"), pattern_block(3));
    assert_eq!(custom.read_bank4_block(9).expect("block"), vec![0_u8; 296]);
    assert_eq!(custom.read_bank3_block(0).expect("block"), vec![0x5A; 288]);
    assert_eq!(custom.read_globals_raw(), globals.as_slice());
    assert_eq!(custom.eeprom_bank4()[..296], pattern_block(3)[..]);
    assert_eq!(
        custom.eeprom_globals_raw(),
        <[u8; 24]>::try_from(globals.as_slice()).expect("24")
    );

    assert_eq!(
        SimulatorDevice::from_parts(&bank04, &bank03, &globals[..23]).expect_err("short globals"),
        SimulatorError::InvalidLength {
            context: "globals_raw",
            expected: 24,
            actual: 23,
        }
    );
    assert_eq!(
        SimulatorDevice::from_parts(&bank04[..295], &bank03, &globals).expect_err("short bank04"),
        SimulatorError::InvalidLength {
            context: "bank04",
            expected: BANK04_TOTAL_SIZE,
            actual: 295,
        }
    );
    assert_eq!(
        SimulatorDevice::from_parts(&bank04, &bank03[..1439], &globals).expect_err("short bank03"),
        SimulatorError::InvalidLength {
            context: "bank03",
            expected: 1440,
            actual: 1439,
        }
    );
    assert_eq!(
        custom.read_bank4_block(10),
        Err(SimulatorError::OutOfRange {
            field: "Bank04 block",
            value: "10".to_owned(),
            min: "0".to_owned(),
            max: "9".to_owned(),
        })
    );
    assert_eq!(
        custom.read_bank3_block(5),
        Err(SimulatorError::OutOfRange {
            field: "Bank03 block",
            value: "5".to_owned(),
            min: "0".to_owned(),
            max: "4".to_owned(),
        })
    );
    assert_eq!(default_globals(), DEFAULT_GLOBALS);
}

#[test]
fn version_global_and_block_read_golden_frames() {
    let bank04 = common::bank04_with_pattern(2);
    let bank03 = common::bank03_with_pattern(2);
    let mut device =
        SimulatorDevice::from_parts(&bank04, &bank03, &DEFAULT_GLOBALS).expect("device");

    // Exact golden version request/response bytes from Python test_mock_dsp.
    let version_req = version_request();
    assert_eq!(
        to_hex(&version_req.encode().expect("encode")),
        VERSION_REQUEST_HEX
    );
    let replies = device.handle_frame(&version_req);
    assert_eq!(replies.len(), 1);
    let reply = &replies[0];
    assert_eq!(
        to_hex(&reply.encode().expect("encode")),
        VERSION_RESPONSE_HEX
    );
    assert_eq!(reply.kind, 0x53);
    assert_eq!(reply.address, TEST_ADDRESS);
    assert_eq!(reply.slot, 0);
    assert_eq!(reply.group, 9);
    assert_eq!(reply.index, 4);
    assert_eq!(reply.selector, 0);
    assert_eq!(reply.echo, [0, 0]);
    assert_eq!(reply.payload, b"MLPH-EV1.03");
    let read_request =
        ReadRequest::Version(VersionRead::new(u16::from(TEST_ADDRESS)).expect("request"));
    let response_reports = reply.encode_reports().expect("reply reports");
    let decoded = decode_read_response(&read_request, &response_reports).expect("valid reply");
    assert_eq!(decoded.payload_bytes(), b"MLPH-EV1.03");

    for (wire_index, expected) in [
        (2_u8, from_hex("0400010000000000")),
        (5_u8, from_hex("3c00190000320100")),
        (6_u8, from_hex("060c0f1216170000")),
    ] {
        let request = global_request(wire_index);
        let reply = &device.handle_frame(&request)[0];
        assert_eq!(reply.kind, 0x53);
        assert_eq!(reply.address, TEST_ADDRESS);
        assert_eq!(reply.slot, 0);
        assert_eq!(reply.group, 9);
        assert_eq!(reply.index, wire_index);
        assert_eq!(reply.selector, 0);
        assert_eq!(reply.payload, expected);
    }

    // Echo and address are reflected in successful replies.
    let addressed = Frame::new(0xA2, 7, 0, 9, 4, 0, [0xAA, 0x55], Vec::new()).expect("frame");
    let reply = &device.handle_frame(&addressed)[0];
    assert_eq!(reply.address, 7);
    assert_eq!(reply.echo, [0xAA, 0x55]);
    assert_eq!(reply.payload, b"MLPH-EV1.03");

    for block in 0_u8..10 {
        let request = common::block_request(4, block);
        let reply = &device.handle_frame(&request)[0];
        assert_eq!(reply.kind, 0x53);
        assert_eq!(reply.group, 4);
        assert_eq!(reply.index, block);
        assert_eq!(reply.selector, 0x77);
        let start = usize::from(block) * BANK04_BLOCK_SIZE;
        assert_eq!(reply.payload, bank04[start..start + BANK04_BLOCK_SIZE]);
    }
    for block in 0_u8..5 {
        let request = common::block_request(3, block);
        let reply = &device.handle_frame(&request)[0];
        assert_eq!(reply.kind, 0x53);
        assert_eq!(reply.group, 3);
        assert_eq!(reply.index, block);
        assert_eq!(reply.selector, 0x77);
        let start = usize::from(block) * BANK03_BLOCK_SIZE;
        assert_eq!(reply.payload, bank03[start..start + BANK03_BLOCK_SIZE]);
    }
}

#[test]
fn invalid_read_and_write_targets_return_0x52_without_mutation() {
    let bank04 = common::bank04_with_pattern(5);
    let bank03 = common::bank03_with_pattern(5);
    let mut device =
        SimulatorDevice::from_parts(&bank04, &bank03, &DEFAULT_GLOBALS).expect("device");
    let log_before = device.log_len();

    let bad_reads = [
        Frame::new(0xA2, TEST_ADDRESS, 1, 9, 4, 0, [1, 2], Vec::new()).expect("slot 1"),
        Frame::new(0xA2, TEST_ADDRESS, 0, 9, 7, 0, [1, 2], Vec::new()).expect("bad global index"),
        Frame::new(0xA2, TEST_ADDRESS, 0, 9, 4, 1, [1, 2], Vec::new()).expect("global selector"),
        Frame::new(0xA2, TEST_ADDRESS, 0, 4, 0, 0x00, [1, 2], Vec::new()).expect("selector 0"),
        Frame::new(0xA2, TEST_ADDRESS, 0, 4, 10, 0x77, [1, 2], Vec::new()).expect("block 10"),
        Frame::new(0xA2, TEST_ADDRESS, 0, 3, 5, 0x77, [1, 2], Vec::new()).expect("bank3 block 5"),
        Frame::new(0xA2, TEST_ADDRESS, 0, 7, 0, 0x77, [1, 2], Vec::new()).expect("bad group"),
        Frame::new(0x55, TEST_ADDRESS, 0, 9, 4, 0, [1, 2], Vec::new()).expect("bad kind"),
    ];
    for request in &bad_reads {
        let replies = device.handle_frame(request);
        assert_eq!(replies.len(), 1);
        let reply = &replies[0];
        assert_eq!(reply.kind, 0x52, "request {request:?}");
        assert_eq!(reply.address, request.address);
        assert_eq!(reply.slot, request.slot);
        assert_eq!(reply.group, request.group);
        assert_eq!(reply.index, request.index);
        assert_eq!(reply.selector, request.selector);
        assert_eq!(reply.echo, [0, 0]);
        assert_eq!(reply.payload.len(), 0);
    }

    let bad_writes = [
        Frame::new(0xA1, TEST_ADDRESS, 0, 3, 0, 0, [0, 0], vec![1; 8]).expect("group 3"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 4, 10, 0, [0, 0], vec![1; 8]).expect("block 10"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 4, 0, 37, [0, 0], vec![1; 8]).expect("record 37"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 4, 0, 0, [0, 0], vec![1; 7]).expect("short payload"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 4, 0, 0, [0, 0], vec![1; 9]).expect("long payload"),
        Frame::new(0xA1, TEST_ADDRESS, 1, 4, 0, 0, [0, 0], vec![1; 8]).expect("slot 1"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 9, 4, 0, [0, 0], vec![1; 8]).expect("version index"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 9, 2, 1, [0, 0], vec![1; 8]).expect("global selector"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 9, 7, 0, [0, 0], vec![1; 8]).expect("bad global index"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 9, 2, 0, [0, 0], vec![1; 7]).expect("global short"),
        Frame::new(0xA1, TEST_ADDRESS, 0, 4, 0, 0, [0, 0], Vec::new()).expect("write empty"),
    ];
    for request in &bad_writes {
        let reply = &device.handle_frame(request)[0];
        assert_eq!(reply.kind, 0x52, "request {request:?}");
        assert_eq!(reply.echo, [0, 0]);
        assert_eq!(reply.payload.len(), 0);
    }

    assert_eq!(device.read_bank4(), bank04);
    assert_eq!(device.read_bank3(), bank03);
    assert_eq!(device.read_globals_raw(), DEFAULT_GLOBALS);
    assert_eq!(device.dirty_mask(), 0);
    assert!(!device.globals_dirty());
    assert_eq!(device.eeprom_bank4(), bank04);
    assert_eq!(
        device.log_len(),
        log_before + bad_reads.len() * 2 + bad_writes.len() * 2
    );
}

#[test]
fn write_ack_rmw_dirty_eeprom_flush_and_power_cycle() {
    let bank04 = common::bank04_with_pattern(4);
    let bank03 = common::bank03_with_pattern(4);
    let mut device =
        SimulatorDevice::from_parts(&bank04, &bank03, &DEFAULT_GLOBALS).expect("device");

    let old_record = device
        .read_bank4_block(7)
        .expect("block")
        .get(33 * 8..33 * 8 + 8)
        .expect("record")
        .to_vec();
    let payload = from_hex("6464000064646464");
    let write = write_frame(7, 33, &payload, [0x11, 0x22]);
    let replies = device.handle_frame(&write);
    assert_eq!(replies.len(), 1);
    let ack = &replies[0];
    assert_eq!(ack.kind, 0x51);
    assert_eq!(ack.address, TEST_ADDRESS);
    assert_eq!(ack.slot, 0);
    assert_eq!(ack.group, 4);
    assert_eq!(ack.index, 7);
    assert_eq!(ack.selector, 33);
    assert_eq!(ack.echo, [0x11, 0x22]);
    assert_eq!(ack.payload.len(), 0);
    assert_eq!(
        to_hex(&ack.encode().expect("encode ack")),
        "777777ee5101000407211122000041aa"
    );

    let live = device.read_bank4();
    let expected_start = 7 * BANK04_BLOCK_SIZE + 33 * 8;
    assert_eq!(
        &live[expected_start..expected_start + 8],
        payload.as_slice()
    );
    // Unrelated bytes preserved.
    assert_eq!(&live[..expected_start], &bank04[..expected_start]);
    assert_eq!(&live[expected_start + 8..], &bank04[expected_start + 8..]);
    assert_eq!(device.dirty_mask(), 1_u16 << 7);
    assert!(device.pending_flush());
    assert_eq!(
        device.eeprom_bank4(),
        bank04,
        "EEPROM unchanged before explicit flush"
    );
    assert_eq!(
        &device.eeprom_bank4()[expected_start..expected_start + 8],
        old_record.as_slice()
    );

    // Re-writing the same record stays dirty until flush.
    let same = write_frame(7, 33, &payload, [0, 0]);
    assert_eq!(device.handle_frame(&same)[0].kind, 0x51);
    assert_eq!(device.dirty_mask(), 1_u16 << 7);

    let report = device.flush_eeprom();
    assert_eq!(
        report,
        zac009_simulator::FlushReport {
            blocks: vec![7],
            globals: false,
        }
    );
    assert!(!device.pending_flush());
    assert_eq!(device.dirty_mask(), 0);
    assert_eq!(
        &device.eeprom_bank4()[expected_start..expected_start + 8],
        payload.as_slice()
    );

    // Reload from committed EEPROM preserves the flushed value.
    device.reload_from_eeprom();
    assert_eq!(
        &device.read_bank4()[expected_start..expected_start + 8],
        payload.as_slice()
    );

    // Unflushed write is lost on simulated power cycle.
    let second = from_hex("0102030405060708");
    assert_eq!(
        device.handle_frame(&write_frame(7, 33, &second, [0, 0]))[0].kind,
        0x51
    );
    assert_eq!(
        &device.read_bank4()[expected_start..expected_start + 8],
        second.as_slice()
    );
    assert_eq!(
        &device.eeprom_bank4()[expected_start..expected_start + 8],
        payload.as_slice()
    );
    device.reload_from_eeprom();
    assert_eq!(
        &device.read_bank4()[expected_start..expected_start + 8],
        payload.as_slice()
    );
    assert_eq!(device.dirty_mask(), 0);
    assert!(!device.pending_flush());

    // Multiple dirty blocks commit in ascending order; clean blocks untouched.
    assert_eq!(
        device.handle_frame(&write_frame(9, 0, &[1; 8], [0, 0]))[0].kind,
        0x51
    );
    assert_eq!(
        device.handle_frame(&write_frame(2, 36, &[2; 8], [0, 0]))[0].kind,
        0x51
    );
    assert_eq!(device.dirty_mask(), (1 << 9) | (1 << 2));
    let report = device.flush_eeprom();
    assert_eq!(report.blocks, vec![2, 9]);
    assert!(!report.globals);
    assert_eq!(
        device.eeprom_bank4()[2 * 296 + 36 * 8..2 * 296 + 36 * 8 + 8],
        [2; 8]
    );
    assert_eq!(device.eeprom_bank4()[9 * 296..9 * 296 + 8], [1; 8]);
}

#[test]
fn global_writes_model_gate_serialization_and_flush() {
    let mut device = SimulatorDevice::new();
    let payload = from_hex("4200190000320100");
    let write_g1 = global_write_frame(5, &payload, [0, 0]);
    let ack = &device.handle_frame(&write_g1)[0];
    assert_eq!(ack.kind, 0x51);
    assert_eq!(ack.group, 9);
    assert_eq!(ack.index, 5);
    assert_eq!(ack.selector, 0);
    assert_eq!(device.read_globals_raw()[8..16], payload[..]);
    assert!(device.globals_dirty());
    assert!(device.pending_flush());
    assert_eq!(device.dirty_mask(), 0);
    assert_eq!(device.eeprom_globals_raw(), DEFAULT_GLOBALS);

    let report = device.flush_eeprom();
    assert_eq!(
        report,
        zac009_simulator::FlushReport {
            blocks: Vec::new(),
            globals: true,
        }
    );
    assert!(!device.pending_flush());
    device.reload_from_eeprom();
    assert_eq!(device.read_globals_raw()[8..16], payload[..]);

    // Gate byte 6 == 0 forces byte 0 to 0 (modeled serialization rule).
    let gated = from_hex("4200190000320000");
    assert_eq!(
        device.handle_frame(&global_write_frame(5, &gated, [0, 0]))[0].kind,
        0x51
    );
    assert_eq!(
        device.read_globals_raw()[8..16],
        from_hex("0000190000320000")[..]
    );
    assert!(device.globals_dirty());

    // G0 and G2 writes do not apply the G1 gate rule and preserve other bytes.
    let g0 = from_hex("0400030000000000");
    let g2 = from_hex("ff0c0f121617aabb");
    assert_eq!(
        device.handle_frame(&global_write_frame(2, &g0, [0, 0]))[0].kind,
        0x51
    );
    assert_eq!(
        device.handle_frame(&global_write_frame(6, &g2, [0, 0]))[0].kind,
        0x51
    );
    assert_eq!(device.read_globals_raw()[0..8], g0[..]);
    assert_eq!(device.read_globals_raw()[16..24], g2[..]);

    // Power-cycle loses unflushed global changes.
    device.reload_from_eeprom();
    assert_eq!(device.read_globals_raw()[8..16], payload[..]);
    assert_eq!(device.read_globals_raw()[0..8], DEFAULT_GLOBALS[0..8]);
    assert!(!device.globals_dirty());
}

#[test]
fn deterministic_protocol_log_jsonl_and_export() {
    let mut device = SimulatorDevice::new();
    let request = version_request();
    let replies = device.handle_frame(&request);
    assert_eq!(replies.len(), 1);
    let entries = device.log();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].seq, 1);
    assert_eq!(entries[0].direction, LogDirection::Request);
    assert_eq!(entries[0].hex, VERSION_REQUEST_HEX);
    assert_eq!(entries[0].length, 16);
    assert_eq!(entries[0].kind, Some(0xA2));
    assert_eq!(entries[0].note, "");
    assert_eq!(entries[1].seq, 2);
    assert_eq!(entries[1].direction, LogDirection::Reply);
    assert_eq!(entries[1].hex, VERSION_RESPONSE_HEX);
    assert_eq!(entries[1].length, 27);
    assert_eq!(entries[1].kind, Some(0x53));
    assert_eq!(entries[1].payload_len, Some(11));
    assert_eq!(entries[1].echo, Some([0, 0]));

    let expected_jsonl = concat!(
        "{\"address\": 1, \"direction\": \"request\", \"echo\": \"0000\", \"group\": 9, ",
        "\"hex\": \"777777eea2010009040000000000aeaa\", \"index\": 4, \"kind\": \"0xa2\", ",
        "\"length\": 16, \"note\": \"\", \"payload_len\": 0, \"selector\": 0, \"seq\": 1, ",
        "\"slot\": 0}\n",
        "{\"address\": 1, \"direction\": \"reply\", \"echo\": \"0000\", \"group\": 9, ",
        "\"hex\": \"777777ee53010009040000000b004d4c50482d4556312e30336faa\", \"index\": 4, ",
        "\"kind\": \"0x53\", \"length\": 27, \"note\": \"\", \"payload_len\": 11, ",
        "\"selector\": 0, \"seq\": 2, \"slot\": 0}\n",
    );
    assert_eq!(device.log_jsonl(), expected_jsonl);

    let path =
        std::env::temp_dir().join(format!("zac009-simulator-log-{}.jsonl", std::process::id()));
    device.export_log_jsonl(&path).expect("export log");
    let written = std::fs::read_to_string(&path).expect("read exported log");
    let _ = std::fs::remove_file(&path);
    assert_eq!(written, expected_jsonl);

    // JSON escaping of quotes, backslashes, controls and non-ASCII.
    let escaped = LogEntry {
        seq: 9,
        direction: LogDirection::Error,
        note: "a\"b\\c\n\t\u{0001}é".to_owned(),
        hex: String::new(),
        length: 0,
        kind: None,
        address: None,
        slot: None,
        group: None,
        index: None,
        selector: None,
        echo: None,
        payload_len: None,
    };
    assert_eq!(
        escaped.to_json(),
        "{\"direction\": \"error\", \"hex\": \"\", \"length\": 0, \"note\": \"a\\\"b\\\\c\\n\\t\\u0001\\u00e9\", \"seq\": 9}"
    );

    // Hash helper self-test.
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn transport_identity_state_and_no_enumeration_side_effects() {
    let device = common::device_with_pattern(1);
    let transport = SimulatorTransport::new(device.clone());
    assert!(transport.is_simulator());
    assert_eq!(transport.state(), ConnectionState::Ready);
    assert_eq!(transport.identity().vendor_id, Some(0x0483));
    assert_eq!(transport.identity().product_id, Some(0x5750));
    assert_eq!(
        transport.identity().firmware.as_deref(),
        Some("MLPH-EV1.03")
    );
    let serial = transport.identity().serial.as_deref().expect("serial");
    assert_eq!(serial, "ZAC009-SIMULATOR");
    assert!(!transport.is_closed());
    assert_eq!(transport.sent_reports().len(), 0);
    assert_eq!(transport.queued_reply_count(), 0);
    assert_eq!(transport.pending_fault(), None);
    assert_eq!(device.log_len(), 0);
    assert!(!device.pending_flush());
    assert_eq!(device.dirty_mask(), 0);

    let configured = SimulatorTransport::with_config(
        device,
        SimulatorTransportConfig::new()
            .with_serial("CUSTOM-SIM")
            .with_initial_state(ConnectionState::ReadOnly),
    );
    assert_eq!(configured.identity().serial.as_deref(), Some("CUSTOM-SIM"));
    assert_eq!(configured.state(), ConnectionState::ReadOnly);
    assert_eq!(configured.identity().vendor_id, Some(0x0483));
}

#[test]
fn transport_send_receive_golden_and_log_order() {
    let device = SimulatorDevice::new();
    let mut transport = SimulatorTransport::new(device.clone());
    let request = version_request();
    let request_bytes = request_report(&request);
    assert_eq!(
        to_hex(&request_bytes),
        format!("{VERSION_REQUEST_HEX}{}", "00".repeat(48))
    );

    transport
        .send(&request_bytes, Duration::from_millis(2))
        .expect("send version request");
    assert_eq!(transport.sent_reports().len(), 1);
    assert_eq!(
        transport.sent_reports()[0].as_slice(),
        request_bytes.as_slice()
    );
    assert_eq!(transport.queued_reply_count(), 1);
    assert_eq!(transport.pending_fault(), None);

    let directions: Vec<LogDirection> = device
        .log()
        .into_iter()
        .map(|entry| entry.direction)
        .collect();
    assert_eq!(
        directions,
        vec![
            LogDirection::WireTx,
            LogDirection::Request,
            LogDirection::Reply,
            LogDirection::WireRx,
        ]
    );
    let log = device.log();
    assert_eq!(log[0].hex, to_hex(&request_bytes));
    assert_eq!(log[0].length, HID_REPORT_SIZE);
    assert_eq!(log[1].hex, VERSION_REQUEST_HEX);
    assert_eq!(log[2].hex, VERSION_RESPONSE_HEX);
    assert_eq!(log[3].length, HID_REPORT_SIZE);
    assert_eq!(
        log[3].hex,
        to_hex(&request_report(&replies_of(&request)[0]))
    );

    let reply = transport
        .receive(Duration::from_millis(2))
        .expect("receive reply");
    assert_eq!(reply.len(), HID_REPORT_SIZE);
    let expected_reply = &request_report(&replies_of(&request)[0]);
    assert_eq!(&reply, expected_reply);
    assert_eq!(transport.queued_reply_count(), 0);
    assert_eq!(
        transport.receive(Duration::from_millis(1)),
        Err(zac009_transport::TransportError::Timeout)
    );
    assert!(!device.pending_flush());
    assert_eq!(device.dirty_mask(), 0);
}

fn replies_of(request: &Frame) -> Vec<Frame> {
    let mut clone = SimulatorDevice::new();
    clone.handle_frame(request)
}

#[test]
fn transport_rejects_malformed_host_reports_with_structured_errors() {
    let device = SimulatorDevice::new();
    let mut transport = SimulatorTransport::new(device.clone());

    assert!(matches!(
        transport.send(&[0_u8; 63], Duration::from_millis(1)),
        Err(zac009_transport::TransportError::Protocol(_))
    ));
    assert_eq!(transport.sent_reports().len(), 0);
    assert_eq!(device.log_len(), 0);

    assert!(matches!(
        transport.send(&[0_u8; 64], Duration::from_millis(1)),
        Err(zac009_transport::TransportError::Protocol(_))
    ));
    assert_eq!(transport.sent_reports().len(), 1);
    let log = device.log();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].direction, LogDirection::WireTx);
    assert_eq!(log[1].direction, LogDirection::Error);
    assert!(log[1].note.starts_with("decode failed:"));
    assert_eq!(transport.queued_reply_count(), 0);
    assert_eq!(
        transport.receive(Duration::from_millis(1)),
        Err(zac009_transport::TransportError::Timeout)
    );

    // Bad checksum in a host request is also a structured protocol error.
    let mut corrupted = request_report(&version_request());
    corrupted[14] ^= 0x01;
    assert!(matches!(
        transport.send(&corrupted, Duration::from_millis(1)),
        Err(zac009_transport::TransportError::Protocol(_))
    ));
    assert_eq!(transport.sent_reports().len(), 2);
    let entries = device.log();
    assert_eq!(entries.last().expect("last").direction, LogDirection::Error);
    assert!(
        entries
            .last()
            .expect("last")
            .note
            .contains("invalid frame XOR")
    );
}

#[test]
fn transport_fault_nack_timeout_disconnect_and_target_filter() {
    // Nack on read: 0x52 reply, no reply log entry (Python parity).
    let device = SimulatorDevice::new();
    let mut transport = SimulatorTransport::new(device.clone());
    device
        .clone()
        .inject_fault(FaultKind::Nack, FaultParams::new());
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("send");
    let report = transport
        .receive(Duration::from_millis(2))
        .expect("nack report");
    let frame = common::decode_report(&report);
    assert_eq!(frame.kind, 0x52);
    assert_eq!(frame.address, TEST_ADDRESS);
    assert_eq!(frame.slot, 0);
    assert_eq!(frame.group, 9);
    assert_eq!(frame.index, 4);
    assert_eq!(frame.selector, 0);
    assert_eq!(frame.echo, [0, 0]);
    assert_eq!(frame.payload.len(), 0);
    let directions: Vec<LogDirection> = device
        .log()
        .into_iter()
        .map(|entry| entry.direction)
        .collect();
    assert_eq!(
        directions,
        vec![
            LogDirection::WireTx,
            LogDirection::Request,
            LogDirection::Fault,
            LogDirection::WireRx,
        ]
    );
    assert_eq!(device.log()[2].note, "nack");
    assert_eq!(
        transport.pending_fault(),
        Some(zac009_simulator::Fault::new(
            FaultKind::Nack,
            FaultParams::new()
        ))
    );

    // Nack on write: state unchanged because dispatch is skipped.
    let mut device = SimulatorDevice::new();
    device.inject_fault(
        FaultKind::Nack,
        FaultParams::new().with_target(zac009_simulator::FaultTarget::Write),
    );
    let mut transport = SimulatorTransport::new(device.clone());
    let write = write_frame(7, 33, &[0x64; 8], [0, 0]);
    transport
        .send(&request_report(&write), Duration::from_millis(2))
        .expect("send write");
    let report = transport
        .receive(Duration::from_millis(2))
        .expect("nack report");
    assert_eq!(common::decode_report(&report).kind, 0x52);
    assert_eq!(device.dirty_mask(), 0);
    assert_eq!(
        device.read_bank4_block(7).expect("block")[33 * 8..33 * 8 + 8],
        [0_u8; 8]
    );

    // Timeout: no dispatch, no reply; write increments writes_seen.
    let mut device = SimulatorDevice::new();
    device.inject_fault(
        FaultKind::Timeout,
        FaultParams::new().with_target(zac009_simulator::FaultTarget::Write),
    );
    let mut transport = SimulatorTransport::new(device.clone());
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("read unaffected by write-targeted timeout");
    let reply = transport
        .receive(Duration::from_millis(2))
        .expect("version reply");
    assert_eq!(common::decode_report(&reply).kind, 0x53);
    assert_eq!(
        device.fault_queue_len(),
        1,
        "read does not consume write-targeted fault"
    );

    transport
        .send(&request_report(&write), Duration::from_millis(2))
        .expect("timeout send");
    assert_eq!(
        transport.receive(Duration::from_millis(2)),
        Err(zac009_transport::TransportError::Timeout)
    );
    assert_eq!(device.dirty_mask(), 0);
    assert_eq!(device.fault_queue_len(), 0);
    let log = device.log();
    let timeout_entry = log
        .iter()
        .find(|entry| entry.direction == LogDirection::Fault && entry.note.contains("timeout"))
        .expect("timeout fault log");
    assert_eq!(timeout_entry.note, "timeout (no reply)");

    // Disconnect: state switches, send returns Disconnected, no dispatch.
    let device = SimulatorDevice::new();
    device
        .clone()
        .inject_fault(FaultKind::Disconnect, FaultParams::new());
    let mut transport = SimulatorTransport::new(device.clone());
    assert_eq!(
        transport.send(
            &request_report(&version_request()),
            Duration::from_millis(2)
        ),
        Err(zac009_transport::TransportError::Disconnected)
    );
    assert_eq!(transport.state(), ConnectionState::Disconnected);
    assert_eq!(device.fault_queue_len(), 0);
    let log = device.log();
    let entries: Vec<LogDirection> = log.iter().map(|entry| entry.direction).collect();
    assert_eq!(entries, vec![LogDirection::WireTx, LogDirection::Fault]);
    assert_eq!(log[1].note, "disconnect");
    assert!(matches!(
        transport.send(
            &request_report(&version_request()),
            Duration::from_millis(2)
        ),
        Err(zac009_transport::TransportError::Disconnected)
    ));
    assert_eq!(
        transport.receive(Duration::from_millis(2)),
        Err(zac009_transport::TransportError::Disconnected)
    );
    assert_eq!(device.log_len(), 2, "no further I/O after disconnect");
}

#[test]
fn transport_reply_corruption_faults_read_paths() {
    // bad_checksum flips the first reply report checksum byte (total-2).
    let device = SimulatorDevice::new();
    device
        .clone()
        .inject_fault(FaultKind::BadChecksum, FaultParams::new());
    let mut transport = SimulatorTransport::new(device.clone());
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("send");
    let report = transport.receive(Duration::from_millis(2)).expect("report");
    let mut expected = request_report(&replies_of(&version_request())[0]);
    expected[25] ^= 0x01;
    assert_eq!(report, expected);
    let read_request =
        ReadRequest::Version(VersionRead::new(u16::from(TEST_ADDRESS)).expect("version read"));
    assert!(matches!(
        decode_read_response(&read_request, vec![&report]),
        Err(ProtocolError::InvalidChecksum { .. })
    ));

    // bad_echo flips report header byte 8 (Python _flip_echo).
    let device = SimulatorDevice::new();
    device
        .clone()
        .inject_fault(FaultKind::BadEcho, FaultParams::new());
    let mut transport = SimulatorTransport::new(device);
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("send");
    let report = transport.receive(Duration::from_millis(2)).expect("report");
    let mut expected = request_report(&replies_of(&version_request())[0]);
    expected[8] ^= 0x01;
    assert_eq!(report, expected);
    assert!(matches!(
        decode_read_response(&read_request, vec![&report]),
        Err(ProtocolError::ResponseHeaderMismatch { .. })
    ));

    // malformed_length rewrites length to 0x00FF.
    let device = SimulatorDevice::new();
    device
        .clone()
        .inject_fault(FaultKind::MalformedLength, FaultParams::new());
    let mut transport = SimulatorTransport::new(device);
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("send");
    let report = transport.receive(Duration::from_millis(2)).expect("report");
    assert_eq!(report[12], 0xFF);
    assert_eq!(report[13], 0x00);
    let mut expected = request_report(&replies_of(&version_request())[0]);
    expected[12] = 0xFF;
    expected[13] = 0x00;
    assert_eq!(report, expected);
    assert!(matches!(
        decode_read_response(&read_request, vec![&report]),
        Err(ProtocolError::PayloadLengthMismatch { .. })
    ));

    // drop_report on single-report reply yields timeout.
    let device = SimulatorDevice::new();
    device
        .clone()
        .inject_fault(FaultKind::DropReport, FaultParams::new());
    let mut transport = SimulatorTransport::new(device.clone());
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("send");
    assert_eq!(transport.queued_reply_count(), 0);
    assert_eq!(
        transport.receive(Duration::from_millis(2)),
        Err(zac009_transport::TransportError::Timeout)
    );

    // drop_report on multi-report block read drops the final report.
    let device = common::device_with_pattern(1);
    device
        .clone()
        .inject_fault(FaultKind::DropReport, FaultParams::new());
    let mut transport = SimulatorTransport::new(device.clone());
    transport
        .send(
            &request_report(&common::block_request(4, 0)),
            Duration::from_millis(2),
        )
        .expect("send");
    assert_eq!(transport.queued_reply_count(), 4);
    for _ in 0..4 {
        transport
            .receive(Duration::from_millis(2))
            .expect("partial report");
    }
    assert_eq!(
        transport.receive(Duration::from_millis(2)),
        Err(zac009_transport::TransportError::Timeout)
    );
}

#[test]
fn transport_corrupt_read_offsets_and_write_targets() {
    let bank04 = common::bank04_with_pattern(3);
    let bank03 = common::bank03_with_pattern(3);
    let expected_block = bank04[..BANK04_BLOCK_SIZE].to_vec();
    let block_read_request = ReadRequest::from(
        zac009_protocol::BlockRead::new(u16::from(TEST_ADDRESS), 0, 4, 0).expect("request"),
    );

    for (params, offset, mask) in [
        (FaultParams::new(), 0_usize, 0xFF_u8),
        (
            FaultParams::new().with_corrupt_read(5, 0x01),
            5_usize,
            0x01_u8,
        ),
        // Out-of-range offset leaves payload unchanged.
        (
            FaultParams::new().with_corrupt_read(999, 0xFF),
            999_usize,
            0xFF_u8,
        ),
    ] {
        let mut device =
            SimulatorDevice::from_parts(&bank04, &bank03, &DEFAULT_GLOBALS).expect("device");
        device.inject_fault(FaultKind::CorruptRead, params);
        let mut transport = SimulatorTransport::new(device.clone());
        transport
            .send(
                &request_report(&common::block_request(4, 0)),
                Duration::from_millis(2),
            )
            .expect("send");
        let mut reports = Vec::new();
        while let Ok(report) = transport.receive(Duration::from_millis(2)) {
            reports.push(report);
        }
        assert_eq!(reports.len(), 5);
        let response = decode_read_response(&block_read_request, &reports).expect("valid response");
        let payload = response.payload_bytes();
        let mut expected = expected_block.clone();
        if offset < expected.len() {
            expected[offset] ^= mask;
        }
        assert_eq!(payload, expected.as_slice());
        // Device live state is not mutated by corrupt_read.
        assert_eq!(device.read_bank4(), bank04);
    }

    // corrupt_read does not consume on a write request and remains queued.
    let mut device = SimulatorDevice::new();
    device.inject_fault(
        FaultKind::CorruptRead,
        FaultParams::new().with_corrupt_read(0, 0xFF),
    );
    let mut transport = SimulatorTransport::new(device.clone());
    transport
        .send(
            &request_report(&write_frame(0, 0, &[0x11; 8], [0, 0])),
            Duration::from_millis(2),
        )
        .expect("send write");
    let ack = transport.receive(Duration::from_millis(2)).expect("ack");
    let ack_frame = common::decode_report(&ack);
    assert_eq!(ack_frame.kind, 0x51);
    assert_eq!(device.fault_queue_len(), 1);
    assert_eq!(device.dirty_mask(), 1);
}

#[test]
fn transport_post_dispatch_write_faults_mutate_then_lose_or_corrupt_ack() {
    let write = write_frame(7, 33, &[0x64; 8], [0, 0]);

    // drop_report: dispatch mutates, then single-report ACK is dropped.
    let mut device = common::device_with_pattern(6);
    device.inject_fault(
        FaultKind::DropReport,
        FaultParams::new().with_target(zac009_simulator::FaultTarget::Write),
    );
    let mut transport = SimulatorTransport::new(device.clone());
    transport
        .send(&request_report(&write), Duration::from_millis(2))
        .expect("send write");
    assert_eq!(transport.queued_reply_count(), 0);
    assert_eq!(
        transport.receive(Duration::from_millis(2)),
        Err(zac009_transport::TransportError::Timeout)
    );
    assert_eq!(
        device.read_bank4_block(7).expect("block")[33 * 8..33 * 8 + 8],
        [0x64; 8]
    );
    assert_eq!(device.dirty_mask(), 1_u16 << 7);
    assert!(device.pending_flush());

    // Bad checksum / bad echo / malformed length corrupt the ACK after dispatch.
    for (kind, check) in [
        (FaultKind::BadChecksum, "XOR"),
        (FaultKind::BadEcho, "header"),
        (FaultKind::MalformedLength, "length"),
    ] {
        let mut device = common::device_with_pattern(6);
        device.inject_fault(
            kind,
            FaultParams::new().with_target(zac009_simulator::FaultTarget::Write),
        );
        let mut transport = SimulatorTransport::new(device.clone());
        transport
            .send(&request_report(&write), Duration::from_millis(2))
            .expect("send write");
        let report = transport
            .receive(Duration::from_millis(2))
            .expect("corrupt ack report");
        let result = zac009_protocol::validate_ack(&report, write.response_key());
        let error = result.expect_err("corrupted ACK must be rejected");
        match kind {
            FaultKind::BadChecksum => {
                assert!(matches!(error, ProtocolError::InvalidChecksum { .. }));
            }
            FaultKind::BadEcho => {
                assert!(matches!(
                    error,
                    ProtocolError::ResponseHeaderMismatch { .. }
                ));
            }
            FaultKind::MalformedLength => {
                assert!(matches!(error, ProtocolError::NonZeroAckLength { .. }));
            }
            other => panic!("unexpected kind {other:?}"),
        }
        assert!(error.to_string().contains(check), "{kind:?}: {error}");
        assert_eq!(
            device.read_bank4_block(7).expect("block")[33 * 8..33 * 8 + 8],
            [0x64; 8]
        );
        assert_eq!(device.dirty_mask(), 1_u16 << 7);
    }
}

#[test]
fn transport_fault_skip_after_write_counts_and_queue_helpers() {
    // skip=1 lets one matching request pass and decrements.
    let mut device = SimulatorDevice::new();
    device.inject_fault(
        FaultKind::Nack,
        FaultParams::new()
            .with_target(zac009_simulator::FaultTarget::Read)
            .with_skip(1),
    );
    let mut transport = SimulatorTransport::new(device.clone());
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("first send");
    let first = transport
        .receive(Duration::from_millis(2))
        .expect("first reply");
    assert_eq!(common::decode_report(&first).kind, 0x53);
    assert_eq!(device.fault_queue_len(), 1);
    assert_eq!(device.fault_queue()[0].params.skip, 0);
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("second send");
    let second = transport
        .receive(Duration::from_millis(2))
        .expect("nack reply");
    assert_eq!(common::decode_report(&second).kind, 0x52);
    assert_eq!(device.fault_queue_len(), 0);

    // after_write: fault applies only once a write frame has been seen.
    let mut device = SimulatorDevice::new();
    device.inject_fault(
        FaultKind::Timeout,
        FaultParams::new()
            .with_target(zac009_simulator::FaultTarget::Write)
            .with_after_write(),
    );
    let mut transport = SimulatorTransport::new(device.clone());
    let first_write = write_frame(0, 0, &[1; 8], [0, 0]);
    transport
        .send(&request_report(&first_write), Duration::from_millis(2))
        .expect("first write");
    let ack = transport
        .receive(Duration::from_millis(2))
        .expect("first ACK");
    assert_eq!(common::decode_report(&ack).kind, 0x51);
    assert_eq!(device.dirty_mask(), 1);
    assert_eq!(
        device.fault_queue_len(),
        1,
        "after_write fault waits for a prior write"
    );
    let before_second = device.read_bank4_block(0).expect("block");
    let second_write = write_frame(0, 1, &[2; 8], [0, 0]);
    transport
        .send(&request_report(&second_write), Duration::from_millis(2))
        .expect("second write");
    assert_eq!(
        transport.receive(Duration::from_millis(2)),
        Err(zac009_transport::TransportError::Timeout)
    );
    assert_eq!(device.fault_queue_len(), 0);
    assert_eq!(
        device.read_bank4_block(0).expect("block"),
        before_second,
        "timeout skipped dispatch"
    );

    // after_write + read target corrupt_read affects post-write readback only.
    let bank04 = common::bank04_with_pattern(2);
    let expected_block = bank04[..BANK04_BLOCK_SIZE].to_vec();
    let mut device =
        SimulatorDevice::from_parts(&bank04, &common::bank03_with_pattern(2), &DEFAULT_GLOBALS)
            .expect("device");
    device.inject_fault(
        FaultKind::CorruptRead,
        FaultParams::new()
            .with_target(zac009_simulator::FaultTarget::Read)
            .with_after_write()
            .with_corrupt_read(0, 0xFF),
    );
    let mut transport = SimulatorTransport::new(device.clone());
    // First read (before any write) is unaffected and does not consume fault.
    transport
        .send(
            &request_report(&common::block_request(4, 0)),
            Duration::from_millis(2),
        )
        .expect("pre-write read");
    let mut pre_reports = Vec::new();
    while let Ok(report) = transport.receive(Duration::from_millis(2)) {
        pre_reports.push(report);
    }
    let read_request =
        ReadRequest::from(zac009_protocol::BlockRead::new(1, 0, 4, 0).expect("request"));
    let pre = decode_read_response(&read_request, &pre_reports).expect("pre response");
    assert_eq!(pre.payload_bytes(), expected_block.as_slice());
    assert_eq!(device.fault_queue_len(), 1);

    // Write succeeds; then read sees corrupted byte 0.
    transport
        .send(
            &request_report(&write_frame(0, 0, &[0x22; 8], [0, 0])),
            Duration::from_millis(2),
        )
        .expect("write");
    let ack = transport.receive(Duration::from_millis(2)).expect("ack");
    assert_eq!(common::decode_report(&ack).kind, 0x51);
    transport
        .send(
            &request_report(&common::block_request(4, 0)),
            Duration::from_millis(2),
        )
        .expect("post-write read");
    let mut post_reports = Vec::new();
    while let Ok(report) = transport.receive(Duration::from_millis(2)) {
        post_reports.push(report);
    }
    let post = decode_read_response(&read_request, &post_reports).expect("post response");
    let mut expected_post = expected_block;
    expected_post[..8].copy_from_slice(&[0x22; 8]);
    expected_post[0] ^= 0xFF;
    assert_eq!(post.payload_bytes(), expected_post.as_slice());
    assert_eq!(device.fault_queue_len(), 0);

    // Multiple queued faults and parse helpers.
    let mut device = SimulatorDevice::new();
    device.inject_faults(FaultKind::Nack, 2, FaultParams::new());
    assert_eq!(device.fault_queue_len(), 2);
    assert_eq!(FaultKind::from_str("nack"), Ok(FaultKind::Nack));
    assert_eq!(
        FaultKind::from_str("drop_report"),
        Ok(FaultKind::DropReport)
    );
    assert_eq!(
        FaultKind::from_str("bogus"),
        Err(SimulatorError::UnknownFaultKind {
            kind: "bogus".to_owned()
        })
    );
    assert_eq!(
        zac009_simulator::FaultTarget::from_str("write"),
        Ok(zac009_simulator::FaultTarget::Write)
    );
    assert_eq!(
        FaultParams::default(),
        FaultParams {
            target: None,
            skip: 0,
            after_write: false,
            offset: None,
            xor: None,
        }
    );
}

#[test]
fn transport_close_disconnect_receive_and_reset_session() {
    let device = SimulatorDevice::new();
    let mut transport = SimulatorTransport::new(device.clone());
    assert_eq!(
        transport.receive(Duration::from_millis(1)),
        Err(zac009_transport::TransportError::Timeout)
    );
    transport
        .send(
            &request_report(&version_request()),
            Duration::from_millis(2),
        )
        .expect("send");
    assert_eq!(transport.queued_reply_count(), 1);
    transport.reset_session();
    assert_eq!(transport.queued_reply_count(), 0);
    assert_eq!(transport.pending_fault(), None);
    // reset_session does not reset the transport configuration.
    assert_eq!(transport.state(), ConnectionState::Ready);

    transport.close().expect("close");
    assert!(transport.is_closed());
    assert_eq!(transport.state(), ConnectionState::Disconnected);
    assert_eq!(
        transport.send(
            &request_report(&version_request()),
            Duration::from_millis(1)
        ),
        Err(zac009_transport::TransportError::Disconnected)
    );
    assert_eq!(
        transport.receive(Duration::from_millis(1)),
        Err(zac009_transport::TransportError::Disconnected)
    );
    // Close does not mutate device state.
    assert!(!device.pending_flush());
    assert_eq!(device.dirty_mask(), 0);
}
