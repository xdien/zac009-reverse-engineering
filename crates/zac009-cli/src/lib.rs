//! Headless JSON CLI internals for ZAC Studio (offline simulator mode only).
//!
//! The binary `zac009` exposes devices/info/read-channel/snapshot/diff/
//! validate-preset/plan/apply/simulator/diagnostics commands with stable exit
//! codes. Only the in-memory `zac009-simulator` transport is available in this
//! phase; `--transport usb` exits 5 without any OS/HID/USB access.
//!
//! No third-party dependencies are used: JSON encoding and argument parsing
//! are implemented locally with `std` plus the workspace crates.

#![forbid(unsafe_code)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::needless_pass_by_value,
    clippy::similar_names,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]

pub mod args;
pub mod commands;
pub mod error;
pub mod fixtures;
pub mod io;
pub mod json;
pub mod render;
pub mod runtime;
pub mod scenario;
pub mod validate;

use std::io::Write as _;

use crate::args::parse_cli;
use crate::commands::{HELP_TEXT, dispatch};
use crate::json::Json;

/// Execute the CLI with arguments excluding `argv[0]`, printing one JSON
/// document (or plain help text) to stdout and returning the process exit code.
pub fn run(args: &[String]) -> u8 {
    let pretty_hint = args.iter().any(|arg| arg == "--pretty");
    let parsed = match parse_cli(args) {
        Ok(parsed) => parsed,
        Err(error) => {
            emit(&error.to_json(), pretty_hint);
            return error.exit;
        }
    };
    if parsed.global.help || parsed.command.as_deref() == Some("help") {
        let mut stdout = std::io::stdout().lock();
        let _ = write!(stdout, "{HELP_TEXT}");
        return error::EXIT_OK;
    }
    let pretty = parsed.global.pretty;
    match dispatch(&parsed) {
        Ok(output) => {
            emit(&output.json, pretty);
            output.exit
        }
        Err(error) => {
            emit(&error.to_json(), pretty);
            error.exit
        }
    }
}

fn emit(json: &Json, pretty: bool) {
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{}", json.render(pretty));
}
