//! Time-alignment helpers for `r31[4:6]`.
//!
//! Two distinct interpretations are kept apart and never conflated:
//!
//! * The DCP680 host-formatter hypothesis (`zac009_sdk.time_alignment`):
//!   `raw < 100 -> raw * 0.1 ms`, `raw >= 100 -> (raw - 100) + 10.0 ms =
//!   raw - 90 ms`, with UI clamp candidate `[0, 960]` and `1 ms = 34.3 cm`
//!   distance hypothesis. This is legacy `unverified-peer` for ZAC-009.
//! * The Core SDK provisional encoding (`zac009.core`):
//!   `delay_seconds = raw / 48000` (INFERRED); functional delay is
//!   `VERIFIED_RUNTIME` on H3 block 2 record 31 for tested raw values
//!   `0/5/10/20` only; maximum delay and persistence are UNKNOWN.

use crate::error::CoreError;
use crate::evidence::{Evidence, EvidenceClass, LegacyConfidence};
use crate::util::{
    require_int_range, require_non_negative_finite, require_u16, round_ties_even_i64,
    round_to_decimals, write_u16_le,
};

/// Speed of sound assumption at 20 C (m/s).
pub const SPEED_OF_SOUND_M_S_20C: f64 = 343.0;
/// Centimetres of air propagation per millisecond at 343 m/s.
pub const CM_PER_MS: f64 = SPEED_OF_SOUND_M_S_20C / 10.0;
/// DCP680 UI clamp candidate (`0x3C0`). Helper only; never auto-applied.
pub const UI_MAX_RAW: u16 = 0x03C0;
/// `decode_ms(UI_MAX_RAW)` candidate maximum.
pub const MAX_UI_MS: f64 = 870.0;
/// DCP680 formatter hypothesis text.
pub const HYPOTHESIS: &str = "DCP680 time formatter verified-static: raw<100 -> raw*0.1 ms; \
raw>=100 -> (raw-100)+10.0 ms = raw-90 ms; UI clamp [0,960] candidate; no ms->raw parser \
found; not live-verified for ZAC-009";
/// Distance-conversion hypothesis text.
pub const DISTANCE_HYPOTHESIS: &str = "1 ms of air propagation = 34.3 cm assuming 343 m/s at \
20 C; environmental/speed-of-sound hypothesis only";

/// Evidence record for the DCP680 host-formatter hypothesis on ZAC-009.
pub const DCP680_EVIDENCE: Evidence = Evidence {
    class: EvidenceClass::Inferred,
    basis: "DCP680 static formatter candidate (verified-static on DCP680; ZAC legacy \
unverified-peer): raw<100 -> raw*0.1 ms; raw>=100 -> (raw-100)+10.0 ms = raw-90 ms; UI clamp \
[0,960] candidate only; no ms->raw parser found; not live-verified for ZAC-009",
};

/// Core provisional sample rate (INFERRED, not independently verified).
pub const TIME_ALIGNMENT_SAMPLE_RATE_HZ: u32 = 48_000;
/// Seconds per raw unit under the provisional 48 kHz fit.
pub const TIME_ALIGNMENT_SECONDS_PER_UNIT: f64 = 1.0 / 48_000.0;
/// Microseconds per raw unit under the provisional 48 kHz fit.
pub const TIME_ALIGNMENT_UNIT_US: f64 = 1_000_000.0 / 48_000.0;
/// u16 transport minimum.
pub const TIME_ALIGNMENT_RAW_MIN: u16 = 0;
/// u16 transport maximum (NOT a safe write window).
pub const TIME_ALIGNMENT_RAW_MAX: u16 = u16::MAX;
/// H3 bench-tested safe write values.
pub const TIME_ALIGNMENT_VERIFIED_RAW_VALUES: [u32; 4] = [0, 5, 10, 20];
/// Runtime-verified channel.
pub const TIME_ALIGNMENT_VERIFIED_CHANNEL: &str = "H3";
/// Runtime-verified internal block.
pub const TIME_ALIGNMENT_VERIFIED_BLOCK: u8 = 2;
/// Runtime-verified record.
pub const TIME_ALIGNMENT_VERIFIED_RECORD: u8 = 31;
/// Functional classification.
pub const TIME_ALIGNMENT_CLASSIFICATION: EvidenceClass = EvidenceClass::VerifiedRuntime;
/// Numerical encoding classification.
pub const TIME_ALIGNMENT_ENCODING_CLASSIFICATION: EvidenceClass = EvidenceClass::Inferred;

/// DCP680-hypothesis time decode with raw/engineering values and labels.
#[derive(Debug, Clone, PartialEq)]
pub struct Dcp680Time {
    /// Raw u16 wire value.
    pub raw: u16,
    /// Milliseconds under the DCP680 candidate formatter.
    pub delay_ms: f64,
    /// Display string (`{ms:.1} ms`, matching the Python reference).
    pub display: String,
    /// Legacy confidence string preserved verbatim (`unverified-peer`).
    pub legacy_confidence: LegacyConfidence,
    /// Evidence classification (INFERRED hypothesis for ZAC-009).
    pub evidence: Evidence,
    /// Hypothesis text.
    pub hypothesis: &'static str,
}

/// Decode a raw u16 to milliseconds under the DCP680 hypothesis.
///
/// `raw < 100 -> round(raw * 0.1, 4)`; `raw >= 100 -> raw - 90`. No clamping.
pub fn decode_ms(raw: i64) -> Result<f64, CoreError> {
    let raw = require_u16("time raw", raw)?;
    if raw < 100 {
        Ok(round_to_decimals(f64::from(raw) * 0.1, 4))
    } else {
        Ok(f64::from(raw - 90))
    }
}

/// Encode milliseconds to a raw u16 under the inverse DCP680 hypothesis.
///
/// Values are rejected (not clamped) when sub-10 ms rounds outside `0..=99` or
/// when the result falls outside `100..=65535`.
pub fn encode_raw(ms: f64) -> Result<u16, CoreError> {
    let ms = require_non_negative_finite("time ms", ms)?;
    if ms < 10.0 {
        let rounded = round_ties_even_i64("time raw", ms * 10.0)?;
        let raw = require_int_range("time raw", rounded, 0, 99)?;
        u16::try_from(raw).map_err(|_| CoreError::InvalidArgument("time raw".to_owned()))
    } else {
        let rounded = round_ties_even_i64("time raw", ms + 90.0)?;
        let raw = require_int_range("time raw", rounded, 100, i64::from(u16::MAX))?;
        u16::try_from(raw).map_err(|_| CoreError::InvalidArgument("time raw".to_owned()))
    }
}

/// Decode a raw value to a [`Dcp680Time`] with hypothesis and evidence labels.
pub fn decode_time(raw: i64) -> Result<Dcp680Time, CoreError> {
    let value = require_u16("time raw", raw)?;
    let delay_ms = decode_ms(raw)?;
    Ok(Dcp680Time {
        raw: value,
        delay_ms,
        display: format!("{delay_ms:.1} ms"),
        legacy_confidence: LegacyConfidence::UnverifiedPeer,
        evidence: DCP680_EVIDENCE,
        hypothesis: HYPOTHESIS,
    })
}

/// Encode milliseconds and return the decoded DCP680-hypothesis value.
pub fn encode_time(ms: f64) -> Result<Dcp680Time, CoreError> {
    let raw = encode_raw(ms)?;
    decode_time(i64::from(raw))
}

/// Convert milliseconds to centimetres under the 343 m/s hypothesis.
pub fn ms_to_cm(ms: f64) -> Result<f64, CoreError> {
    let ms = require_non_negative_finite("ms", ms)?;
    Ok(round_to_decimals(ms * CM_PER_MS, 4))
}

/// Convert centimetres to milliseconds under the 343 m/s hypothesis.
pub fn cm_to_ms(cm: f64) -> Result<f64, CoreError> {
    let cm = require_non_negative_finite("cm", cm)?;
    Ok(round_to_decimals(cm / CM_PER_MS, 4))
}

/// Explicit DCP680 UI-range clamp helper (`0..=960` candidate).
///
/// This is never applied automatically by [`decode_ms`], [`encode_raw`] or
/// [`patch_r31_time`].
pub fn clamp_ui_raw_candidate(raw: i64) -> u16 {
    let clamped = raw.clamp(0, i64::from(UI_MAX_RAW));
    u16::try_from(clamped).unwrap_or(UI_MAX_RAW)
}

/// Patch `r31[4:6]` in an 8-byte r31 record, preserving all other bytes.
pub fn patch_r31_time(old_record: &[u8], raw: i64) -> Result<[u8; 8], CoreError> {
    let raw = require_u16("time raw", raw)?;
    let bytes: [u8; 8] = old_record
        .try_into()
        .map_err(|_| CoreError::InvalidLength {
            expected: "8-byte r31 record",
            actual: old_record.len(),
        })?;
    let mut out = bytes;
    write_u16_le(&mut out, 4, raw);
    Ok(out)
}

/// Patch `r31[4:6]` with the default H3-tested safe-value policy.
///
/// `policy == AllowUnverified` is required in addition to a u16 raw value when
/// the value is not in `{0, 5, 10, 20}`. No clamping is performed.
pub fn patch_r31_time_checked(
    old_record: &[u8],
    raw: i64,
    allow_unverified: bool,
) -> Result<[u8; 8], CoreError> {
    let value = require_u16("time raw", raw)?;
    if !is_runtime_verified_safe_u16(value) && !allow_unverified {
        return Err(CoreError::PolicyViolation(format!(
            "time-alignment raw {value} is not in the H3-tested safe set \
             {TIME_ALIGNMENT_VERIFIED_RAW_VALUES:?}; u16 0..65535 is transport range only"
        )));
    }
    patch_r31_time(old_record, raw)
}

/// Whether a raw value is in the H3 bench-tested safe set `0/5/10/20`.
pub fn raw_is_verified_safe(raw: i64) -> Result<bool, CoreError> {
    let raw = require_u16("time raw", raw)?;
    Ok(is_runtime_verified_safe_u16(raw))
}

fn is_runtime_verified_safe_u16(raw: u16) -> bool {
    TIME_ALIGNMENT_VERIFIED_RAW_VALUES
        .iter()
        .any(|value| u32::from(raw) == *value)
}

/// Provisional delay seconds for a raw value: `raw / 48000`.
///
/// Covers the u16 transport range only; it does not make a value safe to
/// write. The encoding is INFERRED and the internal sample rate is not
/// independently verified.
pub fn inferred_delay_seconds(raw: i64) -> Result<f64, CoreError> {
    let raw = require_u16("time raw", raw)?;
    Ok(f64::from(raw) / f64::from(TIME_ALIGNMENT_SAMPLE_RATE_HZ))
}

/// Provisional delay milliseconds for a raw value: `(raw / 48000) * 1000`.
pub fn inferred_delay_ms(raw: i64) -> Result<f64, CoreError> {
    Ok(inferred_delay_seconds(raw)? * 1000.0)
}

/// Nearest u16 raw for a non-negative delay under the provisional 48 kHz fit.
///
/// Rejects negative or above-u16-ceiling values; never clamps.
pub fn raw_from_delay_seconds(delay_seconds: f64) -> Result<u16, CoreError> {
    let delay_seconds = require_non_negative_finite("delay_seconds", delay_seconds)?;
    let max_seconds = f64::from(u16::MAX) / f64::from(TIME_ALIGNMENT_SAMPLE_RATE_HZ);
    if delay_seconds > max_seconds {
        return Err(CoreError::OutOfRange {
            field: "delay_seconds",
            value: format!("{delay_seconds}"),
            min: "0".to_owned(),
            max: format!("{max_seconds}"),
        });
    }
    let rounded = round_ties_even_i64(
        "time raw",
        delay_seconds * f64::from(TIME_ALIGNMENT_SAMPLE_RATE_HZ),
    )?;
    let raw = require_u16("time raw", rounded)?;
    Ok(raw)
}

/// Nearest u16 raw for a non-negative delay in milliseconds (provisional fit).
pub fn raw_from_delay_ms(delay_ms: f64) -> Result<u16, CoreError> {
    let delay_ms = require_non_negative_finite("delay_ms", delay_ms)?;
    raw_from_delay_seconds(delay_ms / 1000.0)
}
