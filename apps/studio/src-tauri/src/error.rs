//! Structured, host-path-free errors for the ZAC Studio command boundary.

use std::fmt;

use serde_json::{Map, Value, json};
use zac009_core::CoreError;
use zac009_core::SessionError;
use zac009_simulator::{FixtureKind, SimulatorError};
use zac009_transport::TransportError;

pub use crate::dto::StudioError;

/// Allowed public channel labels for structured error details.
pub const ALLOWED_CHANNELS: [&str; 10] =
    ["H1", "H2", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10"];

impl StudioError {
    /// Construct a basic structured error.
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: None,
        }
    }

    /// Attach JSON details.
    #[must_use]
    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    /// Error for an invalid `H1..H10` channel argument.
    #[must_use]
    pub fn invalid_channel(value: &str) -> Self {
        Self::new(
            "invalid_channel",
            "Channel must be a public channel id in H1..H10; H0, H11+ and non-channel strings are rejected.",
        )
        .with_details(json!({
            "channel": value,
            "allowed": ALLOWED_CHANNELS,
        }))
    }

    /// Error for a fixture file that failed size/hash/path/IO validation.
    ///
    /// The message and details deliberately omit absolute host paths; only the
    /// repository-relative fixture name is reported.
    #[must_use]
    pub fn fixture_load_failed(kind: FixtureKind, error: &SimulatorError) -> Self {
        let fixture = kind.relative_path();
        let (reason, guidance, extra) = match error {
            SimulatorError::FixtureSizeMismatch {
                expected, actual, ..
            } => (
                "size_mismatch",
                "Fixture size does not match the tracked manifest; restore the tracked export-01 fixture without substituting bytes.",
                json!({ "expectedSize": expected, "actualSize": actual }),
            ),
            SimulatorError::FixtureSha256Mismatch {
                expected, actual, ..
            } => (
                "sha256_mismatch",
                "Fixture SHA-256 does not match the tracked manifest; restore the tracked export-01 fixture without substituting bytes.",
                json!({ "expectedSha256": expected, "actualSha256": actual }),
            ),
            SimulatorError::FixturePathRejected { reason, .. } => (
                "path_rejected",
                "Fixture path must be a regular file; symlinks, directories and device/proc/sys paths are rejected.",
                json!({ "rejectedReason": reason }),
            ),
            SimulatorError::Io { .. } => (
                "io_error",
                "Fixture could not be read. Run from the repository checkout with the tracked export-01 fixtures present, or set ZAC_STUDIO_FIXTURE_DIR to a directory containing bank-03.bin and bank-04.bin.",
                json!({}),
            ),
            SimulatorError::DuplicateFixtureBank { .. } => (
                "duplicate_bank",
                "Fixture bundle contains duplicate bank data; supply one Bank03 and one Bank04 fixture.",
                json!({}),
            ),
            _ => (
                "invalid_fixture",
                "Fixture validation failed; restore the tracked export-01 fixtures.",
                json!({}),
            ),
        };
        let message = format!("Fixture {fixture} failed to load ({reason}). {guidance}");
        let mut details = Map::new();
        details.insert("fixture".to_owned(), Value::from(fixture));
        details.insert("reason".to_owned(), Value::from(reason));
        if let Value::Object(extra) = extra {
            details.extend(extra);
        }
        Self::new("fixture_load_failed", message).with_details(Value::Object(details))
    }

    /// Error for a fixture bundle that failed after individual validation.
    #[must_use]
    pub fn fixture_bundle_failed(fixture: &str, error: &SimulatorError) -> Self {
        let reason = match error {
            SimulatorError::DuplicateFixtureBank { .. } => "duplicate_bank",
            _ => "invalid_fixture",
        };
        Self::new(
            "fixture_load_failed",
            format!(
                "Fixture bundle {fixture} failed to load ({reason}); restore the tracked export-01 fixtures."
            ),
        )
        .with_details(json!({ "fixture": fixture, "reason": reason }))
    }

    /// Error for a session open or read failure, with a stable reason code.
    #[must_use]
    pub fn session_error(code: &str, error: &SessionError) -> Self {
        Self::new(code, error.to_string())
            .with_details(json!({ "reason": session_error_reason(error) }))
    }

    /// Error for a field-codec decode failure on a well-formed block.
    #[must_use]
    pub fn decode_failed(channel: &str, error: &CoreError) -> Self {
        Self::new(
            "decode_failed",
            format!("Decoded field data for {channel} failed: {error}"),
        )
        .with_details(json!({ "channel": channel, "reason": "decode_error" }))
    }

    /// Error for an overview decode failure outside a channel scope (globals).
    #[must_use]
    pub fn overview_decode_failed(scope: &str, error: &CoreError) -> Self {
        Self::new(
            "decode_failed",
            format!("Decoded overview {scope} failed: {error}"),
        )
        .with_details(json!({ "scope": scope, "reason": "decode_error" }))
    }
}

impl fmt::Display for StudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for StudioError {}

/// Stable machine-readable reason label for a `SessionError`.
#[must_use]
pub fn session_error_reason(error: &SessionError) -> &'static str {
    match error {
        SessionError::Closed => "session_closed",
        SessionError::Faulted => "session_faulted",
        SessionError::WriteStateUnknown { .. } => "write_state_unknown",
        SessionError::NotVerified => "session_not_verified",
        SessionError::UnsupportedVersion { .. } => "unsupported_firmware_version",
        SessionError::Disconnected => "transport_disconnected",
        SessionError::RecoveryBlockMismatch { .. } => "recovery_block_mismatch",
        SessionError::InvalidRecord { .. } => "invalid_record",
        SessionError::RecoveryNotRequired => "recovery_not_required",
        SessionError::Plan(_) => "write_plan_error",
        SessionError::UnexpectedPayload { .. } => "unexpected_payload",
        SessionError::Request(_) => "request_error",
        SessionError::Transport(transport) => transport_error_reason(transport),
        SessionError::Protocol(_) => "protocol_error",
        SessionError::Snapshot(_) => "snapshot_error",
    }
}

fn transport_error_reason(error: &TransportError) -> &'static str {
    match error {
        TransportError::Timeout => "transport_timeout",
        TransportError::Disconnected => "transport_disconnected",
        TransportError::Io(_) => "transport_io_error",
        TransportError::Protocol(_) => "transport_protocol_error",
        TransportError::Unsupported(_) => "transport_unsupported",
        TransportError::Cancelled => "transport_cancelled",
        TransportError::MessageTooLarge { .. } => "transport_message_too_large",
    }
}
