//! Deterministic protocol log entries and JSONL export.
//!
//! Unlike the Python reference log, entries omit the wall-clock `ts` field so
//! tests and diagnostics are reproducible. Field names and frame metadata
//! otherwise follow `mock_dsp.py` (`seq`, `direction`, `note`, `hex`,
//! `length`, plus frame header fields for request/reply entries).

use std::fmt::Write as _;
use std::path::Path;

use zac009_protocol::Frame;

use crate::error::SimulatorError;

/// Direction/type of one protocol log entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogDirection {
    /// Raw 64-byte report sent by the host transport boundary.
    WireTx,
    /// Raw 64-byte report queued for the host transport boundary.
    WireRx,
    /// Decoded request frame (or raw request frame for `handle_frame`).
    Request,
    /// Decoded reply frame emitted by the device.
    Reply,
    /// Injected fault observation.
    Fault,
    /// Local decode/encode/transport error observation.
    Error,
}

impl LogDirection {
    /// Stable lowercase label used in JSONL.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WireTx => "wire_tx",
            Self::WireRx => "wire_rx",
            Self::Request => "request",
            Self::Reply => "reply",
            Self::Fault => "fault",
            Self::Error => "error",
        }
    }
}

/// One deterministic protocol log entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Monotonic sequence number starting at 1.
    pub seq: u64,
    /// Entry direction/type.
    pub direction: LogDirection,
    /// Diagnostic note (empty unless fault/error).
    pub note: String,
    /// Lowercase hexadecimal bytes of the logged frame/report.
    pub hex: String,
    /// Byte length of the logged frame/report.
    pub length: usize,
    /// Frame kind when this entry carries a decoded frame.
    pub kind: Option<u8>,
    /// Frame address byte.
    pub address: Option<u8>,
    /// Frame slot byte.
    pub slot: Option<u8>,
    /// Frame group byte.
    pub group: Option<u8>,
    /// Frame index byte.
    pub index: Option<u8>,
    /// Frame selector byte.
    pub selector: Option<u8>,
    /// Two-byte frame echo field.
    pub echo: Option<[u8; 2]>,
    /// Frame payload byte length.
    pub payload_len: Option<usize>,
}

impl LogEntry {
    pub(crate) fn new(
        seq: u64,
        direction: LogDirection,
        bytes: &[u8],
        note: impl Into<String>,
        frame: Option<&Frame>,
    ) -> Self {
        let mut entry = Self {
            seq,
            direction,
            note: note.into(),
            hex: hex_lower(bytes),
            length: bytes.len(),
            kind: None,
            address: None,
            slot: None,
            group: None,
            index: None,
            selector: None,
            echo: None,
            payload_len: None,
        };
        if let Some(frame) = frame {
            entry.kind = Some(frame.kind);
            entry.address = Some(frame.address);
            entry.slot = Some(frame.slot);
            entry.group = Some(frame.group);
            entry.index = Some(frame.index);
            entry.selector = Some(frame.selector);
            entry.echo = Some(frame.echo);
            entry.payload_len = Some(frame.payload.len());
        }
        entry
    }

    /// Render this entry as one compact JSON object with sorted keys.
    ///
    /// The output is deterministic and contains no timestamp.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut fields: Vec<(&'static str, String)> = Vec::with_capacity(13);
        if let Some(address) = self.address {
            fields.push(("address", address.to_string()));
        }
        fields.push(("direction", json_string(self.direction.as_str())));
        if let Some([echo_0, echo_1]) = self.echo {
            fields.push(("echo", json_string(&format!("{echo_0:02x}{echo_1:02x}"))));
        }
        if let Some(group) = self.group {
            fields.push(("group", group.to_string()));
        }
        fields.push(("hex", json_string(&self.hex)));
        if let Some(index) = self.index {
            fields.push(("index", index.to_string()));
        }
        if let Some(kind) = self.kind {
            fields.push(("kind", json_string(&format!("0x{kind:02x}"))));
        }
        fields.push(("length", self.length.to_string()));
        fields.push(("note", json_string(&self.note)));
        if let Some(payload_len) = self.payload_len {
            fields.push(("payload_len", payload_len.to_string()));
        }
        if let Some(selector) = self.selector {
            fields.push(("selector", selector.to_string()));
        }
        fields.push(("seq", self.seq.to_string()));
        if let Some(slot) = self.slot {
            fields.push(("slot", slot.to_string()));
        }
        fields.sort_by_key(|(key, _)| *key);
        let mut out = String::from("{");
        for (index, (key, value)) in fields.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            let _ = write!(&mut out, "\"{key}\": {value}");
        }
        out.push('}');
        out
    }

    /// Render a slice of entries as JSONL (one JSON object per line).
    #[must_use]
    pub fn to_jsonl(entries: &[Self]) -> String {
        let mut out = String::new();
        for entry in entries {
            out.push_str(&entry.to_json());
            out.push('\n');
        }
        out
    }
}

/// Lowercase hexadecimal encoding of `bytes`.
#[must_use]
pub fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                let _ = write!(&mut out, "\\u{:04x}", ch as u32);
            }
            ch if ch.is_ascii() => out.push(ch),
            ch => {
                // Python json.dumps defaults to ensure_ascii=True.
                let mut encoded = [0_u16; 2];
                for unit in ch.encode_utf16(&mut encoded) {
                    let _ = write!(&mut out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
    out
}

pub(crate) fn write_jsonl(entries: &[LogEntry], path: &Path) -> Result<(), SimulatorError> {
    std::fs::write(path, LogEntry::to_jsonl(entries)).map_err(|error| SimulatorError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}
