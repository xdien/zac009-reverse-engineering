//! Offline nominal PEQ frequency-response model.
//!
//! Port of `python-zac009/zac009_sdk/peq_response.py`. This is an
//! **INFERRED_NOMINAL_MODEL**, not a calibrated hardware measurement and not
//! evidence about ZAC-009 DSP internals: standard RBJ peaking biquad,
//! octave-bandwidth `Q = sqrt(2**N) / (2**N - 1)`, assumed sample rate
//! (default 48 kHz). Returned [`NominalPeqResponse`] values carry the explicit
//! `nominal-unmeasured` label and `measured = false`.

use std::fmt;

/// Default assumed sample rate (Hz).
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

/// Nominal model description matching the Python reference.
pub const PEQ_RESPONSE_MODEL: &str =
    "RBJ peaking biquad with octave-bandwidth Q = sqrt(2**N)/(2**N - 1)";

/// Evidence/classification label matching the Python reference.
pub const PEQ_RESPONSE_CLASSIFICATION: &str = "INFERRED_NOMINAL_MODEL";

/// Explicit result label: nominal prediction, not a measured value.
pub const PEQ_RESPONSE_LABEL: &str = "nominal-unmeasured";

/// Nominal model assumptions and evidence limits.
pub const PEQ_RESPONSE_ASSUMPTIONS: &str = "Nominal/inferred model, not calibrated hardware \
fact: standard RBJ peaking EQ, octave-bandwidth Q = sqrt(2**N)/(2**N - 1), fs=48000 Hz assumed.  \
Tested PEQ runtime evidence is limited to H3 Bank04 block2 r17 (TEST-010/012/013).";

/// How the filter bandwidth is specified: exactly one choice by type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bandwidth {
    /// Bandwidth in octaves (must be finite, positive, at most 64).
    Octaves(f64),
    /// Raw u16 transport word (0..=65535) interpreted with the INFERRED
    /// candidate `oct = raw*0.01 + 0.05` (rounded to 4 decimals).
    Raw(i64),
    /// Quality factor Q directly (must be finite and positive).
    Q(f64),
}

/// Validation error for nominal PEQ response calculations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeqResponseError {
    /// Floating-point input was NaN or infinite.
    NonFinite {
        /// Parameter name.
        field: &'static str,
    },
    /// Floating-point input must be strictly positive.
    NotPositive {
        /// Parameter name.
        field: &'static str,
    },
    /// Numeric input lies outside the model's accepted range.
    OutOfRange {
        /// Parameter name.
        field: &'static str,
        /// Rendered rejected value.
        value: String,
        /// Inclusive lower bound.
        min: String,
        /// Inclusive upper bound.
        max: String,
    },
    /// A frequency is above or at the configured Nyquist limit.
    AtOrAboveNyquist {
        /// Parameter name.
        field: &'static str,
        /// Rendered rejected value.
        value: String,
        /// Rendered Nyquist limit.
        nyquist: String,
    },
}

impl fmt::Display for PeqResponseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field } => write!(f, "{field} must be finite"),
            Self::NotPositive { field } => write!(f, "{field} must be > 0"),
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => write!(f, "{field} value {value} outside {min}..{max}"),
            Self::AtOrAboveNyquist {
                field,
                value,
                nyquist,
            } => write!(f, "{field} value {value} is not below Nyquist {nyquist}"),
        }
    }
}

impl std::error::Error for PeqResponseError {}

/// Nominal sequence response with explicit model/evidence labels.
#[derive(Debug, Clone, PartialEq)]
pub struct NominalPeqResponse {
    /// Always [`PEQ_RESPONSE_LABEL`] (`nominal-unmeasured`).
    pub label: &'static str,
    /// Always [`PEQ_RESPONSE_CLASSIFICATION`].
    pub classification: &'static str,
    /// Always [`PEQ_RESPONSE_MODEL`].
    pub model: &'static str,
    /// Always [`PEQ_RESPONSE_ASSUMPTIONS`].
    pub assumptions: &'static str,
    /// Always `false`: nominal model output, not measured.
    pub measured: bool,
    /// Query frequencies in Hz.
    pub freqs_hz: Vec<f64>,
    /// Predicted relative response in dB (or B-minus-A delta for delta calls).
    pub response_db: Vec<f64>,
}

impl NominalPeqResponse {
    /// Convenience accessor returning `false` (never measured).
    #[must_use]
    pub const fn is_measured(&self) -> bool {
        self.measured
    }
}

/// Nominal single-frequency response with explicit labels.
#[derive(Debug, Clone, PartialEq)]
pub struct NominalPeqBandResponse {
    /// Always [`PEQ_RESPONSE_LABEL`].
    pub label: &'static str,
    /// Always [`PEQ_RESPONSE_CLASSIFICATION`].
    pub classification: &'static str,
    /// Always [`PEQ_RESPONSE_MODEL`].
    pub model: &'static str,
    /// Always [`PEQ_RESPONSE_ASSUMPTIONS`].
    pub assumptions: &'static str,
    /// Always `false`.
    pub measured: bool,
    /// Query frequency in Hz.
    pub freq_hz: f64,
    /// Predicted response in dB.
    pub response_db: f64,
}

impl NominalPeqBandResponse {
    /// Convenience accessor returning `false` (never measured).
    #[must_use]
    pub const fn is_measured(&self) -> bool {
        self.measured
    }
}

fn require_finite(field: &'static str, value: f64) -> Result<f64, PeqResponseError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(PeqResponseError::NonFinite { field })
    }
}

fn require_positive_finite(field: &'static str, value: f64) -> Result<f64, PeqResponseError> {
    let value = require_finite(field, value)?;
    if value <= 0.0 {
        return Err(PeqResponseError::NotPositive { field });
    }
    Ok(value)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, PeqResponseError> {
    require_positive_finite("sample_rate_hz", sample_rate_hz)
}

/// Map octave bandwidth `N` to `Q = sqrt(2**N) / (2**N - 1)`.
///
/// `bandwidth_oct` must be finite, positive and at most 64.
pub fn bandwidth_oct_to_q(bandwidth_oct: f64) -> Result<f64, PeqResponseError> {
    let bandwidth_oct = require_positive_finite("bandwidth_oct", bandwidth_oct)?;
    if bandwidth_oct > 64.0 {
        return Err(PeqResponseError::OutOfRange {
            field: "bandwidth_oct",
            value: bandwidth_oct.to_string(),
            min: "0".to_owned(),
            max: "64".to_owned(),
        });
    }
    let oct_power = 2.0_f64.powf(bandwidth_oct);
    Ok(oct_power.sqrt() / (oct_power - 1.0))
}

/// Decode a raw u16 bandwidth word with the INFERRED candidate
/// `oct = round(raw*0.01 + 0.05, 4)`.
///
/// Reuses the Phase 1 core codec for exact Python-equivalent rounding.
pub fn bandwidth_raw_to_oct(raw: i64) -> Result<f64, PeqResponseError> {
    zac009_core::fields::peq::bandwidth_raw_to_oct(raw).map_err(|_| PeqResponseError::OutOfRange {
        field: "bandwidth_raw",
        value: raw.to_string(),
        min: "0".to_owned(),
        max: "65535".to_owned(),
    })
}

fn resolve_q(bandwidth: Bandwidth) -> Result<f64, PeqResponseError> {
    match bandwidth {
        Bandwidth::Octaves(octaves) => bandwidth_oct_to_q(octaves),
        Bandwidth::Raw(raw) => {
            let octaves = bandwidth_raw_to_oct(raw)?;
            bandwidth_oct_to_q(octaves)
        }
        Bandwidth::Q(q) => require_positive_finite("q", q),
    }
}

/// Nominal RBJ peaking-EQ response in dB at one frequency.
///
/// Validation matches `peq_response.py`: positive finite sample rate and
/// frequencies, `freq_hz <= fs/2`, `center_hz < fs/2`, finite gain, and a
/// valid [`Bandwidth`] choice. The value is a nominal model prediction, not a
/// measurement.
pub fn peq_band_response_db(
    freq_hz: f64,
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<f64, PeqResponseError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
    let freq_hz = require_positive_finite("freq_hz", freq_hz)?;
    let center_hz = require_positive_finite("center_hz", center_hz)?;
    let nyquist = sample_rate_hz / 2.0;
    if freq_hz > nyquist {
        return Err(PeqResponseError::AtOrAboveNyquist {
            field: "freq_hz",
            value: freq_hz.to_string(),
            nyquist: nyquist.to_string(),
        });
    }
    if center_hz >= nyquist {
        return Err(PeqResponseError::AtOrAboveNyquist {
            field: "center_hz",
            value: center_hz.to_string(),
            nyquist: nyquist.to_string(),
        });
    }
    let gain_db = require_finite("gain_db", gain_db)?;
    let q_value = resolve_q(bandwidth)?;

    let amp = 10.0_f64.powf(gain_db / 40.0);
    let w0 = 2.0 * std::f64::consts::PI * center_hz / sample_rate_hz;
    let w = 2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz;
    let alpha = w0.sin() / (2.0 * q_value);
    let b0 = 1.0 + alpha * amp;
    let b1 = -2.0 * w0.cos();
    let b2 = 1.0 - alpha * amp;
    let a0 = 1.0 + alpha / amp;
    let a1 = -2.0 * w0.cos();
    let a2 = 1.0 - alpha / amp;

    let (z1_re, z1_im) = {
        let theta = -w;
        (theta.cos(), theta.sin())
    };
    let z2_re = z1_re * z1_re - z1_im * z1_im;
    let z2_im = 2.0 * z1_re * z1_im;
    let num_re = b0 + b1 * z1_re + b2 * z2_re;
    let num_im = b1 * z1_im + b2 * z2_im;
    let den_re = a0 + a1 * z1_re + a2 * z2_re;
    let den_im = a1 * z1_im + a2 * z2_im;
    let denom_mag2 = den_re * den_re + den_im * den_im;
    let div_re = (num_re * den_re + num_im * den_im) / denom_mag2;
    let div_im = (num_im * den_re - num_re * den_im) / denom_mag2;
    let magnitude = div_re.hypot(div_im);
    if magnitude <= 0.0 {
        return Ok(f64::NEG_INFINITY);
    }
    Ok(20.0 * magnitude.log10())
}

/// Nominal RBJ peaking-EQ response in dB for a sequence of frequencies.
pub fn peq_response_db(
    freqs_hz: &[f64],
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<Vec<f64>, PeqResponseError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
    let mut out = Vec::with_capacity(freqs_hz.len());
    for &freq_hz in freqs_hz {
        out.push(peq_band_response_db(
            freq_hz,
            center_hz,
            gain_db,
            bandwidth,
            sample_rate_hz,
        )?);
    }
    Ok(out)
}

/// Nominal B-minus-A response difference in dB at one frequency.
pub fn peq_band_response_delta_db(
    freq_hz: f64,
    center_a_hz: f64,
    center_b_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<f64, PeqResponseError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
    let a = peq_band_response_db(freq_hz, center_a_hz, gain_db, bandwidth, sample_rate_hz)?;
    let b = peq_band_response_db(freq_hz, center_b_hz, gain_db, bandwidth, sample_rate_hz)?;
    Ok(b - a)
}

/// Nominal B-minus-A response difference in dB for a sequence of frequencies.
pub fn peq_response_delta_db(
    freqs_hz: &[f64],
    center_a_hz: f64,
    center_b_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<Vec<f64>, PeqResponseError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
    let a_curve = peq_response_db(freqs_hz, center_a_hz, gain_db, bandwidth, sample_rate_hz)?;
    let b_curve = peq_response_db(freqs_hz, center_b_hz, gain_db, bandwidth, sample_rate_hz)?;
    Ok(b_curve
        .into_iter()
        .zip(a_curve)
        .map(|(b, a)| b - a)
        .collect())
}

fn nominal_labels() -> (&'static str, &'static str, &'static str, &'static str) {
    (
        PEQ_RESPONSE_LABEL,
        PEQ_RESPONSE_CLASSIFICATION,
        PEQ_RESPONSE_MODEL,
        PEQ_RESPONSE_ASSUMPTIONS,
    )
}

/// Labeled nominal single-frequency prediction.
pub fn nominal_peq_band_response_db(
    freq_hz: f64,
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<NominalPeqBandResponse, PeqResponseError> {
    let response_db = peq_band_response_db(freq_hz, center_hz, gain_db, bandwidth, sample_rate_hz)?;
    let (label, classification, model, assumptions) = nominal_labels();
    Ok(NominalPeqBandResponse {
        label,
        classification,
        model,
        assumptions,
        measured: false,
        freq_hz,
        response_db,
    })
}

/// Labeled nominal sequence prediction.
pub fn nominal_peq_response_db(
    freqs_hz: &[f64],
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<NominalPeqResponse, PeqResponseError> {
    let response_db = peq_response_db(freqs_hz, center_hz, gain_db, bandwidth, sample_rate_hz)?;
    let (label, classification, model, assumptions) = nominal_labels();
    Ok(NominalPeqResponse {
        label,
        classification,
        model,
        assumptions,
        measured: false,
        freqs_hz: freqs_hz.to_vec(),
        response_db,
    })
}

/// Labeled nominal B-minus-A sequence prediction.
pub fn nominal_peq_response_delta_db(
    freqs_hz: &[f64],
    center_a_hz: f64,
    center_b_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<NominalPeqResponse, PeqResponseError> {
    let response_db = peq_response_delta_db(
        freqs_hz,
        center_a_hz,
        center_b_hz,
        gain_db,
        bandwidth,
        sample_rate_hz,
    )?;
    let (label, classification, model, assumptions) = nominal_labels();
    Ok(NominalPeqResponse {
        label,
        classification,
        model,
        assumptions,
        measured: false,
        freqs_hz: freqs_hz.to_vec(),
        response_db,
    })
}
