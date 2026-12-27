//! Level/phase unit conversions with explicit validation.
//!
//! These helpers never clamp out-of-range inputs and never claim calibrated
//! SPL: dB values here are relative amplitude ratios unless an external,
//! validated calibration chain supplies absolute reference data.

use std::fmt;

/// Validation error for unit conversions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitError {
    /// Input was NaN or infinite.
    NonFinite {
        /// Parameter name.
        field: &'static str,
    },
    /// Input must be non-negative.
    Negative {
        /// Parameter name.
        field: &'static str,
    },
    /// Input must be strictly positive.
    NotPositive {
        /// Parameter name.
        field: &'static str,
    },
    /// Conversion overflowed finite `f64` range.
    Overflow {
        /// Parameter or operation name.
        field: &'static str,
    },
}

impl fmt::Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field } => write!(f, "{field} must be finite"),
            Self::Negative { field } => write!(f, "{field} must be >= 0"),
            Self::NotPositive { field } => write!(f, "{field} must be > 0"),
            Self::Overflow { field } => write!(f, "{field} overflowed finite f64 range"),
        }
    }
}

impl std::error::Error for UnitError {}

fn require_finite(field: &'static str, value: f64) -> Result<f64, UnitError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(UnitError::NonFinite { field })
    }
}

/// Convert a non-negative linear magnitude ratio to dB (`20 log10`).
///
/// Zero maps to negative infinity; negative, NaN and infinite inputs are
/// rejected.
pub fn linear_to_db(linear: f64) -> Result<f64, UnitError> {
    let linear = require_finite("linear", linear)?;
    if linear < 0.0 {
        return Err(UnitError::Negative { field: "linear" });
    }
    if linear == 0.0 {
        return Ok(f64::NEG_INFINITY);
    }
    Ok(20.0 * linear.log10())
}

/// Convert dB amplitude ratio to linear magnitude (`10^(db/20)`).
///
/// Non-finite dB or overflow to infinity is rejected.
pub fn db_to_linear(db: f64) -> Result<f64, UnitError> {
    let db = require_finite("db", db)?;
    let linear = 10.0_f64.powf(db / 20.0);
    if !linear.is_finite() {
        return Err(UnitError::Overflow { field: "db" });
    }
    Ok(linear)
}

/// Convert phase in degrees to radians.
pub fn phase_degrees_to_radians(degrees: f64) -> Result<f64, UnitError> {
    let degrees = require_finite("phase_deg", degrees)?;
    Ok(degrees.to_radians())
}

/// Convert phase in radians to degrees.
pub fn phase_radians_to_degrees(radians: f64) -> Result<f64, UnitError> {
    let radians = require_finite("phase_rad", radians)?;
    Ok(radians.to_degrees())
}

/// Angular frequency in radians per sample for a frequency and sample rate.
///
/// `sample_rate_hz` must be positive finite; `freq_hz` must be finite and in
/// `[0, sample_rate_hz / 2]`.
pub fn hz_to_radians_per_sample(freq_hz: f64, sample_rate_hz: f64) -> Result<f64, UnitError> {
    let freq_hz = require_finite("freq_hz", freq_hz)?;
    let sample_rate_hz = require_finite("sample_rate_hz", sample_rate_hz)?;
    if sample_rate_hz <= 0.0 {
        return Err(UnitError::NotPositive {
            field: "sample_rate_hz",
        });
    }
    if freq_hz < 0.0 {
        return Err(UnitError::Negative { field: "freq_hz" });
    }
    if freq_hz > sample_rate_hz / 2.0 {
        return Err(UnitError::Overflow { field: "freq_hz" });
    }
    Ok(2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz)
}
