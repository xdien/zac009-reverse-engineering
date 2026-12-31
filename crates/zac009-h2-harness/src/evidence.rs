//! Evidence JSON schema for harness runs.
//!
//! One [`RunEvidence`] document per suite run (schema
//! `zac009-h2-evidence-v1`) plus one [`ParameterEvidence`] row per
//! parameter case. Every row carries the transport label
//! (`simulator_emulator` here; a future owner-authorized hardware run
//! would label `real_hardware` — the two are never conflated) and keeps
//! ACK / RAM-readback / DSP-effect / persistence as distinct fields.

use serde_json::{Value, json};
use zac009_protocol::WRITE_KIND;
use zac009_simulator::{LogDirection, SimulatorDevice, hex_lower};

/// Outcome of one harness case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessResult {
    /// Apply + readback + restore all verified.
    Pass,
    /// Procedure ran but verification failed (rollback attempted).
    Fail,
    /// Procedure refused before any write (disarmed/unsupported).
    Blocked,
}

impl HarnessResult {
    /// Stable label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Blocked => "BLOCKED",
        }
    }
}

/// Transport label distinguishing emulator from real hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKindLabel {
    /// In-memory emulator (`zac009-simulator`).
    SimulatorEmulator,
}

impl TransportKindLabel {
    /// Stable label written into every evidence row.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SimulatorEmulator => "simulator_emulator",
        }
    }
}

/// Frame accounting snapshot from the simulator protocol log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameCounts {
    /// Host `A1` write requests seen.
    pub a1_write_requests: usize,
    /// Host `A2` query/read requests seen.
    pub a2_query_requests: usize,
    /// Total host requests (`A1` + `A2`).
    pub total_requests: usize,
}

/// Count `A1`/`A2` request frames in the simulator log. Every `A1` frame
/// the harness emits must be attributable through this accounting.
#[must_use]
pub fn frame_counts(device: &SimulatorDevice) -> FrameCounts {
    let mut counts = FrameCounts::default();
    for entry in device.log() {
        if entry.direction != LogDirection::Request {
            continue;
        }
        counts.total_requests += 1;
        match entry.kind {
            Some(kind) if kind == WRITE_KIND => counts.a1_write_requests += 1,
            _ => counts.a2_query_requests += 1,
        }
    }
    counts
}

/// Evidence row for one parameter case.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterEvidence {
    /// Parameter id from the matrix.
    pub parameter_id: String,
    /// Evidence field label.
    pub field: String,
    /// Public channel label.
    pub channel: String,
    /// Internal Bank04 block.
    pub block: u8,
    /// Record index.
    pub record: u8,
    /// Field offset within record.
    pub field_offset_in_record: usize,
    /// Baseline raw value (before).
    pub baseline_raw: Option<u32>,
    /// Alternate raw value written (after apply).
    pub alternate_raw: Option<u32>,
    /// Raw record bytes before (hex).
    pub record_before_hex: Option<String>,
    /// Raw record bytes after apply (hex).
    pub record_after_hex: Option<String>,
    /// Raw record bytes after restore (hex).
    pub record_restored_hex: Option<String>,
    /// Whole-block SHA-256 before.
    pub block_sha256_before: Option<String>,
    /// Whole-block SHA-256 after apply.
    pub block_sha256_after: Option<String>,
    /// Whole-block SHA-256 after restore.
    pub block_sha256_restored: Option<String>,
    /// Byte offsets (within block) that differed after apply.
    pub changed_block_offsets: Vec<usize>,
    /// Whether ACK was received (transport-level only).
    pub ack_received: bool,
    /// Whether RAM readback matched the expected block.
    pub ram_readback_matches: bool,
    /// Whether restore returned the whole block to baseline identity.
    pub restored_to_baseline: bool,
    /// Whether a rollback (restore) attempt was performed.
    pub rollback_performed: bool,
    /// `A1` writes attributable to this case so far.
    pub a1_frames_attributable: usize,
    /// Case outcome.
    pub result: HarnessResult,
    /// Notes / failure detail / drill label.
    pub notes: Vec<String>,
    /// ISO-8601-like UTC timestamp string (from the supplied clock tick).
    pub timestamp_utc: String,
}

impl ParameterEvidence {
    /// Render this row as JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "parameter_id": self.parameter_id,
            "field": self.field,
            "channel": self.channel,
            "block": self.block,
            "record": self.record,
            "field_offset_in_record": self.field_offset_in_record,
            "transport": TransportKindLabel::SimulatorEmulator.as_str(),
            "is_real_hardware": false,
            "baseline_raw": self.baseline_raw,
            "alternate_raw": self.alternate_raw,
            "record_before_hex": self.record_before_hex,
            "record_after_hex": self.record_after_hex,
            "record_restored_hex": self.record_restored_hex,
            "block_sha256_before": self.block_sha256_before,
            "block_sha256_after": self.block_sha256_after,
            "block_sha256_restored": self.block_sha256_restored,
            "changed_block_offsets": self.changed_block_offsets,
            "verification": {
                "ack_received": self.ack_received,
                "ram_readback_matches": self.ram_readback_matches,
                "restored_to_baseline": self.restored_to_baseline,
                "rollback_performed": self.rollback_performed,
                "dsp_effect_verified": false,
                "persisted_verified": false,
                "note": "ACK, RAM readback, measured audio effect and verified EEPROM persistence are distinct states; only ACK/RAM-readback are measured here (emulator)",
            },
            "a1_frames_attributable": self.a1_frames_attributable,
            "result": self.result.as_str(),
            "notes": self.notes,
            "timestamp_utc": self.timestamp_utc,
        })
    }
}

/// Whole-run evidence document.
#[derive(Debug, Clone, PartialEq)]
pub struct RunEvidence {
    /// Schema id (`zac009-h2-evidence-v1`).
    pub schema: String,
    /// Run start timestamp (supplied clock tick).
    pub started_utc: String,
    /// Run finish timestamp (supplied clock tick).
    pub finished_utc: String,
    /// Transport label.
    pub transport: TransportKindLabel,
    /// Baseline backup manifest (see `backup::Backup::to_json`).
    pub backup: Value,
    /// Per-parameter rows.
    pub parameters: Vec<ParameterEvidence>,
    /// Total `A1` frames across the run.
    pub total_a1_frames: usize,
    /// Total `A2` frames across the run.
    pub total_a2_frames: usize,
}

impl RunEvidence {
    /// Render the run document as JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let counts = |f: &dyn Fn(&ParameterEvidence) -> HarnessResult| {
            self.parameters
                .iter()
                .filter(|p| f(p) == HarnessResult::Pass)
                .count()
        };
        json!({
            "schema": self.schema,
            "kind": "h2_offline_write_validation_evidence",
            "status": "OFFLINE_EMULATOR_ONLY",
            "h2_authorized_on_real_hardware": false,
            "real_device_write_guard": "E_H2_NOT_REQUESTED",
            "transport": self.transport.as_str(),
            "is_real_hardware": false,
            "started_utc": self.started_utc,
            "finished_utc": self.finished_utc,
            "backup": self.backup,
            "summary": {
                "parameters_total": self.parameters.len(),
                "pass": counts(&|p| p.result),
                "fail": self.parameters.iter().filter(|p| p.result == HarnessResult::Fail).count(),
                "blocked": self.parameters.iter().filter(|p| p.result == HarnessResult::Blocked).count(),
                "total_a1_frames": self.total_a1_frames,
                "total_a2_frames": self.total_a2_frames,
            },
            "parameters": self.parameters.iter().map(ParameterEvidence::to_json).collect::<Vec<_>>(),
            "notes": [
                "simulator/emulator evidence only; never presented as real-hardware validation",
                "dsp_effect_verified and persisted_verified are always false in this harness",
                "H2 remains NOT_REQUESTED; the Qt bridge guard E_H2_NOT_REQUESTED is unchanged",
            ],
        })
    }
}

/// Lowercase hex for byte slices (re-exported convenience).
#[must_use]
pub fn hex_of(bytes: &[u8]) -> String {
    hex_lower(bytes)
}
