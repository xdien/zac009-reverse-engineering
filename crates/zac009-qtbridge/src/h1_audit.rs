//! Application-layer outbound-frame audit for the formal H1 real capture.
//!
//! [`AuditedTransport`] wraps any [`Transport`] and inspects every outgoing
//! report before it is forwarded: the reassembled frame kind must be the
//! query kind `A2` ([`zac009_protocol::QUERY_KIND`]). Any other kind — in
//! particular the write kind `A1` ([`zac009_protocol::WRITE_KIND`]) — is
//! recorded, counted, and refused **before** the inner transport sees it, so
//! a non-query frame can never reach the device through this wrapper.
//!
//! Accounting is per report (the unit `Transport::send` forwards) and per
//! frame (the unit the protocol defines). A frame spanning several 64-byte
//! reports is counted once, when its first report carrying the sync marker
//! is seen; continuation reports are attributed to the in-flight frame.
//! Malformed/short messages are counted as `unknown_kind` and refused.
//!
//! The audit summary is emitted as a companion JSON document (see
//! [`OutboundAudit::to_json`]); the H1 export document itself keeps the
//! `zac009-h1-export-v1` schema unchanged.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use zac009_protocol::{HID_REPORT_SIZE, HID_SYNC, QUERY_KIND, WRITE_KIND};
use zac009_transport::{DeviceIdentity, Transport, TransportError};

/// Classification of one outgoing frame by its wire kind byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKindClass {
    /// `A2` host query/read frame — the only kind this capture ever sends.
    Query,
    /// `A1` host write/control frame — refused before forwarding.
    Write,
    /// Any other kind byte — refused before forwarding.
    Other(u8),
    /// Message too short / sync missing — cannot be classified; refused.
    Unknown,
}

impl FrameKindClass {
    /// Stable JSON label for this class.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Query => "query_a2",
            Self::Write => "write_a1",
            Self::Other(_) => "other",
            Self::Unknown => "unknown",
        }
    }
}

/// Classify one outgoing message by the kind byte at offset 4 (after the
/// 4-byte HID sync marker), when the sync marker is present.
#[must_use]
pub fn classify_outgoing(message: &[u8]) -> FrameKindClass {
    if message.len() < 5 || message[..4] != HID_SYNC {
        return FrameKindClass::Unknown;
    }
    match message[4] {
        QUERY_KIND => FrameKindClass::Query,
        WRITE_KIND => FrameKindClass::Write,
        other => FrameKindClass::Other(other),
    }
}

/// One recorded outbound report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundRecord {
    /// 0-based record sequence within this capture run.
    pub sequence: u64,
    /// Class of the frame this report belongs to (continuation reports
    /// inherit the in-flight frame's class).
    pub frame_class: FrameKindClass,
    /// Raw kind byte (`0xA2`/`0xA1`/other), or `null` when unclassifiable.
    pub kind_byte: Option<u8>,
    /// `true` when this report is the first report of its frame.
    pub frame_start: bool,
    /// Report length in bytes as seen by the audit layer.
    pub report_len: usize,
    /// Whether the report was forwarded to the inner transport.
    pub forwarded: bool,
    /// Classification detail when the frame was refused.
    pub refusal: Option<String>,
}

/// Shared audit state behind [`AuditedTransport`]; cheap to clone so a test
/// (or the CLI) can read the summary after the session drops the transport.
#[derive(Debug, Clone, Default)]
pub struct OutboundAudit {
    inner: Arc<Mutex<OutboundAuditInner>>,
}

#[derive(Debug, Default)]
struct OutboundAuditInner {
    records: Vec<OutboundRecord>,
    /// Class of the frame currently in flight (set at a frame-start report,
    /// cleared when the frame's declared length has been fully sent).
    in_flight: Option<InFlight>,
}

#[derive(Debug, Clone, Copy)]
struct InFlight {
    class: FrameKindClass,
    kind_byte: Option<u8>,
    /// Bytes still expected for this frame (payload length + overhead).
    remaining: usize,
}

impl OutboundAudit {
    /// Fresh empty audit log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// All recorded outbound reports, in order.
    #[must_use]
    pub fn records(&self) -> Vec<OutboundRecord> {
        self.inner.lock().expect("audit lock").records.clone()
    }

    /// `true` when no write (`A1`) or otherwise non-query frame was seen.
    #[must_use]
    pub fn zero_non_query(&self) -> bool {
        let inner = self.inner.lock().expect("audit lock");
        inner
            .records
            .iter()
            .all(|r| r.frame_class == FrameKindClass::Query)
    }

    /// Audit summary as a companion JSON document.
    #[must_use]
    pub fn to_json(&self, mode: &str, source: &str, firmware: Option<&str>) -> Value {
        let inner = self.inner.lock().expect("audit lock");
        let frames_query = inner
            .records
            .iter()
            .filter(|r| r.frame_start && r.frame_class == FrameKindClass::Query)
            .count() as u64;
        let frames_write = inner
            .records
            .iter()
            .filter(|r| r.frame_start && r.frame_class == FrameKindClass::Write)
            .count() as u64;
        let frames_other = inner
            .records
            .iter()
            .filter(|r| {
                r.frame_start
                    && matches!(
                        r.frame_class,
                        FrameKindClass::Other(_) | FrameKindClass::Unknown
                    )
            })
            .count() as u64;
        let reports_total = inner.records.len() as u64;
        let reports_forwarded = inner.records.iter().filter(|r| r.forwarded).count() as u64;
        let reports_refused = inner.records.iter().filter(|r| !r.forwarded).count() as u64;
        let zero_a1 = frames_write == 0 && frames_other == 0;
        let events: Vec<Value> = inner
            .records
            .iter()
            .map(|r| {
                json!({
                    "sequence": r.sequence,
                    "frame_class": r.frame_class.label(),
                    "kind": r.kind_byte.map(|b| format!("{b:02X}")),
                    "frame_start": r.frame_start,
                    "report_len": r.report_len,
                    "forwarded": r.forwarded,
                    "refusal": r.refusal,
                })
            })
            .collect();
        json!({
            "schema": "zac009-h1-outbound-audit-v1",
            "kind": "h1_outbound_frame_audit",
            "mode": mode,
            "source": source,
            "firmware": firmware,
            "read_only": true,
            "write_policy": "read_only",
            "allowed_kind": "A2",
            "counts": {
                "frames_query_a2": frames_query,
                "frames_write_a1": frames_write,
                "frames_other_or_unknown": frames_other,
                "reports_total": reports_total,
                "reports_forwarded": reports_forwarded,
                "reports_refused": reports_refused,
            },
            "zero_a1_asserted": zero_a1,
            "zero_non_query_asserted": frames_write == 0 && frames_other == 0,
            "audit_passed": zero_a1 && reports_refused == 0,
            "events": events,
            "notes": [
                "every outgoing report is classified by its frame kind byte before forwarding; non-A2 frames are refused before they reach the inner transport",
                "continuation reports of a multi-report frame inherit the frame-start classification",
                "a non-zero reports_refused with audit_passed=false means the capture must be treated as FAILED even if block data looks complete",
            ],
        })
    }

    fn record_and_decide(&self, message: &[u8]) -> Result<(), TransportError> {
        let mut inner = self.inner.lock().expect("audit lock");
        let sequence = inner.records.len() as u64;
        let starts_frame = message.len() >= 5 && message[..4] == HID_SYNC;
        let (frame_class, kind_byte, frame_start, refusal) = if starts_frame {
            let class = classify_outgoing(message);
            let kind = Some(message[4]);
            // Declared frame length: sync(4) + key/length + payload + 2.
            let total = if message.len() >= 14 {
                u16::from_le_bytes([message[12], message[13]]) as usize + 16
            } else {
                message.len()
            };
            inner.in_flight = Some(InFlight {
                class,
                kind_byte: kind,
                remaining: total.saturating_sub(message.len()),
            });
            let refusal = match class {
                FrameKindClass::Query => None,
                FrameKindClass::Write => {
                    Some("refused A1 write-kind frame before forwarding".to_owned())
                }
                FrameKindClass::Other(byte) => Some(format!(
                    "refused non-A2 frame kind {byte:02X} before forwarding"
                )),
                FrameKindClass::Unknown => {
                    Some("refused unclassifiable frame before forwarding".to_owned())
                }
            };
            (class, kind, true, refusal)
        } else if let Some(in_flight) = inner.in_flight {
            let refusal = match in_flight.class {
                FrameKindClass::Query => None,
                _ => Some("refused continuation report of a non-A2 frame".to_owned()),
            };
            (in_flight.class, in_flight.kind_byte, false, refusal)
        } else {
            (
                FrameKindClass::Unknown,
                None,
                true,
                Some("refused message without HID sync marker before forwarding".to_owned()),
            )
        };

        if let Some(in_flight) = &mut inner.in_flight {
            if frame_start {
                // remaining already accounts for this report.
            } else if message.len() >= in_flight.remaining {
                inner.in_flight = None;
            } else {
                in_flight.remaining -= message.len();
            }
            if frame_start && inner.in_flight.map(|f| f.remaining == 0).unwrap_or(false) {
                inner.in_flight = None;
            }
        }

        let forwarded = refusal.is_none();
        inner.records.push(OutboundRecord {
            sequence,
            frame_class,
            kind_byte,
            frame_start,
            report_len: message.len(),
            forwarded,
            refusal: refusal.clone(),
        });
        drop(inner);
        match refusal {
            None => Ok(()),
            Some(reason) => Err(TransportError::Protocol(format!(
                "H1 outbound audit: {reason}"
            ))),
        }
    }
}

/// Transport wrapper enforcing the outbound audit policy: only `A2` query
/// frames are forwarded; anything else is recorded and refused.
#[derive(Debug)]
pub struct AuditedTransport<T: Transport> {
    inner_transport: T,
    audit: OutboundAudit,
}

impl<T: Transport> AuditedTransport<T> {
    /// Wrap `inner` with a fresh audit log.
    #[must_use]
    pub fn new(inner_transport: T) -> Self {
        Self {
            inner_transport,
            audit: OutboundAudit::new(),
        }
    }

    /// Wrap `inner` sharing an existing audit log handle.
    #[must_use]
    pub fn with_audit(inner_transport: T, audit: OutboundAudit) -> Self {
        Self {
            inner_transport,
            audit,
        }
    }

    /// Shared audit log (readable after the session has consumed the wrapper).
    #[must_use]
    pub const fn audit(&self) -> &OutboundAudit {
        &self.audit
    }

    /// Borrow the wrapped transport.
    #[must_use]
    pub const fn inner(&self) -> &T {
        &self.inner_transport
    }
}

impl<T: Transport> Transport for AuditedTransport<T> {
    fn identity(&self) -> &DeviceIdentity {
        self.inner_transport.identity()
    }

    fn state(&self) -> zac009_transport::ConnectionState {
        self.inner_transport.state()
    }

    fn send(&mut self, message: &[u8], timeout: Duration) -> Result<(), TransportError> {
        // Guard first: a refused frame never reaches the inner transport.
        self.audit.record_and_decide(message)?;
        debug_assert!(message.len() <= HID_REPORT_SIZE || message.is_empty());
        self.inner_transport.send(message, timeout)
    }

    fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        self.inner_transport.receive(timeout)
    }

    fn close(&mut self) -> Result<(), TransportError> {
        self.inner_transport.close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_distinguishes_query_write_and_other() {
        let query = [0x77, 0x77, 0x77, 0xEE, QUERY_KIND];
        let write = [0x77, 0x77, 0x77, 0xEE, WRITE_KIND];
        let other = [0x77, 0x77, 0x77, 0xEE, 0x53];
        assert_eq!(classify_outgoing(&query), FrameKindClass::Query);
        assert_eq!(classify_outgoing(&write), FrameKindClass::Write);
        assert_eq!(classify_outgoing(&other), FrameKindClass::Other(0x53));
        assert_eq!(classify_outgoing(&[0x00, 0x01]), FrameKindClass::Unknown);
        assert_eq!(classify_outgoing(&[]), FrameKindClass::Unknown);
        assert_eq!(classify_outgoing(&HID_SYNC), FrameKindClass::Unknown);
    }

    #[test]
    fn empty_audit_asserts_zero_a1() {
        let audit = OutboundAudit::new();
        let doc = audit.to_json("real", "test", Some("MLPH-EV1.03"));
        assert_eq!(doc["zero_a1_asserted"], true);
        assert_eq!(doc["audit_passed"], true);
        assert_eq!(doc["counts"]["frames_write_a1"], 0);
    }
}
