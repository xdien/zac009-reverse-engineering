//! ZAC Studio Tauri backend — simulator-only command boundary.
//!
//! Commands: `studio_connection`, `studio_diagnostics`,
//! `studio_diagnostics_trace`, `studio_diagnostics_export`,
//! `studio_read_channel`, `studio_overview`, `studio_snapshot_capture`,
//! `studio_presets_list`, `studio_preset_save`, `studio_preset_get`,
//! `studio_preset_delete`, `studio_preset_load_snapshot`, `studio_compare`,
//! `studio_plan_apply`, `studio_execute_plan`, `studio_verify_state`,
//! `studio_plan_restore`, `studio_execute_restore`,
//! `studio_measurement_import_csv`, `studio_measurement_import_wav`,
//! `studio_measurement_list`, `studio_measurement_preview`,
//! `studio_measurement_delete`, `studio_auto_eq_propose`,
//! `studio_auto_ta_manual`, `studio_auto_ta_acoustic`,
//! `studio_lifecycle_invalidate`.
//!
//! No hardware, HID, USB, UART, shell or network path exists. The only
//! filesystem access is the local preset library module under the Tauri
//! app-data `presets/` directory; no filesystem plugin is installed.

#![forbid(unsafe_code)]

pub mod analysis;
pub mod commands;
pub mod diagnostics;
pub mod dto;
pub mod dto_ops;
pub mod error;
pub mod mapping;
pub mod measurements;
pub mod messages;
pub mod operations;
pub mod preset_store;
pub mod presets;
pub mod service;
pub mod snapshots;
pub mod webkit_env;

use tauri::Manager;

use commands::{
    studio_auto_eq_propose, studio_auto_ta_acoustic, studio_auto_ta_manual, studio_compare,
    studio_connection, studio_diagnostics, studio_diagnostics_export, studio_diagnostics_trace,
    studio_execute_plan, studio_execute_restore, studio_lifecycle_invalidate,
    studio_measurement_delete,
    studio_measurement_import_csv, studio_measurement_import_wav, studio_measurement_list,
    studio_measurement_preview, studio_overview, studio_plan_apply, studio_plan_restore,
    studio_preset_delete, studio_preset_get, studio_preset_load_snapshot, studio_preset_save,
    studio_presets_list, studio_read_channel, studio_snapshot_capture, studio_verify_state,
};
use service::StudioService;

/// Register the complete narrow typed command handler on a Tauri builder.
///
/// Shared by the real desktop runtime and the mock-runtime IPC command-layer
/// tests (`tauri::test::mock_builder`).
pub fn register_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        studio_connection,
        studio_diagnostics,
        studio_diagnostics_trace,
        studio_diagnostics_export,
        studio_read_channel,
        studio_overview,
        studio_snapshot_capture,
        studio_presets_list,
        studio_preset_save,
        studio_preset_get,
        studio_preset_delete,
        studio_preset_load_snapshot,
        studio_compare,
        studio_plan_apply,
        studio_execute_plan,
        studio_verify_state,
        studio_plan_restore,
        studio_execute_restore,
        studio_lifecycle_invalidate,
        studio_measurement_import_csv,
        studio_measurement_import_wav,
        studio_measurement_list,
        studio_measurement_preview,
        studio_measurement_delete,
        studio_auto_eq_propose,
        studio_auto_ta_manual,
        studio_auto_ta_acoustic
    ])
}

/// Run the Tauri desktop application.
pub fn run() {
    // Before any GTK/WebKit initialisation: on an AppImage running under
    // Wayland with the NVIDIA proprietary driver, re-exec once with the
    // WebKit safe-environment toggles so the WebKit process never starts
    // in the crashing dmabuf/compositing mode. No-op everywhere else; on
    // failure it logs and startup continues unchanged. See `webkit_env`.
    let _ = webkit_env::maybe_reexec_with_webkit_safe_env();
    let result = register_commands(tauri::Builder::default())
        .setup(|app| {
            let service = match app.path().app_data_dir() {
                Ok(dir) => StudioService::with_preset_dir(&dir.join("presets")),
                Err(_) => StudioService::new(),
            };
            app.manage(service);
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("ZAC Studio failed to start: {error}");
        std::process::exit(1);
    }
}
