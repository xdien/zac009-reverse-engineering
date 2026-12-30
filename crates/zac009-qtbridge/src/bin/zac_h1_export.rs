//! Offline H1 export helper (Q1-01 foundation).
//!
//! Connects the embedded-fixture simulator through the same read-only
//! bridge session used by the Qt app and writes the verified 15-block
//! H1 export JSON (`zac_q1_export_h1_json` schema) to stdout or a file.
//! This never touches hardware: real-device H1 runs use the same export
//! document via a real read-only session (owner-authorized gate H1).

use std::io::Write;
use std::process::ExitCode;

use zac009_qtbridge::BridgeState;
use zac009_simulator::SimulatorTransport;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "usage: zac_h1_export [output.json]\n\nWrites the read-only verified 15-block H1 export JSON (embedded simulator fixtures) to stdout, or to output.json when given."
        );
        return ExitCode::SUCCESS;
    }
    if args.len() > 1 {
        eprintln!("too many arguments; see --help");
        return ExitCode::from(2);
    }
    let mut state = BridgeState::new();
    let snapshot = zac009_qtbridge::connect_simulator_with(&mut state, SimulatorTransport::new);
    if snapshot["connection"]["state"] != "ready" {
        eprintln!("simulator connect failed: {snapshot}");
        return ExitCode::FAILURE;
    }
    let document = state.export_h1_json();
    let text = match serde_json::to_string_pretty(&document) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("failed to serialize export: {error}");
            return ExitCode::FAILURE;
        }
    };
    match args.first() {
        Some(path) => match std::fs::write(path, format!("{text}\n")) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("failed to write {path}: {error}");
                ExitCode::FAILURE
            }
        },
        None => {
            let mut stdout = std::io::stdout().lock();
            match writeln!(stdout, "{text}") {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("failed to write stdout: {error}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
