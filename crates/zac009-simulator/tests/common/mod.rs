#![allow(dead_code)]

use std::path::{Path, PathBuf};

use zac009_protocol::{Frame, HID_REPORT_SIZE};
use zac009_simulator::{
    BANK03_TOTAL_SIZE, BANK04_BLOCK_SIZE, BANK04_TOTAL_SIZE, DEFAULT_GLOBALS, FixtureKind,
    GLOBALS_SIZE, SimulatorDevice,
};

pub const TEST_ADDRESS: u8 = 1;

pub fn from_hex(text: &str) -> Vec<u8> {
    let cleaned: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    assert_eq!(cleaned.len() % 2, 0, "odd hex length: {text}");
    (0..cleaned.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&cleaned[index..index + 2], 16).expect("valid hex byte"))
        .collect()
}

pub fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("String write");
    }
    out
}

/// Deterministic policy-valid 296-byte Bank04 block matching the core test
/// fixture pattern (r00..r30 PEQ fields in candidate ranges, r31 in policy).
pub fn pattern_block(seed: u8) -> Vec<u8> {
    let mut block: Vec<u8> = (0..BANK04_BLOCK_SIZE)
        .map(|index| {
            let value = (u16::try_from(index)
                .expect("index fits")
                .wrapping_mul(37)
                .wrapping_add(u16::from(seed)))
            .wrapping_add(11);
            u8::try_from(value & 0xFF).expect("masked byte")
        })
        .collect();
    for band in 0..31_u16 {
        let start = usize::from(band) * 8;
        let freq = 20 + (u16::from(seed).wrapping_add(band).wrapping_mul(97)) % 19_980;
        let gain = (u16::from(seed).wrapping_add(band.wrapping_mul(13))) % 1201;
        let bandwidth = (u16::from(seed)
            .wrapping_mul(3)
            .wrapping_add(band.wrapping_mul(7)))
            % 1001;
        block[start..start + 2].copy_from_slice(&freq.to_le_bytes());
        block[start + 2..start + 4].copy_from_slice(&gain.to_le_bytes());
        block[start + 4..start + 6].copy_from_slice(&bandwidth.to_le_bytes());
    }
    let r31 = 31 * 8;
    block[r31] = seed % 2;
    block[r31 + 1] = (seed / 2) % 2;
    let gain = 480 + (u16::from(seed) % 121);
    block[r31 + 2..r31 + 4].copy_from_slice(&gain.to_le_bytes());
    let times = [0_u16, 5, 10, 20];
    block[r31 + 4..r31 + 6].copy_from_slice(&times[usize::from(seed) % 4].to_le_bytes());
    block
}

pub fn bank04_with_pattern(seed: u8) -> Vec<u8> {
    let mut bank = vec![0_u8; BANK04_TOTAL_SIZE];
    for block in 0_u8..10 {
        let start = usize::from(block) * BANK04_BLOCK_SIZE;
        let block_bytes = pattern_block(seed.wrapping_add(block));
        bank[start..start + BANK04_BLOCK_SIZE].copy_from_slice(&block_bytes);
    }
    bank
}

pub fn bank03_with_pattern(seed: u8) -> Vec<u8> {
    (0..BANK03_TOTAL_SIZE)
        .map(|index| {
            let value = u16::try_from(index)
                .expect("index fits")
                .wrapping_mul(13)
                .wrapping_add(u16::from(seed))
                .wrapping_add(7);
            u8::try_from(value & 0xFF).expect("masked byte")
        })
        .collect()
}

pub fn device_with_pattern(seed: u8) -> SimulatorDevice {
    SimulatorDevice::from_parts(
        &bank04_with_pattern(seed),
        &bank03_with_pattern(seed),
        &DEFAULT_GLOBALS,
    )
    .expect("valid pattern device")
}

pub fn version_request() -> Frame {
    Frame::new(0xA2, TEST_ADDRESS, 0, 9, 4, 0, [0, 0], Vec::new()).expect("version request")
}

pub fn global_request(index: u8) -> Frame {
    Frame::new(0xA2, TEST_ADDRESS, 0, 9, index, 0, [0, 0], Vec::new()).expect("global request")
}

pub fn block_request(group: u8, block: u8) -> Frame {
    Frame::new(
        0xA2,
        TEST_ADDRESS,
        0,
        group,
        block,
        0x77,
        [0, 0],
        Vec::new(),
    )
    .expect("block request")
}

pub fn write_frame(block: u8, record: u8, payload: &[u8], echo: [u8; 2]) -> Frame {
    Frame::new(
        0xA1,
        TEST_ADDRESS,
        0,
        4,
        block,
        record,
        echo,
        payload.to_vec(),
    )
    .expect("write frame")
}

pub fn global_write_frame(index: u8, payload: &[u8], echo: [u8; 2]) -> Frame {
    Frame::new(0xA1, TEST_ADDRESS, 0, 9, index, 0, echo, payload.to_vec())
        .expect("global write frame")
}

/// Encode a frame to its first 64-byte report (request frames are one report).
pub fn request_report(frame: &Frame) -> Vec<u8> {
    frame
        .encode_reports()
        .expect("frame reports")
        .into_iter()
        .next()
        .expect("at least one report")
        .to_vec()
}

/// Decode the frame prefix from one 64-byte report.
pub fn decode_report(report: &[u8]) -> Frame {
    assert_eq!(report.len(), HID_REPORT_SIZE, "report size");
    let payload_len = usize::from(u16::from_le_bytes([report[12], report[13]]));
    Frame::decode(&report[..16 + payload_len]).expect("decode frame")
}

pub fn proposed_peq_gain_flip(block: &[u8], record: u8) -> [u8; 8] {
    assert_eq!(block.len(), BANK04_BLOCK_SIZE);
    let start = usize::from(record) * 8;
    let mut proposed: [u8; 8] = block[start..start + 8].try_into().expect("record slice");
    let current = u16::from_le_bytes([proposed[2], proposed[3]]);
    let next = if current < 1200 {
        current + 1
    } else {
        current - 1
    };
    let bytes = next.to_le_bytes();
    proposed[2] = bytes[0];
    proposed[3] = bytes[1];
    proposed
}

pub fn proposed_r31_enable_flip(block: &[u8]) -> [u8; 8] {
    assert_eq!(block.len(), BANK04_BLOCK_SIZE);
    let start = 31 * 8;
    let mut proposed: [u8; 8] = block[start..start + 8].try_into().expect("r31 slice");
    proposed[0] = u8::from(proposed[0] != 1);
    proposed
}

pub fn fixture_path(kind: FixtureKind) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(kind.relative_path())
}

pub fn default_globals() -> [u8; GLOBALS_SIZE] {
    DEFAULT_GLOBALS
}
