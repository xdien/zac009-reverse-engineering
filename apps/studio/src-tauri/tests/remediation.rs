//! Backend remediation tests for P3-07: M4 diagnostics trace/export, M5
//! persisted preset -> snapshot registry restore path, M6 restore edge
//! branches, M7 embedded fixtures and L2/L4 hardening.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use zac_studio_lib::diagnostics::sanitize_diagnostic_text;
use zac_studio_lib::dto_ops::{
    ApplyPlanRequest, ChangeSetRequest, ExecutePlanRequest, PeqBandChangeRequest,
    PlanRestoreRequest, PresetIdRequest, PresetSaveRequest, VerifyStateRequest,
};
use zac_studio_lib::mapping::{decode_hex, hex};
use zac_studio_lib::preset_store::PresetStore;
use zac_studio_lib::service::StudioService;
use zac009_simulator::{FaultKind, FaultParams, FaultTarget, sha256_hex};

static UNIQUE: AtomicU64 = AtomicU64::new(1);

const BANK03_SHA256: &str = "52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517";
const BANK04_SHA256: &str = "f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72";

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let counter = UNIQUE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "zac-studio-remediation-{tag}-{}-{nanos}-{counter}",
        std::process::id()
    ))
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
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

fn confirm(plan_id: &str) -> ExecutePlanRequest {
    ExecutePlanRequest {
        plan_id: plan_id.to_owned(),
        confirm_plan_id: Some(plan_id.to_owned()),
    }
}

fn edit_preset_json(preset_dir: &Path, preset_id: &str, edit: impl FnOnce(&mut Value)) {
    let path = preset_dir.join(format!("{preset_id}.json"));
    let mut value: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read preset")).expect("json");
    edit(&mut value);
    fs::write(&path, serde_json::to_string_pretty(&value).expect("json")).expect("write preset");
}

fn rewrite_preset_bank03(preset_dir: &Path, preset_id: &str, bank03: &[u8]) {
    let path = preset_dir.join(format!("{preset_id}.json"));
    let mut value: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read preset")).expect("json");
    let mut blocks = Vec::new();
    for block in 0..5_usize {
        let bytes = &bank03[block * 288..block * 288 + 288];
        blocks.push(json!({
            "block": block,
            "size": 288,
            "sha256": sha256_hex(bytes),
            "rawHex": hex(bytes),
        }));
    }
    value["snapshot"]["bank03"]["size"] = json!(1440);
    value["snapshot"]["bank03"]["sha256"] = json!(sha256_hex(bank03));
    value["snapshot"]["bank03"]["blocks"] = Value::Array(blocks);
    fs::write(&path, serde_json::to_string_pretty(&value).expect("json")).expect("write preset");
}

fn bank_bytes_from_preset(preset_dir: &Path, preset_id: &str, bank: &str) -> Vec<u8> {
    let path = preset_dir.join(format!("{preset_id}.json"));
    let value: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read preset")).expect("json");
    let blocks = value["snapshot"][bank]["blocks"]
        .as_array()
        .expect("blocks");
    let mut bytes = Vec::new();
    for block in blocks {
        bytes.extend(decode_hex(block["rawHex"].as_str().expect("rawHex")).expect("valid hex"));
    }
    bytes
}

#[test]
fn embedded_default_fixtures_load_without_checkout_path() {
    // Default service loads compile-time embedded copies of export-01 bytes,
    // still validated against manifest SHA-256/geometry.
    let service = StudioService::new();
    let connection = service.connection().expect("embedded connection");
    assert_eq!(connection.fixture_source, "default-export-01");
    assert_eq!(connection.fixtures.len(), 2);
    assert_eq!(
        connection.fixtures[0].name,
        "python-zac009/export-01/bank-03.bin"
    );
    assert_eq!(connection.fixtures[0].sha256, BANK03_SHA256);
    assert_eq!(connection.fixtures[0].expected_sha256, BANK03_SHA256);
    assert_eq!(connection.fixtures[0].size, 1440);
    assert_eq!(
        connection.fixtures[1].name,
        "python-zac009/export-01/bank-04.bin"
    );
    assert_eq!(connection.fixtures[1].sha256, BANK04_SHA256);
    assert_eq!(connection.fixtures[1].expected_sha256, BANK04_SHA256);
    assert_eq!(connection.fixtures[1].size, 2960);
    assert!(connection.device.read_only);
    assert_eq!(connection.device.firmware, "MLPH-EV1.03");

    let snapshot = service.snapshot_capture().expect("embedded snapshot");
    assert_eq!(snapshot.fixture_source, "default-export-01");
    assert_eq!(snapshot.digests.bank03_sha256, BANK03_SHA256);
    assert_eq!(snapshot.digests.bank04_sha256, BANK04_SHA256);
    assert_eq!(snapshot.bank03.size, 1440);
    assert_eq!(snapshot.bank04.size, 2960);

    // Deterministic known-value check: fresh state applies/restores identically.
    let before = service.snapshot_capture().expect("before");
    let plan = service.plan_apply(h3_gain_request(593)).expect("plan");
    let applied = service.execute_plan(confirm(&plan.plan_id)).expect("apply");
    assert!(applied.ok);
    let restore = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: before.snapshot_id.clone(),
        })
        .expect("restore plan");
    let restored = service
        .execute_restore(confirm(&restore.plan_id))
        .expect("restore execute");
    assert!(restored.ok);
    let after = service.snapshot_capture().expect("after");
    assert_eq!(after.snapshot_id, before.snapshot_id);
}

fn save_changed_preset(service: &StudioService, name: &str) -> String {
    let plan = service.plan_apply(h3_gain_request(593)).expect("plan");
    let applied = service.execute_plan(confirm(&plan.plan_id)).expect("apply");
    assert!(applied.ok);
    service
        .preset_save(PresetSaveRequest {
            name: name.to_owned(),
            description: Some("persisted across sessions".to_owned()),
            snapshot_id: None,
        })
        .expect("save preset")
        .preset
        .preset_id
}

#[test]
fn preset_load_snapshot_restore_flow_after_service_restart_and_zero_write() {
    let preset_dir = unique_temp_dir("m5-restart");
    let (preset_id, source_snapshot_id) = {
        let first = StudioService::with_preset_dir(&preset_dir);
        let snapshot = first.snapshot_capture().expect("snapshot");
        let plan = first.plan_apply(h3_gain_request(593)).expect("plan");
        let applied = first.execute_plan(confirm(&plan.plan_id)).expect("apply");
        assert!(applied.ok);
        // Save the post-apply state as an immutable preset.
        let saved = first
            .preset_save(PresetSaveRequest {
                name: "Persisted Changed".to_owned(),
                description: None,
                snapshot_id: None,
            })
            .expect("save changed preset");
        let preset = saved.preset;
        assert_ne!(preset.source_snapshot_id, snapshot.snapshot_id);
        (preset.preset_id, preset.source_snapshot_id)
    };

    // New service instance = app restart. Fresh simulator starts at fixture state.
    let restarted = StudioService::with_preset_dir(&preset_dir);
    let counts_before = restarted.simulator_frame_counts().expect("counts");
    let before_load_trace = restarted.diagnostics_trace();
    assert_eq!(
        before_load_trace.a1_frames_total, 0,
        "fresh session has zero A1 frames"
    );

    // The old-session source snapshot id is not in the new in-memory registry.
    let missing = restarted
        .plan_restore(PlanRestoreRequest {
            snapshot_id: source_snapshot_id.clone(),
        })
        .expect_err("old-session snapshot must not resolve before load");
    assert_eq!(missing.code, "snapshot_not_found");

    // Explicit zero-write preset -> snapshot registry load.
    let loaded = restarted
        .preset_load_snapshot(PresetIdRequest {
            preset_id: preset_id.clone(),
        })
        .expect("load preset snapshot");
    assert!(loaded.ok);
    assert!(loaded.simulated);
    assert_eq!(loaded.transport, "simulator");
    assert!(loaded.local_library_operation);
    assert!(!loaded.device_write);
    assert!(loaded.loaded_from_preset);
    assert_eq!(loaded.preset_id, preset_id);
    assert_eq!(loaded.metadata.preset_id, preset_id);
    assert_eq!(loaded.metadata.name, "Persisted Changed");
    assert_eq!(loaded.metadata.version, 1);
    assert_eq!(loaded.metadata.identity.identity, "0483:5750");
    assert_eq!(loaded.metadata.identity.firmware, "MLPH-EV1.03");
    assert_eq!(loaded.metadata.identity.mode, None);
    assert_eq!(loaded.metadata.identity.mode_status, "unknown");
    assert_eq!(loaded.metadata.source_snapshot_id, source_snapshot_id);
    assert!(loaded.snapshot_id.starts_with("snap_"));
    assert_eq!(loaded.snapshot_id, source_snapshot_id);
    assert_eq!(
        restarted.simulator_frame_counts().expect("counts"),
        counts_before,
        "loading a preset snapshot performs zero simulator reads/writes"
    );
    assert!(!loaded.warnings.is_empty());
    assert!(!loaded.limitations.is_empty());
    assert!(!loaded.verification.persisted_verified);
    assert!(!loaded.verification.dsp_audio_effect_verified);
    assert!(!loaded.verification.hardware_validated);
    let serialized = serde_json::to_string(&loaded).expect("serialize");
    assert!(!serialized.contains(preset_dir.to_string_lossy().as_ref()));
    assert!(!serialized.contains("/home/"));

    // Loading the identical preset again deterministically reuses the entry.
    let loaded_again = restarted
        .preset_load_snapshot(PresetIdRequest {
            preset_id: preset_id.clone(),
        })
        .expect("load same preset again");
    assert_eq!(loaded_again.snapshot_id, loaded.snapshot_id);
    assert!(
        loaded_again
            .warnings
            .iter()
            .any(|warning| warning.contains("already present"))
    );
    assert_eq!(
        restarted.simulator_frame_counts().expect("counts"),
        counts_before
    );

    // Dry-run restore plan is approved (bytes differ from fresh simulator state).
    let plan = restarted
        .plan_restore(PlanRestoreRequest {
            snapshot_id: loaded.snapshot_id.clone(),
        })
        .expect("restore plan");
    assert!(plan.ok);
    assert_eq!(plan.plan_kind, "restore");
    assert!(plan.plan_id.starts_with("restore_"));
    assert!(plan.approved_to_apply);
    assert_eq!(plan.write_count, 1);
    assert_eq!(plan.a1_frames, 0);
    assert!(!plan.writes_performed);
    assert_eq!(
        plan.source_snapshot_id.as_deref(),
        Some(loaded.snapshot_id.as_str())
    );
    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.contains("loaded from local preset"))
    );
    assert_eq!(
        restarted.simulator_frame_counts().expect("counts").0,
        counts_before.0,
        "dry-run restore planning sends zero A1 frames"
    );

    // Explicit confirmation + restore execution (separate command).
    let restored = restarted
        .execute_restore(confirm(&plan.plan_id))
        .expect("execute restore");
    assert!(restored.ok);
    assert_eq!(restored.result, "restored");
    assert_eq!(restored.writes_attempted, 1);
    assert!(restored.writes_performed);
    assert_eq!(restored.a1_frames, 1);
    assert!(restored.state_mutated);
    assert_eq!(restored.records[0].status, "readback_matched");
    assert!(restored.records[0].ack_received);
    assert!(restored.records[0].readback_matches);
    assert!(restored.readback_verification.performed);
    assert!(restored.readback_verification.matches);
    assert!(restored.failure.is_none());
    assert_eq!(
        restored.warnings[0],
        "Simulator restore mutates only in-memory live RAM; EEPROM persistence and DSP audio effect are not verified."
    );
    assert!(!restored.verification.persisted_verified);
    // Backup snapshot captured before restore is the fresh simulator state.
    assert!(
        restarted
            .verify_state(VerifyStateRequest {
                snapshot_id: Some(loaded.snapshot_id.clone()),
                plan_id: None,
            })
            .expect("verify restored")
            .matched
    );
    let backup_verify = restarted
        .verify_state(VerifyStateRequest {
            snapshot_id: Some(restored.backup_snapshot_id.clone()),
            plan_id: None,
        })
        .expect("verify backup");
    assert!(!backup_verify.matched);
    assert_eq!(backup_verify.diffs.len(), 1);
    assert_eq!(backup_verify.diffs[0].block, 2);
    assert_eq!(backup_verify.diffs[0].record, 17);
    cleanup(&preset_dir);
}

fn save_preset_from_current(service: &StudioService, name: &str) -> String {
    service
        .preset_save(PresetSaveRequest {
            name: name.to_owned(),
            description: None,
            snapshot_id: None,
        })
        .expect("save preset")
        .preset
        .preset_id
}

#[test]
fn preset_load_snapshot_rejects_corruption_unknown_and_traversal() {
    let preset_dir = unique_temp_dir("m5-errors");
    let service = StudioService::with_preset_dir(&preset_dir);
    let valid = save_preset_from_current(&service, "Valid");

    let invalid = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: "../escape".to_owned(),
        })
        .expect_err("traversal rejected");
    assert_eq!(invalid.code, "invalid_preset_id");
    assert_eq!(
        service
            .preset_load_snapshot(PresetIdRequest {
                preset_id: String::new()
            })
            .expect_err("empty rejected")
            .code,
        "invalid_preset_id"
    );
    let unknown = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: "unknown_preset".to_owned(),
        })
        .expect_err("unknown rejected");
    assert_eq!(unknown.code, "preset_not_found");
    for error in [&invalid, &unknown] {
        let text = serde_json::to_string(error).expect("json");
        assert!(!text.contains(preset_dir.to_string_lossy().as_ref()));
    }

    // Corrupt JSON.
    fs::write(preset_dir.join("brokenjson.json"), b"{not json").expect("write");
    let corrupt = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: "brokenjson".to_owned(),
        })
        .expect_err("corrupt json");
    assert_eq!(corrupt.code, "preset_corrupted");
    assert_eq!(
        corrupt.details.as_ref().expect("details")["reason"],
        json!("invalid_json")
    );

    // Unknown top-level field is rejected by strict preset schema.
    let unknown_field_id = save_preset_from_current(&service, "Unknown Field");
    edit_preset_json(&preset_dir, &unknown_field_id, |value| {
        value["injectedPath"] = json!("/tmp/evil");
    });
    let unknown_field = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: unknown_field_id.clone(),
        })
        .expect_err("unknown field rejected");
    assert_eq!(unknown_field.code, "preset_corrupted");
    assert_eq!(
        unknown_field.details.as_ref().expect("details")["reason"],
        json!("invalid_json")
    );

    // Unknown nested field in snapshot bank is also rejected.
    let nested_unknown_id = save_preset_from_current(&service, "Nested Unknown");
    edit_preset_json(&preset_dir, &nested_unknown_id, |value| {
        value["snapshot"]["bank04"]["blocks"][0]["extra"] = json!(1);
    });
    let nested_unknown = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: nested_unknown_id,
        })
        .expect_err("nested unknown field rejected");
    assert_eq!(nested_unknown.code, "preset_corrupted");

    // Tampered raw bytes without matching hashes are rejected.
    let tampered_id = save_preset_from_current(&service, "Tampered Hash");
    let mut bank04 = bank_bytes_from_preset(&preset_dir, &tampered_id, "bank04");
    bank04[0] ^= 0xFF;
    edit_preset_json(&preset_dir, &tampered_id, |value| {
        // Invalid raw geome with mismatching hash.
        value["snapshot"]["bank04"]["blocks"][0]["rawHex"] = json!(hex(&bank04[..296]));
    });
    let tampered = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: tampered_id,
        })
        .expect_err("hash mismatch rejected");
    assert_eq!(tampered.code, "preset_corrupted");
    assert_eq!(
        tampered.details.as_ref().expect("details")["reason"],
        json!("block_sha256_mismatch")
    );

    // Unsupported protocol version.
    let protocol_id = save_preset_from_current(&service, "Protocol");
    edit_preset_json(&preset_dir, &protocol_id, |value| {
        value["protocolVersion"] = json!(99);
    });
    let protocol = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: protocol_id,
        })
        .expect_err("protocol mismatch rejected");
    assert_eq!(protocol.code, "preset_corrupted");
    assert_eq!(
        protocol.details.as_ref().expect("details")["reason"],
        json!("unsupported_protocol_version")
    );

    let _ = valid;
    cleanup(&preset_dir);
}

#[test]
fn preset_load_snapshot_redecodes_stale_typed_fields_and_warns_on_metadata_binding() {
    let preset_dir = unique_temp_dir("m5-l4-integrity");
    let service = StudioService::with_preset_dir(&preset_dir);
    let preset_id = save_preset_from_current(&service, "Integrity");

    edit_preset_json(&preset_dir, &preset_id, |value| {
        // Tamper a typed summary and identity metadata; raw bytes untouched.
        value["typedFields"]["channels"][2]["output"]["gain"]["raw"] = json!(123);
        value["identity"]["firmware"] = json!("MLPH-EV9.99");
        value["identity"]["identity"] = json!("1234:5678");
        value["identity"]["serial"] = json!("NOT-THE-SIMULATOR");
    });

    let get = service
        .preset_get(PresetIdRequest {
            preset_id: preset_id.clone(),
        })
        .expect("get re-decodes stale typed fields");
    assert!(
        get.warnings
            .iter()
            .any(|warning| warning.contains("typed fields were inconsistent"))
    );
    assert!(
        get.warnings
            .iter()
            .any(|warning| warning.contains("sourceSnapshotId does not match"))
    );
    // Typed summary was re-decoded from raw bytes, not trusted from file.
    assert_ne!(get.preset.typed_fields.channels[2].output.gain.raw, 123);
    assert_eq!(get.preset.typed_fields.channels[2].output.gain.raw, 600);

    let loaded = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: preset_id.clone(),
        })
        .expect("load tampered metadata succeeds with warnings");
    assert!(
        loaded
            .warnings
            .iter()
            .any(|warning| warning.contains("sourceSnapshotId does not match"))
    );
    assert!(
        loaded
            .warnings
            .iter()
            .any(|warning| warning.contains("recomputed from verified preset content"))
    );
    assert_eq!(loaded.metadata.identity.firmware, "MLPH-EV9.99");
    assert_eq!(loaded.metadata.identity.identity, "1234:5678");
    assert_ne!(
        loaded.snapshot_id, loaded.metadata.source_snapshot_id,
        "recomputed id differs from edited recorded sourceSnapshotId"
    );
    assert_eq!(
        loaded.snapshot_id,
        format!("snap_{}", loaded.metadata.snapshot_digest)
    );

    // Compare also surfaces preset integrity warnings and metadata mismatch.
    let comparison = service
        .compare(zac_studio_lib::dto_ops::CompareRequest {
            base: zac_studio_lib::dto_ops::CompareSourceRequest {
                preset_id: Some(preset_id),
                snapshot_id: None,
                current: None,
            },
            target: zac_studio_lib::dto_ops::CompareSourceRequest {
                preset_id: None,
                snapshot_id: None,
                current: Some(true),
            },
        })
        .expect("compare edited preset");
    assert!(
        comparison
            .metadata_warnings
            .iter()
            .any(|warning| warning.contains("sourceSnapshotId does not match"))
    );
    assert!(
        comparison
            .metadata_warnings
            .iter()
            .any(|warning| warning.contains("identity"))
    );
    cleanup(&preset_dir);
}

#[test]
fn preset_load_snapshot_metadata_mismatch_restore_plan_unapproved_and_execution_rejected() {
    let preset_dir = unique_temp_dir("m5-metadata-mismatch");
    let preset_id = {
        let service = StudioService::with_preset_dir(&preset_dir);
        save_changed_preset(&service, "Mismatched Identity")
    };
    edit_preset_json(&preset_dir, &preset_id, |value| {
        value["identity"]["identity"] = json!("1234:5678");
        value["identity"]["firmware"] = json!("MLPH-EV9.99");
        value["identity"]["serial"] = json!("OTHER-SERIAL");
    });

    let restarted = StudioService::with_preset_dir(&preset_dir);
    let loaded = restarted
        .preset_load_snapshot(PresetIdRequest {
            preset_id: preset_id.clone(),
        })
        .expect("load snapshot");
    let counts_before = restarted.simulator_frame_counts().expect("counts");
    let plan = restarted
        .plan_restore(PlanRestoreRequest {
            snapshot_id: loaded.snapshot_id.clone(),
        })
        .expect("restore plan still returned with warnings");
    assert_eq!(plan.plan_kind, "restore");
    assert!(!plan.approved_to_apply);
    assert_eq!(
        plan.write_count, 1,
        "byte diff exists but metadata blocks approval"
    );
    assert_eq!(plan.a1_frames, 0);
    assert!(!plan.writes_performed);
    assert_eq!(
        restarted.simulator_frame_counts().expect("counts").0,
        counts_before.0,
        "unapproved restore planning sends zero A1 frames"
    );
    assert!(
        plan.metadata_warnings
            .iter()
            .any(|warning| warning.contains("identity differs"))
    );
    assert!(
        plan.metadata_warnings
            .iter()
            .any(|warning| warning.contains("firmware differs"))
    );
    assert!(
        plan.metadata_warnings
            .iter()
            .any(|warning| warning.contains("serial"))
    );
    assert!(
        plan.metadata_warnings
            .iter()
            .any(|warning| warning.contains("mode"))
    );
    assert!(
        plan.metadata_warnings
            .iter()
            .any(|warning| warning.contains("not approved"))
    );
    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.contains("not approved"))
    );

    // Confirmed execution of an unapproved plan is rejected with zero writes.
    let execute = restarted
        .execute_restore(confirm(&plan.plan_id))
        .expect_err("unapproved restore must be rejected");
    assert_eq!(execute.code, "plan_not_approved");
    assert_eq!(
        restarted.simulator_frame_counts().expect("counts").0,
        counts_before.0,
        "not-approved execution sends zero A1 frames"
    );
    // Trace recorded the rejection errorCode through the service history.
    let trace = restarted.diagnostics_trace();
    assert!(trace.operation_history.iter().any(|entry| {
        entry.action == "execute_restore"
            && entry.result.as_deref() == Some("rejected")
            && entry.error_code.as_deref() == Some("plan_not_approved")
            && entry.a1_frames == 0
    }));
    cleanup(&preset_dir);
}

#[test]
fn restore_not_supported_for_bank03_and_globals_differences() {
    let preset_dir = unique_temp_dir("m6-restore-unsupported");
    let preset_id = {
        let service = StudioService::with_preset_dir(&preset_dir);
        save_preset_from_current(&service, "Base")
    };

    // Bank03 difference (hash-valid bytes) => restore_not_supported bank03.
    let bank03_id = preset_id.clone();
    let mut bank03 = bank_bytes_from_preset(&preset_dir, &bank03_id, "bank03");
    bank03[0] = 0x5A;
    rewrite_preset_bank03(&preset_dir, &bank03_id, &bank03);
    let service = StudioService::with_preset_dir(&preset_dir);
    let counts_before = service.simulator_frame_counts().expect("counts");
    let loaded_bank03 = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: bank03_id,
        })
        .expect("load bank03-different preset");
    let bank03_error = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: loaded_bank03.snapshot_id,
        })
        .expect_err("bank03 difference rejected");
    assert_eq!(bank03_error.code, "restore_not_supported");
    assert_eq!(
        bank03_error.details.as_ref().expect("details")["reason"],
        json!("bank03_not_writable")
    );
    assert!(bank03_error.message.contains("Bank03"));
    assert_eq!(
        service.simulator_frame_counts().expect("counts").0,
        counts_before.0,
        "restore_not_supported planning sends zero A1 frames"
    );

    // Globals difference (hash-valid bytes) => restore_not_supported globals.
    let globals_id = {
        let fresh = StudioService::with_preset_dir(&preset_dir);
        save_preset_from_current(&fresh, "Globals Base")
    };
    edit_preset_json(&preset_dir, &globals_id, |value| {
        let raw = value["snapshot"]["globals"]["rawHex"]
            .as_str()
            .expect("rawHex");
        let mut bytes = decode_hex(raw).expect("hex");
        bytes[0] ^= 0x01;
        value["snapshot"]["globals"]["rawHex"] = json!(hex(&bytes));
        value["snapshot"]["globals"]["sha256"] = json!(sha256_hex(&bytes));
    });
    let service = StudioService::with_preset_dir(&preset_dir);
    let counts_before = service.simulator_frame_counts().expect("counts");
    let loaded_globals = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: globals_id,
        })
        .expect("load globals-different preset");
    let globals_error = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: loaded_globals.snapshot_id,
        })
        .expect_err("globals difference rejected");
    assert_eq!(globals_error.code, "restore_not_supported");
    assert_eq!(
        globals_error.details.as_ref().expect("details")["reason"],
        json!("globals_not_writable")
    );
    assert!(globals_error.message.contains("globals"));
    assert_eq!(
        service.simulator_frame_counts().expect("counts").0,
        counts_before.0
    );
    cleanup(&preset_dir);
}

#[test]
fn preset_store_write_is_atomic_no_overwrite_under_concurrency() {
    let preset_dir = unique_temp_dir("l4-race");
    let service = StudioService::with_preset_dir(&preset_dir);
    let saved = service
        .preset_save(PresetSaveRequest {
            name: "Race".to_owned(),
            description: None,
            snapshot_id: None,
        })
        .expect("save base");
    let mut record = saved.preset;
    record.preset_id = "race_target".to_owned();
    record.series_id = "series_race".to_owned();
    // Ensure target does not exist yet (save created a different id).
    let root = Arc::new(PresetStore::new(preset_dir.clone()));
    let record = Arc::new(record);
    let barrier = Arc::new(Barrier::new(8));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let store = Arc::clone(&root);
        let record = Arc::clone(&record);
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            store.write_new(&record)
        }));
    }
    let mut successes = 0;
    let mut already = 0;
    for handle in handles {
        match handle.join().expect("thread") {
            Ok(()) => successes += 1,
            Err(error) => {
                assert_eq!(error.code, "preset_store_error");
                assert_eq!(
                    error.details.as_ref().expect("details")["reason"],
                    json!("already_exists")
                );
                already += 1;
            }
        }
    }
    assert_eq!(successes, 1, "exactly one writer may create immutable file");
    assert_eq!(already, 7, "all other writers see already_exists");
    let loaded = root.read("race_target").expect("created record readable");
    assert_eq!(loaded.preset_id, "race_target");
    cleanup(&preset_dir);
}

#[test]
fn diagnostics_trace_and_export_are_deterministic_sanitized_and_zero_write() {
    let preset_dir = unique_temp_dir("m4-trace");
    let service = StudioService::with_preset_dir(&preset_dir);
    let counts_before = service.simulator_frame_counts().expect("counts");
    service.connection().expect("connection");
    service.read_channel("H1").expect("read H1");
    let counts_after_reads = service.simulator_frame_counts().expect("counts");

    let trace = service.diagnostics_trace();
    assert!(trace.ok);
    assert!(trace.simulated);
    assert!(trace.read_only);
    assert!(trace.service_ready);
    assert!(trace.failure.is_none());
    assert_eq!(trace.app_version, "0.1.0");
    assert_eq!(trace.contract_version, 1);
    assert_eq!(trace.log_limit, 200);
    assert_eq!(trace.history_limit, 200);
    assert!(!trace.hardware_access);
    assert!(!trace.network_access);
    assert!(!trace.persistence_enabled);
    assert!(!trace.verification.persisted_verified);
    assert_eq!(trace.a1_frames_total, 0);
    assert!(trace.warnings.len() >= 2);
    assert!(!trace.limitations.is_empty());
    assert!(
        trace
            .raw_log
            .iter()
            .any(|entry| entry.direction == "request")
    );
    assert!(trace.raw_log.iter().any(|entry| entry.direction == "reply"));
    // Raw log is ordered ascending and its notes are sanitized text.
    let mut last_seq = 0;
    for entry in &trace.raw_log {
        assert!(entry.seq > last_seq);
        last_seq = entry.seq;
        assert!(
            entry
                .hex
                .chars()
                .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase())
        );
        assert_eq!(entry.hex.len(), entry.length * 2);
        assert!(!entry.note.contains('\u{0}'));
        assert!(!entry.note.contains('\n'));
    }
    // History records the connection and read with truthful frame accounting.
    assert_eq!(trace.operation_history.len(), 2);
    assert_eq!(trace.operation_history[0].seq, 1);
    assert_eq!(trace.operation_history[0].action, "connection");
    assert_eq!(trace.operation_history[0].result.as_deref(), Some("ok"));
    assert_eq!(trace.operation_history[0].a1_frames, 0);
    assert_eq!(trace.operation_history[1].seq, 2);
    assert_eq!(trace.operation_history[1].action, "read_channel");
    assert_eq!(trace.operation_history[1].channel.as_deref(), Some("H1"));
    assert_eq!(trace.operation_history[1].a1_frames, 0);
    assert!(trace.operation_history[1].readback_performed == Some(true));

    // Trace is a pure read and deterministic across repeated calls.
    let trace_again = service.diagnostics_trace();
    assert_eq!(trace, trace_again);
    assert_eq!(
        service.simulator_frame_counts().expect("counts"),
        counts_after_reads,
        "diagnostics_trace sends zero frames"
    );

    // Export is deterministic, pure and path-free; content is valid JSON.
    let export = service.diagnostics_export();
    let export_again = service.diagnostics_export();
    assert_eq!(export, export_again);
    assert!(export.ok);
    assert!(export.read_only);
    assert_eq!(export.mime_type, "application/json");
    assert_eq!(export.filename_hint, "zac-studio-diagnostics.json");
    assert_eq!(export.export_schema, "zac-studio-diagnostics-export/1");
    assert_eq!(export.protocol_version, 1);
    assert_eq!(export.content_sha256, sha256_hex(export.content.as_bytes()));
    assert_eq!(export.content_bytes, export.content.len());
    let bundle: Value = serde_json::from_str(&export.content).expect("valid bundle JSON");
    assert_eq!(bundle["schema"], json!("zac-studio-diagnostics-export/1"));
    assert_eq!(bundle["appVersion"], json!("0.1.0"));
    assert_eq!(bundle["contractVersion"], json!(1));
    assert_eq!(bundle["protocolVersion"], json!(1));
    assert_eq!(bundle["connection"]["simulated"], json!(true));
    assert_eq!(bundle["diagnostics"]["serviceReady"], json!(true));
    assert!(bundle["diagnostics"]["evidence"]["classes"].is_array());
    assert!(bundle["diagnostics"]["unsupported"].is_array());
    assert!(bundle["diagnostics"]["warnings"].is_array());
    assert!(bundle["diagnostics"]["limitations"].is_array());
    assert_eq!(bundle["trace"]["rawLog"], json!(trace.raw_log));
    assert_eq!(
        bundle["trace"]["operationHistory"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(bundle["safety"]["persistedVerified"], json!(false));
    assert_eq!(bundle["safety"]["hardwareValidated"], json!(false));
    assert_eq!(bundle["safety"]["hardwareAccess"], json!(false));
    assert_eq!(bundle["safety"]["networkAccess"], json!(false));
    assert_eq!(bundle["safety"]["persistenceEnabled"], json!(false));
    assert_eq!(bundle["safety"]["a1FramesTotal"], json!(0));

    let serialized = serde_json::to_string(&export).expect("export json");
    let bundle_text = export.content.clone();
    for text in [&serialized, &bundle_text] {
        assert!(!text.contains("/home/"));
        assert!(!text.contains("src-tauri"));
        assert!(!text.contains("file://"));
        assert!(!text.contains(preset_dir.to_string_lossy().as_ref()));
    }
    // Trace/export calls must not append history entries or send frames.
    assert_eq!(service.diagnostics_trace().operation_history.len(), 2);
    assert_eq!(
        service.simulator_frame_counts().expect("counts"),
        counts_after_reads
    );
    let _ = counts_before;
    cleanup(&preset_dir);
}

#[test]
fn diagnostics_trace_bounds_raw_log_and_history_to_limits() {
    let preset_dir = unique_temp_dir("m4-bounds");
    let service = StudioService::with_preset_dir(&preset_dir);
    for _ in 0..210 {
        service.read_channel("H1").expect("read");
    }
    let trace = service.diagnostics_trace();
    assert!(trace.log_total > 200);
    assert!(trace.log_truncated);
    assert_eq!(trace.raw_log.len(), 200);
    assert_eq!(
        trace.raw_log.first().expect("first").seq as usize,
        trace.log_total - 199
    );
    assert_eq!(
        trace.raw_log.last().expect("last").seq as usize,
        trace.log_total
    );
    assert_eq!(trace.history_total, 210);
    assert!(trace.history_truncated);
    assert_eq!(trace.operation_history.len(), 200);
    assert_eq!(trace.operation_history.first().expect("first").seq, 11);
    assert_eq!(trace.operation_history.last().expect("last").seq, 210);
    let mut seq = 10;
    for entry in &trace.operation_history {
        assert_eq!(entry.seq, seq + 1);
        seq = entry.seq;
    }
    cleanup(&preset_dir);
}

#[test]
fn diagnostics_trace_records_faults_rejections_and_errors() {
    let preset_dir = unique_temp_dir("m4-faults");
    let service = StudioService::with_preset_dir(&preset_dir);
    let plan = service.plan_apply(h3_gain_request(593)).expect("plan");
    // Missing confirmation rejection is recorded with error code.
    let rejected = service
        .execute_plan(ExecutePlanRequest {
            plan_id: plan.plan_id.clone(),
            confirm_plan_id: None,
        })
        .expect_err("missing confirm");
    assert_eq!(rejected.code, "confirmation_required");
    // Inject NACK on write and execute for real partial/unknown accounting.
    service
        .simulator_inject_fault(
            FaultKind::Nack,
            FaultParams::new().with_target(FaultTarget::Write),
        )
        .expect("inject nack");
    let result = service
        .execute_plan(confirm(&plan.plan_id))
        .expect("execute nack");
    assert_eq!(result.result, "unknown_after_write");
    assert_eq!(
        result.failure.as_ref().expect("failure").code,
        "ack_rejected"
    );

    let trace = service.diagnostics_trace();
    let history = &trace.operation_history;
    let actions: Vec<&str> = history.iter().map(|entry| entry.action.as_str()).collect();
    assert!(actions.contains(&"plan_apply"));
    assert!(actions.contains(&"execute_plan"));
    assert!(!actions.contains(&"execute_restore"));
    let planned = history
        .iter()
        .find(|entry| entry.action == "plan_apply")
        .expect("plan history");
    assert_eq!(planned.plan_kind.as_deref(), Some("apply"));
    assert_eq!(planned.result.as_deref(), Some("planned"));
    assert_eq!(planned.a1_frames, 0);
    assert!(!planned.writes_performed);
    let rejected_entry = history
        .iter()
        .find(|entry| {
            entry.action == "execute_plan"
                && entry.error_code.as_deref() == Some("confirmation_required")
        })
        .expect("rejected execute history");
    assert_eq!(rejected_entry.result.as_deref(), Some("rejected"));
    assert_eq!(rejected_entry.a1_frames, 0);
    assert!(!rejected_entry.writes_performed);
    let fault_entry = history
        .iter()
        .find(|entry| {
            entry.action == "execute_plan" && entry.error_code.as_deref() == Some("ack_rejected")
        })
        .expect("fault execute history");
    assert_eq!(fault_entry.result.as_deref(), Some("unknown_after_write"));
    assert_eq!(fault_entry.a1_frames, 1);
    assert_eq!(fault_entry.writes_attempted, 1);
    assert!(fault_entry.writes_performed);
    assert_eq!(fault_entry.ack_received, Some(false));
    assert_eq!(fault_entry.readback_performed, Some(true));
    assert_eq!(fault_entry.readback_matches, Some(false));
    assert!(
        trace
            .raw_log
            .iter()
            .any(|entry| entry.direction == "fault" && entry.note == "nack")
    );
    assert!(trace.a1_frames_total >= 1);

    // Export embeds the same bounded history/log without host paths.
    let export = service.diagnostics_export();
    let bundle: Value = serde_json::from_str(&export.content).expect("bundle");
    assert!(
        bundle["trace"]["operationHistory"]
            .as_array()
            .expect("history")
            .iter()
            .any(|entry| entry["errorCode"] == json!("ack_rejected"))
    );
    assert!(
        bundle["trace"]["rawLog"]
            .as_array()
            .expect("log")
            .iter()
            .any(|entry| entry["note"] == json!("nack"))
    );
    assert!(!export.content.contains("/home/"));
    cleanup(&preset_dir);
}

#[test]
fn diagnostics_sanitizer_redacts_paths_and_bounds_text() {
    assert_eq!(
        sanitize_diagnostic_text("error at /home/example/secret/file", 160),
        "[redacted]"
    );
    assert_eq!(
        sanitize_diagnostic_text("failed reading /var/data/example", 160),
        "[redacted]"
    );
    assert_eq!(
        sanitize_diagnostic_text("C:\\example\\file /tmp/x", 160),
        "[redacted]"
    );
    assert_eq!(
        sanitize_diagnostic_text("line1\nline2\tcontrol\u{0}", 160),
        "line1 line2 control"
    );
    let long = "a".repeat(400);
    let bounded = sanitize_diagnostic_text(&long, 160);
    assert_eq!(bounded.chars().count(), 163);
    assert!(bounded.ends_with("..."));
    assert_eq!(
        sanitize_diagnostic_text("  plain note  ", 160),
        "plain note"
    );
}

#[test]
fn preset_load_snapshot_failed_session_is_structured() {
    let missing = unique_temp_dir("m5-no-fixtures");
    let preset_dir = unique_temp_dir("m5-no-fixtures-presets");
    let service = StudioService::with_fixture_dir_and_preset_dir(&missing, &preset_dir);
    let error = service
        .preset_load_snapshot(PresetIdRequest {
            preset_id: "anything".to_owned(),
        })
        .expect_err("failed service rejected");
    assert_eq!(error.code, "fixture_load_failed");
    let trace = service.diagnostics_trace();
    assert!(trace.ok);
    assert!(!trace.service_ready);
    assert!(trace.raw_log.is_empty());
    assert!(trace.operation_history.is_empty());
    assert!(trace.failure.is_some());
    let export = service.diagnostics_export();
    assert!(export.ok);
    let bundle: Value = serde_json::from_str(&export.content).expect("bundle");
    assert_eq!(bundle["diagnostics"]["serviceReady"], json!(false));
    assert_eq!(bundle["connection"], Value::Null);
    assert!(!export.content.contains(missing.to_string_lossy().as_ref()));
    cleanup(&missing);
    cleanup(&preset_dir);
}

#[test]
fn direct_restore_warning_wording_is_plan_kind_specific() {
    let preset_dir = unique_temp_dir("l2-warning");
    let service = StudioService::with_preset_dir(&preset_dir);
    let plan = service.plan_apply(h3_gain_request(593)).expect("plan");
    let applied = service.execute_plan(confirm(&plan.plan_id)).expect("apply");
    assert_eq!(
        applied.warnings[0],
        "Simulator apply mutates only in-memory live RAM; EEPROM persistence and DSP audio effect are not verified."
    );
    let restore_plan = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: applied.backup_snapshot_id.clone(),
        })
        .expect("restore plan");
    let restored = service
        .execute_restore(confirm(&restore_plan.plan_id))
        .expect("restore");
    assert_eq!(
        restored.warnings[0],
        "Simulator restore mutates only in-memory live RAM; EEPROM persistence and DSP audio effect are not verified."
    );
    assert!(
        !restored
            .warnings
            .iter()
            .any(|warning| warning.contains("Simulator apply"))
    );
    cleanup(&preset_dir);
}
