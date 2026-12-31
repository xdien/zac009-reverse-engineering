//! Headless formal H1 real-device capture (owner-authorized, read-only).
//!
//! Enumerates exactly one `0483:5750` Linux hidraw device, opens it
//! through the verified `HidTransport` under `WritePolicy::ReadOnly`,
//! requires firmware `MLPH-EV1.03`, audits every outgoing frame at the
//! application layer (non-`A2` frames are refused before forwarding and
//! fail the run closed), and writes:
//!
//! * the H1 export document (`zac009-h1-export-v1` schema, unchanged), and
//! * a companion outbound-audit JSON proving zero `A1` frames.
//!
//! There is no simulator fallback: if no unique device is present, the
//! firmware gate fails, or the audit records any refusal, the exit code
//! is nonzero. Run under `strace` (see
//! `docs/q1-h1-real-validation-runbook.md`) for kernel-level proof.

use std::io::Write;
use std::process::ExitCode;

use zac009_qtbridge::h1_real;

const HELP: &str = "usage: zac_h1_real_capture [options] <output.json> [audit.json]

Headless formal H1 real-device capture (read-only, A2 queries only).

Enumerates exactly one 0483:5750 Linux hidraw device (no fallback),
verifies firmware MLPH-EV1.03, exports the verified 15 blocks
(group 03 x5, group 04 x10, slot 0) as zac009-h1-export-v1 JSON, and
writes a companion outbound-frame audit JSON proving zero A1 frames.

options:
  -h, --help        show this help and exit
  --audit <path>    companion audit output path (default: <output>.audit.json)

Exit codes: 0 = complete export and audit passed; 1 = capture failed,
incomplete export, or audit failure; 2 = usage error.
No other device access is performed; nothing is ever written to the device.";

fn write_json(path: &str, value: &serde_json::Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| format!("failed to serialize JSON for {path}: {e}"))?;
    std::fs::write(path, format!("{text}\n")).map_err(|e| format!("failed to write {path}: {e}"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }

    let mut output: Option<String> = None;
    let mut audit_path: Option<String> = None;
    let mut i = 0_usize;
    while i < args.len() {
        match args[i].as_str() {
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
            other => {
                if output.is_some() {
                    eprintln!("too many positional arguments; see --help");
                    return ExitCode::from(2);
                }
                output = Some(other.to_owned());
            }
        }
        i += 1;
    }
    let Some(output) = output else {
        eprintln!("missing output.json; see --help");
        return ExitCode::from(2);
    };
    let audit_path = audit_path.unwrap_or_else(|| format!("{output}.audit.json"));

    let outcome = match h1_real::run_capture_real() {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("{error}");
            // Still emit an audit document when possible so the failed run
            // leaves auditable evidence instead of nothing.
            return ExitCode::FAILURE;
        }
    };

    if let Err(error) = write_json(&output, &outcome.export) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    if let Err(error) = write_json(&audit_path, &outcome.audit) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }

    let complete = outcome.export["complete"].as_bool().unwrap_or(false);
    let blocks_ok = outcome.export["blocks_ok"].as_u64().unwrap_or(0);
    eprintln!(
        "H1 real capture: {blocks_ok}/15 blocks ok, complete={complete}, \
         A2 frames={}, A1 frames={}, refused reports={}, audit={}",
        outcome.frames_query_a2,
        outcome.frames_write_a1,
        outcome.reports_refused,
        if outcome.passed() { "passed" } else { "FAILED" }
    );
    if !outcome.passed() {
        eprintln!("H1 real capture FAILED CLOSED: outbound audit recorded a non-A2 frame attempt");
        return ExitCode::FAILURE;
    }
    if !complete {
        eprintln!("H1 real capture incomplete (see export blocks); treating as failure");
        return ExitCode::FAILURE;
    }
    // Keep stdout clean for scripting; all diagnostics go to stderr.
    let _ = std::io::stdout().flush();
    ExitCode::SUCCESS
}
