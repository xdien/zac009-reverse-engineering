//! Typed pure errors for the in-memory simulator, fixture loaders and logs.

use std::fmt;
use std::path::PathBuf;

use crate::fixture::FixtureKind;

/// Error returned by simulator state, fixture, fault-queue and log helpers.
///
/// No variant implies any physical device interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulatorError {
    /// A byte buffer had an unexpected size.
    InvalidLength {
        /// Human-readable buffer name.
        context: &'static str,
        /// Expected byte length.
        expected: usize,
        /// Actual byte length.
        actual: usize,
    },
    /// A numeric/index input lies outside its accepted range (never clamped).
    OutOfRange {
        /// Field name.
        field: &'static str,
        /// Rejected value rendered for diagnostics.
        value: String,
        /// Inclusive lower bound rendered for diagnostics.
        min: String,
        /// Inclusive upper bound rendered for diagnostics.
        max: String,
    },
    /// A fault kind string is not part of the reference fault vocabulary.
    UnknownFaultKind {
        /// Rejected text.
        kind: String,
    },
    /// A fixture kind string is not one of the tracked fixtures.
    UnknownFixtureKind {
        /// Rejected text.
        kind: String,
    },
    /// Reading a fixture or writing a diagnostic log failed.
    Io {
        /// Target path.
        path: PathBuf,
        /// OS error text.
        message: String,
    },
    /// A fixture path was rejected (non-regular file, symlink or device tree).
    FixturePathRejected {
        /// Rejected path.
        path: PathBuf,
        /// Why it was rejected.
        reason: &'static str,
    },
    /// Fixture byte length differs from the tracked manifest size.
    FixtureSizeMismatch {
        /// Fixture kind.
        kind: FixtureKind,
        /// Manifest size.
        expected: usize,
        /// Supplied size.
        actual: usize,
    },
    /// Fixture SHA-256 differs from the tracked manifest hash.
    FixtureSha256Mismatch {
        /// Fixture kind.
        kind: FixtureKind,
        /// Manifest hash.
        expected: &'static str,
        /// Computed hash of the supplied bytes.
        actual: String,
    },
    /// Two fixtures for the same bank were combined.
    DuplicateFixtureBank {
        /// Human-readable detail.
        detail: &'static str,
    },
}

impl fmt::Display for SimulatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength {
                context,
                expected,
                actual,
            } => write!(
                f,
                "{context} must be exactly {expected} bytes, got {actual}"
            ),
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => write!(f, "{field} value {value} outside {min}..{max}"),
            Self::UnknownFaultKind { kind } => write!(f, "unknown fault kind: {kind}"),
            Self::UnknownFixtureKind { kind } => write!(f, "unknown fixture kind: {kind}"),
            Self::Io { path, message } => {
                write!(f, "I/O error for {}: {message}", path.display())
            }
            Self::FixturePathRejected { path, reason } => {
                write!(f, "fixture path {} rejected: {reason}", path.display())
            }
            Self::FixtureSizeMismatch {
                kind,
                expected,
                actual,
            } => write!(
                f,
                "fixture {} size mismatch: expected {expected}, got {actual}",
                kind.relative_path()
            ),
            Self::FixtureSha256Mismatch {
                kind,
                expected,
                actual,
            } => write!(
                f,
                "fixture {} SHA-256 mismatch: expected {expected}, got {actual}",
                kind.relative_path()
            ),
            Self::DuplicateFixtureBank { detail } => {
                write!(f, "duplicate fixture bank: {detail}")
            }
        }
    }
}

impl std::error::Error for SimulatorError {}
