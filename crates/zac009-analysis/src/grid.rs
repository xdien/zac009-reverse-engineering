//! Frequency-grid validation and deterministic log-spaced grid helpers.

use std::cmp::Ordering;
use std::fmt;

/// Validation error for frequency grids and log-spaced grids.
#[derive(Debug, Clone, PartialEq)]
pub enum GridError {
    /// A value was NaN or infinite.
    NonFinite {
        /// Parameter or grid field name.
        field: &'static str,
        /// Grid index when the value came from a slice.
        index: Option<usize>,
    },
    /// A value must be strictly positive.
    NotPositive {
        /// Parameter or grid field name.
        field: &'static str,
        /// Grid index when the value came from a slice.
        index: Option<usize>,
    },
    /// Log-spaced grid requested fewer than two points.
    TooFewPoints {
        /// Requested point count.
        points: usize,
        /// Minimum accepted count.
        min: usize,
    },
    /// Log-spaced grid boundaries are not `0 < start < end`.
    InvalidRange {
        /// Requested start frequency in Hz.
        start_hz: f64,
        /// Requested end frequency in Hz.
        end_hz: f64,
    },
    /// Adjacent grid frequencies are equal.
    DuplicateFrequency {
        /// Index of the duplicate element.
        index: usize,
        /// Duplicated frequency in Hz.
        value: f64,
    },
    /// Grid frequencies are not in ascending order.
    NotMonotonic {
        /// Index of the offending element.
        index: usize,
        /// Previous frequency in Hz.
        previous: f64,
        /// Current frequency in Hz.
        current: f64,
    },
    /// Grid frequency exceeds Nyquist (`sample_rate_hz / 2`).
    FrequencyAboveNyquist {
        /// Grid index.
        index: usize,
        /// Rejected frequency in Hz.
        freq_hz: f64,
        /// Nyquist limit in Hz.
        nyquist_hz: f64,
    },
    /// Two paired curves/interpolation arrays have different lengths.
    LengthMismatch {
        /// Frequency length.
        left: usize,
        /// Value/target length.
        right: usize,
    },
    /// Target frequency lies outside the measured range (no extrapolation).
    OutOfMeasuredRange {
        /// Requested target frequency in Hz.
        target_hz: f64,
        /// Lowest measured frequency in Hz.
        min_hz: f64,
        /// Highest measured frequency in Hz.
        max_hz: f64,
    },
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field, index } => match index {
                Some(index) => write!(f, "{field}[{index}] must be finite"),
                None => write!(f, "{field} must be finite"),
            },
            Self::NotPositive { field, index } => match index {
                Some(index) => write!(f, "{field}[{index}] must be > 0"),
                None => write!(f, "{field} must be > 0"),
            },
            Self::TooFewPoints { points, min } => {
                write!(
                    f,
                    "log-spaced grid needs at least {min} points, got {points}"
                )
            }
            Self::InvalidRange { start_hz, end_hz } => {
                write!(
                    f,
                    "log-spaced grid requires 0 < start < end, got {start_hz}..{end_hz}"
                )
            }
            Self::DuplicateFrequency { index, value } => {
                write!(f, "duplicate frequency {value} Hz at index {index}")
            }
            Self::NotMonotonic {
                index,
                previous,
                current,
            } => write!(
                f,
                "frequency grid not ascending at index {index}: {current} Hz after {previous} Hz"
            ),
            Self::FrequencyAboveNyquist {
                index,
                freq_hz,
                nyquist_hz,
            } => write!(
                f,
                "frequency[{index}] {freq_hz} Hz exceeds Nyquist {nyquist_hz} Hz"
            ),
            Self::LengthMismatch { left, right } => {
                write!(f, "length mismatch: {left} vs {right}")
            }
            Self::OutOfMeasuredRange {
                target_hz,
                min_hz,
                max_hz,
            } => write!(
                f,
                "target frequency {target_hz} Hz outside measured range {min_hz}..={max_hz} Hz"
            ),
        }
    }
}

impl std::error::Error for GridError {}

fn validate_positive_scalar(field: &'static str, value: f64) -> Result<f64, GridError> {
    if !value.is_finite() {
        return Err(GridError::NonFinite { field, index: None });
    }
    if value <= 0.0 {
        return Err(GridError::NotPositive { field, index: None });
    }
    Ok(value)
}

fn validate_positive_slice(freqs_hz: &[f64]) -> Result<(), GridError> {
    for (index, &freq_hz) in freqs_hz.iter().enumerate() {
        if !freq_hz.is_finite() {
            return Err(GridError::NonFinite {
                field: "freq_hz",
                index: Some(index),
            });
        }
        if freq_hz <= 0.0 {
            return Err(GridError::NotPositive {
                field: "freq_hz",
                index: Some(index),
            });
        }
    }
    Ok(())
}

/// Validate a positive, finite, strictly increasing frequency grid.
///
/// Empty grids are accepted. Duplicates and descending steps are rejected.
pub fn validate_frequency_grid(freqs_hz: &[f64]) -> Result<(), GridError> {
    validate_positive_slice(freqs_hz)?;
    for index in 1..freqs_hz.len() {
        let previous = freqs_hz[index - 1];
        let current = freqs_hz[index];
        if current < previous {
            return Err(GridError::NotMonotonic {
                index,
                previous,
                current,
            });
        }
        if current.total_cmp(&previous) == Ordering::Equal {
            return Err(GridError::DuplicateFrequency {
                index,
                value: current,
            });
        }
    }
    Ok(())
}

/// Validate a positive, finite, strictly increasing frequency grid and ensure
/// every frequency is at or below Nyquist (`sample_rate_hz / 2`).
pub fn validate_frequency_grid_with_sample_rate(
    freqs_hz: &[f64],
    sample_rate_hz: f64,
) -> Result<(), GridError> {
    let sample_rate_hz = validate_positive_scalar("sample_rate_hz", sample_rate_hz)?;
    validate_frequency_grid(freqs_hz)?;
    let nyquist_hz = sample_rate_hz / 2.0;
    for (index, &freq_hz) in freqs_hz.iter().enumerate() {
        if freq_hz > nyquist_hz {
            return Err(GridError::FrequencyAboveNyquist {
                index,
                freq_hz,
                nyquist_hz,
            });
        }
    }
    Ok(())
}

fn build_log_grid(start_hz: f64, end_hz: f64, points: usize) -> Result<Vec<f64>, GridError> {
    let start_hz = validate_positive_scalar("start_hz", start_hz)?;
    let end_hz = validate_positive_scalar("end_hz", end_hz)?;
    if points < 2 {
        return Err(GridError::TooFewPoints { points, min: 2 });
    }
    if start_hz >= end_hz {
        return Err(GridError::InvalidRange { start_hz, end_hz });
    }
    let log_start = start_hz.ln();
    let log_end = end_hz.ln();
    if !log_start.is_finite() || !log_end.is_finite() || log_end <= log_start {
        return Err(GridError::InvalidRange { start_hz, end_hz });
    }
    let span = log_end - log_start;
    let denominator = (points - 1) as f64;
    let mut out = Vec::with_capacity(points);
    for index in 0..points {
        let frequency = if index == 0 {
            start_hz
        } else if index == points - 1 {
            end_hz
        } else {
            let fraction = (index as f64) / denominator;
            (log_start + fraction * span).exp()
        };
        if !frequency.is_finite() || frequency <= 0.0 {
            return Err(GridError::NonFinite {
                field: "log_grid_freq_hz",
                index: Some(index),
            });
        }
        if index > 0 {
            let previous = out[index - 1];
            if frequency < previous {
                return Err(GridError::NotMonotonic {
                    index,
                    previous,
                    current: frequency,
                });
            }
            if frequency.total_cmp(&previous) == Ordering::Equal {
                return Err(GridError::DuplicateFrequency {
                    index,
                    value: frequency,
                });
            }
        }
        out.push(frequency);
    }
    Ok(out)
}

/// Build a deterministic log-spaced frequency grid with `points >= 2` points,
/// including exact `start_hz` and `end_hz` endpoints.
///
/// The result is finite, positive and strictly increasing; degenerate ranges
/// or grids that would produce duplicate values are rejected rather than
/// silently repaired.
pub fn log_spaced_frequencies(
    start_hz: f64,
    end_hz: f64,
    points: usize,
) -> Result<Vec<f64>, GridError> {
    build_log_grid(start_hz, end_hz, points)
}

/// Log-spaced grid validated against a sample rate (end must be `<= fs/2`).
pub fn log_spaced_frequencies_within_nyquist(
    start_hz: f64,
    end_hz: f64,
    points: usize,
    sample_rate_hz: f64,
) -> Result<Vec<f64>, GridError> {
    let sample_rate_hz = validate_positive_scalar("sample_rate_hz", sample_rate_hz)?;
    let grid = build_log_grid(start_hz, end_hz, points)?;
    let nyquist_hz = sample_rate_hz / 2.0;
    for (index, &freq_hz) in grid.iter().enumerate() {
        if freq_hz > nyquist_hz {
            return Err(GridError::FrequencyAboveNyquist {
                index,
                freq_hz,
                nyquist_hz,
            });
        }
    }
    Ok(grid)
}

/// Sort frequencies ascending and remove exact duplicate values.
///
/// Every input value must be finite and positive. Deduplication is exact
/// (`f64` equality, no tolerance); no frequencies are invented. Empty input
/// returns an empty grid.
pub fn dedupe_frequency_grid(freqs_hz: &[f64]) -> Result<Vec<f64>, GridError> {
    validate_positive_slice(freqs_hz)?;
    let mut sorted = freqs_hz.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.dedup_by(|later, earlier| later.total_cmp(earlier) == Ordering::Equal);
    Ok(sorted)
}

/// Interpolate a measured magnitude curve (in dB) onto a target frequency
/// grid using linear interpolation in log10 frequency; frequencies outside
/// the measured range are rejected rather than extrapolated.
pub fn interpolate_db_curve(
    measured_freqs_hz: &[f64],
    measured_db: &[f64],
    target_freqs_hz: &[f64],
) -> Result<Vec<f64>, GridError> {
    validate_frequency_grid(measured_freqs_hz)?;
    if measured_freqs_hz.len() != measured_db.len() {
        return Err(GridError::LengthMismatch {
            left: measured_freqs_hz.len(),
            right: measured_db.len(),
        });
    }
    if measured_freqs_hz.is_empty() {
        return Err(GridError::LengthMismatch {
            left: 0,
            right: measured_db.len(),
        });
    }
    validate_positive_slice(target_freqs_hz)?;
    for &value in measured_db {
        if !value.is_finite() {
            return Err(GridError::NonFinite {
                field: "measured_db",
                index: None,
            });
        }
    }
    let first = measured_freqs_hz[0];
    let last = measured_freqs_hz[measured_freqs_hz.len() - 1];
    let mut out = Vec::with_capacity(target_freqs_hz.len());
    for &target in target_freqs_hz {
        if target < first || target > last {
            return Err(GridError::OutOfMeasuredRange {
                target_hz: target,
                min_hz: first,
                max_hz: last,
            });
        }
        let upper = measured_freqs_hz
            .partition_point(|&freq| freq < target)
            .min(measured_freqs_hz.len() - 1);
        if measured_freqs_hz[upper].total_cmp(&target) == Ordering::Equal || upper == 0 {
            out.push(measured_db[upper]);
            continue;
        }
        let lower = upper - 1;
        let f0 = measured_freqs_hz[lower];
        let f1 = measured_freqs_hz[upper];
        let y0 = measured_db[lower];
        let y1 = measured_db[upper];
        let fraction = (target.ln() - f0.ln()) / (f1.ln() - f0.ln());
        out.push(y0 + fraction * (y1 - y0));
    }
    Ok(out)
}
