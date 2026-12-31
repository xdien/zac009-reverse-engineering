//! Offline H2 harness binary (emulator only).
//!
//! Usage:
//!   zac009-h2-harness [--arm <token>] [--out <path.json>]
//!
//! Without `--arm OFFLINE-EMULATOR-H2-VALIDATION` the run is BLOCKED with
//! zero A1 frames. There is no flag to enable real hardware — by design.

use std::process::ExitCode;

use zac009_h2_harness::arming::HarnessArming;
use zac009_h2_harness::runner::run_offline_suite_with_arming;

fn timestamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // Minimal UTC rendering (YYYY-MM-DDTHH:MM:SSZ) without dependencies.
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = i64::try_from(secs % 86_400).unwrap_or(0);
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut token: Option<String> = None;
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--arm" => {
                i += 1;
                token = args.get(i).cloned();
            }
            "--out" => {
                i += 1;
                out = args.get(i).cloned();
            }
            "--help" | "-h" => {
                println!(
                    "zac009-h2-harness — OFFLINE emulator-only H2 validation harness\n\
                     H2 NOT_REQUESTED on real hardware; no real-transport flag exists.\n\
                     --arm <token>  test-only arming (OFFLINE-EMULATOR-H2-VALIDATION)\n\
                     --out <path>   write evidence JSON (default: stdout)"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {other} (try --help)");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let arming = HarnessArming::grant_from_token(token.as_deref());
    let started = timestamp_now();
    match run_offline_suite_with_arming(&arming, &started, &timestamp_now()) {
        Ok((evidence, backup, _device)) => {
            let mut doc = evidence.to_json();
            doc["backup"] = backup.to_json();
            let text = serde_json::to_string_pretty(&doc).expect("evidence json serialises");
            match out {
                Some(path) => {
                    if let Err(e) = std::fs::write(&path, format!("{text}\n")) {
                        eprintln!("failed to write evidence to {path}: {e}");
                        return ExitCode::FAILURE;
                    }
                    println!("wrote {path}");
                }
                None => println!("{text}"),
            }
            let summary = &doc["summary"];
            println!(
                "parameters={} pass={} fail={} blocked={} a1_frames={}",
                summary["parameters_total"],
                summary["pass"],
                summary["fail"],
                summary["blocked"],
                summary["total_a1_frames"]
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("harness error: {e}");
            ExitCode::FAILURE
        }
    }
}
