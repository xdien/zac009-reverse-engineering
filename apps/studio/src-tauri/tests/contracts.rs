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

fn normalize_analysis_floats(value: &mut Value) {
    match value {
        Value::Number(number) => {
            if let Some(float) = number.as_f64()
                && float.is_finite()
            {
                let rounded = (float * 1.0e9).round() / 1.0e9;
                if let Some(number) = serde_json::Number::from_f64(rounded) {
                    *value = Value::Number(number);
                }
            }
        }
        Value::Object(map) => {
            for child in map.values_mut() {
                normalize_analysis_floats(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                normalize_analysis_floats(item);
            }
        }
        _ => {}
    }
}

fn check_analysis_contract(name: &str, actual: &Value) {
    let mut normalized = actual.clone();
    normalize_analysis_floats(&mut normalized);
    check_contract(name, &normalized);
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

// ---------------------------------------------------------------------------
// P4-04a analysis/measurement bridge contract goldens
// ---------------------------------------------------------------------------

const CSV_RESPONSE: &str = "# source: synthetic-contract\n# sample_rate_hz: 48000\nfrequency_hz,magnitude_db\n100,0.5\n200,1.0\n400,2.0\n800,3.5\n1600,2.5\n3200,1.0\n6400,0.3\n10000,0.0\n";

fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        out.push(ALPHABET[(b0 >> 2) as usize] as char);
        out.push(ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn wav_chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn pcm16_mono_wav(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    let channels: u16 = 1;
    let bits: u16 = 16;
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1_u16.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&sample_rate.to_le_bytes());
    fmt.extend_from_slice(&byte_rate.to_le_bytes());
    fmt.extend_from_slice(&block_align.to_le_bytes());
    fmt.extend_from_slice(&bits.to_le_bytes());
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    body.extend_from_slice(&wav_chunk(b"fmt ", &fmt));
    body.extend_from_slice(&wav_chunk(b"data", &data));
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn delta_pcm16(len: usize, index: usize, amplitude: i16) -> Vec<i16> {
    let mut out = vec![0_i16; len];
    if index < len {
        out[index] = amplitude;
    }
    out
}

fn import_csv_contract(service: &StudioService, source_name: &str) -> String {
    let response = service
        .measurement_import_csv(zac_studio_lib::measurements::MeasurementImportCsvRequest {
            content: CSV_RESPONSE.to_owned(),
            source_name: Some(source_name.to_owned()),
            channel_label: Some("H1".to_owned()),
        })
        .expect("csv import");
    response.measurement.measurement_id
}

fn import_wav_contract(service: &StudioService, samples: &[i16], source_name: &str) -> String {
    let bytes = pcm16_mono_wav(48_000, samples);
    let response = service
        .measurement_import_wav(zac_studio_lib::measurements::MeasurementImportWavRequest {
            content_base64: encode_base64(&bytes),
            recording_kind: zac_studio_lib::measurements::RecordingKind::ImpulseResponse,
            source_name: Some(source_name.to_owned()),
            channel_label: Some("REF".to_owned()),
        })
        .expect("wav import");
    response.measurement.measurement_id
}

fn auto_eq_contract_request(measurement_id: &str, clipping: bool) -> serde_json::Value {
    serde_json::json!({
        "channelLabel": "H1",
        "sampleRateHz": 48000.0,
        "measurementIds": [measurement_id],
        "positionAveraging": "arithmetic_db",
        "measurementFlags": {
            "calibratedSpl": false,
            "calibrationValidated": false,
            "phoneMic": false,
            "clippingDetected": clipping,
            "lowSnrOrNoiseFloorFailure": false
        },
        "target": {
            "source": "user_edited",
            "label": "flat-target",
            "curve": "control_points",
            "frequenciesHz": [100.0, 1000.0, 10000.0],
            "valuesDb": [0.0, 0.0, 0.0]
        },
        "gridHz": [100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 10000.0],
        "constraints": {"maxBoostDb": 6.0, "maxCutDb": 12.0, "maxFilterCount": 4}
    })
}

fn acoustic_contract_request(
    reference_id: &str,
    channels: serde_json::Value,
    valid: bool,
) -> serde_json::Value {
    let calibration = if valid {
        serde_json::json!({
            "loopbackCalibrated": true,
            "loopbackLatencyMs": 0.5,
            "referenceValidated": true,
            "commonClockSession": true,
            "sequentialCapture": false,
            "sequentialDriftBoundMs": null,
            "latencyUncertaintyMs": 0.1,
            "bluetoothPath": false
        })
    } else {
        serde_json::json!({
            "loopbackCalibrated": false,
            "loopbackLatencyMs": null,
            "referenceValidated": false,
            "commonClockSession": false,
            "sequentialCapture": false,
            "sequentialDriftBoundMs": null,
            "latencyUncertaintyMs": null,
            "bluetoothPath": false
        })
    };
    serde_json::json!({
        "referenceMeasurementId": reference_id,
        "channels": channels,
        "calibration": calibration,
        "validation": {
            "clippingDetected": false,
            "lowSnrOrNoiseFloorFailure": false,
            "referenceUnreliable": false,
            "sampleRateMismatchFlagged": false
        }
    })
}

#[test]
fn measurement_import_list_preview_delete_contracts_match_goldens() {
    let service = StudioService::new();
    let csv_import = service
        .measurement_import_csv(zac_studio_lib::measurements::MeasurementImportCsvRequest {
            content: CSV_RESPONSE.to_owned(),
            source_name: Some("contract-response.csv".to_owned()),
            channel_label: Some("H1".to_owned()),
        })
        .expect("csv import");
    check_analysis_contract("measurement_import_csv", &to_value(&csv_import));
    let csv_id = csv_import.measurement.measurement_id.clone();

    let wav_response = service
        .measurement_import_wav(zac_studio_lib::measurements::MeasurementImportWavRequest {
            content_base64: encode_base64(&pcm16_mono_wav(48_000, &delta_pcm16(128, 64, 32_767))),
            recording_kind: zac_studio_lib::measurements::RecordingKind::ImpulseResponse,
            source_name: Some("contract-impulse.wav".to_owned()),
            channel_label: Some("REF".to_owned()),
        })
        .expect("wav import");
    check_analysis_contract("measurement_import_wav", &to_value(&wav_response));
    let wav_id = wav_response.measurement.measurement_id.clone();

    let list = service.measurement_list();
    check_analysis_contract("measurement_list", &to_value(&list));

    let csv_preview = service
        .measurement_preview(zac_studio_lib::measurements::MeasurementIdRequest {
            measurement_id: csv_id,
        })
        .expect("preview csv");
    check_analysis_contract("measurement_preview_csv", &to_value(&csv_preview));

    let wav_preview = service
        .measurement_preview(zac_studio_lib::measurements::MeasurementIdRequest {
            measurement_id: wav_id,
        })
        .expect("preview wav");
    check_analysis_contract("measurement_preview_wav", &to_value(&wav_preview));

    let deleted = service
        .measurement_delete(zac_studio_lib::measurements::MeasurementIdRequest {
            measurement_id: "m1".to_owned(),
        })
        .expect("delete");
    check_analysis_contract("measurement_delete", &to_value(&deleted));

    let error_not_found = service
        .measurement_preview(zac_studio_lib::measurements::MeasurementIdRequest {
            measurement_id: "m999".to_owned(),
        })
        .expect_err("not found");
    check_analysis_contract("error_measurement_not_found", &to_value(&error_not_found));

    let error_invalid_id = service
        .measurement_preview(zac_studio_lib::measurements::MeasurementIdRequest {
            measurement_id: "../m1".to_owned(),
        })
        .expect_err("invalid id");
    check_analysis_contract("error_invalid_measurement_id", &to_value(&error_invalid_id));
}

#[test]
fn measurement_import_error_contracts_match_goldens() {
    let service = StudioService::new();
    let csv_error = service
        .measurement_import_csv(zac_studio_lib::measurements::MeasurementImportCsvRequest {
            content: "frequency_hz,magnitude_db\n100,NaN\n".to_owned(),
            source_name: None,
            channel_label: None,
        })
        .expect_err("csv malformed");
    check_contract(
        "error_measurement_import_rejected_csv",
        &to_value(&csv_error),
    );
    let wav_error = service
        .measurement_import_wav(zac_studio_lib::measurements::MeasurementImportWavRequest {
            content_base64: "AAAA".to_owned(),
            recording_kind: zac_studio_lib::measurements::RecordingKind::ImpulseResponse,
            source_name: None,
            channel_label: None,
        })
        .expect_err("wav truncated");
    check_contract(
        "error_measurement_import_rejected_wav",
        &to_value(&wav_error),
    );
}

#[test]
fn auto_eq_proposal_and_refusal_contracts_match_goldens() {
    let service = StudioService::new();
    let id = import_csv_contract(&service, "contract-response.csv");
    let proposal = service
        .auto_eq_propose(
            serde_json::from_value(auto_eq_contract_request(&id, false)).expect("request"),
        )
        .expect("auto eq proposal");
    check_analysis_contract("auto_eq_proposal", &to_value(&proposal));

    let refusal = service
        .auto_eq_propose(
            serde_json::from_value(auto_eq_contract_request(&id, true)).expect("request"),
        )
        .expect("auto eq refusal");
    check_analysis_contract("auto_eq_refusal", &to_value(&refusal));

    let wav_id = import_wav_contract(
        &service,
        &delta_pcm16(128, 64, 32_767),
        "contract-impulse.wav",
    );
    let incompatible = service
        .auto_eq_propose(
            serde_json::from_value(auto_eq_contract_request(&wav_id, false)).expect("request"),
        )
        .expect_err("wav incompatible");
    check_analysis_contract("error_incompatible_measurement", &to_value(&incompatible));

    let empty = service
        .auto_eq_propose(
            serde_json::from_value(serde_json::json!({
                "channelLabel": "H1",
                "sampleRateHz": 48000.0,
                "measurementIds": [],
                "target": {
                    "source": "global",
                    "curve": "per_grid",
                    "valuesDb": [0.0, 0.0, 0.0, 0.0]
                },
                "gridHz": [100.0, 200.0, 400.0, 800.0]
            }))
            .expect("request"),
        )
        .expect_err("empty ids");
    check_analysis_contract("error_invalid_analysis_request", &to_value(&empty));
}

#[test]
fn manual_ta_proposal_and_refusal_contracts_match_goldens() {
    let service = StudioService::new();
    let proposal = service
        .auto_ta_manual(
            serde_json::from_value(serde_json::json!({
                "channels": [
                    {"channel": "H1", "distance": 300.0},
                    {"channel": "H2", "distance": 100.0}
                ],
                "distanceUnit": "cm",
                "displayUnit": "ms",
                "temperatureC": 20.0,
                "encodingModel": "core48k"
            }))
            .expect("request"),
        )
        .expect("manual proposal");
    check_analysis_contract("auto_ta_manual_proposal", &to_value(&proposal));

    let refusal = service
        .auto_ta_manual(
            serde_json::from_value(serde_json::json!({
                "channels": [{"channel": "H1", "distance": null}],
                "distanceUnit": "cm"
            }))
            .expect("request"),
        )
        .expect("manual refusal");
    check_analysis_contract("auto_ta_manual_refusal", &to_value(&refusal));
}

#[test]
fn acoustic_ta_proposal_and_refusal_contracts_match_goldens() {
    let service = StudioService::new();
    let reference_id =
        import_wav_contract(&service, &delta_pcm16(128, 64, 32_767), "contract-ref.wav");
    let speaker_id =
        import_wav_contract(&service, &delta_pcm16(128, 59, 26_214), "contract-spk.wav");
    let channels = serde_json::json!([
        {"label": "REF", "measurementIds": [reference_id], "declaredSnrDb": null},
        {"label": "SPK", "measurementIds": [speaker_id], "declaredSnrDb": null}
    ]);
    let proposal = service
        .auto_ta_acoustic(
            serde_json::from_value(acoustic_contract_request(
                &reference_id,
                channels.clone(),
                true,
            ))
            .expect("request"),
        )
        .expect("acoustic proposal");
    check_analysis_contract("auto_ta_acoustic_proposal", &to_value(&proposal));

    let refusal = service
        .auto_ta_acoustic(
            serde_json::from_value(acoustic_contract_request(&reference_id, channels, false))
                .expect("request"),
        )
        .expect("acoustic refusal");
    check_analysis_contract("auto_ta_acoustic_refusal", &to_value(&refusal));
}

#[test]
fn auto_eq_calibration_claim_contract_rejects_without_payload_echo() {
    let service = StudioService::new();
    let id = import_csv_contract(&service, "contract-calibration.csv");
    let mut request = auto_eq_contract_request(&id, false);
    request["measurementFlags"]["calibratedSpl"] = serde_json::json!(true);
    request["measurementFlags"]["calibrationValidated"] = serde_json::json!(true);
    let error = service
        .auto_eq_propose(serde_json::from_value(request).expect("request"))
        .expect_err("Studio must reject calibration claims");
    let value = to_value(&error);
    assert_eq!(value["code"], "calibration_validation_unsupported");
    assert_eq!(
        value["details"]["unsupported"],
        "CalibrationValidationUnsupported"
    );
    let rendered = serde_json::to_string(&value).expect("serialize");
    assert!(!rendered.contains("/home/"));
    assert!(!rendered.contains("calibratedSpl"));
    assert!(!rendered.contains("calibrationValidated"));
    assert!(!rendered.contains("measurementFlags"));
}
