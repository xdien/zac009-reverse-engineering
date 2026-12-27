//! Strict response validation for ACKs (`0x51`) and read replies (`0x53`).
//!
//! Validation is pure byte handling. A device `0x52` reply is a structured
//! validation error. An ACK confirms only a local transport/MCU
//! acknowledgement; it is not DSP application, RAM readback, measured audio
//! effect or EEPROM persistence proof.

use crate::request::{BankGroup, GlobalIndex, ReadRequest};
use crate::{
    ACK_KIND, APP_VERSION, APP_VERSION_LEN, ERROR_KIND, GLOBAL_PAYLOAD_SIZE, HID_REPORT_SIZE,
    HID_SYNC, ProtocolError, READ_KIND, Reassembler, xor8,
};

/// Validated `0x51` acknowledgement fields.
///
/// The header fields echo the request key; an ACK never proves DSP
/// application or persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ack {
    /// Response frame type (always [`ACK_KIND`], `0x51`).
    pub kind: u8,
    /// Logical device address echoed by the device.
    pub address: u8,
    /// Preset slot echoed by the device.
    pub slot: u8,
    /// Group echoed by the device.
    pub group: u8,
    /// Index/opcode echoed by the device.
    pub index: u8,
    /// Selector/record echoed by the device.
    pub selector: u8,
    /// Two-byte echo field (request values are `00 00`).
    pub echo: [u8; 2],
    /// ACK payload length (validated as zero).
    pub payload_length: u16,
}

impl Ack {
    /// Reconstruct the 7-byte response key echoed by this ACK.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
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

    /// An ACK is never proof that values persisted to EEPROM.
    #[must_use]
    pub const fn persisted_verified(&self) -> bool {
        false
    }

    /// An ACK is never proof that the DSP applied the requested record.
    #[must_use]
    pub const fn dsp_applied_verified(&self) -> bool {
        false
    }
}

fn copy_report(report: &[u8]) -> [u8; HID_REPORT_SIZE] {
    let mut copy = [0_u8; HID_REPORT_SIZE];
    copy.copy_from_slice(report);
    copy
}

fn header_key(report: &[u8]) -> [u8; 7] {
    [
        report[5], report[6], report[7], report[8], report[9], report[10], report[11],
    ]
}

/// Validate a 64-byte ACK report (`0x51`) against a request's response key.
///
/// Checks, in order: report size, sync header, response type (`0x52` maps to
/// [`ProtocolError::DeviceValidationError`]; any type other than `0x51`
/// maps to [`ProtocolError::UnexpectedResponseType`]), response key/echo,
/// zero payload length, terminator `0xAA`, XOR over bytes `4..14`, and zero
/// padding in the remainder of the report.
///
/// # Errors
///
/// Returns a structured [`ProtocolError`] for any rejected or malformed
/// report. Type `0x52` is reported even when the echo was not copied.
pub fn validate_ack(report: &[u8], request_key: [u8; 7]) -> Result<Ack, ProtocolError> {
    if report.len() != HID_REPORT_SIZE {
        return Err(ProtocolError::ExpectedReportSize {
            actual: report.len(),
        });
    }
    if report[..4] != HID_SYNC {
        return Err(ProtocolError::BadSyncOrTruncatedHeader);
    }
    let kind = report[4];
    if kind == ERROR_KIND {
        return Err(ProtocolError::DeviceValidationError {
            report: copy_report(report),
        });
    }
    if kind != ACK_KIND {
        return Err(ProtocolError::UnexpectedResponseType {
            expected: ACK_KIND,
            actual: kind,
        });
    }
    let actual_key = header_key(report);
    if actual_key != request_key {
        return Err(ProtocolError::ResponseHeaderMismatch {
            expected: request_key,
            actual: actual_key,
        });
    }
    let length = u16::from_le_bytes([report[12], report[13]]);
    if length != 0 {
        return Err(ProtocolError::NonZeroAckLength { length });
    }
    if report[15] != 0xAA {
        return Err(ProtocolError::BadTerminator(report[15]));
    }
    let expected_checksum = xor8(&report[4..14]);
    let actual_checksum = report[14];
    if actual_checksum != expected_checksum {
        return Err(ProtocolError::InvalidChecksum {
            expected: expected_checksum,
            actual: actual_checksum,
        });
    }
    if report[16..].iter().any(|byte| *byte != 0) {
        return Err(ProtocolError::NonZeroAckPadding);
    }
    Ok(Ack {
        kind,
        address: report[5],
        slot: report[6],
        group: report[7],
        index: report[8],
        selector: report[9],
        echo: [report[10], report[11]],
        payload_length: length,
    })
}

/// Typed payload of a validated `0x53` read reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadPayload {
    /// Validated app version equal to `MLPH-EV1.03`.
    Version([u8; APP_VERSION_LEN]),
    /// Eight-byte global payload for G0, G1 or G2.
    Global {
        index: GlobalIndex,
        bytes: [u8; GLOBAL_PAYLOAD_SIZE],
    },
    /// Bank block payload with group-specific length validated.
    Block {
        group: BankGroup,
        block: u8,
        bytes: Vec<u8>,
    },
}

impl ReadPayload {
    /// Borrow the raw reply payload bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Version(version) => version.as_slice(),
            Self::Global { bytes, .. } => bytes.as_slice(),
            Self::Block { bytes, .. } => bytes.as_slice(),
        }
    }
}

/// Validated `0x53` read reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadResponse {
    /// Response frame type (always `0x53`).
    pub kind: u8,
    /// Response key verified against the read request.
    pub response_key: [u8; 7],
    /// Typed, length-validated payload.
    pub payload: ReadPayload,
}

impl ReadResponse {
    /// Borrow the raw reply payload bytes.
    #[must_use]
    pub fn payload_bytes(&self) -> &[u8] {
        self.payload.bytes()
    }
}

/// Incremental read-response validator and reassembler.
///
/// The first report must carry the `0x53` type and the exact request response
/// key; error `0x52` is detected before any key/echo comparison because the
/// device error reply precedes echo copying. Subsequent reports go through
/// [`Reassembler`] with the expected payload size, preserving its strict
/// report size, checksum, terminator and final-report padding checks.
#[derive(Debug, Clone)]
pub struct ReadResponseReader {
    request: ReadRequest,
    reassembler: Reassembler,
    first_report_seen: bool,
    closed: bool,
    result: Option<ReadResponse>,
}

impl ReadResponseReader {
    /// Construct a reader for a validated read request.
    ///
    /// # Errors
    ///
    /// Returns a [`ProtocolError`] if the expected payload bound is invalid.
    pub fn new(request: &ReadRequest) -> Result<Self, ProtocolError> {
        let expected = request.expected_payload_len();
        let reassembler = Reassembler::new(expected, Some(expected))?;
        Ok(Self {
            request: request.clone(),
            reassembler,
            first_report_seen: false,
            closed: false,
            result: None,
        })
    }

    /// Feed one 64-byte report.
    ///
    /// Returns `Ok(None)` for intermediate reports and `Ok(Some(response))`
    /// when the reply completes. Any error or completion closes the reader.
    ///
    /// # Errors
    ///
    /// Returns a structured [`ProtocolError`] for malformed reports, type
    /// `0x52` device rejection, header/echo mismatch, length mismatch,
    /// unsupported version payload or any error from [`Reassembler`].
    pub fn feed(&mut self, report: &[u8]) -> Result<Option<ReadResponse>, ProtocolError> {
        if self.closed {
            return Err(ProtocolError::UnexpectedReportAfterCompletion);
        }
        match self.process(report) {
            Ok(Some(response)) => {
                self.result = Some(response.clone());
                self.closed = true;
                Ok(Some(response))
            }
            Ok(None) => Ok(None),
            Err(error) => {
                self.closed = true;
                Err(error)
            }
        }
    }

    fn process(&mut self, report: &[u8]) -> Result<Option<ReadResponse>, ProtocolError> {
        if !self.first_report_seen {
            if report.len() != HID_REPORT_SIZE {
                return Err(ProtocolError::ExpectedReportSize {
                    actual: report.len(),
                });
            }
            if report[..4] != HID_SYNC {
                return Err(ProtocolError::BadSyncOrTruncatedHeader);
            }
            let report_type = report[4];
            if report_type == ERROR_KIND {
                return Err(ProtocolError::DeviceValidationError {
                    report: copy_report(report),
                });
            }
            if report_type != READ_KIND {
                return Err(ProtocolError::UnexpectedResponseType {
                    expected: READ_KIND,
                    actual: report_type,
                });
            }
            let expected_key = self.request.response_key();
            let actual_key = header_key(report);
            if actual_key != expected_key {
                return Err(ProtocolError::ResponseHeaderMismatch {
                    expected: expected_key,
                    actual: actual_key,
                });
            }
            self.first_report_seen = true;
        }
        let Some(frame) = self.reassembler.feed(report)? else {
            return Ok(None);
        };
        let expected_key = self.request.response_key();
        if frame.kind != READ_KIND || frame.response_key() != expected_key {
            return Err(ProtocolError::ResponseHeaderMismatch {
                expected: expected_key,
                actual: frame.response_key(),
            });
        }
        let payload = self.decode_payload(frame.payload)?;
        Ok(Some(ReadResponse {
            kind: frame.kind,
            response_key: expected_key,
            payload,
        }))
    }

    fn decode_payload(&self, payload: Vec<u8>) -> Result<ReadPayload, ProtocolError> {
        let expected = self.request.expected_payload_len();
        if payload.len() != expected {
            return Err(ProtocolError::PayloadLengthMismatch {
                expected,
                actual: payload.len(),
            });
        }
        match &self.request {
            ReadRequest::Version(_) => {
                if payload.as_slice() != APP_VERSION.as_slice() {
                    return Err(ProtocolError::UnsupportedAppVersion { payload });
                }
                let actual = payload.len();
                let Ok(version) = <[u8; APP_VERSION_LEN]>::try_from(payload.as_slice()) else {
                    return Err(ProtocolError::PayloadLengthMismatch {
                        expected: APP_VERSION_LEN,
                        actual,
                    });
                };
                Ok(ReadPayload::Version(version))
            }
            ReadRequest::Global(request) => {
                let actual = payload.len();
                let Ok(bytes) = <[u8; GLOBAL_PAYLOAD_SIZE]>::try_from(payload.as_slice()) else {
                    return Err(ProtocolError::PayloadLengthMismatch {
                        expected: GLOBAL_PAYLOAD_SIZE,
                        actual,
                    });
                };
                Ok(ReadPayload::Global {
                    index: request.index(),
                    bytes,
                })
            }
            ReadRequest::Block(request) => {
                let group = request.group();
                let block = request.block();
                if payload.len() != group.block_size() {
                    return Err(ProtocolError::PayloadLengthMismatch {
                        expected: group.block_size(),
                        actual: payload.len(),
                    });
                }
                Ok(ReadPayload::Block {
                    group,
                    block,
                    bytes: payload,
                })
            }
        }
    }

    /// Return the completed response or an incomplete-reports error.
    ///
    /// # Errors
    ///
    /// Returns [`ProtocolError::IncompleteResponseReports`] if the reply did
    /// not complete.
    pub fn finish(self) -> Result<ReadResponse, ProtocolError> {
        self.result.ok_or(ProtocolError::IncompleteResponseReports)
    }
}

/// Validate a complete set of reports for one read request.
///
/// Extra reports after completion, missing reports and all malformed-report
/// cases return typed [`ProtocolError`] values.
///
/// # Errors
///
/// Returns a [`ProtocolError`] for any malformed, rejected (`0x52`),
/// mismatched, wrong-length, unsupported-version or incomplete reply.
pub fn decode_read_response<I, R>(
    request: &ReadRequest,
    reports: I,
) -> Result<ReadResponse, ProtocolError>
where
    I: IntoIterator<Item = R>,
    R: AsRef<[u8]>,
{
    let mut reader = ReadResponseReader::new(request)?;
    for report in reports {
        let _ = reader.feed(report.as_ref())?;
    }
    reader.finish()
}
