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
use std::time::{SystemTime, UNIX_EPOCH};
use zac_studio_lib::dto_ops::{
    ApplyPlanRequest, ChangeSetRequest, CompareRequest, CompareSourceRequest, ExecutePlanRequest,
    PeqBandChangeRequest, PlanRestoreRequest, PresetIdRequest, PresetSaveRequest,
    VerifyStateRequest,
};
use zac_studio_lib::service::StudioService;

fn contracts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contracts")
}

fn to_value<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("serialize DTO")
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    std::env::temp_dir().join(format!(
        "zac-studio-contract-{tag}-{}-{nanos}",
        std::process::id()
    ))
}

fn normalize_dynamic(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                let replacement = match key.as_str() {
                    "capturedAt" | "createdAt" | "expiresAt" | "sourceCapturedAt" => {
                        Some(Value::from(0))
                    }
                    "planId" | "confirmationValue" => Some(Value::from("plan-normalized")),
                    "sessionDigest" => Some(Value::from("session-digest-normalized")),
                    "presetId" | "deletedPresetId" => Some(Value::from("preset-normalized")),
                    "seriesId" => Some(Value::from("series-normalized")),
                    _ => None,
                };
                if let Some(replacement) = replacement {
                    *child = replacement;
                } else {
                    normalize_dynamic(child);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                normalize_dynamic(item);
            }
        }
        _ => {}
    }
}

fn check_normalized_contract(name: &str, actual: &Value) {
    let mut normalized = actual.clone();
    normalize_dynamic(&mut normalized);
    check_contract(name, &normalized);
}

fn h3_gain_request(gain_raw: u16) -> ApplyPlanRequest {
    ApplyPlanRequest {
        channel: "H3".to_owned(),
        changes: ChangeSetRequest {
            peq_bands: Some(vec![PeqBandChangeRequest {
                band: 17,
                freq_hz: None,
                gain_raw: Some(gain_raw),
                bandwidth_raw: None,
            }]),
            routing_lanes: None,
            crossover: None,
            time_alignment: None,
        },
    }
}

fn execute_request(plan_id: &str) -> ExecutePlanRequest {
    ExecutePlanRequest {
        plan_id: plan_id.to_owned(),
        confirm_plan_id: Some(plan_id.to_owned()),
    }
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

#[test]
fn snapshot_contract_matches_golden() {
    let service = StudioService::new();
    let snapshot = service.snapshot_capture().expect("snapshot response");
    check_normalized_contract("snapshot", &to_value(&snapshot));
}

#[test]
fn preset_save_contract_matches_golden() {
    let preset_dir = unique_temp_dir("preset-save");
    let service = StudioService::with_preset_dir(&preset_dir);
    let saved = service
        .preset_save(PresetSaveRequest {
            name: "Contract Preset".to_owned(),
            description: Some("contract golden".to_owned()),
            snapshot_id: None,
        })
        .expect("preset save response");
    check_normalized_contract("preset_save", &to_value(&saved));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn compare_contract_matches_golden() {
    let service = StudioService::new();
    let comparison = service
        .compare(CompareRequest {
            base: CompareSourceRequest {
                preset_id: None,
                snapshot_id: None,
                current: Some(true),
            },
            target: CompareSourceRequest {
                preset_id: None,
                snapshot_id: None,
                current: Some(true),
            },
        })
        .expect("compare response");
    check_normalized_contract("compare", &to_value(&comparison));
}

#[test]
fn plan_apply_contract_matches_golden() {
    let preset_dir = unique_temp_dir("plan-apply");
    let service = StudioService::with_preset_dir(&preset_dir);
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("plan apply response");
    check_normalized_contract("plan_apply", &to_value(&plan));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn execute_plan_contract_matches_golden() {
    let preset_dir = unique_temp_dir("execute-plan");
    let service = StudioService::with_preset_dir(&preset_dir);
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("plan apply response");
    let result = service
        .execute_plan(execute_request(&plan.plan_id))
        .expect("execute plan response");
    check_normalized_contract("execute_plan", &to_value(&result));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn verify_state_contract_matches_golden() {
    let preset_dir = unique_temp_dir("verify-state");
    let service = StudioService::with_preset_dir(&preset_dir);
    let snapshot = service.snapshot_capture().expect("snapshot response");
    let verified = service
        .verify_state(VerifyStateRequest {
            snapshot_id: Some(snapshot.snapshot_id),
            plan_id: None,
        })
        .expect("verify state response");
    check_normalized_contract("verify_state", &to_value(&verified));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn confirmation_required_error_contract_matches_golden() {
    let preset_dir = unique_temp_dir("confirm-required");
    let service = StudioService::with_preset_dir(&preset_dir);
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("plan apply response");
    let error = service
        .execute_plan(ExecutePlanRequest {
            plan_id: plan.plan_id,
            confirm_plan_id: None,
        })
        .expect_err("missing confirmation must fail");
    check_contract("error_confirmation_required", &to_value(&error));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn stale_plan_error_contract_matches_golden() {
    let preset_dir = unique_temp_dir("stale-plan");
    let service = StudioService::with_preset_dir(&preset_dir);
    let plan_a = service.plan_apply(h3_gain_request(593)).expect("plan A");
    let plan_b = service.plan_apply(h3_gain_request(591)).expect("plan B");
    service
        .execute_plan(execute_request(&plan_b.plan_id))
        .expect("execute plan B");
    let error = service
        .execute_plan(execute_request(&plan_a.plan_id))
        .expect_err("stale plan must fail");
    check_contract("error_stale_plan", &to_value(&error));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn preset_list_and_delete_contracts_match_goldens() {
    let preset_dir = unique_temp_dir("preset-list");
    let service = StudioService::with_preset_dir(&preset_dir);
    let saved = service
        .preset_save(PresetSaveRequest {
            name: "Listed Preset".to_owned(),
            description: None,
            snapshot_id: None,
        })
        .expect("preset save response");
    let list = service.presets_list().expect("preset list response");
    check_normalized_contract("preset_list", &to_value(&list));
    let deleted = service
        .preset_delete(zac_studio_lib::dto_ops::PresetIdRequest {
            preset_id: saved.preset.preset_id,
        })
        .expect("preset delete response");
    check_normalized_contract("preset_delete", &to_value(&deleted));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn plan_restore_contract_matches_golden() {
    let preset_dir = unique_temp_dir("plan-restore");
    let service = StudioService::with_preset_dir(&preset_dir);
    let apply_plan = service
        .plan_apply(h3_gain_request(593))
        .expect("apply plan");
    let applied = service
        .execute_plan(execute_request(&apply_plan.plan_id))
        .expect("apply execute");
    let restore = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: applied.backup_snapshot_id,
        })
        .expect("restore plan");
    check_normalized_contract("plan_restore", &to_value(&restore));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn confirmation_mismatch_error_contract_matches_golden() {
    let preset_dir = unique_temp_dir("confirm-mismatch");
    let service = StudioService::with_preset_dir(&preset_dir);
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("apply plan");
    let error = service
        .execute_plan(ExecutePlanRequest {
            plan_id: plan.plan_id,
            confirm_plan_id: Some("wrong-confirmation".to_owned()),
        })
        .expect_err("mismatched confirmation must fail");
    check_contract("error_confirmation_mismatch", &to_value(&error));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn policy_rejected_error_contract_matches_golden() {
    let preset_dir = unique_temp_dir("policy-rejected");
    let service = StudioService::with_preset_dir(&preset_dir);
    let error = service
        .plan_apply(ApplyPlanRequest {
            channel: "H3".to_owned(),
            changes: ChangeSetRequest {
                peq_bands: Some(vec![PeqBandChangeRequest {
                    band: 17,
                    freq_hz: None,
                    gain_raw: Some(1201),
                    bandwidth_raw: None,
                }]),
                routing_lanes: None,
                crossover: None,
                time_alignment: None,
            },
        })
        .expect_err("out-of-policy change must fail");
    check_contract("error_policy_rejected", &to_value(&error));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn invalid_request_error_contract_matches_golden() {
    let result = zac_studio_lib::commands::parse_request::<ApplyPlanRequest>(
        "studio_plan_apply",
        serde_json::json!({
            "channel": "H1",
            "changes": {"arbitraryBytes": [1, 2, 3]}
        }),
    );
    let error = result.expect_err("unknown fields must be rejected");
    check_contract("error_invalid_request", &to_value(&error));
}

#[test]
fn diagnostics_trace_contract_matches_golden() {
    let preset_dir = unique_temp_dir("diagnostics-trace");
    let service = StudioService::with_preset_dir(&preset_dir);
    service.connection().expect("connection");
    service.read_channel("H1").expect("read H1");
    let trace = service.diagnostics_trace();
    check_contract("diagnostics_trace", &to_value(&trace));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn diagnostics_export_contract_matches_golden() {
    let preset_dir = unique_temp_dir("diagnostics-export");
    let service = StudioService::with_preset_dir(&preset_dir);
    let export = service.diagnostics_export();
    check_contract("diagnostics_export", &to_value(&export));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn preset_load_snapshot_contract_matches_golden() {
    let preset_dir = unique_temp_dir("preset-load-snapshot");
    let service = StudioService::with_preset_dir(&preset_dir);
    let saved = service
        .preset_save(PresetSaveRequest {
            name: "Loaded Contract Preset".to_owned(),
            description: Some("contract golden".to_owned()),
            snapshot_id: None,
        })
        .expect("preset save response");
    let loaded = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: saved.preset.preset_id,
        })
        .expect("preset load snapshot response");
    check_normalized_contract("preset_load_snapshot", &to_value(&loaded));
    let _ = fs::remove_dir_all(&preset_dir);
}

#[test]
fn corrupted_preset_error_contract_matches_golden() {
    let preset_dir = unique_temp_dir("preset-corrupted");
    fs::create_dir_all(&preset_dir).expect("create preset dir");
    fs::write(preset_dir.join("badpreset.json"), b"{not-json").expect("write corrupt");
    let service = StudioService::with_preset_dir(&preset_dir);
    let error = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: "badpreset".to_owned(),
        })
        .expect_err("corrupt preset must be rejected");
    check_contract("error_preset_corrupted", &to_value(&error));
    let _ = fs::remove_dir_all(&preset_dir);
}
