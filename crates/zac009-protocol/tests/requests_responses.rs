use zac009_protocol::{
    ACK_KIND, ALLOWED_SLOT, APP_VERSION, APP_VERSION_LEN, Ack, BANK3_COUNT, BANK3_GROUP,
    BANK3_SIZE, BANK4_COUNT, BANK4_GROUP, BANK4_SIZE, BLOCK_READ_SELECTOR, BankGroup, BlockRead,
    DEFAULT_ADDRESS, ERROR_KIND, Frame, GLOBAL_INDEXES, GLOBAL_PAYLOAD_SIZE, GlobalIndex,
    GlobalRead, HID_REPORT_SIZE, HID_SYNC, ProtocolError, QUERY_KIND, READ_KIND, RECORD_INDEX_MAX,
    RECORD_SIZE, ROUTING_LANE_COUNT, ROUTING_RECORD, ReadPayload, ReadRequest, ReadResponseReader,
    RecordWrite, Request, RequestError, RoutingWrite, VERSION_INDEX, VersionRead, WRITE_KIND,
    decode_read_response, validate_ack,
};

fn hex(text: &str) -> Vec<u8> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(compact.len() % 2, 0);
    compact
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let hi = (pair[0] as char).to_digit(16).expect("hex hi");
            let lo = (pair[1] as char).to_digit(16).expect("hex lo");
            u8::try_from(hi * 16 + lo).expect("byte")
        })
        .collect()
}

fn padded_report(frame_hex: &str) -> [u8; HID_REPORT_SIZE] {
    let bytes = hex(frame_hex);
    assert!(bytes.len() <= HID_REPORT_SIZE);
    let mut report = [0_u8; HID_REPORT_SIZE];
    report[..bytes.len()].copy_from_slice(&bytes);
    report
}

fn split_reports(data_hex: &str) -> Vec<[u8; HID_REPORT_SIZE]> {
    let data = hex(data_hex);
    assert_eq!(data.len() % HID_REPORT_SIZE, 0);
    data.chunks_exact(HID_REPORT_SIZE)
        .map(|chunk| {
            let mut report = [0_u8; HID_REPORT_SIZE];
            report.copy_from_slice(chunk);
            report
        })
        .collect()
}

fn roundtrip_reports(frame: &Frame) -> Vec<[u8; HID_REPORT_SIZE]> {
    frame.encode_reports().expect("encode reports")
}

fn version_read_request() -> ReadRequest {
    ReadRequest::Version(VersionRead::new(1).expect("version request"))
}

// Golden wire vectors:
// - request frames and version response: protocol_reference / manifest
//   `protocol_fixtures` entries (static/reference-derived, not live captures
//   unless noted for TEST-015/009).
// - TEST-015 r35 frames and TEST-009 G1/block responses: exact recorded
//   fixture bytes in `fixtures/manifest.json` and runtime evidence docs.
const VERSION_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 09 04 00 00 00 00 00 AE AA";
const VERSION_RESPONSE_FRAME: &str =
    "77 77 77 EE 53 01 00 09 04 00 00 00 0B 00 4D 4C 50 48 2D 45 56 31 2E 30 33 6F AA";
const G0_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 09 02 00 00 00 00 00 A8 AA";
const G1_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 09 05 00 00 00 00 00 AF AA";
const G2_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 09 06 00 00 00 00 00 AC AA";
const BANK4_BLOCK9_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 04 09 77 00 00 00 00 D9 AA";
const BANK4_BLOCK0_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 04 00 77 00 00 00 00 D0 AA";
const BANK3_BLOCK4_REQUEST_FRAME: &str = "77 77 77 EE A2 01 00 03 04 77 00 00 00 00 D3 AA";
const TEST015_W1_FRAME: &str =
    "77 77 77 EE A1 01 00 04 02 23 00 00 08 00 64 00 38 00 F4 01 00 01 25 AA";
const TEST015_W2_FRAME: &str =
    "77 77 77 EE A1 01 00 04 02 23 00 00 08 00 A4 01 38 00 F4 01 00 01 E4 AA";
const TEST004_R33_FRAME: &str =
    "77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 00 00 00 00 00 00 00 EE AA";
const R33_BLOCK0_FRAME: &str =
    "77 77 77 EE A1 01 00 04 00 21 00 00 08 00 64 00 00 00 00 00 00 00 E9 AA";
const TEST015_ACK_FRAME: &str = "77 77 77 EE 51 01 00 04 02 23 00 00 00 00 75 AA";
// Exact 64-byte fixture test-009-G1-20261223T142626Z/rx_ack_report.bin.
const TEST009_G1_ACK_REPORT: &str = "777777ee510100090500000000005caa000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";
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
fn protocol_constants_match_verified_geometry() {
    assert_eq!(APP_VERSION.as_slice(), b"MLPH-EV1.03");
    assert_eq!(APP_VERSION_LEN, 11);
    assert_eq!(DEFAULT_ADDRESS, 0x01);
    assert_eq!(QUERY_KIND, 0xA2);
    assert_eq!(WRITE_KIND, 0xA1);
    assert_eq!(ACK_KIND, 0x51);
    assert_eq!(ERROR_KIND, 0x52);
    assert_eq!(READ_KIND, 0x53);
    assert_eq!(ALLOWED_SLOT, 0);
    assert_eq!(BANK3_GROUP, 3);
    assert_eq!(BANK3_COUNT, 5);
    assert_eq!(BANK3_SIZE, 0x120);
    assert_eq!(BANK4_GROUP, 4);
    assert_eq!(BANK4_COUNT, 10);
    assert_eq!(BANK4_SIZE, 0x128);
    assert_eq!(GLOBAL_INDEXES, [2, 5, 6]);
    assert_eq!(GLOBAL_PAYLOAD_SIZE, 8);
    assert_eq!(VERSION_INDEX, 4);
    assert_eq!(BLOCK_READ_SELECTOR, 0x77);
    assert_eq!(RECORD_SIZE, 8);
    assert_eq!(RECORD_INDEX_MAX, 0x24);
    assert_eq!(ROUTING_RECORD, 0x21);
    assert_eq!(ROUTING_LANE_COUNT, 8);

    assert_eq!(BankGroup::Bank3.wire_byte(), 0x03);
    assert_eq!(BankGroup::Bank3.block_count(), 5);
    assert_eq!(BankGroup::Bank3.block_size(), 0x120);
    assert_eq!(BankGroup::Bank4.wire_byte(), 0x04);
    assert_eq!(BankGroup::Bank4.block_count(), 10);
    assert_eq!(BankGroup::Bank4.block_size(), 0x128);
    assert_eq!(BankGroup::from_wire_byte(0x03), Ok(BankGroup::Bank3));
    assert_eq!(BankGroup::from_wire_byte(0x04), Ok(BankGroup::Bank4));
    assert_eq!(
        BankGroup::from_wire_byte(0x09),
        Err(RequestError::InvalidGroup { group: 0x09 })
    );

    assert_eq!(GlobalIndex::G0.wire_byte(), 2);
    assert_eq!(GlobalIndex::G1.wire_byte(), 5);
    assert_eq!(GlobalIndex::G2.wire_byte(), 6);
    for (raw, expected) in [
        (2, GlobalIndex::G0),
        (5, GlobalIndex::G1),
        (6, GlobalIndex::G2),
    ] {
        assert_eq!(GlobalIndex::from_wire_byte(raw), Ok(expected));
    }
}

#[test]
fn version_read_request_golden() {
    let request = VersionRead::new(u16::from(DEFAULT_ADDRESS)).expect("request");
    assert_eq!(request.address(), 1);
    assert_eq!(request.expected_payload_len(), APP_VERSION_LEN);
    assert_eq!(request.response_key(), [1, 0, 9, 4, 0, 0, 0]);

    let frame = request.frame();
    assert_eq!(frame.kind, 0xA2);
    assert_eq!(frame.address, 1);
    assert_eq!(frame.slot, 0);
    assert_eq!(frame.group, 9);
    assert_eq!(frame.index, 4);
    assert_eq!(frame.selector, 0);
    assert_eq!(frame.echo, [0, 0]);
    assert_eq!(frame.payload, Vec::<u8>::new());
    assert_eq!(frame.encode().expect("encode"), hex(VERSION_REQUEST_FRAME));
    assert_eq!(
        request.encode_reports().expect("reports"),
        vec![padded_report(VERSION_REQUEST_FRAME)]
    );

    let generic = Request::from(request.clone());
    assert!(!generic.is_write());
    assert_eq!(generic.response_key(), request.response_key());
    assert_eq!(generic.frame(), frame);
}

#[test]
fn global_read_requests_golden() {
    let cases = [
        (2, GlobalIndex::G0, G0_REQUEST_FRAME, [1, 0, 9, 2, 0, 0, 0]),
        (5, GlobalIndex::G1, G1_REQUEST_FRAME, [1, 0, 9, 5, 0, 0, 0]),
        (6, GlobalIndex::G2, G2_REQUEST_FRAME, [1, 0, 9, 6, 0, 0, 0]),
    ];
    for (raw, index, frame_hex, key) in cases {
        let request = GlobalRead::new(1, raw).expect("global request");
        assert_eq!(request.index(), index);
        assert_eq!(request.address(), 1);
        assert_eq!(request.expected_payload_len(), 8);
        assert_eq!(request.response_key(), key);
        let frame = request.frame();
        assert_eq!(frame.kind, 0xA2);
        assert_eq!(frame.slot, 0);
        assert_eq!(frame.group, 9);
        assert_eq!(frame.index, raw);
        assert_eq!(frame.selector, 0);
        assert_eq!(frame.encode().expect("encode"), hex(frame_hex));
        assert_eq!(
            request.encode_reports().expect("reports"),
            vec![padded_report(frame_hex)]
        );
        assert_eq!(ReadRequest::from(request.clone()).expected_payload_len(), 8);
        assert_eq!(ReadRequest::from(request).response_key(), key);
    }
}

#[test]
fn block_read_requests_golden() {
    let bank4 = BlockRead::new(1, 0, 4, 9).expect("bank4 block 9 request");
    assert_eq!(bank4.group(), BankGroup::Bank4);
    assert_eq!(bank4.block(), 9);
    assert_eq!(bank4.expected_payload_len(), BANK4_SIZE);
    assert_eq!(bank4.response_key(), [1, 0, 4, 9, 0x77, 0, 0]);
    let frame = bank4.frame();
    assert_eq!(frame.kind, 0xA2);
    assert_eq!(frame.address, 1);
    assert_eq!(frame.slot, 0);
    assert_eq!(frame.group, 4);
    assert_eq!(frame.index, 9);
    assert_eq!(frame.selector, 0x77);
    assert_eq!(
        frame.encode().expect("encode"),
        hex(BANK4_BLOCK9_REQUEST_FRAME)
    );
    assert_eq!(
        bank4.encode_reports().expect("reports"),
        vec![padded_report(BANK4_BLOCK9_REQUEST_FRAME)]
    );

    let bank4_block0 = BlockRead::new(1, 0, 4, 0).expect("bank4 block 0 request");
    assert_eq!(
        bank4_block0.frame().encode().expect("encode"),
        hex(BANK4_BLOCK0_REQUEST_FRAME)
    );

    let bank3 = BlockRead::new(1, 0, 3, 4).expect("bank3 block 4 request");
    assert_eq!(bank3.group(), BankGroup::Bank3);
    assert_eq!(bank3.block(), 4);
    assert_eq!(bank3.expected_payload_len(), BANK3_SIZE);
    assert_eq!(bank3.response_key(), [1, 0, 3, 4, 0x77, 0, 0]);
    assert_eq!(
        bank3.frame().encode().expect("encode"),
        hex(BANK3_BLOCK4_REQUEST_FRAME)
    );
}

#[test]
fn record_write_golden_test015_frames_and_ack() {
    let w1_payload = hex("64 00 38 00 f4 01 00 01");
    let w1 = RecordWrite::new(1, 0, 4, 2, 0x23, &w1_payload).expect("TEST-015 W1");
    assert_eq!(w1.address(), 1);
    assert_eq!(w1.block(), 2);
    assert_eq!(w1.record(), 0x23);
    assert_eq!(w1.payload().as_slice(), w1_payload.as_slice());
    assert_eq!(w1.response_key(), [1, 0, 4, 2, 0x23, 0, 0]);
    let frame = w1.frame();
    assert_eq!(frame.kind, 0xA1);
    assert_eq!(frame.address, 1);
    assert_eq!(frame.slot, 0);
    assert_eq!(frame.group, 4);
    assert_eq!(frame.index, 2);
    assert_eq!(frame.selector, 0x23);
    assert_eq!(frame.echo, [0, 0]);
    assert_eq!(frame.payload, w1_payload);
    assert_eq!(frame.encode().expect("encode"), hex(TEST015_W1_FRAME));
    assert_eq!(
        w1.encode_reports().expect("reports"),
        vec![padded_report(TEST015_W1_FRAME)]
    );
    assert!(Request::from(w1.clone()).is_write());

    let ack_report = padded_report(TEST015_ACK_FRAME);
    let ack = w1.validate_ack(&ack_report).expect("TEST-015 W1 ACK");
    assert_eq!(
        ack,
        Ack {
            kind: 0x51,
            address: 1,
            slot: 0,
            group: 4,
            index: 2,
            selector: 0x23,
            echo: [0, 0],
            payload_length: 0,
        }
    );
    assert_eq!(ack.response_key(), [1, 0, 4, 2, 0x23, 0, 0]);
    assert!(!ack.persisted_verified());
    assert!(!ack.dsp_applied_verified());
    assert_eq!(
        Request::from(w1.clone())
            .validate_ack(&ack_report)
            .expect("ACK"),
        ack
    );

    let w2_payload = hex("a4 01 38 00 f4 01 00 01");
    let w2 = RecordWrite::new(1, 0, 4, 2, 0x23, &w2_payload).expect("TEST-015 W2");
    assert_eq!(w2.frame().encode().expect("encode"), hex(TEST015_W2_FRAME));
    assert_eq!(w2.response_key(), w1.response_key());

    // Record index boundaries 0x00 and 0x24 are accepted.
    let record_min = RecordWrite::new(1, 0, 4, 0, 0x00, &[0; 8]).expect("record 0");
    assert_eq!(record_min.record(), 0x00);
    let record_max = RecordWrite::new(1, 0, 4, 9, 0x24, &[0xFF; 8]).expect("record 0x24");
    assert_eq!(record_max.record(), 0x24);
    assert_eq!(record_max.block(), 9);
}

#[test]
fn record_write_golden_test012_r17_frame() {
    // Manifest protocol fixture `test012.r17_block2.w1_tx_frame`
    // (TEST-012 W1 / TEST-010 NEG6, H3 block 2 r17 gain raw 593->540).
    const FRAME: &str = "77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA";
    const PAYLOAD: &str = "07 03 1c 02 70 00 00 00";

    let wire = hex(FRAME);
    let payload = hex(PAYLOAD);
    assert_eq!(wire.len(), 24);
    assert_eq!(payload.len(), 8);
    assert_eq!(wire.last(), Some(&0xAA));
    let checksum = zac009_protocol::xor8(&wire[4..wire.len() - 2]);
    assert_eq!(checksum, 0xD5);
    assert_eq!(wire[wire.len() - 2], checksum);

    let frame = Frame::decode(&wire).expect("TEST-012 r17 frame decodes");
    assert_eq!(frame.kind, 0xA1);
    assert_eq!(frame.address, 1);
    assert_eq!(frame.slot, 0);
    assert_eq!(frame.group, 4);
    assert_eq!(frame.index, 2);
    assert_eq!(frame.selector, 0x11);
    assert_eq!(frame.echo, [0, 0]);
    assert_eq!(frame.payload, payload);
    assert_eq!(frame.response_key(), [1, 0, 4, 2, 0x11, 0, 0]);
    assert_eq!(frame.encode().expect("encode"), wire);
    assert_eq!(
        Frame::new(0xA1, 1, 0, 4, 2, 0x11, [0, 0], payload.clone()).expect("frame new"),
        frame
    );

    let write = RecordWrite::new(1, 0, 4, 2, 0x11, &payload).expect("r17 write");
    assert_eq!(write.frame(), frame);
    assert_eq!(write.payload().as_slice(), payload.as_slice());
    assert_eq!(write.response_key(), [1, 0, 4, 2, 0x11, 0, 0]);
    assert_eq!(
        write.encode_reports().expect("reports"),
        vec![padded_report(FRAME)]
    );
    assert!(Request::from(write).is_write());

    // Length/checksum corruption is rejected by the codec.
    let mut bad_checksum = wire.clone();
    bad_checksum[22] ^= 0x01;
    assert!(matches!(
        Frame::decode(&bad_checksum),
        Err(ProtocolError::InvalidChecksum { .. })
    ));
    let mut bad_length = wire.clone();
    bad_length.push(0x00);
    assert!(matches!(
        Frame::decode(&bad_length),
        Err(ProtocolError::FrameLengthMismatch { .. })
    ));
}

#[test]
fn routing_write_conservative_golden() {
    let lanes = [0x64, 0, 0, 0, 0, 0, 0, 0];
    let routing = RoutingWrite::conservative(1, 0, 4, 7, &lanes).expect("TEST-004 r33");
    assert_eq!(routing.address(), 1);
    assert_eq!(routing.block(), 7);
    assert_eq!(routing.record(), ROUTING_RECORD);
    assert_eq!(routing.lanes(), &lanes);
    assert_eq!(routing.response_key(), [1, 0, 4, 7, 0x21, 0, 0]);
    let frame = routing.frame();
    assert_eq!(frame.kind, 0xA1);
    assert_eq!(frame.slot, 0);
    assert_eq!(frame.group, 4);
    assert_eq!(frame.index, 7);
    assert_eq!(frame.selector, 0x21);
    assert_eq!(frame.echo, [0, 0]);
    assert_eq!(frame.payload, lanes);
    assert_eq!(frame.encode().expect("encode"), hex(TEST004_R33_FRAME));
    assert_eq!(
        routing.encode_reports().expect("reports"),
        vec![padded_report(TEST004_R33_FRAME)]
    );

    let block0 = RoutingWrite::conservative(1, 0, 4, 0, &lanes).expect("r33 block 0");
    assert_eq!(
        block0.frame().encode().expect("encode"),
        hex(R33_BLOCK0_FRAME)
    );

    // All lanes are limited to the observed conservative set {0x00, 0x64}.
    RoutingWrite::conservative(1, 0, 4, 0, &[0x00; 8]).expect("all off");
    RoutingWrite::conservative(1, 0, 4, 9, &[0x64; 8]).expect("all on");
    let mixed = [0x00, 0x64, 0x00, 0x64, 0x64, 0x00, 0x64, 0x00];
    let mixed = RoutingWrite::conservative(1, 0, 4, 3, &mixed).expect("mixed conservative");
    assert_eq!(
        mixed.lanes(),
        &[0x00, 0x64, 0x00, 0x64, 0x64, 0x00, 0x64, 0x00]
    );
    let ack_report = roundtrip_reports(
        &Frame::new(0x51, 1, 0, 4, 3, 0x21, [0, 0], Vec::<u8>::new()).expect("ack frame"),
    )[0];
    assert_eq!(
        mixed.validate_ack(&ack_report).expect("r33 ACK").selector,
        0x21
    );
}

#[test]
fn ack_golden_from_test009_fixture() {
    // Exact recorded TEST-009 G1 write frame from test-009-G1-.../tx_frame.bin.
    let tx_frame = hex("777777eea10100090500000008003c00190000320100b2aa");
    let frame = Frame::decode(&tx_frame).expect("G1 tx frame");
    assert_eq!(frame.response_key(), [1, 0, 9, 5, 0, 0, 0]);

    let report = hex(TEST009_G1_ACK_REPORT);
    assert_eq!(report.len(), HID_REPORT_SIZE);
    let ack = validate_ack(&report, frame.response_key()).expect("G1 ACK");
    assert_eq!(ack.kind, 0x51);
    assert_eq!(ack.address, 1);
    assert_eq!(ack.slot, 0);
    assert_eq!(ack.group, 9);
    assert_eq!(ack.index, 5);
    assert_eq!(ack.selector, 0);
    assert_eq!(ack.echo, [0, 0]);
    assert_eq!(ack.payload_length, 0);
    assert!(!ack.persisted_verified());
    assert!(!ack.dsp_applied_verified());
}

#[test]
fn read_version_response_golden() {
    let request = version_read_request();
    let report = padded_report(VERSION_RESPONSE_FRAME);
    let response = decode_read_response(&request, [report]).expect("version response");
    assert_eq!(response.kind, 0x53);
    assert_eq!(response.response_key, [1, 0, 9, 4, 0, 0, 0]);
    assert_eq!(response.payload, ReadPayload::Version(*b"MLPH-EV1.03"));
    assert_eq!(response.payload_bytes(), b"MLPH-EV1.03");

    let mut reader = ReadResponseReader::new(&request).expect("reader");
    assert_eq!(reader.feed(&report).expect("feed"), Some(response.clone()));
    assert_eq!(reader.finish().expect("finish"), response);
}

#[test]
fn read_global_response_golden_from_test009_fixture() {
    let request = ReadRequest::from(GlobalRead::new(1, 5).expect("G1 request"));
    let report = hex(TEST009_G1_AFTER_REPORT);
    assert_eq!(report.len(), HID_REPORT_SIZE);
    let response = decode_read_response(&request, [&report[..]]).expect("G1 response");
    assert_eq!(response.kind, 0x53);
    assert_eq!(response.response_key, [1, 0, 9, 5, 0, 0, 0]);
    assert_eq!(
        response.payload,
        ReadPayload::Global {
            index: GlobalIndex::G1,
            bytes: [0x3c, 0x00, 0x19, 0x00, 0x00, 0x32, 0x01, 0x00],
        }
    );

    // Synthetic reference-encoded G0/G2 replies (not hardware captures).
    let g0_payload = hex("04 00 01 00 00 00 00 00");
    let g0_reply = roundtrip_reports(
        &Frame::new(0x53, 1, 0, 9, 2, 0, [0, 0], g0_payload.clone()).expect("G0 reply"),
    );
    let g0 = decode_read_response(
        &ReadRequest::from(GlobalRead::new(1, 2).expect("G0 request")),
        g0_reply,
    )
    .expect("G0 decoded");
    assert_eq!(
        g0.payload,
        ReadPayload::Global {
            index: GlobalIndex::G0,
            bytes: [0x04, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00],
        }
    );

    let g2_payload = hex("06 0c 0f 12 16 17 00 00");
    let g2_reply = roundtrip_reports(
        &Frame::new(0x53, 1, 0, 9, 6, 0, [0, 0], g2_payload.clone()).expect("G2 reply"),
    );
    let g2 = decode_read_response(
        &ReadRequest::from(GlobalRead::new(1, 6).expect("G2 request")),
        g2_reply,
    )
    .expect("G2 decoded");
    assert_eq!(
        g2.payload,
        ReadPayload::Global {
            index: GlobalIndex::G2,
            bytes: [0x06, 0x0c, 0x0f, 0x12, 0x16, 0x17, 0x00, 0x00],
        }
    );
}

#[test]
fn read_block_response_golden_from_test009_fixture() {
    let request = ReadRequest::from(BlockRead::new(1, 0, 4, 7).expect("block 7 request"));
    let reports = split_reports(TEST009_BLOCK7_REPORTS);
    assert_eq!(reports.len(), 5);
    let response = decode_read_response(&request, &reports).expect("block 7 response");
    assert_eq!(response.kind, 0x53);
    assert_eq!(response.response_key, [1, 0, 4, 7, 0x77, 0, 0]);
    let expected_payload = hex(TEST009_BLOCK7_PAYLOAD);
    assert_eq!(expected_payload.len(), BANK4_SIZE);
    assert_eq!(
        response.payload,
        ReadPayload::Block {
            group: BankGroup::Bank4,
            block: 7,
            bytes: expected_payload.clone(),
        }
    );
    assert_eq!(response.payload_bytes(), expected_payload.as_slice());

    let mut reader = ReadResponseReader::new(&request).expect("reader");
    for (index, report) in reports[..4].iter().enumerate() {
        assert!(
            reader.feed(report).expect("intermediate report").is_none(),
            "report {index} should not complete"
        );
    }
    let completed = reader
        .feed(&reports[4])
        .expect("final report")
        .expect("completed");
    assert_eq!(completed, response);
    assert_eq!(reader.finish().expect("finish"), response);
}

#[test]
fn request_validation_rejections() {
    assert_eq!(
        VersionRead::new(256),
        Err(RequestError::InvalidAddress { address: 256 })
    );
    assert_eq!(
        GlobalRead::new(256, 5),
        Err(RequestError::InvalidAddress { address: 256 })
    );
    assert_eq!(
        BlockRead::new(256, 0, 4, 0),
        Err(RequestError::InvalidAddress { address: 256 })
    );
    assert_eq!(
        RecordWrite::new(256, 0, 4, 0, 0, &[0; 8]),
        Err(RequestError::InvalidAddress { address: 256 })
    );
    assert_eq!(
        RoutingWrite::conservative(256, 0, 4, 0, &[0; 8]),
        Err(RequestError::InvalidAddress { address: 256 })
    );

    for slot in [1, 7, 0xFF] {
        assert_eq!(
            BlockRead::new(1, slot, 4, 0),
            Err(RequestError::InvalidSlot { slot })
        );
        assert_eq!(
            RecordWrite::new(1, slot, 4, 0, 0, &[0; 8]),
            Err(RequestError::InvalidSlot { slot })
        );
        assert_eq!(
            RoutingWrite::conservative(1, slot, 4, 0, &[0; 8]),
            Err(RequestError::InvalidSlot { slot })
        );
    }

    for group in [0, 2, 5, 9, 0xFF] {
        assert_eq!(
            BlockRead::new(1, 0, group, 0),
            Err(RequestError::InvalidGroup { group })
        );
    }
    for group in [0, 3, 9, 0xFF] {
        assert_eq!(
            RecordWrite::new(1, 0, group, 0, 0, &[0; 8]),
            Err(RequestError::InvalidGroup { group })
        );
        assert_eq!(
            RoutingWrite::conservative(1, 0, group, 0, &[0; 8]),
            Err(RequestError::InvalidGroup { group })
        );
    }

    for block in [5, 10, 0xFF] {
        assert_eq!(
            BlockRead::new(1, 0, 3, block),
            Err(RequestError::InvalidBlock { group: 3, block })
        );
    }
    for block in [10, 11, 0xFF] {
        assert_eq!(
            BlockRead::new(1, 0, 4, block),
            Err(RequestError::InvalidBlock { group: 4, block })
        );
        assert_eq!(
            RecordWrite::new(1, 0, 4, block, 0, &[0; 8]),
            Err(RequestError::InvalidBlock { group: 4, block })
        );
        assert_eq!(
            RoutingWrite::conservative(1, 0, 4, block, &[0; 8]),
            Err(RequestError::InvalidBlock { group: 4, block })
        );
    }

    for record in [0x25, 0x26, 0xFF] {
        assert_eq!(
            RecordWrite::new(1, 0, 4, 0, record, &[0; 8]),
            Err(RequestError::InvalidRecord { record })
        );
    }
}

#[test]
fn record_payload_and_routing_lane_rejections() {
    let short = [0_u8; 7];
    let long = [0_u8; 9];
    for payload in [&[][..], &short[..], &long[..], &[0_u8; 16][..]] {
        assert_eq!(
            RecordWrite::new(1, 0, 4, 0, 0, payload),
            Err(RequestError::InvalidPayloadLength {
                expected: 8,
                actual: payload.len()
            })
        );
        assert_eq!(
            RoutingWrite::conservative(1, 0, 4, 0, payload),
            Err(RequestError::InvalidPayloadLength {
                expected: 8,
                actual: payload.len()
            })
        );
    }

    for index in [0, 1, 3, 4, 7, 0xFF] {
        assert_eq!(
            GlobalRead::new(1, index),
            Err(RequestError::InvalidGlobalIndex { index })
        );
        assert_eq!(
            GlobalIndex::from_wire_byte(index),
            Err(RequestError::InvalidGlobalIndex { index })
        );
    }
    for raw in GLOBAL_INDEXES {
        assert!(GlobalIndex::from_wire_byte(raw).is_ok());
    }

    for (lane, value) in [(0, 0x01), (3, 0x32), (7, 0x65), (4, 0xFF)] {
        let mut lanes = [0_u8; 8];
        lanes[lane] = value;
        assert_eq!(
            RoutingWrite::conservative(1, 0, 4, 0, &lanes),
            Err(RequestError::InvalidRoutingLane { lane, value })
        );
    }
}

#[test]
fn ack_validation_rejections() {
    let key = [1, 0, 4, 2, 0x23, 0, 0];
    let base = padded_report(TEST015_ACK_FRAME);
    assert!(validate_ack(&base, key).is_ok());

    for size in [0_usize, 1, 15, 63, 65] {
        let mut report = vec![0_u8; size];
        if size > base.len() {
            report[..base.len()].copy_from_slice(&base);
        } else {
            report.copy_from_slice(&base[..size]);
        }
        assert_eq!(
            validate_ack(&report, key),
            Err(ProtocolError::ExpectedReportSize { actual: size })
        );
    }

    let mut bad_sync = base;
    bad_sync[0] = 0x00;
    assert_eq!(
        validate_ack(&bad_sync, key),
        Err(ProtocolError::BadSyncOrTruncatedHeader)
    );

    // 0x52 is detected before echo/key comparison; error replies do not copy echo.
    let error_report = roundtrip_reports(
        &Frame::new(0x52, 1, 0, 4, 2, 0x23, [0xAA, 0xBB], Vec::<u8>::new()).expect("error frame"),
    )[0];
    assert_eq!(
        validate_ack(&error_report, key),
        Err(ProtocolError::DeviceValidationError {
            report: error_report
        })
    );

    for wrong_type in [0x53_u8, 0x50, 0x54] {
        let mut report = base;
        report[4] = wrong_type;
        assert_eq!(
            validate_ack(&report, key),
            Err(ProtocolError::UnexpectedResponseType {
                expected: 0x51,
                actual: wrong_type
            })
        );
    }

    for position in 5..12 {
        let mut report = base;
        report[position] ^= 0x01;
        let mut actual = key;
        actual[position - 5] ^= 0x01;
        assert_eq!(
            validate_ack(&report, key),
            Err(ProtocolError::ResponseHeaderMismatch {
                expected: key,
                actual
            })
        );
    }

    let mut bad_length = base;
    bad_length[12] = 0x01;
    assert_eq!(
        validate_ack(&bad_length, key),
        Err(ProtocolError::NonZeroAckLength { length: 1 })
    );

    let mut bad_terminator = base;
    bad_terminator[15] = 0xAB;
    assert_eq!(
        validate_ack(&bad_terminator, key),
        Err(ProtocolError::BadTerminator(0xAB))
    );

    let mut bad_checksum = base;
    bad_checksum[14] ^= 0x01;
    assert_eq!(
        validate_ack(&bad_checksum, key),
        Err(ProtocolError::InvalidChecksum {
            expected: 0x75,
            actual: 0x74
        })
    );

    for position in [16_usize, 17, 63] {
        let mut bad_padding = base;
        bad_padding[position] = 0x01;
        assert_eq!(
            validate_ack(&bad_padding, key),
            Err(ProtocolError::NonZeroAckPadding)
        );
    }

    // Ordering: header mismatch precedes checksum, and nonzero length
    // precedes terminator/checksum/padding checks.
    let mut header_and_checksum = base;
    header_and_checksum[5] ^= 0x01;
    header_and_checksum[14] ^= 0x01;
    assert!(matches!(
        validate_ack(&header_and_checksum, key),
        Err(ProtocolError::ResponseHeaderMismatch { .. })
    ));
    let mut length_and_terminator = base;
    length_and_terminator[12] = 0x01;
    length_and_terminator[15] = 0x00;
    assert_eq!(
        validate_ack(&length_and_terminator, key),
        Err(ProtocolError::NonZeroAckLength { length: 1 })
    );
}

#[test]
fn read_response_header_and_type_rejections() {
    let request = version_read_request();
    let version_report = padded_report(VERSION_RESPONSE_FRAME);
    assert_eq!(
        decode_read_response(&request, [version_report]).expect("valid"),
        ReadResponseReader::new(&request)
            .expect("reader")
            .feed(&version_report)
            .expect("feed")
            .expect("complete")
    );

    let mut short = version_report.to_vec();
    short.pop();
    assert_eq!(
        decode_read_response(&request, [&short[..]]),
        Err(ProtocolError::ExpectedReportSize { actual: 63 })
    );

    let mut bad_sync = version_report;
    bad_sync[1] = 0x00;
    assert_eq!(
        decode_read_response(&request, [bad_sync]),
        Err(ProtocolError::BadSyncOrTruncatedHeader)
    );

    // Error 0x52 precedes echo copying and must not be paired by echo/key.
    let error_report = roundtrip_reports(
        &Frame::new(0x52, 1, 0, 9, 4, 0, [0xAA, 0xBB], Vec::<u8>::new()).expect("error frame"),
    )[0];
    assert_eq!(
        decode_read_response(&request, [error_report]),
        Err(ProtocolError::DeviceValidationError {
            report: error_report
        })
    );

    for wrong_type in [0x51_u8, 0x50, 0x52, 0x54] {
        let mut report = version_report;
        report[4] = wrong_type;
        let expected = if wrong_type == 0x52 {
            ProtocolError::DeviceValidationError { report }
        } else {
            ProtocolError::UnexpectedResponseType {
                expected: 0x53,
                actual: wrong_type,
            }
        };
        assert_eq!(decode_read_response(&request, [report]), Err(expected));
    }

    for position in 5..12 {
        let mut report = version_report;
        report[position] ^= 0x01;
        let mut actual = [1, 0, 9, 4, 0, 0, 0];
        actual[position - 5] ^= 0x01;
        assert_eq!(
            decode_read_response(&request, [report]),
            Err(ProtocolError::ResponseHeaderMismatch {
                expected: [1, 0, 9, 4, 0, 0, 0],
                actual
            })
        );
    }
}

#[test]
fn read_response_payload_and_wire_rejections() {
    let request = version_read_request();
    let version_report = padded_report(VERSION_RESPONSE_FRAME);

    for length in [9_usize, 10, 12] {
        let payload = vec![b'X'; length];
        let frame = Frame::new(0x53, 1, 0, 9, 4, 0, [0, 0], payload).expect("bad version frame");
        let reports = frame.encode_reports().expect("reports");
        assert_eq!(
            decode_read_response(&request, reports),
            Err(ProtocolError::PayloadLengthMismatch {
                expected: 11,
                actual: length
            })
        );
    }

    let wrong_version =
        Frame::new(0x53, 1, 0, 9, 4, 0, [0, 0], b"MLPH-EV1.04".to_vec()).expect("wrong version");
    let reports = wrong_version.encode_reports().expect("reports");
    assert_eq!(
        decode_read_response(&request, reports),
        Err(ProtocolError::UnsupportedAppVersion {
            payload: b"MLPH-EV1.04".to_vec()
        })
    );

    let global_request = ReadRequest::from(GlobalRead::new(1, 5).expect("G1 request"));
    for length in [7_usize, 9] {
        let frame = Frame::new(0x53, 1, 0, 9, 5, 0, [0, 0], vec![0; length]).expect("bad global");
        let reports = frame.encode_reports().expect("reports");
        assert_eq!(
            decode_read_response(&global_request, reports),
            Err(ProtocolError::PayloadLengthMismatch {
                expected: 8,
                actual: length
            })
        );
    }

    let block_request = ReadRequest::from(BlockRead::new(1, 0, 4, 0).expect("block request"));
    for length in [295_usize, 297] {
        let frame =
            Frame::new(0x53, 1, 0, 4, 0, 0x77, [0, 0], vec![0; length]).expect("bad block frame");
        let reports = frame.encode_reports().expect("reports");
        assert_eq!(
            decode_read_response(&block_request, reports),
            Err(ProtocolError::PayloadLengthMismatch {
                expected: 296,
                actual: length
            })
        );
    }

    let mut bad_checksum = version_report;
    bad_checksum[25] ^= 0x01;
    assert_eq!(
        decode_read_response(&request, [bad_checksum]),
        Err(ProtocolError::InvalidChecksum {
            expected: 0x6F,
            actual: 0x6E
        })
    );

    let mut bad_terminator = version_report;
    bad_terminator[26] = 0x00;
    assert_eq!(
        decode_read_response(&request, [bad_terminator]),
        Err(ProtocolError::BadTerminator(0x00))
    );

    let mut nonzero_padding = version_report;
    nonzero_padding[27] = 0x01;
    assert_eq!(
        decode_read_response(&request, [nonzero_padding]),
        Err(ProtocolError::NonZeroFinalReportPadding)
    );
}

#[test]
fn read_response_streaming_rejections() {
    let request = version_read_request();
    let version_report = padded_report(VERSION_RESPONSE_FRAME);
    let mut bad_sync = version_report;
    bad_sync[1] = 0x00;

    // Incomplete multi-report response and finish behavior.
    let block_seven_request =
        ReadRequest::from(BlockRead::new(1, 0, 4, 7).expect("block 7 request"));
    let block_reports = split_reports(TEST009_BLOCK7_REPORTS);
    let mut incomplete = ReadResponseReader::new(&block_seven_request).expect("reader");
    for report in &block_reports[..4] {
        assert!(incomplete.feed(report).expect("partial").is_none());
    }
    assert_eq!(
        incomplete.finish(),
        Err(ProtocolError::IncompleteResponseReports)
    );

    // Extra report after completion and feeding after an error both reject.
    let mut completed = ReadResponseReader::new(&request).expect("reader");
    assert!(completed.feed(&version_report).expect("complete").is_some());
    assert_eq!(
        completed.feed(&version_report),
        Err(ProtocolError::UnexpectedReportAfterCompletion)
    );
    assert_eq!(
        decode_read_response(&request, [version_report, version_report]),
        Err(ProtocolError::UnexpectedReportAfterCompletion)
    );

    let mut failed = ReadResponseReader::new(&request).expect("reader");
    assert!(matches!(
        failed.feed(&bad_sync),
        Err(ProtocolError::BadSyncOrTruncatedHeader)
    ));
    assert_eq!(
        failed.feed(&version_report),
        Err(ProtocolError::UnexpectedReportAfterCompletion)
    );

    // A multi-report frame with a malformed second report is rejected.
    let full_reports = decode_read_response(&block_seven_request, &block_reports);
    assert!(full_reports.is_ok());
    let mut reader = ReadResponseReader::new(&block_seven_request).expect("reader");
    assert!(reader.feed(&block_reports[0]).expect("first").is_none());
    assert_eq!(
        reader.feed(&block_reports[1][..63]),
        Err(ProtocolError::ExpectedReportSize { actual: 63 })
    );

    // Sanity: HID_SYNC remains the verified sync marker.
    assert_eq!(HID_SYNC, [0x77, 0x77, 0x77, 0xEE]);
}
