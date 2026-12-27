//! Test-only in-memory mock HID backend. Never touches OS/HID/USB APIs.

#![allow(
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions
)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use zac009_transport::ConnectionState;
use zac009_usb::{ExpectedUsbConfig, HidBackend, HidDeviceInfo, HidError, HidIo};

/// Opaque mock path label (not a filesystem path).
pub const MOCK_PATH: &str = "mock-hid://zac009/0";

/// Shared call log and scripted outcomes for the mock backend and I/O handle.
#[derive(Debug)]
pub struct MockShared {
    pub devices: Vec<HidDeviceInfo>,
    pub enumerate_error: Option<HidError>,
    pub enumerate_calls: usize,
    pub open_calls: usize,
    pub last_opened_info: Option<HidDeviceInfo>,
    pub last_opened_config: Option<ExpectedUsbConfig>,
    pub open_error: Option<HidError>,
    pub io_info_override: Option<HidDeviceInfo>,
    pub io_state: ConnectionState,
    pub write_results: VecDeque<Result<(), HidError>>,
    pub read_results: VecDeque<Result<Vec<u8>, HidError>>,
    pub writes: Vec<Vec<u8>>,
    pub write_timeouts: Vec<Duration>,
    pub read_calls: usize,
    pub read_timeouts: Vec<Duration>,
    pub close_calls: usize,
    pub close_error: Option<HidError>,
    pub state_after_close: Option<ConnectionState>,
}

impl MockShared {
    pub fn new(devices: Vec<HidDeviceInfo>) -> Self {
        Self {
            devices,
            enumerate_error: None,
            enumerate_calls: 0,
            open_calls: 0,
            last_opened_info: None,
            last_opened_config: None,
            open_error: None,
            io_info_override: None,
            io_state: ConnectionState::Ready,
            write_results: VecDeque::new(),
            read_results: VecDeque::new(),
            writes: Vec::new(),
            write_timeouts: Vec::new(),
            read_calls: 0,
            read_timeouts: Vec::new(),
            close_calls: 0,
            close_error: None,
            state_after_close: None,
        }
    }
}

/// Mock backend sharing a [`MockShared`] call log with its returned handles.
#[derive(Debug)]
pub struct MockBackend {
    shared: Rc<RefCell<MockShared>>,
}

impl MockBackend {
    pub fn new(devices: Vec<HidDeviceInfo>) -> (Self, Rc<RefCell<MockShared>>) {
        let shared = Rc::new(RefCell::new(MockShared::new(devices)));
        (
            Self {
                shared: Rc::clone(&shared),
            },
            shared,
        )
    }
}

impl HidBackend for MockBackend {
    type Io = MockIo;

    fn enumerate(&mut self) -> Result<Vec<HidDeviceInfo>, HidError> {
        let mut shared = self.shared.borrow_mut();
        shared.enumerate_calls += 1;
        if let Some(error) = shared.enumerate_error.take() {
            return Err(error);
        }
        Ok(shared.devices.clone())
    }

    fn open(
        &mut self,
        info: &HidDeviceInfo,
        config: &ExpectedUsbConfig,
    ) -> Result<Self::Io, HidError> {
        let mut shared = self.shared.borrow_mut();
        shared.open_calls += 1;
        shared.last_opened_info = Some(info.clone());
        shared.last_opened_config = Some(config.clone());
        if let Some(error) = shared.open_error.take() {
            return Err(error);
        }
        let io_info = shared
            .io_info_override
            .clone()
            .unwrap_or_else(|| info.clone());
        drop(shared);
        Ok(MockIo {
            shared: Rc::clone(&self.shared),
            info: io_info,
        })
    }
}

/// Mock I/O handle recording writes/reads/close and replaying scripted results.
#[derive(Debug)]
pub struct MockIo {
    shared: Rc<RefCell<MockShared>>,
    info: HidDeviceInfo,
}

impl HidIo for MockIo {
    fn info(&self) -> &HidDeviceInfo {
        &self.info
    }

    fn state(&self) -> ConnectionState {
        self.shared.borrow().io_state
    }

    fn write_report(&mut self, report: &[u8], timeout: Duration) -> Result<(), HidError> {
        let mut shared = self.shared.borrow_mut();
        shared.writes.push(report.to_vec());
        shared.write_timeouts.push(timeout);
        shared.write_results.pop_front().unwrap_or(Ok(()))
    }

    fn read_report(&mut self, timeout: Duration) -> Result<Vec<u8>, HidError> {
        let mut shared = self.shared.borrow_mut();
        shared.read_calls += 1;
        shared.read_timeouts.push(timeout);
        shared
            .read_results
            .pop_front()
            .unwrap_or(Err(HidError::Timeout))
    }

    fn close(&mut self) -> Result<(), HidError> {
        let mut shared = self.shared.borrow_mut();
        shared.close_calls += 1;
        if let Some(state) = shared.state_after_close {
            shared.io_state = state;
        }
        shared.close_error.take().map_or(Ok(()), Err)
    }
}

/// Standard matching ZAC-009 mock device metadata.
pub fn valid_device() -> HidDeviceInfo {
    HidDeviceInfo::new(0x0483, 0x5750, 0, MOCK_PATH, 64)
        .with_serial("MOCK-SERIAL-0001")
        .with_usage_page(0x008C)
}

/// Deterministic 64-byte report payload.
pub fn report(seed: u8) -> Vec<u8> {
    (0..64_u8).map(|index| seed.wrapping_add(index)).collect()
}
