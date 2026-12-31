//! Offline H1 export helper (Q1-01 foundation) + formal real capture.
//!
//! Default (no flag): connects the embedded-fixture simulator through
//! the same read-only bridge session used by the Qt app and writes the
//! verified 15-block H1 export JSON (`zac_q1_export_h1_json` schema) to
//! stdout or a file. This never touches hardware.
//!
//! `--real`: headless formal H1 real-device capture — exactly one
//! `0483:5750` Linux hidraw device, `WritePolicy::ReadOnly`, firmware
//! gate `MLPH-EV1.03`, application-layer outbound audit (non-`A2`
//! frames refused, zero-`A1` asserted), no simulator fallback. Prefer
//! the dedicated `zac_h1_real_capture` binary for the formal run; both
//! share [`zac009_qtbridge::h1_real`]. See
//! `docs/q1-h1-real-validation-runbook.md`.

use std::io::Write;
use std::process::ExitCode;

use zac009_qtbridge::BridgeState;
use zac009_qtbridge::h1_real;
use zac009_simulator::SimulatorTransport;

const HELP: &str = "usage: zac_h1_export [--real] [--audit <path>] [output.json]

Writes the read-only verified 15-block H1 export JSON (export schema v1).

Default (offline simulator): reads embedded export-01 fixtures through
the read-only bridge session; never touches hardware. Writes to stdout,
or to output.json when given.

--real (formal H1 real-device capture, owner-authorized):
  enumerates exactly one 0483:5750 Linux hidraw device (no simulator
  fallback), verifies firmware MLPH-EV1.03, exports the same 15 blocks
  (group 03 x5, group 04 x10, slot 0), and writes a companion
  outbound-frame audit JSON. Default audit path: <output>.audit.json
  (or stdout JSON plus <audit> when no output file is given).
  Exit is nonzero unless the export is complete AND the audit shows
  zero A1 frames. See docs/q1-h1-real-validation-runbook.md.

  -h, --help        show this help and exit";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let mut real = false;
    let mut audit_path: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0_usize;
    while i < args.len() {
        match args[i].as_str() {
            "--real" => real = true,
            "--audit" => {
                i += 1;
                match args.get(i) {
                    Some(path) => audit_path = Some(path.clone()),
                    None => {
                        eprintln!("--audit requires a path; see --help");
                        return ExitCode::from(2);
                    }
                }
            }
            other if other.starts_with('-') => {
                eprintln!("unknown option {other}; see --help");
                return ExitCode::from(2);
            }
            other => positional.push(other.to_owned()),
        }
        i += 1;
    }
    if positional.len() > 1 {
        eprintln!("too many arguments; see --help");
        return ExitCode::from(2);
    }
    if real {
        return run_real(positional.first().cloned(), audit_path);
    }
    if audit_path.is_some() {
        eprintln!("--audit requires --real (simulator mode writes no audit); see --help");
        return ExitCode::from(2);
    }
    run_simulator(positional.first())
}

fn run_simulator(output: Option<&String>) -> ExitCode {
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
    match output {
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

fn run_real(output: Option<String>, audit_path: Option<String>) -> ExitCode {
    let outcome = match h1_real::run_capture_real() {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let export_text = match serde_json::to_string_pretty(&outcome.export) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("failed to serialize export: {error}");
            return ExitCode::FAILURE;
        }
    };
    let audit_text = match serde_json::to_string_pretty(&outcome.audit) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("failed to serialize audit: {error}");
            return ExitCode::FAILURE;
        }
    };
    match &output {
        Some(path) => {
            if let Err(error) = std::fs::write(path, format!("{export_text}\n")) {
                eprintln!("failed to write {path}: {error}");
                return ExitCode::FAILURE;
            }
            let audit_file = audit_path.unwrap_or_else(|| format!("{path}.audit.json"));
            if let Err(error) = std::fs::write(&audit_file, format!("{audit_text}\n")) {
                eprintln!("failed to write {audit_file}: {error}");
                return ExitCode::FAILURE;
            }
        }
        None => {
            // Export to stdout; audit must go to an explicit file here so
            // stdout stays a single parseable document.
            match audit_path {
                Some(audit_file) => {
                    if let Err(error) = std::fs::write(&audit_file, format!("{audit_text}\n")) {
                        eprintln!("failed to write {audit_file}: {error}");
                        return ExitCode::FAILURE;
                    }
                }
                None => {
                    eprintln!(
                        "--real to stdout requires --audit <path> (audit is never mixed into the export document)"
                    );
                    return ExitCode::from(2);
                }
            }
            println!("{export_text}");
        }
    }
    let complete = outcome.export["complete"].as_bool().unwrap_or(false);
    if !outcome.passed() {
        eprintln!("H1 real capture FAILED CLOSED: outbound audit recorded a non-A2 frame attempt");
        return ExitCode::FAILURE;
    }
    if !complete {
        eprintln!("H1 real capture incomplete (see export blocks); treating as failure");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
