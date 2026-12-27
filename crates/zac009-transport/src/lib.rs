//! Transport boundary for ZAC-009 control sessions.
//!
//! The core layer operates on bounded byte messages and typed errors. A USB
//! HID adapter owns report-ID and report-fragmentation details; future BLE/SPP
//! adapters must implement their discovered wire framing rather than pretend
//! to be USB HID.

use std::time::Duration;

/// Maximum application-level message size accepted by the generic boundary.
pub const MAX_MESSAGE_BYTES: usize = 4096;

/// Stable identity of the attached control endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    pub serial: Option<String>,
    pub firmware: Option<String>,
}

impl DeviceIdentity {
    /// Identity for a transport whose device has not been verified yet.
    #[must_use]
    pub fn unknown() -> Self {
        Self {
            vendor_id: None,
            product_id: None,
            serial: None,
            firmware: None,
        }
    }
}

/// Coarse capability state exposed to the session and UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    ReadOnly,
    Ready,
}

/// Typed transport failure. Callers must not blindly retry after a timeout on
/// an operation that may have reached the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    Timeout,
    Disconnected,
    Io(String),
    Protocol(String),
    Unsupported(String),
    Cancelled,
    MessageTooLarge { length: usize, limit: usize },
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Timeout => f.write_str("transport timeout"),
            Self::Disconnected => f.write_str("transport disconnected"),
            Self::Io(message) => write!(f, "transport I/O error: {message}"),
            Self::Protocol(message) => write!(f, "transport protocol error: {message}"),
            Self::Unsupported(message) => write!(f, "unsupported transport operation: {message}"),
            Self::Cancelled => f.write_str("transport operation cancelled"),
            Self::MessageTooLarge { length, limit } => {
                write!(f, "message length {length} exceeds limit {limit}")
            }
        }
    }
}

impl std::error::Error for TransportError {}

/// A blocking transport boundary with explicit deadlines.
///
/// The first implementation will be a local USB HID adapter. A mock transport
/// in the simulator/test layer implements the same trait without physical I/O.
pub trait Transport {
    /// Identity visible before any write is attempted.
    fn identity(&self) -> &DeviceIdentity;

    /// Current connection/capability state.
    fn state(&self) -> ConnectionState;

    /// Send one bounded byte message within `timeout`.
    ///
    /// # Errors
    ///
    /// Returns a transport error before or during the send. A timeout may
    /// leave delivery state unknown; callers must not retry blindly.
    fn send(&mut self, message: &[u8], timeout: Duration) -> Result<(), TransportError>;

    /// Receive one bounded byte message within `timeout`.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Timeout`] when no complete message arrives
    /// before the deadline, or another typed error for I/O/protocol failure.
    fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError>;

    /// Close the transport. Default is a no-op for in-memory transports.
    ///
    /// # Errors
    ///
    /// Returns a typed error if the adapter cannot release its handle.
    fn close(&mut self) -> Result<(), TransportError> {
        Ok(())
    }
}
