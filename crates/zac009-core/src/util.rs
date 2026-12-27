//! Internal numeric validation and Python-compatible rounding helpers.

use crate::error::CoreError;

pub(crate) fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

pub(crate) fn write_u16_le(out: &mut [u8], offset: usize, value: u16) {
    let encoded = value.to_le_bytes();
    out[offset] = encoded[0];
    out[offset + 1] = encoded[1];
}

pub(crate) fn require_finite(field: &'static str, value: f64) -> Result<f64, CoreError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CoreError::NotFinite { field })
    }
}

pub(crate) fn require_non_negative_finite(
    field: &'static str,
    value: f64,
) -> Result<f64, CoreError> {
    let value = require_finite(field, value)?;
    if value < 0.0 {
        return Err(CoreError::OutOfRange {
            field,
            value: format!("{value}"),
            min: "0".to_owned(),
            max: "infinity".to_owned(),
        });
    }
    Ok(value)
}

pub(crate) fn require_int_range(
    field: &'static str,
    value: i64,
    min: i64,
    max: i64,
) -> Result<i64, CoreError> {
    if value < min || value > max {
        return Err(CoreError::OutOfRange {
            field,
            value: value.to_string(),
            min: min.to_string(),
            max: max.to_string(),
        });
    }
    Ok(value)
}

pub(crate) fn require_u16(field: &'static str, value: i64) -> Result<u16, CoreError> {
    let value = require_int_range(field, value, 0, i64::from(u16::MAX))?;
    u16::try_from(value).map_err(|_| CoreError::OutOfRange {
        field,
        value: value.to_string(),
        min: "0".to_owned(),
        max: "65535".to_owned(),
    })
}

/// Round a finite float to the nearest integer with ties to even, matching
/// Python's `int(round(x))` on the exact binary value.
pub(crate) fn round_ties_even_i64(field: &'static str, value: f64) -> Result<i64, CoreError> {
    let value = require_finite(field, value)?;
    let rounded = value.round_ties_even();
    if rounded < i64::MIN as f64 || rounded > i64::MAX as f64 {
        return Err(CoreError::OutOfRange {
            field,
            value: format!("{value}"),
            min: i64::MIN.to_string(),
            max: i64::MAX.to_string(),
        });
    }
    Ok(rounded as i64)
}

/// Round a finite float to `digits` decimal places with ties to even on the
/// exact binary value, matching Python's `round(x, digits)` for the small
/// digit counts used by the reference codecs.
pub(crate) fn round_to_decimals(value: f64, digits: usize) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let rendered = format!("{value:.digits$}");
    rendered.parse::<f64>().unwrap_or(value)
}
