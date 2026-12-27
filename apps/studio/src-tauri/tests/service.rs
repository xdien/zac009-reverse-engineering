//! Service/DTO/read_channel tests for the read-only simulator boundary.

use std::collections::BTreeSet;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use zac_studio_lib::dto::{
    ChannelReadResponse, ConnectionResponse, DiagnosticsResponse, StudioError,
};
use zac_studio_lib::service::StudioService;
use zac009_simulator::{DEFAULT_GLOBALS, sha256_hex};

const BANK03_SHA256: &str = "52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517";
const BANK04_SHA256: &str = "f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72";

fn json_keys(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .expect("JSON object")
        .keys()
        .cloned()
        .collect()
}

fn key_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn assert_no_absolute_paths(label: &str, json: &str) {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let temp_dir = std::env::temp_dir();
    assert!(
        !json.contains(manifest_dir),
        "{label} leaked manifest dir path"
    );
    assert!(
        !json.contains(temp_dir.to_string_lossy().as_ref()),
        "{label} leaked temp dir path"
    );
    assert!(!json.contains("/home/"), "{label} leaked /home/ path");
    assert!(
        !json.contains("\\Users\\"),
        "{label} leaked Windows user path"
    );
}

fn assert_no_truthy_proof_claims(label: &str, value: &Value) {
    const FORBIDDEN_TRUE: [&str; 7] = [
        "persistedVerified",
        "dspEffectVerified",
        "hardwareValidated",
        "writesPerformed",
        "stateMutated",
        "hardwareAccess",
        "networkAccess",
    ];
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if FORBIDDEN_TRUE.contains(&key.as_str()) {
                    assert!(
                        child != &Value::Bool(true),
                        "{label} has forbidden true claim {key}"
                    );
                }
                assert_no_truthy_proof_claims(label, child);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_truthy_proof_claims(label, item);
            }
        }
        _ => {}
    }
}

fn serialized_no_proof_claims<T: serde::Serialize>(label: &str, value: &T) -> Value {
    let json = serde_json::to_value(value).expect("serialize");
    let text = serde_json::to_string(&json).expect("stringify");
    assert_no_absolute_paths(label, &text);
    assert_no_truthy_proof_claims(label, &json);
    json
}

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    std::env::temp_dir().join(format!("zac-studio-{tag}-{}-{nanos}", std::process::id()))
}

#[test]
fn connection_reports_simulator_identity_fixtures_and_read_only() {
    let service = StudioService::new();
    let connection = service.connection().expect("connection");
    assert!(connection.ok);
    assert!(connection.simulated);
    assert_eq!(connection.transport, "simulator");
    assert!(connection.read_only);
    assert_eq!(connection.app_version, "0.1.0");
    assert_eq!(connection.contract_version, 1);
    assert_eq!(connection.fixture_source, "default-export-01");

    assert_eq!(connection.device.identity, "0483:5750");
    assert_eq!(connection.device.vendor_id, Some(0x0483));
    assert_eq!(connection.device.product_id, Some(0x5750));
    assert_eq!(connection.device.firmware, "MLPH-EV1.03");
    assert_eq!(connection.device.serial, "ZAC009-SIMULATOR");
    assert_eq!(connection.device.state, "ready");
    assert_eq!(connection.device.mode, None);
    assert_eq!(connection.device.mode_status, "unknown");
    assert!(connection.device.read_only);
    assert_eq!(connection.device.write_policy, "read-only");

    assert_eq!(connection.fixtures.len(), 2);
    let bank03 = &connection.fixtures[0];
    assert_eq!(bank03.name, "python-zac009/export-01/bank-03.bin");
    assert_eq!(bank03.sha256, BANK03_SHA256);
    assert_eq!(bank03.expected_sha256, BANK03_SHA256);
    assert_eq!(bank03.size, 1440);
    assert_eq!(bank03.evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(bank03.mode, 2);
    assert_eq!(bank03.firmware_version, "MLPH-EV1.03");
    assert!(bank03.provenance.contains("mode-02 Bank03 export"));
    assert!(bank03.limitations.contains("diagnostic-only"));

    let bank04 = &connection.fixtures[1];
    assert_eq!(bank04.name, "python-zac009/export-01/bank-04.bin");
    assert_eq!(bank04.sha256, BANK04_SHA256);
    assert_eq!(bank04.expected_sha256, BANK04_SHA256);
    assert_eq!(bank04.size, 2960);
    assert_eq!(bank04.evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(bank04.mode, 2);
    assert!(bank04.provenance.contains("mode-02 Bank04 export"));
    assert!(
        bank04.limitations.contains("persisted_verified=false")
            || bank04.limitations.contains("persistence")
    );

    assert_eq!(connection.globals.source, "simulator-default");
    assert!(connection.globals.not_device_capture);
    assert_eq!(connection.globals.size, 24);
    assert_eq!(connection.globals.raw_hex.len(), 48);
    assert_eq!(connection.globals.sha256, sha256_hex(&DEFAULT_GLOBALS));
    assert!(connection.globals.note.contains("not a captured device"));

    assert_eq!(connection.protocol.report_size, 64);
    assert_eq!(connection.protocol.expected_firmware, "MLPH-EV1.03");
    assert_eq!(connection.protocol.expected_identity, "0483:5750");
    assert!(connection.protocol.firmware_matches_expected);
    assert!(connection.protocol.identity_matches_expected);
    assert!(connection.protocol.session_version_verified);

    assert!(!connection.verification.persisted_verified);
    assert!(!connection.verification.dsp_effect_verified);
    assert!(!connection.verification.hardware_validated);
    assert!(!connection.warnings.is_empty());
    assert!(!connection.limitations.is_empty());
}

#[test]
fn connection_json_has_exact_contract_keys() {
    let service = StudioService::new();
    let connection = service.connection().expect("connection");
    let value = serialized_no_proof_claims("connection", &connection);

    assert_eq!(
        json_keys(&value),
        key_set(&[
            "appVersion",
            "contractVersion",
            "device",
            "fixtureSource",
            "fixtures",
            "globals",
            "limitations",
            "ok",
            "protocol",
            "readOnly",
            "simulated",
            "transport",
            "verification",
            "warnings",
        ])
    );
    assert_eq!(
        json_keys(&value["device"]),
        key_set(&[
            "firmware",
            "identity",
            "mode",
            "modeStatus",
            "productId",
            "readOnly",
            "serial",
            "state",
            "vendorId",
            "writePolicy",
        ])
    );
    let fixtures = value["fixtures"].as_array().expect("fixtures array");
    assert_eq!(fixtures.len(), 2);
    for fixture in fixtures {
        assert_eq!(
            json_keys(fixture),
            key_set(&[
                "evidenceClass",
                "expectedSha256",
                "firmwareVersion",
                "limitations",
                "mode",
                "name",
                "provenance",
                "sha256",
                "size",
            ])
        );
    }
    assert_eq!(
        json_keys(&value["globals"]),
        key_set(&[
            "notDeviceCapture",
            "note",
            "rawHex",
            "sha256",
            "size",
            "source"
        ])
    );
    assert_eq!(
        json_keys(&value["protocol"]),
        key_set(&[
            "expectedFirmware",
            "expectedIdentity",
            "firmwareMatchesExpected",
            "framing",
            "identityMatchesExpected",
            "name",
            "reportSize",
            "sessionVersionVerified",
        ])
    );
    assert_eq!(
        json_keys(&value["verification"]),
        key_set(&[
            "dspEffectVerified",
            "hardwareValidated",
            "persistedVerified"
        ])
    );
    assert!(value["device"]["mode"].is_null());
    assert_eq!(value["device"]["modeStatus"], "unknown");
    assert_eq!(value["simulated"], true);
    assert_eq!(value["transport"], "simulator");
    assert_eq!(value["readOnly"], true);
    assert_eq!(value["device"]["readOnly"], true);
}

#[test]
fn diagnostics_is_safe_and_tracks_read_only_session() {
    let service = StudioService::new();
    let diagnostics = service.diagnostics();
    assert!(diagnostics.ok);
    assert!(diagnostics.simulated);
    assert_eq!(diagnostics.transport, "simulator");
    assert!(diagnostics.read_only);
    assert!(diagnostics.service_ready);
    assert!(diagnostics.failure.is_none());
    assert!(diagnostics.device.is_some());
    let session = diagnostics.session.as_ref().expect("session info");
    assert_eq!(session.write_policy, "read-only");
    assert!(session.verified);
    assert!(!session.faulted);
    assert!(!session.closed);
    assert!(session.device_identity_matches);
    assert_eq!(session.write_recovery_state, "clear");
    assert!(!session.dsp_effect_verified);
    assert!(!session.persisted_verified);
    assert_eq!(session.read_calls, 0);
    assert!(!diagnostics.hardware_access);
    assert!(!diagnostics.network_access);
    assert!(!diagnostics.persistence_enabled);
    assert!(!diagnostics.verification.persisted_verified);
    assert!(!diagnostics.verification.dsp_effect_verified);
    assert!(!diagnostics.verification.hardware_validated);
    assert_eq!(
        diagnostics.evidence.classes,
        vec![
            "VERIFIED_STATIC",
            "VERIFIED_RUNTIME",
            "OFFLINE_EMULATED",
            "INFERRED",
            "UNKNOWN"
        ]
    );
    assert_eq!(diagnostics.evidence.auxiliary_markers, vec!["SYNTHETIC"]);
    assert!(
        diagnostics
            .unsupported
            .iter()
            .any(|item| item.contains("USB/HID transport"))
    );
    assert!(
        diagnostics
            .unsupported
            .iter()
            .any(|item| item.contains("Limiter"))
    );
    assert_eq!(diagnostics.fixtures.len(), 2);
    assert!(diagnostics.globals.is_some());

    let value = serialized_no_proof_claims("diagnostics", &diagnostics);
    assert_eq!(
        json_keys(&value),
        key_set(&[
            "appVersion",
            "contractVersion",
            "device",
            "evidence",
            "failure",
            "fixtureSource",
            "fixtures",
            "globals",
            "hardwareAccess",
            "limitations",
            "networkAccess",
            "ok",
            "persistenceEnabled",
            "readOnly",
            "serviceReady",
            "session",
            "simulated",
            "transport",
            "unsupported",
            "verification",
            "warnings",
        ])
        .into_iter()
        .filter(|key| key != "failure")
        .collect()
    );
    assert_eq!(
        json_keys(&value["session"]),
        key_set(&[
            "closed",
            "deviceIdentityMatches",
            "dspEffectVerified",
            "faulted",
            "persistedVerified",
            "readCalls",
            "verified",
            "writePolicy",
            "writeRecoveryState",
        ])
    );
    assert_eq!(
        json_keys(&value["evidence"]),
        key_set(&["auxiliaryMarkers", "classes", "note", "source"])
    );

    service.read_channel("H1").expect("H1 read");
    let diagnostics_after = service.diagnostics();
    assert_eq!(
        diagnostics_after.session.expect("session").read_calls,
        1,
        "successful channel read increments read counter"
    );
}

#[test]
fn read_channel_h1_decodes_typed_fields_and_raw_records() {
    let service = StudioService::new();
    let channel = service.read_channel("H1").expect("H1 read");
    assert!(channel.ok);
    assert!(channel.simulated);
    assert_eq!(channel.transport, "simulator");
    assert!(channel.read_only);
    assert_eq!(channel.channel, "H1");
    assert_eq!(channel.channel_number, 1);
    assert_eq!(channel.block_index, 0);
    assert_eq!(channel.group, 4);
    assert_eq!(channel.block_size, 296);
    assert_eq!(channel.block_sha256.len(), 64);
    assert_eq!(channel.raw_hex.len(), 592);
    assert_eq!(channel.records.len(), 37);

    let raw_hex_bytes = channel.raw_hex.as_bytes();
    let first_band_freq = u16::from_le_bytes([
        u8::from_str_radix(&channel.records[0].raw_hex[0..2], 16).expect("hex"),
        u8::from_str_radix(&channel.records[0].raw_hex[2..4], 16).expect("hex"),
    ]);
    assert_eq!(channel.peq.bands[0].freq.raw, first_band_freq);
    assert_eq!(
        channel
            .records
            .iter()
            .map(|record| record.raw_hex.as_str())
            .collect::<String>(),
        channel.raw_hex
    );
    assert!(raw_hex_bytes.len() == 592);

    let kinds: Vec<&str> = channel
        .records
        .iter()
        .map(|record| record.kind.as_str())
        .collect();
    assert!(kinds[..=30].iter().all(|kind| *kind == "peq"));
    assert_eq!(kinds[31], "output");
    assert_eq!(kinds[32], "crossover");
    assert_eq!(kinds[33], "routing");
    assert_eq!(kinds[34], "unknown");
    assert_eq!(kinds[35], "unknown");
    assert_eq!(kinds[36], "unknown");
    assert_eq!(channel.records[31].record, 31);
    assert_eq!(channel.records[31].offset, 248);
    assert_eq!(channel.records[32].offset, 256);
    assert_eq!(channel.records[33].offset, 264);

    assert_eq!(channel.output.record, 31);
    assert_eq!(channel.output.offset, 248);
    assert_eq!(channel.output.raw_hex.len(), 16);
    assert_eq!(
        channel.output.enable.raw_hex,
        format!("0x{:02x}", channel.output.enable.raw)
    );
    assert_eq!(
        channel.output.unknown_bytes.eq_on_raw,
        u8::from_str_radix(&channel.output.raw_hex[12..14], 16).expect("hex")
    );
    assert_eq!(
        channel.output.unknown_bytes.eq_preset_raw,
        u8::from_str_radix(&channel.output.raw_hex[14..16], 16).expect("hex")
    );
    assert_eq!(channel.output.unknown_bytes.eq_on_evidence_class, "UNKNOWN");
    assert_eq!(
        channel.output.unknown_bytes.eq_preset_evidence_class,
        "UNKNOWN"
    );
    assert_eq!(channel.output.gain.verified_window_min, 480);
    assert_eq!(channel.output.gain.verified_window_max, 600);
    assert_eq!(
        channel.output.time.tested_safe_raw_values,
        vec![0, 5, 10, 20]
    );
    assert_eq!(
        channel.output.time.dcp680_legacy_confidence,
        "unverified-peer"
    );
    assert!(channel.output.gain.evidence_class == "VERIFIED_RUNTIME");
    assert!(channel.output.time.functional_evidence_class == "VERIFIED_RUNTIME");
    assert!(channel.output.time.encoding_evidence_class == "INFERRED");

    assert_eq!(channel.peq.band_count, 31);
    assert_eq!(channel.peq.bands.len(), 31);
    assert_eq!(channel.peq.tail_hex.len(), 96);
    assert_eq!(channel.peq.verified_scope.channel, "H3");
    assert_eq!(channel.peq.verified_scope.block, 2);
    assert_eq!(channel.peq.verified_scope.record, 17);
    assert!(
        channel
            .peq
            .bands
            .iter()
            .all(|band| band.raw_hex.len() == 16)
    );
    assert!(
        channel
            .peq
            .bands
            .iter()
            .all(|band| band.pad.evidence_class == "UNKNOWN")
    );
    assert!(
        channel
            .peq
            .bands
            .iter()
            .all(|band| !band.runtime_verified_scope)
    );
    assert_eq!(channel.peq.bands[0].record, 0);
    assert_eq!(channel.peq.bands[0].offset, 0);
    assert_eq!(channel.peq.bands[30].record, 30);
    assert_eq!(channel.peq.bands[30].offset, 240);
    assert!(channel.peq.bands[0].freq.evidence_class == "VERIFIED_RUNTIME");
    assert!(channel.peq.bands[0].freq.encoding_evidence_class == "INFERRED");
    assert_eq!(channel.peq.bands[0].pad.hex.len(), 4);

    assert_eq!(channel.crossover.record, 32);
    assert_eq!(channel.crossover.offset, 256);
    assert_eq!(channel.crossover.raw_hex.len(), 16);
    assert!(!channel.crossover.toggles_supported);
    assert_eq!(channel.crossover.raw_hex.len(), 16);

    assert_eq!(channel.routing.record, 33);
    assert_eq!(channel.routing.offset, 264);
    assert_eq!(channel.routing.output, Some(0));
    assert_eq!(channel.routing.lanes.len(), 8);
    assert!(!channel.routing.runtime_verified_scope);
    assert!(
        channel
            .routing
            .lanes
            .iter()
            .all(|lane| lane.raw_hex.len() == 4)
    );

    assert_eq!(channel.unknown_records.len(), 3);
    let unknown_records: Vec<u8> = channel
        .unknown_records
        .iter()
        .map(|record| record.record)
        .collect();
    assert_eq!(unknown_records, vec![34, 35, 36]);
    for record in &channel.unknown_records {
        assert_eq!(record.evidence_class, "UNKNOWN");
        assert!(record.read_only);
        assert_eq!(record.raw_hex.len(), 16);
        assert!(!record.note.is_empty());
        let expected_raw =
            &channel.raw_hex[usize::from(record.record) * 16..usize::from(record.record) * 16 + 16];
        assert_eq!(record.raw_hex, expected_raw);
    }

    assert!(!channel.evidence.is_empty());
    let evidence_fields: Vec<&str> = channel
        .evidence
        .iter()
        .map(|entry| entry.field.as_str())
        .collect();
    assert!(evidence_fields.contains(&"eq.freq"));
    assert!(evidence_fields.contains(&"r34"));
    assert!(evidence_fields.contains(&"routing.lanes"));
    assert_eq!(channel.unsupported.len(), 5);
    assert!(
        channel
            .unsupported
            .iter()
            .any(|note| note.contains("LIMITER_SUPPORTED=false"))
    );
    assert!(!channel.limitations.is_empty());
    assert!(!channel.verification.persisted_verified);
    assert!(!channel.verification.dsp_effect_verified);
    assert!(!channel.verification.hardware_validated);

    let value = serialized_no_proof_claims("channel H1", &channel);
    assert_eq!(
        json_keys(&value),
        key_set(&[
            "blockIndex",
            "blockSha256",
            "blockSize",
            "channel",
            "channelNumber",
            "crossover",
            "evidence",
            "group",
            "limitations",
            "ok",
            "output",
            "peq",
            "rawHex",
            "readOnly",
            "records",
            "routing",
            "simulated",
            "transport",
            "unknownRecords",
            "unsupported",
            "verification",
        ])
    );
    assert_eq!(
        json_keys(&value["output"]),
        key_set(&[
            "enable",
            "gain",
            "offset",
            "polarity",
            "rawHex",
            "record",
            "time",
            "unknownBytes"
        ])
    );
    assert_eq!(
        json_keys(&value["peq"]),
        key_set(&["bandCount", "bands", "tailHex", "verifiedScope"])
    );
    assert_eq!(
        json_keys(&value["peq"]["bands"][0]),
        key_set(&[
            "bandwidth",
            "freq",
            "gain",
            "offset",
            "pad",
            "rawHex",
            "record",
            "runtimeVerifiedScope",
        ])
    );
    assert_eq!(
        json_keys(&value["crossover"]),
        key_set(&[
            "hpfFreq",
            "hpfSlope",
            "hpfType",
            "lpfFreq",
            "lpfSlope",
            "lpfType",
            "note",
            "offset",
            "rawHex",
            "record",
            "togglesSupported",
        ])
    );
    assert_eq!(
        json_keys(&value["routing"]),
        key_set(&[
            "activeLanes",
            "hypothesis",
            "lanes",
            "offLanes",
            "offset",
            "output",
            "outsideVerifiedValues",
            "rawHex",
            "record",
            "runtimeVerifiedScope",
        ])
    );
}

#[test]
fn read_channel_supports_all_public_channels_and_verified_scopes() {
    let service = StudioService::new();
    for number in 1..=10_u8 {
        let input = format!("h{number}");
        let channel = service.read_channel(&input).expect("channel read");
        assert_eq!(channel.channel, format!("H{number}"));
        assert_eq!(channel.channel_number, number);
        assert_eq!(channel.block_index, number - 1);
        assert_eq!(channel.raw_hex.len(), 592);
        if number == 3 {
            assert!(channel.peq.bands[17].runtime_verified_scope);
            assert!(!channel.peq.bands[16].runtime_verified_scope);
            assert!(!channel.routing.runtime_verified_scope);
        }
        if number == 8 {
            assert!(channel.routing.runtime_verified_scope);
        }
    }
    let padded = service.read_channel("  H2  ").expect("trimmed read");
    assert_eq!(padded.channel, "H2");
}

#[test]
fn invalid_channel_errors_are_structured_and_never_panic() {
    let service = StudioService::new();
    let cases = [
        "",
        "   ",
        "H0",
        "H11",
        "0",
        "11",
        "true",
        "false",
        "H-1",
        "block0",
        "H1 extra",
        "H999999999999999999999999",
        "🧪",
    ];
    for input in cases {
        let error = service
            .read_channel(input)
            .expect_err("invalid channel must fail");
        assert_eq!(error.code, "invalid_channel", "input {input:?}");
        assert!(error.message.contains("H1..H10"));
        let details = error.details.as_ref().expect("details");
        assert_eq!(details["channel"], Value::from(input));
        let allowed = details["allowed"].as_array().expect("allowed array");
        assert_eq!(allowed.len(), 10);
        assert_eq!(allowed[0], Value::from("H1"));
        assert_eq!(allowed[9], Value::from("H10"));
        let value = serialized_no_proof_claims("invalid channel", &error);
        assert_eq!(json_keys(&value), key_set(&["code", "details", "message"]));
    }
}

#[test]
fn fixture_load_failure_is_actionable_and_path_free() {
    let missing_dir = unique_temp_dir("missing-fixtures");
    let service = StudioService::with_fixture_dir(&missing_dir);
    let error = service
        .connection()
        .expect_err("missing fixtures must fail");
    assert_eq!(error.code, "fixture_load_failed");
    assert!(error.message.contains("bank-03.bin"));
    assert!(error.message.contains("ZAC_STUDIO_FIXTURE_DIR"));
    let details = error.details.as_ref().expect("details");
    assert_eq!(
        details["fixture"],
        Value::from("python-zac009/export-01/bank-03.bin")
    );
    assert_eq!(details["reason"], Value::from("io_error"));
    let error_json = serialized_no_proof_claims("fixture error", &error);
    assert_eq!(
        json_keys(&error_json),
        key_set(&["code", "details", "message"])
    );
    let error_text = serde_json::to_string(&error_json).expect("stringify");
    assert!(!error_text.contains(missing_dir.to_string_lossy().as_ref()));

    // Input validation still happens before the service-ready check.
    let invalid = service.read_channel("H0").expect_err("H0 invalid");
    assert_eq!(invalid.code, "invalid_channel");
    let valid_but_not_ready = service.read_channel("H1").expect_err("service not ready");
    assert_eq!(valid_but_not_ready.code, "fixture_load_failed");

    let diagnostics = service.diagnostics();
    assert!(diagnostics.ok);
    assert!(diagnostics.simulated);
    assert!(!diagnostics.service_ready);
    let failure = diagnostics.failure.as_ref().expect("failure summary");
    assert_eq!(failure.code, "fixture_load_failed");
    assert!(diagnostics.device.is_none());
    assert!(diagnostics.session.is_none());
    assert!(diagnostics.fixtures.is_empty());
    assert!(diagnostics.globals.is_none());
    assert!(!diagnostics.hardware_access);
    let value = serialized_no_proof_claims("failed diagnostics", &diagnostics);
    assert_eq!(value["failure"]["code"], Value::from("fixture_load_failed"));
}

#[test]
fn fixture_size_and_hash_mismatches_report_safe_details() {
    let dir = unique_temp_dir("bad-fixtures");
    fs::create_dir_all(&dir).expect("create temp fixture dir");
    fs::write(dir.join("bank-03.bin"), b"bad").expect("write bad bank-03");
    let service = StudioService::with_fixture_dir(&dir);
    let error = service.connection().expect_err("size mismatch must fail");
    assert_eq!(error.code, "fixture_load_failed");
    let details = error.details.as_ref().expect("details");
    assert_eq!(details["reason"], Value::from("size_mismatch"));
    assert_eq!(
        details["fixture"],
        Value::from("python-zac009/export-01/bank-03.bin")
    );
    assert_eq!(details["expectedSize"], Value::from(1440));
    assert_eq!(details["actualSize"], Value::from(3));
    let json_text = serde_json::to_string(&error).expect("stringify");
    assert!(!json_text.contains(dir.to_string_lossy().as_ref()));

    // Correct size, wrong bytes => SHA-256 mismatch with expected/actual hashes.
    fs::write(dir.join("bank-03.bin"), vec![1_u8; 1440]).expect("write non-matching bank-03");
    let service = StudioService::with_fixture_dir(&dir);
    let error = service.connection().expect_err("hash mismatch must fail");
    let details = error.details.as_ref().expect("details");
    assert_eq!(details["reason"], Value::from("sha256_mismatch"));
    assert_eq!(details["expectedSha256"], Value::from(BANK03_SHA256));
    assert_eq!(
        details["actualSha256"].as_str().map(str::len),
        Some(64),
        "actual hash is reported"
    );
    let json_text = serde_json::to_string(&error).expect("stringify");
    assert!(!json_text.contains(dir.to_string_lossy().as_ref()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_channel_response_types_expose_no_write_or_persistence_fields() {
    let service = StudioService::new();
    let channel: ChannelReadResponse = service.read_channel("H1").expect("H1 read");
    let value = serde_json::to_value(&channel).expect("serialize");
    let text = value.to_string();
    for forbidden in [
        "\"apply\"",
        "\"writePlan\"",
        "\"restore\"",
        "\"writable\":true",
        "\"connectsHardware\":true",
    ] {
        assert!(
            !text.contains(forbidden),
            "unexpected field/value {forbidden}"
        );
    }
    let connection: ConnectionResponse = service.connection().expect("connection");
    let connection_text = serde_json::to_string(&connection).expect("serialize");
    assert!(!connection_text.contains("\"writable\":true"));
    assert!(!connection_text.contains("\"hardwareValidated\":true"));
    let diagnostics: DiagnosticsResponse = service.diagnostics();
    assert!(!diagnostics.persistence_enabled);
}

#[test]
fn error_serialization_omits_none_details_and_has_stable_keys() {
    let error = StudioError::new("internal_error", "example");
    let value = serde_json::to_value(&error).expect("serialize");
    assert_eq!(json_keys(&value), key_set(&["code", "message"]));
}

#[test]
fn overview_returns_all_ten_channels_with_deterministic_export_values() {
    let service = StudioService::new();
    let before = service.diagnostics().session.expect("session").read_calls;
    let overview = service.overview().expect("overview");
    assert!(overview.ok);
    assert!(overview.simulated);
    assert_eq!(overview.transport, "simulator");
    assert!(overview.read_only);
    assert_eq!(overview.app_version, "0.1.0");
    assert_eq!(overview.contract_version, 1);
    assert_eq!(overview.fixture_source, "default-export-01");
    assert_eq!(overview.device_mode, None);
    assert_eq!(overview.device_mode_status, "unknown");
    assert!(overview.fixture_mode_note.contains("export mode 2"));
    assert!(
        overview
            .fixture_mode_note
            .contains("not a device/preset mode")
    );
    assert!(!overview.limiter_supported);
    assert!(!overview.verification.persisted_verified);
    assert!(!overview.verification.dsp_effect_verified);
    assert!(!overview.verification.hardware_validated);
    assert!(!overview.warnings.is_empty());
    assert!(!overview.limitations.is_empty());
    assert!(
        overview
            .unsupported
            .iter()
            .any(|note| note.contains("LIMITER_SUPPORTED=false"))
    );

    assert_eq!(overview.globals.source, "simulator-default");
    assert!(overview.globals.not_device_capture);
    assert_eq!(
        overview.globals.raw_hex,
        "04000100000000003c00190000320100060c0f1216170000"
    );
    assert_eq!(overview.globals.size, 24);
    assert_eq!(overview.globals.sha256, sha256_hex(&DEFAULT_GLOBALS));
    assert_eq!(overview.globals.g0.raw_hex, "0400010000000000");
    assert_eq!(overview.globals.g0.mode.raw, 4);
    assert_eq!(overview.globals.g0.mode.raw_hex, "0x04");
    assert_eq!(overview.globals.g0.mode.label, "UNKNOWN");
    assert_eq!(overview.globals.g0.mode.evidence_class, "UNKNOWN");
    assert_eq!(overview.globals.g0.flags.raw, 1);
    assert_eq!(overview.globals.g0.flags.raw_hex, "0x01");
    assert!(overview.globals.g0.flags.boot_ready_bit0);
    assert!(!overview.globals.g0.flags.peer_status_bit1);
    assert_eq!(overview.globals.g0.flags.evidence_class, "VERIFIED_STATIC");
    assert_eq!(overview.globals.g0.unknown_bytes_hex, "000000000000");
    assert_eq!(overview.globals.g1.raw_hex, "3c00190000320100");
    assert_eq!(overview.globals.g1.level.raw, 60);
    assert_eq!(overview.globals.g1.level.raw_hex, "0x003c");
    assert!((overview.globals.g1.level.panel_level - 60.0).abs() < f64::EPSILON);
    assert_eq!(overview.globals.g1.level.gain_db_approximation, -6);
    assert!(overview.globals.g1.level.in_runtime_verified_window);
    assert_eq!(overview.globals.g1.level.evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(overview.globals.g1.gate.raw, 1);
    assert_eq!(overview.globals.g1.gate.raw_hex, "0x01");
    assert!(overview.globals.g1.gate.open);
    assert_eq!(overview.globals.g1.gate.evidence_class, "VERIFIED_STATIC");
    assert_eq!(overview.globals.g1.unknown_bytes_hex, "1900003200");
    assert_eq!(overview.globals.g2.raw_hex, "060c0f1216170000");
    assert_eq!(overview.globals.g2.evidence_class, "UNKNOWN");

    assert_eq!(overview.channels.len(), 10);
    for (index, channel) in overview.channels.iter().enumerate() {
        let number = u8::try_from(index + 1).expect("channel number");
        assert_eq!(channel.channel, format!("H{number}"));
        assert_eq!(channel.channel_number, number);
        assert_eq!(channel.block_index, number - 1);
        assert_eq!(channel.block_sha256.len(), 64);
        assert_eq!(channel.peq.slot_count, 31);
        assert_eq!(channel.peq.decoded_band_count, 31);
        assert_eq!(channel.peq.functional_evidence_class, "VERIFIED_RUNTIME");
        assert_eq!(channel.peq.encoding_evidence_class, "INFERRED");
        assert_eq!(channel.peq.pad_evidence_class, "UNKNOWN");
        assert_eq!(channel.peq.verified_scope.channel, "H3");
        assert_eq!(channel.peq.verified_scope.block, 2);
        assert_eq!(channel.peq.verified_scope.record, 17);
        assert_eq!(
            channel.peq.runtime_verified_scope_band_count,
            u8::from(number == 3)
        );
        assert!(!channel.unknown.limiter_supported);
        assert_eq!(channel.unknown.records.len(), 3);
        for (offset, record) in channel.unknown.records.iter().enumerate() {
            assert_eq!(
                record.record,
                34 + u8::try_from(offset).expect("record offset")
            );
            assert_eq!(record.raw_hex.len(), 16);
            assert_eq!(record.evidence_class, "UNKNOWN");
            assert!(record.read_only);
        }
        assert_eq!(channel.crossover.record, 32);
        assert!(!channel.crossover.toggles_supported);
        assert_eq!(channel.routing.record, 33);
        assert_eq!(channel.routing.runtime_verified_scope, number == 8);
        assert_eq!(channel.output.record, 31);
        assert!(channel.output.enable.within_verified_values);
        assert!(channel.output.polarity.within_verified_values);
        assert!(channel.output.gain.in_verified_window);
    }

    let h1 = &overview.channels[0];
    assert_eq!(h1.output.raw_hex, "0000580200000106");
    assert_eq!(h1.output.enable.raw, 0);
    assert_eq!(h1.output.enable.raw_hex, "0x00");
    assert_eq!(h1.output.enable.enabled, Some(false));
    assert_eq!(h1.output.enable.evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(h1.output.polarity.raw, 0);
    assert_eq!(h1.output.polarity.label, "Normal");
    assert_eq!(h1.output.polarity.inverted, Some(false));
    assert_eq!(h1.output.gain.raw, 600);
    assert!(h1.output.gain.gain_db.abs() < f64::EPSILON);
    assert_eq!(h1.output.gain.evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(h1.output.gain.verified_window_min, 480);
    assert_eq!(h1.output.gain.verified_window_max, 600);
    assert_eq!(h1.output.time.raw, 0);
    assert!(h1.output.time.runtime_verified_value);
    assert_eq!(h1.output.time.functional_evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(h1.output.time.encoding_evidence_class, "INFERRED");
    assert_eq!(h1.output.time.dcp680_evidence_class, "INFERRED");
    assert_eq!(h1.output.time.max_delay_evidence_class, "UNKNOWN");
    assert_eq!(h1.output.time.persistence_evidence_class, "UNKNOWN");
    assert_eq!(h1.output.time.tested_safe_raw_values, vec![0, 5, 10, 20]);
    assert_eq!(h1.output.unknown_bytes.hex, "0106");
    assert_eq!(h1.output.unknown_bytes.eq_on_hex, "0x01");
    assert_eq!(h1.output.unknown_bytes.eq_preset_hex, "0x06");
    assert_eq!(h1.output.unknown_bytes.eq_on_evidence_class, "UNKNOWN");
    assert_eq!(h1.output.unknown_bytes.eq_preset_evidence_class, "UNKNOWN");
    assert_eq!(h1.peq.non_flat_gain_band_count, 12);
    assert!((h1.peq.min_gain_db + 0.4).abs() < 1e-9);
    assert!((h1.peq.max_gain_db - 7.1).abs() < 1e-9);
    assert_eq!(h1.crossover.hpf.freq_hz, 20);
    assert_eq!(h1.crossover.hpf.freq_raw, 20);
    assert!(!h1.crossover.hpf.freq_runtime_verified_value);
    assert_eq!(h1.crossover.hpf.freq_evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(h1.crossover.hpf.type_raw_hex, "0x00");
    assert_eq!(h1.crossover.hpf.type_evidence_class, "UNKNOWN");
    assert_eq!(h1.crossover.hpf.slope_raw_hex, "0x01");
    assert_eq!(h1.crossover.hpf.slope_evidence_class, "INFERRED");
    assert_eq!(h1.crossover.lpf.freq_hz, 16000);
    assert!(h1.crossover.lpf.freq_runtime_verified_value);
    assert_eq!(h1.crossover.lpf.type_evidence_class, "UNKNOWN");
    assert_eq!(h1.crossover.lpf.slope_evidence_class, "UNKNOWN");
    assert_eq!(h1.routing.output, Some(0));
    assert_eq!(h1.routing.active_lanes, vec![4, 5, 6, 7]);
    assert_eq!(h1.routing.off_lanes, vec![0, 1, 2, 3]);
    assert!(h1.routing.outside_verified_values.is_empty());
    assert_eq!(h1.routing.lane_evidence_class, "VERIFIED_RUNTIME");
    assert_eq!(h1.routing.lane_semantics_evidence_class, "INFERRED");
    assert!(!h1.routing.runtime_verified_scope);
    assert!(h1.routing.hypothesis.contains("unverified hypothesis"));
    assert_eq!(h1.unknown.records[0].raw_hex, "01003800f4010100");
    assert_eq!(h1.unknown.records[1].raw_hex, "a4013800f4010000");
    assert_eq!(h1.unknown.records[2].raw_hex, "0000000000000000");

    assert_eq!(overview.channels[2].output.enable.enabled, Some(true));
    assert_eq!(overview.channels[2].output.enable.raw_hex, "0x01");
    assert_eq!(
        overview.channels[2].peq.runtime_verified_scope_band_count,
        1
    );
    assert_eq!(overview.channels[4].peq.non_flat_gain_band_count, 0);
    assert!(overview.channels[4].peq.min_gain_db.abs() < 1e-9);
    assert!(overview.channels[4].peq.max_gain_db.abs() < 1e-9);
    assert!(overview.channels[4].routing.active_lanes.is_empty());
    assert_eq!(overview.channels[4].routing.off_lanes.len(), 8);
    assert_eq!(overview.channels[5].crossover.hpf.freq_hz, 1000);
    assert!(
        overview.channels[5]
            .crossover
            .hpf
            .freq_runtime_verified_value
    );
    assert_eq!(overview.channels[5].routing.active_lanes, vec![2, 3]);
    assert!(overview.channels[7].routing.runtime_verified_scope);
    assert_eq!(overview.channels[8].peq.non_flat_gain_band_count, 21);
    assert_eq!(
        overview.channels[9].routing.active_lanes,
        vec![0, 1, 2, 3, 4, 5, 6, 7]
    );
    assert!(
        overview.channels[9]
            .routing
            .outside_verified_values
            .is_empty()
    );

    let after = service.diagnostics().session.expect("session").read_calls;
    assert_eq!(after - before, 13, "3 globals + 10 channel block reads");

    let first = serde_json::to_value(&overview).expect("serialize overview");
    let repeat = service.overview().expect("repeat overview");
    assert_eq!(
        first,
        serde_json::to_value(&repeat).expect("serialize repeated overview"),
        "overview output is deterministic"
    );
}

#[test]
fn overview_json_has_exact_contract_keys() {
    let service = StudioService::new();
    let overview = service.overview().expect("overview");
    let value = serialized_no_proof_claims("overview", &overview);
    assert_eq!(
        json_keys(&value),
        key_set(&[
            "appVersion",
            "channels",
            "contractVersion",
            "deviceMode",
            "deviceModeStatus",
            "fixtureModeNote",
            "fixtureSource",
            "globals",
            "limitations",
            "limiterSupported",
            "ok",
            "readOnly",
            "simulated",
            "transport",
            "unsupported",
            "verification",
            "warnings",
        ])
    );
    assert!(value["deviceMode"].is_null());
    assert_eq!(value["deviceModeStatus"], "unknown");
    assert_eq!(value["simulated"], true);
    assert_eq!(value["transport"], "simulator");
    assert_eq!(value["readOnly"], true);
    assert_eq!(value["limiterSupported"], false);
    assert_eq!(
        value["verification"],
        json!({
            "persistedVerified": false,
            "dspEffectVerified": false,
            "hardwareValidated": false,
        })
    );
    assert_eq!(
        json_keys(&value["globals"]),
        key_set(&[
            "g0",
            "g1",
            "g2",
            "notDeviceCapture",
            "note",
            "rawHex",
            "sha256",
            "size",
            "source",
        ])
    );
    assert_eq!(
        json_keys(&value["globals"]["g0"]),
        key_set(&["flags", "mode", "rawHex", "unknownBytesHex"])
    );
    assert_eq!(
        json_keys(&value["globals"]["g0"]["mode"]),
        key_set(&["evidenceClass", "label", "raw", "rawHex"])
    );
    assert_eq!(
        json_keys(&value["globals"]["g0"]["flags"]),
        key_set(&[
            "bootReadyBit0",
            "evidenceClass",
            "peerStatusBit1",
            "raw",
            "rawHex",
        ])
    );
    assert_eq!(
        json_keys(&value["globals"]["g1"]),
        key_set(&["gate", "level", "rawHex", "unknownBytesHex"])
    );
    assert_eq!(
        json_keys(&value["globals"]["g1"]["level"]),
        key_set(&[
            "evidenceClass",
            "gainDbApproximation",
            "inRuntimeVerifiedWindow",
            "panelLevel",
            "raw",
            "rawHex",
        ])
    );
    assert_eq!(
        json_keys(&value["globals"]["g1"]["gate"]),
        key_set(&["evidenceClass", "open", "raw", "rawHex"])
    );
    assert_eq!(
        json_keys(&value["globals"]["g2"]),
        key_set(&["evidenceClass", "note", "rawHex"])
    );

    let channels = value["channels"].as_array().expect("channels array");
    assert_eq!(channels.len(), 10);
    for (index, channel) in channels.iter().enumerate() {
        assert_eq!(
            json_keys(channel),
            key_set(&[
                "blockIndex",
                "blockSha256",
                "channel",
                "channelNumber",
                "crossover",
                "output",
                "peq",
                "routing",
                "unknown",
            ]),
            "channel[{index}] keys"
        );
        assert_eq!(
            json_keys(&channel["output"]),
            key_set(&[
                "enable",
                "gain",
                "polarity",
                "rawHex",
                "record",
                "time",
                "unknownBytes",
            ])
        );
        assert_eq!(
            json_keys(&channel["output"]["time"]),
            key_set(&[
                "dcp680Display",
                "dcp680EvidenceClass",
                "dcp680HypothesisMs",
                "encodingEvidenceClass",
                "functionalEvidenceClass",
                "inferredDelayMs",
                "maxDelayEvidenceClass",
                "persistenceEvidenceClass",
                "raw",
                "runtimeVerifiedValue",
                "testedSafeRawValues",
            ])
        );
        assert_eq!(
            json_keys(&channel["peq"]),
            key_set(&[
                "decodedBandCount",
                "encodingEvidenceClass",
                "functionalEvidenceClass",
                "maxGainDb",
                "minGainDb",
                "nonFlatGainBandCount",
                "note",
                "padEvidenceClass",
                "runtimeVerifiedScopeBandCount",
                "slotCount",
                "verifiedScope",
            ])
        );
        assert_eq!(
            json_keys(&channel["peq"]["verifiedScope"]),
            key_set(&["block", "channel", "note", "record"])
        );
        assert_eq!(
            json_keys(&channel["crossover"]),
            key_set(&["hpf", "lpf", "note", "rawHex", "record", "togglesSupported"])
        );
        for side in ["hpf", "lpf"] {
            assert_eq!(
                json_keys(&channel["crossover"][side]),
                key_set(&[
                    "freqEvidenceClass",
                    "freqHz",
                    "freqRaw",
                    "freqRuntimeVerifiedValue",
                    "slopeEvidenceClass",
                    "slopeRawHex",
                    "typeEvidenceClass",
                    "typeRawHex",
                ]),
                "crossover.{side} keys"
            );
        }
        assert_eq!(
            json_keys(&channel["routing"]),
            key_set(&[
                "activeLanes",
                "hypothesis",
                "laneEvidenceClass",
                "laneSemanticsEvidenceClass",
                "offLanes",
                "output",
                "outsideVerifiedValues",
                "rawHex",
                "record",
                "runtimeVerifiedScope",
            ])
        );
        assert_eq!(
            json_keys(&channel["unknown"]),
            key_set(&["limiterSupported", "note", "records"])
        );
        let records = channel["unknown"]["records"]
            .as_array()
            .expect("unknown records");
        assert_eq!(records.len(), 3);
        for record in records {
            assert_eq!(
                json_keys(record),
                key_set(&["evidenceClass", "rawHex", "readOnly", "record"])
            );
        }
    }

    let text = serde_json::to_string(&overview).expect("stringify overview");
    assert!(
        !text.contains("\"bands\""),
        "overview must not duplicate full PEQ band arrays"
    );
    assert!(
        text.len() < 40_000,
        "overview payload stays bounded, got {} bytes",
        text.len()
    );
}

#[test]
fn overview_failure_path_is_structured_and_path_free() {
    let missing_dir = unique_temp_dir("overview-missing-fixtures");
    let service = StudioService::with_fixture_dir(&missing_dir);
    let error = service.overview().expect_err("missing fixtures must fail");
    assert_eq!(error.code, "fixture_load_failed");
    let value = serialized_no_proof_claims("overview failure", &error);
    assert_eq!(json_keys(&value), key_set(&["code", "details", "message"]));
    let text = serde_json::to_string(&value).expect("stringify");
    assert!(!text.contains(missing_dir.to_string_lossy().as_ref()));
    assert!(!text.contains("/home/"));

    let bad_dir = unique_temp_dir("overview-bad-fixtures");
    fs::create_dir_all(&bad_dir).expect("create temp fixture dir");
    fs::write(bad_dir.join("bank-03.bin"), b"bad").expect("write bad bank-03");
    let bad_service = StudioService::with_fixture_dir(&bad_dir);
    let bad_error = bad_service
        .overview()
        .expect_err("invalid fixture must fail");
    assert_eq!(bad_error.code, "fixture_load_failed");
    let details = bad_error.details.as_ref().expect("details");
    assert_eq!(details["reason"], Value::from("size_mismatch"));
    assert_eq!(
        details["fixture"],
        Value::from("python-zac009/export-01/bank-03.bin")
    );
    let bad_text = serde_json::to_string(&bad_error).expect("stringify");
    assert!(!bad_text.contains(bad_dir.to_string_lossy().as_ref()));
    let _ = fs::remove_dir_all(&bad_dir);
}
