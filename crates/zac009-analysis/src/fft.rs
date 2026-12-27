//! Safe deterministic radix-2 FFT/IFFT and shared signal-analysis errors.
//!
//! All transforms use `f64` and reject non-finite inputs. Arbitrary-length
//! real inputs are handled through an explicit [`FftLengthPolicy`]: zero-pad
//! up to the next power of two, or truncate down to the previous power of two.
//! The power-of-two core [`fft_radix2`]/[`ifft_radix2`] rejects other lengths.

use std::fmt;

use crate::complex::Complex;

/// Maximum transform length accepted by the analysis helpers (4,194,304
/// complex points, about 64 MiB for a complex buffer). Bounds memory use for
/// imported measurement data.
pub const MAX_FFT_LENGTH: usize = 1 << 22;

/// Shared typed error for FFT, windowing, spectrum and transfer-response
/// helpers.
#[derive(Debug, Clone, PartialEq)]
pub enum SignalError {
    /// Input slice was empty where at least one sample was required.
    EmptyInput,
    /// An input sample was NaN or infinite.
    NonFiniteInput {
        /// Input field name.
        field: &'static str,
        /// Sample index.
        index: usize,
    },
    /// A computed intermediate/result was non-finite (overflow).
    NonFiniteResult {
        /// Computation or field name.
        field: &'static str,
    },
    /// Power-of-two transform was requested with another length.
    NotPowerOfTwo {
        /// Operation/field name.
        field: &'static str,
        /// Rejected length.
        len: usize,
    },
    /// Input or transform exceeds [`MAX_FFT_LENGTH`].
    BufferTooLarge {
        /// Operation/field name.
        field: &'static str,
        /// Rejected length.
        len: usize,
        /// Maximum accepted length.
        max: usize,
    },
    /// Sample rate must be positive and finite.
    InvalidSampleRate {
        /// Parameter name.
        field: &'static str,
    },
    /// Input and output sample rates differ.
    SampleRateMismatch {
        /// Input sample rate in Hz.
        input_hz: f64,
        /// Output sample rate in Hz.
        output_hz: f64,
    },
    /// Two signal vectors must have equal length.
    LengthMismatch {
        /// Left length.
        left: usize,
        /// Right length.
        right: usize,
    },
    /// Requested explicit transform length is too short for the input.
    InvalidTransformLength {
        /// Requested transform length.
        requested: usize,
        /// Minimum required length.
        minimum: usize,
    },
    /// Configuration value was invalid (negative/NaN/non-finite).
    InvalidConfig {
        /// Configuration field name.
        field: &'static str,
    },
    /// Input energy is at or below the configured analysis threshold.
    LowInputEnergy {
        /// Measured input RMS.
        input_rms: f64,
        /// Configured minimum RMS (strictly greater required).
        threshold: f64,
    },
    /// Coherence requires at least two frame pairs.
    InvalidFrameCount {
        /// Provided frame count.
        count: usize,
        /// Minimum required frame count.
        min: usize,
    },
    /// Coherence frames must share the expected transform/sample layout.
    FrameLengthMismatch {
        /// Frame index.
        frame: usize,
        /// Expected sample count.
        expected: usize,
        /// Actual sample count.
        actual: usize,
    },
}

impl fmt::Display for SignalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "input must not be empty"),
            Self::NonFiniteInput { field, index } => {
                write!(f, "{field}[{index}] must be finite")
            }
            Self::NonFiniteResult { field } => {
                write!(f, "{field} produced a non-finite value")
            }
            Self::NotPowerOfTwo { field, len } => {
                write!(f, "{field} length {len} is not a power of two")
            }
            Self::BufferTooLarge { field, len, max } => {
                write!(f, "{field} length {len} exceeds maximum {max}")
            }
            Self::InvalidSampleRate { field } => {
                write!(f, "{field} must be positive and finite")
            }
            Self::SampleRateMismatch {
                input_hz,
                output_hz,
            } => write!(
                f,
                "input sample rate {input_hz} Hz does not match output sample rate {output_hz} Hz"
            ),
            Self::LengthMismatch { left, right } => {
                write!(f, "length mismatch: {left} vs {right}")
            }
            Self::InvalidTransformLength { requested, minimum } => write!(
                f,
                "requested FFT length {requested} is smaller than required {minimum}"
            ),
            Self::InvalidConfig { field } => write!(f, "invalid configuration field {field}"),
            Self::LowInputEnergy {
                input_rms,
                threshold,
            } => write!(
                f,
                "input RMS {input_rms} is not above required threshold {threshold}"
            ),
            Self::InvalidFrameCount { count, min } => {
                write!(f, "need at least {min} frames, got {count}")
            }
            Self::FrameLengthMismatch {
                frame,
                expected,
                actual,
            } => write!(
                f,
                "frame {frame} length {actual} does not match expected {expected}"
            ),
        }
    }
}

impl std::error::Error for SignalError {}

/// How arbitrary-length input is adapted to the radix-2 power-of-two core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FftLengthPolicy {
    /// Zero-pad up to the next power of two (`len <= transform_len`).
    ZeroPad,
    /// Truncate down to the largest power of two (`transform_len <= len`);
    /// trailing samples are discarded (still validated for finiteness).
    Truncate,
}

/// Result of a length-adapted FFT, recording exactly what happened.
#[derive(Debug, Clone, PartialEq)]
pub struct FftOutput {
    /// Complex transform values (length [`Self::transform_len`]).
    pub values: Vec<Complex>,
    /// Original input length.
    pub input_len: usize,
    /// Power-of-two transform length actually used.
    pub transform_len: usize,
    /// Number of zero samples appended (`transform_len - input_len` when
    /// zero-padding, otherwise 0).
    pub zero_padded_samples: usize,
    /// Number of trailing input samples discarded by truncation (0 when
    /// zero-padding).
    pub truncated_samples: usize,
}

fn is_power_of_two(len: usize) -> bool {
    len != 0 && len.is_power_of_two()
}

fn next_power_of_two_checked(len: usize, field: &'static str) -> Result<usize, SignalError> {
    if len == 0 {
        return Err(SignalError::EmptyInput);
    }
    let mut transform_len = 1usize;
    while transform_len < len {
        transform_len = transform_len
            .checked_mul(2)
            .ok_or(SignalError::BufferTooLarge {
                field,
                len,
                max: MAX_FFT_LENGTH,
            })?;
        if transform_len > MAX_FFT_LENGTH {
            return Err(SignalError::BufferTooLarge {
                field,
                len,
                max: MAX_FFT_LENGTH,
            });
        }
    }
    Ok(transform_len)
}

fn previous_power_of_two(len: usize) -> usize {
    debug_assert!(len > 0);
    1usize << (usize::BITS - 1 - len.leading_zeros())
}

/// Compute the explicit transform length for a policy without allocating.
pub fn plan_transform_length(
    input_len: usize,
    policy: FftLengthPolicy,
) -> Result<usize, SignalError> {
    if input_len == 0 {
        return Err(SignalError::EmptyInput);
    }
    match policy {
        FftLengthPolicy::ZeroPad => next_power_of_two_checked(input_len, "transform_len"),
        FftLengthPolicy::Truncate => {
            if input_len > MAX_FFT_LENGTH {
                Ok(previous_power_of_two(MAX_FFT_LENGTH))
            } else {
                Ok(previous_power_of_two(input_len))
            }
        }
    }
}

fn validate_complex_input(input: &[Complex], field: &'static str) -> Result<(), SignalError> {
    for (index, value) in input.iter().enumerate() {
        if !value.is_finite() {
            return Err(SignalError::NonFiniteInput { field, index });
        }
    }
    Ok(())
}

fn validate_f64_input(input: &[f64], field: &'static str) -> Result<(), SignalError> {
    for (index, &value) in input.iter().enumerate() {
        if !value.is_finite() {
            return Err(SignalError::NonFiniteInput { field, index });
        }
    }
    Ok(())
}

fn radix2_fft_in_place(values: &mut [Complex]) -> Result<(), SignalError> {
    let len = values.len();
    if len == 0 {
        return Err(SignalError::EmptyInput);
    }
    if !is_power_of_two(len) {
        return Err(SignalError::NotPowerOfTwo {
            field: "fft_radix2",
            len,
        });
    }
    if len > MAX_FFT_LENGTH {
        return Err(SignalError::BufferTooLarge {
            field: "fft_radix2",
            len,
            max: MAX_FFT_LENGTH,
        });
    }
    let mut reversed_index = 0usize;
    for index in 1..len {
        let mut bit = len >> 1;
        while reversed_index & bit != 0 {
            reversed_index ^= bit;
            bit >>= 1;
        }
        reversed_index ^= bit;
        if index < reversed_index {
            values.swap(index, reversed_index);
        }
    }
    let mut stage_len = 2usize;
    while stage_len <= len {
        let angle = -2.0 * std::f64::consts::PI / (stage_len as f64);
        let twiddle_step = Complex::new(angle.cos(), angle.sin());
        let half = stage_len / 2;
        let mut start = 0usize;
        while start < len {
            let mut twiddle = Complex::one();
            for offset in 0..half {
                let even = values[start + offset];
                let odd = values[start + offset + half] * twiddle;
                values[start + offset] = even + odd;
                values[start + offset + half] = even - odd;
                twiddle = twiddle * twiddle_step;
            }
            start += stage_len;
        }
        if stage_len == len {
            break;
        }
        stage_len <<= 1;
    }
    Ok(())
}

/// Power-of-two forward FFT (`X[k] = sum x[n] e^{-j 2 pi k n / N}`).
///
/// Rejects empty, non-power-of-two, oversized or non-finite inputs.
pub fn fft_radix2(input: &[Complex]) -> Result<Vec<Complex>, SignalError> {
    if input.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    if !is_power_of_two(input.len()) {
        return Err(SignalError::NotPowerOfTwo {
            field: "fft_radix2",
            len: input.len(),
        });
    }
    if input.len() > MAX_FFT_LENGTH {
        return Err(SignalError::BufferTooLarge {
            field: "fft_radix2",
            len: input.len(),
            max: MAX_FFT_LENGTH,
        });
    }
    validate_complex_input(input, "fft_input")?;
    let mut values = input.to_vec();
    radix2_fft_in_place(&mut values)?;
    for value in &values {
        if !value.is_finite() {
            return Err(SignalError::NonFiniteResult { field: "fft" });
        }
    }
    Ok(values)
}

/// Power-of-two inverse FFT (`x[n] = (1/N) sum X[k] e^{+j 2 pi k n / N}`).
///
/// Rejects empty, non-power-of-two, oversized or non-finite inputs.
pub fn ifft_radix2(input: &[Complex]) -> Result<Vec<Complex>, SignalError> {
    if input.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    if !is_power_of_two(input.len()) {
        return Err(SignalError::NotPowerOfTwo {
            field: "ifft_radix2",
            len: input.len(),
        });
    }
    if input.len() > MAX_FFT_LENGTH {
        return Err(SignalError::BufferTooLarge {
            field: "ifft_radix2",
            len: input.len(),
            max: MAX_FFT_LENGTH,
        });
    }
    validate_complex_input(input, "ifft_input")?;
    let n = input.len();
    let mut values: Vec<Complex> = input.iter().map(|value| value.conj()).collect();
    radix2_fft_in_place(&mut values)?;
    let scale = 1.0 / (n as f64);
    for value in &mut values {
        *value = value.conj().scale(scale);
        if !value.is_finite() {
            return Err(SignalError::NonFiniteResult { field: "ifft" });
        }
    }
    Ok(values)
}

fn fft_complex_with_policy(
    input: &[Complex],
    policy: FftLengthPolicy,
    field: &'static str,
) -> Result<FftOutput, SignalError> {
    if input.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    validate_complex_input(input, "fft_input")?;
    let transform_len = plan_transform_length(input.len(), policy)?;
    let mut buffer = vec![Complex::zero(); transform_len];
    let copied = input.len().min(transform_len);
    buffer[..copied].copy_from_slice(&input[..copied]);
    let values = fft_radix2(&buffer).map_err(|error| match error {
        SignalError::NotPowerOfTwo { len, .. } => SignalError::NotPowerOfTwo { field, len },
        other => other,
    })?;
    let zero_padded_samples = transform_len.saturating_sub(input.len());
    let truncated_samples = input.len().saturating_sub(transform_len);
    Ok(FftOutput {
        values,
        input_len: input.len(),
        transform_len,
        zero_padded_samples,
        truncated_samples,
    })
}

/// Complex FFT with explicit zero-padding or truncation policy.
pub fn fft_complex(input: &[Complex], policy: FftLengthPolicy) -> Result<FftOutput, SignalError> {
    fft_complex_with_policy(input, policy, "fft_complex")
}

/// Real-input FFT with explicit zero-padding or truncation policy.
///
/// Non-finite inputs are rejected everywhere, including samples that a
/// `Truncate` policy would discard.
pub fn fft_real(input: &[f64], policy: FftLengthPolicy) -> Result<FftOutput, SignalError> {
    if input.is_empty() {
        return Err(SignalError::EmptyInput);
    }
    validate_f64_input(input, "fft_real")?;
    let complex: Vec<Complex> = input
        .iter()
        .map(|&value| Complex::new(value, 0.0))
        .collect();
    fft_complex_with_policy(&complex, policy, "fft_real")
}
