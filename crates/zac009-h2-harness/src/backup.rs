//! Deterministic baseline backup model.
//!
//! A baseline is captured from read-only snapshots over the emulator
//! session: all 10 Bank04 blocks (296 B each) plus the 24-byte globals
//! blob (G0+G1+G2, read-only — backed up, never written). Per-block and
//! whole-device SHA-256 digests plus metadata make the backup a
//! byte-exact restore oracle. It can be persisted to a working output
//! directory as a single manifest JSON ([`Backup::to_json`]) that a
//! future owner-authorized hardware run could reuse as its pre-write
//! baseline record (same schema, different transport label).

use serde_json::{Value, json};
use zac009_core::BlockSnapshot;
use zac009_protocol::{BankGroup, GlobalIndex};
use zac009_simulator::sha256_hex;

use crate::runner::EmulatorSession;

/// One backed-up Bank04 block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupBlock {
    /// Internal Bank04 block index `0..=9`.
    pub block: u8,
    /// Public channel label (`H1`..=`H10`).
    pub channel: String,
    /// Raw 296 block bytes.
    pub bytes: Vec<u8>,
    /// Lowercase hex SHA-256 of `bytes`.
    pub sha256: String,
}

/// Whole-device baseline backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    /// Backed-up Bank04 blocks in index order.
    pub bank04: Vec<BackupBlock>,
    /// Globals blob (G0||G1||G2, 24 bytes).
    pub globals: [u8; 24],
    /// Lowercase hex SHA-256 of the concatenated Bank04 blocks.
    pub bank04_sha256: String,
    /// Lowercase hex SHA-256 of the globals blob.
    pub globals_sha256: String,
    /// Lowercase hex SHA-256 of Bank04||globals (whole-device digest).
    pub whole_sha256: String,
    /// Firmware version observed at capture (`MLPH-EV1.03`).
    pub firmware_version: String,
    /// Transport-reported simulator serial marker.
    pub serial: Option<String>,
}

impl Backup {
    /// Build a backup from captured block bytes + globals.
    #[must_use]
    pub fn from_parts(
        bank04: Vec<BackupBlock>,
        globals: [u8; 24],
        firmware_version: String,
        serial: Option<String>,
    ) -> Self {
        let mut concat = Vec::with_capacity(bank04.len() * 296);
        for block in &bank04 {
            concat.extend_from_slice(&block.bytes);
        }
        let bank04_sha256 = sha256_hex(&concat);
        let globals_sha256 = sha256_hex(&globals);
        let mut whole = concat;
        whole.extend_from_slice(&globals);
        let whole_sha256 = sha256_hex(&whole);
        Self {
            bank04,
            globals,
            bank04_sha256,
            globals_sha256,
            whole_sha256,
            firmware_version,
            serial,
        }
    }

    /// Backup block by internal index.
    #[must_use]
    pub fn block(&self, block: u8) -> Option<&BackupBlock> {
        self.bank04.iter().find(|b| b.block == block)
    }

    /// Block snapshot oracle for core restore planning.
    pub fn snapshot(&self, block: u8) -> Option<BlockSnapshot> {
        let entry = self.block(block)?;
        BlockSnapshot::new(
            1,
            zac009_transport::DeviceIdentity {
                vendor_id: Some(zac009_simulator::SIMULATOR_VENDOR_ID),
                product_id: Some(zac009_simulator::SIMULATOR_PRODUCT_ID),
                serial: self.serial.clone(),
                firmware: Some(self.firmware_version.clone()),
            },
            self.firmware_version.clone(),
            BankGroup::Bank4,
            block,
            entry.bytes.clone(),
            None,
        )
        .ok()
    }

    /// Render the backup manifest as JSON (persistable evidence).
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "schema": "zac009-h2-backup-v1",
            "kind": "baseline_backup",
            "transport": "simulator_emulator",
            "is_real_hardware": false,
            "firmware_version": self.firmware_version,
            "serial": self.serial,
            "bank04_sha256": self.bank04_sha256,
            "globals_sha256": self.globals_sha256,
            "whole_device_sha256": self.whole_sha256,
            "globals_hex": hex_lower(&self.globals),
            "blocks": self.bank04.iter().map(|b| json!({
                "block": b.block,
                "channel": b.channel,
                "size": b.bytes.len(),
                "sha256": b.sha256,
                "bytes_hex": hex_lower(&b.bytes),
            })).collect::<Vec<_>>(),
            "notes": [
                "read-only capture of simulator/emulator state; globals are backed up but never written",
                "ACK/RAM-readback/DSP-effect/EEPROM-persistence are distinct states; none is claimed here",
            ],
        })
    }
}

/// Capture the deterministic baseline backup from an emulator session.
pub fn capture_backup(session: &mut EmulatorSession) -> Result<Backup, String> {
    let serial = session.device_identity().serial.clone();
    let firmware = session
        .firmware_version()
        .unwrap_or("MLPH-EV1.03")
        .to_owned();
    let mut blocks = Vec::with_capacity(10);
    for block in 0_u8..10 {
        let read = session
            .read_block(BankGroup::Bank4, block)
            .map_err(|e| format!("backup read block {block} failed: {e}"))?;
        let channel = zac009_core::ChannelId::new(block + 1)
            .map_or_else(|_| format!("block{block}"), |ch| ch.label().to_owned());
        blocks.push(BackupBlock {
            block,
            channel,
            sha256: sha256_hex(&read.bytes),
            bytes: read.bytes,
        });
    }
    let mut globals = [0_u8; 24];
    for (slot, index) in [GlobalIndex::G0, GlobalIndex::G1, GlobalIndex::G2]
        .into_iter()
        .enumerate()
    {
        let data = session
            .read_global(index)
            .map_err(|e| format!("backup read global {index:?} failed: {e}"))?;
        globals[slot * 8..slot * 8 + 8].copy_from_slice(&data.bytes);
    }
    Ok(Backup::from_parts(blocks, globals, firmware, serial))
}

/// Alias used in the deliverables wording ("deterministic baseline backup").
pub type BaselineBackup = Backup;

/// Lowercase hex encoding helper.
#[must_use]
pub fn hex_lower(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
