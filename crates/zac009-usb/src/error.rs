//! Structured USB HID boundary errors and their mapping to [`TransportError`].
//!
//! The HID boundary distinguishes configuration, enumeration, identity,
//! timeout, disconnect, closed-transport, report-size and protocol failures
//! before they are projected onto the smaller `zac009-transport` error enum.

use std::fmt;

use zac009_transport::TransportError;

/// Structured error produced by the USB HID adapter boundary.
///
/// The adapter never retries after a timeout or I/O failure that may have
/// reached the device; callers must close and reopen or read back explicitly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HidError {
    /// No native OS HID backend is available in this offline build.
    Unsupported(String),
    /// The expected USB configuration is internally inconsistent.
    InvalidConfiguration(String),
    /// The backend failed to enumerate HID devices.
    EnumerateFailed(String),
    /// The backend failed to open the selected device.
    OpenFailed {
        /// Opaque backend path/name of the device.
        path: String,
        /// Backend/protocol detail.
        detail: String,
    },
    /// The OS denied access to the device path.
    AccessDenied {
        /// Opaque backend path/name of the device.
        path: String,
    },
    /// Enumerated vendor ID does not match the expected control path.
    UnexpectedVendorId {
        /// Expected vendor ID.
        expected: u16,
        /// Device-reported vendor ID.
        actual: u16,
    },
    /// Enumerated product ID does not match the expected control path.
    UnexpectedProductId {
        /// Expected product ID.
        expected: u16,
        /// Device-reported product ID.
        actual: u16,
    },
    /// Enumerated interface number does not match the expected control path.
    UnexpectedInterface {
        /// Expected interface number.
        expected: i32,
        /// Device-reported interface number (`-1` when unknown).
        actual: i32,
    },
    /// Enumerated report size does not match the expected 64-byte report.
    UnexpectedReportSize {
        /// Expected report payload size in bytes.
        expected: usize,
        /// Device-reported report payload size in bytes.
        actual: usize,
    },
    /// Exhaustive enumeration found no matching device.
    NoMatchingDevice,
    /// Exhaustive enumeration found more than one matching device; the
    /// operator must disambiguate explicitly by path/serial instead of
    /// letting the adapter pick arbitrarily.
    MultipleMatchingDevices {
        /// Number of matching devices found.
        count: usize,
    },
    /// The backend reported that the deadline expired. For a send this leaves
    /// delivery state unknown; the adapter does not retry.
    Timeout,
    /// The device disconnected or the OS reported an unavailable endpoint.
    Disconnected,
    /// The transport or handle was already closed.
    Closed,
    /// A single report did not have the verified 64-byte payload size.
    ReportSize {
        /// Expected report payload size in bytes.
        expected: usize,
        /// Actual report payload size in bytes.
        actual: usize,
    },
    /// Report bytes violated the adapter boundary contract.
    Protocol(String),
    /// Other backend I/O failure.
    Io(String),
}

impl HidError {
    /// Project this structured HID error onto the generic transport error.
    ///
    /// [`TransportError`] has no dedicated `Closed` variant, so closed and
    /// disconnected handles both map to [`TransportError::Disconnected`].
    /// Report-size failures map to [`TransportError::Protocol`] because the
    /// report boundary contract was violated.
    #[must_use]
    pub fn to_transport_error(&self) -> TransportError {
        match self {
            Self::Timeout => TransportError::Timeout,
            Self::Disconnected | Self::Closed => TransportError::Disconnected,
            Self::Unsupported(message) => TransportError::Unsupported(message.clone()),
            Self::Protocol(message) => TransportError::Protocol(message.clone()),
            Self::ReportSize { expected, actual } => TransportError::Protocol(format!(
                "expected one {expected}-byte HID report, got {actual} bytes"
            )),
            Self::UnexpectedReportSize { expected, actual } => TransportError::Protocol(format!(
                "expected {expected}-byte HID report size, device reported {actual}"
            )),
            Self::UnexpectedVendorId { expected, actual } => TransportError::Protocol(format!(
                "unexpected USB vendor ID 0x{actual:04X}, expected 0x{expected:04X}"
            )),
            Self::UnexpectedProductId { expected, actual } => TransportError::Protocol(format!(
                "unexpected USB product ID 0x{actual:04X}, expected 0x{expected:04X}"
            )),
            Self::UnexpectedInterface { expected, actual } => TransportError::Protocol(format!(
                "unexpected USB HID interface {actual}, expected {expected}"
            )),
            Self::InvalidConfiguration(_)
            | Self::EnumerateFailed(_)
            | Self::OpenFailed { .. }
            | Self::AccessDenied { .. }
            | Self::NoMatchingDevice
            | Self::MultipleMatchingDevices { .. }
            | Self::Io(_) => TransportError::Io(self.to_string()),
        }
    }
}

impl fmt::Display for HidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(message) => write!(f, "unsupported HID backend: {message}"),
            Self::InvalidConfiguration(message) => {
                write!(f, "invalid USB HID configuration: {message}")
            }
            Self::EnumerateFailed(message) => write!(f, "HID enumeration failed: {message}"),
            Self::OpenFailed { path, detail } => {
                write!(f, "cannot open HID device '{path}': {detail}")
            }
            Self::AccessDenied { path } => write!(
                f,
                "access denied opening HID device '{path}'; check OS device permissions (see docs/architecture/phase-2-usb-adapter.md)"
            ),
            Self::UnexpectedVendorId { expected, actual } => write!(
                f,
                "unexpected USB vendor ID 0x{actual:04X}, expected 0x{expected:04X}"
            ),
            Self::UnexpectedProductId { expected, actual } => write!(
                f,
                "unexpected USB product ID 0x{actual:04X}, expected 0x{expected:04X}"
            ),
            Self::UnexpectedInterface { expected, actual } => write!(
                f,
                "unexpected USB HID interface {actual}, expected {expected}"
            ),
            Self::UnexpectedReportSize { expected, actual } => write!(
                f,
                "unexpected HID report size {actual}, expected {expected}"
            ),
            Self::NoMatchingDevice => f.write_str("no matching ZAC-009 USB HID device found"),
            Self::MultipleMatchingDevices { count } => write!(
                f,
                "{count} matching ZAC-009 USB HID devices found; select one explicitly by path or serial"
            ),
            Self::Timeout => f.write_str("HID operation timed out"),
            Self::Disconnected => f.write_str("HID device disconnected"),
            Self::Closed => f.write_str("HID transport is closed"),
            Self::ReportSize { expected, actual } => write!(
                f,
                "expected one {expected}-byte HID report, got {actual} bytes"
            ),
            Self::Protocol(message) => write!(f, "HID protocol error: {message}"),
            Self::Io(message) => write!(f, "HID I/O error: {message}"),
        }
    }
}

impl std::error::Error for HidError {}

impl From<HidError> for TransportError {
    fn from(error: HidError) -> Self {
        error.to_transport_error()
    }
}
