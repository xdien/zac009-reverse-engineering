//! Injectable HID backend boundary and the offline no-native-backend stub.
//!
//! A platform backend (the Linux `hidraw` backend in
//! [`crate::linux_hidraw`], or a future reviewed `hidapi` wrapper elsewhere)
//! implements [`HidBackend`] and [`HidIo`]. Tests inject an in-memory mock.
//! [`NoNativeBackend`] remains the fail-closed offline placeholder: it returns
//! a structured [`HidError::Unsupported`] without touching any OS device,
//! path, sysfs entry or module loader.

use std::time::Duration;

use zac009_transport::ConnectionState;

use crate::config::{ExpectedUsbConfig, HidDeviceInfo};
use crate::error::HidError;

/// Actionable note attached to every [`NoNativeBackend`] `Unsupported` error.
///
/// Note: a Linux-native `hidraw` backend now exists in this crate
/// ([`crate::linux_hidraw::LinuxHidrawBackend`]); this stub stays the
/// fail-closed offline default for non-Linux targets and tests. Real-device
/// use still requires explicit owner approval (hardware gate H1).
pub const NATIVE_BACKEND_NOTE: &str = "the offline placeholder backend was selected (no native backend on this target; the hidapi candidate remains a placeholder); on Linux use the native hidraw backend, and real-device access requires explicit owner approval (hardware gate H1) plus OS permission setup; see docs/architecture/phase-2-usb-adapter.md and docs/architecture/q0-01-baseline-architecture.md";

/// Transport-side HID I/O handle for exactly one opened device.
///
/// The adapter owns one handle and calls these methods with `&mut self`,
/// serializing all report I/O. A backend must:
///
/// * translate the configured [`crate::ReportIdMode`] to/from the OS wire
///   format, including any backend-specific leading report-ID/zero byte
///   convention (hidapi conventions are **unverified** until H1);
/// * emit one report payload per call and never retry internally;
/// * report timeouts, disconnects and closed handles with the structured
///   [`HidError`] variants rather than blocking indefinitely;
/// * never write, reset, save, select a mode or probe on open.
pub trait HidIo {
    /// Metadata for the opened device (must match the opened control path).
    fn info(&self) -> &HidDeviceInfo;

    /// Current connection state of the underlying handle.
    fn state(&self) -> ConnectionState;

    /// Write exactly one report payload within `timeout`.
    ///
    /// The report slice passed by [`crate::HidTransport`] is exactly
    /// `config.report_size` bytes (64). Backends must not retry.
    fn write_report(&mut self, report: &[u8], timeout: Duration) -> Result<(), HidError>;

    /// Read one report payload within `timeout`.
    ///
    /// A successful return must contain exactly `config.report_size` bytes
    /// (64). Backends must not retry or resynchronize.
    fn read_report(&mut self, timeout: Duration) -> Result<Vec<u8>, HidError>;

    /// Release the handle. Must be idempotent-safe at the backend boundary.
    fn close(&mut self) -> Result<(), HidError>;
}

/// Device enumeration and explicit open for one HID backend implementation.
///
/// Neither method is called during configuration, transport construction or
/// [`crate::HidTransport::open`] validation. Enumeration never opens a device
/// and open never writes, resets, saves, selects a mode or probes.
pub trait HidBackend {
    /// Handle type returned by [`Self::open`].
    type Io: HidIo;

    /// Enumerate visible USB HID devices. May return devices for other
    /// VID/PID values; filtering is the adapter's responsibility.
    fn enumerate(&mut self) -> Result<Vec<HidDeviceInfo>, HidError>;

    /// Explicitly open the selected device with the expected configuration.
    ///
    /// `config` carries the report-size and report-ID convention the backend
    /// must honor. Opening must not perform any application-level write or
    /// probe beyond what the OS handle setup requires.
    fn open(
        &mut self,
        info: &HidDeviceInfo,
        config: &ExpectedUsbConfig,
    ) -> Result<Self::Io, HidError>;
}

/// Backend handle that can never be obtained: the offline placeholder backend
/// returns [`HidError::Unsupported`] from `open`, so no value is constructed.
#[derive(Debug)]
pub enum UnsupportedHidIo {}

impl HidIo for UnsupportedHidIo {
    fn info(&self) -> &HidDeviceInfo {
        match *self {}
    }

    fn state(&self) -> ConnectionState {
        match *self {}
    }

    fn write_report(&mut self, _report: &[u8], _timeout: Duration) -> Result<(), HidError> {
        match *self {}
    }

    fn read_report(&mut self, _timeout: Duration) -> Result<Vec<u8>, HidError> {
        match *self {}
    }

    fn close(&mut self) -> Result<(), HidError> {
        match *self {}
    }
}

/// Offline placeholder backend: every operation fails with a structured
/// [`HidError::Unsupported`] and nothing touches the OS.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoNativeBackend;

/// Alias kept for callers that prefer the explicit "unsupported" name.
pub type UnsupportedBackend = NoNativeBackend;

impl NoNativeBackend {
    /// Create the offline placeholder backend.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Actionable explanation returned in every `Unsupported` error.
    #[must_use]
    pub const fn note() -> &'static str {
        NATIVE_BACKEND_NOTE
    }
}

fn unsupported_error() -> HidError {
    HidError::Unsupported(NATIVE_BACKEND_NOTE.to_owned())
}

impl HidBackend for NoNativeBackend {
    type Io = UnsupportedHidIo;

    fn enumerate(&mut self) -> Result<Vec<HidDeviceInfo>, HidError> {
        Err(unsupported_error())
    }

    fn open(
        &mut self,
        _info: &HidDeviceInfo,
        _config: &ExpectedUsbConfig,
    ) -> Result<Self::Io, HidError> {
        Err(unsupported_error())
    }
}
