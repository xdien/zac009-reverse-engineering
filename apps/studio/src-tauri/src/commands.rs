//! Narrow typed Tauri commands. No shell, filesystem, HTTP, process, HID or
//! arbitrary raw-command bridge is exposed.

use tauri::State;

use crate::dto::{
    ChannelReadResponse, ConnectionResponse, DiagnosticsResponse, OverviewResponse, StudioError,
};
use crate::service::StudioService;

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
