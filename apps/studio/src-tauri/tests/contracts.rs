//! Cross-language DTO contract goldens.
//!
//! These tests serialize representative command responses/errors and pin them
//! to the committed JSON files in `apps/studio/contracts/`. The frontend
//! contract test (`src/test/contract.test.ts`) loads the same files and checks
//! the TS-interface key sets, so Rust/TS drift fails on both sides.
//!
//! To regenerate goldens after an intentional contract change:
//!   UPDATE_STUDIO_CONTRACTS=1 cargo test --test contracts
//! then update `src/api/types.ts` + `src/test/contract.test.ts` in the same
//! commit.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;
use zac_studio_lib::service::StudioService;

fn contracts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contracts")
}

fn to_value<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("serialize DTO")
}

fn check_contract(name: &str, actual: &Value) {
    let path = contracts_dir().join(format!("{name}.json"));
    let rendered = format!(
        "{}\n",
        serde_json::to_string_pretty(actual).expect("pretty-print DTO")
    );
    if std::env::var_os("UPDATE_STUDIO_CONTRACTS").is_some() {
        fs::create_dir_all(contracts_dir()).expect("create contracts dir");
        fs::write(&path, &rendered).expect("write contract golden");
    }
    let raw = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "missing contract golden {}: {error}; run UPDATE_STUDIO_CONTRACTS=1 cargo test --test contracts",
            path.display()
        )
    });
    let expected: Value = serde_json::from_str(&raw).expect("parse contract golden");
    assert_eq!(
        &expected, actual,
        "contract drift for {name}: update both TS interfaces and Rust DTOs intentionally, then regenerate goldens"
    );
    assert_eq!(
        raw, rendered,
        "contract golden formatting/field order drift for {name}; regenerate the golden"
    );
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    assert!(
        !raw.contains(manifest_dir) && !raw.contains("/home/") && !raw.contains("\\Users\\"),
        "contract golden {name} contains an absolute host path"
    );
}

#[test]
fn connection_contract_matches_golden() {
    let service = StudioService::new();
    let connection = service.connection().expect("connection response");
    check_contract("connection", &to_value(&connection));
}

#[test]
fn diagnostics_contract_matches_golden() {
    let service = StudioService::new();
    let diagnostics = service.diagnostics();
    check_contract("diagnostics", &to_value(&diagnostics));
}

#[test]
fn read_channel_h1_contract_matches_golden() {
    let service = StudioService::new();
    let channel = service
        .read_channel("H1")
        .expect("H1 channel read response");
    check_contract("read_channel_h1", &to_value(&channel));
}

#[test]
fn invalid_channel_error_contract_matches_golden() {
    let service = StudioService::new();
    let error = service.read_channel("H0").expect_err("H0 must be rejected");
    check_contract("error_invalid_channel", &to_value(&error));
}

#[test]
fn overview_contract_matches_golden() {
    let service = StudioService::new();
    let overview = service.overview().expect("overview response");
    check_contract("overview", &to_value(&overview));
}
