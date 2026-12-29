//! Simulator-only snapshot capture, dry-run planning, explicit ACK/readback
//! execution, readback verification and separate restore flows.
//!
//! All reads use the permanent read-only session. Planning uses core
//! `WritePlan` builders (zero I/O) against the separate write-enabled simulator
//! session. Execution only happens after explicit plan/confirmation binding,
//! freshness/state-digest validation and backup snapshot capture, then runs
//! through `zac009-core` `Session::apply` / `Session::apply_restore` on the
//! in-memory simulator. No hardware path exists. No blind retry or automatic
//! rollback is performed.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::json;
use zac009_core::fields::peq::NUM_BANDS;
use zac009_core::fields::routing::LANES as ROUTING_LANES;
use zac009_core::{
    ApplyError, BlockSnapshot, ChannelId, PlanError, Session, SessionConfig, SessionError,
    WritePlan, WriteRecoveryState,
};
use zac009_protocol::{BankGroup, DEFAULT_ADDRESS};
use zac009_simulator::{FaultKind, FaultParams, SimulatorTransport, sha256_hex};

use crate::diagnostics::{OperationHistoryDto, delta_u32, frame_counts};
use crate::dto_ops::{
    ApplyPlanRequest, BlockDigestDto, ByteDiffDto, ChangeSetRequest, ExecuteFailureDto,
    ExecutePlanRequest, ExecutePlanResponse, LifecycleInvalidateRequest,
    LifecycleInvalidateResponse, OperationVerificationDto, PlanDigestsDto,
    PlanResponse, PlanRestoreRequest, PlannedWriteDto, ReadbackVerificationDto, RecordExecutionDto,
    SafetyFlagsDto, SnapshotDto, VerifyByteDiffDto, VerifyRecordDiffDto, VerifyStateRequest,
    VerifyStateResponse, VerifyTargetDto,
};
use crate::error::StudioError;
use crate::mapping::{hex, record_kind};
use crate::messages::{
    execute_limitations, execute_warnings, plan_limitations, plan_warnings, verify_limitations,
    verify_warnings,
};
use crate::service::{Inner, ReadyState, SIMULATOR_TIMEOUT_MS, StudioService};
use crate::snapshots::{
    BANK04_BLOCK_SIZE, BANK04_BLOCKS, CAPTURE_READ_CALLS, CapturedSnapshot, capture_snapshot,
    is_safe_id, now_ms, read_bank04_bytes, session_digest_hex, snapshot_digest_hex,
};

const PLAN_ID_MAX_LEN: usize = 128;
const SNAPSHOT_ID_MAX_LEN: usize = 128;
const RECORD_SIZE: usize = 8;
const RECORDS_PER_BLOCK: usize = 37;
const TOTAL_RECORDS: u32 = (BANK04_BLOCKS as u32) * (RECORDS_PER_BLOCK as u32);

/// One planned record write with core-derived evidence and both raw records.
#[derive(Debug, Clone)]
pub struct PlannedWrite {
    /// Bank04 block index.
    pub block: u8,
    /// Record index.
    pub record: u8,
    /// Exact predecessor 8-byte record.
    pub predecessor_record: [u8; RECORD_SIZE],
    /// Exact proposed 8-byte record.
    pub proposed_record: [u8; RECORD_SIZE],
    /// DTO form for plan responses.
    pub dto: PlannedWriteDto,
}

/// In-memory plan state bound to the simulator session and current state.
#[derive(Debug, Clone)]
pub struct StoredPlan {
    /// Public plan id.
    pub plan_id: String,
    /// `apply` or `restore`.
    pub kind: &'static str,
    /// Whether execution is allowed.
    pub approved: bool,
    /// Monotonic expiry instant.
    pub expires_at: Instant,
    /// Wall-clock expiry in Unix epoch milliseconds.
    pub expires_at_ms: u64,
    /// Bound write-session core id.
    pub session_id: u64,
    /// Bound session digest.
    pub session_digest: String,
    /// State digest captured at planning.
    pub state_digest: String,
    /// Apply: target block digest; restore: Bank04 digest before.
    pub predecessor_digest: String,
    /// Apply: target block digest after; restore: snapshot Bank04 digest.
    pub target_digest: String,
    /// Canonical full-state target digest.
    pub target_snapshot_digest: String,
    /// Apply target channel (none for restore).
    pub channel: Option<ChannelId>,
    /// Restore source snapshot id (none for apply).
    pub source_snapshot_id: Option<String>,
    /// Planned record writes.
    pub writes: Vec<PlannedWrite>,
    /// Expected Bank04 bytes after all planned writes.
    pub target_bank04: Vec<u8>,
    /// Metadata warnings shown with restore plans.
    pub metadata_warnings: Vec<String>,
    /// One-time consumption flag.
    pub consumed: bool,
    /// Lifecycle generation at planning time (P5-02). A suspend/hide/
    /// disconnect invalidation bumps the service generation, making every
    /// plan from the previous generation stale.
    pub lifecycle_generation: u64,
}

fn ready_state(inner: &mut Inner) -> Result<&mut ReadyState, StudioError> {
    match inner {
        Inner::Ready(state) => Ok(state),
        Inner::Failed(state) => Err(state.failure.clone()),
    }
}

fn record_rejected_execution(
    state: &mut ReadyState,
    action: &str,
    plan_kind: &str,
    summary: &str,
    code: &str,
    before: (u32, u32),
) {
    let after = frame_counts(&state.device);
    let a1_frames = delta_u32(after.0, before.0);
    let mut entry = OperationHistoryDto::new(action, summary);
    entry.plan_kind = Some(plan_kind.to_owned());
    entry.result = Some("rejected".to_owned());
    entry.error_code = Some(code.to_owned());
    entry.a1_frames = a1_frames;
    entry.a2_frames = delta_u32(after.1, before.1);
    entry.writes_attempted = 0;
    entry.writes_performed = a1_frames > 0;
    entry.ack_received = Some(false);
    entry.readback_performed = Some(false);
    entry.readback_matches = Some(false);
    state.record_history(entry);
}

fn capture_ready_state(state: &mut ReadyState) -> Result<CapturedSnapshot, StudioError> {
    let captured = capture_snapshot(&mut state.session, &state.fixtures, &state.fixture_source)?;
    state.read_calls = state.read_calls.saturating_add(CAPTURE_READ_CALLS);
    Ok(captured)
}

fn capture_and_register(state: &mut ReadyState) -> Result<CapturedSnapshot, StudioError> {
    let captured = capture_ready_state(state)?;
    state
        .snapshots
        .insert(captured.dto.snapshot_id.clone(), captured.clone());
    Ok(captured)
}

fn ensure_write_session_ready(state: &mut ReadyState) -> Result<(), StudioError> {
    let healthy = !state.write_session.is_closed()
        && !state.write_session.is_faulted()
        && state.write_session.is_verified()
        && matches!(
            state.write_session.write_recovery_state(),
            WriteRecoveryState::Clear
        );
    if healthy {
        return Ok(());
    }
    match state.write_session.write_recovery_state() {
        WriteRecoveryState::WriteUnknownAfterTimeout { block, .. } => {
            if state.write_session.recover_by_readback(block).is_ok() {
                return Ok(());
            }
        }
        WriteRecoveryState::Clear => {
            if state.write_session.is_faulted()
                && !state.write_session.is_closed()
                && state.write_session.recover_by_readback(0).is_ok()
            {
                return Ok(());
            }
        }
    }
    // Explicit new plan/restore preparation on the same shared simulator
    // device: reopen a fresh write-enabled in-memory session (version read
    // only, zero A1 frames). No hardware path exists.
    let config = SessionConfig::new(DEFAULT_ADDRESS, Duration::from_millis(SIMULATOR_TIMEOUT_MS))
        .allow_writes();
    match Session::open(SimulatorTransport::new(state.device.clone()), config) {
        Ok(session) => {
            state.write_session = session;
            Ok(())
        }
        Err(error) => Err(StudioError::session_error("session_reopen_failed", &error)),
    }
}

fn record_at(block_bytes: &[u8], record: u8) -> Result<[u8; RECORD_SIZE], StudioError> {
    if usize::from(record) >= RECORDS_PER_BLOCK {
        return Err(StudioError::invalid_change(
            "invalid_record",
            "Record index must be in r00..r36.",
        ));
    }
    let start = usize::from(record) * RECORD_SIZE;
    let end = start + RECORD_SIZE;
    let slice = block_bytes.get(start..end).ok_or_else(|| {
        StudioError::new(
            "plan_read_failed",
            "Simulator block geometry is invalid for the requested record.",
        )
        .with_details(json!({ "reason": "unexpected_block_size" }))
    })?;
    let mut out = [0_u8; RECORD_SIZE];
    out.copy_from_slice(slice);
    Ok(out)
}

fn build_proposed_records(
    current_block: &[u8],
    changes: &ChangeSetRequest,
) -> Result<BTreeMap<u8, [u8; RECORD_SIZE]>, StudioError> {
    let mut proposed: BTreeMap<u8, [u8; RECORD_SIZE]> = BTreeMap::new();
    let mut seen_bands: BTreeSet<u8> = BTreeSet::new();
    if let Some(bands) = &changes.peq_bands {
        for change in bands {
            if usize::from(change.band) >= NUM_BANDS {
                return Err(StudioError::invalid_change(
                    "invalid_band",
                    "PEQ band must be in 0..=30.",
                ));
            }
            if !seen_bands.insert(change.band) {
                return Err(StudioError::invalid_change(
                    "duplicate_band",
                    "Each PEQ band may appear only once in a change set.",
                ));
            }
            if change.freq_hz.is_none()
                && change.gain_raw.is_none()
                && change.bandwidth_raw.is_none()
            {
                return Err(StudioError::invalid_change(
                    "empty_peq_change",
                    "PEQ band change must include freqHz, gainRaw or bandwidthRaw.",
                ));
            }
            let mut record = proposed
                .get(&change.band)
                .copied()
                .unwrap_or(record_at(current_block, change.band)?);
            if let Some(freq) = change.freq_hz {
                record[0..2].copy_from_slice(&freq.to_le_bytes());
            }
            if let Some(gain) = change.gain_raw {
                record[2..4].copy_from_slice(&gain.to_le_bytes());
            }
            if let Some(bandwidth) = change.bandwidth_raw {
                record[4..6].copy_from_slice(&bandwidth.to_le_bytes());
            }
            proposed.insert(change.band, record);
        }
    }
    let mut seen_lanes: BTreeSet<u8> = BTreeSet::new();
    if let Some(lanes) = &changes.routing_lanes {
        for change in lanes {
            if usize::from(change.lane) >= ROUTING_LANES {
                return Err(StudioError::invalid_change(
                    "invalid_lane",
                    "Routing lane must be in 0..=7.",
                ));
            }
            if !seen_lanes.insert(change.lane) {
                return Err(StudioError::invalid_change(
                    "duplicate_lane",
                    "Each routing lane may appear only once in a change set.",
                ));
            }
            let mut record = proposed
                .get(&33_u8)
                .copied()
                .unwrap_or(record_at(current_block, 33)?);
            let lane = usize::from(change.lane);
            if let Some(slot) = record.get_mut(lane) {
                *slot = change.value;
            }
            proposed.insert(33, record);
        }
    }
    if let Some(crossover) = &changes.crossover {
        if crossover.hpf_frequency_hz.is_none() && crossover.lpf_frequency_hz.is_none() {
            return Err(StudioError::invalid_change(
                "empty_crossover_change",
                "Crossover change must include hpfFrequencyHz or lpfFrequencyHz.",
            ));
        }
        let mut record = proposed
            .get(&32_u8)
            .copied()
            .unwrap_or(record_at(current_block, 32)?);
        if let Some(hpf) = crossover.hpf_frequency_hz {
            record[0..2].copy_from_slice(&hpf.to_le_bytes());
        }
        if let Some(lpf) = crossover.lpf_frequency_hz {
            record[4..6].copy_from_slice(&lpf.to_le_bytes());
        }
        proposed.insert(32, record);
    }
    if let Some(time) = &changes.time_alignment {
        let mut record = proposed
            .get(&31_u8)
            .copied()
            .unwrap_or(record_at(current_block, 31)?);
        record[4..6].copy_from_slice(&time.time_raw.to_le_bytes());
        proposed.insert(31, record);
    }
    // Drop no-op records (unchanged bytes) so plans reflect exact effective diffs.
    let mut effective = BTreeMap::new();
    for (record_index, record) in proposed {
        let predecessor = record_at(current_block, record_index)?;
        if record != predecessor {
            effective.insert(record_index, record);
        }
    }
    Ok(effective)
}

fn mutation_reason(error: &zac009_core::MutationError) -> &'static str {
    use zac009_core::MutationError;
    match error {
        MutationError::InvalidRecord { .. } => "invalid_record",
        MutationError::UnsupportedRecord { .. } => "unknown_record_read_only",
        MutationError::UnsupportedByteMutation { .. } => "unknown_byte_mutation",
        MutationError::CrossoverFilterOrTypeMutation { .. } => "crossover_code_read_only",
        MutationError::CrossoverFrequencyOutOfRange { .. } => "crossover_frequency_out_of_range",
        MutationError::NonConservativeRoutingLane { .. } => "unsupported_lane_value",
        MutationError::NumericValueOutOfRange { .. } => "value_out_of_range",
        MutationError::DiscreteValueNotAllowed { .. } => "value_not_allowed",
    }
}

fn plan_error_label(error: &PlanError) -> (&'static str, String) {
    match error {
        PlanError::WritePolicyDenied => (
            "write_policy_denied",
            "Simulator write policy denied this operation.".to_owned(),
        ),
        PlanError::SessionNotVerified => (
            "session_not_verified",
            "Simulator session firmware verify failed.".to_owned(),
        ),
        PlanError::SessionFaulted => (
            "session_faulted",
            "Simulator session is faulted; create a fresh plan/restore after observation."
                .to_owned(),
        ),
        PlanError::SessionClosed => ("session_closed", "Simulator session is closed.".to_owned()),
        PlanError::TransportNotReady { .. } => (
            "transport_not_ready",
            "Simulator transport is not ready for write planning.".to_owned(),
        ),
        PlanError::DeviceIdentityUnverified | PlanError::DeviceIdentityChanged => (
            "device_identity_unverified",
            "Simulator device identity is unverified; writes refused.".to_owned(),
        ),
        PlanError::WriteStateUnknown { .. } => (
            "write_state_unknown",
            "Prior ambiguous write requires explicit readback recovery.".to_owned(),
        ),
        PlanError::SessionMismatch => (
            "session_mismatch",
            "Plan belongs to a different session or device identity.".to_owned(),
        ),
        PlanError::SnapshotMismatch { detail } => (
            "snapshot_mismatch",
            format!("Snapshot metadata mismatch: {detail}."),
        ),
        PlanError::UnsupportedTarget { detail } => (
            "unsupported_target",
            format!("Unsupported target: {detail}."),
        ),
        PlanError::InvalidRecord { record } => (
            "invalid_record",
            format!("Record 0x{record:02X} is outside r00..r36."),
        ),
        PlanError::InvalidPayloadLength { expected, actual } => (
            "invalid_payload_length",
            format!("Block must be {expected} bytes, got {actual}."),
        ),
        PlanError::NoChange => (
            "no_change",
            "Proposed record is identical to predecessor.".to_owned(),
        ),
        PlanError::UnsupportedMutation(error) => (
            mutation_reason(error),
            format!("Policy rejected change: {error}"),
        ),
        PlanError::Snapshot(_) => (
            "snapshot_error",
            "Snapshot metadata or encoding was invalid.".to_owned(),
        ),
    }
}

fn plan_error_to_studio(error: &PlanError, record: Option<u8>) -> StudioError {
    let (reason, message) = plan_error_label(error);
    match error {
        PlanError::UnsupportedMutation(_) => StudioError::policy_rejected(message, record, reason),
        PlanError::SessionMismatch => StudioError::stale_plan("session_mismatch"),
        PlanError::NoChange => StudioError::invalid_change("no_change", message),
        _ => StudioError::new("plan_rejected", message).with_details(json!({ "reason": reason })),
    }
}

fn apply_error_label(error: &ApplyError) -> (&'static str, &'static str, String, bool) {
    // (code, status, message, write_state_unknown)
    match error {
        ApplyError::ConfirmationMissing => (
            "confirmation_missing",
            "failed_before_write",
            "Explicit apply confirmation is required.".to_owned(),
            false,
        ),
        ApplyError::ConfirmationMismatch { .. } => (
            "confirmation_mismatch",
            "failed_before_write",
            "Apply confirmation binding mismatch.".to_owned(),
            false,
        ),
        ApplyError::WritePolicyDenied => (
            "write_policy_denied",
            "failed_before_write",
            "Simulator write policy denied the write.".to_owned(),
            false,
        ),
        ApplyError::SessionNotVerified => (
            "session_not_verified",
            "failed_before_write",
            "Simulator session is not verified.".to_owned(),
            false,
        ),
        ApplyError::SessionClosed => (
            "session_closed",
            "failed_before_write",
            "Simulator session is closed.".to_owned(),
            false,
        ),
        ApplyError::SessionFaulted => (
            "session_faulted",
            "failed_before_write",
            "Simulator session is faulted.".to_owned(),
            false,
        ),
        ApplyError::TransportDisconnected => (
            "transport_disconnected",
            "failed_before_write",
            "Simulator transport is disconnected.".to_owned(),
            false,
        ),
        ApplyError::TransportNotReady { .. } => (
            "transport_not_ready",
            "failed_before_write",
            "Simulator transport is not ready.".to_owned(),
            false,
        ),
        ApplyError::DeviceIdentityUnverified | ApplyError::DeviceIdentityChanged => (
            "device_identity_unverified",
            "failed_before_write",
            "Simulator device identity is unverified; writes refused.".to_owned(),
            false,
        ),
        ApplyError::WriteStateUnknown { .. } => (
            "write_state_unknown",
            "failed_before_write",
            "Previous ambiguous write still requires explicit readback recovery.".to_owned(),
            true,
        ),
        ApplyError::SessionMismatch { .. } => (
            "session_mismatch",
            "failed_before_write",
            "Plan/session binding mismatch.".to_owned(),
            false,
        ),
        ApplyError::WrongPlanKind { .. } => (
            "wrong_plan_kind",
            "failed_before_write",
            "Wrong plan kind for this execution command.".to_owned(),
            false,
        ),
        ApplyError::UnsupportedMutation(error) => (
            mutation_reason(error),
            "failed_before_write",
            format!("Policy rejected change: {error}"),
            false,
        ),
        ApplyError::Request(_) | ApplyError::Protocol(_) => (
            "apply_refused",
            "failed_before_write",
            "Write request construction or encoding failed before any send.".to_owned(),
            false,
        ),
        ApplyError::PreconditionReadFailed { .. } => (
            "precondition_read_failed",
            "failed_before_write",
            "Precondition readback failed before any write was sent.".to_owned(),
            false,
        ),
        ApplyError::StalePlan { .. } => (
            "stale_plan",
            "failed_before_write",
            "Stale plan: live predecessor differs from captured predecessor.".to_owned(),
            false,
        ),
        ApplyError::WriteUnknownAfterTimeout { .. } => (
            "write_unknown_after_timeout",
            "write_unknown",
            "Write outcome is UNKNOWN after timeout/ambiguous send; no retry or rollback was performed.".to_owned(),
            true,
        ),
        ApplyError::AckRejected { .. } => (
            "ack_rejected",
            "ack_rejected",
            "Device ACK was rejected/malformed after write send; write state is UNKNOWN.".to_owned(),
            true,
        ),
        ApplyError::ReadbackFailed { .. } => (
            "readback_failed",
            "readback_failed",
            "Write ACK received but full-block readback failed; state is UNKNOWN.".to_owned(),
            true,
        ),
        ApplyError::ReadbackMismatch { .. } => (
            "readback_mismatch",
            "readback_mismatch",
            "Write ACK received but full-block readback differed from expected bytes; state is UNKNOWN.".to_owned(),
            true,
        ),
    }
}

fn apply_error_flags(error: &ApplyError) -> (bool, bool, Option<&'static str>) {
    match error {
        ApplyError::WriteUnknownAfterTimeout { stage, flags, .. } => (
            flags.ack_received,
            flags.readback_matches,
            Some(stage.as_str()),
        ),
        ApplyError::AckRejected { flags, .. } => (
            flags.ack_received,
            flags.readback_matches,
            Some("ack-receive"),
        ),
        ApplyError::ReadbackFailed { flags, .. } => {
            (flags.ack_received, flags.readback_matches, Some("readback"))
        }
        ApplyError::ReadbackMismatch { flags, .. } => {
            (flags.ack_received, flags.readback_matches, Some("readback"))
        }
        ApplyError::PreconditionReadFailed { .. } | ApplyError::StalePlan { .. } => {
            (false, false, Some("precondition"))
        }
        _ => (false, false, None),
    }
}

fn session_error_label(error: &SessionError) -> (&'static str, String) {
    (crate::error::session_error_reason(error), error.to_string())
}

fn block_slice(bank04: &[u8], block: u8) -> Option<&[u8]> {
    let start = usize::from(block).checked_mul(BANK04_BLOCK_SIZE)?;
    let end = start.checked_add(BANK04_BLOCK_SIZE)?;
    bank04.get(start..end)
}

fn planned_write_from_core(plan: &WritePlan) -> Result<PlannedWrite, StudioError> {
    let predecessor_record = *plan.predecessor_record();
    let proposed_record = *plan.proposed_record();
    let mut byte_diffs = Vec::with_capacity(plan.byte_diff().len());
    for diff in plan.byte_diff() {
        byte_diffs.push(ByteDiffDto {
            record_offset: u8::try_from(diff.record_offset).unwrap_or(u8::MAX),
            block_offset: diff.block_offset,
            predecessor: diff.predecessor,
            proposed: diff.proposed,
        });
    }
    let dto = PlannedWriteDto {
        block: plan.block(),
        record: plan.record(),
        kind: record_kind(usize::from(plan.record())).to_owned(),
        predecessor_hex: hex(&predecessor_record),
        proposed_hex: hex(&proposed_record),
        byte_diffs,
        evidence_class: plan.evidence_class().as_str().to_owned(),
        evidence_scope: plan.evidence_scope().to_owned(),
        risk: plan.risk().as_str().to_owned(),
    };
    Ok(PlannedWrite {
        block: plan.block(),
        record: plan.record(),
        predecessor_record,
        proposed_record,
        dto,
    })
}

fn build_plan_response(
    plan: &StoredPlan,
    channel: Option<ChannelId>,
    source_snapshot_id: Option<String>,
    a2_frames: u32,
    a1_frames: u32,
    extra_warnings: Vec<String>,
) -> PlanResponse {
    let mut warnings = plan_warnings();
    if !plan.approved {
        warnings.push(
            "Plan is not approved for execution; no changes are pending or metadata is mismatched."
                .to_owned(),
        );
    }
    warnings.extend(extra_warnings);
    PlanResponse {
        ok: true,
        simulated: true,
        transport: "simulator".to_owned(),
        plan_id: plan.plan_id.clone(),
        plan_kind: plan.kind.to_owned(),
        approved_to_apply: plan.approved,
        confirmation_required: true,
        confirmation_value: plan.plan_id.clone(),
        expires_at: plan.expires_at_ms,
        channel: channel.map(|value| value.label().to_owned()),
        channel_number: channel.map(ChannelId::number),
        block_index: channel.map(ChannelId::block_index),
        source_snapshot_id,
        digests: PlanDigestsDto {
            session_digest: plan.session_digest.clone(),
            state_digest: plan.state_digest.clone(),
            predecessor_digest: plan.predecessor_digest.clone(),
            target_digest: plan.target_digest.clone(),
            target_snapshot_digest: plan.target_snapshot_digest.clone(),
        },
        writes: plan.writes.iter().map(|write| write.dto.clone()).collect(),
        write_count: u32::try_from(plan.writes.len()).unwrap_or(u32::MAX),
        writes_attempted: 0,
        writes_performed: a1_frames > 0,
        a1_frames,
        a2_frames,
        performs_writes: false,
        metadata_warnings: plan.metadata_warnings.clone(),
        warnings,
        limitations: plan_limitations(),
        verification: SafetyFlagsDto::none(),
    }
}

impl StudioService {
    /// Capture current simulator state via the read-only session.
    ///
    /// # Errors
    ///
    /// Returns the stored service failure or a structured capture error.
    pub fn snapshot_capture(&self) -> Result<SnapshotDto, StudioError> {
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let (a1_before, a2_before) = frame_counts(&state.device);
        let captured = match capture_and_register(state) {
            Ok(captured) => captured,
            Err(error) => {
                let (a1_after, a2_after) = frame_counts(&state.device);
                let mut entry = OperationHistoryDto::new("snapshot_capture", "capture failed");
                entry.result = Some("error".to_owned());
                entry.error_code = Some(error.code.clone());
                entry.a1_frames = delta_u32(a1_after, a1_before);
                entry.a2_frames = delta_u32(a2_after, a2_before);
                state.record_history(entry);
                return Err(error);
            }
        };
        let (a1_after, a2_after) = frame_counts(&state.device);
        let mut entry = OperationHistoryDto::new("snapshot_capture", "captured simulator snapshot");
        entry.result = Some("ok".to_owned());
        entry.a1_frames = delta_u32(a1_after, a1_before);
        entry.a2_frames = delta_u32(a2_after, a2_before);
        entry.readback_performed = Some(true);
        entry.readback_matches = Some(true);
        state.record_history(entry);
        Ok(captured.dto)
    }

    /// Inject a simulator fault (offline test/dev helper; NOT a Tauri command).
    ///
    /// # Errors
    ///
    /// Returns the stored service failure when the simulator is not ready.
    pub fn simulator_inject_fault(
        &self,
        kind: FaultKind,
        params: FaultParams,
    ) -> Result<(), StudioError> {
        let inner = self.lock_inner();
        match &*inner {
            Inner::Ready(state) => {
                let mut device = state.device.clone();
                device.inject_fault(kind, params);
                Ok(())
            }
            Inner::Failed(state) => Err(state.failure.clone()),
        }
    }

    /// Read cumulative simulator request frame counts `(a1, a2)` (offline test
    /// helper; NOT a Tauri command).
    ///
    /// # Errors
    ///
    /// Returns the stored service failure when the simulator is not ready.
    pub fn simulator_frame_counts(&self) -> Result<(u32, u32), StudioError> {
        let inner = self.lock_inner();
        match &*inner {
            Inner::Ready(state) => Ok(frame_counts(&state.device)),
            Inner::Failed(state) => Err(state.failure.clone()),
        }
    }

    /// Build a dry-run apply plan for one explicitly requested channel.
    ///
    /// Sends zero A1 frames and performs zero simulator mutations.
    ///
    /// # Errors
    ///
    /// Returns structured validation/policy/session errors.
    pub fn plan_apply(&self, request: ApplyPlanRequest) -> Result<PlanResponse, StudioError> {
        let channel = ChannelId::parse(&request.channel)
            .map_err(|_error| StudioError::invalid_channel(&request.channel))?;
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let (a1_before, a2_before) = frame_counts(&state.device);
        ensure_write_session_ready(state)?;
        let current = capture_ready_state(state)?;
        let block_index = channel.block_index();
        let current_block = block_slice(&current.bank04, block_index)
            .ok_or_else(|| {
                StudioError::new(
                    "plan_read_failed",
                    "Current Bank04 snapshot geometry is invalid.",
                )
                .with_details(json!({ "reason": "unexpected_block_size" }))
            })?
            .to_vec();
        let proposed_records = build_proposed_records(&current_block, &request.changes)?;
        let block_read = zac009_core::BlockRead {
            group: BankGroup::Bank4,
            block: block_index,
            bytes: current_block.clone(),
        };
        let mut core_plans: Vec<WritePlan> = Vec::new();
        for (record, proposed) in &proposed_records {
            let plan = state
                .write_session
                .plan_record_write(&block_read, *record, *proposed)
                .map_err(|error| plan_error_to_studio(&error, Some(*record)))?;
            core_plans.push(plan);
        }
        let mut writes = Vec::with_capacity(core_plans.len());
        let mut target_bank04 = current.bank04.clone();
        for core_plan in &core_plans {
            let write = planned_write_from_core(core_plan)?;
            let plan_start = usize::from(block_index)
                .checked_mul(BANK04_BLOCK_SIZE)
                .and_then(|start| start.checked_add(usize::from(write.record) * RECORD_SIZE))
                .ok_or_else(|| {
                    StudioError::new("plan_read_failed", "Target record offset is out of range.")
                        .with_details(json!({ "reason": "invalid_offset" }))
                })?;
            let Some(slot) = target_bank04.get_mut(plan_start..plan_start + RECORD_SIZE) else {
                return Err(StudioError::new(
                    "plan_read_failed",
                    "Target record offset is out of range.",
                )
                .with_details(json!({ "reason": "invalid_offset" })));
            };
            slot.copy_from_slice(&write.proposed_record);
            writes.push(write);
        }
        let target_block_bytes =
            block_slice(&target_bank04, block_index).map_or_else(Vec::new, |bytes| bytes.to_vec());
        let identity = state.write_session.identity();
        let session_digest = session_digest_hex(&identity);
        let state_digest = current.state_digest();
        let predecessor_digest = sha256_hex(&current_block);
        let target_digest = sha256_hex(&target_block_bytes);
        let target_snapshot_digest = snapshot_digest_hex(
            &current.dto.identity,
            &current.dto.fixture_source,
            &current.dto.fixtures,
            &current.bank03,
            &target_bank04,
            &current.globals,
        );
        let now = Instant::now();
        let ttl = self.plan_ttl();
        let expires_at = now + ttl;
        let ttl_ms = u64::try_from(ttl.as_millis()).unwrap_or(u64::MAX);
        let plan_id = format!("apply_{:x}_{:x}", now_ms(), self.allocate_id());
        let approved = !writes.is_empty();
        let plan = StoredPlan {
            plan_id: plan_id.clone(),
            kind: "apply",
            approved,
            expires_at,
            expires_at_ms: now_ms().saturating_add(ttl_ms),
            session_id: state.write_session.session_id().raw(),
            session_digest,
            state_digest,
            predecessor_digest,
            target_digest,
            target_snapshot_digest,
            channel: Some(channel),
            source_snapshot_id: None,
            writes,
            target_bank04,
            metadata_warnings: Vec::new(),
            consumed: false,
            lifecycle_generation: state.lifecycle_generation,
        };
        state.plans.insert(plan_id, plan.clone());
        let (a1_after, a2_after) = frame_counts(&state.device);
        let a1_frames = delta_u32(a1_after, a1_before);
        let a2_frames = delta_u32(a2_after, a2_before);
        let mut entry = OperationHistoryDto::new(
            "plan_apply",
            format!(
                "dry-run apply plan for {} with {} write(s), approved={}",
                channel.label(),
                plan.writes.len(),
                plan.approved
            ),
        );
        entry.channel = Some(channel.label().to_owned());
        entry.plan_kind = Some("apply".to_owned());
        entry.result = Some(
            if plan.approved {
                "planned"
            } else {
                "unapproved"
            }
            .to_owned(),
        );
        entry.a1_frames = a1_frames;
        entry.a2_frames = a2_frames;
        entry.writes_attempted = 0;
        entry.writes_performed = false;
        entry.ack_received = Some(false);
        entry.readback_performed = Some(false);
        entry.readback_matches = Some(false);
        state.record_history(entry);
        Ok(build_plan_response(
            &plan,
            Some(channel),
            None,
            a2_frames,
            a1_frames,
            Vec::new(),
        ))
    }

    /// Build a dry-run restore plan toward an in-memory snapshot.
    ///
    /// Sends zero A1 frames and performs zero simulator mutations.
    ///
    /// # Errors
    ///
    /// Returns structured validation/policy/session errors.
    pub fn plan_restore(&self, request: PlanRestoreRequest) -> Result<PlanResponse, StudioError> {
        if !is_safe_id(&request.snapshot_id, SNAPSHOT_ID_MAX_LEN) {
            return Err(StudioError::invalid_snapshot_id());
        }
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let Some(snapshot) = state.snapshots.get(&request.snapshot_id).cloned() else {
            return Err(StudioError::snapshot_not_found());
        };
        let (a1_before, a2_before) = frame_counts(&state.device);
        ensure_write_session_ready(state)?;
        let current = capture_ready_state(state)?;
        if current.bank03 != snapshot.bank03 {
            return Err(StudioError::new(
                "restore_not_supported",
                "Snapshot Bank03 diagnostic bytes differ and cannot be restored through Bank04 record writes.",
            )
            .with_details(json!({ "reason": "bank03_not_writable" })));
        }
        if current.globals != snapshot.globals {
            return Err(StudioError::new(
                "restore_not_supported",
                "Snapshot globals bytes differ and cannot be restored through Bank04 record writes.",
            )
            .with_details(json!({ "reason": "globals_not_writable" })));
        }
        let mut metadata_warnings = vec![
            "Device/preset mode is unknown (mode: null) on both the snapshot and current simulator; mode mismatch cannot be evaluated."
                .to_owned(),
        ];
        let snap_id = &snapshot.dto.identity;
        let cur_id = &current.dto.identity;
        let mut metadata_mismatch = false;
        if snap_id.identity != cur_id.identity {
            metadata_warnings.push(
                "Snapshot device identity differs from the current simulator identity.".to_owned(),
            );
            metadata_mismatch = true;
        }
        if snap_id.firmware != cur_id.firmware {
            metadata_warnings
                .push("Snapshot firmware differs from the current simulator firmware.".to_owned());
            metadata_mismatch = true;
        }
        if snap_id.serial != cur_id.serial {
            metadata_warnings.push(
                "Snapshot serial marker differs from the current simulator serial.".to_owned(),
            );
            metadata_mismatch = true;
        }
        if snap_id.vendor_id != cur_id.vendor_id || snap_id.product_id != cur_id.product_id {
            metadata_warnings.push(
                "Snapshot USB vendor/product IDs differ from the current simulator.".to_owned(),
            );
            metadata_mismatch = true;
        }
        if metadata_mismatch {
            metadata_warnings.push(
                "Restore plan is not approved for execution because snapshot identity/firmware metadata differs from the current simulator session."
                    .to_owned(),
            );
        }

        let address = state.write_session.address();
        let device_identity = state.write_session.device_identity().clone();
        let firmware = state
            .write_session
            .firmware_version()
            .unwrap_or("")
            .to_owned();
        let mut core_plans: Vec<WritePlan> = Vec::new();
        for block in 0_u8..u8::try_from(BANK04_BLOCKS).unwrap_or(u8::MAX) {
            let Some(live_block_bytes) = block_slice(&current.bank04, block) else {
                return Err(StudioError::new(
                    "plan_read_failed",
                    "Current Bank04 snapshot geometry is invalid.",
                )
                .with_details(json!({ "reason": "unexpected_block_size" })));
            };
            let Some(target_block_bytes) = block_slice(&snapshot.bank04, block) else {
                return Err(StudioError::new(
                    "plan_read_failed",
                    "Snapshot Bank04 geometry is invalid.",
                )
                .with_details(json!({ "reason": "unexpected_block_size" })));
            };
            let live_block = zac009_core::BlockRead {
                group: BankGroup::Bank4,
                block,
                bytes: live_block_bytes.to_vec(),
            };
            let core_snapshot = BlockSnapshot::new(
                address,
                device_identity.clone(),
                firmware.clone(),
                BankGroup::Bank4,
                block,
                target_block_bytes.to_vec(),
                None,
            )
            .map_err(|_error| {
                StudioError::new(
                    "snapshot_mismatch",
                    "Snapshot block metadata was rejected while preparing restore.",
                )
                .with_details(json!({ "reason": "snapshot_encoding_invalid" }))
            })?;
            for record in 0_u8..u8::try_from(RECORDS_PER_BLOCK).unwrap_or(u8::MAX) {
                let live_record = record_at(live_block_bytes, record)?;
                let target_record = record_at(target_block_bytes, record)?;
                if live_record == target_record {
                    continue;
                }
                let plan = state
                    .write_session
                    .plan_restore_record(&core_snapshot, &live_block, record)
                    .map_err(|error| plan_error_to_studio(&error, Some(record)))?;
                core_plans.push(plan);
            }
        }
        let mut writes = Vec::with_capacity(core_plans.len());
        for core_plan in &core_plans {
            writes.push(planned_write_from_core(core_plan)?);
        }
        let identity = state.write_session.identity();
        let session_digest = session_digest_hex(&identity);
        let state_digest = current.state_digest();
        let predecessor_digest = sha256_hex(&current.bank04);
        let target_digest = sha256_hex(&snapshot.bank04);
        let target_snapshot_digest = snapshot_digest_hex(
            &current.dto.identity,
            &current.dto.fixture_source,
            &current.dto.fixtures,
            &current.bank03,
            &snapshot.bank04,
            &current.globals,
        );
        let now = Instant::now();
        let ttl = self.plan_ttl();
        let expires_at = now + ttl;
        let ttl_ms = u64::try_from(ttl.as_millis()).unwrap_or(u64::MAX);
        let plan_id = format!("restore_{:x}_{:x}", now_ms(), self.allocate_id());
        let approved = !writes.is_empty() && !metadata_mismatch;
        let mut extra_warnings = Vec::new();
        if writes.is_empty() {
            extra_warnings.push(
                "Current simulator state already matches the snapshot; nothing to restore."
                    .to_owned(),
            );
        }
        if let Some(preset_id) = &snapshot.source_preset_id {
            extra_warnings.push(format!(
                "Restore target snapshot was loaded from local preset {preset_id}; it is a local preset file, not a live device capture."
            ));
        }
        let plan = StoredPlan {
            plan_id: plan_id.clone(),
            kind: "restore",
            approved,
            expires_at,
            expires_at_ms: now_ms().saturating_add(ttl_ms),
            session_id: state.write_session.session_id().raw(),
            session_digest,
            state_digest,
            predecessor_digest,
            target_digest,
            target_snapshot_digest,
            channel: None,
            source_snapshot_id: Some(request.snapshot_id.clone()),
            writes,
            target_bank04: snapshot.bank04.clone(),
            metadata_warnings: metadata_warnings.clone(),
            consumed: false,
            lifecycle_generation: state.lifecycle_generation,
        };
        let source_was_preset = snapshot.source_preset_id.is_some();
        state.plans.insert(plan_id, plan.clone());
        let (a1_after, a2_after) = frame_counts(&state.device);
        let a1_frames = delta_u32(a1_after, a1_before);
        let a2_frames = delta_u32(a2_after, a2_before);
        let mut entry = OperationHistoryDto::new(
            "plan_restore",
            format!(
                "dry-run restore plan with {} write(s), approved={}, fromPreset={}",
                plan.writes.len(),
                plan.approved,
                source_was_preset
            ),
        );
        entry.plan_kind = Some("restore".to_owned());
        entry.result = Some(
            if plan.approved {
                "planned"
            } else {
                "unapproved"
            }
            .to_owned(),
        );
        entry.a1_frames = a1_frames;
        entry.a2_frames = a2_frames;
        entry.writes_attempted = 0;
        entry.writes_performed = false;
        entry.ack_received = Some(false);
        entry.readback_performed = Some(false);
        entry.readback_matches = Some(false);
        state.record_history(entry);
        Ok(build_plan_response(
            &plan,
            None,
            Some(request.snapshot_id),
            a2_frames,
            a1_frames,
            extra_warnings,
        ))
    }

    /// Explicitly execute a confirmed apply plan (never auto-restores).
    ///
    /// # Errors
    ///
    /// Returns structured zero-write errors for missing/mismatched
    /// confirmation, wrong plan kind, consumed/not-approved or stale plans.
    /// Simulator write faults return `Ok(ExecutePlanResponse)` with truthful
    /// partial/unknown accounting and failure details.
    pub fn execute_plan(
        &self,
        request: ExecutePlanRequest,
    ) -> Result<ExecutePlanResponse, StudioError> {
        self.execute_plan_common(request, "apply")
    }

    /// Explicitly execute a confirmed restore plan (separate command/flow).
    ///
    /// # Errors
    ///
    /// Returns structured zero-write errors for missing/mismatched
    /// confirmation, wrong plan kind, consumed/not-approved or stale plans.
    pub fn execute_restore(
        &self,
        request: ExecutePlanRequest,
    ) -> Result<ExecutePlanResponse, StudioError> {
        self.execute_plan_common(request, "restore")
    }

    /// Invalidate every pending plan after a lifecycle event (P5-02):
    /// app hidden/suspended, page hidden, or simulator disconnect. Bumps the
    /// lifecycle generation so any plan created before the event returns
    /// `stale_plan` (`lifecycle_invalidated`) with zero writes, and records a
    /// sanitized history entry. Performs no simulator reads or writes; never
    /// replays a queued execute.
    ///
    /// # Errors
    ///
    /// Returns the stored structured service failure when not ready.
    pub fn lifecycle_invalidate(
        &self,
        request: LifecycleInvalidateRequest,
    ) -> Result<LifecycleInvalidateResponse, StudioError> {
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let (a1_before, a2_before) = frame_counts(&state.device);
        state.lifecycle_generation = state.lifecycle_generation.saturating_add(1);
        let generation = state.lifecycle_generation;
        let invalidated = state
            .plans
            .values()
            .filter(|plan| !plan.consumed && plan.lifecycle_generation < generation)
            .count() as u64;
        let mut entry = OperationHistoryDto::new(
            "lifecycle_invalidate",
            format!(
                "lifecycle invalidation ({}) generation={}, invalidatedPending={}",
                request.reason, generation, invalidated
            ),
        );
        entry.result = Some("invalidated".to_owned());
        entry.a1_frames = delta_u32(frame_counts(&state.device).0, a1_before);
        entry.a2_frames = delta_u32(frame_counts(&state.device).1, a2_before);
        entry.writes_attempted = 0;
        entry.writes_performed = false;
        state.record_history(entry);
        Ok(LifecycleInvalidateResponse {
            ok: true,
            simulated: true,
            transport: "simulator".to_owned(),
            reason: request.reason,
            lifecycle_generation: generation,
            invalidated_pending: invalidated,
            writes_performed: false,
            a1_frames: delta_u32(frame_counts(&state.device).0, a1_before),
            a2_frames: delta_u32(frame_counts(&state.device).1, a2_before),
            verification: SafetyFlagsDto::none(),
        })
    }

    fn execute_plan_common(
        &self,
        request: ExecutePlanRequest,
        expected_kind: &'static str,
    ) -> Result<ExecutePlanResponse, StudioError> {
        if !is_safe_id(&request.plan_id, PLAN_ID_MAX_LEN) {
            return Err(StudioError::invalid_plan_id());
        }
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let action = if expected_kind == "restore" {
            "execute_restore"
        } else {
            "execute_plan"
        };
        let (a1_before, a2_before) = frame_counts(&state.device);
        let before = (a1_before, a2_before);
        let Some(plan) = state.plans.get(&request.plan_id).cloned() else {
            record_rejected_execution(
                state,
                action,
                expected_kind,
                "execution rejected: plan_not_found",
                "plan_not_found",
                before,
            );
            return Err(StudioError::plan_not_found());
        };
        let confirmation = request
            .confirm_plan_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let Some(confirmation) = confirmation else {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: confirmation_required",
                "confirmation_required",
                before,
            );
            return Err(StudioError::confirmation_required());
        };
        if confirmation != plan.plan_id {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: confirmation_mismatch",
                "confirmation_mismatch",
                before,
            );
            return Err(StudioError::confirmation_mismatch());
        }
        if plan.kind != expected_kind {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: wrong_plan_kind",
                "wrong_plan_kind",
                before,
            );
            return Err(StudioError::wrong_plan_kind(expected_kind, plan.kind));
        }
        if !plan.approved {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: plan_not_approved",
                "plan_not_approved",
                before,
            );
            return Err(StudioError::plan_not_approved());
        }
        if plan.consumed {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: plan_already_used",
                "plan_already_used",
                before,
            );
            return Err(StudioError::plan_already_used());
        }
        if Instant::now() >= plan.expires_at {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: expired",
                "stale_plan",
                before,
            );
            return Err(StudioError::stale_plan("expired"));
        }
        if plan.lifecycle_generation != state.lifecycle_generation {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: lifecycle_invalidated",
                "stale_plan",
                before,
            );
            return Err(StudioError::stale_plan("lifecycle_invalidated"));
        }
        let current_identity = state.write_session.identity();
        let session_digest = session_digest_hex(&current_identity);
        let write_healthy = !state.write_session.is_closed()
            && !state.write_session.is_faulted()
            && state.write_session.is_verified()
            && matches!(
                state.write_session.write_recovery_state(),
                WriteRecoveryState::Clear
            );
        if !write_healthy
            || state.write_session.session_id().raw() != plan.session_id
            || session_digest != plan.session_digest
        {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: session_mismatch",
                "stale_plan",
                before,
            );
            return Err(StudioError::stale_plan("session_mismatch"));
        }
        // Validate current state digest before any backup/write.
        let current_before = capture_ready_state(state)?;
        if current_before.state_digest() != plan.state_digest {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: state_changed",
                "stale_plan",
                before,
            );
            return Err(StudioError::stale_plan("state_changed"));
        }
        for write in &plan.writes {
            let Some(block_bytes) = block_slice(&current_before.bank04, write.block) else {
                record_rejected_execution(
                    state,
                    action,
                    plan.kind,
                    "execution rejected: state_changed",
                    "stale_plan",
                    before,
                );
                return Err(StudioError::stale_plan("state_changed"));
            };
            let actual = match record_at(block_bytes, write.record) {
                Ok(actual) => actual,
                Err(_) => {
                    record_rejected_execution(
                        state,
                        action,
                        plan.kind,
                        "execution rejected: state_changed",
                        "stale_plan",
                        before,
                    );
                    return Err(StudioError::stale_plan("state_changed"));
                }
            };
            if actual != write.predecessor_record {
                record_rejected_execution(
                    state,
                    action,
                    plan.kind,
                    "execution rejected: predecessor_changed",
                    "stale_plan",
                    before,
                );
                return Err(StudioError::stale_plan("predecessor_changed"));
            }
        }
        // Prepare and register a backup snapshot before any write attempt.
        let backup = capture_and_register(state)?;
        if backup.state_digest() != plan.state_digest {
            record_rejected_execution(
                state,
                action,
                plan.kind,
                "execution rejected: state_changed",
                "stale_plan",
                before,
            );
            return Err(StudioError::stale_plan("state_changed"));
        }
        if let Some(entry) = state.plans.get_mut(&plan.plan_id) {
            entry.consumed = true;
        }

        let mut records: Vec<RecordExecutionDto> = Vec::with_capacity(plan.writes.len());
        let mut failure: Option<ExecuteFailureDto> = None;
        let mut writes_attempted: u32 = 0;
        let mut success_count: u32 = 0;
        for (index, write) in plan.writes.iter().enumerate() {
            if failure.is_some() {
                records.push(RecordExecutionDto {
                    block: write.block,
                    record: write.record,
                    kind: record_kind(usize::from(write.record)).to_owned(),
                    status: "not_started".to_owned(),
                    ack_received: false,
                    readback_performed: false,
                    readback_matches: false,
                    error_code: None,
                    message: None,
                });
                continue;
            }
            let live_block = match state
                .write_session
                .read_block(BankGroup::Bank4, write.block)
            {
                Ok(block) => block,
                Err(error) => {
                    let (code, message) = session_error_label(&error);
                    failure = Some(ExecuteFailureDto {
                        code: code.to_owned(),
                        message: message.clone(),
                        block: write.block,
                        record: write.record,
                        stage: Some("precondition".to_owned()),
                        write_state_unknown: false,
                        ack_received: false,
                        readback_matches: false,
                    });
                    records.push(RecordExecutionDto {
                        block: write.block,
                        record: write.record,
                        kind: record_kind(usize::from(write.record)).to_owned(),
                        status: "failed_before_write".to_owned(),
                        ack_received: false,
                        readback_performed: false,
                        readback_matches: false,
                        error_code: Some(code.to_owned()),
                        message: Some(message),
                    });
                    continue;
                }
            };
            let core_plan_result = if plan.kind == "restore" {
                let Some(target_block) = block_slice(&plan.target_bank04, write.block) else {
                    failure = Some(ExecuteFailureDto {
                        code: "snapshot_mismatch".to_owned(),
                        message: "Stored restore target geometry is invalid.".to_owned(),
                        block: write.block,
                        record: write.record,
                        stage: Some("planning".to_owned()),
                        write_state_unknown: false,
                        ack_received: false,
                        readback_matches: false,
                    });
                    records.push(RecordExecutionDto {
                        block: write.block,
                        record: write.record,
                        kind: record_kind(usize::from(write.record)).to_owned(),
                        status: "failed_before_write".to_owned(),
                        ack_received: false,
                        readback_performed: false,
                        readback_matches: false,
                        error_code: Some("snapshot_mismatch".to_owned()),
                        message: Some("Stored restore target geometry is invalid.".to_owned()),
                    });
                    continue;
                };
                let address = state.write_session.address();
                let device_identity = state.write_session.device_identity().clone();
                let firmware = state
                    .write_session
                    .firmware_version()
                    .unwrap_or("")
                    .to_owned();
                match BlockSnapshot::new(
                    address,
                    device_identity,
                    firmware,
                    BankGroup::Bank4,
                    write.block,
                    target_block.to_vec(),
                    None,
                ) {
                    Ok(core_snapshot) => state.write_session.plan_restore_record(
                        &core_snapshot,
                        &live_block,
                        write.record,
                    ),
                    Err(_) => {
                        let core_error = PlanError::SnapshotMismatch {
                            detail: "target block snapshot encoding invalid",
                        };
                        Err(core_error)
                    }
                }
            } else {
                state.write_session.plan_record_write(
                    &live_block,
                    write.record,
                    write.proposed_record,
                )
            };
            let core_plan = match core_plan_result {
                Ok(plan) => plan,
                Err(error) => {
                    let (reason, message) = plan_error_label(&error);
                    failure = Some(ExecuteFailureDto {
                        code: reason.to_owned(),
                        message: message.clone(),
                        block: write.block,
                        record: write.record,
                        stage: Some("planning".to_owned()),
                        write_state_unknown: false,
                        ack_received: false,
                        readback_matches: false,
                    });
                    records.push(RecordExecutionDto {
                        block: write.block,
                        record: write.record,
                        kind: record_kind(usize::from(write.record)).to_owned(),
                        status: "failed_before_write".to_owned(),
                        ack_received: false,
                        readback_performed: false,
                        readback_matches: false,
                        error_code: Some(reason.to_owned()),
                        message: Some(message),
                    });
                    continue;
                }
            };
            let confirmation = match state.write_session.confirm_plan(&core_plan) {
                Ok(confirmation) => confirmation,
                Err(error) => {
                    let (reason, message) = plan_error_label(&error);
                    failure = Some(ExecuteFailureDto {
                        code: reason.to_owned(),
                        message: message.clone(),
                        block: write.block,
                        record: write.record,
                        stage: Some("confirm".to_owned()),
                        write_state_unknown: false,
                        ack_received: false,
                        readback_matches: false,
                    });
                    records.push(RecordExecutionDto {
                        block: write.block,
                        record: write.record,
                        kind: record_kind(usize::from(write.record)).to_owned(),
                        status: "failed_before_write".to_owned(),
                        ack_received: false,
                        readback_performed: false,
                        readback_matches: false,
                        error_code: Some(reason.to_owned()),
                        message: Some(message),
                    });
                    continue;
                }
            };
            writes_attempted = writes_attempted.saturating_add(1);
            let apply_result = if plan.kind == "restore" {
                state
                    .write_session
                    .apply_restore(core_plan, Some(confirmation))
            } else {
                state.write_session.apply(core_plan, Some(confirmation))
            };
            match apply_result {
                Ok(outcome) => {
                    let _ = index;
                    success_count = success_count.saturating_add(1);
                    records.push(RecordExecutionDto {
                        block: write.block,
                        record: write.record,
                        kind: record_kind(usize::from(write.record)).to_owned(),
                        status: "readback_matched".to_owned(),
                        ack_received: outcome.flags.ack_received,
                        readback_performed: true,
                        readback_matches: outcome.flags.readback_matches,
                        error_code: None,
                        message: None,
                    });
                }
                Err(error) => {
                    let (code, status, message, write_state_unknown) = apply_error_label(&error);
                    let (ack_received, readback_matches, stage) = apply_error_flags(&error);
                    let readback_performed = matches!(
                        error,
                        ApplyError::ReadbackFailed { .. } | ApplyError::ReadbackMismatch { .. }
                    );
                    failure = Some(ExecuteFailureDto {
                        code: code.to_owned(),
                        message: message.clone(),
                        block: write.block,
                        record: write.record,
                        stage: stage.map(str::to_owned),
                        write_state_unknown,
                        ack_received,
                        readback_matches,
                    });
                    records.push(RecordExecutionDto {
                        block: write.block,
                        record: write.record,
                        kind: record_kind(usize::from(write.record)).to_owned(),
                        status: status.to_owned(),
                        ack_received,
                        readback_performed,
                        readback_matches,
                        error_code: Some(code.to_owned()),
                        message: Some(message),
                    });
                }
            }
        }

        // Fresh post-execution observation and readback verification.
        let final_observation = capture_ready_state(state);
        let expected_sha = sha256_hex(&plan.target_bank04);
        let (readback_verification, state_mutated, state_mutated_observed, mut final_failure) =
            match final_observation {
                Ok(observed) => {
                    let actual_sha = sha256_hex(&observed.bank04);
                    let matches = observed.bank04 == plan.target_bank04;
                    let blocks = build_block_digests(&plan.target_bank04, &observed.bank04);
                    let mismatches = diff_bank04(&plan.target_bank04, &observed.bank04);
                    let mutated = observed.bank04 != backup.bank04;
                    let failure_override = if !matches && failure.is_none() {
                        Some(ExecuteFailureDto {
                            code: "final_readback_mismatch".to_owned(),
                            message: "Final simulator readback did not match the plan target."
                                .to_owned(),
                            block: 0,
                            record: 0,
                            stage: Some("readback".to_owned()),
                            write_state_unknown: false,
                            ack_received: success_count > 0,
                            readback_matches: false,
                        })
                    } else {
                        None
                    };
                    (
                        ReadbackVerificationDto {
                            performed: true,
                            matches,
                            expected_bank04_sha256: expected_sha.clone(),
                            actual_bank04_sha256: actual_sha,
                            blocks,
                            mismatches,
                        },
                        mutated,
                        true,
                        failure_override,
                    )
                }
                Err(_) => {
                    let failure_override = if failure.is_none() {
                        Some(ExecuteFailureDto {
                            code: "readback_observation_failed".to_owned(),
                            message:
                                "Fresh post-execution simulator readback could not be performed."
                                    .to_owned(),
                            block: 0,
                            record: 0,
                            stage: Some("readback".to_owned()),
                            write_state_unknown: false,
                            ack_received: success_count > 0,
                            readback_matches: false,
                        })
                    } else {
                        None
                    };
                    (
                        ReadbackVerificationDto {
                            performed: false,
                            matches: false,
                            expected_bank04_sha256: expected_sha.clone(),
                            actual_bank04_sha256: String::new(),
                            blocks: Vec::new(),
                            mismatches: Vec::new(),
                        },
                        false,
                        false,
                        failure_override,
                    )
                }
            };
        if failure.is_none() {
            failure = final_failure.take();
        }
        let planned_count = u32::try_from(plan.writes.len()).unwrap_or(u32::MAX);
        let all_records_success = planned_count > 0
            && u32::try_from(records.len()).unwrap_or(u32::MAX) == planned_count
            && records.iter().all(|entry| {
                entry.status == "readback_matched" && entry.ack_received && entry.readback_matches
            });
        let ok = all_records_success
            && readback_verification.performed
            && readback_verification.matches
            && failure.is_none();
        let (a1_after, a2_after) = frame_counts(&state.device);
        let a1_frames = delta_u32(a1_after, a1_before);
        let a2_frames = delta_u32(a2_after, a2_before);
        let writes_performed = a1_frames > 0;
        let result = if ok {
            if plan.kind == "restore" {
                "restored"
            } else {
                "applied"
            }
        } else if success_count > 0 && success_count < planned_count {
            "partial"
        } else if writes_performed {
            "unknown_after_write"
        } else {
            "failed_before_write"
        };
        let verification = OperationVerificationDto::new(
            all_records_success && ok,
            readback_verification.performed,
            readback_verification.matches && all_records_success,
        );
        let mut warnings = execute_warnings(plan.kind);
        if result == "partial" {
            warnings.push(
                "Partial completion: earlier records completed and later records were not applied; no automatic rollback was performed."
                    .to_owned(),
            );
        } else if result == "unknown_after_write" {
            warnings.push(
                "Write outcome is UNKNOWN after a write attempt; use studio_verify_state and an explicit separate restore plan if needed."
                    .to_owned(),
            );
        }
        let response = ExecutePlanResponse {
            ok,
            simulated: true,
            transport: "simulator".to_owned(),
            plan_id: plan.plan_id.clone(),
            plan_kind: plan.kind.to_owned(),
            result: result.to_owned(),
            backup_snapshot_id: backup.dto.snapshot_id.clone(),
            backup_bank04_sha256: sha256_hex(&backup.bank04),
            target_bank04_sha256: expected_sha,
            writes_attempted,
            writes_performed,
            a1_frames,
            a2_frames,
            state_mutated,
            state_mutated_observed,
            records,
            readback_verification,
            failure,
            verification,
            warnings,
            limitations: execute_limitations(),
        };
        let mut entry = OperationHistoryDto::new(
            action,
            format!(
                "{} plan result={} records={}",
                plan.kind,
                response.result,
                response.records.len()
            ),
        );
        entry.plan_kind = Some(plan.kind.to_owned());
        entry.result = Some(response.result.clone());
        entry.error_code = response
            .failure
            .as_ref()
            .map(|failure| failure.code.clone());
        entry.a1_frames = response.a1_frames;
        entry.a2_frames = response.a2_frames;
        entry.writes_attempted = response.writes_attempted;
        entry.writes_performed = response.writes_performed;
        entry.ack_received = Some(response.verification.ack_received);
        entry.readback_performed = Some(response.verification.readback_performed);
        entry.readback_matches = Some(response.verification.readback_matches);
        state.record_history(entry);
        Ok(response)
    }

    /// Fresh zero-write verification against an in-memory snapshot or plan.
    ///
    /// # Errors
    ///
    /// Returns structured validation/not-found/read errors.
    pub fn verify_state(
        &self,
        request: VerifyStateRequest,
    ) -> Result<VerifyStateResponse, StudioError> {
        match (&request.snapshot_id, &request.plan_id) {
            (Some(_), Some(_)) | (None, None) => {
                return Err(StudioError::invalid_request("studio_verify_state"));
            }
            _ => {}
        }
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let (target_kind, target_id, target_bank04) =
            if let Some(snapshot_id) = &request.snapshot_id {
                if !is_safe_id(snapshot_id, SNAPSHOT_ID_MAX_LEN) {
                    return Err(StudioError::invalid_snapshot_id());
                }
                let Some(snapshot) = state.snapshots.get(snapshot_id) else {
                    return Err(StudioError::snapshot_not_found());
                };
                ("snapshot", snapshot_id.clone(), snapshot.bank04.clone())
            } else if let Some(plan_id) = &request.plan_id {
                if !is_safe_id(plan_id, PLAN_ID_MAX_LEN) {
                    return Err(StudioError::invalid_plan_id());
                }
                let Some(plan) = state.plans.get(plan_id) else {
                    return Err(StudioError::plan_not_found());
                };
                ("plan", plan_id.clone(), plan.target_bank04.clone())
            } else {
                return Err(StudioError::invalid_request("studio_verify_state"));
            };
        let (a1_before, a2_before) = frame_counts(&state.device);
        let actual = read_bank04_bytes(&mut state.session)?;
        state.read_calls = state.read_calls.saturating_add(BANK04_BLOCKS as u64);
        let (a1_after, a2_after) = frame_counts(&state.device);
        let a1_frames = delta_u32(a1_after, a1_before);
        let a2_frames = delta_u32(a2_after, a2_before);
        let matched = actual == target_bank04;
        let blocks = build_block_digests(&target_bank04, &actual);
        let diffs = diff_bank04(&target_bank04, &actual);
        let mismatched_records = u32::try_from(diffs.len()).unwrap_or(u32::MAX);
        let matched_records = TOTAL_RECORDS.saturating_sub(mismatched_records);
        let target_sha = sha256_hex(&target_bank04);
        let actual_sha = sha256_hex(&actual);
        let mut warnings = verify_warnings();
        if !matched {
            warnings.push(
                "Fresh simulator readback differs from the intended target; inspect per-record diffs."
                    .to_owned(),
            );
        }
        let response = VerifyStateResponse {
            ok: true,
            simulated: true,
            transport: "simulator".to_owned(),
            matched,
            target: VerifyTargetDto {
                kind: target_kind.to_owned(),
                id: target_id,
                bank04_sha256: target_sha,
            },
            readback_bank04_sha256: actual_sha,
            blocks,
            diffs,
            matched_records,
            mismatched_records,
            writes_attempted: 0,
            writes_performed: a1_frames > 0,
            a1_frames,
            a2_frames,
            state_mutated: false,
            verification: OperationVerificationDto::new(false, true, matched),
            warnings,
            limitations: verify_limitations(),
        };
        let mut entry = OperationHistoryDto::new(
            "verify_state",
            format!(
                "verify against {} target matched={}",
                response.target.kind, response.matched
            ),
        );
        entry.result = Some(if response.matched {
            "matched".to_owned()
        } else {
            "mismatch".to_owned()
        });
        entry.a1_frames = response.a1_frames;
        entry.a2_frames = response.a2_frames;
        entry.writes_attempted = response.writes_attempted;
        entry.writes_performed = response.writes_performed;
        entry.ack_received = Some(false);
        entry.readback_performed = Some(response.verification.readback_performed);
        entry.readback_matches = Some(response.verification.readback_matches);
        state.record_history(entry);
        Ok(response)
    }
}

fn build_block_digests(expected: &[u8], actual: &[u8]) -> Vec<BlockDigestDto> {
    let mut blocks = Vec::with_capacity(BANK04_BLOCKS);
    for block in 0_u8..u8::try_from(BANK04_BLOCKS).unwrap_or(u8::MAX) {
        let expected_block = block_slice(expected, block).unwrap_or(&[]);
        let actual_block = block_slice(actual, block).unwrap_or(&[]);
        blocks.push(BlockDigestDto {
            block,
            sha256: sha256_hex(actual_block),
            matches: expected_block == actual_block,
        });
    }
    blocks
}

fn diff_bank04(expected: &[u8], actual: &[u8]) -> Vec<VerifyRecordDiffDto> {
    let mut diffs = Vec::new();
    for block in 0_u8..u8::try_from(BANK04_BLOCKS).unwrap_or(u8::MAX) {
        let Some(expected_block) = block_slice(expected, block) else {
            continue;
        };
        let Some(actual_block) = block_slice(actual, block) else {
            continue;
        };
        for record in 0_u8..u8::try_from(RECORDS_PER_BLOCK).unwrap_or(u8::MAX) {
            let Some(expected_record) = record_at(expected_block, record).ok() else {
                continue;
            };
            let Some(actual_record) = record_at(actual_block, record).ok() else {
                continue;
            };
            if expected_record == actual_record {
                continue;
            }
            let mut byte_diffs = Vec::new();
            for offset in 0..RECORD_SIZE {
                if expected_record[offset] == actual_record[offset] {
                    continue;
                }
                let block_offset = usize::from(record) * RECORD_SIZE + offset;
                byte_diffs.push(VerifyByteDiffDto {
                    record_offset: u8::try_from(offset).unwrap_or(u8::MAX),
                    block_offset,
                    expected: expected_record[offset],
                    actual: actual_record[offset],
                });
            }
            diffs.push(VerifyRecordDiffDto {
                block,
                record,
                kind: record_kind(usize::from(record)).to_owned(),
                expected_hex: hex(&expected_record),
                actual_hex: hex(&actual_record),
                byte_diffs,
            });
        }
    }
    diffs
}
