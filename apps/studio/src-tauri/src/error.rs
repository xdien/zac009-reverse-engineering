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
                "Fixture could not be read. Default builds use embedded export-01 fixture copies verified against tracked hashes; an explicit ZAC_STUDIO_FIXTURE_DIR override must contain bank-03.bin and bank-04.bin.",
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

    /// Error for malformed request DTOs (unknown fields, wrong shapes).
    #[must_use]
    pub fn invalid_request(scope: &str) -> Self {
        Self::new(
            "invalid_request",
            format!("Request body for {scope} is invalid or contains unsupported fields."),
        )
        .with_details(json!({ "scope": scope, "reason": "invalid_request" }))
    }

    /// Error for an invalid preset identifier (strict `[A-Za-z0-9_-]+`).
    #[must_use]
    pub fn invalid_preset_id() -> Self {
        Self::new(
            "invalid_preset_id",
            "Preset id must match [A-Za-z0-9_-]+ and be at most 128 characters; path separators and traversal are rejected.",
        )
        .with_details(json!({ "reason": "invalid_preset_id" }))
    }

    /// Error for an invalid snapshot identifier.
    #[must_use]
    pub fn invalid_snapshot_id() -> Self {
        Self::new(
            "invalid_snapshot_id",
            "Snapshot id must match [A-Za-z0-9_-]+ and be at most 128 characters.",
        )
        .with_details(json!({ "reason": "invalid_snapshot_id" }))
    }

    /// Error for an invalid plan identifier.
    #[must_use]
    pub fn invalid_plan_id() -> Self {
        Self::new(
            "invalid_plan_id",
            "Plan id must match [A-Za-z0-9_-]+ and be at most 128 characters.",
        )
        .with_details(json!({ "reason": "invalid_plan_id" }))
    }

    /// Error when a referenced preset does not exist.
    #[must_use]
    pub fn preset_not_found() -> Self {
        Self::new(
            "preset_not_found",
            "Preset was not found in the local preset library.",
        )
        .with_details(json!({ "reason": "not_found" }))
    }

    /// Error when a referenced in-memory snapshot does not exist.
    #[must_use]
    pub fn snapshot_not_found() -> Self {
        Self::new(
            "snapshot_not_found",
            "Snapshot id was not captured in this simulator session; capture a fresh snapshot.",
        )
        .with_details(json!({ "reason": "not_found" }))
    }

    /// Error when a referenced plan does not exist.
    #[must_use]
    pub fn plan_not_found() -> Self {
        Self::new(
            "plan_not_found",
            "Plan id does not exist in this simulator session; prepare a new dry-run plan.",
        )
        .with_details(json!({ "reason": "not_found" }))
    }

    /// Error when a one-time plan was already consumed.
    #[must_use]
    pub fn plan_already_used() -> Self {
        Self::new(
            "plan_already_used",
            "Plan was already consumed; create a new dry-run plan before executing again.",
        )
        .with_details(json!({ "reason": "already_used" }))
    }

    /// Error when a plan is not approved for execution.
    #[must_use]
    pub fn plan_not_approved() -> Self {
        Self::new(
            "plan_not_approved",
            "Plan has no approved effective changes and cannot be executed.",
        )
        .with_details(json!({ "reason": "not_approved" }))
    }

    /// Error when explicit confirmation is missing.
    #[must_use]
    pub fn confirmation_required() -> Self {
        Self::new(
            "confirmation_required",
            "Explicit confirmation is required: pass confirmPlanId equal to planId.",
        )
        .with_details(json!({
            "requiredField": "confirmPlanId",
            "reason": "confirmation_required",
        }))
    }

    /// Error when explicit confirmation does not match the plan.
    #[must_use]
    pub fn confirmation_mismatch() -> Self {
        Self::new(
            "confirmation_mismatch",
            "Explicit confirmation value does not match this plan id; no write was performed.",
        )
        .with_details(json!({
            "requiredField": "confirmPlanId",
            "reason": "confirmation_mismatch",
        }))
    }

    /// Error when an apply/restore command receives the wrong plan kind.
    #[must_use]
    pub fn wrong_plan_kind(expected: &str, actual: &str) -> Self {
        Self::new(
            "wrong_plan_kind",
            format!("Wrong plan kind: expected {expected} plan, got {actual} plan."),
        )
        .with_details(json!({ "expected": expected, "actual": actual }))
    }

    /// Error when a plan is stale, expired or bound to another session/state.
    #[must_use]
    pub fn stale_plan(reason: &'static str) -> Self {
        let label = match reason {
            "expired" => "expired",
            "state_changed" => "state_changed",
            "session_mismatch" => "session_mismatch",
            "predecessor_changed" => "predecessor_changed",
            "lifecycle_invalidated" => "lifecycle_invalidated",
            _ => "stale",
        };
        let message = match reason {
            "expired" => {
                "Plan expired before execution; create a new dry-run plan. No write was performed."
            }
            "state_changed" => {
                "Simulator state changed since the plan was prepared; create a new dry-run plan. No write was performed."
            }
            "session_mismatch" => {
                "Plan belongs to a different simulator session binding; create a new dry-run plan. No write was performed."
            }
            "predecessor_changed" => {
                "Plan predecessor bytes changed; create a new dry-run plan. No write was performed."
            }
            "lifecycle_invalidated" => {
                "Plan was invalidated by a lifecycle change (suspend/hide/disconnect); create a new dry-run plan. No write was performed."
            }
            _ => "Plan is stale; create a new dry-run plan. No write was performed.",
        };
        Self::new("stale_plan", message).with_details(json!({ "reason": label }))
    }

    /// Error for invalid local preset metadata (name/description/snapshot).
    #[must_use]
    pub fn invalid_preset_metadata(reason: &'static str, message: impl Into<String>) -> Self {
        Self::new("invalid_preset_metadata", message).with_details(json!({ "reason": reason }))
    }

    /// Error for an invalid typed change set.
    #[must_use]
    pub fn invalid_change(reason: &'static str, message: impl Into<String>) -> Self {
        Self::new("invalid_change", message).with_details(json!({ "reason": reason }))
    }

    /// Error for a malformed measurement identifier (strict `[A-Za-z0-9_-]+`).
    #[must_use]
    pub fn invalid_measurement_id() -> Self {
        Self::new(
            "invalid_measurement_id",
            "Measurement id must match [A-Za-z0-9_-]+ and be at most 64 characters; path separators and traversal are rejected.",
        )
        .with_details(json!({ "reason": "invalid_measurement_id" }))
    }

    /// Error when a referenced in-memory measurement does not exist.
    #[must_use]
    pub fn measurement_not_found() -> Self {
        Self::new(
            "measurement_not_found",
            "Measurement id was not found in this application session's in-memory store; import the measurement again.",
        )
        .with_details(json!({ "reason": "not_found" }))
    }

    /// Error for a bounded in-memory measurement store limit.
    #[must_use]
    pub fn measurement_store_limit(reason: &'static str, details: Value) -> Self {
        Self::new(
            "measurement_store_limit",
            format!("In-memory measurement store limit reached ({reason}); delete measurements or start a new session."),
        )
        .with_details(details)
    }

    /// Error for an imported CSV/WAV measurement rejected by the parser or
    /// bridge bounds. Details are sanitized and path-free.
    #[must_use]
    pub fn measurement_import_rejected(
        kind: &'static str,
        reason: &'static str,
        extra: Value,
    ) -> Self {
        let mut details = Map::new();
        details.insert("kind".to_owned(), Value::from(kind));
        details.insert("reason".to_owned(), Value::from(reason));
        if let Value::Object(extra) = extra {
            details.extend(extra);
        }
        Self::new(
            "measurement_import_rejected",
            format!(
                "Measurement import rejected ({kind}: {reason}); no measurement was registered."
            ),
        )
        .with_details(Value::Object(details))
    }

    /// Error when a stored measurement kind/role/layout cannot be used for a
    /// requested analysis step. Messages never include host paths.
    #[must_use]
    pub fn incompatible_measurement(reason: &'static str, message: impl Into<String>) -> Self {
        Self::new("incompatible_measurement", message).with_details(json!({ "reason": reason }))
    }

    /// Error for a semantically invalid analysis request bound.
    #[must_use]
    pub fn invalid_analysis_request(reason: &'static str, message: impl Into<String>) -> Self {
        Self::new("invalid_analysis_request", message).with_details(json!({ "reason": reason }))
    }

    /// Error for a Studio Auto EQ request that claims calibrated SPL or a
    /// validated calibration chain. ZAC Studio has no calibration workflow and
    /// never attests calls; the message/details deliberately echo no payload.
    #[must_use]
    pub fn calibration_validation_unsupported() -> Self {
        Self::new(
            "calibration_validation_unsupported",
            "ZAC Studio does not implement or validate any SPL/microphone calibration chain; Auto EQ proposals are always uncalibrated relative-only. Remove calibration claims and rerun.",
        )
        .with_details(json!({
            "reason": "calibration_validation_unsupported",
            "unsupported": "CalibrationValidationUnsupported",
        }))
    }

    /// Error when generated proposal/export output exceeds the bounded IPC cap.
    #[must_use]
    pub fn analysis_output_too_large(reason: &'static str, size: usize, max: usize) -> Self {
        Self::new(
            "analysis_output_too_large",
            "Generated analysis output exceeded the bounded response cap; reduce the analysis grid or input size.",
        )
        .with_details(json!({ "reason": reason, "size": size, "max": max }))
    }

    /// Error for a change rejected by the conservative mutation policy.
    #[must_use]
    pub fn policy_rejected(
        message: impl Into<String>,
        record: Option<u8>,
        reason: &'static str,
    ) -> Self {
        let mut details = Map::new();
        details.insert("reason".to_owned(), Value::from(reason));
        if let Some(record) = record {
            details.insert("record".to_owned(), Value::from(record));
        }
        Self::new("policy_rejected", message).with_details(Value::Object(details))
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
