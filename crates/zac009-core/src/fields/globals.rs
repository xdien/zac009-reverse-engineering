//! Globals G0/G1/G2 (three 8-byte blocks, 24-byte combined blob).
//!
//! Decode and RMW patch helpers mirror `zac009_sdk.globals` while preserving
//! the conservative Core evidence labels:
//!
//! * `G0[0]` source/mode meaning is `UNKNOWN` (no source-name mapping).
//! * `G0[2]` flags are `VERIFIED_STATIC` (`bit0` boot/ready, `bit1` peer status).
//! * `G1[0..1]` master volume is `VERIFIED_RUNTIME` on H8 only for raw
//!   `48..=66`; the `raw - 66` dB value is an approximation and the whole
//!   range is not verified.
//! * `G1[6]` gate is `VERIFIED_STATIC`.
//! * Unknown bytes are `UNKNOWN` and preserved by field patches.
//!
//! Core SDK v0.1 exposes no device global-write path; these are pure codecs.

use crate::error::CoreError;
use crate::evidence::{FieldEvidence, LegacyConfidence, evidence_of};
use crate::util::{read_u16_le, require_int_range, write_u16_le};

/// Size of G0 in bytes.
pub const G0_SIZE: usize = 8;
/// Size of G1 in bytes.
pub const G1_SIZE: usize = 8;
/// Size of G2 in bytes.
pub const G2_SIZE: usize = 8;
/// Combined G0+G1+G2 blob size.
pub const GLOBALS_SIZE: usize = 24;

/// Lower bound of the TEST-009 verified master-volume window.
pub const G1_MASTER_VOLUME_RAW_MIN: u32 = 48;
/// Upper bound of the TEST-009 verified master-volume window.
pub const G1_MASTER_VOLUME_RAW_MAX: u32 = 66;
/// Reference raw value (`66` ~= `0 dB`).
pub const G1_MASTER_VOLUME_REFERENCE_RAW: i32 = 66;
/// Core SDK v0.1 exposes no device global-write path.
pub const GLOBAL_DEVICE_WRITES_SUPPORTED: bool = false;

/// G0 byte 0 (source/mode candidate): legacy metadata is `verified-static`
/// for the mode index, but the official source label mapping is `UNKNOWN`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct G0ModeState {
    /// Raw byte.
    pub raw: u8,
    /// Legacy confidence from the parameter map (`verified-static`).
    pub legacy_confidence: LegacyConfidence,
    /// Core evidence (`UNKNOWN` for the source label).
    pub evidence: &'static FieldEvidence,
    /// Conservative label (always `UNKNOWN`; never a source name).
    pub label: &'static str,
    /// Official source name (always `None`).
    pub source_name: Option<&'static str>,
}

/// Unknown single-byte global field state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownByteState {
    /// Raw byte.
    pub raw: u8,
    /// Legacy confidence (`unverified-data`).
    pub legacy_confidence: LegacyConfidence,
    /// Core evidence (`UNKNOWN`).
    pub evidence: &'static FieldEvidence,
}

/// G0 byte 2 flags state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct G0FlagsState {
    /// Raw byte.
    pub raw: u8,
    /// Bit 0 boot/ready flag.
    pub boot_ready_bit0: bool,
    /// Bit 1 peer status mirror.
    pub peer_status_bit1: bool,
    /// Legacy confidence (`verified-static`).
    pub legacy_confidence: LegacyConfidence,
    /// Core evidence (`VERIFIED_STATIC`).
    pub evidence: &'static FieldEvidence,
}

/// Decoded G0 (8 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct G0State {
    /// Exact 8-byte raw block.
    pub raw: [u8; 8],
    /// Byte 0 source/mode candidate (label UNKNOWN).
    pub mode: G0ModeState,
    /// Byte 1 unknown.
    pub unknown1: UnknownByteState,
    /// Byte 2 flags.
    pub flags: G0FlagsState,
    /// Byte 3 unknown.
    pub field3: UnknownByteState,
    /// Bytes 4..7 preserved unknown.
    pub reserved4_7: [u8; 4],
    /// Evidence for the reserved bytes (`UNKNOWN`).
    pub reserved4_7_evidence: &'static FieldEvidence,
}

/// G1 master-volume (bytes 0..1) state.
#[derive(Debug, Clone, PartialEq)]
pub struct G1LevelState {
    /// Raw u16 LE value.
    pub raw: u16,
    /// Panel level physical candidate (`raw` as float, per `globals.py`).
    pub panel_level: f64,
    /// `raw - 66` dB approximation (TEST-009 on H8).
    pub gain_db_approximation: i32,
    /// True only inside the TEST-009 verified window `48..=66`.
    pub in_runtime_verified_window: bool,
    /// Legacy confidence (`unverified-peer`).
    pub legacy_confidence: LegacyConfidence,
    /// Core evidence (`VERIFIED_RUNTIME` for the H8 window only).
    pub evidence: &'static FieldEvidence,
}

/// G1 byte 6 gate state (`VERIFIED_STATIC`, never write it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct G1GateState {
    /// Raw byte.
    pub raw: u8,
    /// True when nonzero (gate open).
    pub open: bool,
    /// Legacy confidence (`verified-static`).
    pub legacy_confidence: LegacyConfidence,
    /// Core evidence (`VERIFIED_STATIC`).
    pub evidence: &'static FieldEvidence,
}

/// Decoded G1 (8 bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct G1State {
    /// Exact 8-byte raw block.
    pub raw: [u8; 8],
    /// Bytes 0..1 master volume.
    pub level: G1LevelState,
    /// Byte 2 unknown.
    pub unknown2: UnknownByteState,
    /// Bytes 3..4 preserved unknown.
    pub unknown3_4: [u8; 2],
    /// Evidence for `unknown3_4` (`UNKNOWN`).
    pub unknown3_4_evidence: &'static FieldEvidence,
    /// Byte 5 unknown.
    pub unknown5: UnknownByteState,
    /// Byte 6 gate.
    pub gate: G1GateState,
    /// Byte 7 unknown.
    pub unknown7: UnknownByteState,
}

/// Decoded G2 (8 bytes, opaque unknown block).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct G2State {
    /// Exact 8-byte raw block.
    pub raw: [u8; 8],
    /// Core evidence (`UNKNOWN`).
    pub evidence: &'static FieldEvidence,
}

/// Decoded 24-byte globals blob.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalsState {
    /// Exact 24-byte raw blob.
    pub raw: [u8; 24],
    /// Decoded G0.
    pub g0: G0State,
    /// Decoded G1.
    pub g1: G1State,
    /// Decoded G2.
    pub g2: G2State,
}

fn check8(data: &[u8], name: &'static str) -> Result<[u8; 8], CoreError> {
    data.try_into().map_err(|_| CoreError::InvalidLength {
        expected: name,
        actual: data.len(),
    })
}

/// Decode an 8-byte G0 block.
pub fn decode_g0(data: &[u8]) -> Result<G0State, CoreError> {
    let raw = check8(data, "8-byte G0 block")?;
    let mode_evidence = evidence_of("source.g0_0")?;
    let flags_evidence = evidence_of("source.g0_flags")?;
    let unknown_evidence = evidence_of("globals.g0_unknown")?;
    Ok(G0State {
        raw,
        mode: G0ModeState {
            raw: raw[0],
            legacy_confidence: LegacyConfidence::VerifiedStatic,
            evidence: mode_evidence,
            label: "UNKNOWN",
            source_name: None,
        },
        unknown1: UnknownByteState {
            raw: raw[1],
            legacy_confidence: LegacyConfidence::UnverifiedData,
            evidence: unknown_evidence,
        },
        flags: G0FlagsState {
            raw: raw[2],
            boot_ready_bit0: raw[2] & 0x01 != 0,
            peer_status_bit1: raw[2] & 0x02 != 0,
            legacy_confidence: LegacyConfidence::VerifiedStatic,
            evidence: flags_evidence,
        },
        field3: UnknownByteState {
            raw: raw[3],
            legacy_confidence: LegacyConfidence::UnverifiedData,
            evidence: unknown_evidence,
        },
        reserved4_7: [raw[4], raw[5], raw[6], raw[7]],
        reserved4_7_evidence: unknown_evidence,
    })
}

/// Decode an 8-byte G1 block.
pub fn decode_g1(data: &[u8]) -> Result<G1State, CoreError> {
    let raw = check8(data, "8-byte G1 block")?;
    let level_evidence = evidence_of("master_volume")?;
    let unknown_evidence = evidence_of("globals.g1_unknown")?;
    let gate_evidence = evidence_of("globals.g1_gate")?;
    let level_raw = read_u16_le(&raw, 0);
    Ok(G1State {
        raw,
        level: G1LevelState {
            raw: level_raw,
            panel_level: f64::from(level_raw),
            gain_db_approximation: i32::from(level_raw) - G1_MASTER_VOLUME_REFERENCE_RAW,
            in_runtime_verified_window: (G1_MASTER_VOLUME_RAW_MIN..=G1_MASTER_VOLUME_RAW_MAX)
                .contains(&u32::from(level_raw)),
            legacy_confidence: LegacyConfidence::UnverifiedPeer,
            evidence: level_evidence,
        },
        unknown2: UnknownByteState {
            raw: raw[2],
            legacy_confidence: LegacyConfidence::UnverifiedData,
            evidence: unknown_evidence,
        },
        unknown3_4: [raw[3], raw[4]],
        unknown3_4_evidence: unknown_evidence,
        unknown5: UnknownByteState {
            raw: raw[5],
            legacy_confidence: LegacyConfidence::UnverifiedData,
            evidence: unknown_evidence,
        },
        gate: G1GateState {
            raw: raw[6],
            open: raw[6] != 0,
            legacy_confidence: LegacyConfidence::VerifiedStatic,
            evidence: gate_evidence,
        },
        unknown7: UnknownByteState {
            raw: raw[7],
            legacy_confidence: LegacyConfidence::UnverifiedData,
            evidence: unknown_evidence,
        },
    })
}

/// Decode an 8-byte G2 block (opaque, UNKNOWN).
pub fn decode_g2(data: &[u8]) -> Result<G2State, CoreError> {
    let raw = check8(data, "8-byte G2 block")?;
    let g2_evidence = evidence_of("globals.g2")?;
    Ok(G2State {
        raw,
        evidence: g2_evidence,
    })
}

/// Decode the combined 24-byte G0+G1+G2 blob.
pub fn decode_globals(raw24: &[u8]) -> Result<GlobalsState, CoreError> {
    let raw: [u8; 24] = raw24.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "24-byte globals blob (G0+G1+G2)",
        actual: raw24.len(),
    })?;
    Ok(GlobalsState {
        raw,
        g0: decode_g0(&raw[0..8])?,
        g1: decode_g1(&raw[8..16])?,
        g2: decode_g2(&raw[16..24])?,
    })
}

/// Patchable G0 fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum G0Field {
    /// Byte 0 mode value (range `0..=5`).
    Mode,
    /// Byte 2 flags bitmap.
    Flags,
    /// Byte 3 unknown field accepted by the Python codec.
    Field3,
}

impl G0Field {
    /// Parse a Python-compatible field name.
    pub fn parse(field: &str) -> Result<Self, CoreError> {
        match field {
            "mode" => Ok(Self::Mode),
            "flags" => Ok(Self::Flags),
            "field3" => Ok(Self::Field3),
            "unknown1" | "reserved4_7" => Err(CoreError::UnsupportedField(field.to_owned())),
            other => Err(CoreError::UnknownField(other.to_owned())),
        }
    }

    /// Canonical field name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mode => "mode",
            Self::Flags => "flags",
            Self::Field3 => "field3",
        }
    }
}

/// Patch one G0 field in an 8-byte block preserving all other bytes.
pub fn patch_g0(old: &[u8], field: G0Field, value: i64) -> Result<[u8; 8], CoreError> {
    let raw = check8(old, "8-byte G0 block")?;
    let mut out = raw;
    match field {
        G0Field::Mode => {
            let value = require_int_range("G0.mode", value, 0, 5)?;
            out[0] = u8::try_from(value)
                .map_err(|_| CoreError::InvalidArgument("G0.mode".to_owned()))?;
        }
        G0Field::Flags => {
            out[2] = u8::try_from(require_int_range("G0.flags", value, 0, 255)?)
                .map_err(|_| CoreError::InvalidArgument("G0.flags".to_owned()))?;
        }
        G0Field::Field3 => {
            out[3] = u8::try_from(require_int_range("G0.field3", value, 0, 255)?)
                .map_err(|_| CoreError::InvalidArgument("G0.field3".to_owned()))?;
        }
    }
    Ok(out)
}

/// Named variant of [`patch_g0`].
pub fn patch_g0_named(old: &[u8], field: &str, value: i64) -> Result<[u8; 8], CoreError> {
    patch_g0(old, G0Field::parse(field)?, value)
}

/// Patchable G1 fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum G1Field {
    /// Bytes 0..1 master volume (range `0..=66`).
    Level,
    /// Byte 6 gate (range `0..=1`).
    Gate,
}

impl G1Field {
    /// Parse a Python-compatible field name.
    pub fn parse(field: &str) -> Result<Self, CoreError> {
        match field {
            "level" => Ok(Self::Level),
            "gate" => Ok(Self::Gate),
            "unknown2" | "unknown3_4" | "unknown5" | "unknown7" => {
                Err(CoreError::UnsupportedField(field.to_owned()))
            }
            other => Err(CoreError::UnknownField(other.to_owned())),
        }
    }

    /// Canonical field name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Level => "level",
            Self::Gate => "gate",
        }
    }
}

/// Patch one G1 field in an 8-byte block preserving all other bytes.
pub fn patch_g1(old: &[u8], field: G1Field, value: i64) -> Result<[u8; 8], CoreError> {
    let raw = check8(old, "8-byte G1 block")?;
    let mut out = raw;
    match field {
        G1Field::Level => {
            let value = require_int_range("G1.level", value, 0, 66)?;
            let value = u16::try_from(value)
                .map_err(|_| CoreError::InvalidArgument("G1.level".to_owned()))?;
            write_u16_le(&mut out, 0, value);
        }
        G1Field::Gate => {
            let value = require_int_range("G1.gate", value, 0, 1)?;
            out[6] = u8::try_from(value)
                .map_err(|_| CoreError::InvalidArgument("G1.gate".to_owned()))?;
        }
    }
    Ok(out)
}

/// Named variant of [`patch_g1`].
pub fn patch_g1_named(old: &[u8], field: &str, value: i64) -> Result<[u8; 8], CoreError> {
    patch_g1(old, G1Field::parse(field)?, value)
}

/// Replace the opaque 8-byte G2 block (full replacement per `globals.py`).
///
/// Both `old` and `new_bytes` must be exactly 8 bytes. The old block is not
/// inspected in detail because G2 has no known fields.
pub fn patch_g2(old: &[u8], new_bytes: &[u8]) -> Result<[u8; 8], CoreError> {
    let _ = check8(old, "8-byte G2 block")?;
    check8(new_bytes, "8-byte G2 replacement")
}
