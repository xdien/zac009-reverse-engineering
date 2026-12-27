//! Pure in-memory [`Transport`] implementation backed by [`SimulatorDevice`].
//!
//! One transport message is one 64-byte report, matching the message boundary
//! expected by `zac009-core` `Session`. No OS, HID, USB, UART or network I/O
//! is performed. Identity is `0483:5750`, firmware `MLPH-EV1.03` and serial
//! marked `ZAC009-SIMULATOR` (distinct from a physical device marker).
//!
//! Fault mapping from Python `mock_dsp.MockTransport` is frame/message level:
//! replies are encoded to report bytes, then corrupted/dropped as requested.
//! This does not claim to exercise real USB HID report-ID details.

use std::collections::VecDeque;
use std::time::Duration;

use zac009_protocol::{Frame, HID_OVERHEAD, HID_REPORT_SIZE, READ_KIND, WRITE_KIND};
use zac009_transport::{ConnectionState, DeviceIdentity, Transport, TransportError};

use crate::device::{APP_VERSION_STR, SimulatorDevice, error_frame};
use crate::fault::{Fault, FaultKind};

/// Simulator USB vendor ID (same verified control-path ID).
pub const SIMULATOR_VENDOR_ID: u16 = 0x0483;
/// Simulator USB product ID (same verified control-path ID).
pub const SIMULATOR_PRODUCT_ID: u16 = 0x5750;
/// Default simulated firmware version.
pub const SIMULATOR_FIRMWARE: &str = APP_VERSION_STR;
/// Distinct simulator serial marker (never a real device identifier).
pub const SIMULATOR_SERIAL: &str = "ZAC009-SIMULATOR";
/// Explicit discriminator: this transport is always a simulator.
pub const IS_SIMULATOR: bool = true;

/// Configuration for [`SimulatorTransport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulatorTransportConfig {
    /// Serial string exposed in [`DeviceIdentity`].
    pub serial: String,
    /// Initial connection/capability state (default [`ConnectionState::Ready`]).
    pub initial_state: ConnectionState,
}

impl Default for SimulatorTransportConfig {
    fn default() -> Self {
        Self {
            serial: SIMULATOR_SERIAL.to_owned(),
            initial_state: ConnectionState::Ready,
        }
    }
}

impl SimulatorTransportConfig {
    /// Default simulator transport configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Override the simulated serial marker.
    #[must_use]
    pub fn with_serial(mut self, serial: impl Into<String>) -> Self {
        self.serial = serial.into();
        self
    }

    /// Override the initial connection state (defaults to `Ready`).
    #[must_use]
    pub const fn with_initial_state(mut self, initial_state: ConnectionState) -> Self {
        self.initial_state = initial_state;
        self
    }
}

/// In-memory transport over a [`SimulatorDevice`].
#[derive(Debug)]
pub struct SimulatorTransport {
    device: SimulatorDevice,
    identity: DeviceIdentity,
    state: ConnectionState,
    closed: bool,
    queued_replies: VecDeque<Vec<u8>>,
    sent_reports: Vec<[u8; HID_REPORT_SIZE]>,
    writes_seen: u64,
    pending_fault: Option<Fault>,
}

impl SimulatorTransport {
    /// Create a simulator transport with standard identity/state.
    #[must_use]
    pub fn new(device: SimulatorDevice) -> Self {
        Self::with_config(device, SimulatorTransportConfig::default())
    }

    /// Create a simulator transport with explicit configuration.
    #[must_use]
    pub fn with_config(device: SimulatorDevice, config: SimulatorTransportConfig) -> Self {
        Self {
            device,
            identity: DeviceIdentity {
                vendor_id: Some(SIMULATOR_VENDOR_ID),
                product_id: Some(SIMULATOR_PRODUCT_ID),
                serial: Some(config.serial),
                firmware: Some(SIMULATOR_FIRMWARE.to_owned()),
            },
            state: config.initial_state,
            closed: false,
            queued_replies: VecDeque::new(),
            sent_reports: Vec::new(),
            writes_seen: 0,
            pending_fault: None,
        }
    }

    /// Explicit simulator discriminator (always `true`).
    #[must_use]
    pub const fn is_simulator(&self) -> bool {
        IS_SIMULATOR
    }

    /// Shared simulated device handle (same state/log as the one owned here).
    #[must_use]
    pub const fn device(&self) -> &SimulatorDevice {
        &self.device
    }

    /// Exact reports accepted by [`Transport::send`] so far.
    #[must_use]
    pub fn sent_reports(&self) -> &[[u8; HID_REPORT_SIZE]] {
        &self.sent_reports
    }

    /// Fault consumed by the most recent send, if any.
    #[must_use]
    pub const fn pending_fault(&self) -> Option<Fault> {
        self.pending_fault
    }

    /// Number of reply reports currently queued.
    #[must_use]
    pub fn queued_reply_count(&self) -> usize {
        self.queued_replies.len()
    }

    /// Whether [`Transport::close`] has been called.
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    /// Port of Python `MockTransport.reset_session`: clear queued replies and
    /// pending-fault inspection state without changing device/EEPROM state.
    pub fn reset_session(&mut self) {
        self.queued_replies.clear();
        self.pending_fault = None;
    }

    fn queue_replies(&mut self, replies: Vec<Frame>, fault: Option<Fault>) {
        let mut reports: Vec<[u8; HID_REPORT_SIZE]> = Vec::new();
        for mut reply in replies {
            if let Some(fault) = fault {
                if fault.kind == FaultKind::CorruptRead && reply.kind == READ_KIND {
                    let offset = fault.params.offset.unwrap_or(0);
                    let mask = fault.params.xor.unwrap_or(0xFF);
                    if offset < reply.payload.len() {
                        reply.payload[offset] ^= mask;
                    }
                }
            }
            match reply.encode_reports() {
                Ok(encoded) => reports.extend(encoded),
                Err(error) => {
                    let note = format!("encode failed: {error}");
                    self.device.log_error(&[], &note);
                }
            }
        }
        if let Some(fault) = fault {
            match fault.kind {
                FaultKind::BadChecksum => {
                    if let Some(first) = reports.first_mut() {
                        flip_checksum(first);
                    }
                }
                FaultKind::BadEcho => {
                    if let Some(first) = reports.first_mut() {
                        first[8] ^= 0x01;
                    }
                }
                FaultKind::MalformedLength => {
                    if let Some(first) = reports.first_mut() {
                        first[12] = 0xFF;
                        first[13] = 0x00;
                    }
                }
                FaultKind::DropReport => {
                    reports.pop();
                }
                FaultKind::Nack
                | FaultKind::Timeout
                | FaultKind::Disconnect
                | FaultKind::CorruptRead => {}
            }
        }
        for report in reports {
            self.queued_replies.push_back(report.to_vec());
            self.device.log_wire_rx(&report);
        }
    }
}

fn flip_checksum(report: &mut [u8; HID_REPORT_SIZE]) {
    let payload_len = usize::from(u16::from_le_bytes([report[12], report[13]]));
    let total = (HID_OVERHEAD + payload_len).min(report.len());
    if total >= HID_OVERHEAD {
        report[total - 2] ^= 0x01;
    }
}

impl Transport for SimulatorTransport {
    fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    fn state(&self) -> ConnectionState {
        self.state
    }

    fn send(&mut self, message: &[u8], _timeout: Duration) -> Result<(), TransportError> {
        if self.closed || self.state == ConnectionState::Disconnected {
            return Err(TransportError::Disconnected);
        }
        if message.len() != HID_REPORT_SIZE {
            return Err(TransportError::Protocol(format!(
                "simulator transport expects one {HID_REPORT_SIZE}-byte report, got {} bytes",
                message.len()
            )));
        }
        let mut report = [0_u8; HID_REPORT_SIZE];
        report.copy_from_slice(message);
        self.sent_reports.push(report);
        self.device.log_wire_tx(&report);

        let payload_len = usize::from(u16::from_le_bytes([report[12], report[13]]));
        let frame_end = (HID_OVERHEAD + payload_len).min(HID_REPORT_SIZE);
        let frame = match Frame::decode(&report[..frame_end]) {
            Ok(frame) => frame,
            Err(error) => {
                let note = format!("decode failed: {error}");
                self.device.log_error(&report, &note);
                return Err(TransportError::Protocol(error.to_string()));
            }
        };

        let fault = self.device.pop_fault_for(&frame, self.writes_seen);
        self.pending_fault = fault;
        if let Some(fault) = fault {
            if fault.kind == FaultKind::Disconnect {
                self.device.log_fault(&report, "disconnect");
                self.state = ConnectionState::Disconnected;
                return Err(TransportError::Disconnected);
            }
        }

        self.device.log_request(&frame);
        if let Some(fault) = fault {
            if fault.kind == FaultKind::Timeout {
                self.device.log_fault(&report, "timeout (no reply)");
                if frame.kind == WRITE_KIND {
                    self.writes_seen += 1;
                }
                return Ok(());
            }
        }

        let replies = if let Some(fault) = fault {
            if fault.kind == FaultKind::Nack {
                self.device.log_fault(&report, "nack");
                vec![error_frame(&frame)]
            } else {
                let replies = self.device.dispatch_frame(&frame);
                for reply in &replies {
                    self.device.log_reply(reply);
                }
                replies
            }
        } else {
            let replies = self.device.dispatch_frame(&frame);
            for reply in &replies {
                self.device.log_reply(reply);
            }
            replies
        };
        if frame.kind == WRITE_KIND {
            self.writes_seen += 1;
        }
        self.queue_replies(replies, fault);
        Ok(())
    }

    fn receive(&mut self, _timeout: Duration) -> Result<Vec<u8>, TransportError> {
        if self.closed || self.state == ConnectionState::Disconnected {
            return Err(TransportError::Disconnected);
        }
        // Replies are either already queued in memory or immediately absent;
        // this returns without sleeping, retrying or exceeding the deadline.
        self.queued_replies
            .pop_front()
            .ok_or(TransportError::Timeout)
    }

    fn close(&mut self) -> Result<(), TransportError> {
        self.closed = true;
        self.state = ConnectionState::Disconnected;
        self.queued_replies.clear();
        Ok(())
    }
}
