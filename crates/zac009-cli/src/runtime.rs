//! Simulator session construction and error classification helpers.

use std::time::Duration;

use zac009_core::{ApplyError, PlanError, Session, SessionConfig, SessionError};
use zac009_protocol::DEFAULT_ADDRESS;
use zac009_simulator::{SimulatorDevice, SimulatorTransport};

use crate::error::CliError;

/// Default per-transaction timeout used for in-memory simulator sessions.
pub const SIMULATOR_TIMEOUT_MS: u64 = 500;

/// Open one simulator session against `device`.
///
/// # Errors
///
/// Maps open/version verification failures to structured exit-3 errors (or
/// policy classification if a plan error is nested).
pub fn open_simulator_session(
    device: &SimulatorDevice,
    allow_writes: bool,
) -> Result<Session<SimulatorTransport>, CliError> {
    let mut config =
        SessionConfig::new(DEFAULT_ADDRESS, Duration::from_millis(SIMULATOR_TIMEOUT_MS));
    if allow_writes {
        config = config.allow_writes();
    }
    Session::open(SimulatorTransport::new(device.clone()), config).map_err(session_error)
}

/// Classify a `SessionError` into the documented CLI exit codes.
#[must_use]
pub fn session_error(error: SessionError) -> CliError {
    match error {
        SessionError::Plan(plan) => plan_error(plan),
        other => CliError::protocol("session_error", other.to_string()),
    }
}

/// Classify a `PlanError` as a policy refusal (exit 4) or snapshot/data error.
#[must_use]
pub fn plan_error(error: PlanError) -> CliError {
    match &error {
        PlanError::Snapshot(_) => CliError::protocol("snapshot_error", error.to_string()),
        PlanError::WritePolicyDenied => CliError::policy("write_policy_denied", error.to_string()),
        PlanError::DeviceIdentityUnverified | PlanError::DeviceIdentityChanged => {
            CliError::policy("device_identity_unverified", error.to_string())
        }
        PlanError::UnsupportedMutation(_) => {
            CliError::policy("unsupported_mutation", error.to_string())
        }
        PlanError::UnsupportedTarget { .. } => {
            CliError::policy("unsupported_target", error.to_string())
        }
        PlanError::SnapshotMismatch { .. } => {
            CliError::policy("snapshot_mismatch", error.to_string())
        }
        PlanError::NoChange => CliError::policy("no_change", error.to_string()),
        PlanError::WriteStateUnknown { .. } => {
            CliError::policy("write_state_unknown", error.to_string())
        }
        PlanError::SessionMismatch => CliError::policy("session_mismatch", error.to_string()),
        PlanError::SessionFaulted => CliError::policy("session_faulted", error.to_string()),
        PlanError::SessionNotVerified => {
            CliError::policy("session_not_verified", error.to_string())
        }
        PlanError::SessionClosed => CliError::policy("session_closed", error.to_string()),
        PlanError::TransportNotReady { .. } => {
            CliError::policy("transport_not_ready", error.to_string())
        }
        PlanError::InvalidRecord { .. } => CliError::policy("invalid_record", error.to_string()),
        PlanError::InvalidPayloadLength { .. } => {
            CliError::policy("invalid_payload_length", error.to_string())
        }
    }
}

/// Classify an `ApplyError` as a safety/policy/confirmation/stale/readback
/// refusal (always exit 4).
#[must_use]
pub fn apply_error(error: ApplyError) -> CliError {
    match &error {
        ApplyError::ConfirmationMissing => {
            CliError::policy("confirmation_missing", error.to_string())
        }
        ApplyError::ConfirmationMismatch { .. } => {
            CliError::policy("confirmation_mismatch", error.to_string())
        }
        ApplyError::StalePlan { .. } => CliError::policy("stale_plan", error.to_string()),
        ApplyError::WriteUnknownAfterTimeout { .. } => {
            CliError::policy("write_unknown_after_timeout", error.to_string())
        }
        ApplyError::AckRejected { .. } => CliError::policy("ack_rejected", error.to_string()),
        ApplyError::ReadbackFailed { .. } => CliError::policy("readback_failed", error.to_string()),
        ApplyError::ReadbackMismatch { .. } => {
            CliError::policy("readback_mismatch", error.to_string())
        }
        ApplyError::WritePolicyDenied => CliError::policy("write_policy_denied", error.to_string()),
        ApplyError::DeviceIdentityUnverified | ApplyError::DeviceIdentityChanged => {
            CliError::policy("device_identity_unverified", error.to_string())
        }
        ApplyError::SessionMismatch { .. } => {
            CliError::policy("session_mismatch", error.to_string())
        }
        ApplyError::WriteStateUnknown { .. } => {
            CliError::policy("write_state_unknown", error.to_string())
        }
        ApplyError::SessionFaulted => CliError::policy("session_faulted", error.to_string()),
        ApplyError::SessionNotVerified => {
            CliError::policy("session_not_verified", error.to_string())
        }
        ApplyError::SessionClosed => CliError::policy("session_closed", error.to_string()),
        ApplyError::TransportDisconnected => {
            CliError::policy("transport_disconnected", error.to_string())
        }
        ApplyError::TransportNotReady { .. } => {
            CliError::policy("transport_not_ready", error.to_string())
        }
        ApplyError::WrongPlanKind { .. } => CliError::policy("wrong_plan_kind", error.to_string()),
        ApplyError::UnsupportedMutation(_) => {
            CliError::policy("unsupported_mutation", error.to_string())
        }
        ApplyError::Request(_) | ApplyError::Protocol(_) => {
            CliError::policy("apply_refused", error.to_string())
        }
        ApplyError::PreconditionReadFailed { .. } => {
            CliError::policy("precondition_read_failed", error.to_string())
        }
    }
}

/// Stable label for the session's write recovery state.
#[must_use]
pub fn write_recovery_state_str(state: zac009_core::WriteRecoveryState) -> String {
    match state {
        zac009_core::WriteRecoveryState::Clear => "clear".to_owned(),
        zac009_core::WriteRecoveryState::WriteUnknownAfterTimeout { block, record } => {
            format!("write-unknown-after-timeout(block={block},record={record})")
        }
    }
}
