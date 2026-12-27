//! Pure codecs for ZAC-009 USB HID long frames.
//!
//! This crate never opens a device, never allocates unbounded input from wire
//! lengths, and never maps unverified device fields to product semantics.

/// USB HID sync marker used by the host/device long-frame protocol.
pub const HID_SYNC: [u8; 4] = [0x77, 0x77, 0x77, 0xEE];

/// Report size without a report-ID byte for the verified MLPH-EV1.03 device.
pub const HID_REPORT_SIZE: usize = 64;

/// Sync + trailer overhead: 4-byte sync, 1-byte kind, 5-byte response key,
/// 2-byte echo, 2-byte little-endian payload length, checksum and terminator.
pub const HID_OVERHEAD: usize = 16;

/// Largest payload representable by the two-byte little-endian length field.
pub const MAX_PAYLOAD: usize = u16::MAX as usize;

/// A malformed or unsupported wire frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    BadSyncOrTruncatedHeader,
    FrameLengthMismatch { expected: usize, actual: usize },
    BadTerminator(u8),
    InvalidChecksum { expected: u8, actual: u8 },
    PayloadTooLarge { length: usize },
    ExpectedReportSize { actual: usize },
    PayloadLengthMismatch { expected: usize, actual: usize },
    PayloadExceedsBound { length: usize, bound: usize },
    NonZeroFinalReportPadding,
    UnexpectedReportAfterCompletion,
    IncompleteResponseReports,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadSyncOrTruncatedHeader => f.write_str("bad sync or truncated header"),
            Self::FrameLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "frame length mismatch: expected {expected}, got {actual}"
                )
            }
            Self::BadTerminator(byte) => write!(f, "bad frame terminator: 0x{byte:02X}"),
            Self::InvalidChecksum { expected, actual } => write!(
                f,
                "invalid frame XOR: expected 0x{expected:02X}, got 0x{actual:02X}"
            ),
            Self::PayloadTooLarge { length } => {
                write!(f, "payload length {length} exceeds u16")
            }
            Self::ExpectedReportSize { actual } => {
                write!(f, "expected one 64-byte report, got {actual} bytes")
            }
            Self::PayloadLengthMismatch { expected, actual } => write!(
                f,
                "response payload length mismatch: expected {expected}, got {actual}"
            ),
            Self::PayloadExceedsBound { length, bound } => {
                write!(
                    f,
                    "payload length {length} exceeds reassembly bound {bound}"
                )
            }
            Self::NonZeroFinalReportPadding => f.write_str("nonzero final-report padding"),
            Self::UnexpectedReportAfterCompletion => {
                f.write_str("unexpected report after completion or failure")
            }
            Self::IncompleteResponseReports => f.write_str("incomplete response reports"),
        }
    }
}

impl std::error::Error for ProtocolError {}

/// A single long frame after the 4-byte USB HID sync marker.
///
/// Byte-level fields match `python-zac009/zac009/frame.py` exactly. Field
/// meaning (for example record `index` or `selector`) is intentionally kept
/// raw here; the core/field-codec layer adds typed operations and evidence
/// metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub address: u8,
    pub slot: u8,
    pub group: u8,
    pub index: u8,
    pub selector: u8,
    pub echo: [u8; 2],
    pub payload: Vec<u8>,
}

impl Frame {
    /// Build a frame if the payload fits the wire's two-byte length field.
    ///
    /// # Errors
    ///
    /// Returns [`ProtocolError::PayloadTooLarge`] when `payload` exceeds
    /// 65,535 bytes.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: u8,
        address: u8,
        slot: u8,
        group: u8,
        index: u8,
        selector: u8,
        echo: [u8; 2],
        payload: impl Into<Vec<u8>>,
    ) -> Result<Self, ProtocolError> {
        let payload = payload.into();
        if payload.len() > MAX_PAYLOAD {
            return Err(ProtocolError::PayloadTooLarge {
                length: payload.len(),
            });
        }
        Ok(Self {
            kind,
            address,
            slot,
            group,
            index,
            selector,
            echo,
            payload,
        })
    }

    /// Response-matching key (address, slot, group, index, selector, echo).
    #[must_use]
    pub fn response_key(&self) -> [u8; 7] {
        [
            self.address,
            self.slot,
            self.group,
            self.index,
            self.selector,
            self.echo[0],
            self.echo[1],
        ]
    }

    /// Encode this frame with sync, checksum and terminator.
    ///
    /// # Errors
    ///
    /// Returns [`ProtocolError::PayloadTooLarge`] when `payload` exceeds
    /// 65,535 bytes.
    pub fn encode(&self) -> Result<Vec<u8>, ProtocolError> {
        if self.payload.len() > MAX_PAYLOAD {
            return Err(ProtocolError::PayloadTooLarge {
                length: self.payload.len(),
            });
        }
        let payload_len =
            u16::try_from(self.payload.len()).map_err(|_| ProtocolError::PayloadTooLarge {
                length: self.payload.len(),
            })?;
        let mut body = Vec::with_capacity(1 + 7 + 2 + self.payload.len());
        body.push(self.kind);
        body.extend_from_slice(&self.response_key());
        body.extend_from_slice(&payload_len.to_le_bytes());
        body.extend_from_slice(&self.payload);
        let mut out = Vec::with_capacity(HID_SYNC.len() + body.len() + 2);
        out.extend_from_slice(&HID_SYNC);
        out.extend_from_slice(&body);
        out.push(xor8(&body));
        out.push(0xAA);
        Ok(out)
    }

    /// Encode and split into report-boundary 64-byte reports.
    ///
    /// Short final reports are zero-padded; an exact multiple produces no
    /// extra empty report (matching `encode_reports` in the Python reference).
    ///
    /// # Errors
    ///
    /// Returns a protocol error if the frame payload cannot be represented.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        let raw = self.encode()?;
        let mut reports = Vec::with_capacity(raw.len().div_ceil(HID_REPORT_SIZE));
        for chunk in raw.chunks(HID_REPORT_SIZE) {
            let mut report = [0_u8; HID_REPORT_SIZE];
            report[..chunk.len()].copy_from_slice(chunk);
            reports.push(report);
        }
        Ok(reports)
    }

    /// Decode one complete wire frame (not including report padding).
    ///
    /// # Errors
    ///
    /// Returns a protocol error for bad sync/header/trailer/checksum or a
    /// frame-length mismatch. Untrusted payload lengths are bounded before
    /// allocation because the caller already owns the input slice.
    pub fn decode(data: &[u8]) -> Result<Self, ProtocolError> {
        let payload_len = payload_size(data)?;
        let expected = payload_len + HID_OVERHEAD;
        if data.len() != expected {
            return Err(ProtocolError::FrameLengthMismatch {
                expected,
                actual: data.len(),
            });
        }
        if data[data.len() - 1] != 0xAA {
            return Err(ProtocolError::BadTerminator(data[data.len() - 1]));
        }
        let actual_checksum = data[data.len() - 2];
        let expected_checksum = xor8(&data[4..data.len() - 2]);
        if actual_checksum != expected_checksum {
            return Err(ProtocolError::InvalidChecksum {
                expected: expected_checksum,
                actual: actual_checksum,
            });
        }
        let payload_end = data.len() - 2;
        Ok(Self {
            kind: data[4],
            address: data[5],
            slot: data[6],
            group: data[7],
            index: data[8],
            selector: data[9],
            echo: [data[10], data[11]],
            payload: data[14..payload_end].to_vec(),
        })
    }
}

/// XOR every byte with an initial accumulator of zero.
#[must_use]
pub fn xor8(data: &[u8]) -> u8 {
    data.iter().fold(0_u8, |acc, byte| acc ^ byte)
}

fn payload_size(data: &[u8]) -> Result<usize, ProtocolError> {
    if data.len() < 14 || data[..4] != HID_SYNC {
        return Err(ProtocolError::BadSyncOrTruncatedHeader);
    }
    Ok(u16::from_le_bytes([data[12], data[13]]) as usize)
}

/// Reassemble one response frame from consecutive 64-byte reports.
///
/// The reassembler accepts exactly one frame, from report boundary to report
/// boundary; it does not scan or resynchronize.
#[derive(Debug, Clone)]
pub struct Reassembler {
    max_payload: usize,
    expected_payload: Option<usize>,
    data: Vec<u8>,
    size: Option<usize>,
    result: Option<Frame>,
    closed: bool,
}

impl Reassembler {
    /// Construct a bounded reassembler.
    ///
    /// # Errors
    ///
    /// Returns an error if `expected_payload` is larger than `max_payload`.
    pub fn new(max_payload: usize, expected_payload: Option<usize>) -> Result<Self, ProtocolError> {
        if max_payload > MAX_PAYLOAD {
            return Err(ProtocolError::PayloadExceedsBound {
                length: max_payload,
                bound: MAX_PAYLOAD,
            });
        }
        if let Some(expected) = expected_payload {
            if expected > max_payload {
                return Err(ProtocolError::PayloadExceedsBound {
                    length: expected,
                    bound: max_payload,
                });
            }
        }
        Ok(Self {
            max_payload,
            expected_payload,
            data: Vec::new(),
            size: None,
            result: None,
            closed: false,
        })
    }

    /// Feed one 64-byte report.
    ///
    /// Returns `Ok(None)` for an intermediate report and `Ok(Some(frame))`
    /// when the final report completes the frame.
    ///
    /// # Errors
    ///
    /// Returns a protocol error for wrong report sizes, malformed headers,
    /// length/bound violations, padding bytes after the frame, or any report
    /// after the reassembler has completed or failed.
    pub fn feed(&mut self, report: &[u8]) -> Result<Option<Frame>, ProtocolError> {
        if self.closed {
            return Err(ProtocolError::UnexpectedReportAfterCompletion);
        }
        let result = self.feed_inner(report);
        if result.is_err() {
            self.closed = true;
        }
        result
    }

    fn feed_inner(&mut self, report: &[u8]) -> Result<Option<Frame>, ProtocolError> {
        if report.len() != HID_REPORT_SIZE {
            return Err(ProtocolError::ExpectedReportSize {
                actual: report.len(),
            });
        }
        if self.size.is_none() {
            let payload = payload_size(report)?;
            if let Some(expected) = self.expected_payload {
                if payload != expected {
                    return Err(ProtocolError::PayloadLengthMismatch {
                        expected,
                        actual: payload,
                    });
                }
            }
            if payload > self.max_payload {
                return Err(ProtocolError::PayloadExceedsBound {
                    length: payload,
                    bound: self.max_payload,
                });
            }
            self.size = Some(payload + HID_OVERHEAD);
        }
        let size = self.size.ok_or(ProtocolError::IncompleteResponseReports)?;
        let remaining = size.saturating_sub(self.data.len());
        if remaining > HID_REPORT_SIZE {
            self.data.extend_from_slice(report);
            return Ok(None);
        }
        if report[remaining..].iter().any(|byte| *byte != 0) {
            return Err(ProtocolError::NonZeroFinalReportPadding);
        }
        self.data.extend_from_slice(&report[..remaining]);
        let frame = Frame::decode(&self.data)?;
        self.result = Some(frame.clone());
        self.closed = true;
        Ok(Some(frame))
    }

    /// Return a completed frame or an error if reports are still incomplete.
    ///
    /// # Errors
    ///
    /// Returns [`ProtocolError::IncompleteResponseReports`] if no full frame
    /// has been reassembled.
    pub fn finish(self) -> Result<Frame, ProtocolError> {
        self.result.ok_or(ProtocolError::IncompleteResponseReports)
    }
}
