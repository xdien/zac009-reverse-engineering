//! ZAC Studio Tauri backend — read-only simulator command boundary.
//!
//! Commands: `studio_connection`, `studio_diagnostics`, `studio_read_channel`,
//! `studio_overview`. No hardware, HID, USB, UART, shell, filesystem or network
//! API is used.

#![forbid(unsafe_code)]

pub mod commands;
pub mod dto;
pub mod error;
pub mod mapping;
pub mod messages;
pub mod service;

use commands::{studio_connection, studio_diagnostics, studio_overview, studio_read_channel};
use service::StudioService;

/// Run the Tauri desktop application.
pub fn run() {
    let service = StudioService::new();
    let result = tauri::Builder::default()
        .manage(service)
        .invoke_handler(tauri::generate_handler![
            studio_connection,
            studio_diagnostics,
            studio_read_channel,
            studio_overview
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("ZAC Studio failed to start: {error}");
        std::process::exit(1);
    }
}
