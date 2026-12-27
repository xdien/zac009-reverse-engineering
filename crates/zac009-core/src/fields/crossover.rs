//! Crossover r32 (Bank04 offset `0x100`) decode and read-modify-write.
//!
//! Layout (DCP680 static candidate; ZAC semantics verified only where cited):
//! `[u16 hpf_hz][u8 hpf_type][u8 hpf_slope][u16 lpf_hz][u8 lpf_type][u8 lpf_slope]`.
//!
//! * HPF/LPF frequency words are `VERIFIED_RUNTIME` on H8 for the tested
//!   values only (`60`/`1000` Hz and `100`/`16000` Hz).
//! * Type codes `+2`/`+6` and LPF slope/filter code `+7` are `UNKNOWN` for
//!   ZAC-009; their DCP680 labels are candidate-only.
//! * HPF slope/filter code `+3` is `INFERRED` (steeper transition observed for
//!   `0x01 -> 0x03`; nominal dB/oct, filter family and order UNKNOWN).
//! * Only frequency fields are patched by this crate. Filter code bytes,
//!   type codes and any crossover on/off toggle are preserved/unsupported.

use crate::error::CoreError;
use crate::evidence::{FieldEvidence, evidence_of};
use crate::util::{read_u16_le, require_int_range, write_u16_le};

/// Byte offset of record `r32` within a Bank04 block.
pub const R32_OFFSET: usize = 256;
/// Bank04 record index for crossover.
pub const R32_RECORD: u8 = 32;
/// Record wire size in bytes.
pub const RECORD_SIZE: usize = 8;
/// Bank04 block size in bytes.
pub const BLOCK_SIZE: usize = 296;

/// Parameter-map minimum for frequency fields (`Hz`).
pub const R32_FREQ_MIN: u32 = 1;
/// Parameter-map maximum for frequency fields (`Hz`).
pub const R32_FREQ_MAX: u32 = 20_000;

/// DCP680 type candidate labels (not proven for ZAC-009).
pub const TYPE_CANDIDATES: [&str; 3] = ["Link_Ril", "Bessel", "Butter_W"];
/// DCP680 human-readable type names (candidate only).
pub const TYPE_HUMAN_NAMES: [&str; 3] = ["Linkwitz-Riley", "Bessel", "Butterworth"];
/// DCP680 HPF slope candidate labels.
pub const HPF_SLOPE_CANDIDATES: [&str; 2] = ["6dB/Oct", "12dB/Oct"];
/// DCP680 LPF slope mode-0 candidates (`0..=7`).
pub const LPF_SLOPE_MODE0_CANDIDATES: [&str; 8] = [
    "12dB/Oct", "18dB/Oct", "24dB/Oct", "30dB/Oct", "36dB/Oct", "42dB/Oct", "48dB/Oct", "OFF",
];
/// DCP680 LPF slope mode-1 candidates (`0..=1`).
pub const LPF_SLOPE_MODE1_CANDIDATES: [&str; 2] = ["12dB/Oct", "24dB/Oct"];

/// Scope note for DCP680 candidate type/slope labels.
pub const SLOPE_NOTE: &str = "DCP680 candidate: HPF slope 0=6dB/Oct,1=12dB/Oct; LPF slope is \
mode-dependent (mode0 0..6=12..48dB/Oct,7=OFF; mode1 0/1=12/24dB/Oct) but mode obj+0x840 is \
absent from the 8-byte record; ZAC unverified-peer";
/// Layout hypothesis text.
pub const HYPOTHESIS: &str = "DCP680 r32 layout [u16 freq][u8 type][u8 slope] x2; type labels \
and slope dB/oct mapping are DCP static candidates, not proven for ZAC-009";

/// Crossover filter on/off toggles are not proven or exposed.
pub const CROSSOVER_TOGGLES_SUPPORTED: bool = false;
/// Type/slope code bytes are preserved by RMW and not patchable here.
pub const CROSSOVER_FILTER_CODES_PATCHABLE: bool = false;

/// DCP680 candidate label for a type code (`0..=2`).
pub const fn dcp680_type_label(raw: u8) -> Option<&'static str> {
    match raw {
        0 => Some(TYPE_CANDIDATES[0]),
        1 => Some(TYPE_CANDIDATES[1]),
        2 => Some(TYPE_CANDIDATES[2]),
        _ => None,
    }
}

/// DCP680 candidate label for an HPF slope/filter code (`0`/`1`).
pub const fn dcp680_hpf_slope_label(raw: u8) -> Option<&'static str> {
    match raw {
        0 => Some(HPF_SLOPE_CANDIDATES[0]),
        1 => Some(HPF_SLOPE_CANDIDATES[1]),
        _ => None,
    }
}

/// DCP680 mode-dependent candidate label for an LPF slope/filter code.
///
/// The mode selector (`obj+0x840`) is not in the r32 record, so callers must
/// supply it explicitly and label the result as a DCP680 candidate only.
pub const fn dcp680_lpf_slope_label(raw: u8, mode: u8) -> Option<&'static str> {
    match mode {
        0 => {
            if (raw as usize) < LPF_SLOPE_MODE0_CANDIDATES.len() {
                Some(LPF_SLOPE_MODE0_CANDIDATES[raw as usize])
            } else {
                None
            }
        }
        1 => {
            if (raw as usize) < LPF_SLOPE_MODE1_CANDIDATES.len() {
                Some(LPF_SLOPE_MODE1_CANDIDATES[raw as usize])
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Decoded crossover frequency word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossoverFreqState {
    /// Raw u16 LE value.
    pub raw: u16,
    /// Frequency in Hz (raw word, bench-verified unit on tested values only).
    pub hz: u16,
    /// True only for the runtime-tested values for this side.
    pub runtime_verified_value: bool,
    /// Field evidence (H8 tested values only).
    pub evidence: &'static FieldEvidence,
}

/// Decoded crossover code byte (`type` or `slope`/filter code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossoverCodeState {
    /// Raw byte preserved by RMW.
    pub raw: u8,
    /// DCP680 candidate label only; never presented as a proven ZAC label.
    pub dcp680_candidate_label: Option<&'static str>,
    /// Evidence classification (UNKNOWN or INFERRED per field).
    pub evidence: &'static FieldEvidence,
    /// Explanatory label note.
    pub note: &'static str,
}

/// Decoded crossover state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossoverState {
    /// Exact 8-byte r32 record.
    pub record: [u8; 8],
    /// HPF frequency (`+0..+1`).
    pub hpf_freq: CrossoverFreqState,
    /// HPF type code (`+2`), UNKNOWN for ZAC.
    pub hpf_type: CrossoverCodeState,
    /// HPF slope/filter code (`+3`), INFERRED functional only.
    pub hpf_slope: CrossoverCodeState,
    /// LPF frequency (`+4..+5`).
    pub lpf_freq: CrossoverFreqState,
    /// LPF type code (`+6`), UNKNOWN for ZAC.
    pub lpf_type: CrossoverCodeState,
    /// LPF slope/filter code (`+7`), UNKNOWN for ZAC (mode absent).
    pub lpf_slope: CrossoverCodeState,
    /// Whether filter on/off toggles are supported (always false).
    pub toggles_supported: bool,
}

/// Patchable crossover fields (frequency only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverField {
    /// HPF cutoff word at `+0..+1`.
    HpfFreq,
    /// LPF cutoff word at `+4..+5`.
    LpfFreq,
}

impl CrossoverField {
    /// Parse a Python-compatible field name.
    ///
    /// Type/slope/filter-code fields are explicitly unsupported for patching.
    pub fn parse(field: &str) -> Result<Self, CoreError> {
        match field {
            "hpf_freq" => Ok(Self::HpfFreq),
            "lpf_freq" => Ok(Self::LpfFreq),
            "hpf_type" | "hpf_slope" | "hpf_type_code" | "hpf_filter_code" | "lpf_type"
            | "lpf_slope" | "lpf_type_code" | "lpf_filter_code" | "hpf_oct" | "lpf_oct" => {
                Err(CoreError::UnsupportedField(field.to_owned()))
            }
            other => Err(CoreError::UnknownField(other.to_owned())),
        }
    }

    /// Canonical field name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::HpfFreq => "hpf_freq",
            Self::LpfFreq => "lpf_freq",
        }
    }
}

fn extract_r32(input: &[u8]) -> Result<[u8; 8], CoreError> {
    match input.len() {
        RECORD_SIZE => {
            let mut record = [0_u8; 8];
            record.copy_from_slice(input);
            Ok(record)
        }
        BLOCK_SIZE => {
            let mut record = [0_u8; 8];
            record.copy_from_slice(&input[R32_OFFSET..R32_OFFSET + RECORD_SIZE]);
            Ok(record)
        }
        actual => Err(CoreError::InvalidLength {
            expected: "8-byte r32 record or 296-byte Bank04 block",
            actual,
        }),
    }
}

/// Decode r32 from an 8-byte record or a 296-byte Bank04 block.
pub fn decode_r32(input: &[u8]) -> Result<CrossoverState, CoreError> {
    let record = extract_r32(input)?;
    let hpf_freq_evidence = evidence_of("crossover.hpf_freq")?;
    let lpf_freq_evidence = evidence_of("crossover.lpf_freq")?;
    let hpf_type_evidence = evidence_of("crossover.hpf_type_code")?;
    let hpf_filter_evidence = evidence_of("crossover.hpf_filter_code")?;
    let lpf_type_evidence = evidence_of("crossover.lpf_type_code")?;
    let lpf_filter_evidence = evidence_of("crossover.lpf_filter_code")?;

    let hpf_freq_raw = read_u16_le(&record, 0);
    let lpf_freq_raw = read_u16_le(&record, 4);

    Ok(CrossoverState {
        record,
        hpf_freq: CrossoverFreqState {
            raw: hpf_freq_raw,
            hz: hpf_freq_raw,
            runtime_verified_value: matches!(hpf_freq_raw, 60 | 1000),
            evidence: hpf_freq_evidence,
        },
        hpf_type: CrossoverCodeState {
            raw: record[2],
            dcp680_candidate_label: dcp680_type_label(record[2]),
            evidence: hpf_type_evidence,
            note: "DCP680 type enum candidate only; ZAC semantics UNKNOWN",
        },
        hpf_slope: CrossoverCodeState {
            raw: record[3],
            dcp680_candidate_label: dcp680_hpf_slope_label(record[3]),
            evidence: hpf_filter_evidence,
            note: "DCP680 slope candidate only; ZAC only observed steeper transition for \
0x01->0x03, nominal dB/oct/family/order UNKNOWN",
        },
        lpf_freq: CrossoverFreqState {
            raw: lpf_freq_raw,
            hz: lpf_freq_raw,
            runtime_verified_value: matches!(lpf_freq_raw, 100 | 16_000),
            evidence: lpf_freq_evidence,
        },
        lpf_type: CrossoverCodeState {
            raw: record[6],
            dcp680_candidate_label: dcp680_type_label(record[6]),
            evidence: lpf_type_evidence,
            note: "DCP680 type enum candidate only; ZAC semantics UNKNOWN",
        },
        lpf_slope: CrossoverCodeState {
            raw: record[7],
            dcp680_candidate_label: None,
            evidence: lpf_filter_evidence,
            note: "LPF slope label is mode-dependent but the mode field is absent from r32; \
ZAC semantics UNKNOWN",
        },
        toggles_supported: CROSSOVER_TOGGLES_SUPPORTED,
    })
}

/// Patch an HPF or LPF frequency word in an 8-byte r32 record, preserving all
/// other bytes (including type/slope/filter codes).
///
/// Validates the software sanity range `1..=20000` Hz and never applies DCP680
/// sanitize/clamp rules (for example HPF 60 Hz stays 60 Hz).
pub fn patch_r32(
    old_record: &[u8],
    field: CrossoverField,
    hz: i64,
) -> Result<[u8; RECORD_SIZE], CoreError> {
    let record: [u8; RECORD_SIZE] =
        old_record
            .try_into()
            .map_err(|_| CoreError::InvalidLength {
                expected: "8-byte r32 record",
                actual: old_record.len(),
            })?;
    let value = require_int_range(
        field.name(),
        hz,
        i64::from(R32_FREQ_MIN),
        i64::from(R32_FREQ_MAX),
    )?;
    let value =
        u16::try_from(value).map_err(|_| CoreError::InvalidArgument(field.name().to_owned()))?;
    let mut out = record;
    let offset = match field {
        CrossoverField::HpfFreq => 0,
        CrossoverField::LpfFreq => 4,
    };
    write_u16_le(&mut out, offset, value);
    Ok(out)
}

/// Named variant of [`patch_r32`].
pub fn patch_r32_named(
    old_record: &[u8],
    field: &str,
    hz: i64,
) -> Result<[u8; RECORD_SIZE], CoreError> {
    patch_r32(old_record, CrossoverField::parse(field)?, hz)
}

/// Patch one frequency word inside a 296-byte Bank04 block, preserving every
/// byte outside r32 and all unrelated r32 bytes.
pub fn patch_r32_block(
    block: &[u8],
    field: CrossoverField,
    hz: i64,
) -> Result<[u8; BLOCK_SIZE], CoreError> {
    let mut out: [u8; BLOCK_SIZE] = block.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "296-byte Bank04 block",
        actual: block.len(),
    })?;
    let old_record = &out[R32_OFFSET..R32_OFFSET + RECORD_SIZE];
    let new_record = patch_r32(old_record, field, hz)?;
    out[R32_OFFSET..R32_OFFSET + RECORD_SIZE].copy_from_slice(&new_record);
    Ok(out)
}

/// Named variant of [`patch_r32_block`].
pub fn patch_r32_block_named(
    block: &[u8],
    field: &str,
    hz: i64,
) -> Result<[u8; BLOCK_SIZE], CoreError> {
    patch_r32_block(block, CrossoverField::parse(field)?, hz)
}

/// DCP680 `FUN_0043f870` sanitize candidate (never auto-applied).
///
/// Rules: `hpf_freq < 1000 -> 1000`; `lpf_freq < hpf_freq` (strict) -> 20000;
/// `hpf_slope == 7 -> 6` (HPF only). Types and LPF slope are not clamped.
/// Accepts an 8-byte record or 296-byte block and preserves all other bytes.
pub fn dcp_sanitize_candidate(input: &[u8]) -> Result<Vec<u8>, CoreError> {
    let (record, wrapped) = match input.len() {
        RECORD_SIZE => {
            let mut record = [0_u8; 8];
            record.copy_from_slice(input);
            (record, false)
        }
        BLOCK_SIZE => {
            let mut record = [0_u8; 8];
            record.copy_from_slice(&input[R32_OFFSET..R32_OFFSET + RECORD_SIZE]);
            (record, true)
        }
        actual => {
            return Err(CoreError::InvalidLength {
                expected: "8-byte r32 record or 296-byte Bank04 block",
                actual,
            });
        }
    };
    let mut hpf_freq = read_u16_le(&record, 0);
    let hpf_type = record[2];
    let mut hpf_slope = record[3];
    let mut lpf_freq = read_u16_le(&record, 4);
    let lpf_type = record[6];
    let lpf_slope = record[7];
    if hpf_freq < 1000 {
        hpf_freq = 1000;
    }
    if lpf_freq < hpf_freq {
        lpf_freq = 20_000;
    }
    if hpf_slope == 7 {
        hpf_slope = 6;
    }
    let mut sanitized = [0_u8; 8];
    write_u16_le(&mut sanitized, 0, hpf_freq);
    sanitized[2] = hpf_type;
    sanitized[3] = hpf_slope;
    write_u16_le(&mut sanitized, 4, lpf_freq);
    sanitized[6] = lpf_type;
    sanitized[7] = lpf_slope;
    if wrapped {
        let mut out = input.to_vec();
        out[R32_OFFSET..R32_OFFSET + RECORD_SIZE].copy_from_slice(&sanitized);
        Ok(out)
    } else {
        Ok(sanitized.to_vec())
    }
}
