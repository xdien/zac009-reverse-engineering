//! Output r31 (Bank04 offset `0xF8`) decode and read-modify-write patching.
//!
//! Layout (DCP680 static Task-5 candidate; ZAC semantics verified only where
//! cited in [`crate::evidence`]):
//!
//! * `+0` enable (`u8`): runtime-verified on H8 for `0x00`/`0x01` only.
//! * `+1` polarity (`u8`): `0` normal, `1` reverse; verified on H3 only.
//! * `+2..+3` level/gain (`u16` LE): `gain_db = (raw - 600) / 10`; verified on
//!   H8 for raw `480..=600` only.
//! * `+4..+5` time alignment (`u16` LE): functional delay verified on H3 for
//!   raw `0/5/10/20`; numerical encodings are `INFERRED` (see
//!   [`crate::fields::time_alignment`]).
//! * `+6` and `+7` are UNKNOWN bytes for ZAC-009. They are exposed as raw
//!   bytes only and preserved exactly by every patch.

use crate::error::CoreError;
use crate::evidence::{FieldEvidence, evidence_of};
use crate::fields::time_alignment::{self, Dcp680Time, TIME_ALIGNMENT_VERIFIED_RAW_VALUES};
use crate::util::{
    read_u16_le, require_finite, require_int_range, require_u16, round_ties_even_i64,
    round_to_decimals, write_u16_le,
};

/// Byte offset of record `r31` within a Bank04 block.
pub const R31_OFFSET: usize = 248;
/// Bank04 record index for output.
pub const R31_RECORD: u8 = 31;
/// Record wire size in bytes.
pub const RECORD_SIZE: usize = 8;
/// Bank04 block size in bytes.
pub const BLOCK_SIZE: usize = 296;

/// Gain reference raw value (`600` => `0.0 dB`).
pub const R31_GAIN_REFERENCE_RAW: u16 = 600;
/// Lower bound of the TEST-006 verified gain window.
pub const R31_GAIN_RAW_MIN: u16 = 480;
/// Upper bound of the TEST-006 verified gain window.
pub const R31_GAIN_RAW_MAX: u16 = 600;

/// Legacy SDK display candidates for polarity (`0`/`1` only).
pub const POLARITY_LABELS: [&str; 2] = ["Pol+", "Pol-"];

/// Writable/known output r31 fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputField {
    /// `r31+0` enable/mute.
    Enable,
    /// `r31+1` polarity.
    Polarity,
    /// `r31+2..+3` level/gain raw.
    Level,
    /// `r31+4..+5` time-alignment raw.
    Time,
}

impl OutputField {
    /// Parse a Python-compatible field name.
    ///
    /// `eq_on`, `eq_preset` and the deprecated `flag6`/`ver7` aliases are
    /// explicitly rejected as unsupported UNKNOWN bytes for ZAC-009.
    pub fn parse(field: &str) -> Result<Self, CoreError> {
        match field {
            "enable" => Ok(Self::Enable),
            "polarity" => Ok(Self::Polarity),
            "level" => Ok(Self::Level),
            "time" => Ok(Self::Time),
            "eq_on" | "eq_preset" | "flag6" | "ver7" => {
                Err(CoreError::UnsupportedField(field.to_owned()))
            }
            other => Err(CoreError::UnknownField(other.to_owned())),
        }
    }

    /// Canonical field name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Enable => "enable",
            Self::Polarity => "polarity",
            Self::Level => "level",
            Self::Time => "time",
        }
    }
}

/// Enable byte decode: `0x00` muted/disabled, `0x01` enabled; others UNKNOWN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnableState {
    /// Raw byte.
    pub raw: u8,
    /// Decoded boolean for `0x00`/`0x01`; `None` for any other raw value.
    pub enabled: Option<bool>,
    /// Legacy SDK display candidate (`On`/`OFF`/`unknown`).
    pub legacy_display: &'static str,
    /// True only for the tested raw values `0x00`/`0x01`.
    pub within_verified_values: bool,
    /// Functional evidence (H8 TEST-008A, raw `0`/`1` only).
    pub evidence: &'static FieldEvidence,
}

/// Polarity byte decode: `0` Normal, `1` Reverse; others UNKNOWN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolarityState {
    /// Raw byte.
    pub raw: u8,
    /// Decoded inversion flag for `0`/`1`; `None` for any other raw value.
    pub inverted: Option<bool>,
    /// Core label (`Normal`, `Reverse`, `UNKNOWN`).
    pub label: &'static str,
    /// Legacy SDK candidate label (`Pol+`/`Pol-`), only for raw `0`/`1`.
    pub legacy_sdk_label: Option<&'static str>,
    /// True only for the tested raw values `0x00`/`0x01`.
    pub within_verified_values: bool,
    /// Functional evidence (H3 A/B/A runtime validation, raw `0`/`1` only).
    pub evidence: &'static FieldEvidence,
}

/// Gain level decode (`r31+2..+3`).
#[derive(Debug, Clone, PartialEq)]
pub struct GainState {
    /// Raw u16 LE value.
    pub raw: u16,
    /// `(raw - 600) / 10` rounded to 2 decimals.
    pub gain_db: f64,
    /// `raw / 10` panel display candidate rounded to 2 decimals.
    pub panel_level: f64,
    /// True only inside the TEST-006 verified window `480..=600`.
    pub in_verified_window: bool,
    /// Functional evidence (H8 TEST-006, raw `480..=600` only).
    pub evidence: &'static FieldEvidence,
}

/// Time-alignment decode exposing both the DCP680 host-formatter hypothesis
/// and the Core provisional 48 kHz encoding with scope flags.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeState {
    /// Raw u16 LE value.
    pub raw: u16,
    /// DCP680 formatter hypothesis value with label/evidence.
    pub dcp680: Dcp680Time,
    /// Numeric DCP680 hypothesis milliseconds.
    pub dcp680_hypothesis_ms: f64,
    /// Provisional Core encoding `raw / 48000` seconds (INFERRED).
    pub inferred_delay_seconds: f64,
    /// Provisional Core delay in milliseconds.
    pub inferred_delay_ms: f64,
    /// Provisional Core delay in microseconds.
    pub inferred_delay_us: f64,
    /// True only for H3-tested raw values `0/5/10/20`.
    pub runtime_verified_value: bool,
    /// Functional evidence (H3 block 2 record 31, raw `0/5/10/20` only).
    pub functional_evidence: &'static FieldEvidence,
    /// Encoding evidence (`INFERRED`, `raw / 48000`).
    pub encoding_evidence: &'static FieldEvidence,
    /// Maximum-delay evidence (`UNKNOWN`).
    pub max_delay_evidence: &'static FieldEvidence,
    /// Persistence evidence (`UNKNOWN`).
    pub persistence_evidence: &'static FieldEvidence,
}

/// Decoded output state with raw bytes, engineering values and evidence.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputState {
    /// Exact 8-byte r31 record that was decoded.
    pub record: [u8; 8],
    /// Enable byte.
    pub enable: EnableState,
    /// Polarity byte.
    pub polarity: PolarityState,
    /// Gain word.
    pub gain: GainState,
    /// Time-alignment word.
    pub time: TimeState,
    /// Raw byte 6 (UNKNOWN; never interpreted as EQ bypass/enable).
    pub eq_on_raw: u8,
    /// Raw byte 7 (UNKNOWN; candidate preset index only).
    pub eq_preset_raw: u8,
    /// Evidence for byte 6 (`UNKNOWN`).
    pub eq_on_evidence: &'static FieldEvidence,
    /// Evidence for byte 7 (`UNKNOWN`).
    pub eq_preset_evidence: &'static FieldEvidence,
}

impl OutputState {
    /// Raw unknown bytes `+6..+7` preserved by RMW.
    pub const fn unknown_bytes(&self) -> [u8; 2] {
        [self.eq_on_raw, self.eq_preset_raw]
    }
}

/// Map boolean enable to raw byte (`true -> 0x01`, `false -> 0x00`).
pub const fn encode_enable(enabled: bool) -> u8 {
    if enabled { 1 } else { 0 }
}

/// Map raw byte to boolean enable (`0x00`/`0x01` only; other values UNKNOWN).
pub const fn decode_enable(raw: u8) -> Option<bool> {
    match raw {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Map boolean polarity inversion to raw byte (`false -> 0 Normal`, `true -> 1
/// Reverse`).
pub const fn encode_polarity(inverted: bool) -> u8 {
    if inverted { 1 } else { 0 }
}

/// Map raw byte to boolean polarity inversion (`0`/`1` only; other UNKNOWN).
pub const fn decode_polarity(raw: u8) -> Option<bool> {
    match raw {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Decode output gain raw to `gain_db = (raw - 600) / 10` rounded to 2 dp.
///
/// Accepts the u16 transport range; only `480..=600` is in the verified
/// TEST-006 window and `480..=600` is enforced by
/// [`output_gain_db_to_raw_verified`].
pub fn output_gain_raw_to_db(raw: i64) -> Result<f64, CoreError> {
    let raw = require_u16("output gain raw", raw)?;
    Ok(round_to_decimals(
        (f64::from(raw) - f64::from(R31_GAIN_REFERENCE_RAW)) / 10.0,
        2,
    ))
}

/// Encode output gain dB to raw within the TEST-006 verified window.
///
/// Rejects NaN/inf and rejects (does not clamp) any value outside raw
/// `480..=600` (`-12.0..=0.0 dB`).
pub fn output_gain_db_to_raw_verified(gain_db: f64) -> Result<u16, CoreError> {
    let gain_db = require_finite("gain_db", gain_db)?;
    let scaled = f64::from(R31_GAIN_REFERENCE_RAW) + gain_db * 10.0;
    let rounded = round_ties_even_i64("output gain raw", scaled)?;
    if !(i64::from(R31_GAIN_RAW_MIN)..=i64::from(R31_GAIN_RAW_MAX)).contains(&rounded) {
        return Err(CoreError::OutOfRange {
            field: "output gain raw",
            value: rounded.to_string(),
            min: R31_GAIN_RAW_MIN.to_string(),
            max: R31_GAIN_RAW_MAX.to_string(),
        });
    }
    u16::try_from(rounded).map_err(|_| CoreError::InvalidArgument("output gain raw".to_owned()))
}

/// DCP-style level dB candidate over the full u16 transport range.
///
/// Mirrors `zac009_sdk.output.OutputControl.set_level_db_candidate`; values
/// outside `0..=65535` raw are rejected, never clamped.
pub fn output_level_db_to_raw_candidate(gain_db: f64) -> Result<u16, CoreError> {
    let gain_db = require_finite("gain_db", gain_db)?;
    let scaled = (gain_db + 60.0) * 10.0;
    let rounded = round_ties_even_i64("output gain raw", scaled)?;
    require_u16("output gain raw", rounded)
}

fn extract_r31(input: &[u8]) -> Result<[u8; 8], CoreError> {
    match input.len() {
        RECORD_SIZE => {
            let mut record = [0_u8; 8];
            record.copy_from_slice(input);
            Ok(record)
        }
        BLOCK_SIZE => {
            let mut record = [0_u8; 8];
            record.copy_from_slice(&input[R31_OFFSET..R31_OFFSET + RECORD_SIZE]);
            Ok(record)
        }
        actual => Err(CoreError::InvalidLength {
            expected: "8-byte r31 record or 296-byte Bank04 block",
            actual,
        }),
    }
}

/// Decode r31 from an 8-byte record or a 296-byte Bank04 block.
pub fn decode_output(input: &[u8]) -> Result<OutputState, CoreError> {
    let record = extract_r31(input)?;
    let enable_evidence = evidence_of("output.enable")?;
    let polarity_evidence = evidence_of("output.polarity")?;
    let gain_evidence = evidence_of("output.gain")?;
    let time_evidence = evidence_of("output.time_alignment")?;
    let time_encoding_evidence = evidence_of("output.time_alignment.encoding")?;
    let time_max_delay_evidence = evidence_of("output.time_alignment.max_delay")?;
    let time_persistence_evidence = evidence_of("output.time_alignment.persistence")?;
    let eq_on_evidence = evidence_of("output.eq_on")?;
    let eq_preset_evidence = evidence_of("output.eq_preset")?;

    let enable_raw = record[0];
    let enable = EnableState {
        raw: enable_raw,
        enabled: decode_enable(enable_raw),
        legacy_display: match enable_raw {
            0 => "OFF",
            1 => "On",
            _ => "unknown",
        },
        within_verified_values: enable_raw <= 1,
        evidence: enable_evidence,
    };

    let polarity_raw = record[1];
    let polarity = PolarityState {
        raw: polarity_raw,
        inverted: decode_polarity(polarity_raw),
        label: match polarity_raw {
            0 => "Normal",
            1 => "Reverse",
            _ => "UNKNOWN",
        },
        legacy_sdk_label: match polarity_raw {
            0 => Some(POLARITY_LABELS[0]),
            1 => Some(POLARITY_LABELS[1]),
            _ => None,
        },
        within_verified_values: polarity_raw <= 1,
        evidence: polarity_evidence,
    };

    let gain_raw = read_u16_le(&record, 2);
    let gain = GainState {
        raw: gain_raw,
        gain_db: output_gain_raw_to_db(i64::from(gain_raw))?,
        panel_level: round_to_decimals(f64::from(gain_raw) / 10.0, 2),
        in_verified_window: (R31_GAIN_RAW_MIN..=R31_GAIN_RAW_MAX).contains(&gain_raw),
        evidence: gain_evidence,
    };

    let time_raw = read_u16_le(&record, 4);
    let dcp680_value = time_alignment::decode_time(i64::from(time_raw))?;
    let dcp680_hypothesis_ms = dcp680_value.delay_ms;
    let inferred_delay_seconds = time_alignment::inferred_delay_seconds(i64::from(time_raw))?;
    let inferred_delay_ms = time_alignment::inferred_delay_ms(i64::from(time_raw))?;
    let runtime_verified_value = TIME_ALIGNMENT_VERIFIED_RAW_VALUES
        .iter()
        .any(|value| u32::from(time_raw) == *value);
    let time = TimeState {
        raw: time_raw,
        dcp680: dcp680_value,
        dcp680_hypothesis_ms,
        inferred_delay_seconds,
        inferred_delay_ms,
        inferred_delay_us: inferred_delay_ms * 1000.0,
        runtime_verified_value,
        functional_evidence: time_evidence,
        encoding_evidence: time_encoding_evidence,
        max_delay_evidence: time_max_delay_evidence,
        persistence_evidence: time_persistence_evidence,
    };

    Ok(OutputState {
        record,
        enable,
        polarity,
        gain,
        time,
        eq_on_raw: record[6],
        eq_preset_raw: record[7],
        eq_on_evidence,
        eq_preset_evidence,
    })
}

/// Patch one r31 field in an 8-byte record, preserving every other byte.
///
/// The value is validated against the parameter-map range and rejected
/// (never clamped) when out of range.
pub fn patch_r31(old_record: &[u8], field: OutputField, value: i64) -> Result<[u8; 8], CoreError> {
    let record: [u8; 8] = old_record
        .try_into()
        .map_err(|_| CoreError::InvalidLength {
            expected: "8-byte r31 record",
            actual: old_record.len(),
        })?;
    let mut out = record;
    match field {
        OutputField::Enable => {
            let raw = require_int_range("enable", value, 0, 1)?;
            out[0] =
                u8::try_from(raw).map_err(|_| CoreError::InvalidArgument("enable".to_owned()))?;
        }
        OutputField::Polarity => {
            let raw = require_int_range("polarity", value, 0, 1)?;
            out[1] =
                u8::try_from(raw).map_err(|_| CoreError::InvalidArgument("polarity".to_owned()))?;
        }
        OutputField::Level => {
            let raw = require_u16("level", value)?;
            write_u16_le(&mut out, 2, raw);
        }
        OutputField::Time => {
            let raw = require_u16("time", value)?;
            write_u16_le(&mut out, 4, raw);
        }
    }
    Ok(out)
}

/// Named variant of [`patch_r31`] using Python field names.
pub fn patch_r31_named(old_record: &[u8], field: &str, value: i64) -> Result<[u8; 8], CoreError> {
    patch_r31(old_record, OutputField::parse(field)?, value)
}

/// Patch one r31 field inside a 296-byte Bank04 block, preserving all bytes
/// outside `r31` and all unrelated r31 bytes.
pub fn patch_r31_block(
    block: &[u8],
    field: OutputField,
    value: i64,
) -> Result<[u8; BLOCK_SIZE], CoreError> {
    let block: [u8; BLOCK_SIZE] = block.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "296-byte Bank04 block",
        actual: block.len(),
    })?;
    let old_record = &block[R31_OFFSET..R31_OFFSET + RECORD_SIZE];
    let new_record = patch_r31(old_record, field, value)?;
    let mut out = block;
    out[R31_OFFSET..R31_OFFSET + RECORD_SIZE].copy_from_slice(&new_record);
    Ok(out)
}

/// Named variant of [`patch_r31_block`].
pub fn patch_r31_block_named(
    block: &[u8],
    field: &str,
    value: i64,
) -> Result<[u8; BLOCK_SIZE], CoreError> {
    patch_r31_block(block, OutputField::parse(field)?, value)
}

/// Patch gain in dB using the TEST-006 verified window policy.
///
/// Rejects out-of-policy values instead of clamping.
pub fn patch_r31_gain_db_verified(old_record: &[u8], gain_db: f64) -> Result<[u8; 8], CoreError> {
    let raw = output_gain_db_to_raw_verified(gain_db)?;
    patch_r31(old_record, OutputField::Level, i64::from(raw))
}
