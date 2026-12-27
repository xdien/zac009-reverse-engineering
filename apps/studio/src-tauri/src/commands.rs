//! Narrow typed Tauri commands. No shell, filesystem, HTTP, process, HID or
//! arbitrary raw-command bridge is exposed.

use tauri::State;

use crate::dto::{ChannelReadResponse, ConnectionResponse, DiagnosticsResponse, StudioError};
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
