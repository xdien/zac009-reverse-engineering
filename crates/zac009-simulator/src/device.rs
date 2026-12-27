//! Pure in-memory ZAC-009 protocol/state simulator device.
//!
//! Ported from `python-zac009/zac009_sdk/mock_dsp.py` `MockDsp`. This models
//! the observed protocol and state machine only; it is NOT evidence about real
//! DSP audio processing, physical persistence or firmware behavior.
//!
//! State semantics:
//! * live Bank04 (`10 x 296` bytes) and committed EEPROM copy,
//! * live G0/G1/G2 globals (`3 x 8` bytes) and committed EEPROM copy,
//! * diagnostic-only Bank03 (`5 x 288` bytes; never writable through `A1`),
//! * pending dirty mask/global flag; EEPROM changes only on explicit
//!   [`SimulatorDevice::flush_eeprom`]; [`SimulatorDevice::reload_from_eeprom`]
//!   discards unflushed live changes like a power cycle,
//! * exact firmware version `MLPH-EV1.03`,
//! * fault injection queue and deterministic protocol log.
//!
//! [`SimulatorDevice`] is a cloneable handle to shared in-memory state. Clones
//! observe the same live/EEPROM state, faults and log; this lets tests keep a
//! handle while `Session` owns the transport. No filesystem or hardware access
//! exists in this module.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zac009_protocol::{
    ACK_KIND, ALLOWED_SLOT, BANK3_GROUP, BANK4_GROUP, BLOCK_READ_SELECTOR, ERROR_KIND, Frame,
    GLOBALS_GROUP, GlobalIndex, QUERY_KIND, READ_KIND, VERSION_INDEX, WRITE_KIND,
};

use crate::error::SimulatorError;
use crate::fault::{Fault, FaultKind, FaultParams, FaultTarget};
use crate::log::{LogDirection, LogEntry, hex_lower, write_jsonl};

/// Exact firmware version modeled by this simulator.
pub const APP_VERSION_STR: &str = "MLPH-EV1.03";
/// Exact firmware version bytes (`MLPH-EV1.03`).
pub const APP_VERSION_BYTES: [u8; 11] = *b"MLPH-EV1.03";

/// Number of Bank04 blocks.
pub const BANK04_BLOCKS: usize = 10;
/// Byte size of one Bank04 block.
pub const BANK04_BLOCK_SIZE: usize = 296;
/// Total Bank04 byte size (`10 x 296`).
pub const BANK04_TOTAL_SIZE: usize = BANK04_BLOCKS * BANK04_BLOCK_SIZE;

/// Number of diagnostic Bank03 blocks.
pub const BANK03_BLOCKS: usize = 5;
/// Byte size of one Bank03 block.
pub const BANK03_BLOCK_SIZE: usize = 288;
/// Total Bank03 byte size (`5 x 288`).
pub const BANK03_TOTAL_SIZE: usize = BANK03_BLOCKS * BANK03_BLOCK_SIZE;

/// Byte size of one record.
pub const RECORD_SIZE: usize = 8;
/// Number of records per Bank04 block (`0..=36`).
pub const RECORDS_PER_BLOCK: usize = 37;
/// Byte size of one global block.
pub const GLOBAL_SIZE: usize = 8;
/// Combined G0+G1+G2 byte size.
pub const GLOBALS_SIZE: usize = 24;

/// Default globals bytes matching Python `MockDsp` (`DEFAULT_GLOBALS`).
pub const DEFAULT_GLOBALS: [u8; GLOBALS_SIZE] = [
    0x04, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, // G0
    0x3c, 0x00, 0x19, 0x00, 0x00, 0x32, 0x01, 0x00, // G1
    0x06, 0x0c, 0x0f, 0x12, 0x16, 0x17, 0x00, 0x00, // G2
];

/// Result of an explicit simulated EEPROM flush.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlushReport {
    /// Bank04 blocks committed in this flush, ascending.
    pub blocks: Vec<u8>,
    /// Whether the globals blob was committed.
    pub globals: bool,
}

#[derive(Debug)]
struct DeviceInner {
    bank04_live: Vec<u8>,
    bank04_eeprom: Vec<u8>,
    bank03: Vec<u8>,
    globals_ram: [u8; GLOBALS_SIZE],
    globals_eeprom: [u8; GLOBALS_SIZE],
    dirty_mask: u16,
    globals_dirty: bool,
    faults: VecDeque<Fault>,
    log: Vec<LogEntry>,
    seq: u64,
}

impl DeviceInner {
    fn new(bank04: Vec<u8>, bank03: Vec<u8>, globals: [u8; GLOBALS_SIZE]) -> Self {
        Self {
            bank04_eeprom: bank04.clone(),
            bank04_live: bank04,
            bank03,
            globals_ram: globals,
            globals_eeprom: globals,
            dirty_mask: 0,
            globals_dirty: false,
            faults: VecDeque::new(),
            log: Vec::new(),
            seq: 0,
        }
    }

    fn log(
        &mut self,
        direction: LogDirection,
        bytes: &[u8],
        note: impl Into<String>,
        frame: Option<&Frame>,
    ) {
        self.seq += 1;
        self.log
            .push(LogEntry::new(self.seq, direction, bytes, note, frame));
    }

    fn log_frame(&mut self, direction: LogDirection, frame: &Frame) {
        match frame.encode() {
            Ok(bytes) => self.log(direction, &bytes, "", Some(frame)),
            Err(error) => {
                let note = format!("encode failed: {error}");
                self.log(LogDirection::Error, &[], note, None);
            }
        }
    }
}

/// Cloneable handle to pure in-memory simulated ZAC-009 device state.
#[derive(Debug, Clone)]
pub struct SimulatorDevice {
    inner: Arc<Mutex<DeviceInner>>,
}

impl Default for SimulatorDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatorDevice {
    /// Empty/default device matching Python `MockDsp()` defaults: zero Bank04
    /// and Bank03, `DEFAULT_GLOBALS`, version `MLPH-EV1.03`.
    #[must_use]
    pub fn new() -> Self {
        Self::from_validated_parts(
            vec![0_u8; BANK04_TOTAL_SIZE],
            vec![0_u8; BANK03_TOTAL_SIZE],
            DEFAULT_GLOBALS,
        )
    }

    /// Construct from explicit Bank04, Bank03 and globals bytes.
    ///
    /// Validation matches the Python reference: Bank04 must be 2960 bytes,
    /// Bank03 1440 bytes and globals 24 bytes. Live and committed EEPROM
    /// copies start equal with no dirty state.
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError::InvalidLength`] for a wrong buffer size.
    pub fn from_parts(
        bank04: &[u8],
        bank03: &[u8],
        globals_raw: &[u8],
    ) -> Result<Self, SimulatorError> {
        if bank04.len() != BANK04_TOTAL_SIZE {
            return Err(SimulatorError::InvalidLength {
                context: "bank04",
                expected: BANK04_TOTAL_SIZE,
                actual: bank04.len(),
            });
        }
        if bank03.len() != BANK03_TOTAL_SIZE {
            return Err(SimulatorError::InvalidLength {
                context: "bank03",
                expected: BANK03_TOTAL_SIZE,
                actual: bank03.len(),
            });
        }
        if globals_raw.len() != GLOBALS_SIZE {
            return Err(SimulatorError::InvalidLength {
                context: "globals_raw",
                expected: GLOBALS_SIZE,
                actual: globals_raw.len(),
            });
        }
        let mut globals = [0_u8; GLOBALS_SIZE];
        globals.copy_from_slice(globals_raw);
        Ok(Self::from_validated_parts(
            bank04.to_vec(),
            bank03.to_vec(),
            globals,
        ))
    }

    pub(crate) fn from_validated_parts(
        bank04: Vec<u8>,
        bank03: Vec<u8>,
        globals: [u8; GLOBALS_SIZE],
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(DeviceInner::new(bank04, bank03, globals))),
        }
    }

    fn lock(&self) -> MutexGuard<'_, DeviceInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Exact modeled firmware version string (`MLPH-EV1.03`).
    #[must_use]
    pub const fn version(&self) -> &'static str {
        APP_VERSION_STR
    }

    /// Exact modeled firmware version bytes.
    #[must_use]
    pub const fn version_bytes(&self) -> [u8; 11] {
        APP_VERSION_BYTES
    }

    /// Read live globals G0+G1+G2 as 24 bytes.
    #[must_use]
    pub fn read_globals_raw(&self) -> [u8; GLOBALS_SIZE] {
        self.lock().globals_ram
    }

    /// Read one live global block (8 bytes).
    #[must_use]
    pub fn read_global(&self, index: GlobalIndex) -> [u8; GLOBAL_SIZE] {
        let slot = global_slot(index);
        let inner = self.lock();
        let mut out = [0_u8; GLOBAL_SIZE];
        let start = slot * GLOBAL_SIZE;
        out.copy_from_slice(&inner.globals_ram[start..start + GLOBAL_SIZE]);
        out
    }

    /// Read all live Bank04 bytes (`2960`).
    #[must_use]
    pub fn read_bank4(&self) -> Vec<u8> {
        self.lock().bank04_live.clone()
    }

    /// Read one live Bank04 block (`296` bytes; block `0..=9`).
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError::OutOfRange`] outside `0..=9`.
    pub fn read_bank4_block(&self, block: u8) -> Result<Vec<u8>, SimulatorError> {
        if usize::from(block) >= BANK04_BLOCKS {
            return Err(SimulatorError::OutOfRange {
                field: "Bank04 block",
                value: block.to_string(),
                min: "0".to_owned(),
                max: "9".to_owned(),
            });
        }
        let inner = self.lock();
        let start = usize::from(block) * BANK04_BLOCK_SIZE;
        Ok(inner.bank04_live[start..start + BANK04_BLOCK_SIZE].to_vec())
    }

    /// Read all diagnostic Bank03 bytes (`1440`).
    #[must_use]
    pub fn read_bank3(&self) -> Vec<u8> {
        self.lock().bank03.clone()
    }

    /// Read one diagnostic Bank03 block (`288` bytes; block `0..=4`).
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError::OutOfRange`] outside `0..=4`.
    pub fn read_bank3_block(&self, block: u8) -> Result<Vec<u8>, SimulatorError> {
        if usize::from(block) >= BANK03_BLOCKS {
            return Err(SimulatorError::OutOfRange {
                field: "Bank03 block",
                value: block.to_string(),
                min: "0".to_owned(),
                max: "4".to_owned(),
            });
        }
        let inner = self.lock();
        let start = usize::from(block) * BANK03_BLOCK_SIZE;
        Ok(inner.bank03[start..start + BANK03_BLOCK_SIZE].to_vec())
    }

    /// Committed EEPROM Bank04 bytes (never changes until [`Self::flush_eeprom`]).
    #[must_use]
    pub fn eeprom_bank4(&self) -> Vec<u8> {
        self.lock().bank04_eeprom.clone()
    }

    /// Committed EEPROM globals bytes.
    #[must_use]
    pub fn eeprom_globals_raw(&self) -> [u8; GLOBALS_SIZE] {
        self.lock().globals_eeprom
    }

    /// Bank04 dirty bitmask (bit `n` = block `n` modified since last flush).
    #[must_use]
    pub fn dirty_mask(&self) -> u16 {
        self.lock().dirty_mask
    }

    /// Whether globals changed since last flush.
    #[must_use]
    pub fn globals_dirty(&self) -> bool {
        self.lock().globals_dirty
    }

    /// Whether any live change is pending an explicit simulated flush.
    #[must_use]
    pub fn pending_flush(&self) -> bool {
        let inner = self.lock();
        inner.dirty_mask != 0 || inner.globals_dirty
    }

    /// Commit pending live RAM changes to the simulated committed EEPROM copy.
    ///
    /// This is the only path that mutates committed state; writes never flush
    /// automatically. No real EEPROM or filesystem persistence is involved.
    pub fn flush_eeprom(&mut self) -> FlushReport {
        let mut inner = self.lock();
        let mut report = FlushReport::default();
        for block in 0_u8..10 {
            let mask = 1_u16 << block;
            if inner.dirty_mask & mask != 0 {
                let start = usize::from(block) * BANK04_BLOCK_SIZE;
                let end = start + BANK04_BLOCK_SIZE;
                let mut buffer = [0_u8; BANK04_BLOCK_SIZE];
                buffer.copy_from_slice(&inner.bank04_live[start..end]);
                inner.bank04_eeprom[start..end].copy_from_slice(&buffer);
                report.blocks.push(block);
            }
        }
        if inner.globals_dirty {
            inner.globals_eeprom = inner.globals_ram;
            report.globals = true;
        }
        inner.dirty_mask = 0;
        inner.globals_dirty = false;
        report
    }

    /// Simulate a power cycle: reload live RAM from committed EEPROM and drop
    /// any unflushed pending changes. No I/O occurs.
    pub fn reload_from_eeprom(&mut self) {
        let inner = &mut *self.lock();
        inner.bank04_live.clone_from(&inner.bank04_eeprom);
        inner.globals_ram = inner.globals_eeprom;
        inner.dirty_mask = 0;
        inner.globals_dirty = false;
    }

    /// Queue one fault with the given parameters.
    pub fn inject_fault(&mut self, kind: FaultKind, params: FaultParams) {
        self.inject_faults(kind, 1, params);
    }

    /// Queue `count` copies of one fault.
    pub fn inject_faults(&mut self, kind: FaultKind, count: usize, params: FaultParams) {
        let mut inner = self.lock();
        for _ in 0..count {
            inner.faults.push_back(Fault { kind, params });
        }
    }

    /// Number of queued (unconsumed) faults.
    #[must_use]
    pub fn fault_queue_len(&self) -> usize {
        self.lock().faults.len()
    }

    /// Snapshot of queued faults for diagnostics/tests.
    #[must_use]
    pub fn fault_queue(&self) -> Vec<Fault> {
        self.lock().faults.iter().copied().collect()
    }

    /// Port of Python `_pop_fault_for`: consume a fault only when it applies
    /// to this request frame according to target/after_write/corrupt_read/skip.
    pub(crate) fn pop_fault_for(&mut self, frame: &Frame, writes_seen: u64) -> Option<Fault> {
        let mut inner = self.lock();
        let front = inner.faults.front_mut()?;
        if let Some(target) = front.params.target {
            let matches = match target {
                FaultTarget::Write => frame.kind == WRITE_KIND,
                FaultTarget::Read => frame.kind == QUERY_KIND,
            };
            if !matches {
                return None;
            }
        }
        if front.params.after_write && writes_seen == 0 {
            return None;
        }
        if front.kind == FaultKind::CorruptRead && frame.kind != QUERY_KIND {
            return None;
        }
        if front.params.skip > 0 {
            front.params.skip -= 1;
            return None;
        }
        inner.faults.pop_front()
    }

    /// Deterministic copy of the protocol log.
    #[must_use]
    pub fn log(&self) -> Vec<LogEntry> {
        self.lock().log.clone()
    }

    /// Number of protocol log entries.
    #[must_use]
    pub fn log_len(&self) -> usize {
        self.lock().log.len()
    }

    /// Deterministic JSONL rendering of the protocol log (no timestamp field).
    #[must_use]
    pub fn log_jsonl(&self) -> String {
        LogEntry::to_jsonl(&self.log())
    }

    /// Explicitly export the deterministic JSONL protocol log to `path`.
    ///
    /// This never happens automatically and never touches device nodes.
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError::Io`] if writing fails.
    pub fn export_log_jsonl(&self, path: &Path) -> Result<(), SimulatorError> {
        let entries = self.log();
        write_jsonl(&entries, path)
    }

    /// Dispatch one decoded frame through the state machine without logging.
    ///
    /// Invalid/unsupported target frames produce a `0x52` error reply exactly
    /// like the Python reference. Never panics and never performs I/O.
    pub fn dispatch_frame(&mut self, frame: &Frame) -> Vec<Frame> {
        let mut inner = self.lock();
        dispatch_locked(&mut inner, frame)
    }

    /// Handle one decoded frame with Python `MockDsp.handle_frame` logging
    /// (`request` then `reply` entries).
    pub fn handle_frame(&mut self, frame: &Frame) -> Vec<Frame> {
        let mut inner = self.lock();
        inner.log_frame(LogDirection::Request, frame);
        let replies = dispatch_locked(&mut inner, frame);
        for reply in &replies {
            inner.log_frame(LogDirection::Reply, reply);
        }
        replies
    }

    pub(crate) fn log_wire_tx(&mut self, report: &[u8]) {
        self.lock().log(LogDirection::WireTx, report, "", None);
    }

    pub(crate) fn log_wire_rx(&mut self, report: &[u8]) {
        self.lock().log(LogDirection::WireRx, report, "", None);
    }

    pub(crate) fn log_request(&mut self, frame: &Frame) {
        self.lock().log_frame(LogDirection::Request, frame);
    }

    pub(crate) fn log_reply(&mut self, frame: &Frame) {
        self.lock().log_frame(LogDirection::Reply, frame);
    }

    pub(crate) fn log_fault(&mut self, report: &[u8], note: &str) {
        self.lock().log(LogDirection::Fault, report, note, None);
    }

    pub(crate) fn log_error(&mut self, report: &[u8], note: &str) {
        self.lock().log(LogDirection::Error, report, note, None);
    }
}

pub(crate) fn error_frame(request: &Frame) -> Frame {
    Frame {
        kind: ERROR_KIND,
        address: request.address,
        slot: request.slot,
        group: request.group,
        index: request.index,
        selector: request.selector,
        echo: [0, 0],
        payload: Vec::new(),
    }
}

pub(crate) fn ack_frame(request: &Frame) -> Frame {
    Frame {
        kind: ACK_KIND,
        address: request.address,
        slot: request.slot,
        group: request.group,
        index: request.index,
        selector: request.selector,
        echo: request.echo,
        payload: Vec::new(),
    }
}

fn dispatch_locked(inner: &mut DeviceInner, frame: &Frame) -> Vec<Frame> {
    match frame.kind {
        QUERY_KIND => dispatch_read(inner, frame),
        WRITE_KIND => dispatch_write(inner, frame),
        _ => vec![error_frame(frame)],
    }
}

fn dispatch_read(inner: &DeviceInner, frame: &Frame) -> Vec<Frame> {
    if frame.slot != ALLOWED_SLOT {
        return vec![error_frame(frame)];
    }
    if frame.group == GLOBALS_GROUP && frame.selector == 0 {
        if frame.index == VERSION_INDEX {
            return vec![Frame {
                kind: READ_KIND,
                address: frame.address,
                slot: ALLOWED_SLOT,
                group: GLOBALS_GROUP,
                index: frame.index,
                selector: 0,
                echo: frame.echo,
                payload: APP_VERSION_BYTES.to_vec(),
            }];
        }
        if let Some(slot) = global_slot_for_wire(frame.index) {
            let start = slot * GLOBAL_SIZE;
            return vec![Frame {
                kind: READ_KIND,
                address: frame.address,
                slot: ALLOWED_SLOT,
                group: GLOBALS_GROUP,
                index: frame.index,
                selector: 0,
                echo: frame.echo,
                payload: inner.globals_ram[start..start + GLOBAL_SIZE].to_vec(),
            }];
        }
        return vec![error_frame(frame)];
    }
    if frame.selector != BLOCK_READ_SELECTOR {
        return vec![error_frame(frame)];
    }
    if frame.group == BANK4_GROUP && usize::from(frame.index) < BANK04_BLOCKS {
        let start = usize::from(frame.index) * BANK04_BLOCK_SIZE;
        return vec![Frame {
            kind: READ_KIND,
            address: frame.address,
            slot: ALLOWED_SLOT,
            group: BANK4_GROUP,
            index: frame.index,
            selector: BLOCK_READ_SELECTOR,
            echo: frame.echo,
            payload: inner.bank04_live[start..start + BANK04_BLOCK_SIZE].to_vec(),
        }];
    }
    if frame.group == BANK3_GROUP && usize::from(frame.index) < BANK03_BLOCKS {
        let start = usize::from(frame.index) * BANK03_BLOCK_SIZE;
        return vec![Frame {
            kind: READ_KIND,
            address: frame.address,
            slot: ALLOWED_SLOT,
            group: BANK3_GROUP,
            index: frame.index,
            selector: BLOCK_READ_SELECTOR,
            echo: frame.echo,
            payload: inner.bank03[start..start + BANK03_BLOCK_SIZE].to_vec(),
        }];
    }
    vec![error_frame(frame)]
}

fn dispatch_write(inner: &mut DeviceInner, frame: &Frame) -> Vec<Frame> {
    if frame.slot != ALLOWED_SLOT {
        return vec![error_frame(frame)];
    }
    if frame.group == BANK4_GROUP {
        let block = usize::from(frame.index);
        let record = usize::from(frame.selector);
        if block >= BANK04_BLOCKS
            || record >= RECORDS_PER_BLOCK
            || frame.payload.len() != RECORD_SIZE
        {
            return vec![error_frame(frame)];
        }
        let start = block * BANK04_BLOCK_SIZE + record * RECORD_SIZE;
        inner.bank04_live[start..start + RECORD_SIZE].copy_from_slice(&frame.payload);
        inner.dirty_mask |= 1_u16 << frame.index;
        return vec![ack_frame(frame)];
    }
    if frame.group == GLOBALS_GROUP && frame.selector == 0 {
        let Some(slot) = global_slot_for_wire(frame.index) else {
            return vec![error_frame(frame)];
        };
        if frame.payload.len() != GLOBAL_SIZE {
            return vec![error_frame(frame)];
        }
        let mut payload = [0_u8; GLOBAL_SIZE];
        payload.copy_from_slice(&frame.payload);
        // Modeled serialization behavior from static analysis: writing G1
        // with gate byte 6 == 0 forces byte 0 to 0. This is not a DSP
        // behavior proof and no other global semantics are invented.
        if frame.index == 5 && payload[6] == 0 {
            payload[0] = 0;
        }
        let start = slot * GLOBAL_SIZE;
        inner.globals_ram[start..start + GLOBAL_SIZE].copy_from_slice(&payload);
        inner.globals_dirty = true;
        return vec![ack_frame(frame)];
    }
    vec![error_frame(frame)]
}

const fn global_slot(index: GlobalIndex) -> usize {
    match index {
        GlobalIndex::G0 => 0,
        GlobalIndex::G1 => 1,
        GlobalIndex::G2 => 2,
    }
}

fn global_slot_for_wire(index: u8) -> Option<usize> {
    match index {
        2 => Some(0),
        5 => Some(1),
        6 => Some(2),
        _ => None,
    }
}

/// Lowercase hex helper exposed for diagnostics parity.
#[must_use]
pub fn frame_hex(frame: &Frame) -> String {
    frame
        .encode()
        .map_or_else(|_| String::new(), |bytes| hex_lower(&bytes))
}
