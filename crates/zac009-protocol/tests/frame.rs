use zac009_protocol::{Frame, HID_REPORT_SIZE, ProtocolError, Reassembler, xor8};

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

#[test]
fn roundtrips_known_host_write_frame_exactly() {
    // First write from the TEST-015 W1 operator command.
    let wire = hex("77 77 77 ee a1 01 00 04 02 23 00 00 08 00 64 00 38 00 f4 01 00 01 25 aa");
    let frame = Frame::decode(&wire).expect("known frame must decode");
    assert_eq!(frame.kind, 0xA1);
    assert_eq!(frame.address, 0x01);
    assert_eq!(frame.slot, 0x00);
    assert_eq!(frame.group, 0x04);
    assert_eq!(frame.index, 0x02);
    assert_eq!(frame.selector, 0x23);
    assert_eq!(frame.echo, [0x00, 0x00]);
    assert_eq!(frame.payload, hex("64 00 38 00 f4 01 00 01"));
    assert_eq!(frame.encode().expect("encode"), wire);
    assert_eq!(
        frame.response_key(),
        [0x01, 0x00, 0x04, 0x02, 0x23, 0x00, 0x00]
    );
}

#[test]
fn roundtrips_known_ack_frame_exactly() {
    let wire = hex("77 77 77 ee 51 01 00 04 02 23 00 00 00 00 75 aa");
    let frame = Frame::decode(&wire).expect("ack must decode");
    assert_eq!(frame.kind, 0x51);
    assert_eq!(frame.payload, Vec::<u8>::new());
    assert_eq!(frame.encode().expect("encode"), wire);
}

#[test]
fn rejects_bad_frames() {
    let bad_sync = hex("00 77 77 ee 51 01 00 04 02 23 00 00 00 00 75 aa");
    assert!(matches!(
        Frame::decode(&bad_sync),
        Err(ProtocolError::BadSyncOrTruncatedHeader)
    ));

    let wire = hex("77 77 77 ee 51 01 00 04 02 23 00 00 00 00 75 aa");
    let mut bad_checksum = wire.clone();
    bad_checksum[14] ^= 0x01;
    assert!(matches!(
        Frame::decode(&bad_checksum),
        Err(ProtocolError::InvalidChecksum { .. })
    ));

    let mut bad_terminator = wire.clone();
    bad_terminator[15] = 0xAB;
    assert!(matches!(
        Frame::decode(&bad_terminator),
        Err(ProtocolError::BadTerminator(0xAB))
    ));

    let mut truncated = wire.clone();
    truncated.pop();
    assert!(matches!(
        Frame::decode(&truncated),
        Err(ProtocolError::FrameLengthMismatch { .. })
    ));
}

#[test]
fn encodes_report_boundaries_like_reference() {
    let frame = Frame::new(0x51, 0x01, 0x00, 0x04, 0x02, 0x23, [0, 0], []).expect("frame");
    let reports = frame.encode_reports().expect("reports");
    assert_eq!(reports.len(), 1);
    assert_eq!(
        &reports[0][..16],
        &hex("77 77 77 ee 51 01 00 04 02 23 00 00 00 00 75 aa")[..]
    );
    assert!(reports[0][16..].iter().all(|byte| *byte == 0));

    // Payload 48 -> exactly 64 bytes -> one report, no extra empty report.
    let exact = Frame::new(0xA1, 1, 0, 4, 0, 0, [0, 0], vec![0x11; 48]).expect("frame");
    let reports = exact.encode_reports().expect("reports");
    assert_eq!(reports.len(), 1);

    // Payload 49 -> 65 bytes -> two reports.
    let plus_one = Frame::new(0xA1, 1, 0, 4, 0, 0, [0, 0], vec![0x11; 49]).expect("frame");
    let reports = plus_one.encode_reports().expect("reports");
    assert_eq!(reports.len(), 2);
}

#[test]
fn reassembles_and_rejects_padding_or_incomplete() {
    let frame = Frame::new(0xA1, 1, 0, 4, 0, 0x23, [0, 0], vec![0xAA; 100]).expect("frame");
    let reports = frame.encode_reports().expect("reports");
    assert_eq!(reports.len(), 2);

    let mut reassembler = Reassembler::new(296, None).expect("reassembler");
    assert!(
        reassembler
            .feed(&reports[0])
            .expect("first report")
            .is_none()
    );
    let complete = reassembler
        .feed(&reports[1])
        .expect("second report")
        .expect("completed frame");
    assert_eq!(complete, frame);
    assert!(matches!(
        reassembler.feed(&reports[0]),
        Err(ProtocolError::UnexpectedReportAfterCompletion)
    ));

    let incomplete = Reassembler::new(296, None).expect("reassembler");
    assert!(matches!(
        incomplete.finish(),
        Err(ProtocolError::IncompleteResponseReports)
    ));

    let mut expected = Reassembler::new(296, Some(99)).expect("reassembler");
    assert!(matches!(
        expected.feed(&reports[0]),
        Err(ProtocolError::PayloadLengthMismatch { .. })
    ));

    let short = Frame::new(0x51, 1, 0, 4, 0, 0x23, [0, 0], []).expect("frame");
    let short_reports = short.encode_reports().expect("reports");
    let mut padded = short_reports[0];
    padded[16] = 1;
    let mut reassembler = Reassembler::new(296, Some(0)).expect("reassembler");
    assert!(matches!(
        reassembler.feed(&padded),
        Err(ProtocolError::NonZeroFinalReportPadding)
    ));
}

#[test]
fn rejects_oversized_and_short_and_nonzero_multi_report_padding() {
    assert!(matches!(
        Frame::new(0xA1, 1, 0, 4, 0, 0, [0, 0], vec![0u8; 65_536]),
        Err(ProtocolError::PayloadTooLarge { length: 65_536 })
    ));
    assert!(matches!(
        Frame::decode(&[0x77, 0x77, 0x77, 0xEE, 0x51]),
        Err(ProtocolError::BadSyncOrTruncatedHeader)
    ));
    assert!(matches!(
        Reassembler::new(65_536, None),
        Err(ProtocolError::PayloadExceedsBound { .. })
    ));
    assert!(matches!(
        Reassembler::new(10, Some(11)),
        Err(ProtocolError::PayloadExceedsBound { .. })
    ));

    let frame = Frame::new(0xA1, 1, 0, 4, 0, 0x23, [0, 0], vec![0xAA; 100]).expect("frame");
    let mut reports = frame.encode_reports().expect("reports");
    assert_eq!(reports.len(), 2);
    // 100-byte payload + 16 overhead = 116 bytes; second report carries 52
    // bytes of frame followed by padding. Nonzero final padding must reject.
    reports[1][52] = 1;
    let mut reassembler = Reassembler::new(296, None).expect("reassembler");
    assert!(reassembler.feed(&reports[0]).expect("first").is_none());
    assert!(matches!(
        reassembler.feed(&reports[1]),
        Err(ProtocolError::NonZeroFinalReportPadding)
    ));
}

#[test]
fn xor8_matches_reference_property() {
    for value in [0_u8, 1, 0x5A, 0x80, 0xFF] {
        assert_eq!(xor8(&[value]), value);
        assert_eq!(xor8(&[value, value]), 0);
    }
    assert_eq!(xor8(&hex("51 01 00 04 02 23 00 00 00 00")), 0x75);
    let _ = HID_REPORT_SIZE;
    let _ = Reassembler::new(296, None).expect("reassembler");
}
