//! Offline nominal PEQ frequency-response model and cascade helpers.
//!
//! This is the shared implementation of the documented RBJ peaking-biquad
//! nominal model (`zac009-simulator` re-exports it unchanged). It is an
//! **INFERRED_NOMINAL_MODEL**, not a calibrated hardware measurement and not
//! evidence about ZAC-009 DSP internals: standard RBJ peaking biquad,
//! octave-bandwidth `Q = sqrt(2**N) / (2**N - 1)`, assumed sample rate
//! (default 48 kHz). Returned values carry the explicit `nominal-unmeasured`
//! label and `measured = false`.

use std::fmt;

use crate::complex::Complex;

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
    /// candidate `oct = round(raw*0.01 + 0.05, 4)`.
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
    /// Finite inputs produced non-finite model coefficients or response
    /// (for example an extreme gain whose `10^(gain/40)` overflows).
    ModelOverflow {
        /// Parameter or computation that overflowed.
        field: &'static str,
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
            Self::ModelOverflow { field } => {
                write!(f, "{field} produced non-finite nominal model coefficients")
            }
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

/// Complex frequency response of a nominal band at one frequency.
#[derive(Debug, Clone, PartialEq)]
pub struct NominalPeqBandComplexResponse {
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
    /// Complex frequency response `H(e^{jw})` at `freq_hz`.
    pub response: Complex,
    /// Linear magnitude `|H|`.
    pub magnitude: f64,
    /// Magnitude in dB (`20 log10 |H|`), `-inf` only if magnitude underflows to 0.
    pub magnitude_db: f64,
    /// Principal phase in radians, in `(-pi, pi]`.
    pub phase_rad: f64,
}

impl NominalPeqBandComplexResponse {
    /// Convenience accessor returning `false` (never measured).
    #[must_use]
    pub const fn is_measured(&self) -> bool {
        self.measured
    }
}

/// One nominal RBJ peaking band for cascade evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeqBandSpec {
    /// Center frequency in Hz (must be below Nyquist for the sample rate).
    pub center_hz: f64,
    /// Gain in dB (finite).
    pub gain_db: f64,
    /// Bandwidth/Q specification.
    pub bandwidth: Bandwidth,
}

impl PeqBandSpec {
    /// Construct a band specification. Validation happens at evaluation time.
    #[must_use]
    pub const fn new(center_hz: f64, gain_db: f64, bandwidth: Bandwidth) -> Self {
        Self {
            center_hz,
            gain_db,
            bandwidth,
        }
    }
}

/// Error from cascade evaluation, carrying the failing band index when
/// applicable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CascadeError {
    /// Error validating the sample rate or a query frequency.
    Response(PeqResponseError),
    /// Error validating or evaluating a specific band.
    Band {
        /// Index into the band slice.
        index: usize,
        /// Underlying model error.
        source: PeqResponseError,
    },
}

impl fmt::Display for CascadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Response(error) => write!(f, "{error}"),
            Self::Band { index, source } => write!(f, "band[{index}]: {source}"),
        }
    }
}

impl std::error::Error for CascadeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Response(error) | Self::Band { source: error, .. } => Some(error),
        }
    }
}

/// Labeled nominal cascade response (complex product plus dB sum).
#[derive(Debug, Clone, PartialEq)]
pub struct NominalPeqCascadeResponse {
    /// Always [`PEQ_RESPONSE_LABEL`].
    pub label: &'static str,
    /// Always [`PEQ_RESPONSE_CLASSIFICATION`].
    pub classification: &'static str,
    /// Always [`PEQ_RESPONSE_MODEL`].
    pub model: &'static str,
    /// Always [`PEQ_RESPONSE_ASSUMPTIONS`].
    pub assumptions: &'static str,
    /// Always `false`: nominal cascade, not measured.
    pub measured: bool,
    /// Sample rate used for evaluation.
    pub sample_rate_hz: f64,
    /// Query frequencies in Hz.
    pub freqs_hz: Vec<f64>,
    /// Bands evaluated in order.
    pub bands: Vec<PeqBandSpec>,
    /// Complex product response for each frequency.
    pub complex_response: Vec<Complex>,
    /// Magnitude in dB derived from the complex product.
    pub magnitude_db: Vec<f64>,
    /// Principal phase in radians for the complex product.
    pub phase_rad: Vec<f64>,
    /// Sum of individual band dB responses (empty bands => 0.0 per point).
    pub summed_band_db: Vec<f64>,
}

impl NominalPeqCascadeResponse {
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

fn validate_frequency(freq_hz: f64, sample_rate_hz: f64) -> Result<f64, PeqResponseError> {
    let freq_hz = require_positive_finite("freq_hz", freq_hz)?;
    let nyquist = sample_rate_hz / 2.0;
    if freq_hz > nyquist {
        return Err(PeqResponseError::AtOrAboveNyquist {
            field: "freq_hz",
            value: freq_hz.to_string(),
            nyquist: nyquist.to_string(),
        });
    }
    Ok(freq_hz)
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

const BANDWIDTH_STEP_OCT: f64 = 0.01;
const BANDWIDTH_OFFSET_OCT: f64 = 0.05;

/// Round a finite float to `digits` decimals using Rust's decimal formatting
/// (ties-to-even on the exact binary value), matching Python `round`.
fn round_to_decimals(value: f64, digits: usize) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let rendered = format!("{value:.digits$}");
    rendered.parse::<f64>().unwrap_or(value)
}

/// Decode a raw u16 bandwidth word with the INFERRED candidate
/// `oct = round(raw*0.01 + 0.05, 4)`.
///
/// Values outside `0..=65535` are rejected, never clamped.
pub fn bandwidth_raw_to_oct(raw: i64) -> Result<f64, PeqResponseError> {
    if !(0..=65_535).contains(&raw) {
        return Err(PeqResponseError::OutOfRange {
            field: "bandwidth_raw",
            value: raw.to_string(),
            min: "0".to_owned(),
            max: "65535".to_owned(),
        });
    }
    Ok(round_to_decimals(
        (raw as f64) * BANDWIDTH_STEP_OCT + BANDWIDTH_OFFSET_OCT,
        4,
    ))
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

struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a0: f64,
    a1: f64,
    a2: f64,
}

fn validate_band_parameters(
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<(BiquadCoeffs, f64), PeqResponseError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
    let center_hz = require_positive_finite("center_hz", center_hz)?;
    let nyquist = sample_rate_hz / 2.0;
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
    if !amp.is_finite() || amp <= 0.0 {
        return Err(PeqResponseError::ModelOverflow { field: "gain_db" });
    }
    let w0 = 2.0 * std::f64::consts::PI * center_hz / sample_rate_hz;
    let alpha = w0.sin() / (2.0 * q_value);
    let coeffs = BiquadCoeffs {
        b0: 1.0 + alpha * amp,
        b1: -2.0 * w0.cos(),
        b2: 1.0 - alpha * amp,
        a0: 1.0 + alpha / amp,
        a1: -2.0 * w0.cos(),
        a2: 1.0 - alpha / amp,
    };
    if !alpha.is_finite()
        || !coeffs.b0.is_finite()
        || !coeffs.b1.is_finite()
        || !coeffs.b2.is_finite()
        || !coeffs.a0.is_finite()
        || !coeffs.a1.is_finite()
        || !coeffs.a2.is_finite()
    {
        return Err(PeqResponseError::ModelOverflow { field: "bandwidth" });
    }
    Ok((coeffs, w0))
}

fn evaluate_band(coeffs: &BiquadCoeffs, w: f64) -> Result<Complex, PeqResponseError> {
    if !w.is_finite() {
        return Err(PeqResponseError::ModelOverflow { field: "frequency" });
    }
    let z1 = Complex::from_polar(1.0, -w);
    let z2 = z1 * z1;
    let numerator = Complex::new(coeffs.b0, 0.0) + z1.scale(coeffs.b1) + z2.scale(coeffs.b2);
    let denominator = Complex::new(coeffs.a0, 0.0) + z1.scale(coeffs.a1) + z2.scale(coeffs.a2);
    let denom_mag2 = denominator.norm_sqr();
    if denom_mag2 == 0.0 || !denom_mag2.is_finite() {
        return Err(PeqResponseError::ModelOverflow {
            field: "response_denominator",
        });
    }
    let response = numerator
        .checked_div(denominator)
        .ok_or(PeqResponseError::ModelOverflow { field: "response" })?;
    Ok(response)
}

fn validated_band_complex(
    freq_hz: f64,
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<Complex, PeqResponseError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
    let freq_hz = validate_frequency(freq_hz, sample_rate_hz)?;
    let (coeffs, _) = validate_band_parameters(center_hz, gain_db, bandwidth, sample_rate_hz)?;
    let w = 2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz;
    evaluate_band(&coeffs, w)
}

/// Nominal RBJ peaking-EQ complex response `H(e^{jw})` at one frequency.
///
/// Validation matches [`peq_band_response_db`]; finite inputs that overflow
/// the model coefficients return [`PeqResponseError::ModelOverflow`]. The
/// result is a nominal model prediction, not a measurement.
pub fn peq_band_response_complex(
    freq_hz: f64,
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<Complex, PeqResponseError> {
    validated_band_complex(freq_hz, center_hz, gain_db, bandwidth, sample_rate_hz)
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
    let response = validated_band_complex(freq_hz, center_hz, gain_db, bandwidth, sample_rate_hz)?;
    Ok(response.magnitude_db())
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

/// Nominal RBJ peaking-EQ complex response for a sequence of frequencies.
pub fn peq_response_complex(
    freqs_hz: &[f64],
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<Vec<Complex>, PeqResponseError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
    let (coeffs, _) = validate_band_parameters(center_hz, gain_db, bandwidth, sample_rate_hz)?;
    let mut out = Vec::with_capacity(freqs_hz.len());
    for &freq_hz in freqs_hz {
        let freq_hz = validate_frequency(freq_hz, sample_rate_hz)?;
        let w = 2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz;
        out.push(evaluate_band(&coeffs, w)?);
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

/// Labeled nominal single-frequency complex prediction.
pub fn nominal_peq_band_complex_response(
    freq_hz: f64,
    center_hz: f64,
    gain_db: f64,
    bandwidth: Bandwidth,
    sample_rate_hz: f64,
) -> Result<NominalPeqBandComplexResponse, PeqResponseError> {
    let response =
        peq_band_response_complex(freq_hz, center_hz, gain_db, bandwidth, sample_rate_hz)?;
    let (magnitude, phase_rad) = response.to_polar();
    let (label, classification, model, assumptions) = nominal_labels();
    Ok(NominalPeqBandComplexResponse {
        label,
        classification,
        model,
        assumptions,
        measured: false,
        freq_hz,
        response,
        magnitude,
        magnitude_db: response.magnitude_db(),
        phase_rad,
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

fn validate_cascade_bands(
    bands: &[PeqBandSpec],
    sample_rate_hz: f64,
) -> Result<Vec<BiquadCoeffs>, CascadeError> {
    let mut coeffs = Vec::with_capacity(bands.len());
    for (index, band) in bands.iter().enumerate() {
        let (band_coeffs, _) =
            validate_band_parameters(band.center_hz, band.gain_db, band.bandwidth, sample_rate_hz)
                .map_err(|source| CascadeError::Band { index, source })?;
        coeffs.push(band_coeffs);
    }
    Ok(coeffs)
}

fn validate_cascade_frequencies(freqs_hz: &[f64], sample_rate_hz: f64) -> Result<(), CascadeError> {
    for &freq_hz in freqs_hz {
        validate_frequency(freq_hz, sample_rate_hz).map_err(CascadeError::Response)?;
    }
    Ok(())
}

fn evaluate_cascade_at(
    freq_hz: f64,
    coeffs: &[BiquadCoeffs],
    sample_rate_hz: f64,
) -> Result<Complex, CascadeError> {
    let w = 2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz;
    let mut product = Complex::one();
    for (index, band_coeffs) in coeffs.iter().enumerate() {
        let response =
            evaluate_band(band_coeffs, w).map_err(|source| CascadeError::Band { index, source })?;
        product = product * response;
    }
    if !product.is_finite() {
        return Err(CascadeError::Response(PeqResponseError::ModelOverflow {
            field: "cascade_response",
        }));
    }
    Ok(product)
}

/// Complex cascade response (product of bands) for each frequency.
///
/// An empty band slice yields `1 + 0i` at every validated frequency after
/// validating the sample rate and frequency grid. Bands are validated even
/// when the frequency slice is empty.
pub fn peq_cascade_complex_response(
    freqs_hz: &[f64],
    bands: &[PeqBandSpec],
    sample_rate_hz: f64,
) -> Result<Vec<Complex>, CascadeError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz).map_err(CascadeError::Response)?;
    let coeffs = validate_cascade_bands(bands, sample_rate_hz)?;
    validate_cascade_frequencies(freqs_hz, sample_rate_hz)?;
    let mut out = Vec::with_capacity(freqs_hz.len());
    for &freq_hz in freqs_hz {
        out.push(evaluate_cascade_at(freq_hz, &coeffs, sample_rate_hz)?);
    }
    Ok(out)
}

/// Cascade response in dB derived from the complex product magnitude.
pub fn peq_cascade_response_db(
    freqs_hz: &[f64],
    bands: &[PeqBandSpec],
    sample_rate_hz: f64,
) -> Result<Vec<f64>, CascadeError> {
    Ok(
        peq_cascade_complex_response(freqs_hz, bands, sample_rate_hz)?
            .into_iter()
            .map(Complex::magnitude_db)
            .collect(),
    )
}

/// Cascade response in dB as the arithmetic sum of individual band dB curves.
///
/// Empty bands yield `0.0` per validated frequency. Mathematically equal to
/// [`peq_cascade_response_db`] (within floating-point rounding) because dB is
/// additive under complex multiplication; both are provided to cross-check.
pub fn peq_cascade_db_sum(
    freqs_hz: &[f64],
    bands: &[PeqBandSpec],
    sample_rate_hz: f64,
) -> Result<Vec<f64>, CascadeError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz).map_err(CascadeError::Response)?;
    let coeffs = validate_cascade_bands(bands, sample_rate_hz)?;
    validate_cascade_frequencies(freqs_hz, sample_rate_hz)?;
    let mut out = vec![0.0_f64; freqs_hz.len()];
    for (index, band_coeffs) in coeffs.iter().enumerate() {
        for (out_db, &freq_hz) in out.iter_mut().zip(freqs_hz) {
            let w = 2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz;
            let response = evaluate_band(band_coeffs, w)
                .map_err(|source| CascadeError::Band { index, source })?;
            *out_db += response.magnitude_db();
        }
    }
    Ok(out)
}

/// Labeled nominal cascade response including both the complex-product dB and
/// the summed band dB curves for consistency checks.
pub fn nominal_peq_cascade_response(
    freqs_hz: &[f64],
    bands: &[PeqBandSpec],
    sample_rate_hz: f64,
) -> Result<NominalPeqCascadeResponse, CascadeError> {
    let sample_rate_hz = validate_sample_rate(sample_rate_hz).map_err(CascadeError::Response)?;
    let complex_response = peq_cascade_complex_response(freqs_hz, bands, sample_rate_hz)?;
    let summed_band_db = peq_cascade_db_sum(freqs_hz, bands, sample_rate_hz)?;
    let magnitude_db = complex_response
        .iter()
        .copied()
        .map(Complex::magnitude_db)
        .collect();
    let phase_rad = complex_response.iter().copied().map(Complex::arg).collect();
    let (label, classification, model, assumptions) = nominal_labels();
    Ok(NominalPeqCascadeResponse {
        label,
        classification,
        model,
        assumptions,
        measured: false,
        sample_rate_hz,
        freqs_hz: freqs_hz.to_vec(),
        bands: bands.to_vec(),
        complex_response,
        magnitude_db,
        phase_rad,
        summed_band_db,
    })
}
