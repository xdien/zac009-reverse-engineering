//! Fault-injection vocabulary ported from `zac009_sdk.mock_dsp`.
//!
//! At the Rust transport boundary, one host message is one 64-byte report
//! (the frame/message boundary defined by `zac009-transport`). Faults act on
//! decoded request/reply frames and reply report bytes; they do not claim to
//! exercise USB HID report-ID or hardware fragmentation behavior.

use std::str::FromStr;

use crate::error::SimulatorError;

/// Fault kinds matching Python `MockDsp.inject_fault`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultKind {
    /// Replace the normal reply with a `0x52` validation-error frame.
    Nack,
    /// Send the request through the transport but return no reply.
    Timeout,
    /// Report the transport as disconnected while processing the send.
    Disconnect,
    /// Corrupt the reply frame/checksum bytes.
    BadChecksum,
    /// Corrupt the reply header byte used by Python `_flip_echo`.
    BadEcho,
    /// Rewrite the reply's two-byte payload length to `0x00FF`.
    MalformedLength,
    /// XOR one byte of a read-response payload (`offset`, `xor`).
    CorruptRead,
    /// Drop the final 64-byte report of the reply.
    DropReport,
}

impl FaultKind {
    /// All fixed fault kinds in reference order.
    pub const ALL: [Self; 8] = [
        Self::Nack,
        Self::Timeout,
        Self::Disconnect,
        Self::BadChecksum,
        Self::BadEcho,
        Self::MalformedLength,
        Self::CorruptRead,
        Self::DropReport,
    ];

    /// Stable lowercase label matching the Python reference.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nack => "nack",
            Self::Timeout => "timeout",
            Self::Disconnect => "disconnect",
            Self::BadChecksum => "bad_checksum",
            Self::BadEcho => "bad_echo",
            Self::MalformedLength => "malformed_length",
            Self::CorruptRead => "corrupt_read",
            Self::DropReport => "drop_report",
        }
    }
}

impl FromStr for FaultKind {
    type Err = SimulatorError;

    fn from_str(kind: &str) -> Result<Self, Self::Err> {
        match kind {
            "nack" => Ok(Self::Nack),
            "timeout" => Ok(Self::Timeout),
            "disconnect" => Ok(Self::Disconnect),
            "bad_checksum" => Ok(Self::BadChecksum),
            "bad_echo" => Ok(Self::BadEcho),
            "malformed_length" => Ok(Self::MalformedLength),
            "corrupt_read" => Ok(Self::CorruptRead),
            "drop_report" => Ok(Self::DropReport),
            other => Err(SimulatorError::UnknownFaultKind {
                kind: other.to_owned(),
            }),
        }
    }
}

/// Optional request-kind filter for a queued fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultTarget {
    /// Apply to query/read frames (`A2`).
    Read,
    /// Apply to write/control frames (`A1`).
    Write,
}

impl FaultTarget {
    /// Stable lowercase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}

impl FromStr for FaultTarget {
    type Err = SimulatorError;

    fn from_str(target: &str) -> Result<Self, Self::Err> {
        match target {
            "read" => Ok(Self::Read),
            "write" => Ok(Self::Write),
            other => Err(SimulatorError::UnknownFaultKind {
                kind: other.to_owned(),
            }),
        }
    }
}

/// Parameters attached to a queued fault.
///
/// Defaults mirror the Python dictionary lookups: missing `offset` means `0`,
/// missing `xor` means `0xFF`, and absent optional flags are false/`None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FaultParams {
    /// Restrict the fault to read (`A2`) or write (`A1`) requests.
    pub target: Option<FaultTarget>,
    /// Number of matching requests to let pass before applying the fault.
    pub skip: u32,
    /// Apply only after at least one write frame has been seen.
    pub after_write: bool,
    /// Byte offset for [`FaultKind::CorruptRead`].
    pub offset: Option<usize>,
    /// XOR mask for [`FaultKind::CorruptRead`].
    pub xor: Option<u8>,
}

impl FaultParams {
    /// New empty parameter set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            target: None,
            skip: 0,
            after_write: false,
            offset: None,
            xor: None,
        }
    }

    /// Restrict this fault to read or write requests.
    #[must_use]
    pub const fn with_target(mut self, target: FaultTarget) -> Self {
        self.target = Some(target);
        self
    }

    /// Skip this many matching requests before the fault applies.
    #[must_use]
    pub const fn with_skip(mut self, skip: u32) -> Self {
        self.skip = skip;
        self
    }

    /// Apply only after at least one write frame has passed through transport.
    #[must_use]
    pub const fn with_after_write(mut self) -> Self {
        self.after_write = true;
        self
    }

    /// Configure [`FaultKind::CorruptRead`] offset/mask parameters.
    #[must_use]
    pub const fn with_corrupt_read(mut self, offset: usize, xor: u8) -> Self {
        self.offset = Some(offset);
        self.xor = Some(xor);
        self
    }
}

/// One queued fault instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault {
    /// Fault kind.
    pub kind: FaultKind,
    /// Fault parameters (with mutable skip counter).
    pub params: FaultParams,
}

impl Fault {
    /// Construct a fault.
    #[must_use]
    pub const fn new(kind: FaultKind, params: FaultParams) -> Self {
        Self { kind, params }
    }
}
