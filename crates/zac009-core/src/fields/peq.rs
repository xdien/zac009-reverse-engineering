//! 31-band PEQ codecs for Bank04 `r00..r30` (8 bytes per band, 248-byte area).
//!
//! Evidence status is deliberately narrow:
//!
//! * Functionality is `VERIFIED_RUNTIME` only on **H3 Bank04 block 2 record
//!   r17** for the tested values listed below. All 310 bands/channels are NOT
//!   independently verified and `persistence_verified` is always false.
//! * Frequency raw `{775, 1250}` Hz, gain raw `{540, 593}`, bandwidth raw
//!   `{112, 224}` are the runtime-tested values.
//! * Numerical encodings are `INFERRED`: frequency raw u16 LE interpreted as
//!   Hz; gain `db = raw * 0.1 - 60.0`; bandwidth `oct = raw * 0.01 + 0.05`
//!   (`HYPOTHESIS_STRONGLY_SUPPORTED`; direct `Q = raw/100` contradicted).
//! * Bytes `+6..+7` of every band record are UNKNOWN and preserved by RMW.
//! * `r31[6]` is UNKNOWN and is NOT an EQ bypass/enable.

use crate::error::CoreError;
use crate::evidence::{FieldEvidence, IntRange, evidence_of};
use crate::util::{
    read_u16_le, require_finite, require_int_range, require_u16, round_ties_even_i64,
    round_to_decimals, write_u16_le,
};

pub use crate::evidence::{
    PEQ_BANDWIDTH_ENCODING_STATUS, PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES,
    PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ, PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES,
    PEQ_R31_6_CLASSIFICATION, PEQ_R31_6_NOTE, PEQ_RUNTIME_VERIFIED_SCOPE, PEQ_VERIFIED_BLOCK,
    PEQ_VERIFIED_CHANNEL, PEQ_VERIFIED_RECORD,
};

/// Bank04 block size in bytes.
pub const BLOCK_SIZE: usize = 296;
/// Byte size of one PEQ band record.
pub const RECORD_SIZE: usize = 8;
/// Number of PEQ bands per Bank04 block.
pub const NUM_BANDS: usize = 31;
/// Byte size of the PEQ area (`31 * 8 = 248`).
pub const EQ_AREA_SIZE: usize = NUM_BANDS * RECORD_SIZE;

/// Gain encoding offset (`db = raw * 0.1 - 60.0`).
pub const GAIN_OFFSET_DB: f64 = 60.0;
/// Gain encoding step.
pub const GAIN_STEP_DB: f64 = 0.1;
/// Bandwidth encoding step.
pub const BANDWIDTH_STEP_OCT: f64 = 0.01;
/// Bandwidth encoding offset.
pub const BANDWIDTH_OFFSET_OCT: f64 = 0.05;

/// Runtime-verified channel alias.
pub const PEQ_VERIFIED_HARDWARE_CHANNEL: &str = PEQ_VERIFIED_CHANNEL;
/// Runtime-verified band/record indices (only r17).
pub const PEQ_RUNTIME_VERIFIED_BANDS: [u8; 1] = [PEQ_VERIFIED_RECORD];

/// Functional runtime-evidence class applicable to a specific band/channel.
///
/// Only public channel H3 (internal block 2), band/record r17 is
/// `VERIFIED_RUNTIME`; every other band/channel remains `UNKNOWN` for runtime
/// verification rather than inheriting an unproven DCP680 claim.
pub const fn band_scope_evidence_class(
    block_index: u8,
    band_index: u8,
) -> crate::evidence::EvidenceClass {
    if block_index == PEQ_VERIFIED_BLOCK && band_index == PEQ_VERIFIED_RECORD {
        crate::evidence::EvidenceClass::VerifiedRuntime
    } else {
        crate::evidence::EvidenceClass::Unknown
    }
}
/// Runtime-verified frequency values alias.
pub const PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ: [u32; 2] =
    PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ;
/// Runtime-verified gain values alias.
pub const PEQ_GAIN_VERIFIED_HARDWARE_OPERATING_RAW_VALUES: [u32; 2] =
    PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES;
/// Runtime-verified bandwidth values alias.
pub const PEQ_BANDWIDTH_VERIFIED_HARDWARE_OPERATING_RAW_VALUES: [u32; 2] =
    PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES;

/// Functional evidence class for tested PEQ operations.
pub const PEQ_FUNCTIONAL_CLASSIFICATION: crate::evidence::EvidenceClass =
    crate::evidence::EvidenceClass::VerifiedRuntime;
/// Numerical encoding evidence class.
pub const PEQ_ENCODING_CLASSIFICATION: crate::evidence::EvidenceClass =
    crate::evidence::EvidenceClass::Inferred;

/// Frequency wire transport range (NOT a hardware operating range).
pub const PEQ_FREQ_TRANSPORT_MIN: u32 = 0;
/// Frequency wire transport maximum.
pub const PEQ_FREQ_TRANSPORT_MAX: u32 = 0xFFFF;
/// Documented/static ISO candidate minimum (not all runtime-verified).
pub const PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ: u32 = 20;
/// Documented/static ISO candidate maximum.
pub const PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ: u32 = 20_000;

/// Gain wire transport range.
pub const PEQ_GAIN_TRANSPORT_MIN: u32 = 0;
/// Gain wire transport maximum.
pub const PEQ_GAIN_TRANSPORT_MAX: u32 = 0xFFFF;
/// Gain software sanity minimum (not a verified hardware window).
pub const PEQ_GAIN_RAW_MIN: u32 = 0;
/// Gain software sanity maximum (`raw * 0.1 - 60 => ±60 dB` at 0/1200).
pub const PEQ_GAIN_RAW_MAX: u32 = 1200;

/// Bandwidth wire transport range.
pub const PEQ_BANDWIDTH_TRANSPORT_MIN: u32 = 0;
/// Bandwidth wire transport maximum.
pub const PEQ_BANDWIDTH_TRANSPORT_MAX: u32 = 0xFFFF;
/// Bandwidth software sanity minimum (`0.05 Oct`).
pub const PEQ_BANDWIDTH_RAW_MIN: u32 = 0;
/// Bandwidth software sanity maximum (`10.05 Oct`).
pub const PEQ_BANDWIDTH_RAW_MAX: u32 = 1000;

/// Decoded PEQ frequency word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeqFreqValue {
    /// Raw u16 value.
    pub raw: u16,
    /// Interpreted Hz (INFERRED identity encoding; transport range only).
    pub hz: u16,
    /// True only for runtime-tested values `{775, 1250}`.
    pub runtime_verified_value: bool,
    /// True when inside the documented candidate `20..=20000` Hz.
    pub in_static_candidate_range: bool,
    /// Wire transport range.
    pub transport_range: IntRange,
    /// Documented/static candidate range.
    pub static_candidate_range: IntRange,
    /// Field evidence (functional).
    pub evidence: &'static FieldEvidence,
    /// Encoding evidence (`INFERRED`).
    pub encoding_evidence: &'static FieldEvidence,
}

/// Decoded PEQ gain word.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqGainValue {
    /// Raw u16 value.
    pub raw: u16,
    /// `round(raw * 0.1 - 60.0, 4)` dB (INFERRED encoding).
    pub db: f64,
    /// True only for runtime-tested raw values `{540, 593}`.
    pub runtime_verified_value: bool,
    /// True when inside the software sanity range `0..=1200`.
    pub in_software_range: bool,
    /// Wire transport range.
    pub transport_range: IntRange,
    /// Software sanity range.
    pub software_range: IntRange,
    /// Field evidence (functional).
    pub evidence: &'static FieldEvidence,
    /// Encoding evidence (`INFERRED`).
    pub encoding_evidence: &'static FieldEvidence,
}

/// Decoded PEQ bandwidth word.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqBandwidthValue {
    /// Raw u16 value.
    pub raw: u16,
    /// `round(raw * 0.01 + 0.05, 4)` octaves (INFERRED hypothesis).
    pub octaves: f64,
    /// Encoding status (`HYPOTHESIS_STRONGLY_SUPPORTED`).
    pub encoding_status: &'static str,
    /// True only for runtime-tested raw values `{112, 224}`.
    pub runtime_verified_value: bool,
    /// True when inside the software sanity range `0..=1000`.
    pub in_software_range: bool,
    /// Wire transport range.
    pub transport_range: IntRange,
    /// Software sanity range.
    pub software_range: IntRange,
    /// Field evidence (functional).
    pub evidence: &'static FieldEvidence,
    /// Encoding evidence (`INFERRED`).
    pub encoding_evidence: &'static FieldEvidence,
}

/// Decoded 8-byte PEQ band record preserving unknown pad bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqBand {
    /// Optional band index (`0..=30`) supplied by the caller.
    pub index: Option<u8>,
    /// Exact original 8-byte record.
    pub record: [u8; 8],
    /// Frequency decode.
    pub freq: PeqFreqValue,
    /// Gain decode.
    pub gain: PeqGainValue,
    /// Bandwidth decode.
    pub bandwidth: PeqBandwidthValue,
    /// Preserved unknown bytes `+6..+7`.
    pub pad: [u8; 2],
    /// Evidence for the unknown pad (`eq.unknown_pad`, UNKNOWN).
    pub pad_evidence: &'static FieldEvidence,
}

impl PeqBand {
    /// Backward-compatible alias: the field is octave bandwidth, not direct Q.
    pub const fn q(&self) -> &PeqBandwidthValue {
        &self.bandwidth
    }

    /// Alias for the preserved unknown bytes `+6..+7`.
    pub const fn reserved(&self) -> [u8; 2] {
        self.pad
    }

    /// Whether this band is inside the runtime-verified H3 block 2 r17 scope.
    pub fn runtime_verified_scope(&self, block_index: u8) -> bool {
        block_index == PEQ_VERIFIED_BLOCK && self.index == Some(PEQ_VERIFIED_RECORD)
    }
}

/// Decoded 296-byte Bank04 block PEQ area.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqBlockDecoded {
    /// Optional block index (`0..=9`) supplied by the caller.
    pub block_index: Option<u8>,
    /// 31 decoded bands `r00..r30`.
    pub bands: Vec<PeqBand>,
    /// Preserved bytes `248..296` (`r31..r36` area).
    pub tail: [u8; 48],
}

impl PeqBlockDecoded {
    /// Whether this block is the single runtime-verified H3 block 2.
    pub fn runtime_verified_scope(&self) -> bool {
        self.block_index == Some(PEQ_VERIFIED_BLOCK)
    }
}

/// Gain raw -> dB: `round(raw * 0.1 - 60.0, 4)` over the u16 transport range.
pub fn gain_raw_to_db(raw: i64) -> Result<f64, CoreError> {
    let raw = require_u16("PEQ gain raw", raw)?;
    Ok(round_to_decimals(
        f64::from(raw) * GAIN_STEP_DB - GAIN_OFFSET_DB,
        4,
    ))
}

/// Gain dB -> raw: `round((db + 60.0) / 0.1)` over the u16 transport range.
///
/// Rejects NaN/inf and values that round outside `0..=65535`; never clamps.
pub fn gain_db_to_raw(db: f64) -> Result<u16, CoreError> {
    let db = require_finite("gain_db", db)?;
    let scaled = (db + GAIN_OFFSET_DB) / GAIN_STEP_DB;
    let rounded = round_ties_even_i64("PEQ gain raw", scaled)?;
    require_u16("PEQ gain raw", rounded)
}

/// Gain dB -> raw restricted to the software sanity range `0..=1200`.
pub fn gain_db_to_raw_candidate(db: f64) -> Result<u16, CoreError> {
    let raw = gain_db_to_raw(db)?;
    if !(PEQ_GAIN_RAW_MIN..=PEQ_GAIN_RAW_MAX).contains(&u32::from(raw)) {
        return Err(CoreError::OutOfRange {
            field: "PEQ gain raw",
            value: raw.to_string(),
            min: PEQ_GAIN_RAW_MIN.to_string(),
            max: PEQ_GAIN_RAW_MAX.to_string(),
        });
    }
    Ok(raw)
}

/// Frequency raw -> Hz (INFERRED identity over the u16 transport range).
pub fn freq_raw_to_hz(raw: i64) -> Result<u16, CoreError> {
    require_u16("PEQ frequency raw", raw)
}

/// Frequency Hz -> raw (transport range only; 0..=65535).
pub fn freq_hz_to_raw(hz: i64) -> Result<u16, CoreError> {
    require_u16("PEQ frequency Hz", hz)
}

/// Frequency Hz -> raw restricted to the documented candidate `20..=20000`.
pub fn freq_hz_to_raw_candidate(hz: i64) -> Result<u16, CoreError> {
    let hz = require_int_range(
        "PEQ frequency Hz",
        hz,
        i64::from(PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ),
        i64::from(PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ),
    )?;
    u16::try_from(hz).map_err(|_| CoreError::InvalidArgument("PEQ frequency Hz".to_owned()))
}

/// Bandwidth raw -> octaves: `round(raw * 0.01 + 0.05, 4)` over u16 transport.
pub fn bandwidth_raw_to_oct(raw: i64) -> Result<f64, CoreError> {
    let raw = require_u16("PEQ bandwidth raw", raw)?;
    Ok(round_to_decimals(
        f64::from(raw) * BANDWIDTH_STEP_OCT + BANDWIDTH_OFFSET_OCT,
        4,
    ))
}

/// Bandwidth octaves -> raw with Python-equivalent rounding, restricted to
/// the software sanity range `0..=1000` (`0.05..=10.05 Oct`).
///
/// Rejects NaN/inf and values that round outside `0..=1000`; never clamps.
pub fn bandwidth_oct_to_raw(octaves: f64) -> Result<u16, CoreError> {
    let octaves = require_finite("bandwidth_oct", octaves)?;
    let scaled = (octaves - BANDWIDTH_OFFSET_OCT) / BANDWIDTH_STEP_OCT;
    let rounded = round_ties_even_i64("PEQ bandwidth raw", scaled)?;
    if !(i64::from(PEQ_BANDWIDTH_RAW_MIN)..=i64::from(PEQ_BANDWIDTH_RAW_MAX)).contains(&rounded) {
        return Err(CoreError::OutOfRange {
            field: "PEQ bandwidth raw",
            value: rounded.to_string(),
            min: PEQ_BANDWIDTH_RAW_MIN.to_string(),
            max: PEQ_BANDWIDTH_RAW_MAX.to_string(),
        });
    }
    u16::try_from(rounded).map_err(|_| CoreError::InvalidArgument("PEQ bandwidth raw".to_owned()))
}

/// Decode one 8-byte PEQ record without changing any byte.
pub fn decode_band(record: &[u8], index: Option<u8>) -> Result<PeqBand, CoreError> {
    let record: [u8; RECORD_SIZE] = record.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "8-byte PEQ record",
        actual: record.len(),
    })?;
    let freq_raw = read_u16_le(&record, 0);
    let gain_raw = read_u16_le(&record, 2);
    let bandwidth_raw = read_u16_le(&record, 4);

    let freq_evidence = evidence_of("eq.freq")?;
    let freq_encoding_evidence = evidence_of("eq.freq.encoding")?;
    let gain_evidence = evidence_of("eq.gain")?;
    let gain_encoding_evidence = evidence_of("eq.gain.encoding")?;
    let bandwidth_evidence = evidence_of("eq.bandwidth")?;
    let bandwidth_encoding_evidence = evidence_of("eq.bandwidth.encoding")?;
    let pad_evidence = evidence_of("eq.unknown_pad")?;

    let gain_db = gain_raw_to_db(i64::from(gain_raw))?;
    let octaves = bandwidth_raw_to_oct(i64::from(bandwidth_raw))?;

    Ok(PeqBand {
        index,
        record,
        freq: PeqFreqValue {
            raw: freq_raw,
            hz: freq_raw,
            runtime_verified_value: PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ
                .contains(&u32::from(freq_raw)),
            in_static_candidate_range: IntRange::new(
                PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ,
                PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
            )
            .contains(u32::from(freq_raw)),
            transport_range: IntRange::new(PEQ_FREQ_TRANSPORT_MIN, PEQ_FREQ_TRANSPORT_MAX),
            static_candidate_range: IntRange::new(
                PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ,
                PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
            ),
            evidence: freq_evidence,
            encoding_evidence: freq_encoding_evidence,
        },
        gain: PeqGainValue {
            raw: gain_raw,
            db: gain_db,
            runtime_verified_value: PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES
                .contains(&u32::from(gain_raw)),
            in_software_range: IntRange::new(PEQ_GAIN_RAW_MIN, PEQ_GAIN_RAW_MAX)
                .contains(u32::from(gain_raw)),
            transport_range: IntRange::new(PEQ_GAIN_TRANSPORT_MIN, PEQ_GAIN_TRANSPORT_MAX),
            software_range: IntRange::new(PEQ_GAIN_RAW_MIN, PEQ_GAIN_RAW_MAX),
            evidence: gain_evidence,
            encoding_evidence: gain_encoding_evidence,
        },
        bandwidth: PeqBandwidthValue {
            raw: bandwidth_raw,
            octaves,
            encoding_status: PEQ_BANDWIDTH_ENCODING_STATUS,
            runtime_verified_value: PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES
                .contains(&u32::from(bandwidth_raw)),
            in_software_range: IntRange::new(PEQ_BANDWIDTH_RAW_MIN, PEQ_BANDWIDTH_RAW_MAX)
                .contains(u32::from(bandwidth_raw)),
            transport_range: IntRange::new(
                PEQ_BANDWIDTH_TRANSPORT_MIN,
                PEQ_BANDWIDTH_TRANSPORT_MAX,
            ),
            software_range: IntRange::new(PEQ_BANDWIDTH_RAW_MIN, PEQ_BANDWIDTH_RAW_MAX),
            evidence: bandwidth_evidence,
            encoding_evidence: bandwidth_encoding_evidence,
        },
        pad: [record[6], record[7]],
        pad_evidence,
    })
}

/// Decode the 31-band PEQ area of a 296-byte Bank04 block.
///
/// `block_index` is optional context used only to mark the single
/// runtime-verified H3 block 2; it never changes decoded bytes.
pub fn decode_block(block: &[u8], block_index: Option<u8>) -> Result<PeqBlockDecoded, CoreError> {
    let block: [u8; BLOCK_SIZE] = block.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "296-byte Bank04 block",
        actual: block.len(),
    })?;
    if let Some(index) = block_index {
        require_int_range("block_index", i64::from(index), 0, 9)?;
    }
    let mut bands = Vec::with_capacity(NUM_BANDS);
    for band in 0..NUM_BANDS {
        let start = band * RECORD_SIZE;
        let decoded = decode_band(&block[start..start + RECORD_SIZE], Some(band as u8))?;
        bands.push(decoded);
    }
    let mut tail = [0_u8; 48];
    tail.copy_from_slice(&block[EQ_AREA_SIZE..BLOCK_SIZE]);
    Ok(PeqBlockDecoded {
        block_index,
        bands,
        tail,
    })
}

/// PEQ fields accepted by the patch helpers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeqField {
    /// Frequency word at `+0..+1`.
    Freq,
    /// Gain word at `+2..+3`.
    Gain,
    /// Octave-bandwidth word at `+4..+5` (legacy aliases `q`, `bandwidth`).
    Q,
}

impl PeqField {
    /// Parse a Python-compatible field name.
    pub fn parse(field: &str) -> Result<Self, CoreError> {
        match field {
            "freq" => Ok(Self::Freq),
            "gain" => Ok(Self::Gain),
            "q" | "bandwidth" => Ok(Self::Q),
            other => Err(CoreError::UnknownField(other.to_owned())),
        }
    }

    /// Canonical parameter-map field name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Freq => "freq",
            Self::Gain => "gain",
            Self::Q => "q",
        }
    }
}

/// Patch one field in an 8-byte PEQ record preserving all other bytes
/// (including unknown pad bytes `+6..+7`).
///
/// Validates the parameter-map range (`freq` 20..=20000, `gain` 0..=1200,
/// `q`/`bandwidth` 0..=1000) and rejects out-of-range values; never clamps.
pub fn patch_record(
    old_record: &[u8],
    field: PeqField,
    raw: i64,
) -> Result<[u8; RECORD_SIZE], CoreError> {
    let record: [u8; RECORD_SIZE] =
        old_record
            .try_into()
            .map_err(|_| CoreError::InvalidLength {
                expected: "8-byte PEQ record",
                actual: old_record.len(),
            })?;
    let mut out = record;
    match field {
        PeqField::Freq => {
            let value = require_int_range(
                "eq.freq",
                raw,
                i64::from(PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ),
                i64::from(PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ),
            )?;
            let value = u16::try_from(value)
                .map_err(|_| CoreError::InvalidArgument("eq.freq".to_owned()))?;
            write_u16_le(&mut out, 0, value);
        }
        PeqField::Gain => {
            let value = require_int_range(
                "eq.gain",
                raw,
                i64::from(PEQ_GAIN_RAW_MIN),
                i64::from(PEQ_GAIN_RAW_MAX),
            )?;
            let value = u16::try_from(value)
                .map_err(|_| CoreError::InvalidArgument("eq.gain".to_owned()))?;
            write_u16_le(&mut out, 2, value);
        }
        PeqField::Q => {
            let value = require_int_range(
                "eq.q",
                raw,
                i64::from(PEQ_BANDWIDTH_RAW_MIN),
                i64::from(PEQ_BANDWIDTH_RAW_MAX),
            )?;
            let value =
                u16::try_from(value).map_err(|_| CoreError::InvalidArgument("eq.q".to_owned()))?;
            write_u16_le(&mut out, 4, value);
        }
    }
    Ok(out)
}

/// Named variant of [`patch_record`].
pub fn patch_record_named(
    old_record: &[u8],
    field: &str,
    raw: i64,
) -> Result<[u8; RECORD_SIZE], CoreError> {
    patch_record(old_record, PeqField::parse(field)?, raw)
}

/// Patch one band field in a 296-byte Bank04 block, preserving all other
/// records, the `r31..r36` tail, and the record's unknown pad bytes.
pub fn patch_block(
    block: &[u8],
    band_index: i64,
    field: PeqField,
    raw: i64,
) -> Result<[u8; BLOCK_SIZE], CoreError> {
    let mut out: [u8; BLOCK_SIZE] = block.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "296-byte Bank04 block",
        actual: block.len(),
    })?;
    let index = require_int_range("band index", band_index, 0, i64::from(NUM_BANDS as u8 - 1))?;
    let index =
        usize::try_from(index).map_err(|_| CoreError::InvalidArgument("band index".to_owned()))?;
    let offset = index * RECORD_SIZE;
    let new_record = patch_record(&out[offset..offset + RECORD_SIZE], field, raw)?;
    out[offset..offset + RECORD_SIZE].copy_from_slice(&new_record);
    Ok(out)
}

/// Named variant of [`patch_block`].
pub fn patch_block_named(
    block: &[u8],
    band_index: i64,
    field: &str,
    raw: i64,
) -> Result<[u8; BLOCK_SIZE], CoreError> {
    patch_block(block, band_index, PeqField::parse(field)?, raw)
}

/// Complete typed PEQ settings for one band (all three fields).
#[derive(Debug, Clone, PartialEq)]
pub struct PeqSettings {
    /// Frequency in Hz (documented candidate range).
    pub freq_hz: u32,
    /// Gain in dB (software range).
    pub gain_db: f64,
    /// Octave bandwidth (software range).
    pub bandwidth_oct: f64,
}

impl PeqSettings {
    /// Validate and construct complete settings.
    pub fn new(freq_hz: i64, gain_db: f64, bandwidth_oct: f64) -> Result<Self, CoreError> {
        let freq = freq_hz_to_raw_candidate(freq_hz)?;
        let _ = gain_db_to_raw_candidate(gain_db)?;
        let _ = bandwidth_oct_to_raw(bandwidth_oct)?;
        Ok(Self {
            freq_hz: u32::from(freq),
            gain_db,
            bandwidth_oct,
        })
    }

    /// Build settings from a decoded band (validates candidate ranges).
    pub fn from_band(band: &PeqBand) -> Result<Self, CoreError> {
        Self::new(
            i64::from(band.freq.raw),
            band.gain.db,
            band.bandwidth.octaves,
        )
    }

    /// Ordered `(field, raw)` patches for all three fields.
    pub fn to_patches(&self) -> Result<Vec<(PeqField, u16)>, CoreError> {
        let freq_hz = i64::from(self.freq_hz);
        Ok(vec![
            (PeqField::Freq, freq_hz_to_raw(freq_hz)?),
            (PeqField::Gain, gain_db_to_raw(self.gain_db)?),
            (PeqField::Q, bandwidth_oct_to_raw(self.bandwidth_oct)?),
        ])
    }

    /// Apply all three patches to an 8-byte record preserving pad bytes.
    pub fn apply_to_record(&self, old_record: &[u8]) -> Result<[u8; RECORD_SIZE], CoreError> {
        let mut record: [u8; RECORD_SIZE] =
            old_record
                .try_into()
                .map_err(|_| CoreError::InvalidLength {
                    expected: "8-byte PEQ record",
                    actual: old_record.len(),
                })?;
        for (field, raw) in self.to_patches()? {
            record = patch_record(&record, field, i64::from(raw))?;
        }
        Ok(record)
    }
}

/// Typed partial update for one PEQ band (at least one field required).
#[derive(Debug, Clone, PartialEq)]
pub struct PeqBandUpdate {
    /// Optional frequency in Hz.
    pub freq_hz: Option<u32>,
    /// Optional gain in dB.
    pub gain_db: Option<f64>,
    /// Optional octave bandwidth.
    pub bandwidth_oct: Option<f64>,
}

impl PeqBandUpdate {
    /// Validate and construct a partial update.
    pub fn new(
        freq_hz: Option<i64>,
        gain_db: Option<f64>,
        bandwidth_oct: Option<f64>,
    ) -> Result<Self, CoreError> {
        if freq_hz.is_none() && gain_db.is_none() && bandwidth_oct.is_none() {
            return Err(CoreError::InvalidArgument(
                "PEQBandUpdate requires at least one of freq_hz, gain_db, bandwidth_oct".to_owned(),
            ));
        }
        let freq = match freq_hz {
            Some(hz) => Some(u32::from(freq_hz_to_raw_candidate(hz)?)),
            None => None,
        };
        if let Some(db) = gain_db {
            let _ = gain_db_to_raw_candidate(db)?;
        }
        if let Some(oct) = bandwidth_oct {
            let _ = bandwidth_oct_to_raw(oct)?;
        }
        Ok(Self {
            freq_hz: freq,
            gain_db,
            bandwidth_oct,
        })
    }

    /// Ordered `(field, raw)` patches for the present fields.
    pub fn to_patches(&self) -> Result<Vec<(PeqField, u16)>, CoreError> {
        let mut patches = Vec::new();
        if let Some(hz) = self.freq_hz {
            patches.push((PeqField::Freq, freq_hz_to_raw(i64::from(hz))?));
        }
        if let Some(db) = self.gain_db {
            patches.push((PeqField::Gain, gain_db_to_raw(db)?));
        }
        if let Some(oct) = self.bandwidth_oct {
            patches.push((PeqField::Q, bandwidth_oct_to_raw(oct)?));
        }
        Ok(patches)
    }

    /// Apply this update to an 8-byte record preserving untouched bytes.
    pub fn apply_to_record(&self, old_record: &[u8]) -> Result<[u8; RECORD_SIZE], CoreError> {
        let mut record: [u8; RECORD_SIZE] =
            old_record
                .try_into()
                .map_err(|_| CoreError::InvalidLength {
                    expected: "8-byte PEQ record",
                    actual: old_record.len(),
                })?;
        for (field, raw) in self.to_patches()? {
            record = patch_record(&record, field, i64::from(raw))?;
        }
        Ok(record)
    }
}
