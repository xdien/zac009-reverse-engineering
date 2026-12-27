//! Typed measurement data and strict CSV import validation.
//!
//! CSV imports are pure `&str`/byte operations (no filesystem access). The
//! importer requires an explicit header with declared units, monotonic finite
//! frequencies, finite values and bounded row counts. Imported levels are
//! relative/uncalibrated data: `spl_calibrated` is always `false` and
//! warnings document that no microphone/SPL calibration chain is validated.

use std::cmp::Ordering;
use std::fmt;

/// Maximum CSV byte length accepted (4 MiB).
pub const MAX_CSV_BYTES: usize = 4 * 1024 * 1024;
/// Maximum data rows accepted.
pub const MAX_MEASUREMENT_ROWS: usize = 100_000;

/// Declared magnitude unit from the CSV header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagnitudeUnit {
    /// Decibels (`magnitude_db`).
    Db,
    /// Linear magnitude ratio (`magnitude_linear`).
    Linear,
}

/// Declared phase unit from the CSV header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseUnit {
    /// Degrees (`phase_deg`).
    Degrees,
    /// Radians (`phase_rad`).
    Radians,
}

impl fmt::Display for MagnitudeUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db => write!(f, "dB"),
            Self::Linear => write!(f, "linear"),
        }
    }
}

impl fmt::Display for PhaseUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Degrees => write!(f, "deg"),
            Self::Radians => write!(f, "rad"),
        }
    }
}

/// Non-fatal measurement warnings. These never imply calibrated SPL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementWarning {
    /// Levels are uncalibrated/relative; no absolute SPL claim is made.
    UncalibratedLevel,
    /// Mic/calibration metadata was supplied as text but not validated.
    CalibrationMetadataNotValidated,
    /// No `sample_rate_hz` metadata was declared.
    SampleRateNotDeclared,
}

impl fmt::Display for MeasurementWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UncalibratedLevel => write!(f, "levels are uncalibrated/relative, not SPL"),
            Self::CalibrationMetadataNotValidated => write!(
                f,
                "mic/calibration metadata was recorded as text but not validated"
            ),
            Self::SampleRateNotDeclared => write!(f, "sample rate was not declared"),
        }
    }
}

/// Metadata captured from CSV `# key: value` lines.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasurementMetadata {
    /// Source description (defaults to `"imported-csv"`).
    pub source: String,
    /// Optional provenance note recorded by caller/fixture.
    pub provenance: Option<String>,
    /// Optional declared sample rate in Hz (validated positive finite).
    pub sample_rate_hz: Option<f64>,
    /// Optional microphone label (text metadata only, not calibration).
    pub microphone: Option<String>,
    /// Optional calibration reference text (not validated calibration data).
    pub calibration: Option<String>,
    /// Always `false` from import: no validated SPL calibration chain exists.
    pub spl_calibrated: bool,
}

/// Validated measurement curve with declared units and metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    /// Source/calibration/sample-rate metadata.
    pub metadata: MeasurementMetadata,
    /// Strictly increasing frequencies in Hz (validated finite, positive).
    pub frequencies_hz: Vec<f64>,
    /// Magnitudes in [`Self::magnitude_unit`].
    pub magnitude: Vec<f64>,
    /// Declared magnitude unit.
    pub magnitude_unit: MagnitudeUnit,
    /// Optional phase values in [`Self::phase_unit`].
    pub phase: Option<Vec<f64>>,
    /// Optional declared phase unit.
    pub phase_unit: Option<PhaseUnit>,
    /// Non-fatal warnings (always includes uncalibrated-level warning).
    pub warnings: Vec<MeasurementWarning>,
}

impl Measurement {
    /// Number of frequency points.
    #[must_use]
    pub fn len(&self) -> usize {
        self.frequencies_hz.len()
    }

    /// True when there are no points (never true for successful imports).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frequencies_hz.is_empty()
    }

    /// Magnitudes converted to dB (`20 log10` for linear magnitudes; zero
    /// linear magnitude maps to `-inf`). Relative, uncalibrated.
    #[must_use]
    pub fn magnitude_db(&self) -> Vec<f64> {
        match self.magnitude_unit {
            MagnitudeUnit::Db => self.magnitude.clone(),
            MagnitudeUnit::Linear => self
                .magnitude
                .iter()
                .map(|&value| {
                    if value <= 0.0 {
                        f64::NEG_INFINITY
                    } else {
                        20.0 * value.log10()
                    }
                })
                .collect(),
        }
    }

    /// Optional phase converted to radians.
    #[must_use]
    pub fn phase_radians(&self) -> Option<Vec<f64>> {
        let phase = self.phase.as_ref()?;
        let unit = self.phase_unit?;
        Some(match unit {
            PhaseUnit::Radians => phase.clone(),
            PhaseUnit::Degrees => phase.iter().map(|value| value.to_radians()).collect(),
        })
    }
}

/// Typed CSV measurement import error.
#[derive(Debug, Clone, PartialEq)]
pub enum MeasurementError {
    /// Input exceeds [`MAX_CSV_BYTES`].
    InputTooLarge {
        /// Actual byte length.
        size: usize,
        /// Maximum accepted byte length.
        max: usize,
    },
    /// Input bytes were not valid UTF-8.
    InvalidUtf8 {
        /// Valid prefix length reported by the UTF-8 decoder.
        valid_up_to: usize,
    },
    /// No header row was found.
    MissingHeader,
    /// Header/subsequent metadata key is unknown.
    UnknownMetadata {
        /// 1-based line number.
        line: usize,
        /// Unknown key.
        key: String,
    },
    /// Metadata key appeared more than once.
    DuplicateMetadata {
        /// 1-based line number.
        line: usize,
        /// Duplicated key.
        key: String,
    },
    /// Metadata key had an empty value.
    EmptyMetadataValue {
        /// 1-based line number.
        line: usize,
        /// Key name.
        key: String,
    },
    /// `sample_rate_hz` metadata was not a positive finite number.
    InvalidMetadataSampleRate {
        /// 1-based line number.
        line: usize,
    },
    /// Header column was empty.
    EmptyHeaderColumn {
        /// 1-based line number.
        line: usize,
    },
    /// Header declared a recognized quantity with an unsupported unit.
    UnsupportedUnitColumn {
        /// 1-based line number.
        line: usize,
        /// Offending header column.
        column: String,
    },
    /// Header column was not recognized.
    UnknownHeaderColumn {
        /// 1-based line number.
        line: usize,
        /// Offending header column.
        column: String,
    },
    /// A header quantity appeared more than once.
    DuplicateColumn {
        /// 1-based line number.
        line: usize,
        /// Duplicated quantity/column.
        column: String,
    },
    /// A required header column was absent.
    MissingRequiredColumn {
        /// Required column description.
        column: &'static str,
    },
    /// Empty row encountered in the data section.
    EmptyRow {
        /// 1-based line number.
        line: usize,
    },
    /// Comment line encountered after the header.
    UnexpectedComment {
        /// 1-based line number.
        line: usize,
    },
    /// Row has a different column count than the header.
    WrongColumnCount {
        /// 1-based line number.
        line: usize,
        /// Header column count.
        expected: usize,
        /// Actual row field count.
        actual: usize,
    },
    /// Required field in a row was empty.
    EmptyField {
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        column: usize,
    },
    /// Field could not be parsed as `f64`.
    InvalidNumber {
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        column: usize,
        /// Raw rejected text.
        value: String,
    },
    /// Parsed number was NaN or infinite.
    NonFinite {
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        column: usize,
    },
    /// Frequency was zero or negative.
    NonPositiveFrequency {
        /// 1-based line number.
        line: usize,
        /// Rejected frequency.
        frequency_hz: f64,
    },
    /// Frequency repeated a previous value (not strictly increasing).
    DuplicateFrequency {
        /// 1-based line number.
        line: usize,
        /// Duplicated frequency.
        frequency_hz: f64,
    },
    /// Frequencies are not in ascending order.
    NonMonotonicFrequency {
        /// 1-based line number.
        line: usize,
        /// Previous frequency.
        previous_hz: f64,
        /// Current frequency.
        current_hz: f64,
    },
    /// Frequency exceeded Nyquist for the declared sample rate.
    FrequencyAboveNyquist {
        /// 1-based line number.
        line: usize,
        /// Rejected frequency.
        frequency_hz: f64,
        /// Nyquist limit.
        nyquist_hz: f64,
    },
    /// Linear magnitude was negative.
    NegativeMagnitude {
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        column: usize,
    },
    /// CSV contained a header but no data rows.
    NoDataRows,
    /// Row count exceeds [`MAX_MEASUREMENT_ROWS`].
    TooManyRows {
        /// Row count encountered.
        rows: usize,
        /// Maximum accepted row count.
        max: usize,
    },
}

impl fmt::Display for MeasurementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge { size, max } => {
                write!(f, "CSV input {size} bytes exceeds limit {max}")
            }
            Self::InvalidUtf8 { valid_up_to } => {
                write!(f, "CSV input is not valid UTF-8 at byte {valid_up_to}")
            }
            Self::MissingHeader => write!(f, "CSV measurement header row is missing"),
            Self::UnknownMetadata { line, key } => {
                write!(f, "unknown metadata key {key:?} on line {line}")
            }
            Self::DuplicateMetadata { line, key } => {
                write!(f, "duplicate metadata key {key:?} on line {line}")
            }
            Self::EmptyMetadataValue { line, key } => {
                write!(f, "empty metadata value for {key:?} on line {line}")
            }
            Self::InvalidMetadataSampleRate { line } => {
                write!(
                    f,
                    "sample_rate_hz metadata on line {line} must be positive finite"
                )
            }
            Self::EmptyHeaderColumn { line } => {
                write!(f, "empty CSV header column on line {line}")
            }
            Self::UnsupportedUnitColumn { line, column } => {
                write!(
                    f,
                    "unsupported unit/header column {column:?} on line {line}"
                )
            }
            Self::UnknownHeaderColumn { line, column } => {
                write!(f, "unknown CSV header column {column:?} on line {line}")
            }
            Self::DuplicateColumn { line, column } => {
                write!(f, "duplicate CSV column {column:?} on line {line}")
            }
            Self::MissingRequiredColumn { column } => {
                write!(f, "missing required CSV column: {column}")
            }
            Self::EmptyRow { line } => write!(f, "empty CSV data row on line {line}"),
            Self::UnexpectedComment { line } => {
                write!(f, "comment line {line} is not allowed after the header")
            }
            Self::WrongColumnCount {
                line,
                expected,
                actual,
            } => write!(f, "line {line} has {actual} columns, expected {expected}"),
            Self::EmptyField { line, column } => {
                write!(f, "empty field at line {line} column {column}")
            }
            Self::InvalidNumber {
                line,
                column,
                value,
            } => write!(f, "invalid number {value:?} at line {line} column {column}"),
            Self::NonFinite { line, column } => {
                write!(f, "non-finite value at line {line} column {column}")
            }
            Self::NonPositiveFrequency { line, frequency_hz } => {
                write!(f, "frequency {frequency_hz} Hz on line {line} must be > 0")
            }
            Self::DuplicateFrequency { line, frequency_hz } => {
                write!(f, "duplicate frequency {frequency_hz} Hz on line {line}")
            }
            Self::NonMonotonicFrequency {
                line,
                previous_hz,
                current_hz,
            } => write!(
                f,
                "frequency {current_hz} Hz on line {line} is below previous {previous_hz} Hz"
            ),
            Self::FrequencyAboveNyquist {
                line,
                frequency_hz,
                nyquist_hz,
            } => write!(
                f,
                "frequency {frequency_hz} Hz on line {line} exceeds Nyquist {nyquist_hz} Hz"
            ),
            Self::NegativeMagnitude { line, column } => {
                write!(
                    f,
                    "negative linear magnitude at line {line} column {column}"
                )
            }
            Self::NoDataRows => write!(f, "CSV measurement has no data rows"),
            Self::TooManyRows { rows, max } => {
                write!(f, "CSV has {rows} rows, exceeding limit {max}")
            }
        }
    }
}

impl std::error::Error for MeasurementError {}

struct HeaderSpec {
    frequency_column: usize,
    magnitude_column: usize,
    magnitude_unit: MagnitudeUnit,
    phase_column: Option<usize>,
    phase_unit: Option<PhaseUnit>,
    column_count: usize,
}

enum Quantity {
    Frequency,
    Magnitude(MagnitudeUnit),
    Phase(PhaseUnit),
}

fn parse_header(line: usize, text: &str) -> Result<HeaderSpec, MeasurementError> {
    let raw_columns: Vec<&str> = text.split(',').map(str::trim).collect();
    if raw_columns.is_empty() {
        return Err(MeasurementError::EmptyHeaderColumn { line });
    }
    let mut frequency_column = None;
    let mut magnitude_column = None;
    let mut magnitude_unit = None;
    let mut phase_column = None;
    let mut phase_unit = None;
    for (index, column) in raw_columns.iter().enumerate() {
        if column.is_empty() {
            return Err(MeasurementError::EmptyHeaderColumn { line });
        }
        let normalized = column.to_ascii_lowercase();
        let quantity = match normalized.as_str() {
            "frequency_hz" => Quantity::Frequency,
            "magnitude_db" => Quantity::Magnitude(MagnitudeUnit::Db),
            "magnitude_linear" => Quantity::Magnitude(MagnitudeUnit::Linear),
            "phase_deg" => Quantity::Phase(PhaseUnit::Degrees),
            "phase_rad" => Quantity::Phase(PhaseUnit::Radians),
            other => {
                if other.starts_with("frequency_")
                    || other.starts_with("magnitude_")
                    || other.starts_with("phase_")
                {
                    return Err(MeasurementError::UnsupportedUnitColumn {
                        line,
                        column: (*column).to_owned(),
                    });
                }
                return Err(MeasurementError::UnknownHeaderColumn {
                    line,
                    column: (*column).to_owned(),
                });
            }
        };
        match quantity {
            Quantity::Frequency => {
                if frequency_column.is_some() {
                    return Err(MeasurementError::DuplicateColumn {
                        line,
                        column: "frequency_hz".to_owned(),
                    });
                }
                frequency_column = Some(index);
            }
            Quantity::Magnitude(unit) => {
                if magnitude_column.is_some() {
                    return Err(MeasurementError::DuplicateColumn {
                        line,
                        column: "magnitude".to_owned(),
                    });
                }
                magnitude_column = Some(index);
                magnitude_unit = Some(unit);
            }
            Quantity::Phase(unit) => {
                if phase_column.is_some() {
                    return Err(MeasurementError::DuplicateColumn {
                        line,
                        column: "phase".to_owned(),
                    });
                }
                phase_column = Some(index);
                phase_unit = Some(unit);
            }
        }
    }
    let frequency_column = frequency_column.ok_or(MeasurementError::MissingRequiredColumn {
        column: "frequency_hz",
    })?;
    let magnitude_column = magnitude_column.ok_or(MeasurementError::MissingRequiredColumn {
        column: "magnitude_db or magnitude_linear",
    })?;
    let magnitude_unit = magnitude_unit.unwrap_or(MagnitudeUnit::Db);
    Ok(HeaderSpec {
        frequency_column,
        magnitude_column,
        magnitude_unit,
        phase_column,
        phase_unit,
        column_count: raw_columns.len(),
    })
}

struct MetadataBuilder {
    source: Option<String>,
    provenance: Option<String>,
    sample_rate_hz: Option<f64>,
    microphone: Option<String>,
    calibration: Option<String>,
    seen_keys: Vec<&'static str>,
}

impl MetadataBuilder {
    fn new() -> Self {
        Self {
            source: None,
            provenance: None,
            sample_rate_hz: None,
            microphone: None,
            calibration: None,
            seen_keys: Vec::new(),
        }
    }

    fn mark_seen(&mut self, line: usize, key: &'static str) -> Result<(), MeasurementError> {
        if self.seen_keys.contains(&key) {
            return Err(MeasurementError::DuplicateMetadata {
                line,
                key: key.to_owned(),
            });
        }
        self.seen_keys.push(key);
        Ok(())
    }

    fn parse_comment_line(&mut self, line: usize, trimmed: &str) -> Result<(), MeasurementError> {
        let content = trimmed.trim_start_matches('#').trim();
        let Some((key, value)) = content.split_once(':') else {
            return Ok(());
        };
        let key_normalized = key.trim().to_ascii_lowercase();
        let value = value.trim();
        let canonical: &'static str = match key_normalized.as_str() {
            "source" => "source",
            "provenance" => "provenance",
            "sample_rate_hz" => "sample_rate_hz",
            "mic" => "mic",
            "calibration" => "calibration",
            other => {
                return Err(MeasurementError::UnknownMetadata {
                    line,
                    key: other.to_owned(),
                });
            }
        };
        if value.is_empty() {
            return Err(MeasurementError::EmptyMetadataValue {
                line,
                key: canonical.to_owned(),
            });
        }
        self.mark_seen(line, canonical)?;
        match canonical {
            "source" => self.source = Some(value.to_owned()),
            "provenance" => self.provenance = Some(value.to_owned()),
            "mic" => self.microphone = Some(value.to_owned()),
            "calibration" => self.calibration = Some(value.to_owned()),
            "sample_rate_hz" => {
                let rate = value
                    .parse::<f64>()
                    .map_err(|_| MeasurementError::InvalidMetadataSampleRate { line })?;
                if !rate.is_finite() || rate <= 0.0 {
                    return Err(MeasurementError::InvalidMetadataSampleRate { line });
                }
                self.sample_rate_hz = Some(rate);
            }
            _ => unreachable!("canonical metadata keys are exhaustive"),
        }
        Ok(())
    }
}

fn parse_row_number(line: usize, column: usize, field: &str) -> Result<f64, MeasurementError> {
    if field.is_empty() {
        return Err(MeasurementError::EmptyField {
            line,
            column: column + 1,
        });
    }
    let value = field
        .parse::<f64>()
        .map_err(|_| MeasurementError::InvalidNumber {
            line,
            column: column + 1,
            value: field.to_owned(),
        })?;
    if !value.is_finite() {
        return Err(MeasurementError::NonFinite {
            line,
            column: column + 1,
        });
    }
    Ok(value)
}

fn parse_measurement_csv_str(input: &str) -> Result<Measurement, MeasurementError> {
    if input.len() > MAX_CSV_BYTES {
        return Err(MeasurementError::InputTooLarge {
            size: input.len(),
            max: MAX_CSV_BYTES,
        });
    }
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut metadata_builder = MetadataBuilder::new();
    let mut header: Option<(usize, HeaderSpec)> = None;
    let mut lines = input.lines().enumerate().peekable();
    for (line_index, line) in lines.by_ref() {
        let line_number = line_index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            metadata_builder.parse_comment_line(line_number, trimmed)?;
            continue;
        }
        header = Some((line_number, parse_header(line_number, line)?));
        break;
    }
    let Some((_header_line, header_spec)) = header else {
        return Err(MeasurementError::MissingHeader);
    };

    let sample_rate_hz = metadata_builder.sample_rate_hz;
    let mut frequencies_hz = Vec::new();
    let mut magnitude = Vec::new();
    let mut phase = Vec::new();
    let has_phase = header_spec.phase_column.is_some();
    let mut rows = 0usize;
    for (line_index, line) in lines {
        let line_number = line_index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Err(MeasurementError::EmptyRow { line: line_number });
        }
        if trimmed.starts_with('#') {
            return Err(MeasurementError::UnexpectedComment { line: line_number });
        }
        rows += 1;
        if rows > MAX_MEASUREMENT_ROWS {
            return Err(MeasurementError::TooManyRows {
                rows,
                max: MAX_MEASUREMENT_ROWS,
            });
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        if fields.len() != header_spec.column_count {
            return Err(MeasurementError::WrongColumnCount {
                line: line_number,
                expected: header_spec.column_count,
                actual: fields.len(),
            });
        }
        let frequency_hz = parse_row_number(
            line_number,
            header_spec.frequency_column,
            fields[header_spec.frequency_column],
        )?;
        if frequency_hz <= 0.0 {
            return Err(MeasurementError::NonPositiveFrequency {
                line: line_number,
                frequency_hz,
            });
        }
        if let Some(sample_rate_hz) = sample_rate_hz {
            let nyquist_hz = sample_rate_hz / 2.0;
            if frequency_hz > nyquist_hz {
                return Err(MeasurementError::FrequencyAboveNyquist {
                    line: line_number,
                    frequency_hz,
                    nyquist_hz,
                });
            }
        }
        if let Some(&previous_hz) = frequencies_hz.last() {
            if frequency_hz.total_cmp(&previous_hz) == Ordering::Equal {
                return Err(MeasurementError::DuplicateFrequency {
                    line: line_number,
                    frequency_hz,
                });
            }
            if frequency_hz < previous_hz {
                return Err(MeasurementError::NonMonotonicFrequency {
                    line: line_number,
                    previous_hz,
                    current_hz: frequency_hz,
                });
            }
        }
        let magnitude_value = parse_row_number(
            line_number,
            header_spec.magnitude_column,
            fields[header_spec.magnitude_column],
        )?;
        if header_spec.magnitude_unit == MagnitudeUnit::Linear && magnitude_value < 0.0 {
            return Err(MeasurementError::NegativeMagnitude {
                line: line_number,
                column: header_spec.magnitude_column + 1,
            });
        }
        let phase_value = match header_spec.phase_column {
            Some(column) => Some(parse_row_number(line_number, column, fields[column])?),
            None => None,
        };
        frequencies_hz.push(frequency_hz);
        magnitude.push(magnitude_value);
        if let Some(value) = phase_value {
            phase.push(value);
        }
    }
    if rows == 0 {
        return Err(MeasurementError::NoDataRows);
    }
    let phase = if has_phase { Some(phase) } else { None };

    let metadata = MeasurementMetadata {
        source: metadata_builder
            .source
            .unwrap_or_else(|| "imported-csv".to_owned()),
        provenance: metadata_builder.provenance,
        sample_rate_hz,
        microphone: metadata_builder.microphone,
        calibration: metadata_builder.calibration,
        spl_calibrated: false,
    };
    let mut warnings = vec![MeasurementWarning::UncalibratedLevel];
    if metadata.microphone.is_some() || metadata.calibration.is_some() {
        warnings.push(MeasurementWarning::CalibrationMetadataNotValidated);
    }
    if metadata.sample_rate_hz.is_none() {
        warnings.push(MeasurementWarning::SampleRateNotDeclared);
    }
    Ok(Measurement {
        metadata,
        frequencies_hz,
        magnitude,
        magnitude_unit: header_spec.magnitude_unit,
        phase,
        phase_unit: header_spec.phase_unit,
        warnings,
    })
}

/// Parse a CSV measurement curve from UTF-8 text.
///
/// Schema: optional `# key: value` metadata lines (keys `source`,
/// `provenance`, `sample_rate_hz`, `mic`, `calibration`; other `#` lines
/// without `:` are comments), then a header with `frequency_hz`, exactly one
/// of `magnitude_db`/`magnitude_linear`, and optionally one of
/// `phase_deg`/`phase_rad`. Data rows must be non-empty, finite, strictly
/// ascending in frequency, and every declared unit is encoded in the column
/// name so unsupported units are rejected. Blank lines in the data section
/// are errors. Always returns `spl_calibrated = false`.
pub fn parse_measurement_csv(input: &str) -> Result<Measurement, MeasurementError> {
    parse_measurement_csv_str(input)
}

/// Parse a CSV measurement curve from raw bytes (validated as UTF-8).
pub fn parse_measurement_csv_bytes(bytes: &[u8]) -> Result<Measurement, MeasurementError> {
    if bytes.len() > MAX_CSV_BYTES {
        return Err(MeasurementError::InputTooLarge {
            size: bytes.len(),
            max: MAX_CSV_BYTES,
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|error| MeasurementError::InvalidUtf8 {
        valid_up_to: error.valid_up_to(),
    })?;
    parse_measurement_csv_str(text)
}
