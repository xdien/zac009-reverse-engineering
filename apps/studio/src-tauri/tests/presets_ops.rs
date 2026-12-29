//! P3-05a backend tests: versioned local presets, dry-run plans, explicit
//! simulator apply/verify/restore, fault accounting and path-free errors.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use zac_studio_lib::dto_ops::{
    ApplyPlanRequest, ChangeSetRequest, CompareRequest, CompareSourceRequest,
    CrossoverChangeRequest, ExecutePlanRequest, LifecycleInvalidateRequest,
    PeqBandChangeRequest, PlanRestoreRequest, PresetIdRequest, PresetSaveRequest,
    RoutingLaneChangeRequest, TimeAlignmentChangeRequest, VerifyStateRequest,
};
use zac_studio_lib::mapping::{decode_hex, hex};
use zac_studio_lib::service::StudioService;
use zac009_simulator::{DEFAULT_GLOBALS, FaultKind, FaultParams, FaultTarget, sha256_hex};

static UNIQUE: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let counter = UNIQUE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "zac-studio-p3-{tag}-{}-{nanos}-{counter}",
        std::process::id()
    ))
}

fn service(tag: &str) -> (StudioService, PathBuf) {
    let preset_dir = unique_temp_dir(tag);
    let service = StudioService::with_preset_dir(&preset_dir);
    (service, preset_dir)
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_file(dir);
}

fn assert_no_host_paths(label: &str, value: &impl serde::Serialize, extra_path: Option<&Path>) {
    let serialized = serde_json::to_string(value).expect("serialize");
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    assert!(
        !serialized.contains(manifest_dir),
        "{label} leaked manifest path"
    );
    assert!(!serialized.contains("/home/"), "{label} leaked home path");
    assert!(
        !serialized.contains("\\Users\\"),
        "{label} leaked Windows path"
    );
    assert!(!serialized.contains("file://"), "{label} leaked file URL");
    if let Some(path) = extra_path {
        let text = path.to_string_lossy();
        if !text.is_empty() {
            assert!(
                !serialized.contains(text.as_ref()),
                "{label} leaked injected temp path"
            );
        }
    }
}

fn assert_no_proof_truths(label: &str, value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if matches!(
                    key.as_str(),
                    "persistedVerified"
                        | "dspEffectVerified"
                        | "dspAudioEffectVerified"
                        | "hardwareValidated"
                        | "hardwareAccess"
                        | "networkAccess"
                        | "deviceWrite"
                ) {
                    assert_ne!(
                        child,
                        &Value::Bool(true),
                        "{label} has forbidden true claim {key}"
                    );
                }
                assert_no_proof_truths(label, child);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_proof_truths(label, item);
            }
        }
        _ => {}
    }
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

fn empty_changes() -> ChangeSetRequest {
    ChangeSetRequest {
        peq_bands: None,
        routing_lanes: None,
        crossover: None,
        time_alignment: None,
    }
}

fn execute_request(plan_id: &str, confirm: Option<&str>) -> ExecutePlanRequest {
    ExecutePlanRequest {
        plan_id: plan_id.to_owned(),
        confirm_plan_id: confirm.map(str::to_owned),
    }
}

fn bank04_from_preset_json(value: &Value) -> Vec<u8> {
    let blocks = value["snapshot"]["bank04"]["blocks"]
        .as_array()
        .expect("bank04 blocks");
    let mut bytes = Vec::new();
    for block in blocks {
        let raw = block["rawHex"].as_str().expect("rawHex");
        bytes.extend(decode_hex(raw).expect("hex"));
    }
    bytes
}

fn rewrite_preset_bank04(preset_dir: &Path, preset_id: &str, bank04: &[u8]) {
    let path = preset_dir.join(format!("{preset_id}.json"));
    let mut value: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read preset")).expect("json");
    let mut new_blocks = Vec::new();
    for block in 0..10_usize {
        let start = block * 296;
        let bytes = &bank04[start..start + 296];
        new_blocks.push(json!({
            "block": block,
            "size": 296,
            "sha256": sha256_hex(bytes),
            "rawHex": hex(bytes),
        }));
    }
    value["snapshot"]["bank04"]["size"] = json!(2960);
    value["snapshot"]["bank04"]["sha256"] = json!(sha256_hex(bank04));
    value["snapshot"]["bank04"]["blocks"] = Value::Array(new_blocks);
    fs::write(&path, serde_json::to_string_pretty(&value).expect("json")).expect("write preset");
}

fn edit_preset_json(preset_dir: &Path, preset_id: &str, edit: impl FnOnce(&mut Value)) {
    let path = preset_dir.join(format!("{preset_id}.json"));
    let mut value: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read preset")).expect("json");
    edit(&mut value);
    fs::write(&path, serde_json::to_string_pretty(&value).expect("json")).expect("write preset");
}

fn block_record_hex(snapshot: &Value, channel: &str, record: usize) -> String {
    let blocks = snapshot["bank04"]["blocks"].as_array().expect("blocks");
    let index = channel
        .strip_prefix('H')
        .expect("H")
        .parse::<usize>()
        .expect("num")
        - 1;
    let raw = blocks[index]["rawHex"].as_str().expect("raw");
    let bytes = decode_hex(raw).expect("hex");
    hex(&bytes[record * 8..record * 8 + 8])
}

#[test]
fn snapshot_capture_is_deterministic_raw_and_uses_read_only_session() {
    let (service, preset_dir) = service("snapshot");
    let counts_before = service.simulator_frame_counts().expect("counts");
    let snapshot = service.snapshot_capture().expect("snapshot");
    let counts_after = service.simulator_frame_counts().expect("counts");

    assert!(snapshot.ok);
    assert!(snapshot.simulated);
    assert_eq!(snapshot.transport, "simulator");
    assert_eq!(snapshot.source, "simulator");
    assert!(snapshot.snapshot_id.starts_with("snap_"));
    assert!(snapshot.snapshot_id.len() > 10);
    assert!(snapshot.captured_at > 0);
    assert_eq!(snapshot.schema_version, 1);
    assert_eq!(snapshot.protocol_version, 1);
    assert_eq!(snapshot.fixture_source, "default-export-01");
    assert_eq!(snapshot.identity.identity, "0483:5750");
    assert_eq!(snapshot.identity.firmware, "MLPH-EV1.03");
    assert_eq!(snapshot.identity.mode, None);
    assert_eq!(snapshot.identity.mode_status, "unknown");
    assert_eq!(snapshot.fixtures.len(), 2);

    assert_eq!(snapshot.bank03.group, 3);
    assert_eq!(snapshot.bank03.size, 1440);
    assert_eq!(snapshot.bank03.blocks.len(), 5);
    assert_eq!(snapshot.bank04.group, 4);
    assert_eq!(snapshot.bank04.size, 2960);
    assert_eq!(snapshot.bank04.blocks.len(), 10);
    for block in &snapshot.bank04.blocks {
        assert_eq!(block.size, 296);
        assert_eq!(block.raw_hex.len(), 592);
        let bytes = decode_hex(&block.raw_hex).expect("hex");
        assert_eq!(sha256_hex(&bytes), block.sha256);
    }
    let bank04_manifest = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../python-zac009/export-01/bank-04.bin"),
    )
    .expect("bank04 fixture");
    let bank03_manifest = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../python-zac009/export-01/bank-03.bin"),
    )
    .expect("bank03 fixture");
    let bank04_raw: Vec<u8> = snapshot
        .bank04
        .blocks
        .iter()
        .flat_map(|block| decode_hex(&block.raw_hex).expect("hex"))
        .collect();
    let bank03_raw: Vec<u8> = snapshot
        .bank03
        .blocks
        .iter()
        .flat_map(|block| decode_hex(&block.raw_hex).expect("hex"))
        .collect();
    assert_eq!(bank04_raw, bank04_manifest);
    assert_eq!(bank03_raw, bank03_manifest);
    assert_eq!(snapshot.digests.bank04_sha256, sha256_hex(&bank04_manifest));
    assert_eq!(snapshot.digests.bank03_sha256, sha256_hex(&bank03_manifest));
    assert_eq!(snapshot.globals.raw_hex, hex(&DEFAULT_GLOBALS));
    assert!(snapshot.globals.not_device_capture);
    assert_eq!(
        snapshot.digests.globals_sha256,
        sha256_hex(&DEFAULT_GLOBALS)
    );
    assert_eq!(
        snapshot.digests.snapshot_digest,
        snapshot.snapshot_id.trim_start_matches("snap_")
    );
    assert!(!snapshot.warnings.is_empty());
    assert!(!snapshot.limitations.is_empty());
    assert!(!snapshot.verification.persisted_verified);
    assert!(!snapshot.verification.dsp_audio_effect_verified);
    assert!(!snapshot.verification.hardware_validated);

    // Read-only: no A1 frames were sent.
    assert_eq!(counts_after.0, counts_before.0);
    assert!(counts_after.1 > counts_before.1);

    // Deterministic content id and digests on repeat capture.
    let repeat = service.snapshot_capture().expect("repeat");
    assert_eq!(repeat.snapshot_id, snapshot.snapshot_id);
    assert_eq!(repeat.digests, snapshot.digests);
    assert_eq!(repeat.bank04, snapshot.bank04);

    let value = serde_json::to_value(&snapshot).expect("value");
    assert_no_proof_truths("snapshot", &value);
    assert_no_host_paths("snapshot", &snapshot, Some(&preset_dir));
    cleanup(&preset_dir);
}

#[test]
fn snapshot_reflects_apply_and_restore_state() {
    let (service, preset_dir) = service("snapshot-state");
    let before = service.snapshot_capture().expect("before");
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("plan apply");
    let result = service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect("execute");
    assert!(result.ok);
    let after_apply = service.snapshot_capture().expect("after apply");
    assert_ne!(after_apply.snapshot_id, before.snapshot_id);
    assert_ne!(
        after_apply.digests.bank04_sha256,
        before.digests.bank04_sha256
    );
    assert_eq!(
        block_record_hex(&serde_json::to_value(&after_apply).unwrap(), "H3", 17),
        "e803510270000000"
    );

    let restore = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: result.backup_snapshot_id.clone(),
        })
        .expect("plan restore");
    assert!(restore.approved_to_apply);
    let restored = service
        .execute_restore(execute_request(&restore.plan_id, Some(&restore.plan_id)))
        .expect("execute restore");
    assert!(restored.ok);
    assert_eq!(restored.result, "restored");
    let after_restore = service.snapshot_capture().expect("after restore");
    assert_eq!(after_restore.snapshot_id, before.snapshot_id);
    assert_eq!(after_restore.bank04, before.bank04);
    assert_eq!(after_restore.bank03, before.bank03);
    assert_eq!(after_restore.globals, before.globals);
    cleanup(&preset_dir);
}

#[test]
fn plan_apply_is_dry_run_exact_diff_and_narrowly_validated() {
    let (service, preset_dir) = service("plan-dryrun");
    let counts_before = service.simulator_frame_counts().expect("counts");
    let before = service.snapshot_capture().expect("snapshot before");
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("plan apply");

    assert!(plan.ok);
    assert!(plan.simulated);
    assert_eq!(plan.transport, "simulator");
    assert_eq!(plan.plan_kind, "apply");
    assert!(plan.plan_id.starts_with("apply_"));
    assert!(plan.approved_to_apply);
    assert!(plan.confirmation_required);
    assert_eq!(plan.confirmation_value, plan.plan_id);
    assert_eq!(plan.channel.as_deref(), Some("H3"));
    assert_eq!(plan.channel_number, Some(3));
    assert_eq!(plan.block_index, Some(2));
    assert_eq!(plan.source_snapshot_id, None);
    assert_eq!(plan.write_count, 1);
    assert_eq!(plan.writes.len(), 1);
    assert_eq!(plan.writes[0].block, 2);
    assert_eq!(plan.writes[0].record, 17);
    assert_eq!(plan.writes[0].kind, "peq");
    assert_eq!(plan.writes[0].predecessor_hex, "e803580270000000");
    assert_eq!(plan.writes[0].proposed_hex, "e803510270000000");
    assert_eq!(plan.writes[0].byte_diffs.len(), 1);
    assert_eq!(plan.writes[0].byte_diffs[0].record_offset, 2);
    assert_eq!(plan.writes[0].byte_diffs[0].block_offset, 17 * 8 + 2);
    assert_eq!(plan.writes[0].byte_diffs[0].predecessor, 0x58);
    assert_eq!(plan.writes[0].byte_diffs[0].proposed, 0x51);
    assert_eq!(plan.writes[0].evidence_class, "INFERRED");
    assert_eq!(plan.writes[0].risk, "experimental-unverified");
    assert!(!plan.writes[0].evidence_scope.is_empty());
    assert_eq!(plan.writes_attempted, 0);
    assert!(!plan.writes_performed);
    assert_eq!(plan.a1_frames, 0);
    assert!(!plan.performs_writes);
    assert_eq!(plan.digests.state_digest.len(), 64);
    assert_eq!(plan.digests.session_digest.len(), 64);
    assert_eq!(plan.digests.predecessor_digest.len(), 64);
    assert_eq!(plan.digests.target_digest.len(), 64);
    assert_eq!(plan.digests.target_snapshot_digest.len(), 64);
    assert_ne!(plan.digests.predecessor_digest, plan.digests.target_digest);
    assert!(!plan.warnings.is_empty());
    assert!(!plan.limitations.is_empty());
    assert!(!plan.verification.persisted_verified);
    assert!(!plan.verification.dsp_audio_effect_verified);
    assert!(!plan.verification.hardware_validated);

    let counts_after = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after.0, counts_before.0, "planning must send no A1");
    let after = service.snapshot_capture().expect("snapshot after");
    assert_eq!(
        after.bank04, before.bank04,
        "planning must not mutate state"
    );

    // No-op change set -> approvedToApply false, zero writes.
    let noop = service
        .plan_apply(ApplyPlanRequest {
            channel: "H3".to_owned(),
            changes: empty_changes(),
        })
        .expect("noop plan");
    assert!(!noop.approved_to_apply);
    assert_eq!(noop.write_count, 0);
    assert!(noop.writes.is_empty());
    assert!(noop.a1_frames == 0);
    let blocked = service
        .execute_plan(execute_request(&noop.plan_id, Some(&noop.plan_id)))
        .expect_err("noop not executable");
    assert_eq!(blocked.code, "plan_not_approved");
    let counts_noop = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_noop.0, counts_after.0);

    let value = serde_json::to_value(&plan).expect("value");
    assert_no_proof_truths("plan", &value);
    assert_eq!(value["writesPerformed"], Value::Bool(false));
    assert_no_host_paths("plan", &plan, Some(&preset_dir));
    cleanup(&preset_dir);
}

#[test]
fn plan_apply_rejects_unknown_fields_and_policy_violations() {
    let (service, preset_dir) = service("plan-policy");
    let counts_before = service.simulator_frame_counts().expect("counts");

    // Unknown/arbitrary fields are rejected at typed DTO deserialization.
    for raw in [
        json!({"channel":"H1","changes":{"rawBytes":[1,2,3]}}),
        json!({"channel":"H1","changes":{"peqBands":[{"band":0,"gainRaw":1,"address":5}]}}),
        json!({"channel":"H1","changes":{"peqBands":[{"band":0,"gainRaw":1,"bytes":[0,1]}]}}),
        json!({"channel":"H1","changes":{"address":0}}),
        json!({"channel":"H1","changes":{"routingLanes":[{"lane":0,"value":100,"record":33}]}}),
        json!({"channel":"H1","changes":{"crossover":{"hpfFrequencyHz":100,"typeCode":1}}}),
        json!({"channel":"H1","changes":{"timeAlignment":{"timeRaw":0,"enableByte":1}}}),
        json!({"channel":"H1","changes":{"unknownRecords":[34]}}),
    ] {
        assert!(
            serde_json::from_value::<ApplyPlanRequest>(raw.clone()).is_err(),
            "unknown field accepted: {raw}"
        );
    }

    let cases: Vec<(ApplyPlanRequest, &str)> = vec![
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![PeqBandChangeRequest {
                        band: 17,
                        freq_hz: Some(0),
                        gain_raw: None,
                        bandwidth_raw: None,
                    }]),
                    ..empty_changes()
                },
            },
            "value_out_of_range",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![PeqBandChangeRequest {
                        band: 17,
                        freq_hz: Some(20_001),
                        gain_raw: None,
                        bandwidth_raw: None,
                    }]),
                    ..empty_changes()
                },
            },
            "value_out_of_range",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![PeqBandChangeRequest {
                        band: 17,
                        freq_hz: None,
                        gain_raw: Some(1201),
                        bandwidth_raw: None,
                    }]),
                    ..empty_changes()
                },
            },
            "value_out_of_range",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![PeqBandChangeRequest {
                        band: 17,
                        freq_hz: None,
                        gain_raw: None,
                        bandwidth_raw: Some(1001),
                    }]),
                    ..empty_changes()
                },
            },
            "value_out_of_range",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    crossover: Some(CrossoverChangeRequest {
                        hpf_frequency_hz: Some(0),
                        lpf_frequency_hz: None,
                    }),
                    ..empty_changes()
                },
            },
            "crossover_frequency_out_of_range",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    crossover: Some(CrossoverChangeRequest {
                        hpf_frequency_hz: None,
                        lpf_frequency_hz: Some(20_001),
                    }),
                    ..empty_changes()
                },
            },
            "crossover_frequency_out_of_range",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    time_alignment: Some(TimeAlignmentChangeRequest { time_raw: 7 }),
                    ..empty_changes()
                },
            },
            "value_not_allowed",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    routing_lanes: Some(vec![RoutingLaneChangeRequest { lane: 0, value: 50 }]),
                    ..empty_changes()
                },
            },
            "unsupported_lane_value",
        ),
    ];
    for (request, expected_reason) in cases {
        let error = service.plan_apply(request).expect_err("policy rejection");
        assert_eq!(error.code, "policy_rejected", "reason {expected_reason}");
        let details = error.details.as_ref().expect("details");
        assert_eq!(details["reason"], Value::from(expected_reason));
        assert_no_host_paths("policy rejection", &error, Some(&preset_dir));
    }

    // Structural change-set rejections.
    for (request, expected_reason) in [
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![PeqBandChangeRequest {
                        band: 31,
                        freq_hz: None,
                        gain_raw: Some(600),
                        bandwidth_raw: None,
                    }]),
                    ..empty_changes()
                },
            },
            "invalid_band",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![
                        PeqBandChangeRequest {
                            band: 17,
                            freq_hz: None,
                            gain_raw: Some(593),
                            bandwidth_raw: None,
                        },
                        PeqBandChangeRequest {
                            band: 17,
                            freq_hz: Some(800),
                            gain_raw: None,
                            bandwidth_raw: None,
                        },
                    ]),
                    ..empty_changes()
                },
            },
            "duplicate_band",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![PeqBandChangeRequest {
                        band: 17,
                        freq_hz: None,
                        gain_raw: None,
                        bandwidth_raw: None,
                    }]),
                    ..empty_changes()
                },
            },
            "empty_peq_change",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    peq_bands: Some(vec![PeqBandChangeRequest {
                        band: 17,
                        freq_hz: None,
                        gain_raw: Some(600),
                        bandwidth_raw: None,
                    }]),
                    ..empty_changes()
                },
            },
            // No-op band change returns an unapproved plan, not an error.
            "__NO_ERROR__",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    routing_lanes: Some(vec![RoutingLaneChangeRequest { lane: 8, value: 0 }]),
                    ..empty_changes()
                },
            },
            "invalid_lane",
        ),
        (
            ApplyPlanRequest {
                channel: "H3".to_owned(),
                changes: ChangeSetRequest {
                    crossover: Some(CrossoverChangeRequest {
                        hpf_frequency_hz: None,
                        lpf_frequency_hz: None,
                    }),
                    ..empty_changes()
                },
            },
            "empty_crossover_change",
        ),
    ] {
        let outcome = service.plan_apply(request);
        if expected_reason == "__NO_ERROR__" {
            let plan = outcome.expect("noop plan");
            assert!(!plan.approved_to_apply);
        } else {
            let error = outcome.expect_err("structural rejection");
            assert_eq!(error.code, "invalid_change");
            assert_eq!(
                error.details.as_ref().unwrap()["reason"],
                Value::from(expected_reason)
            );
        }
    }

    // Invalid channel input is structured.
    let error = service
        .plan_apply(ApplyPlanRequest {
            channel: "H0".to_owned(),
            changes: empty_changes(),
        })
        .expect_err("invalid channel");
    assert_eq!(error.code, "invalid_channel");

    let counts_after = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after.0, counts_before.0, "rejected plans send no A1");
    cleanup(&preset_dir);
}

#[test]
fn plan_apply_preserves_untouched_bytes_and_other_channels() {
    let (service, preset_dir) = service("plan-preserve");
    let before = service.snapshot_capture().expect("snapshot");
    let before_value = serde_json::to_value(&before).expect("value");
    let h1_before = block_record_hex(&before_value, "H1", 17);

    // Time alignment: only r31 bytes 4..6 change, unknown bytes 6..7 preserved.
    let time_plan = service
        .plan_apply(ApplyPlanRequest {
            channel: "H3".to_owned(),
            changes: ChangeSetRequest {
                time_alignment: Some(TimeAlignmentChangeRequest { time_raw: 5 }),
                ..empty_changes()
            },
        })
        .expect("time plan");
    assert!(time_plan.approved_to_apply);
    assert_eq!(time_plan.writes.len(), 1);
    assert_eq!(time_plan.writes[0].record, 31);
    assert_eq!(time_plan.writes[0].predecessor_hex, "0100580200000006");
    assert_eq!(time_plan.writes[0].proposed_hex, "0100580205000006");

    // Crossover: only frequency words change, code bytes 2,3,6,7 preserved.
    let crossover_plan = service
        .plan_apply(ApplyPlanRequest {
            channel: "H3".to_owned(),
            changes: ChangeSetRequest {
                crossover: Some(CrossoverChangeRequest {
                    hpf_frequency_hz: Some(60),
                    lpf_frequency_hz: None,
                }),
                ..empty_changes()
            },
        })
        .expect("crossover plan");
    assert!(crossover_plan.approved_to_apply);
    assert_eq!(crossover_plan.writes[0].record, 32);
    assert_eq!(crossover_plan.writes[0].proposed_hex, "3c000001803e0001");

    // Routing: only the selected lane changes, other lanes preserved.
    let routing_plan = service
        .plan_apply(ApplyPlanRequest {
            channel: "H3".to_owned(),
            changes: ChangeSetRequest {
                routing_lanes: Some(vec![RoutingLaneChangeRequest {
                    lane: 0,
                    value: 100,
                }]),
                ..empty_changes()
            },
        })
        .expect("routing plan");
    assert!(routing_plan.approved_to_apply);
    assert_eq!(routing_plan.writes[0].record, 33);
    assert_eq!(routing_plan.writes[0].proposed_hex, "6400000064646464");

    // PEQ: pad bytes 6..7 preserved; setting existing gain yields no plan.
    let peq_plan = service.plan_apply(h3_gain_request(593)).expect("peq plan");
    assert_eq!(peq_plan.writes[0].proposed_hex, "e803510270000000");
    let noop = service.plan_apply(h3_gain_request(600)).expect("noop peq");
    assert!(!noop.approved_to_apply);
    assert_eq!(noop.write_count, 0);

    // No plan touched state or other channels.
    let after = service.snapshot_capture().expect("snapshot after");
    let after_value = serde_json::to_value(&after).expect("value");
    assert_eq!(block_record_hex(&after_value, "H1", 17), h1_before);
    assert_eq!(after.bank04, before.bank04);
    cleanup(&preset_dir);
}

#[test]
fn preset_library_versions_are_immutable_list_get_delete_and_no_overwrite() {
    let (service, preset_dir) = service("preset-library");
    let counts_before = service.simulator_frame_counts().expect("counts");

    let saved = service
        .preset_save(PresetSaveRequest {
            name: "  Lead Vocal  ".to_owned(),
            description: Some("initial tuning".to_owned()),
            snapshot_id: None,
        })
        .expect("save preset");
    assert!(saved.ok);
    assert!(saved.simulated);
    assert_eq!(saved.transport, "simulator");
    assert!(saved.local_library_operation);
    assert!(!saved.device_write);
    assert!(!saved.verification.persisted_verified);
    assert!(!saved.verification.dsp_audio_effect_verified);
    assert!(!saved.verification.hardware_validated);
    let first = &saved.preset;
    assert_eq!(first.schema_version, 1);
    assert_eq!(first.record_kind, "zac009.preset.v1");
    assert_eq!(first.protocol_version, 1);
    assert!(first.preset_id.starts_with("preset_"));
    assert!(first.series_id.starts_with("series_"));
    assert_eq!(first.version, 1);
    assert_eq!(first.name, "Lead Vocal");
    assert_eq!(first.description.as_deref(), Some("initial tuning"));
    assert!(first.created_at > 0);
    assert_eq!(first.source, "simulator");
    assert_eq!(first.identity.mode, None);
    assert_eq!(first.identity.mode_status, "unknown");
    assert_eq!(first.identity.identity, "0483:5750");
    assert_eq!(first.identity.firmware, "MLPH-EV1.03");
    assert_eq!(first.provenance.fixture_source, "default-export-01");
    assert_eq!(first.provenance.fixtures.len(), 2);
    assert!(first.source_snapshot_id.starts_with("snap_"));
    assert_eq!(first.snapshot.bank03.blocks.len(), 5);
    assert_eq!(first.snapshot.bank04.blocks.len(), 10);
    assert_eq!(first.typed_fields.channels.len(), 10);
    assert!(!first.typed_fields.note.is_empty());

    let first_path = preset_dir.join(format!("{}.json", first.preset_id));
    assert!(first_path.is_file());
    let first_bytes = fs::read(&first_path).expect("first file bytes");
    let first_json: Value = serde_json::from_slice(&first_bytes).expect("stored json");
    assert_eq!(first_json["schemaVersion"], Value::from(1));
    assert_eq!(first_json["recordKind"], Value::from("zac009.preset.v1"));
    assert_eq!(
        first_json["presetId"],
        Value::from(first.preset_id.as_str())
    );
    // No host path embedded in the on-disk record.
    let disk_text = String::from_utf8_lossy(&first_bytes);
    assert!(!disk_text.contains(preset_dir.to_string_lossy().as_ref()));

    // Same name -> new immutable version with new preset id/file; old file
    // bytes are untouched (never overwritten).
    let second = service
        .preset_save(PresetSaveRequest {
            name: "Lead Vocal".to_owned(),
            description: Some("second version".to_owned()),
            snapshot_id: None,
        })
        .expect("save version 2");
    let second_record = &second.preset;
    assert_ne!(second_record.preset_id, first.preset_id);
    assert_eq!(second_record.series_id, first.series_id);
    assert_eq!(second_record.version, 2);
    assert_eq!(
        fs::read(&first_path).expect("first bytes after second save"),
        first_bytes
    );
    assert!(
        preset_dir
            .join(format!("{}.json", second_record.preset_id))
            .is_file()
    );

    // Different name -> new series/version 1.
    let other = service
        .preset_save(PresetSaveRequest {
            name: "Subwoofer".to_owned(),
            description: None,
            snapshot_id: None,
        })
        .expect("save other");
    assert_ne!(other.preset.series_id, first.series_id);
    assert_eq!(other.preset.version, 1);
    assert_eq!(other.preset.description, None);

    // List returns both versions + other sorted, zero errors.
    let list = service.presets_list().expect("list");
    assert!(list.ok);
    assert!(list.local_library_operation);
    assert!(!list.device_write);
    assert!(list.errors.is_empty());
    assert_eq!(list.presets.len(), 3);
    let versions: Vec<(String, u32)> = list
        .presets
        .iter()
        .filter(|summary| summary.name == "Lead Vocal")
        .map(|summary| (summary.series_id.clone(), summary.version))
        .collect();
    assert_eq!(
        versions,
        vec![(first.series_id.clone(), 1), (first.series_id.clone(), 2),]
    );
    let summary = list
        .presets
        .iter()
        .find(|summary| summary.preset_id == first.preset_id)
        .expect("first summary");
    assert_eq!(summary.bank04_sha256, first.snapshot.bank04.sha256);
    assert_eq!(summary.device_identity, "0483:5750");
    assert_eq!(summary.firmware, "MLPH-EV1.03");
    assert_eq!(summary.mode, None);
    assert_eq!(summary.mode_status, "unknown");

    // Get returns the exact immutable record; surrounding JSON has no host path.
    let fetched = service
        .preset_get(PresetIdRequest {
            preset_id: first.preset_id.clone(),
        })
        .expect("get first");
    assert_eq!(fetched.preset, *first);
    assert_no_host_paths("preset get", &fetched, Some(&preset_dir));

    // Delete one version; other versions remain.
    let deleted = service
        .preset_delete(PresetIdRequest {
            preset_id: first.preset_id.clone(),
        })
        .expect("delete first");
    assert!(deleted.ok);
    assert_eq!(deleted.deleted_preset_id, first.preset_id);
    assert!(!first_path.exists());
    let missing = service
        .preset_get(PresetIdRequest {
            preset_id: first.preset_id.clone(),
        })
        .expect_err("deleted");
    assert_eq!(missing.code, "preset_not_found");
    let list_after = service.presets_list().expect("list after delete");
    assert_eq!(list_after.presets.len(), 2);
    assert!(
        list_after
            .presets
            .iter()
            .any(|summary| summary.preset_id == second_record.preset_id)
    );

    // Local library operations never sent an A1 frame.
    let counts_after = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after.0, counts_before.0);
    let value = serde_json::to_value(&saved).expect("value");
    assert_no_proof_truths("preset save", &value);
    cleanup(&preset_dir);
}

#[test]
fn preset_store_rejects_traversal_symlinks_corruption_and_bad_root() {
    let (service, preset_dir) = service("preset-store");
    fs::create_dir_all(&preset_dir).expect("create preset dir");
    let valid = service
        .preset_save(PresetSaveRequest {
            name: "Valid".to_owned(),
            description: None,
            snapshot_id: None,
        })
        .expect("save valid");
    let valid_id = valid.preset.preset_id.clone();

    // Invalid ids / path traversal are rejected before any filesystem access.
    for bad_id in [
        "../escape",
        "..",
        "a/b",
        "a\\b",
        "/etc/passwd",
        "id with spaces",
        "id.json",
        "",
    ] {
        let get = service
            .preset_get(PresetIdRequest {
                preset_id: bad_id.to_owned(),
            })
            .expect_err("bad id get");
        assert_eq!(get.code, "invalid_preset_id");
        let delete = service
            .preset_delete(PresetIdRequest {
                preset_id: bad_id.to_owned(),
            })
            .expect_err("bad id delete");
        assert_eq!(delete.code, "invalid_preset_id");
        assert_no_host_paths("bad id", &get, Some(&preset_dir));
    }

    // Corrupt JSON file is reported by list and structured on get.
    fs::write(preset_dir.join("corruptone.json"), b"{not-json").expect("write corrupt");
    // Valid JSON but mismatched presetId is also reportable corruption.
    let mut mismatch = valid.preset.clone();
    mismatch.preset_id = "otherid".to_owned();
    fs::write(
        preset_dir.join("mismatched.json"),
        serde_json::to_vec_pretty(&mismatch).expect("json"),
    )
    .expect("write mismatch");
    // Non-json file and symlink entry.
    fs::write(preset_dir.join("notes.txt"), b"hello").expect("write txt");
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let outside = unique_temp_dir("outside");
        fs::write(&outside, b"external secret").expect("write outside");
        let link_path = preset_dir.join("linked.json");
        symlink(&outside, &link_path).expect("create symlink");
        let link_error = service
            .preset_get(PresetIdRequest {
                preset_id: "linked".to_owned(),
            })
            .expect_err("symlink rejected");
        assert_eq!(link_error.code, "preset_store_error");
        assert_eq!(
            link_error.details.as_ref().unwrap()["reason"],
            Value::from("symlink_rejected")
        );
        assert_no_host_paths("symlink", &link_error, Some(&outside));
        let _ = fs::remove_file(&outside);
    }
    let list = service.presets_list().expect("list tolerant");
    assert_eq!(list.presets.len(), 1);
    assert_eq!(list.presets[0].preset_id, valid_id);
    assert!(
        list.errors
            .iter()
            .any(|error| error.file == "corruptone.json" && error.reason == "invalid_json")
    );
    assert!(
        list.errors
            .iter()
            .any(|error| error.file == "mismatched.json" && error.reason == "preset_id_mismatch")
    );
    assert!(
        list.errors
            .iter()
            .any(|error| error.file == "notes.txt" && error.reason == "invalid_filename")
    );
    #[cfg(unix)]
    assert!(
        list.errors
            .iter()
            .any(|error| error.file == "linked.json" && error.reason == "symlink_rejected")
    );
    assert_no_host_paths("list errors", &list, Some(&preset_dir));

    let corrupt = service
        .preset_get(PresetIdRequest {
            preset_id: "corruptone".to_owned(),
        })
        .expect_err("corrupt");
    assert_eq!(corrupt.code, "preset_corrupted");
    assert_eq!(
        corrupt.details.as_ref().unwrap()["reason"],
        Value::from("invalid_json")
    );
    assert_no_host_paths("corrupt error", &corrupt, Some(&preset_dir));

    // Bad root: path is a regular file, not a directory.
    let file_root = unique_temp_dir("preset-root-file");
    fs::write(&file_root, b"not a directory").expect("write root file");
    let bad_service = StudioService::with_preset_dir(&file_root);
    let save_error = bad_service
        .preset_save(PresetSaveRequest {
            name: "Broken".to_owned(),
            description: None,
            snapshot_id: None,
        })
        .expect_err("root file rejected");
    assert_eq!(save_error.code, "preset_store_error");
    assert_eq!(
        save_error.details.as_ref().unwrap()["reason"],
        Value::from("not_a_directory")
    );
    assert_no_host_paths("bad root", &save_error, Some(&file_root));
    let list_error = bad_service.presets_list().expect_err("root file list");
    assert_eq!(list_error.code, "preset_store_error");
    let _ = fs::remove_file(&file_root);

    // Symlink root is rejected.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let real_dir = unique_temp_dir("preset-real-root");
        fs::create_dir_all(&real_dir).expect("real dir");
        let link_root = unique_temp_dir("preset-link-root");
        symlink(&real_dir, &link_root).expect("root symlink");
        let link_service = StudioService::with_preset_dir(&link_root);
        let error = link_service
            .preset_save(PresetSaveRequest {
                name: "Broken".to_owned(),
                description: None,
                snapshot_id: None,
            })
            .expect_err("symlink root rejected");
        assert_eq!(error.code, "preset_store_error");
        assert_eq!(
            error.details.as_ref().unwrap()["reason"],
            Value::from("symlink_rejected")
        );
        let _ = fs::remove_file(&link_root);
        cleanup(&real_dir);
    }
    cleanup(&preset_dir);
}

#[test]
fn preset_save_snapshot_reference_and_compare_metadata_unknown_padding() {
    let (service, preset_dir) = service("preset-compare");
    let captured = service.snapshot_capture().expect("snapshot");
    let saved = service
        .preset_save(PresetSaveRequest {
            name: "Compare Base".to_owned(),
            description: None,
            snapshot_id: Some(captured.snapshot_id.clone()),
        })
        .expect("save from snapshot id");
    assert_eq!(saved.preset.source_snapshot_id, captured.snapshot_id);
    let preset_id = saved.preset.preset_id.clone();

    // Missing snapshot id returns structured error.
    let missing = service
        .preset_save(PresetSaveRequest {
            name: "Missing".to_owned(),
            description: None,
            snapshot_id: Some("snap_does_not_exist".to_owned()),
        })
        .expect_err("missing snapshot");
    assert_eq!(missing.code, "snapshot_not_found");

    // Compare preset vs current while state is identical: unchanged all 370.
    let counts_before_compare = service.simulator_frame_counts().expect("counts");
    let same = service
        .compare(CompareRequest {
            base: CompareSourceRequest {
                preset_id: Some(preset_id.clone()),
                snapshot_id: None,
                current: None,
            },
            target: CompareSourceRequest {
                preset_id: None,
                snapshot_id: None,
                current: Some(true),
            },
        })
        .expect("compare same");
    assert!(same.ok);
    assert!(same.read_only_operation);
    assert_eq!(same.base.kind, "preset");
    assert_eq!(same.base.name.as_deref(), Some("Compare Base"));
    assert_eq!(same.target.kind, "current");
    assert!(same.bank03_equal);
    assert!(same.globals_equal);
    assert!(same.metadata_warnings.iter().any(|w| w.contains("mode")));
    assert_eq!(same.total_records, 370);
    assert_eq!(same.changed_records, 0);
    assert_eq!(same.unchanged_records, 370);
    assert_eq!(same.channels.len(), 10);
    assert!(
        same.channels
            .iter()
            .all(|channel| channel.changed_records.is_empty())
    );
    assert!(!same.verification.persisted_verified);
    assert!(!same.verification.dsp_audio_effect_verified);
    assert!(!same.verification.hardware_validated);
    let counts_after_compare = service.simulator_frame_counts().expect("counts");
    assert_eq!(
        counts_after_compare.0, counts_before_compare.0,
        "compare is zero-write"
    );

    // Apply a change and compare preset -> current: one record diff with
    // decoded gain summary; no writes during compare.
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("plan apply");
    let applied = service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect("apply");
    assert!(applied.ok);
    let counts_before_diff = service.simulator_frame_counts().expect("counts");
    let diff = service
        .compare(CompareRequest {
            base: CompareSourceRequest {
                preset_id: Some(preset_id.clone()),
                snapshot_id: None,
                current: None,
            },
            target: CompareSourceRequest {
                preset_id: None,
                snapshot_id: None,
                current: Some(true),
            },
        })
        .expect("compare diff");
    assert_eq!(diff.changed_records, 1);
    assert_eq!(diff.unchanged_records, 369);
    assert_ne!(diff.base.bank04_sha256, diff.target.bank04_sha256);
    let h3 = diff
        .channels
        .iter()
        .find(|channel| channel.channel == "H3")
        .expect("H3");
    assert_eq!(h3.changed_record_count, 1);
    assert_eq!(h3.unchanged_record_count, 36);
    let record = &h3.changed_records[0];
    assert_eq!(record.record, 17);
    assert_eq!(record.kind, "peq");
    assert_eq!(record.base_raw_hex, "e803580270000000");
    assert_eq!(record.target_raw_hex, "e803510270000000");
    assert_eq!(record.byte_diffs.len(), 1);
    assert_eq!(record.byte_diffs[0].record_offset, 2);
    assert_eq!(record.byte_diffs[0].base, 0x58);
    assert_eq!(record.byte_diffs[0].target, 0x51);
    assert!(
        record
            .decoded_diff
            .iter()
            .any(|field| field.field == "eq.gain.raw"
                && field.base == "600"
                && field.target == "593"
                && field.evidence_class == "INFERRED")
    );
    assert!(
        record
            .decoded_diff
            .iter()
            .any(|field| field.field == "eq.gain.db")
    );
    let counts_after_diff = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_diff.0, counts_before_diff.0);

    // Preset vs preset (same record) is unchanged.
    let self_compare = service
        .compare(CompareRequest {
            base: CompareSourceRequest {
                preset_id: Some(preset_id.clone()),
                snapshot_id: None,
                current: None,
            },
            target: CompareSourceRequest {
                preset_id: Some(preset_id.clone()),
                snapshot_id: None,
                current: None,
            },
        })
        .expect("self compare");
    assert_eq!(self_compare.changed_records, 0);
    assert_eq!(self_compare.unchanged_records, 370);

    // Metadata mismatch + unknown/padding byte diffs via an imported preset.
    let mutated_preset = service
        .preset_save(PresetSaveRequest {
            name: "Mutated Bytes".to_owned(),
            description: None,
            snapshot_id: Some(captured.snapshot_id.clone()),
        })
        .expect("save mutated candidate");
    let mutated_id = mutated_preset.preset.preset_id.clone();
    let mut bank04 =
        bank04_from_preset_json(&serde_json::to_value(&mutated_preset.preset).unwrap());
    // H1 block0 record0 pad bytes 6..7 -> differ from current.
    bank04[6] = 0xAA;
    // H1 block0 unknown record 34 -> differ from current.
    bank04[34 * 8] = 0xBB;
    rewrite_preset_bank04(&preset_dir, &mutated_id, &bank04);
    edit_preset_json(&preset_dir, &mutated_id, |value| {
        value["identity"]["identity"] = json!("1234:5678");
        value["identity"]["firmware"] = json!("MLPH-EV9.99");
        value["identity"]["serial"] = json!("NOT-THE-SIMULATOR");
    });
    let weird = service
        .compare(CompareRequest {
            base: CompareSourceRequest {
                preset_id: Some(mutated_id.clone()),
                snapshot_id: None,
                current: None,
            },
            target: CompareSourceRequest {
                preset_id: Some(preset_id.clone()),
                snapshot_id: None,
                current: None,
            },
        })
        .expect("compare weird");
    assert!(
        weird
            .metadata_warnings
            .iter()
            .any(|w| w.contains("identity"))
    );
    assert!(
        weird
            .metadata_warnings
            .iter()
            .any(|w| w.contains("Firmware"))
    );
    assert!(weird.metadata_warnings.iter().any(|w| w.contains("Serial")));
    assert!(weird.metadata_warnings.iter().any(|w| w.contains("mode")));
    let h1 = weird
        .channels
        .iter()
        .find(|channel| channel.channel == "H1")
        .expect("H1");
    assert_eq!(h1.changed_record_count, 2);
    let peq0 = h1
        .changed_records
        .iter()
        .find(|record| record.record == 0)
        .expect("peq0");
    assert!(
        peq0.decoded_diff
            .iter()
            .any(|field| field.field == "eq.unknown_pad.hex" && field.evidence_class == "UNKNOWN")
    );
    let unknown = h1
        .changed_records
        .iter()
        .find(|record| record.record == 34)
        .expect("unknown34");
    assert_eq!(unknown.kind, "unknown");
    assert!(
        unknown
            .decoded_diff
            .iter()
            .any(|field| field.field == "unknown.record.raw" && field.evidence_class == "UNKNOWN")
    );
    assert_no_host_paths("compare", &weird, Some(&preset_dir));

    cleanup(&preset_dir);
}

#[test]
fn apply_requires_confirmation_stale_and_one_time_consumption() {
    let (service, preset_dir) = service("apply-gates");
    let before = service.snapshot_capture().expect("before");
    let plans = [
        service.plan_apply(h3_gain_request(593)).expect("plan A"),
        service.plan_apply(h3_gain_request(591)).expect("plan B"),
    ];
    let plan_a = &plans[0];
    let plan_b = &plans[1];
    assert_ne!(plan_a.plan_id, plan_b.plan_id);

    // Missing and mismatched confirmation: structured, zero writes.
    let counts_before = service.simulator_frame_counts().expect("counts");
    let missing = service
        .execute_plan(execute_request(&plan_a.plan_id, None))
        .expect_err("missing confirm");
    assert_eq!(missing.code, "confirmation_required");
    let mismatch = service
        .execute_plan(execute_request(&plan_a.plan_id, Some("wrong-id")))
        .expect_err("mismatched confirm");
    assert_eq!(mismatch.code, "confirmation_mismatch");
    let counts_after_reject = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_reject.0, counts_before.0);
    assert_eq!(counts_after_reject.1, counts_before.1);
    let still_before = service.snapshot_capture().expect("still before");
    assert_eq!(still_before.bank04, before.bank04);
    assert_no_host_paths("confirmation error", &missing, Some(&preset_dir));

    // Unknown plan id / invalid id.
    let unknown = service
        .execute_plan(execute_request("apply_nope", Some("apply_nope")))
        .expect_err("unknown plan");
    assert_eq!(unknown.code, "plan_not_found");
    let invalid = service
        .execute_plan(execute_request("../bad", Some("../bad")))
        .expect_err("invalid plan id");
    assert_eq!(invalid.code, "invalid_plan_id");

    // Execute plan B; plan A becomes stale (state changed) with zero writes.
    let applied = service
        .execute_plan(execute_request(&plan_b.plan_id, Some(&plan_b.plan_id)))
        .expect("apply B");
    assert!(applied.ok);
    assert_eq!(applied.result, "applied");
    let counts_before_stale = service.simulator_frame_counts().expect("counts");
    let stale = service
        .execute_plan(execute_request(&plan_a.plan_id, Some(&plan_a.plan_id)))
        .expect_err("stale plan");
    assert_eq!(stale.code, "stale_plan");
    assert_eq!(
        stale.details.as_ref().unwrap()["reason"],
        Value::from("state_changed")
    );
    let counts_after_stale = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_stale.0, counts_before_stale.0);
    assert_no_host_paths("stale error", &stale, Some(&preset_dir));

    // One-time plan consumption: replay of the executed plan is rejected.
    let replay = service
        .execute_plan(execute_request(&plan_b.plan_id, Some(&plan_b.plan_id)))
        .expect_err("replay");
    assert_eq!(replay.code, "plan_already_used");
    let counts_after_replay = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_replay.0, counts_before_stale.0);

    // Expired plan (configured TTL) is rejected as stale_plan with zero writes.
    let expired_service =
        StudioService::with_preset_dir(&preset_dir).with_plan_ttl(Duration::from_millis(1));
    let expired_plan = expired_service
        .plan_apply(h3_gain_request(593))
        .expect("plan expired candidate");
    std::thread::sleep(Duration::from_millis(10));
    let counts_exp_before = expired_service.simulator_frame_counts().expect("counts");
    let expired = expired_service
        .execute_plan(execute_request(
            &expired_plan.plan_id,
            Some(&expired_plan.plan_id),
        ))
        .expect_err("expired plan");
    assert_eq!(expired.code, "stale_plan");
    assert_eq!(
        expired.details.as_ref().unwrap()["reason"],
        Value::from("expired")
    );
    let counts_exp_after = expired_service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_exp_after.0, counts_exp_before.0);
    cleanup(&preset_dir);
}

#[test]
fn apply_success_changes_simulator_state_and_verify_is_zero_write() {
    let (service, preset_dir) = service("apply-success");
    let before = service.snapshot_capture().expect("before");
    let plan = service.plan_apply(h3_gain_request(593)).expect("plan");
    let counts_before_apply = service.simulator_frame_counts().expect("counts");
    let result = service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect("execute");
    let counts_after_apply = service.simulator_frame_counts().expect("counts");

    assert!(result.ok);
    assert!(result.simulated);
    assert_eq!(result.transport, "simulator");
    assert_eq!(result.plan_id, plan.plan_id);
    assert_eq!(result.plan_kind, "apply");
    assert_eq!(result.result, "applied");
    assert_eq!(result.writes_attempted, 1);
    assert!(result.writes_performed);
    assert_eq!(result.a1_frames, 1);
    assert!(result.a2_frames > 0);
    assert!(result.state_mutated);
    assert!(result.state_mutated_observed);
    assert_eq!(result.backup_snapshot_id, before.snapshot_id);
    assert_eq!(result.backup_bank04_sha256, before.digests.bank04_sha256);
    assert_ne!(result.target_bank04_sha256, result.backup_bank04_sha256);
    assert_eq!(result.records.len(), 1);
    let record = &result.records[0];
    assert_eq!(record.block, 2);
    assert_eq!(record.record, 17);
    assert_eq!(record.kind, "peq");
    assert_eq!(record.status, "readback_matched");
    assert!(record.ack_received);
    assert!(record.readback_performed);
    assert!(record.readback_matches);
    assert_eq!(record.error_code, None);
    assert!(result.readback_verification.performed);
    assert!(result.readback_verification.matches);
    assert_eq!(
        result.readback_verification.expected_bank04_sha256,
        result.target_bank04_sha256
    );
    assert_eq!(
        result.readback_verification.actual_bank04_sha256,
        result.target_bank04_sha256
    );
    assert!(result.readback_verification.mismatches.is_empty());
    assert_eq!(result.readback_verification.blocks.len(), 10);
    assert!(
        result
            .readback_verification
            .blocks
            .iter()
            .all(|block| block.matches)
    );
    assert!(result.failure.is_none());
    assert!(result.verification.ack_received);
    assert!(result.verification.readback_performed);
    assert!(result.verification.readback_matches);
    assert!(!result.verification.persisted_verified);
    assert!(!result.verification.dsp_audio_effect_verified);
    assert!(!result.verification.hardware_validated);
    assert!(!result.warnings.is_empty());
    assert!(!result.limitations.is_empty());
    // Exactly one A1 frame was sent; a2 frames include pre-read, backup,
    // predecessor readback and fresh verification.
    assert_eq!(counts_after_apply.0 - counts_before_apply.0, 1);
    assert!(result.writes_performed == (result.a1_frames > 0));
    let result_value = serde_json::to_value(&result).expect("value");
    assert_no_proof_truths("execute result", &result_value);
    assert_no_host_paths("execute result", &result, Some(&preset_dir));

    // State actually changed; only the planned record changed.
    let after = service.snapshot_capture().expect("after");
    assert_ne!(after.snapshot_id, before.snapshot_id);
    let after_value = serde_json::to_value(&after).expect("value");
    assert_eq!(block_record_hex(&after_value, "H3", 17), "e803510270000000");
    let before_value = serde_json::to_value(&before).expect("value");
    for channel in ["H1", "H2", "H4", "H5", "H8", "H10"] {
        assert_eq!(
            block_record_hex(&after_value, channel, 17),
            block_record_hex(&before_value, channel, 17)
        );
    }
    // Apply does NOT auto-restore: backup remains pre-apply and state stays changed.
    assert_ne!(after.bank04, before.bank04);
    let stored_before = service
        .verify_state(VerifyStateRequest {
            snapshot_id: Some(before.snapshot_id.clone()),
            plan_id: None,
        })
        .expect("verify before");
    assert!(!stored_before.matched);

    // Verify zero writes against mismatching backup snapshot.
    let counts_before_verify = service.simulator_frame_counts().expect("counts");
    assert!(stored_before.ok);
    assert_eq!(stored_before.target.kind, "snapshot");
    assert_eq!(stored_before.target.id, before.snapshot_id);
    assert_eq!(
        stored_before.target.bank04_sha256,
        before.digests.bank04_sha256
    );
    assert_eq!(
        stored_before.readback_bank04_sha256,
        after.digests.bank04_sha256
    );
    assert_eq!(stored_before.diffs.len(), 1);
    assert_eq!(stored_before.mismatched_records, 1);
    assert_eq!(stored_before.matched_records, 369);
    assert_eq!(stored_before.diffs[0].block, 2);
    assert_eq!(stored_before.diffs[0].record, 17);
    assert_eq!(stored_before.diffs[0].kind, "peq");
    assert_eq!(stored_before.diffs[0].expected_hex, "e803580270000000");
    assert_eq!(stored_before.diffs[0].actual_hex, "e803510270000000");
    assert_eq!(stored_before.diffs[0].byte_diffs.len(), 1);
    assert!(!stored_before.writes_performed);
    assert_eq!(stored_before.writes_attempted, 0);
    assert_eq!(stored_before.a1_frames, 0);
    assert!(!stored_before.verification.ack_received);
    assert!(stored_before.verification.readback_performed);
    assert!(!stored_before.verification.readback_matches);
    assert!(!stored_before.verification.persisted_verified);
    assert!(!stored_before.verification.dsp_audio_effect_verified);
    assert!(!stored_before.verification.hardware_validated);
    let counts_after_verify = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_verify.0, counts_before_verify.0);

    // Verify against the plan target matches; still zero writes.
    let matched = service
        .verify_state(VerifyStateRequest {
            snapshot_id: None,
            plan_id: Some(plan.plan_id.clone()),
        })
        .expect("verify plan target");
    assert!(matched.matched);
    assert!(matched.diffs.is_empty());
    assert_eq!(matched.mismatched_records, 0);
    assert_eq!(matched.matched_records, 370);
    assert_eq!(matched.target.kind, "plan");
    assert!(matched.verification.readback_performed);
    assert!(matched.verification.readback_matches);
    assert!(!matched.verification.ack_received);
    assert_eq!(matched.a1_frames, 0);
    let counts_after_match = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_match.0, counts_after_verify.0);

    // Verify validates target selection.
    let both = service
        .verify_state(VerifyStateRequest {
            snapshot_id: Some(before.snapshot_id.clone()),
            plan_id: Some(plan.plan_id.clone()),
        })
        .expect_err("both targets");
    assert_eq!(both.code, "invalid_request");
    let neither = service
        .verify_state(VerifyStateRequest {
            snapshot_id: None,
            plan_id: None,
        })
        .expect_err("no target");
    assert_eq!(neither.code, "invalid_request");
    let missing = service
        .verify_state(VerifyStateRequest {
            snapshot_id: Some("snap_missing".to_owned()),
            plan_id: None,
        })
        .expect_err("missing snapshot");
    assert_eq!(missing.code, "snapshot_not_found");

    cleanup(&preset_dir);
}

#[test]
fn apply_nack_and_timeout_are_truthful_unknown_without_retry() {
    // NACK fault: no dispatch, ACK rejected, write state unknown, one A1 only.
    let (nack_service, preset_dir) = service("apply-nack");
    let before = nack_service.snapshot_capture().expect("before");
    let plan = nack_service.plan_apply(h3_gain_request(593)).expect("plan");
    let later_plan = nack_service
        .plan_apply(h3_gain_request(591))
        .expect("later plan");
    let counts_before = nack_service.simulator_frame_counts().expect("counts");
    nack_service
        .simulator_inject_fault(
            FaultKind::Nack,
            FaultParams::new().with_target(FaultTarget::Write),
        )
        .expect("inject nack");
    let result = nack_service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect("nack response");
    let counts_after = nack_service.simulator_frame_counts().expect("counts");
    assert!(!result.ok);
    assert_eq!(result.result, "unknown_after_write");
    assert_eq!(result.writes_attempted, 1);
    assert!(result.writes_performed);
    assert_eq!(result.a1_frames, 1);
    assert_eq!(counts_after.0 - counts_before.0, 1, "no blind retry");
    assert!(!result.state_mutated);
    assert!(result.state_mutated_observed);
    assert_eq!(result.backup_snapshot_id, before.snapshot_id);
    assert_eq!(result.records.len(), 1);
    assert_eq!(result.records[0].status, "ack_rejected");
    assert!(!result.records[0].ack_received);
    assert!(!result.records[0].readback_matches);
    assert_eq!(
        result.records[0].error_code.as_deref(),
        Some("ack_rejected")
    );
    assert!(!result.readback_verification.matches);
    assert!(result.readback_verification.performed);
    assert!(!result.readback_verification.mismatches.is_empty());
    let failure = result.failure.as_ref().expect("failure");
    assert_eq!(failure.code, "ack_rejected");
    assert!(failure.write_state_unknown);
    assert!(!failure.ack_received);
    assert!(!result.verification.ack_received);
    assert!(!result.verification.readback_matches);
    assert!(!result.verification.persisted_verified);
    assert!(!result.verification.dsp_audio_effect_verified);
    assert!(!result.verification.hardware_validated);
    let after = nack_service.snapshot_capture().expect("after");
    assert_eq!(after.bank04, before.bank04, "nack did not mutate state");

    // A pre-existing plan from before the fault sees a session mismatch and
    // zero writes after the write session latched unknown state.
    let counts_before_stale = nack_service.simulator_frame_counts().expect("counts");
    let stale = nack_service
        .execute_plan(execute_request(
            &later_plan.plan_id,
            Some(&later_plan.plan_id),
        ))
        .expect_err("stale after fault");
    assert_eq!(stale.code, "stale_plan");
    assert_eq!(
        stale.details.as_ref().unwrap()["reason"],
        Value::from("session_mismatch")
    );
    let counts_after_stale = nack_service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_stale.0, counts_before_stale.0);
    assert_eq!(counts_after_stale.1, counts_before_stale.1);
    cleanup(&preset_dir);

    // Timeout fault: acknowledgement never arrives, state UNKNOWN, one A1.
    let (timeout_service, preset_dir) = service("apply-timeout");
    let before = timeout_service.snapshot_capture().expect("before");
    let plan = timeout_service
        .plan_apply(h3_gain_request(593))
        .expect("plan");
    let counts_before = timeout_service.simulator_frame_counts().expect("counts");
    timeout_service
        .simulator_inject_fault(
            FaultKind::Timeout,
            FaultParams::new().with_target(FaultTarget::Write),
        )
        .expect("inject timeout");
    let result = timeout_service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect("timeout response");
    let counts_after = timeout_service.simulator_frame_counts().expect("counts");
    assert!(!result.ok);
    assert_eq!(result.result, "unknown_after_write");
    assert_eq!(result.writes_attempted, 1);
    assert_eq!(result.a1_frames, 1);
    assert_eq!(counts_after.0 - counts_before.0, 1, "no blind retry");
    assert!(!result.state_mutated);
    assert!(result.state_mutated_observed);
    assert_eq!(result.records[0].status, "write_unknown");
    assert!(!result.records[0].ack_received);
    assert_eq!(
        result.records[0].error_code.as_deref(),
        Some("write_unknown_after_timeout")
    );
    let failure = result.failure.as_ref().expect("failure");
    assert_eq!(failure.code, "write_unknown_after_timeout");
    assert!(failure.write_state_unknown);
    assert_eq!(failure.stage.as_deref(), Some("ack-receive"));
    let after = timeout_service.snapshot_capture().expect("after");
    assert_eq!(after.bank04, before.bank04);
    cleanup(&preset_dir);
}

#[test]
fn apply_partial_fault_reports_partial_and_explicit_restore_recovers() {
    let (service, preset_dir) = service("apply-partial");
    let initial = service.snapshot_capture().expect("initial");
    let plan = service
        .plan_apply(ApplyPlanRequest {
            channel: "H3".to_owned(),
            changes: ChangeSetRequest {
                peq_bands: Some(vec![PeqBandChangeRequest {
                    band: 17,
                    freq_hz: None,
                    gain_raw: Some(593),
                    bandwidth_raw: None,
                }]),
                time_alignment: Some(TimeAlignmentChangeRequest { time_raw: 5 }),
                ..empty_changes()
            },
        })
        .expect("multi-record plan");
    assert_eq!(plan.write_count, 2);
    assert_eq!(plan.writes[0].record, 17);
    assert_eq!(plan.writes[1].record, 31);

    // Skip the first write fault; the second A1 hits NACK.
    service
        .simulator_inject_fault(
            FaultKind::Nack,
            FaultParams::new()
                .with_target(FaultTarget::Write)
                .with_skip(1),
        )
        .expect("inject partial fault");
    let counts_before = service.simulator_frame_counts().expect("counts");
    let result = service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect("partial response");
    let counts_after = service.simulator_frame_counts().expect("counts");

    assert!(!result.ok);
    assert_eq!(result.result, "partial");
    assert_eq!(result.writes_attempted, 2);
    assert!(result.writes_performed);
    assert_eq!(result.a1_frames, 2);
    assert_eq!(counts_after.0 - counts_before.0, 2);
    assert!(result.state_mutated);
    assert!(result.state_mutated_observed);
    assert_eq!(result.backup_snapshot_id, initial.snapshot_id);
    assert_eq!(result.records.len(), 2);
    assert_eq!(result.records[0].record, 17);
    assert_eq!(result.records[0].status, "readback_matched");
    assert!(result.records[0].ack_received);
    assert!(result.records[0].readback_matches);
    assert_eq!(result.records[1].record, 31);
    assert_eq!(result.records[1].status, "ack_rejected");
    assert!(!result.records[1].ack_received);
    assert!(!result.records[1].readback_matches);
    assert!(!result.readback_verification.matches);
    assert_eq!(result.readback_verification.mismatches.len(), 1);
    assert_eq!(result.readback_verification.mismatches[0].record, 31);
    let failure = result.failure.as_ref().expect("failure");
    assert_eq!(failure.code, "ack_rejected");
    assert_eq!(failure.record, 31);
    assert!(failure.write_state_unknown);
    assert!(!result.verification.ack_received);
    assert!(!result.verification.readback_matches);
    assert!(!result.verification.persisted_verified);
    assert!(!result.verification.dsp_audio_effect_verified);
    assert!(!result.verification.hardware_validated);

    let partial_state = service.snapshot_capture().expect("partial state");
    let partial_value = serde_json::to_value(&partial_state).expect("value");
    assert_eq!(
        block_record_hex(&partial_value, "H3", 17),
        "e803510270000000"
    );
    assert_eq!(
        block_record_hex(&partial_value, "H3", 31),
        "0100580200000006"
    );

    // No automatic rollback: backup snapshot remains the explicit restore target.
    let restore_plan = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: result.backup_snapshot_id.clone(),
        })
        .expect("restore plan after fault");
    assert!(restore_plan.approved_to_apply);
    assert_eq!(restore_plan.plan_kind, "restore");
    assert!(restore_plan.plan_id.starts_with("restore_"));
    assert_ne!(restore_plan.plan_id, plan.plan_id);
    // Only record 17 differs from the initial snapshot now.
    assert_eq!(restore_plan.write_count, 1);
    assert_eq!(restore_plan.writes[0].record, 17);
    let restored = service
        .execute_restore(execute_request(
            &restore_plan.plan_id,
            Some(&restore_plan.plan_id),
        ))
        .expect("explicit restore");
    assert!(restored.ok);
    assert_eq!(restored.result, "restored");
    assert!(restored.state_mutated);
    assert_eq!(restored.backup_snapshot_id, partial_state.snapshot_id);
    let final_state = service.snapshot_capture().expect("final");
    assert_eq!(final_state.snapshot_id, initial.snapshot_id);
    assert_eq!(final_state.bank04, initial.bank04);
    cleanup(&preset_dir);
}

#[test]
fn restore_plan_validates_kind_confirmation_stale_and_separate_token() {
    let (service, preset_dir) = service("restore-gates");
    let initial = service.snapshot_capture().expect("initial");
    let apply_plan = service
        .plan_apply(h3_gain_request(593))
        .expect("apply plan");
    let applied = service
        .execute_plan(execute_request(
            &apply_plan.plan_id,
            Some(&apply_plan.plan_id),
        ))
        .expect("apply");
    assert!(applied.ok);

    // Missing snapshot / invalid id.
    let missing = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: "snap_missing".to_owned(),
        })
        .expect_err("missing snapshot");
    assert_eq!(missing.code, "snapshot_not_found");
    let invalid = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: "../bad".to_owned(),
        })
        .expect_err("invalid snapshot id");
    assert_eq!(invalid.code, "invalid_snapshot_id");

    // Restore plan is a dry-run with metadata warnings and a separate id.
    let counts_before = service.simulator_frame_counts().expect("counts");
    let restore_plan = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: initial.snapshot_id.clone(),
        })
        .expect("restore plan");
    let counts_after = service.simulator_frame_counts().expect("counts");
    assert!(restore_plan.ok);
    assert_eq!(restore_plan.plan_kind, "restore");
    assert!(restore_plan.plan_id.starts_with("restore_"));
    assert_ne!(restore_plan.plan_id, apply_plan.plan_id);
    assert_eq!(restore_plan.confirmation_value, restore_plan.plan_id);
    assert!(restore_plan.approved_to_apply);
    assert_eq!(
        restore_plan.source_snapshot_id.as_deref(),
        Some(initial.snapshot_id.as_str())
    );
    assert_eq!(restore_plan.channel, None);
    assert_eq!(restore_plan.channel_number, None);
    assert_eq!(restore_plan.block_index, None);
    assert_eq!(restore_plan.writes.len(), 1);
    assert_eq!(restore_plan.writes[0].block, 2);
    assert_eq!(restore_plan.writes[0].record, 17);
    assert_eq!(restore_plan.writes[0].proposed_hex, "e803580270000000");
    assert!(
        restore_plan
            .metadata_warnings
            .iter()
            .any(|warning| warning.contains("mode"))
    );
    assert_eq!(restore_plan.a1_frames, 0);
    assert!(!restore_plan.writes_performed);
    assert_eq!(counts_after.0, counts_before.0);
    let unchanged = service.snapshot_capture().expect("state unchanged");
    assert_ne!(unchanged.snapshot_id, initial.snapshot_id);

    // Missing/mismatched confirmation on restore command: zero writes.
    let counts_gate = service.simulator_frame_counts().expect("counts");
    let missing_confirm = service
        .execute_restore(execute_request(&restore_plan.plan_id, None))
        .expect_err("missing confirm");
    assert_eq!(missing_confirm.code, "confirmation_required");
    let mismatched = service
        .execute_restore(execute_request(
            &restore_plan.plan_id,
            Some(&apply_plan.plan_id),
        ))
        .expect_err("mismatch confirm");
    assert_eq!(mismatched.code, "confirmation_mismatch");
    // Cross-kind commands reject each other's plans; zero writes.
    let apply_with_restore = service
        .execute_plan(execute_request(
            &restore_plan.plan_id,
            Some(&restore_plan.plan_id),
        ))
        .expect_err("restore plan through apply");
    assert_eq!(apply_with_restore.code, "wrong_plan_kind");
    let other_apply = service
        .plan_apply(h3_gain_request(591))
        .expect("second apply plan");
    let restore_with_apply = service
        .execute_restore(execute_request(
            &other_apply.plan_id,
            Some(&other_apply.plan_id),
        ))
        .expect_err("apply plan through restore");
    assert_eq!(restore_with_apply.code, "wrong_plan_kind");
    let counts_after_gate = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_after_gate.0, counts_gate.0);
    assert_no_host_paths("wrong kind", &restore_with_apply, Some(&preset_dir));

    // Stale restore plan: state changes after planning -> stale_plan zero writes.
    let applied_again = service
        .execute_plan(execute_request(
            &other_apply.plan_id,
            Some(&other_apply.plan_id),
        ))
        .expect("apply again");
    assert!(applied_again.ok);
    let counts_stale_before = service.simulator_frame_counts().expect("counts");
    let stale = service
        .execute_restore(execute_request(
            &restore_plan.plan_id,
            Some(&restore_plan.plan_id),
        ))
        .expect_err("stale restore");
    assert_eq!(stale.code, "stale_plan");
    assert_eq!(
        stale.details.as_ref().unwrap()["reason"],
        Value::from("state_changed")
    );
    let counts_stale_after = service.simulator_frame_counts().expect("counts");
    assert_eq!(counts_stale_after.0, counts_stale_before.0);
    cleanup(&preset_dir);
}

#[test]
fn restore_success_exactly_restores_backup_and_verify_separates_classes() {
    let (service, preset_dir) = service("restore-success");
    let initial = service.snapshot_capture().expect("initial");
    let apply_plan = service
        .plan_apply(h3_gain_request(593))
        .expect("apply plan");
    let applied = service
        .execute_plan(execute_request(
            &apply_plan.plan_id,
            Some(&apply_plan.plan_id),
        ))
        .expect("apply");
    assert!(applied.ok);
    let post_apply = service.snapshot_capture().expect("post apply");
    assert_ne!(post_apply.snapshot_id, initial.snapshot_id);

    let restore_plan = service
        .plan_restore(PlanRestoreRequest {
            snapshot_id: initial.snapshot_id.clone(),
        })
        .expect("restore plan");
    let counts_before = service.simulator_frame_counts().expect("counts");
    let restored = service
        .execute_restore(execute_request(
            &restore_plan.plan_id,
            Some(&restore_plan.plan_id),
        ))
        .expect("restore execute");
    let counts_after = service.simulator_frame_counts().expect("counts");
    assert!(restored.ok);
    assert_eq!(restored.result, "restored");
    assert_eq!(restored.plan_kind, "restore");
    assert_eq!(restored.plan_id, restore_plan.plan_id);
    assert_eq!(restored.writes_attempted, 1);
    assert_eq!(restored.a1_frames, 1);
    assert!(restored.writes_performed);
    assert_eq!(counts_after.0 - counts_before.0, 1);
    assert!(restored.state_mutated);
    assert!(restored.state_mutated_observed);
    assert_eq!(restored.backup_snapshot_id, post_apply.snapshot_id);
    assert_eq!(
        restored.backup_bank04_sha256,
        post_apply.digests.bank04_sha256
    );
    assert_eq!(restored.target_bank04_sha256, initial.digests.bank04_sha256);
    assert_eq!(restored.records.len(), 1);
    assert_eq!(restored.records[0].status, "readback_matched");
    assert!(restored.records[0].ack_received);
    assert!(restored.records[0].readback_matches);
    assert!(restored.readback_verification.performed);
    assert!(restored.readback_verification.matches);
    assert_eq!(
        restored.readback_verification.actual_bank04_sha256,
        initial.digests.bank04_sha256
    );
    assert!(restored.failure.is_none());
    assert!(restored.verification.ack_received);
    assert!(restored.verification.readback_performed);
    assert!(restored.verification.readback_matches);
    assert!(!restored.verification.persisted_verified);
    assert!(!restored.verification.dsp_audio_effect_verified);
    assert!(!restored.verification.hardware_validated);

    // Exact raw state restored: content-addressed snapshot id matches initial.
    let final_state = service.snapshot_capture().expect("final");
    assert_eq!(final_state.snapshot_id, initial.snapshot_id);
    assert_eq!(final_state.bank04, initial.bank04);
    assert_eq!(final_state.bank03, initial.bank03);
    assert_eq!(final_state.globals, initial.globals);
    assert_eq!(final_state.digests, initial.digests);

    // Verify against initial snapshot and restore plan target matches.
    let verify_initial = service
        .verify_state(VerifyStateRequest {
            snapshot_id: Some(initial.snapshot_id.clone()),
            plan_id: None,
        })
        .expect("verify initial");
    assert!(verify_initial.matched);
    let verify_plan = service
        .verify_state(VerifyStateRequest {
            snapshot_id: None,
            plan_id: Some(restore_plan.plan_id.clone()),
        })
        .expect("verify restore plan target");
    assert!(verify_plan.matched);
    assert!(verify_plan.diffs.is_empty());

    // The pre-restore backup mismatches the restored state.
    let verify_backup = service
        .verify_state(VerifyStateRequest {
            snapshot_id: Some(restored.backup_snapshot_id.clone()),
            plan_id: None,
        })
        .expect("verify backup");
    assert!(!verify_backup.matched);
    assert_eq!(verify_backup.diffs.len(), 1);
    assert_eq!(verify_backup.diffs[0].record, 17);

    // Restore plan is one-time too.
    let replay = service
        .execute_restore(execute_request(
            &restore_plan.plan_id,
            Some(&restore_plan.plan_id),
        ))
        .expect_err("restore replay");
    assert_eq!(replay.code, "plan_already_used");
    cleanup(&preset_dir);
}

#[test]
fn apply_ack_and_readback_are_separate_on_readback_mismatch() {
    let (service, preset_dir) = service("apply-readback");
    let before = service.snapshot_capture().expect("before");
    let plan = service.plan_apply(h3_gain_request(593)).expect("plan");
    service
        .simulator_inject_fault(
            FaultKind::CorruptRead,
            FaultParams::new()
                .with_target(FaultTarget::Read)
                .with_after_write()
                .with_corrupt_read(0, 0xFF),
        )
        .expect("inject readback corruption");
    let counts_before = service.simulator_frame_counts().expect("counts");
    let result = service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect("readback mismatch response");
    let counts_after = service.simulator_frame_counts().expect("counts");
    assert!(!result.ok);
    assert_eq!(result.result, "unknown_after_write");
    assert_eq!(result.a1_frames, 1);
    assert_eq!(counts_after.0 - counts_before.0, 1);
    assert!(result.writes_performed);
    assert!(result.state_mutated);
    assert_eq!(result.records[0].status, "readback_mismatch");
    assert!(result.records[0].ack_received, "ACK was received");
    assert!(!result.records[0].readback_matches, "readback mismatched");
    assert!(result.records[0].readback_performed);
    let failure = result.failure.as_ref().expect("failure");
    assert_eq!(failure.code, "readback_mismatch");
    assert!(failure.ack_received);
    assert!(!failure.readback_matches);
    assert!(failure.write_state_unknown);
    assert!(!result.verification.ack_received);
    assert!(!result.verification.readback_matches);
    // Independent fresh observation sees the actual mutated bytes.
    let after = service.snapshot_capture().expect("after");
    assert_ne!(after.bank04, before.bank04);
    let verify_plan = service
        .verify_state(VerifyStateRequest {
            snapshot_id: None,
            plan_id: Some(plan.plan_id.clone()),
        })
        .expect("verify plan target");
    assert!(verify_plan.matched);
    cleanup(&preset_dir);
}

#[test]
fn errors_and_dtos_are_path_free_and_requests_are_strict() {
    let (service, preset_dir) = service("path-free");
    let errors = [
        service
            .preset_get(PresetIdRequest {
                preset_id: "../etc/passwd".to_owned(),
            })
            .expect_err("invalid id"),
        service
            .preset_get(PresetIdRequest {
                preset_id: "missingpreset".to_owned(),
            })
            .expect_err("missing"),
        service
            .plan_restore(PlanRestoreRequest {
                snapshot_id: "snap_missing".to_owned(),
            })
            .expect_err("missing snapshot"),
        service
            .execute_plan(execute_request("apply_missing", Some("apply_missing")))
            .expect_err("missing plan"),
        service
            .verify_state(VerifyStateRequest {
                snapshot_id: None,
                plan_id: None,
            })
            .expect_err("invalid verify"),
    ];
    for error in &errors {
        assert_no_host_paths("error", error, Some(&preset_dir));
        assert!(
            !error
                .message
                .contains(preset_dir.to_string_lossy().as_ref())
        );
    }

    // Strict serde request parsing rejects unknown fields.
    assert!(
        serde_json::from_value::<PresetSaveRequest>(json!({
            "name": "x",
            "absolutePath": "/tmp/evil"
        }))
        .is_err()
    );
    assert!(
        serde_json::from_value::<PresetIdRequest>(json!({
            "presetId": "abc",
            "path": "../evil"
        }))
        .is_err()
    );
    assert!(
        serde_json::from_value::<ExecutePlanRequest>(json!({
            "planId": "x",
            "confirmPlanId": "x",
            "skipValidation": true
        }))
        .is_err()
    );
    assert!(
        serde_json::from_value::<CompareRequest>(json!({
            "base": {"current": true},
            "target": {"current": true},
            "raw": true
        }))
        .is_err()
    );
    assert!(
        serde_json::from_value::<VerifyStateRequest>(json!({
            "snapshotId": "x",
            "bytes": [1, 2]
        }))
        .is_err()
    );
    cleanup(&preset_dir);
}

#[test]
fn lifecycle_invalidation_stales_pending_plans_with_zero_writes() {
    let (service, preset_dir) = service("lifecycle-stale");
    let counts_before = service.simulator_frame_counts().expect("counts");
    let plan = service
        .plan_apply(h3_gain_request(593))
        .expect("plan apply");
    assert!(plan.approved_to_apply);

    let invalidated = service
        .lifecycle_invalidate(LifecycleInvalidateRequest {
            reason: "hidden".to_owned(),
        })
        .expect("lifecycle invalidate");
    assert!(invalidated.ok);
    assert_eq!(invalidated.lifecycle_generation, 1);
    assert_eq!(invalidated.invalidated_pending, 1);
    assert!(!invalidated.writes_performed);
    assert_eq!(invalidated.a1_frames, 0);

    let before_execute = service.simulator_frame_counts().expect("counts");
    let error = service
        .execute_plan(execute_request(&plan.plan_id, Some(&plan.plan_id)))
        .expect_err("stale plan must be rejected");
    assert_eq!(error.code, "stale_plan");
    assert_eq!(
        error.details.as_ref().unwrap()["reason"],
        json!("lifecycle_invalidated")
    );
    assert_eq!(
        service.simulator_frame_counts().expect("counts after"),
        before_execute,
        "stale execution performs zero frames and zero writes"
    );
    assert_ne!(
        service.simulator_frame_counts().expect("counts"),
        counts_before,
        "planning/invalidation reads happened before the stale attempt"
    );

    // A fresh plan built in the new generation still executes exactly once.
    let fresh = service
        .plan_apply(h3_gain_request(593))
        .expect("fresh plan");
    let executed = service
        .execute_plan(execute_request(&fresh.plan_id, Some(&fresh.plan_id)))
        .expect("fresh execution");
    assert!(executed.ok);
    cleanup(&preset_dir);
}

#[test]
fn lifecycle_invalidation_rejects_unknown_request_fields() {
    assert!(
        serde_json::from_value::<LifecycleInvalidateRequest>(json!({
            "reason": "hidden",
            "extra": true
        }))
        .is_err()
    );
}
