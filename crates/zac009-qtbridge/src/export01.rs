//! Q1-01 read-only H1 export foundation: the verified 15-block set.
//!
//! The block list is the repository's verified export list (Python
//! `zac009.export.export_banks` over `zac009.client.BANKS`, tracked in
//! `python-zac009/export-01/manifest.json`): group `0x03` blocks `0..=4`
//! (288 bytes each, live RAM base `0x20000806`) and group `0x04` blocks
//! `0..=9` (296 bytes each, live RAM base `0x20000DA6`). Slot 0 only. This
//! module never infers additional blocks and never synthesises missing
//! data: a failed read becomes an explicit `failed`/`not_attempted` row.

use serde_json::{Value, json};
use zac009_core::ChannelId;
use zac009_core::session::Session;
use zac009_protocol::BankGroup;
use zac009_transport::Transport;

/// Live RAM base address of group 0x03 (verified, `client.BANKS`).
pub const GROUP3_LIVE_BASE: u32 = 0x2000_0806;
/// Live RAM base address of group 0x04 (verified, `client.BANKS`).
pub const GROUP4_LIVE_BASE: u32 = 0x2000_0DA6;
/// Export schema version emitted as `export_schema_version`.
pub const EXPORT_SCHEMA_VERSION: u32 = 1;

/// One entry of the verified 15-block export list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportBlockSpec {
    /// Wire bank group (`Bank3` = 0x03, `Bank4` = 0x04).
    pub group: BankGroup,
    /// Block index inside the group.
    pub index: u8,
    /// Expected payload size in bytes.
    pub size: usize,
    /// Live RAM address of this block (base + index * size).
    pub live_ram_address: u32,
}

/// The verified 15-block H1 export list, in export order (group 3 blocks
/// 0..=4, then group 4 blocks 0..=9). Mirrors `export_banks` exactly.
#[must_use]
pub fn verified_export_blocks() -> Vec<ExportBlockSpec> {
    const GROUP3: [(u8, usize); 5] = [(0, 288), (1, 288), (2, 288), (3, 288), (4, 288)];
    const GROUP4: [(u8, usize); 10] = [
        (0, 296),
        (1, 296),
        (2, 296),
        (3, 296),
        (4, 296),
        (5, 296),
        (6, 296),
        (7, 296),
        (8, 296),
        (9, 296),
    ];
    let mut out = Vec::with_capacity(15);
    for (index, size) in GROUP3 {
        out.push(ExportBlockSpec {
            group: BankGroup::Bank3,
            index,
            size,
            live_ram_address: GROUP3_LIVE_BASE + u32::from(index) * size as u32,
        });
    }
    for (index, size) in GROUP4 {
        out.push(ExportBlockSpec {
            group: BankGroup::Bank4,
            index,
            size,
            live_ram_address: GROUP4_LIVE_BASE + u32::from(index) * size as u32,
        });
    }
    out
}

/// Lowercase hex encoding of raw bytes.
#[must_use]
pub fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 0x0F)] as char);
    }
    out
}

/// RFC3339-style UTC timestamp from unix milliseconds (no external crate).
#[must_use]
pub fn format_unix_ms_utc(unix_ms: u64) -> String {
    let total_seconds = unix_ms / 1000;
    let days = (total_seconds / 86_400) as i64;
    let secs_of_day = total_seconds % 86_400;
    let (hour, minute, second) = (
        secs_of_day / 3600,
        (secs_of_day % 3600) / 60,
        secs_of_day % 60,
    );
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z",
        unix_ms % 1000
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    // Howard Hinnant's civil-from-days algorithm (public domain formula).
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// Read all 15 verified blocks coherently from a live (read-only) session.
///
/// Semantics mirror Python `export_banks`: one version read first, then
/// blocks in list order; the first failure stops the sweep and remaining
/// blocks are recorded as `not_attempted`. Successful blocks are kept
/// verbatim (raw bytes + per-block SHA-256); nothing is synthesised.
///
/// Returns `(blocks_json, channels_json, complete, version_status,
/// version_ascii)`. `channels_json` is populated from the group-4 blocks
/// that were actually read (empty when none were).
pub fn read_verified_export<T: Transport>(
    session: &mut Session<T>,
    firmware: &str,
    mode: &str,
    source: &str,
    snapshot_generation: u64,
    started_unix_ms: u64,
    decode_channel: &dyn Fn(ChannelId, &[u8]) -> Value,
) -> (Vec<Value>, Vec<Value>, bool, Value, String) {
    let specs = verified_export_blocks();
    let mut blocks: Vec<Value> = Vec::with_capacity(specs.len());
    let mut channels: Vec<Value> = Vec::new();
    let mut stopped = false;
    let mut aggregate = Vec::new();

    let (version_status, version_ascii) = match session.read_version() {
        Ok(bytes) => (
            json!({"status": "ok", "ascii": String::from_utf8_lossy(&bytes).into_owned()}),
            String::from_utf8_lossy(&bytes).into_owned(),
        ),
        Err(error) => {
            stopped = true;
            (
                json!({"status": "failed", "error": error.to_string()}),
                String::new(),
            )
        }
    };

    for spec in &specs {
        let group_name = format!("{:02x}", spec.group.wire_byte());
        let mut row = json!({
            "bank_group": group_name,
            "bank": spec.group.wire_byte(),
            "index": spec.index,
            "block": spec.index,
            "expected_size": spec.size,
            "live_ram_address": spec.live_ram_address,
            "channel": if spec.group == BankGroup::Bank4 {
                ChannelId::new(spec.index + 1).ok().map(|c| c.label().to_owned())
            } else { None },
            "actual_size": 0,
            "sha256": null,
            "hex": null,
            "status": "not_attempted",
        });
        if stopped {
            row["reason"] = json!("stopped at prior failure");
            blocks.push(row);
            continue;
        }
        match session.read_block(spec.group, spec.index) {
            Ok(read) if read.bytes.len() == spec.size => {
                let sha = zac009_simulator::sha256_hex(&read.bytes);
                row["status"] = json!("ok");
                row["actual_size"] = json!(read.bytes.len());
                row["sha256"] = json!(sha);
                row["hex"] = json!(hex_lower(&read.bytes));
                aggregate.extend_from_slice(&read.bytes);
                if spec.group == BankGroup::Bank4 {
                    if let Ok(channel) = ChannelId::new(spec.index + 1) {
                        channels.push(decode_channel(channel, &read.bytes));
                    }
                }
            }
            Ok(read) => {
                row["status"] = json!("failed");
                row["error"] = json!(format!(
                    "invalid block payload size {} (expected {})",
                    read.bytes.len(),
                    spec.size
                ));
                row["actual_size"] = json!(read.bytes.len());
                stopped = true;
            }
            Err(error) => {
                row["status"] = json!("failed");
                row["error"] = json!(error.to_string());
                stopped = true;
            }
        }
        blocks.push(row);
    }

    let complete = !stopped && blocks.iter().all(|b| b["status"] == "ok");
    let _ = (firmware, mode, source, snapshot_generation, started_unix_ms);
    (blocks, channels, complete, version_status, version_ascii)
}

/// Build the H1 export JSON document (schema v1) from a coherent read.
#[allow(clippy::too_many_arguments)] // wire-document builder; fields map 1:1 to JSON keys
pub fn export_document(
    mode: &str,
    simulated: bool,
    source: &str,
    firmware: Option<&str>,
    snapshot_generation: u64,
    started_unix_ms: u64,
    finished_unix_ms: u64,
    blocks: Vec<Value>,
    channels: Vec<Value>,
    complete: bool,
    version_status: Value,
    version_ascii: &str,
) -> Value {
    let ok_count = blocks.iter().filter(|b| b["status"] == "ok").count();
    let status = if complete {
        "complete"
    } else if ok_count == 0 {
        "invalid"
    } else {
        "partial"
    };
    json!({
        "export_schema_version": EXPORT_SCHEMA_VERSION,
        "schema": "zac009-h1-export-v1",
        "kind": "read_only_h1_export",
        "status": status,
        "complete": complete,
        "mode": mode,
        "simulated": simulated,
        "source": source,
        "firmware": firmware,
        "firmware_version_ascii": version_ascii,
        "version_read": version_status,
        "slot": 0,
        "snapshot_generation": snapshot_generation,
        "started_utc": format_unix_ms_utc(started_unix_ms),
        "finished_utc": format_unix_ms_utc(finished_unix_ms),
        "started_unix_ms": started_unix_ms,
        "finished_unix_ms": finished_unix_ms,
        "blocks_total": blocks.len(),
        "blocks_ok": ok_count,
        "blocks": blocks,
        "channels": channels,
        "read_only": true,
        "write_policy": "read_only",
        "evidence": {
            "ack_verified": false,
            "ram_readback_verified": complete,
            "dsp_effect_verified": false,
            "persisted_verified": false,
        },
        "notes": [
            "verified 15-block list: group 0x03 blocks 0..=4 (288 B) + group 0x04 blocks 0..=9 (296 B), slot 0 (python-zac009 export_banks / export-01 manifest)",
            "missing/failed blocks are explicit failed/not_attempted rows with no hex and no sha256; data is never synthesised",
            "channel response traces are the nominal model (measured=false); see q1-01-audit-response.md",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_list_is_exactly_the_15_export_blocks() {
        let specs = verified_export_blocks();
        assert_eq!(specs.len(), 15);
        for (position, spec) in specs.iter().enumerate() {
            if position < 5 {
                assert_eq!(spec.group, BankGroup::Bank3);
                assert_eq!(spec.index, position as u8);
                assert_eq!(spec.size, 288);
                assert_eq!(
                    spec.live_ram_address,
                    GROUP3_LIVE_BASE + 288 * position as u32
                );
            } else {
                assert_eq!(spec.group, BankGroup::Bank4);
                assert_eq!(spec.index, (position - 5) as u8);
                assert_eq!(spec.size, 296);
                assert_eq!(
                    spec.live_ram_address,
                    GROUP4_LIVE_BASE + 296 * (position - 5) as u32
                );
            }
        }
        // Independently known anchors from export-01/manifest.json.
        assert_eq!(specs[0].live_ram_address, 0x2000_0806);
        assert_eq!(specs[5].live_ram_address, 0x2000_0DA6);
        assert_eq!(specs[14].live_ram_address, 0x2000_180E);
    }

    #[test]
    fn timestamp_formatting_matches_known_epochs() {
        assert_eq!(format_unix_ms_utc(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            format_unix_ms_utc(1_700_000_000_000),
            "2023-11-14T22:13:20.000Z"
        );
        assert_eq!(
            format_unix_ms_utc(1_700_000_000_123),
            "2023-11-14T22:13:20.123Z"
        );
    }
}
