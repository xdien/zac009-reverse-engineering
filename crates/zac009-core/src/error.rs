//! Typed, offline-only errors for pure field codecs and RMW helpers.

use std::fmt;

/// Error returned by field decoding, encoding, validation and RMW patching.
///
/// These errors are domain validation results only; no variant implies any
/// transport or device state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// Input had an unexpected byte length.
    InvalidLength {
        /// Human-readable description of the accepted lengths.
        expected: &'static str,
        /// Actual input length in bytes.
        actual: usize,
    },
    /// Input argument is invalid (for example NaN/inf or an invalid index).
    InvalidArgument(String),
    /// A floating-point input was NaN or infinite.
    NotFinite {
        /// Name of the offending argument.
        field: &'static str,
    },
    /// An integer value lies outside an accepted range; it is never clamped.
    OutOfRange {
        /// Field or conversion name.
        field: &'static str,
        /// Rejected value rendered for diagnostics.
        value: String,
        /// Inclusive lower bound rendered for diagnostics.
        min: String,
        /// Inclusive upper bound rendered for diagnostics.
        max: String,
    },
    /// Field name is not part of the reference vocabulary.
    UnknownField(String),
    /// Field exists in a peer candidate schema but has UNKNOWN semantics or is
    /// deliberately not exposed as a writable control for ZAC-009.
    UnsupportedField(String),
    /// A write policy gate rejected the requested value.
    PolicyViolation(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { expected, actual } => {
                write!(f, "invalid length: expected {expected}, got {actual} bytes")
            }
            Self::InvalidArgument(message) => write!(f, "invalid argument: {message}"),
            Self::NotFinite { field } => write!(f, "{field} must be finite"),
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => write!(f, "{field} value {value} outside {min}..{max}"),
            Self::UnknownField(field) => write!(f, "unknown field: {field}"),
            Self::UnsupportedField(field) => {
                write!(f, "field is unsupported/read-only for ZAC-009: {field}")
            }
            Self::PolicyViolation(message) => write!(f, "write policy violation: {message}"),
        }
    }
}

impl std::error::Error for CoreError {}
