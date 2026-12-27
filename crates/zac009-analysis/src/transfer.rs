//! Offline transfer-response estimation by regularized FFT deconvolution.
//!
//! This module operates only on caller-supplied sample blocks (imported files
//! or synthetic tests). It never captures audio, never talks to a device and
//! never claims calibrated SPL. Results are relative, uncalibrated estimates
//! of `Y(f) / X(f)` for identical-length, same-rate input/output blocks.

use std::cmp::Ordering;

use crate::complex::Complex;
use crate::fft::{
    FftLengthPolicy, MAX_FFT_LENGTH, SignalError, fft_radix2, ifft_radix2, plan_transform_length,
};
use crate::window::{Window, WindowKind};

/// Explicit label for single-frame transfer estimates.
pub const TRANSFER_RESPONSE_LABEL: &str = "relative-transfer-uncalibrated";
/// Evidence classification for derived transfer estimates.
pub const TRANSFER_RESPONSE_CLASSIFICATION: &str = "OFFLINE_DERIVED_UNCALIBRATED";
/// Human-readable scope/limits note.
pub const TRANSFER_RESPONSE_NOTE: &str = "Relative response estimated by regularized FFT \
deconvolution of imported or synthetic input/output blocks. Not calibrated SPL or absolute \
accuracy; single-frame coherence is unavailable (use >= 2 frame pairs).";

/// Configuration for regularized transfer estimation.
#[derive(Debug, Clone, PartialEq)]
pub struct TransferConfig {
    /// Explicit power-of-two transform length (`>= input length`). When
    /// `None`, the next power of two of `2 * input_len` is used so a typical
    /// impulse response has room without circular wrap-around.
    pub fft_length: Option<usize>,
    /// Relative Tikhonov regularization: `lambda += eps * max_k |X[k]|^2`.
    /// Must be finite and `>= 0`.
    pub relative_regularization: f64,
    /// Absolute regularization floor added to `lambda`. Must be finite and
    /// `>= 0`.
    pub absolute_regularization: f64,
    /// Minimum input RMS required to analyze; input at or below this value
    /// returns [`SignalError::LowInputEnergy`]. Must be finite and `>= 0`.
    pub min_input_rms: f64,
    /// Optional window applied to the original-length input and output blocks
    /// before zero-padding. `None` means rectangular (no taper).
    pub window: Option<WindowKind>,
}

impl Default for TransferConfig {
    fn default() -> Self {
        Self {
            fft_length: None,
            relative_regularization: 1e-6,
            absolute_regularization: 0.0,
            min_input_rms: 1e-9,
            window: None,
        }
    }
}

/// Diagnostic/warning flags for transfer and coherence helpers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferFlag {
    /// A non-rectangular/optional window was applied to both blocks.
    WindowApplied,
    /// Effective regularization `lambda > 0`.
    RegularizationApplied,
    /// At least one FFT bin had zero input power.
    ZeroInputBins,
    /// At least one bin had input power at or below the effective `lambda`.
    RegularizedBins,
    /// At least one bin had a zero denominator and was forced to zero.
    ZeroDenominatorBins,
    /// Output RMS was at or below `min_input_rms`.
    OutputLowEnergy,
    /// The impulse response is a circular IFFT of length `transform_len`.
    CircularImpulseResponse,
}

/// Diagnostics accompanying a single-frame transfer estimate.
#[derive(Debug, Clone, PartialEq)]
pub struct TransferDiagnostics {
    /// Input RMS.
    pub input_rms: f64,
    /// Output RMS.
    pub output_rms: f64,
    /// Maximum absolute input sample.
    pub input_peak_abs: f64,
    /// Maximum absolute output sample.
    pub output_peak_abs: f64,
    /// Maximum input spectral power `max_k |X[k]|^2`.
    pub max_input_power: f64,
    /// Effective Tikhonov regularization `lambda`.
    pub regularization_lambda: f64,
    /// Number of FFT bins with `|X[k]|^2 == 0`.
    pub zero_input_bins: usize,
    /// Number of FFT bins with `lambda > 0 && |X[k]|^2 <= lambda`.
    pub regularized_bins: usize,
    /// Number of FFT bins with zero effective denominator (forced to 0).
    pub zero_denominator_bins: usize,
    /// True when output RMS is at or below `min_input_rms`.
    pub output_low_energy: bool,
    /// Index of the largest-magnitude sample in the circular impulse response.
    pub impulse_peak_index: usize,
    /// Absolute value at `impulse_peak_index`.
    pub impulse_peak_abs: f64,
    /// Maximum absolute imaginary part of the IFFT (numerical check).
    pub impulse_imag_max_abs: f64,
    /// Always `None`: a single frame cannot estimate magnitude-squared
    /// coherence truthfully. Use [`estimate_coherence`] with >= 2 frames.
    pub coherence: Option<f64>,
    /// Deterministic flags describing applied processing/limits.
    pub flags: Vec<TransferFlag>,
}

/// Uncalibrated relative transfer response and impulse response.
#[derive(Debug, Clone, PartialEq)]
pub struct TransferResponse {
    /// Always [`TRANSFER_RESPONSE_LABEL`].
    pub label: &'static str,
    /// Always [`TRANSFER_RESPONSE_CLASSIFICATION`].
    pub classification: &'static str,
    /// Always [`TRANSFER_RESPONSE_NOTE`].
    pub note: &'static str,
    /// Always `false`: no calibrated SPL chain is applied.
    pub calibrated_spl: bool,
    /// Sample rate shared by input and output.
    pub sample_rate_hz: f64,
    /// Original input/output length.
    pub input_len: usize,
    /// Power-of-two transform length used.
    pub transform_len: usize,
    /// One-sided bin frequencies in Hz.
    pub frequencies_hz: Vec<f64>,
    /// One-sided complex transfer estimate `H[k]`.
    pub response: Vec<Complex>,
    /// Linear magnitude `|H[k]|`.
    pub magnitude: Vec<f64>,
    /// Magnitude in dB (`20 log10 |H|`); zero maps to `-inf`.
    pub magnitude_db: Vec<f64>,
    /// Principal phase in radians.
    pub phase_rad: Vec<f64>,
    /// Full-length circular impulse response (real part of IFFT of `H`).
    pub impulse_response: Vec<f64>,
    /// Processing and energy diagnostics.
    pub diagnostics: TransferDiagnostics,
}

fn validate_config(config: &TransferConfig) -> Result<(), SignalError> {
    for &(field, value) in &[
        ("relative_regularization", config.relative_regularization),
        ("absolute_regularization", config.absolute_regularization),
        ("min_input_rms", config.min_input_rms),
    ] {
        if !value.is_finite() || value < 0.0 {
            return Err(SignalError::InvalidConfig { field });
        }
    }
    Ok(())
}

fn validate_sample_rate(field: &'static str, value: f64) -> Result<(), SignalError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(SignalError::InvalidSampleRate { field });
    }
    Ok(())
}

fn resolve_transform_len(input_len: usize, config: &TransferConfig) -> Result<usize, SignalError> {
    if let Some(requested) = config.fft_length {
        if requested < input_len {
            return Err(SignalError::InvalidTransformLength {
                requested,
                minimum: input_len,
            });
        }
        if !requested.is_power_of_two() {
            return Err(SignalError::NotPowerOfTwo {
                field: "fft_length",
                len: requested,
            });
        }
        if requested > MAX_FFT_LENGTH {
            return Err(SignalError::BufferTooLarge {
                field: "fft_length",
                len: requested,
                max: MAX_FFT_LENGTH,
            });
        }
        return Ok(requested);
    }
    let doubled = input_len
        .checked_mul(2)
        .ok_or(SignalError::BufferTooLarge {
            field: "fft_length",
            len: input_len,
            max: MAX_FFT_LENGTH,
        })?;
    if doubled > MAX_FFT_LENGTH {
        return Err(SignalError::BufferTooLarge {
            field: "fft_length",
            len: input_len,
            max: MAX_FFT_LENGTH,
        });
    }
    plan_transform_length(doubled, FftLengthPolicy::ZeroPad)
}

fn validate_samples(samples: &[f64], field: &'static str) -> Result<(), SignalError> {
    for (index, &sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(SignalError::NonFiniteInput { field, index });
        }
    }
    Ok(())
}

fn rms_and_peak(samples: &[f64]) -> (f64, f64) {
    let peak = samples
        .iter()
        .map(|sample| sample.abs())
        .fold(0.0_f64, f64::max);
    if peak == 0.0 {
        return (0.0, 0.0);
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&sample| {
            let scaled = sample / peak;
            scaled * scaled
        })
        .sum();
    let rms = peak * (sum_sq / (samples.len() as f64)).sqrt();
    (rms, peak)
}

fn windowed_buffer(samples: &[f64], transform_len: usize, window: Option<&Window>) -> Vec<Complex> {
    let mut buffer = vec![Complex::zero(); transform_len];
    match window {
        Some(window) => {
            for (index, &sample) in samples.iter().enumerate() {
                buffer[index] = Complex::new(sample * window.samples[index], 0.0);
            }
        }
        None => {
            for (index, &sample) in samples.iter().enumerate() {
                buffer[index] = Complex::new(sample, 0.0);
            }
        }
    }
    buffer
}

/// Estimate a relative transfer function and impulse response from equal
/// length, same-rate input/output measurement blocks.
///
/// The estimator is `H[k] = Y[k] * conj(X[k]) / (|X[k]|^2 + lambda)` with
/// `lambda = absolute_regularization + relative_regularization *
/// max_k |X[k]|^2`. A zero denominator yields `H[k] = 0` with a diagnostic
/// flag instead of `NaN`/`Inf`. Input with RMS at or below `min_input_rms`
/// is rejected. This is an uncalibrated relative estimate, not SPL.
pub fn estimate_transfer_response(
    input_samples: &[f64],
    input_sample_rate_hz: f64,
    output_samples: &[f64],
    output_sample_rate_hz: f64,
    config: &TransferConfig,
) -> Result<TransferResponse, SignalError> {
    validate_sample_rate("input_sample_rate_hz", input_sample_rate_hz)?;
    validate_sample_rate("output_sample_rate_hz", output_sample_rate_hz)?;
    if input_sample_rate_hz.total_cmp(&output_sample_rate_hz) != Ordering::Equal {
        return Err(SignalError::SampleRateMismatch {
            input_hz: input_sample_rate_hz,
            output_hz: output_sample_rate_hz,
        });
    }
    if input_samples.is_empty() && output_samples.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    if input_samples.len() != output_samples.len() {
        return Err(SignalError::LengthMismatch {
            left: input_samples.len(),
            right: output_samples.len(),
        });
    }
    if input_samples.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    validate_config(config)?;
    validate_samples(input_samples, "input")?;
    validate_samples(output_samples, "output")?;

    let input_len = input_samples.len();
    let transform_len = resolve_transform_len(input_len, config)?;
    let (input_rms, input_peak_abs) = rms_and_peak(input_samples);
    let (output_rms, output_peak_abs) = rms_and_peak(output_samples);
    if !input_rms.is_finite() || !output_rms.is_finite() {
        return Err(SignalError::NonFiniteResult {
            field: "signal_rms",
        });
    }
    if input_rms <= config.min_input_rms {
        return Err(SignalError::LowInputEnergy {
            input_rms,
            threshold: config.min_input_rms,
        });
    }

    let window = config
        .window
        .map(|kind| Window::new(kind, input_len))
        .transpose()?;
    let window_ref = window.as_ref();
    let input_buffer = windowed_buffer(input_samples, transform_len, window_ref);
    let output_buffer = windowed_buffer(output_samples, transform_len, window_ref);
    let spectrum_x = fft_radix2(&input_buffer)?;
    let spectrum_y = fft_radix2(&output_buffer)?;

    let mut max_input_power = 0.0_f64;
    for x in &spectrum_x {
        let power = x.norm_sqr();
        if !power.is_finite() {
            return Err(SignalError::NonFiniteResult {
                field: "input_spectrum",
            });
        }
        max_input_power = max_input_power.max(power);
    }
    let regularization_lambda =
        config.absolute_regularization + config.relative_regularization * max_input_power;
    if !regularization_lambda.is_finite() || regularization_lambda < 0.0 {
        return Err(SignalError::NonFiniteResult {
            field: "regularization_lambda",
        });
    }

    let mut transfer_full = Vec::with_capacity(transform_len);
    let mut zero_input_bins = 0usize;
    let mut regularized_bins = 0usize;
    let mut zero_denominator_bins = 0usize;
    for (x, y) in spectrum_x.iter().zip(&spectrum_y) {
        let x_power = x.norm_sqr();
        if x_power == 0.0 {
            zero_input_bins += 1;
        }
        if regularization_lambda > 0.0 && x_power <= regularization_lambda {
            regularized_bins += 1;
        }
        let denominator = x_power + regularization_lambda;
        let value = if denominator.is_finite() && denominator > 0.0 {
            let cross = *y * x.conj();
            cross.scale(1.0 / denominator)
        } else {
            if denominator == 0.0 {
                zero_denominator_bins += 1;
            }
            Complex::zero()
        };
        if !value.is_finite() {
            return Err(SignalError::NonFiniteResult {
                field: "transfer_response",
            });
        }
        transfer_full.push(value);
    }

    let impulse_complex = ifft_radix2(&transfer_full)?;
    let mut impulse_response = Vec::with_capacity(transform_len);
    let mut impulse_imag_max_abs = 0.0_f64;
    let mut impulse_peak_index = 0usize;
    let mut impulse_peak_abs = 0.0_f64;
    for (index, value) in impulse_complex.iter().enumerate() {
        if !value.is_finite() {
            return Err(SignalError::NonFiniteResult {
                field: "impulse_response",
            });
        }
        let real = value.re;
        let abs = real.abs();
        if abs > impulse_peak_abs {
            impulse_peak_abs = abs;
            impulse_peak_index = index;
        }
        impulse_imag_max_abs = impulse_imag_max_abs.max(value.im.abs());
        impulse_response.push(real);
    }

    let bin_count = transform_len / 2 + 1;
    let mut frequencies_hz = Vec::with_capacity(bin_count);
    let mut response = Vec::with_capacity(bin_count);
    let mut magnitude = Vec::with_capacity(bin_count);
    let mut magnitude_db = Vec::with_capacity(bin_count);
    let mut phase_rad = Vec::with_capacity(bin_count);
    for (bin, &value) in transfer_full.iter().take(bin_count).enumerate() {
        let frequency = (bin as f64) * input_sample_rate_hz / (transform_len as f64);
        let (mag, phase) = value.to_polar();
        if !frequency.is_finite() || !mag.is_finite() || !phase.is_finite() {
            return Err(SignalError::NonFiniteResult {
                field: "transfer_bins",
            });
        }
        frequencies_hz.push(frequency);
        response.push(value);
        magnitude.push(mag);
        magnitude_db.push(value.magnitude_db());
        phase_rad.push(phase);
    }

    let output_low_energy = output_rms <= config.min_input_rms;
    let mut flags = Vec::new();
    if window.is_some() {
        flags.push(TransferFlag::WindowApplied);
    }
    if regularization_lambda > 0.0 {
        flags.push(TransferFlag::RegularizationApplied);
    }
    if zero_input_bins > 0 {
        flags.push(TransferFlag::ZeroInputBins);
    }
    if regularized_bins > 0 {
        flags.push(TransferFlag::RegularizedBins);
    }
    if zero_denominator_bins > 0 {
        flags.push(TransferFlag::ZeroDenominatorBins);
    }
    if output_low_energy {
        flags.push(TransferFlag::OutputLowEnergy);
    }
    flags.push(TransferFlag::CircularImpulseResponse);

    Ok(TransferResponse {
        label: TRANSFER_RESPONSE_LABEL,
        classification: TRANSFER_RESPONSE_CLASSIFICATION,
        note: TRANSFER_RESPONSE_NOTE,
        calibrated_spl: false,
        sample_rate_hz: input_sample_rate_hz,
        input_len,
        transform_len,
        frequencies_hz,
        response,
        magnitude,
        magnitude_db,
        phase_rad,
        impulse_response,
        diagnostics: TransferDiagnostics {
            input_rms,
            output_rms,
            input_peak_abs,
            output_peak_abs,
            max_input_power,
            regularization_lambda,
            zero_input_bins,
            regularized_bins,
            zero_denominator_bins,
            output_low_energy,
            impulse_peak_index,
            impulse_peak_abs,
            impulse_imag_max_abs,
            coherence: None,
            flags,
        },
    })
}

/// Multi-frame magnitude-squared coherence estimate (Welch-style without
/// overlap) for pairs of equal-length input/output frames.
#[derive(Debug, Clone, PartialEq)]
pub struct CoherenceEstimate {
    /// Always `false`: relative coherence, no calibrated SPL chain.
    pub calibrated_spl: bool,
    /// Sample rate shared by all frames.
    pub sample_rate_hz: f64,
    /// Power-of-two transform length used.
    pub transform_len: usize,
    /// Number of frame pairs averaged.
    pub frame_count: usize,
    /// One-sided bin frequencies in Hz.
    pub frequencies_hz: Vec<f64>,
    /// One-sided magnitude-squared coherence in `[0, 1]` (0 when either
    /// auto-spectrum is zero or at/below the machine-epsilon total-energy
    /// noise floor; biased high for small frame counts).
    pub magnitude_squared_coherence: Vec<f64>,
}

/// Estimate magnitude-squared coherence from at least two input/output frame
/// pairs of identical length and sample rate.
///
/// Uses accumulated auto/cross spectra:
/// `MSC[k] = |sum X_i conj(Y_i)|^2 / (sum |X_i|^2 * sum |Y_i|^2)`.
/// Zero denominators map to `0.0`; a bin whose accumulated auto-spectrum is
/// at or below `f64::EPSILON * total_auto_spectrum` is treated as unexcited
/// (`0.0`) to avoid numerical-noise coherence ratios. Values are clamped to
/// `[0, 1]` only for floating-point rounding. Results are relative/uncalibrated
/// and biased with few frames.
pub fn estimate_coherence(
    input_frames: &[&[f64]],
    output_frames: &[&[f64]],
    sample_rate_hz: f64,
    config: &TransferConfig,
) -> Result<CoherenceEstimate, SignalError> {
    validate_sample_rate("sample_rate_hz", sample_rate_hz)?;
    validate_config(config)?;
    if input_frames.len() != output_frames.len() {
        return Err(SignalError::LengthMismatch {
            left: input_frames.len(),
            right: output_frames.len(),
        });
    }
    let frame_count = input_frames.len();
    if frame_count < 2 {
        return Err(SignalError::InvalidFrameCount {
            count: frame_count,
            min: 2,
        });
    }
    let frame_len = input_frames[0].len();
    if frame_len == 0 {
        return Err(SignalError::EmptyInput);
    }
    for (index, (&input, &output)) in input_frames.iter().zip(output_frames).enumerate() {
        if input.len() != frame_len {
            return Err(SignalError::FrameLengthMismatch {
                frame: index,
                expected: frame_len,
                actual: input.len(),
            });
        }
        if output.len() != frame_len {
            return Err(SignalError::FrameLengthMismatch {
                frame: index,
                expected: frame_len,
                actual: output.len(),
            });
        }
        validate_samples(input, "input")?;
        validate_samples(output, "output")?;
    }
    let transform_len = resolve_transform_len(frame_len, config)?;
    let window = config
        .window
        .map(|kind| Window::new(kind, frame_len))
        .transpose()?;
    let window_ref = window.as_ref();

    let mut sxx = vec![0.0_f64; transform_len];
    let mut syy = vec![0.0_f64; transform_len];
    let mut sxy = vec![Complex::zero(); transform_len];
    for (&input, &output) in input_frames.iter().zip(output_frames) {
        let input_buffer = windowed_buffer(input, transform_len, window_ref);
        let output_buffer = windowed_buffer(output, transform_len, window_ref);
        let spectrum_x = fft_radix2(&input_buffer)?;
        let spectrum_y = fft_radix2(&output_buffer)?;
        for bin in 0..transform_len {
            let px = spectrum_x[bin].norm_sqr();
            let py = spectrum_y[bin].norm_sqr();
            if !px.is_finite() || !py.is_finite() {
                return Err(SignalError::NonFiniteResult {
                    field: "coherence_auto_spectrum",
                });
            }
            sxx[bin] += px;
            syy[bin] += py;
            sxy[bin] = sxy[bin] + spectrum_x[bin] * spectrum_y[bin].conj();
            if !sxx[bin].is_finite() || !syy[bin].is_finite() || !sxy[bin].is_finite() {
                return Err(SignalError::NonFiniteResult {
                    field: "coherence_accumulator",
                });
            }
        }
    }
    let total_sxx: f64 = sxx.iter().sum();
    let total_syy: f64 = syy.iter().sum();
    if !total_sxx.is_finite() || !total_syy.is_finite() {
        return Err(SignalError::NonFiniteResult {
            field: "coherence_total_energy",
        });
    }
    let floor_x = f64::EPSILON * total_sxx;
    let floor_y = f64::EPSILON * total_syy;
    let bin_count = transform_len / 2 + 1;
    let mut frequencies_hz = Vec::with_capacity(bin_count);
    let mut magnitude_squared_coherence = Vec::with_capacity(bin_count);
    for bin in 0..bin_count {
        let value = if sxx[bin] <= floor_x || syy[bin] <= floor_y {
            0.0
        } else {
            let denominator = sxx[bin] * syy[bin];
            if denominator.is_finite() && denominator > 0.0 {
                let numerator = sxy[bin].norm_sqr();
                if !numerator.is_finite() {
                    return Err(SignalError::NonFiniteResult {
                        field: "coherence_numerator",
                    });
                }
                (numerator / denominator).clamp(0.0, 1.0)
            } else if denominator == 0.0 {
                0.0
            } else {
                return Err(SignalError::NonFiniteResult {
                    field: "coherence_denominator",
                });
            }
        };
        frequencies_hz.push((bin as f64) * sample_rate_hz / (transform_len as f64));
        magnitude_squared_coherence.push(value);
    }
    Ok(CoherenceEstimate {
        calibrated_spl: false,
        sample_rate_hz,
        transform_len,
        frame_count,
        frequencies_hz,
        magnitude_squared_coherence,
    })
}
