//! Narrow typed Tauri commands. No shell, filesystem, HTTP, process, HID or
//! arbitrary raw-command bridge is exposed.
//!
//! New request-bearing commands accept a JSON `request` object that is
//! deserialized into a strict `#[serde(deny_unknown_fields)]` typed DTO so
//! malformed/unknown fields return a structured, path-free `invalid_request`
//! error instead of a bare IPC panic/string.

use serde::de::DeserializeOwned;
use tauri::State;

use crate::analysis::{
    AutoEqRequest, AutoEqResponse, AutoTaAcousticRequest, AutoTaAcousticResponse, ManualTaRequest,
    ManualTaResponse,
};
use crate::diagnostics::{DiagnosticsExportResponse, DiagnosticsTraceResponse};
use crate::dto::{
    ChannelReadResponse, ConnectionResponse, DiagnosticsResponse, OverviewResponse, StudioError,
};
use crate::dto_ops::{
    ApplyPlanRequest, CompareRequest, CompareResponse, ExecutePlanRequest, ExecutePlanResponse,
    LifecycleInvalidateRequest, LifecycleInvalidateResponse, PlanResponse, PlanRestoreRequest,
    PresetDeleteResponse, PresetIdRequest, PresetListResponse,
    PresetLoadSnapshotResponse, PresetResponse, PresetSaveRequest, SnapshotDto, VerifyStateRequest,
    VerifyStateResponse,
};
use crate::measurements::{
    MeasurementDeleteResponse, MeasurementIdRequest, MeasurementImportCsvRequest,
    MeasurementImportResponse, MeasurementImportWavRequest, MeasurementListResponse,
    MeasurementPreviewResponse,
};
use crate::service::StudioService;

/// Lifecycle reasons accepted by `studio_lifecycle_invalidate`.
const LIFECYCLE_REASONS: [&str; 4] = ["hidden", "pagehide", "blur", "disconnect"];

/// Deserialize a strict typed request body, mapping malformed/unknown-field
/// input to a structured path-free `invalid_request` error.
///
/// # Errors
///
/// Returns `StudioError::invalid_request(scope)` for any shape/unknown field.
pub fn parse_request<T: DeserializeOwned>(
    scope: &str,
    request: serde_json::Value,
) -> Result<T, StudioError> {
    serde_json::from_value(request).map_err(|_error| StudioError::invalid_request(scope))
}

/// Return read-only simulator connection and fixture provenance information.
///
/// # Errors
///
/// Returns a structured `StudioError` (for example `fixture_load_failed` or
/// `session_init_failed`) when the simulator service is not ready.
#[tauri::command]
pub fn studio_connection(
    service: State<'_, StudioService>,
) -> Result<ConnectionResponse, StudioError> {
    service.connection()
}

/// Return a host-path-free diagnostics summary.
#[tauri::command]
pub fn studio_diagnostics(service: State<'_, StudioService>) -> DiagnosticsResponse {
    service.diagnostics()
}

/// Return bounded, sanitized raw simulator log entries and operation history.
///
/// Read-only pure read: zero A1 write frames and zero simulator mutations.
#[tauri::command]
pub fn studio_diagnostics_trace(service: State<'_, StudioService>) -> DiagnosticsTraceResponse {
    service.diagnostics_trace()
}

/// Return a sanitized, path-free diagnostic bundle as an in-memory JSON string.
///
/// No file write, no host paths, no hardware/network access.
#[tauri::command]
pub fn studio_diagnostics_export(service: State<'_, StudioService>) -> DiagnosticsExportResponse {
    service.diagnostics_export()
}

/// Read one channel `H1..H10` read-only and return raw + typed decoded fields.
///
/// # Errors
///
/// Returns `invalid_channel` for bad input, or a structured session/decode
/// error. Never panics on input or fixture/session failures.
#[tauri::command]
pub fn studio_read_channel(
    service: State<'_, StudioService>,
    channel: String,
) -> Result<ChannelReadResponse, StudioError> {
    service.read_channel(&channel)
}

/// Read a concise read-only overview of globals G0/G1/G2 and channels H1..H10.
///
/// # Errors
///
/// Returns the stored structured fixture/session error when the simulator
/// service is not ready, or a structured read/decode error. Never panics.
#[tauri::command]
pub fn studio_overview(service: State<'_, StudioService>) -> Result<OverviewResponse, StudioError> {
    service.overview()
}

/// Capture a raw simulator snapshot (Bank03/Bank04/globals + digests).
///
/// # Errors
///
/// Returns a structured path-free capture/session error.
#[tauri::command]
pub fn studio_snapshot_capture(
    service: State<'_, StudioService>,
) -> Result<SnapshotDto, StudioError> {
    service.snapshot_capture()
}

/// List local immutable preset records; corrupt files are reported, not fatal.
///
/// # Errors
///
/// Returns a structured local preset store error only when the root is
/// unusable. Never performs a device/simulator write.
#[tauri::command]
pub fn studio_presets_list(
    service: State<'_, StudioService>,
) -> Result<PresetListResponse, StudioError> {
    service.presets_list()
}

/// Save current state (or a referenced snapshot) as a new immutable preset.
///
/// # Errors
///
/// Returns structured validation/snapshot/store errors; never overwrites an
/// existing record and never writes to the simulator/device.
#[tauri::command]
pub fn studio_preset_save(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<PresetResponse, StudioError> {
    let request: PresetSaveRequest = parse_request("studio_preset_save", request)?;
    service.preset_save(request)
}

/// Read one local preset record by id.
///
/// # Errors
///
/// Returns structured not-found/corrupted/store errors.
#[tauri::command]
pub fn studio_preset_get(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<PresetResponse, StudioError> {
    let request: PresetIdRequest = parse_request("studio_preset_get", request)?;
    service.preset_get(request)
}

/// Delete one local preset record by id.
///
/// # Errors
///
/// Returns structured invalid-id/not-found/store errors.
#[tauri::command]
pub fn studio_preset_delete(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<PresetDeleteResponse, StudioError> {
    let request: PresetIdRequest = parse_request("studio_preset_delete", request)?;
    service.preset_delete(request)
}

/// Load a saved local preset's source snapshot into the in-memory snapshot
/// registry after full integrity revalidation (zero writes, zero device I/O).
///
/// # Errors
///
/// Returns structured invalid-id/not-found/corrupted/store/conflict errors;
/// never performs simulator/device writes or auto-plans a restore.
#[tauri::command]
pub fn studio_preset_load_snapshot(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<PresetLoadSnapshotResponse, StudioError> {
    let request: PresetIdRequest = parse_request("studio_preset_load_snapshot", request)?;
    service.preset_load_snapshot(request)
}

/// Compare two local presets/snapshots/current simulator state read-only.
///
/// # Errors
///
/// Returns structured validation/not-found/decode errors; zero writes.
#[tauri::command]
pub fn studio_compare(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<CompareResponse, StudioError> {
    let request: CompareRequest = parse_request("studio_compare", request)?;
    service.compare(request)
}

/// Build a dry-run apply plan for one channel; sends zero A1 frames.
///
/// # Errors
///
/// Returns structured validation/policy/session errors.
#[tauri::command]
pub fn studio_plan_apply(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<PlanResponse, StudioError> {
    let request: ApplyPlanRequest = parse_request("studio_plan_apply", request)?;
    service.plan_apply(request)
}

/// Explicitly execute a confirmed apply plan on the in-memory simulator.
///
/// # Errors
///
/// Returns structured zero-write errors for missing/mismatched confirmation,
/// wrong kind, consumed/not-approved or stale plans. Simulator write faults
/// return a truthful `ExecutePlanResponse` with partial/unknown accounting.
#[tauri::command]
pub fn studio_execute_plan(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<ExecutePlanResponse, StudioError> {
    let request: ExecutePlanRequest = parse_request("studio_execute_plan", request)?;
    service.execute_plan(request)
}

/// Verify current simulator state read-only against a snapshot or plan target.
///
/// # Errors
///
/// Returns structured validation/not-found/session errors; zero writes.
#[tauri::command]
pub fn studio_verify_state(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<VerifyStateResponse, StudioError> {
    let request: VerifyStateRequest = parse_request("studio_verify_state", request)?;
    service.verify_state(request)
}

/// Prepare a dry-run restore plan toward an in-memory snapshot; zero A1.
///
/// # Errors
///
/// Returns structured validation/snapshot/policy/session errors.
#[tauri::command]
pub fn studio_plan_restore(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<PlanResponse, StudioError> {
    let request: PlanRestoreRequest = parse_request("studio_plan_restore", request)?;
    service.plan_restore(request)
}

/// Explicitly execute a confirmed restore plan (separate from apply).
///
/// # Errors
///
/// Returns structured zero-write errors for missing/mismatched confirmation,
/// wrong kind, consumed/not-approved or stale plans. Simulator write faults
/// return a truthful `ExecutePlanResponse` with partial/unknown accounting.
#[tauri::command]
pub fn studio_execute_restore(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<ExecutePlanResponse, StudioError> {
    let request: ExecutePlanRequest = parse_request("studio_execute_restore", request)?;
    service.execute_restore(request)
}

/// Invalidate every pending plan after a suspend/hidden/disconnect (P5-02).
///
/// Bumps the lifecycle generation so previously built plans return
/// `stale_plan` (`lifecycle_invalidated`) with zero writes. Performs no
/// simulator reads or writes; never replays a queued execute.
///
/// # Errors
///
/// Returns `invalid_request` for unknown reasons/fields, or the stored
/// service failure when not ready.
#[tauri::command]
pub fn studio_lifecycle_invalidate(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<LifecycleInvalidateResponse, StudioError> {
    let request: LifecycleInvalidateRequest =
        parse_request("studio_lifecycle_invalidate", request)?;
    if !LIFECYCLE_REASONS.contains(&request.reason.as_str()) {
        return Err(StudioError::invalid_request("studio_lifecycle_invalidate"));
    }
    service.lifecycle_invalidate(request)
}

/// Import a CSV response measurement into the bounded in-memory session store.
///
/// Offline only: zero device/simulator reads or writes, zero A1/A2 frames.
///
/// # Errors
///
/// Returns structured path-free import/bounds errors.
#[tauri::command]
pub fn studio_measurement_import_csv(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<MeasurementImportResponse, StudioError> {
    let request: MeasurementImportCsvRequest =
        parse_request("studio_measurement_import_csv", request)?;
    service.measurement_import_csv(request)
}

/// Import a base64 WAV measurement into the bounded in-memory session store.
///
/// Offline only: zero device/simulator reads or writes, zero A1/A2 frames.
///
/// # Errors
///
/// Returns structured path-free base64/WAV/bounds errors.
#[tauri::command]
pub fn studio_measurement_import_wav(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<MeasurementImportResponse, StudioError> {
    let request: MeasurementImportWavRequest =
        parse_request("studio_measurement_import_wav", request)?;
    service.measurement_import_wav(request)
}

/// List imported measurement summaries from the in-memory session store.
#[tauri::command]
pub fn studio_measurement_list(service: State<'_, StudioService>) -> MeasurementListResponse {
    service.measurement_list()
}

/// Return a bounded decimated preview for one stored measurement.
///
/// # Errors
///
/// Returns structured id/not-found errors.
#[tauri::command]
pub fn studio_measurement_preview(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<MeasurementPreviewResponse, StudioError> {
    let request: MeasurementIdRequest = parse_request("studio_measurement_preview", request)?;
    service.measurement_preview(request)
}

/// Delete one stored measurement from session memory (no device effects).
///
/// # Errors
///
/// Returns structured id/not-found errors.
#[tauri::command]
pub fn studio_measurement_delete(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<MeasurementDeleteResponse, StudioError> {
    let request: MeasurementIdRequest = parse_request("studio_measurement_delete", request)?;
    service.measurement_delete(request)
}

/// Produce a deterministic offline Auto EQ proposal or typed refusal.
///
/// # Errors
///
/// Returns structured path-free validation/compatibility errors.
#[tauri::command]
pub fn studio_auto_eq_propose(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<AutoEqResponse, StudioError> {
    let request: AutoEqRequest = parse_request("studio_auto_eq_propose", request)?;
    service.auto_eq_propose(request)
}

/// Run the offline manual distance-based time alignment calculator.
///
/// # Errors
///
/// Returns structured path-free request-bound errors.
#[tauri::command]
pub fn studio_auto_ta_manual(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<ManualTaResponse, StudioError> {
    let request: ManualTaRequest = parse_request("studio_auto_ta_manual", request)?;
    service.auto_ta_manual(request)
}

/// Run the gated offline acoustic Auto TA estimator over imported WAVs.
///
/// # Errors
///
/// Returns structured path-free id/compatibility/bound errors.
#[tauri::command]
pub fn studio_auto_ta_acoustic(
    service: State<'_, StudioService>,
    request: serde_json::Value,
) -> Result<AutoTaAcousticResponse, StudioError> {
    let request: AutoTaAcousticRequest = parse_request("studio_auto_ta_acoustic", request)?;
    service.auto_ta_acoustic(request)
}
