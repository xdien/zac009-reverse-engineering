//! Simulator snapshot capture, canonical digests and read helpers.
//!
//! All reads go through the read-only `Session<SimulatorTransport>`; no write
//! frame is ever sent here. Raw bytes are captured from current simulator live
//! state (Bank03 diagnostic blocks, Bank04 live blocks, G0/G1/G2).

use std::time::{SystemTime, UNIX_EPOCH};

use zac009_core::Session;
use zac009_protocol::BankGroup;
use zac009_simulator::{SimulatorTransport, sha256_hex};

use crate::dto::FixtureInfo;
use crate::dto_ops::{
    BankSnapshotDto, BlockSnapshotDto, GlobalsSnapshotDto, SNAPSHOT_PROTOCOL_VERSION,
    SNAPSHOT_SCHEMA_VERSION, SafetyFlagsDto, SnapshotDigestsDto, SnapshotDto,
};
use crate::error::StudioError;
use crate::mapping::{hex, snapshot_identity};
use crate::messages::{connection_warnings, snapshot_limitations};

/// Bank03 block count (`5`).
pub const BANK03_BLOCKS: usize = 5;
/// Bank03 block size (`288`).
pub const BANK03_BLOCK_SIZE: usize = 288;
/// Bank04 block count (`10`).
pub const BANK04_BLOCKS: usize = 10;
/// Bank04 block size (`296`).
pub const BANK04_BLOCK_SIZE: usize = 296;
/// Combined globals size (`24`).
pub const GLOBALS_SIZE: usize = 24;
/// Session read calls performed for one full snapshot capture (`3 + 5 + 10`).
pub const CAPTURE_READ_CALLS: u64 = 3 + BANK03_BLOCKS as u64 + BANK04_BLOCKS as u64;

/// A captured snapshot plus raw concatenated bank bytes.
#[derive(Debug, Clone)]
pub struct CapturedSnapshot {
    /// Typed snapshot DTO (includes per-block hex/digests).
    pub dto: SnapshotDto,
    /// Concatenated Bank03 bytes (`5 * 288 = 1440`).
    pub bank03: Vec<u8>,
    /// Concatenated Bank04 bytes (`10 * 296 = 2960`).
    pub bank04: Vec<u8>,
    /// Raw G0+G1+G2 bytes (`24`).
    pub globals: Vec<u8>,
    /// Local preset id when this snapshot was loaded from the preset library.
    pub source_preset_id: Option<String>,
}

impl CapturedSnapshot {
    /// Canonical state digest (binds identity/fixtures/raw bytes).
    #[must_use]
    pub fn state_digest(&self) -> String {
        state_digest_hex(
            &self.dto.identity,
            &self.dto.fixture_source,
            &self.dto.fixtures,
            &self.bank03,
            &self.bank04,
            &self.globals,
        )
    }

    /// Canonical snapshot content digest (hex, without `snap_` prefix).
    #[must_use]
    pub fn snapshot_digest(&self) -> String {
        snapshot_digest_hex(
            &self.dto.identity,
            &self.dto.fixture_source,
            &self.dto.fixtures,
            &self.bank03,
            &self.bank04,
            &self.globals,
        )
    }
}

/// Current Unix epoch time in milliseconds (saturating, never panics).
#[must_use]
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Validate an identifier against `[A-Za-z0-9_-]+` with a bounded length.
#[must_use]
pub fn is_safe_id(value: &str, max_len: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_str(out: &mut Vec<u8>, value: &str) {
    let length = u32::try_from(value.len()).unwrap_or(u32::MAX);
    push_u32(out, length);
    out.extend_from_slice(value.as_bytes());
}

fn push_identity_and_provenance(
    out: &mut Vec<u8>,
    identity: &crate::dto_ops::SnapshotIdentityDto,
    fixture_source: &str,
    fixtures: &[FixtureInfo],
    bank03: &[u8],
    bank04: &[u8],
    globals: &[u8],
) {
    push_str(out, &identity.identity);
    push_str(out, &identity.firmware);
    push_str(out, &identity.serial);
    match identity.vendor_id {
        Some(value) => {
            out.push(1);
            out.extend_from_slice(&value.to_le_bytes());
        }
        None => out.push(0),
    }
    match identity.product_id {
        Some(value) => {
            out.push(1);
            out.extend_from_slice(&value.to_le_bytes());
        }
        None => out.push(0),
    }
    push_str(out, fixture_source);
    push_u32(out, u32::try_from(fixtures.len()).unwrap_or(u32::MAX));
    for fixture in fixtures {
        push_str(out, &fixture.name);
        push_str(out, &fixture.sha256);
        push_str(out, &fixture.expected_sha256);
        push_u32(out, u32::try_from(fixture.size).unwrap_or(u32::MAX));
    }
    push_str(out, &hex(bank03));
    push_str(out, &hex(bank04));
    push_str(out, &hex(globals));
}

/// Canonical snapshot content digest hex (no `snap_` prefix).
#[must_use]
pub fn snapshot_digest_hex(
    identity: &crate::dto_ops::SnapshotIdentityDto,
    fixture_source: &str,
    fixtures: &[FixtureInfo],
    bank03: &[u8],
    bank04: &[u8],
    globals: &[u8],
) -> String {
    let mut out = Vec::new();
    out.extend_from_slice(b"zac009-snapshot-v1");
    push_u32(&mut out, SNAPSHOT_SCHEMA_VERSION);
    push_u32(&mut out, SNAPSHOT_PROTOCOL_VERSION);
    push_identity_and_provenance(
        &mut out,
        identity,
        fixture_source,
        fixtures,
        bank03,
        bank04,
        globals,
    );
    sha256_hex(&out)
}

/// Canonical state digest hex (binds session-visible simulator state).
#[must_use]
pub fn state_digest_hex(
    identity: &crate::dto_ops::SnapshotIdentityDto,
    fixture_source: &str,
    fixtures: &[FixtureInfo],
    bank03: &[u8],
    bank04: &[u8],
    globals: &[u8],
) -> String {
    let mut out = Vec::new();
    out.extend_from_slice(b"zac009-state-v1");
    push_identity_and_provenance(
        &mut out,
        identity,
        fixture_source,
        fixtures,
        bank03,
        bank04,
        globals,
    );
    sha256_hex(&out)
}

/// Canonical session-binding digest for a session identity.
#[must_use]
pub fn session_digest_hex(identity: &zac009_core::SessionIdentity) -> String {
    let mut out = Vec::new();
    out.extend_from_slice(b"zac009-session-v1");
    out.extend_from_slice(&identity.session_id.raw().to_le_bytes());
    out.push(identity.address);
    push_str(&mut out, &identity.firmware_version);
    if let Some(vendor) = identity.device.vendor_id {
        out.push(1);
        out.extend_from_slice(&vendor.to_le_bytes());
    } else {
        out.push(0);
    }
    if let Some(product) = identity.device.product_id {
        out.push(1);
        out.extend_from_slice(&product.to_le_bytes());
    } else {
        out.push(0);
    }
    push_str(&mut out, identity.device.serial.as_deref().unwrap_or(""));
    push_str(&mut out, identity.device.firmware.as_deref().unwrap_or(""));
    sha256_hex(&out)
}

fn build_bank_snapshot(
    group_byte: u8,
    expected_block_size: usize,
    blocks: Vec<(u8, Vec<u8>)>,
) -> Result<(BankSnapshotDto, Vec<u8>), StudioError> {
    let mut all = Vec::new();
    let mut block_dtos = Vec::with_capacity(blocks.len());
    for (block, bytes) in blocks {
        if bytes.len() != expected_block_size {
            return Err(StudioError::new(
                "snapshot_capture_failed",
                format!(
                    "Simulator returned a {}-byte group 0x{group_byte:02x} block {block}; expected {expected_block_size} bytes.",
                    bytes.len()
                ),
            )
            .with_details(serde_json::json!({
                "scope": "snapshot",
                "reason": "unexpected_block_size",
                "group": group_byte,
                "block": block,
            })));
        }
        all.extend_from_slice(&bytes);
        block_dtos.push(BlockSnapshotDto {
            block,
            size: bytes.len(),
            sha256: sha256_hex(&bytes),
            raw_hex: hex(&bytes),
        });
    }
    let dto = BankSnapshotDto {
        group: group_byte,
        size: all.len(),
        sha256: sha256_hex(&all),
        blocks: block_dtos,
    };
    Ok((dto, all))
}

/// Read current simulator Bank04 blocks through the read-only session.
///
/// # Errors
///
/// Returns a structured session/decode error on read failure or wrong size.
pub fn read_bank04_blocks(
    session: &mut Session<SimulatorTransport>,
) -> Result<Vec<(u8, Vec<u8>)>, StudioError> {
    let mut blocks = Vec::with_capacity(BANK04_BLOCKS);
    for block in 0_u8..u8::try_from(BANK04_BLOCKS).unwrap_or(u8::MAX) {
        let data = session
            .read_block(BankGroup::Bank4, block)
            .map_err(|error| StudioError::session_error("snapshot_capture_failed", &error))?;
        if data.bytes.len() != BANK04_BLOCK_SIZE {
            return Err(StudioError::new(
                "snapshot_capture_failed",
                format!(
                    "Simulator returned a {}-byte Bank04 block {block}; expected {BANK04_BLOCK_SIZE} bytes.",
                    data.bytes.len()
                ),
            )
            .with_details(serde_json::json!({
                "scope": "snapshot",
                "reason": "unexpected_block_size",
                "group": 4,
                "block": block,
            })));
        }
        blocks.push((block, data.bytes));
    }
    Ok(blocks)
}

/// Read concatenated Bank04 bytes through the read-only session.
///
/// # Errors
///
/// Returns a structured session/decode error on read failure.
pub fn read_bank04_bytes(
    session: &mut Session<SimulatorTransport>,
) -> Result<Vec<u8>, StudioError> {
    let blocks = read_bank04_blocks(session)?;
    let mut out = Vec::with_capacity(BANK04_BLOCKS * BANK04_BLOCK_SIZE);
    for (_, bytes) in blocks {
        out.extend_from_slice(&bytes);
    }
    Ok(out)
}

/// Capture current simulator state via read-only session reads.
///
/// # Errors
///
/// Returns `snapshot_capture_failed` structured errors on session/read/size
/// failures. Never panics and never includes host paths.
pub fn capture_snapshot(
    session: &mut Session<SimulatorTransport>,
    fixtures: &[FixtureInfo],
    fixture_source: &str,
) -> Result<CapturedSnapshot, StudioError> {
    let identity = snapshot_identity(session);

    let mut globals = Vec::with_capacity(GLOBALS_SIZE);
    for global_index in [
        zac009_protocol::GlobalIndex::G0,
        zac009_protocol::GlobalIndex::G1,
        zac009_protocol::GlobalIndex::G2,
    ] {
        let global = session
            .read_global(global_index)
            .map_err(|error| StudioError::session_error("snapshot_capture_failed", &error))?;
        if global.bytes.len() != 8 {
            return Err(StudioError::new(
                "snapshot_capture_failed",
                "Simulator returned an invalid global block size.",
            )
            .with_details(serde_json::json!({
                "scope": "snapshot",
                "reason": "unexpected_global_size",
            })));
        }
        globals.extend_from_slice(&global.bytes);
    }

    let mut bank03_blocks = Vec::with_capacity(BANK03_BLOCKS);
    for block in 0_u8..u8::try_from(BANK03_BLOCKS).unwrap_or(u8::MAX) {
        let data = session
            .read_block(BankGroup::Bank3, block)
            .map_err(|error| StudioError::session_error("snapshot_capture_failed", &error))?;
        if data.bytes.len() != BANK03_BLOCK_SIZE {
            return Err(StudioError::new(
                "snapshot_capture_failed",
                format!(
                    "Simulator returned a {}-byte Bank03 block {block}; expected {BANK03_BLOCK_SIZE} bytes.",
                    data.bytes.len()
                ),
            )
            .with_details(serde_json::json!({
                "scope": "snapshot",
                "reason": "unexpected_block_size",
                "group": 3,
                "block": block,
            })));
        }
        bank03_blocks.push((block, data.bytes));
    }
    let (bank03, bank03_bytes) = build_bank_snapshot(
        BankGroup::Bank3.wire_byte(),
        BANK03_BLOCK_SIZE,
        bank03_blocks,
    )?;

    let bank04_blocks = read_bank04_blocks(session)?;
    let (bank04, bank04_bytes) = build_bank_snapshot(
        BankGroup::Bank4.wire_byte(),
        BANK04_BLOCK_SIZE,
        bank04_blocks,
    )?;

    let globals_sha256 = sha256_hex(&globals);
    let snapshot_digest = snapshot_digest_hex(
        &identity,
        fixture_source,
        fixtures,
        &bank03_bytes,
        &bank04_bytes,
        &globals,
    );
    let snapshot_id = format!("snap_{snapshot_digest}");
    let dto = SnapshotDto {
        ok: true,
        simulated: true,
        transport: "simulator".to_owned(),
        snapshot_id,
        captured_at: now_ms(),
        source: "simulator".to_owned(),
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        protocol_version: SNAPSHOT_PROTOCOL_VERSION,
        fixture_source: fixture_source.to_owned(),
        identity,
        fixtures: fixtures.to_vec(),
        digests: SnapshotDigestsDto {
            bank03_sha256: bank03.sha256.clone(),
            bank04_sha256: bank04.sha256.clone(),
            globals_sha256: globals_sha256.clone(),
            snapshot_digest,
        },
        bank03,
        bank04,
        globals: GlobalsSnapshotDto {
            source: "simulator-default".to_owned(),
            not_device_capture: true,
            raw_hex: hex(&globals),
            size: globals.len(),
            sha256: globals_sha256,
        },
        warnings: connection_warnings(),
        limitations: snapshot_limitations(),
        verification: SafetyFlagsDto::none(),
    };
    Ok(CapturedSnapshot {
        dto,
        bank03: bank03_bytes,
        bank04: bank04_bytes,
        globals,
        source_preset_id: None,
    })
}

/// Decode and integrity-check a `BankSnapshotDto` into concatenated raw bytes.
///
/// # Errors
///
/// Returns a static reason label when the block count, order, sizes, hex or
/// SHA-256 digests do not match the expected geometry/integrity.
pub fn decode_bank_snapshot(
    bank: &BankSnapshotDto,
    expected_group: u8,
    expected_blocks: usize,
    expected_block_size: usize,
) -> Result<Vec<u8>, &'static str> {
    if bank.group != expected_group {
        return Err("unexpected_group");
    }
    if bank.blocks.len() != expected_blocks {
        return Err("unexpected_block_count");
    }
    let mut all = Vec::with_capacity(expected_blocks * expected_block_size);
    for (index, block) in bank.blocks.iter().enumerate() {
        if usize::from(block.block) != index {
            return Err("unexpected_block_order");
        }
        if block.size != expected_block_size {
            return Err("unexpected_block_size");
        }
        let Some(bytes) = crate::mapping::decode_hex(&block.raw_hex) else {
            return Err("invalid_block_hex");
        };
        if bytes.len() != expected_block_size {
            return Err("unexpected_block_size");
        }
        if sha256_hex(&bytes) != block.sha256 {
            return Err("block_sha256_mismatch");
        }
        all.extend_from_slice(&bytes);
    }
    if bank.size != expected_blocks * expected_block_size {
        return Err("unexpected_bank_size");
    }
    if sha256_hex(&all) != bank.sha256 {
        return Err("bank_sha256_mismatch");
    }
    Ok(all)
}

/// Decode and integrity-check a `GlobalsSnapshotDto` into raw bytes.
///
/// # Errors
///
/// Returns a static reason label when size, hex or SHA-256 do not match.
pub fn decode_globals_snapshot(globals: &GlobalsSnapshotDto) -> Result<Vec<u8>, &'static str> {
    if globals.size != GLOBALS_SIZE {
        return Err("unexpected_globals_size");
    }
    let Some(bytes) = crate::mapping::decode_hex(&globals.raw_hex) else {
        return Err("invalid_globals_hex");
    };
    if bytes.len() != GLOBALS_SIZE {
        return Err("unexpected_globals_size");
    }
    if sha256_hex(&bytes) != globals.sha256 {
        return Err("globals_sha256_mismatch");
    }
    Ok(bytes)
}
