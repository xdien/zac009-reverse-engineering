#![allow(dead_code)]

pub fn from_hex(text: &str) -> Vec<u8> {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(cleaned.len() % 2 == 0, "odd hex length: {text}");
    (0..cleaned.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&cleaned[index..index + 2], 16).expect("valid hex"))
        .collect()
}

pub fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;

    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("writing to String cannot fail");
    }
    out
}

pub fn pattern_block(seed: u8) -> Vec<u8> {
    let mut block: Vec<u8> = (0..296)
        .map(|index| {
            let value =
                (u16::try_from(index).expect("index fits") * 37 + u16::from(seed)).wrapping_add(11);
            u8::try_from(value & 0xFF).expect("masked to byte")
        })
        .collect();
    // Keep deterministic unknown/other bytes from the pattern, but give
    // r00..r30 and r31 policy-valid baseline words so write-plan tests exercise
    // the intended field rather than accidental out-of-policy raw bytes.
    // Bytes 6..7 stay pattern-derived (unknown preserved bytes).
    for band in 0..31_u32 {
        let start = usize::try_from(band).expect("band fits") * 8;
        let freq = 20 + (u32::from(seed) + band) * 97 % 19_980;
        let gain = (u32::from(seed) + band * 13) % 1201;
        let bandwidth = (u32::from(seed) * 3 + band * 7) % 1001;
        block[start..start + 2]
            .copy_from_slice(&u16::try_from(freq).expect("freq fits").to_le_bytes());
        block[start + 2..start + 4]
            .copy_from_slice(&u16::try_from(gain).expect("gain fits").to_le_bytes());
        block[start + 4..start + 6].copy_from_slice(
            &u16::try_from(bandwidth)
                .expect("bandwidth fits")
                .to_le_bytes(),
        );
    }
    let r31 = 31 * 8;
    block[r31] = seed % 2;
    block[r31 + 1] = (seed / 2) % 2;
    let gain = 480 + u32::from(seed) % 121;
    block[r31 + 2..r31 + 4].copy_from_slice(&u16::try_from(gain).expect("gain fits").to_le_bytes());
    let times = [0_u16, 5, 10, 20];
    block[r31 + 4..r31 + 6].copy_from_slice(&times[usize::from(seed) % 4].to_le_bytes());
    block
}

pub fn diffs(before: &[u8], after: &[u8]) -> Vec<usize> {
    assert_eq!(before.len(), after.len());
    before
        .iter()
        .zip(after.iter())
        .enumerate()
        .filter_map(|(index, (a, b))| (a != b).then_some(index))
        .collect()
}

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use zac009_core::{BlockRead, Session, SessionConfig, WritePolicy};
use zac009_protocol::{Frame, HID_REPORT_SIZE};
use zac009_transport::{ConnectionState, DeviceIdentity, Transport, TransportError};

/// Logical address used by all scripted tests.
pub const TEST_ADDRESS: u8 = 1;

/// Shared scripted in-memory transport log (no hardware, no network).
#[derive(Debug, Default)]
pub struct ScriptedLog {
    pub sent: Vec<Vec<u8>>,
    pub incoming: VecDeque<Result<Vec<u8>, TransportError>>,
    pub send_outcomes: VecDeque<Result<(), TransportError>>,
}

/// Handle used by tests to script replies and inspect sent messages while the
/// session owns the transport.
#[derive(Clone)]
pub struct ScriptedHandle {
    log: Rc<RefCell<ScriptedLog>>,
    state: Rc<Cell<ConnectionState>>,
    use_alternate_identity: Rc<Cell<bool>>,
    flip_state_after_receive: Rc<Cell<Option<ConnectionState>>>,
    flip_identity_after_receive: Rc<Cell<bool>>,
}

impl Default for ScriptedHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptedHandle {
    pub fn new() -> Self {
        Self {
            log: Rc::new(RefCell::new(ScriptedLog::default())),
            state: Rc::new(Cell::new(ConnectionState::Ready)),
            use_alternate_identity: Rc::new(Cell::new(false)),
            flip_state_after_receive: Rc::new(Cell::new(None)),
            flip_identity_after_receive: Rc::new(Cell::new(false)),
        }
    }

    pub fn transport(&self) -> ScriptedTransport {
        self.transport_with_profiles(test_identity(), test_identity())
    }

    pub fn transport_with_identity(&self, identity: DeviceIdentity) -> ScriptedTransport {
        self.transport_with_profiles(identity.clone(), identity)
    }

    pub fn transport_with_profiles(
        &self,
        identity: DeviceIdentity,
        alternate_identity: DeviceIdentity,
    ) -> ScriptedTransport {
        ScriptedTransport {
            identity,
            alternate_identity,
            use_alternate_identity: Rc::clone(&self.use_alternate_identity),
            state: Rc::clone(&self.state),
            flip_state_after_receive: Rc::clone(&self.flip_state_after_receive),
            flip_identity_after_receive: Rc::clone(&self.flip_identity_after_receive),
            log: Rc::clone(&self.log),
        }
    }

    pub fn set_state(&self, state: ConnectionState) {
        self.state.set(state);
    }

    pub fn set_alternate_identity_active(&self, active: bool) {
        self.use_alternate_identity.set(active);
    }

    pub fn set_state_after_next_receive(&self, state: Option<ConnectionState>) {
        self.flip_state_after_receive.set(state);
    }

    pub fn switch_identity_after_next_receive(&self, switch: bool) {
        self.flip_identity_after_receive.set(switch);
    }

    pub fn push_receive(&self, bytes: impl Into<Vec<u8>>) {
        self.log.borrow_mut().incoming.push_back(Ok(bytes.into()));
    }

    pub fn push_receive_error(&self, error: TransportError) {
        self.log.borrow_mut().incoming.push_back(Err(error));
    }

    pub fn push_frame_reports(&self, frame: &Frame) {
        for report in frame.encode_reports().expect("frame reports") {
            self.push_receive(report.to_vec());
        }
    }

    pub fn push_send_ok(&self) {
        self.log.borrow_mut().send_outcomes.push_back(Ok(()));
    }

    pub fn push_send_error(&self, error: TransportError) {
        self.log.borrow_mut().send_outcomes.push_back(Err(error));
    }

    pub fn sent(&self) -> Vec<Vec<u8>> {
        self.log.borrow().sent.clone()
    }

    pub fn sent_count(&self) -> usize {
        self.log.borrow().sent.len()
    }

    pub fn clear_sent(&self) {
        self.log.borrow_mut().sent.clear();
    }
}

pub struct ScriptedTransport {
    identity: DeviceIdentity,
    alternate_identity: DeviceIdentity,
    use_alternate_identity: Rc<Cell<bool>>,
    state: Rc<Cell<ConnectionState>>,
    flip_state_after_receive: Rc<Cell<Option<ConnectionState>>>,
    flip_identity_after_receive: Rc<Cell<bool>>,
    log: Rc<RefCell<ScriptedLog>>,
}

impl Transport for ScriptedTransport {
    fn identity(&self) -> &DeviceIdentity {
        if self.use_alternate_identity.get() {
            &self.alternate_identity
        } else {
            &self.identity
        }
    }

    fn state(&self) -> ConnectionState {
        self.state.get()
    }

    fn send(&mut self, message: &[u8], _timeout: Duration) -> Result<(), TransportError> {
        let mut log = self.log.borrow_mut();
        log.sent.push(message.to_vec());
        match log.send_outcomes.pop_front() {
            Some(outcome) => outcome,
            None => Ok(()),
        }
    }

    fn receive(&mut self, _timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let result = self
            .log
            .borrow_mut()
            .incoming
            .pop_front()
            .unwrap_or(Err(TransportError::Timeout));
        if let Some(state) = self.flip_state_after_receive.take() {
            self.state.set(state);
        }
        if self.flip_identity_after_receive.take() {
            self.use_alternate_identity.set(true);
        }
        result
    }
}

pub fn test_identity() -> DeviceIdentity {
    DeviceIdentity {
        vendor_id: Some(0x0483),
        product_id: Some(0x5750),
        serial: Some("SCRIPTED-TEST".to_owned()),
        firmware: Some("MLPH-EV1.03".to_owned()),
    }
}

pub fn padded_report_hex(frame_hex: &str) -> Vec<u8> {
    let bytes = from_hex(frame_hex);
    assert!(bytes.len() <= HID_REPORT_SIZE);
    let mut report = vec![0_u8; HID_REPORT_SIZE];
    report[..bytes.len()].copy_from_slice(&bytes);
    report
}

pub fn push_version_ok(handle: &ScriptedHandle) {
    handle.push_frame_reports(
        &Frame::new(
            0x53,
            TEST_ADDRESS,
            0,
            9,
            4,
            0,
            [0, 0],
            b"MLPH-EV1.03".to_vec(),
        )
        .expect("version response frame"),
    );
}

pub fn open_writable(handle: &ScriptedHandle) -> Session<ScriptedTransport> {
    push_version_ok(handle);
    let config = SessionConfig::new(TEST_ADDRESS, Duration::from_secs(1)).allow_writes();
    let session = Session::open(handle.transport(), config).expect("open writable session");
    handle.clear_sent();
    session
}

pub fn open_read_only(handle: &ScriptedHandle) -> Session<ScriptedTransport> {
    push_version_ok(handle);
    let config = SessionConfig::new(TEST_ADDRESS, Duration::from_secs(1));
    let session = Session::open(handle.transport(), config).expect("open read-only session");
    assert_eq!(session.write_policy(), WritePolicy::ReadOnly);
    handle.clear_sent();
    session
}

pub fn push_bank4_block_read(handle: &ScriptedHandle, block: u8, payload: &[u8]) {
    let frame = Frame::new(
        0x53,
        TEST_ADDRESS,
        0,
        4,
        block,
        0x77,
        [0, 0],
        payload.to_vec(),
    )
    .expect("block response frame");
    handle.push_frame_reports(&frame);
}

pub fn push_global_read(handle: &ScriptedHandle, index: u8, payload: [u8; 8]) {
    let frame = Frame::new(0x53, TEST_ADDRESS, 0, 9, index, 0, [0, 0], payload.to_vec())
        .expect("global response frame");
    handle.push_frame_reports(&frame);
}

pub fn push_ack(handle: &ScriptedHandle, block: u8, record: u8) {
    let frame =
        Frame::new(0x51, TEST_ADDRESS, 0, 4, block, record, [0, 0], Vec::new()).expect("ACK frame");
    handle.push_frame_reports(&frame);
}

pub fn decode_report_message(report: &[u8]) -> Frame {
    assert!(report.len() >= 14 + 2, "report too short");
    let payload_len = usize::from(u16::from_le_bytes([report[12], report[13]]));
    let frame_len = payload_len + 16;
    assert!(frame_len <= report.len(), "report truncated");
    Frame::decode(&report[..frame_len]).expect("decode report frame")
}

pub fn bank4_block_read(block: u8, bytes: &[u8]) -> BlockRead {
    assert_eq!(bytes.len(), 296);
    BlockRead {
        group: zac009_protocol::BankGroup::Bank4,
        block,
        bytes: bytes.to_vec(),
    }
}

pub fn proposed_r31_with_enable_flip(block_bytes: &[u8]) -> [u8; 8] {
    let old: [u8; 8] = block_bytes[248..256].try_into().expect("r31 record");
    let mut proposed = old;
    proposed[0] = u8::from(old[0] != 1);
    proposed
}
