//! Deterministic window functions, coherent-gain/ENBW metadata and one-sided
//! magnitude spectrum helpers.

use crate::complex::Complex;
use crate::fft::{
    FftLengthPolicy, MAX_FFT_LENGTH, SignalError, fft_complex, plan_transform_length,
};

/// Supported periodic analysis windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    /// All-ones window (no leakage reduction).
    Rectangular,
    /// Periodic Hann window: `0.5 - 0.5 cos(2 pi n / N)`.
    Hann,
    /// Periodic Hamming window: `0.54 - 0.46 cos(2 pi n / N)`.
    Hamming,
    /// Periodic 4-term Blackman-Harris minimum window (about -92 dB
    /// sidelobes): `0.35875 - 0.48829 cos + 0.14128 cos2 - 0.01168 cos3`.
    BlackmanHarris,
}

/// Generated window samples plus normalization metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// Window family.
    pub kind: WindowKind,
    /// Number of samples.
    pub len: usize,
    /// Window samples.
    pub samples: Vec<f64>,
    /// Coherent gain `mean(w)` (amplitude normalization for tones).
    pub coherent_gain: f64,
    /// Equivalent noise bandwidth in FFT bins (`N * sum(w^2) / sum(w)^2`).
    pub enbw_bins: f64,
}

impl Window {
    /// Generate a periodic window of `len` samples.
    ///
    /// `len == 0` is rejected. A single-sample window is defined as `[1.0]`
    /// for all window kinds (degenerate FFT edge case); for `len >= 2` the
    /// standard periodic formulas are used. This crate does not auto-scale
    /// windows; callers may normalize by [`Self::coherent_gain`] or ENBW.
    pub fn new(kind: WindowKind, len: usize) -> Result<Self, SignalError> {
        if len == 0 {
            return Err(SignalError::EmptyInput);
        }
        if len > MAX_FFT_LENGTH {
            return Err(SignalError::BufferTooLarge {
                field: "window_len",
                len,
                max: MAX_FFT_LENGTH,
            });
        }
        let mut samples = Vec::with_capacity(len);
        if len == 1 {
            samples.push(1.0);
        } else {
            let n = len as f64;
            for index in 0..len {
                let phase = 2.0 * std::f64::consts::PI * (index as f64) / n;
                let value = match kind {
                    WindowKind::Rectangular => 1.0,
                    WindowKind::Hann => 0.5 - 0.5 * phase.cos(),
                    WindowKind::Hamming => 0.54 - 0.46 * phase.cos(),
                    WindowKind::BlackmanHarris => {
                        0.358_75 - 0.488_29 * phase.cos() + 0.141_28 * (2.0 * phase).cos()
                            - 0.011_68 * (3.0 * phase).cos()
                    }
                };
                samples.push(value);
            }
        }
        let sum: f64 = samples.iter().sum();
        let sum_squares: f64 = samples.iter().map(|value| value * value).sum();
        if !sum.is_finite() || !sum_squares.is_finite() || sum <= 0.0 {
            return Err(SignalError::NonFiniteResult { field: "window" });
        }
        let coherent_gain = sum / (len as f64);
        let enbw_bins = (len as f64) * sum_squares / (sum * sum);
        if !coherent_gain.is_finite() || !enbw_bins.is_finite() {
            return Err(SignalError::NonFiniteResult { field: "window" });
        }
        Ok(Self {
            kind,
            len,
            samples,
            coherent_gain,
            enbw_bins,
        })
    }

    /// ENBW in Hz for a sample rate: `enbw_bins * sample_rate / len`.
    #[must_use]
    pub fn enbw_hz(&self, sample_rate_hz: f64) -> f64 {
        self.enbw_bins * sample_rate_hz / (self.len as f64)
    }

    /// Apply this window to a sample slice of matching length.
    pub fn apply(&self, samples: &[f64]) -> Result<Vec<f64>, SignalError> {
        if samples.len() != self.len {
            return Err(SignalError::LengthMismatch {
                left: samples.len(),
                right: self.len,
            });
        }
        let mut out = Vec::with_capacity(samples.len());
        for (index, (&sample, &weight)) in samples.iter().zip(&self.samples).enumerate() {
            if !sample.is_finite() {
                return Err(SignalError::NonFiniteInput {
                    field: "samples",
                    index,
                });
            }
            let value = sample * weight;
            if !value.is_finite() {
                return Err(SignalError::NonFiniteResult {
                    field: "windowed_samples",
                });
            }
            out.push(value);
        }
        Ok(out)
    }
}

/// Apply a periodic window of the same length as `samples`.
pub fn apply_window(samples: &[f64], kind: WindowKind) -> Result<Vec<f64>, SignalError> {
    if samples.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    let window = Window::new(kind, samples.len())?;
    window.apply(samples)
}

/// One-sided magnitude spectrum with explicit transform/window metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectrum {
    /// Original input sample count.
    pub sample_count: usize,
    /// Power-of-two FFT length used.
    pub transform_len: usize,
    /// Zero samples appended by zero-padding.
    pub zero_padded_samples: usize,
    /// Trailing samples discarded by truncation.
    pub truncated_samples: usize,
    /// Sample rate used.
    pub sample_rate_hz: f64,
    /// Window family applied across the transform buffer.
    pub window: WindowKind,
    /// Coherent gain of the applied window.
    pub window_coherent_gain: f64,
    /// ENBW of the applied window in bins.
    pub window_enbw_bins: f64,
    /// One-sided bin frequencies in Hz (`0..=transform_len/2`).
    pub frequencies_hz: Vec<f64>,
    /// One-sided amplitudes normalized so a bin-centered sinusoid of
    /// amplitude A reads A (DC/scaled by 1/sum(w), interior bins by 2/sum(w)).
    /// These are relative to raw sample units, not calibrated SPL.
    pub magnitudes: Vec<f64>,
    /// `20 log10(magnitudes)`; zero magnitude maps to `-inf`.
    pub magnitude_db: Vec<f64>,
}

/// Compute a one-sided magnitude spectrum of a real signal.
///
/// The input is first adapted to a power-of-two transform length using
/// `policy` (zero-pad or truncate), then multiplied by a periodic window of
/// the transform length. All samples are validated for finiteness before any
/// truncation. Amplitude normalization is coherent-gain based; results are
/// relative/uncalibrated, never SPL.
pub fn one_sided_spectrum(
    samples: &[f64],
    sample_rate_hz: f64,
    window_kind: WindowKind,
    policy: FftLengthPolicy,
) -> Result<Spectrum, SignalError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(SignalError::InvalidSampleRate {
            field: "sample_rate_hz",
        });
    }
    if samples.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    for (index, &sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(SignalError::NonFiniteInput {
                field: "samples",
                index,
            });
        }
    }
    let transform_len = plan_transform_length(samples.len(), policy)?;
    let window = Window::new(window_kind, transform_len)?;
    let buffer: Vec<Complex> = window
        .samples
        .iter()
        .enumerate()
        .map(|(index, &weight)| {
            let sample = samples.get(index).copied().unwrap_or(0.0);
            Complex::new(sample * weight, 0.0)
        })
        .collect();
    let transformed = fft_complex(&buffer, FftLengthPolicy::ZeroPad)?;
    let window_sum: f64 = window.samples.iter().sum();
    let bin_count = transform_len / 2 + 1;
    let mut frequencies_hz = Vec::with_capacity(bin_count);
    let mut magnitudes = Vec::with_capacity(bin_count);
    let mut magnitude_db = Vec::with_capacity(bin_count);
    for (bin, &value) in transformed.values.iter().take(bin_count).enumerate() {
        let raw_magnitude = value.abs();
        let is_dc = bin == 0;
        let is_nyquist = transform_len % 2 == 0 && bin == transform_len / 2;
        let scale = if is_dc || is_nyquist {
            1.0 / window_sum
        } else {
            2.0 / window_sum
        };
        let magnitude = raw_magnitude * scale;
        if !magnitude.is_finite() {
            return Err(SignalError::NonFiniteResult {
                field: "spectrum_magnitude",
            });
        }
        let db = if magnitude <= 0.0 {
            f64::NEG_INFINITY
        } else {
            20.0 * magnitude.log10()
        };
        let frequency = (bin as f64) * sample_rate_hz / (transform_len as f64);
        if !frequency.is_finite() || (!db.is_finite() && db != f64::NEG_INFINITY) {
            return Err(SignalError::NonFiniteResult { field: "spectrum" });
        }
        frequencies_hz.push(frequency);
        magnitudes.push(magnitude);
        magnitude_db.push(db);
    }
    Ok(Spectrum {
        sample_count: samples.len(),
        transform_len,
        zero_padded_samples: transform_len.saturating_sub(samples.len()),
        truncated_samples: samples.len().saturating_sub(transform_len),
        sample_rate_hz,
        window: window.kind,
        window_coherent_gain: window.coherent_gain,
        window_enbw_bins: window.enbw_bins,
        frequencies_hz,
        magnitudes,
        magnitude_db,
    })
}
