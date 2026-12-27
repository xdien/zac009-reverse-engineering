#![allow(clippy::all, clippy::pedantic, clippy::too_many_lines)]

mod common;

use std::fs;

use common::{
    J, TempDir, assert_a1_log_count, assert_no_transport_error_discriminator,
    assert_simulator_error_discriminator, cli, cli_err, cli_ok, fixture_bank4,
    fixture_device_snapshot_with_change, fixture_path, modified_block_snapshot, parse_json,
    write_block_snapshot, write_snapshot,
};
use zac009_core::{BlockSnapshot, DeviceSnapshot};
use zac009_simulator::sha256_hex;

const PEQ_PROPOSED_HEX: &str = "e8034e0270000000";
const PEQ_PROPOSED_BYTES: [u8; 8] = [0xe8, 0x03, 0x4e, 0x02, 0x70, 0x00, 0x00, 0x00];

fn plan_for_block2_record17(temp: &TempDir, log_name: &str) -> (J, String, String) {
    let log_path = temp.join(log_name);
    let log_path_str = log_path.to_string_lossy().into_owned();
    let output = cli_ok(&[
        "plan",
        "--block",
        "2",
        "--record",
        "17",
        "--set-record",
        PEQ_PROPOSED_HEX,
        "--log-output",
        &log_path_str,
    ]);
    let plan_id = output.json.str_at("plan_id").expect("plan_id").to_owned();
    (output.json, plan_id, log_path_str)
}

#[test]
fn devices_info_and_read_channel_json_shape_and_discriminator() {
    let devices = cli_ok(&["devices"]);
    assert_eq!(devices.json.usize_at("device_count"), Some(1));
    let device = devices.json.arr_at("devices").expect("devices")[0].clone();
    assert_eq!(device.usize_at("vendor_id"), Some(0x0483));
    assert_eq!(device.usize_at("product_id"), Some(0x5750));
    assert_eq!(device.str_at("vid"), Some("0x0483"));
    assert_eq!(device.str_at("pid"), Some("0x5750"));
    assert_eq!(device.str_at("firmware"), Some("MLPH-EV1.03"));
    assert_eq!(device.str_at("serial"), Some("ZAC009-SIMULATOR"));
    assert_eq!(device.str_at("state"), Some("ready"));
    assert!(device.get("mode").expect("mode").is_null());
    assert_eq!(device.bool_at("simulated"), Some(true));
    assert_eq!(device.bool_at("hardware_access"), Some(false));
    assert_eq!(devices.json.bool_at("hardware_access"), Some(false));

    let info = cli_ok(&["info", "--pretty"]);
    assert_eq!(info.json.str_at("firmware"), Some("MLPH-EV1.03"));
    assert_eq!(info.json.bool_at("firmware_verified"), Some(true));
    assert_eq!(info.json.str_at("write_policy"), Some("read-only"));
    assert!(info.json.get("mode").expect("mode").is_null());
    assert_eq!(info.json.usize_at("a1_frames"), Some(0));
    let fixtures = info.json.arr_at("fixtures").expect("fixtures");
    assert_eq!(fixtures.len(), 2);
    let bank04 = fixtures
        .iter()
        .find(|entry| entry.str_at("relative_path") == Some("python-zac009/export-01/bank-04.bin"))
        .expect("bank04 fixture");
    assert_eq!(
        bank04.str_at("sha256"),
        Some("f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72")
    );
    assert_eq!(bank04.usize_at("size"), Some(2960));
    assert_eq!(bank04.str_at("evidence_class"), Some("VERIFIED_RUNTIME"));
    assert_eq!(bank04.usize_at("mode"), Some(2));
    assert!(!bank04.str_at("provenance").unwrap_or("").is_empty());
    let globals = info.json.get("globals").expect("globals");
    assert_eq!(globals.str_at("source"), Some("simulator-default"));
    assert!(globals.get("mode").expect("globals mode").is_null());
    assert_eq!(globals.usize_at("size"), Some(24));
    let session = info.json.get("session").expect("session");
    assert_eq!(session.str_at("write_policy"), Some("read-only"));
    assert_eq!(session.bool_at("verified"), Some(true));
    assert_eq!(session.bool_at("dsp_effect_verified"), Some(false));
    assert_eq!(session.bool_at("persisted_verified"), Some(false));

    let read = cli_ok(&["read-channel", "H3", "--json"]);
    assert_eq!(read.json.str_at("channel"), Some("H3"));
    assert_eq!(read.json.usize_at("block"), Some(2));
    assert_eq!(read.json.usize_at("a1_frames"), Some(0));
    let decoded = read.json.get("decoded").expect("decoded");
    let peq = decoded.arr_at("peq_r00_r30").expect("peq");
    assert_eq!(peq.len(), 31);
    assert_eq!(peq[0].str_at("raw_hex"), Some("1400580270000000"));
    let output = decoded.get("output_r31").expect("output");
    assert_eq!(output.str_at("raw_hex"), Some("0100580200000006"));
    assert_eq!(
        output.get("gain").and_then(|g| g.usize_at("raw")),
        Some(600)
    );
    assert_eq!(output.get("time").and_then(|t| t.usize_at("raw")), Some(0));
    assert_eq!(
        output.get("unknown_bytes").and_then(|u| u.str_at("hex")),
        Some("0006")
    );
    let crossover = decoded.get("crossover_r32").expect("crossover");
    assert_eq!(crossover.str_at("raw_hex"), Some("14000001803e0001"));
    assert_eq!(
        crossover.get("hpf_freq").and_then(|f| f.usize_at("hz")),
        Some(20)
    );
    let routing = decoded.get("routing_r33").expect("routing");
    assert_eq!(routing.str_at("raw_hex"), Some("0000000064646464"));
    assert_eq!(routing.arr_at("active_lanes").expect("active").len(), 4);
    assert_eq!(
        decoded
            .get("time_alignment")
            .and_then(|t| t.usize_at("raw")),
        Some(0)
    );
    let unknown = decoded.arr_at("unknown_r34_r36").expect("unknown");
    assert_eq!(unknown.len(), 3);
    assert_eq!(unknown[0].str_at("evidence_class"), Some("UNKNOWN"));
    assert!(
        !decoded
            .arr_at("unsupported_notes")
            .expect("notes")
            .is_empty()
    );
    let evidence = decoded.get("evidence").expect("evidence map");
    assert_eq!(
        evidence
            .get("output.enable")
            .and_then(|e| e.str_at("class")),
        Some("VERIFIED_RUNTIME")
    );
    assert_eq!(
        evidence
            .get("eq.unknown_pad")
            .and_then(|e| e.str_at("class")),
        Some("UNKNOWN")
    );
    let raw = decoded.get("raw_records").expect("raw records");
    assert_eq!(raw.str_at("output_r31"), Some("0100580200000006"));
    assert_eq!(raw.str_at("crossover_r32"), Some("14000001803e0001"));
    assert_eq!(raw.str_at("routing_r33"), Some("0000000064646464"));
}

#[test]
fn usage_errors_and_unsupported_transport() {
    let invalid_channel = cli_err(&["read-channel", "H0"], 2);
    assert_eq!(
        invalid_channel
            .json
            .get("error")
            .and_then(|e| e.str_at("code")),
        Some("invalid_channel")
    );
    assert_no_transport_error_discriminator(&invalid_channel.json);
    cli_err(&["read-channel", "H11"], 2);
    cli_err(&["read-channel"], 2);
    cli_err(&["devices", "--bogus"], 2);
    cli_err(&["bogus-command"], 2);
    let bad_transport = cli_err(&["--transport", "bluetooth", "devices"], 2);
    assert_no_transport_error_discriminator(&bad_transport.json);
    let offline_missing = cli_err(&["diff", "missing-a.snap", "missing-b.snap"], 3);
    assert_no_transport_error_discriminator(&offline_missing.json);
    let simulator_policy = cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "34",
            "--set-record",
            "0102030405060708",
        ],
        4,
    );
    assert_simulator_error_discriminator(&simulator_policy.json);
    let simulator_error = simulator_policy.json.get("error").expect("error");
    assert_eq!(simulator_error.bool_at("writes_performed"), Some(false));
    assert_eq!(simulator_error.usize_at("a1_frames"), Some(0));
    assert_eq!(simulator_error.bool_at("state_mutated"), Some(false));
    cli_err(&["snapshot"], 2);
    cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "17",
            "--set-record",
            "00",
        ],
        2,
    );
    cli_err(&["simulator", "--scenario", "bogus"], 2);

    let temp = TempDir::new("usb");
    let log_path = temp.path_str("usb.log");
    let usb = cli_err(
        &["--transport", "usb", "devices", "--log-output", &log_path],
        5,
    );
    assert_no_transport_error_discriminator(&usb.json);
    let error = usb.json.get("error").expect("error");
    assert_eq!(error.str_at("code"), Some("unsupported_transport"));
    assert_eq!(error.bool_at("hardware_access"), Some(false));
    assert_eq!(error.str_at("requested_transport"), Some("usb"));
    assert!(!std::path::Path::new(&log_path).exists());

    // `--transport usb` fails with exit 5 for every command, before any I/O.
    cli_err(&["info", "--transport", "usb"], 5);
    cli_err(&["simulator", "--transport", "usb"], 5);

    let help = std::process::Command::new(env!("CARGO_BIN_EXE_zac009"))
        .arg("--help")
        .output()
        .expect("spawn help");
    assert!(help.status.success());
    let help_text = String::from_utf8(help.stdout).expect("help UTF-8");
    assert!(help_text.contains("Exit codes"));
    assert!(help_text.contains("devices"));
}

#[test]
fn snapshot_device_and_block_roundtrip_and_fixture_selection() {
    let temp = TempDir::new("snapshot");
    let device_path = temp.join("nested/dir/device.zacdev");
    let device_path_str = device_path.to_string_lossy().into_owned();
    let snapshot = cli_ok(&["snapshot", "--output", &device_path_str]);
    let json = &snapshot.json;
    assert_eq!(json.str_at("format"), Some("ZACDEV01"));
    assert_eq!(json.usize_at("format_version"), Some(1));
    assert!(json.get("mode").expect("mode").is_null());
    assert_eq!(json.usize_at("block_count"), Some(10));
    assert_eq!(json.arr_at("blocks").expect("blocks").len(), 10);
    assert_eq!(json.bool_at("writes_performed"), Some(false));
    assert_eq!(json.usize_at("a1_frames"), Some(0));
    let bytes = fs::read(&device_path).expect("read snapshot file");
    assert_eq!(json.usize_at("size"), Some(bytes.len()));
    assert_eq!(json.str_at("sha256"), Some(sha256_hex(&bytes).as_str()));
    let decoded = DeviceSnapshot::decode(&bytes).expect("decode ZACDEV01");
    assert_eq!(decoded.blocks().len(), 10);
    assert!(decoded.mode().is_none());
    assert_eq!(decoded.firmware_version(), "MLPH-EV1.03");
    assert!(decoded.globals().is_some());
    assert_eq!(
        decoded.bank4_block(2).expect("block2").bytes(),
        &fixture_bank4()[592..888]
    );

    // --blocks subset and --block single snapshot.
    let subset_path = temp.path_str("subset.zacdev");
    let subset = cli_ok(&["snapshot", "--output", &subset_path, "--blocks", "0,2,7"]);
    assert_eq!(subset.json.arr_at("blocks").expect("blocks").len(), 3);
    let decoded_subset = DeviceSnapshot::decode(&fs::read(&subset_path).unwrap()).unwrap();
    assert_eq!(decoded_subset.blocks().len(), 3);
    assert!(decoded_subset.bank4_block(2).is_some());
    assert!(decoded_subset.bank4_block(1).is_none());

    let block_path = temp.path_str("block2.zacblk");
    let block = cli_ok(&["snapshot", "--output", &block_path, "--block", "2"]);
    assert_eq!(block.json.str_at("format"), Some("ZACBLK01"));
    assert_eq!(block.json.usize_at("block_count"), Some(1));
    assert_eq!(block.json.arr_at("blocks").expect("blocks").len(), 1);
    assert!(block.json.get("mode").expect("mode").is_null());
    let block_bytes = fs::read(&block_path).expect("read block snapshot");
    let decoded_block = BlockSnapshot::decode(&block_bytes).expect("decode ZACBLK01");
    assert_eq!(decoded_block.block(), 2);
    assert!(decoded_block.mode().is_none());
    assert_eq!(decoded_block.bytes(), &fixture_bank4()[592..888]);

    cli_err(
        &[
            "snapshot",
            "--output",
            &temp.path_str("bad.snap"),
            "--block",
            "10",
        ],
        2,
    );
    cli_err(
        &[
            "snapshot",
            "--output",
            &temp.path_str("bad.snap"),
            "--blocks",
            "1,1",
        ],
        2,
    );
    cli_err(
        &[
            "snapshot",
            "--output",
            &temp.path_str("bad.snap"),
            "--block",
            "2",
            "--blocks",
            "all",
        ],
        2,
    );
    let dir_path = temp.path().to_string_lossy().into_owned();
    cli_err(&["snapshot", "--output", &dir_path], 3);

    // --fixture-dir expects bank-03.bin and bank-04.bin and verifies hashes.
    let fixture_dir = TempDir::new("fixtures");
    fs::copy(fixture_path("bank-03.bin"), fixture_dir.join("bank-03.bin")).unwrap();
    fs::copy(fixture_path("bank-04.bin"), fixture_dir.join("bank-04.bin")).unwrap();
    let dir_arg = fixture_dir.path().to_string_lossy().into_owned();
    let from_dir = cli_ok(&["info", "--fixture-dir", &dir_arg]);
    let fixtures = from_dir.json.arr_at("fixtures").expect("fixtures");
    assert_eq!(fixtures.len(), 2);
    assert_eq!(fixtures[0].str_at("loaded_from"), Some("fixture-dir"));
    assert_eq!(fixtures[0].str_at("file_name"), Some("bank-03.bin"));

    // Corrupt fixture bytes must be rejected (never silently substituted).
    let bad_dir = TempDir::new("badfixtures");
    fs::copy(fixture_path("bank-03.bin"), bad_dir.join("bank-03.bin")).unwrap();
    fs::copy(fixture_path("bank-04.bin"), bad_dir.join("bank-04.bin")).unwrap();
    let mut bad = fs::read(bad_dir.join("bank-04.bin")).unwrap();
    bad[0] ^= 0xFF;
    fs::write(bad_dir.join("bank-04.bin"), &bad).unwrap();
    let bad_arg = bad_dir.path().to_string_lossy().into_owned();
    let rejected = cli_err(&["info", "--fixture-dir", &bad_arg], 3);
    assert_eq!(
        rejected.json.get("error").and_then(|e| e.str_at("code")),
        Some("fixture_error")
    );
    assert_no_transport_error_discriminator(&rejected.json);

    // Explicit preset-mode4 Bank04 is labeled honestly, does not mix default
    // Bank03, and runtime mode remains null.
    let mode4_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("preset-mode4")
        .join("bank-04.bin");
    let mode4_arg = mode4_path.to_string_lossy().into_owned();
    let mode4 = cli_ok(&["info", "--fixture-bank04", &mode4_arg]);
    let mode4_fixtures = mode4.json.arr_at("fixtures").expect("fixtures");
    assert_eq!(mode4_fixtures.len(), 1);
    assert_eq!(
        mode4_fixtures[0].str_at("kind"),
        Some("preset-mode4/bank-04.bin")
    );
    assert_eq!(mode4_fixtures[0].usize_at("mode"), Some(4));
    assert_eq!(
        mode4_fixtures[0].str_at("loaded_from"),
        Some("explicit-paths")
    );
    assert!(mode4.json.get("mode").expect("mode").is_null());
    assert!(
        mode4
            .json
            .str_at("fixture_note")
            .unwrap_or("")
            .contains("bank-03")
    );
    assert!(!mode4.stdout.contains(&mode4_arg));
}

#[test]
fn diff_equal_different_and_errors() {
    let temp = TempDir::new("diff");
    let a_path = temp.path_str("a.zacdev");
    cli_ok(&["snapshot", "--output", &a_path]);
    let original = DeviceSnapshot::decode(&fs::read(&a_path).unwrap()).unwrap();
    assert_eq!(original.blocks().len(), 10);

    let equal = cli(&["diff", &a_path, &a_path]);
    assert_eq!(equal.code, 0);
    assert_eq!(equal.json.bool_at("ok"), Some(true));
    assert_eq!(equal.json.bool_at("simulated"), Some(true));
    assert_eq!(equal.json.bool_at("equal"), Some(true));
    assert_eq!(equal.json.usize_at("difference_count"), Some(0));

    // Modified record in a constructed DeviceSnapshot matching simulator identity.
    let modified_snapshot = fixture_device_snapshot_with_change(2, 17, PEQ_PROPOSED_BYTES);
    let b_path_buf = temp.join("b.zacdev");
    write_snapshot(&b_path_buf, &modified_snapshot);
    let b_path = b_path_buf.to_string_lossy().into_owned();
    let different = cli(&["diff", &a_path, &b_path]);
    assert_eq!(different.code, 1);
    assert_eq!(different.json.bool_at("ok"), Some(true));
    assert_eq!(different.json.bool_at("equal"), Some(false));
    assert_eq!(different.json.usize_at("byte_difference_count"), Some(1));
    assert_eq!(different.json.usize_at("record_difference_count"), Some(1));
    let bytes = different
        .json
        .arr_at("byte_differences")
        .expect("byte diffs");
    assert_eq!(bytes.len(), 1);
    assert_eq!(bytes[0].usize_at("block"), Some(2));
    assert_eq!(bytes[0].usize_at("record"), Some(17));
    assert_eq!(bytes[0].usize_at("block_offset"), Some(138));
    assert_eq!(bytes[0].usize_at("record_offset"), Some(2));
    assert_eq!(bytes[0].str_at("old_hex"), Some("58"));
    assert_eq!(bytes[0].str_at("new_hex"), Some("4e"));
    let records = different
        .json
        .arr_at("record_differences")
        .expect("record diffs");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].str_at("old_hex"), Some("e803580270000000"));
    assert_eq!(records[0].str_at("new_hex"), Some(PEQ_PROPOSED_HEX));

    // Equal block snapshots.
    let block_a = temp.path_str("a.zacblk");
    let block_b = temp.path_str("b.zacblk");
    cli_ok(&["snapshot", "--output", &block_a, "--block", "2"]);
    cli_ok(&["snapshot", "--output", &block_b, "--block", "2"]);
    let block_equal = cli(&["diff", &block_a, &block_b]);
    assert_eq!(block_equal.code, 0);
    assert_eq!(block_equal.json.bool_at("equal"), Some(true));

    // Different block snapshot.
    let modified_block = modified_block_snapshot(2, 17, PEQ_PROPOSED_BYTES);
    let block_c_buf = temp.join("c.zacblk");
    write_block_snapshot(&block_c_buf, &modified_block);
    let block_c = block_c_buf.to_string_lossy().into_owned();
    let block_diff = cli(&["diff", &block_a, &block_c]);
    assert_eq!(block_diff.code, 1);
    assert_eq!(block_diff.json.bool_at("equal"), Some(false));

    // Malformed / missing / mismatched snapshot formats exit 3.
    let malformed = temp.join("malformed.snap");
    fs::write(&malformed, b"not a snapshot").unwrap();
    let malformed_str = malformed.to_string_lossy().into_owned();
    let malformed_err = cli_err(&["diff", &a_path, &malformed_str], 3);
    assert_eq!(
        malformed_err
            .json
            .get("error")
            .and_then(|e| e.str_at("code")),
        Some("snapshot_decode_error")
    );
    assert_no_transport_error_discriminator(&malformed_err.json);
    cli_err(&["diff", &a_path, &temp.path_str("missing.snap")], 3);
    let type_err = cli_err(&["diff", &a_path, &block_a], 3);
    assert_eq!(
        type_err.json.get("error").and_then(|e| e.str_at("code")),
        Some("snapshot_type_mismatch")
    );
    cli_err(&["diff", &a_path], 2);
}

#[test]
fn validate_preset_valid_and_invalid_snapshots() {
    let temp = TempDir::new("validate");
    let device_path = temp.path_str("device.zacdev");
    cli_ok(&["snapshot", "--output", &device_path]);
    let valid = cli_ok(&["validate-preset", &device_path]);
    assert_eq!(valid.json.bool_at("valid"), Some(true));
    assert_eq!(valid.json.usize_at("error_count"), Some(0));
    assert_eq!(valid.json.bool_at("offline"), Some(true));
    assert_eq!(valid.json.bool_at("device_io"), Some(false));
    assert_eq!(valid.json.usize_at("blocks_checked"), Some(10));
    assert_eq!(valid.json.usize_at("records_checked"), Some(370));
    let issues = valid.json.arr_at("issues").expect("issues");
    assert!(
        issues
            .iter()
            .all(|issue| issue.str_at("severity") != Some("error"))
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.str_at("code") == Some("unknown_record_read_only"))
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.str_at("code") == Some("output_unknown_bytes"))
    );

    let block_path = temp.path_str("block2.zacblk");
    cli_ok(&["snapshot", "--output", &block_path, "--block", "2"]);
    let valid_block = cli_ok(&["validate-preset", &block_path]);
    assert_eq!(valid_block.json.bool_at("valid"), Some(true));
    assert_eq!(valid_block.json.usize_at("blocks_checked"), Some(1));
    assert_eq!(valid_block.json.usize_at("records_checked"), Some(37));

    // Invalid PEQ frequency record (0 Hz outside 20..=20000).
    let bad_peq = modified_block_snapshot(2, 17, [0, 0, 0x58, 0x02, 0x70, 0, 0, 0]);
    let bad_peq_path = temp.join("bad_peq.zacblk");
    write_block_snapshot(&bad_peq_path, &bad_peq);
    let bad_peq_str = bad_peq_path.to_string_lossy().into_owned();
    let invalid = cli(&["validate-preset", &bad_peq_str]);
    assert_eq!(invalid.code, 1);
    assert_eq!(invalid.json.bool_at("ok"), Some(true));
    assert_eq!(invalid.json.bool_at("valid"), Some(false));
    assert!(invalid.json.usize_at("error_count").unwrap_or(0) >= 1);
    let invalid_issues = invalid.json.arr_at("issues").expect("issues");
    assert!(invalid_issues.iter().any(|issue| {
        issue.str_at("severity") == Some("error")
            && issue.str_at("code") == Some("eq_freq_out_of_range")
            && issue.usize_at("block") == Some(2)
            && issue.usize_at("record") == Some(17)
    }));

    // Invalid routing lane outside {0x00, 0x64}.
    let bad_routing = modified_block_snapshot(2, 33, [0x01, 0, 0, 0, 0, 0, 0, 0]);
    let bad_routing_path = temp.join("bad_routing.zacblk");
    write_block_snapshot(&bad_routing_path, &bad_routing);
    let bad_routing_str = bad_routing_path.to_string_lossy().into_owned();
    let invalid_routing = cli(&["validate-preset", &bad_routing_str]);
    assert_eq!(invalid_routing.code, 1);
    assert!(
        invalid_routing
            .json
            .arr_at("issues")
            .unwrap()
            .iter()
            .any(|issue| issue.str_at("code") == Some("routing_nonconservative_lane"))
    );

    // Invalid output gain window.
    let bad_output = modified_block_snapshot(2, 31, [1, 0, 100, 0, 0, 0, 0, 6]);
    let bad_output_path = temp.join("bad_output.zacblk");
    write_block_snapshot(&bad_output_path, &bad_output);
    let bad_output_str = bad_output_path.to_string_lossy().into_owned();
    let invalid_output = cli(&["validate-preset", &bad_output_str]);
    assert_eq!(invalid_output.code, 1);
    assert!(
        invalid_output
            .json
            .arr_at("issues")
            .unwrap()
            .iter()
            .any(|issue| issue.str_at("code") == Some("output_gain_out_of_policy_window"))
    );

    // Malformed snapshot exits 3.
    let malformed = temp.join("malformed.snap");
    fs::write(&malformed, b"garbage").unwrap();
    let malformed_str = malformed.to_string_lossy().into_owned();
    cli_err(&["validate-preset", &malformed_str], 3);
    cli_err(&["validate-preset"], 2);
}

#[test]
fn plan_dry_run_zero_a1_and_policy_refusals() {
    let temp = TempDir::new("plan");
    let (plan_json, plan_id, log_path) = plan_for_block2_record17(&temp, "plan.log");
    assert_eq!(plan_id.len(), 64);
    assert!(plan_id.chars().all(|ch| ch.is_ascii_hexdigit()));
    assert_eq!(plan_json.str_at("plan_id"), Some(plan_id.as_str()));
    assert_eq!(plan_json.str_at("kind"), Some("record-update"));
    assert_eq!(plan_json.usize_at("block"), Some(2));
    assert_eq!(plan_json.usize_at("record"), Some(17));
    assert_eq!(plan_json.bool_at("writes_performed"), Some(false));
    assert_eq!(plan_json.usize_at("a1_frames"), Some(0));
    assert!(plan_json.usize_at("a2_frames").unwrap_or(0) >= 2);
    assert_eq!(
        plan_json.str_at("predecessor_record_hex"),
        Some("e803580270000000")
    );
    assert_eq!(
        plan_json.str_at("proposed_record_hex"),
        Some(PEQ_PROPOSED_HEX)
    );
    let plan = plan_json.get("plan").expect("plan");
    let diffs = plan.arr_at("byte_diff").expect("byte_diff");
    assert_eq!(diffs.len(), 1);
    assert_eq!(diffs[0].usize_at("record_offset"), Some(2));
    assert_eq!(diffs[0].usize_at("block_offset"), Some(138));
    assert_eq!(diffs[0].usize_at("predecessor"), Some(0x58));
    assert_eq!(diffs[0].usize_at("proposed"), Some(0x4e));
    let assessment = plan.get("assessment").expect("assessment");
    assert_eq!(assessment.str_at("evidence_class"), Some("INFERRED"));
    assert_eq!(assessment.str_at("risk"), Some("experimental-unverified"));
    assert!(!assessment.str_at("evidence_scope").unwrap_or("").is_empty());
    assert_eq!(
        plan.str_at("expected_readback_sha256").map(str::len),
        Some(64)
    );
    let hint = plan_json.str_at("confirmation_hint").expect("hint");
    assert!(hint.contains(&plan_id));
    assert!(hint.contains("apply"));
    assert!(
        plan_json
            .bool_at("explicit_confirmation_required")
            .is_none()
    );
    assert_eq!(
        plan.get("explicit_confirmation_required")
            .and_then(J::as_bool),
        Some(true)
    );
    assert_a1_log_count(std::path::Path::new(&log_path), 0);

    // Same plan twice is deterministic (same plan ID across invocations).
    let second = cli_ok(&[
        "plan",
        "--block",
        "2",
        "--record",
        "17",
        "--set-record",
        PEQ_PROPOSED_HEX,
    ]);
    assert_eq!(second.json.str_at("plan_id"), Some(plan_id.as_str()));

    // Policy refusals exit 4 with structured errors and zero A1 frames.
    let policy_log = temp.path_str("policy.log");
    let unsupported_record = cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "34",
            "--set-record",
            "0102030405060708",
            "--log-output",
            &policy_log,
        ],
        4,
    );
    assert_simulator_error_discriminator(&unsupported_record.json);
    let error = unsupported_record.json.get("error").expect("error");
    assert_eq!(error.str_at("code"), Some("unsupported_mutation"));
    assert_eq!(error.bool_at("writes_performed"), Some(false));
    assert_eq!(error.usize_at("a1_frames"), Some(0));
    assert_eq!(error.bool_at("state_mutated"), Some(false));
    assert_a1_log_count(std::path::Path::new(&policy_log), 0);

    let unknown_byte = cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "31",
            "--set-record",
            "0100580200000106",
        ],
        4,
    );
    assert_eq!(
        unknown_byte
            .json
            .get("error")
            .and_then(|e| e.str_at("code")),
        Some("unsupported_mutation")
    );
    let no_change = cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "17",
            "--set-record",
            "e803580270000000",
        ],
        4,
    );
    assert_eq!(
        no_change.json.get("error").and_then(|e| e.str_at("code")),
        Some("no_change")
    );
    let range_error = cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "31",
            "--set-record",
            "01005802e8030006",
        ],
        4,
    );
    // gain raw 1000 outside policy 480..=600 and time 1000 outside verified set
    assert_eq!(
        range_error.json.get("error").and_then(|e| e.str_at("code")),
        Some("unsupported_mutation")
    );
    cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "40",
            "--set-record",
            PEQ_PROPOSED_HEX,
        ],
        2,
    );
    cli_err(&["plan", "--block", "2", "--record", "17"], 2);
    cli_err(
        &[
            "plan",
            "--block",
            "2",
            "--record",
            "17",
            "--set-record",
            PEQ_PROPOSED_HEX,
            "--restore-snapshot",
            "x",
        ],
        2,
    );
}

#[test]
fn apply_confirmation_binding_and_success_flags() {
    let temp = TempDir::new("apply");
    let (_plan_json, plan_id, _plan_log) = plan_for_block2_record17(&temp, "plan.log");

    // Missing confirmation is a policy refusal, not an auto-confirm.
    let missing = cli_err(
        &[
            "apply",
            "--block",
            "2",
            "--record",
            "17",
            "--set-record",
            PEQ_PROPOSED_HEX,
        ],
        4,
    );
    let missing_error = missing.json.get("error").expect("error");
    assert_eq!(missing_error.str_at("code"), Some("confirmation_missing"));
    assert_eq!(missing_error.usize_at("a1_frames"), Some(0));
    assert_eq!(missing_error.bool_at("writes_performed"), Some(false));
    assert_eq!(missing_error.bool_at("state_mutated"), Some(false));
    // Missing --confirm is refused before any simulator session opens.
    assert_no_transport_error_discriminator(&missing.json);

    // Wrong confirmation: exit 4 and zero A1 frames.
    let wrong_log = temp.path_str("wrong.log");
    let wrong = cli_err(
        &[
            "apply",
            "--block",
            "2",
            "--record",
            "17",
            "--set-record",
            PEQ_PROPOSED_HEX,
            "--confirm",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "--log-output",
            &wrong_log,
        ],
        4,
    );
    let wrong_error = wrong.json.get("error").expect("error");
    assert_eq!(wrong_error.str_at("code"), Some("confirmation_mismatch"));
    assert_eq!(
        wrong_error.str_at("recomputed_plan_id"),
        Some(plan_id.as_str())
    );
    assert_eq!(wrong_error.bool_at("writes_performed"), Some(false));
    assert_eq!(wrong_error.usize_at("a1_frames"), Some(0));
    assert_eq!(wrong_error.bool_at("state_mutated"), Some(false));
    assert_simulator_error_discriminator(&wrong.json);
    assert_a1_log_count(std::path::Path::new(&wrong_log), 0);

    // Plan ID bound to selection: a different proposed record refuses same ID.
    let wrong_selection = cli_err(
        &[
            "apply",
            "--block",
            "2",
            "--record",
            "17",
            "--set-record",
            "e8034f0270000000",
            "--confirm",
            &plan_id,
        ],
        4,
    );
    assert_eq!(
        wrong_selection
            .json
            .get("error")
            .and_then(|e| e.str_at("code")),
        Some("confirmation_mismatch")
    );

    // Correct confirmation applies, reports ACK and readback truthfully.
    let apply_log = temp.path_str("apply.log");
    let applied = cli_ok(&[
        "apply",
        "--block",
        "2",
        "--record",
        "17",
        "--set-record",
        PEQ_PROPOSED_HEX,
        "--confirm",
        &plan_id,
        "--log-output",
        &apply_log,
    ]);
    let json = &applied.json;
    assert_eq!(json.str_at("plan_id"), Some(plan_id.as_str()));
    assert_eq!(json.str_at("kind"), Some("record-update"));
    assert_eq!(json.bool_at("ack_received"), Some(true));
    assert_eq!(json.bool_at("readback_matches"), Some(true));
    assert_eq!(json.bool_at("dsp_effect_verified"), Some(false));
    assert_eq!(json.bool_at("persisted_verified"), Some(false));
    assert_eq!(json.bool_at("writes_performed"), Some(true));
    assert_eq!(json.usize_at("a1_frames"), Some(1));
    assert_eq!(json.bool_at("state_mutated"), Some(true));
    assert!(json.usize_at("a2_frames").unwrap_or(0) >= 4);
    let readback = json.get("readback").expect("readback");
    assert_eq!(readback.str_at("record_hex"), Some(PEQ_PROPOSED_HEX));
    assert_eq!(readback.bool_at("readback_matches_expected"), Some(true));
    assert_eq!(readback.usize_at("block_size"), Some(296));
    let state = json.get("simulator_state").expect("state");
    assert_eq!(state.bool_at("pending_flush"), Some(true));
    assert_eq!(state.bool_at("persisted_verified"), Some(false));
    assert_ne!(
        state.str_at("live_bank4_sha256"),
        state.str_at("eeprom_bank4_sha256")
    );
    assert!(
        state
            .arr_at("dirty_blocks")
            .unwrap_or(&[])
            .iter()
            .any(|block| block.as_usize() == Some(2))
    );
    assert_a1_log_count(std::path::Path::new(&apply_log), 1);
}

#[test]
fn restore_plan_and_apply_roundtrip() {
    let temp = TempDir::new("restore");
    // Target snapshot differs from current fixture (gain 590 vs 600) so a
    // restore plan is a conservative supported mutation.
    let snapshot = modified_block_snapshot(2, 17, PEQ_PROPOSED_BYTES);
    let snap_path_buf = temp.join("target.zacblk");
    write_block_snapshot(&snap_path_buf, &snapshot);
    let snap_path = snap_path_buf.to_string_lossy().into_owned();

    let plan_log = temp.path_str("restore-plan.log");
    let planned = cli_ok(&[
        "plan",
        "--restore-snapshot",
        &snap_path,
        "--block",
        "2",
        "--record",
        "17",
        "--log-output",
        &plan_log,
    ]);
    assert_eq!(planned.json.str_at("kind"), Some("restore"));
    assert_eq!(
        planned.json.str_at("proposed_record_hex"),
        Some(PEQ_PROPOSED_HEX)
    );
    assert_eq!(planned.json.bool_at("writes_performed"), Some(false));
    assert_eq!(planned.json.usize_at("a1_frames"), Some(0));
    assert_a1_log_count(std::path::Path::new(&plan_log), 0);
    let plan_id = planned.json.str_at("plan_id").expect("plan id").to_owned();

    let apply_log = temp.path_str("restore-apply.log");
    let applied = cli_ok(&[
        "apply",
        "--restore-snapshot",
        &snap_path,
        "--block",
        "2",
        "--record",
        "17",
        "--confirm",
        &plan_id,
        "--log-output",
        &apply_log,
    ]);
    assert_eq!(applied.json.str_at("kind"), Some("restore"));
    assert_eq!(applied.json.bool_at("ack_received"), Some(true));
    assert_eq!(applied.json.bool_at("readback_matches"), Some(true));
    assert_eq!(applied.json.bool_at("dsp_effect_verified"), Some(false));
    assert_eq!(applied.json.bool_at("persisted_verified"), Some(false));
    assert_eq!(
        applied
            .json
            .get("readback")
            .and_then(|r| r.str_at("record_hex")),
        Some(PEQ_PROPOSED_HEX)
    );
    assert_a1_log_count(std::path::Path::new(&apply_log), 1);

    // Wrong block for the block snapshot is refused with zero A1 frames.
    let mismatch_log = temp.path_str("restore-mismatch.log");
    let mismatch = cli_err(
        &[
            "plan",
            "--restore-snapshot",
            &snap_path,
            "--block",
            "3",
            "--record",
            "17",
            "--log-output",
            &mismatch_log,
        ],
        4,
    );
    assert_eq!(
        mismatch.json.get("error").and_then(|e| e.str_at("code")),
        Some("snapshot_mismatch")
    );
    assert_a1_log_count(std::path::Path::new(&mismatch_log), 0);

    // Device snapshot is rejected as a restore snapshot argument (usage).
    let device_path = temp.path_str("device.zacdev");
    cli_ok(&["snapshot", "--output", &device_path]);
    cli_err(
        &[
            "plan",
            "--restore-snapshot",
            &device_path,
            "--block",
            "2",
            "--record",
            "17",
        ],
        2,
    );
}

#[test]
fn simulator_roundtrip_and_faults_scenarios() {
    let roundtrip = cli_ok(&["simulator"]);
    assert_eq!(roundtrip.json.str_at("scenario"), Some("roundtrip"));
    let steps = roundtrip.json.arr_at("steps").expect("steps");
    let names: Vec<&str> = steps
        .iter()
        .filter_map(|step| step.str_at("name"))
        .collect();
    for expected in [
        "open_session",
        "read",
        "snapshot",
        "plan",
        "confirm",
        "apply",
        "readback",
        "restore_plan",
        "restore_confirm",
        "restore_apply",
        "verify",
    ] {
        assert!(names.contains(&expected), "missing step {expected}");
    }
    let result = roundtrip.json.get("result").expect("result");
    assert_eq!(result.bool_at("workflow_completed"), Some(true));
    assert_eq!(result.bool_at("restored_to_snapshot"), Some(true));
    assert_eq!(result.bool_at("ack_received"), Some(true));
    assert_eq!(result.bool_at("readback_matches"), Some(true));
    assert_eq!(result.bool_at("dsp_effect_verified"), Some(false));
    assert_eq!(result.bool_at("persisted_verified"), Some(false));
    assert_eq!(roundtrip.json.usize_at("a1_frames"), Some(2));
    assert_eq!(roundtrip.json.usize_at("a2_frames"), Some(9));
    assert_eq!(roundtrip.json.bool_at("writes_performed"), Some(true));
    assert_eq!(roundtrip.json.bool_at("state_mutated"), Some(true));
    assert_eq!(
        roundtrip.json.bool_at("state_restored_to_snapshot"),
        Some(true)
    );
    assert_eq!(result.bool_at("writes_performed"), Some(true));
    assert_eq!(result.bool_at("state_mutated"), Some(true));
    assert_eq!(result.usize_at("a1_frames"), Some(2));
    assert_eq!(result.usize_at("a2_frames"), Some(9));
    let state = roundtrip.json.get("simulator_state").expect("state");
    assert_eq!(state.bool_at("pending_flush"), Some(true));
    assert_eq!(state.bool_at("persisted_verified"), Some(false));

    let faults = cli_ok(&["simulator", "--scenario", "faults"]);
    assert_eq!(faults.json.str_at("scenario"), Some("faults"));
    assert_eq!(faults.json.usize_at("case_count"), Some(3));
    assert_eq!(faults.json.bool_at("all_expectations_met"), Some(true));
    assert_eq!(faults.json.usize_at("a1_frames"), Some(5));
    assert_eq!(faults.json.usize_at("a2_frames"), Some(21));
    assert_eq!(faults.json.bool_at("writes_performed"), Some(true));
    assert_eq!(faults.json.bool_at("state_mutated"), Some(true));
    assert_eq!(
        faults.json.usize_at("mutation_observed_case_count"),
        Some(2)
    );
    assert_eq!(faults.json.usize_at("restore_applied_case_count"), Some(2));
    assert_eq!(
        faults
            .json
            .usize_at("final_state_matches_original_case_count"),
        Some(3)
    );
    let faults_result = faults.json.get("result").expect("faults result");
    assert_eq!(faults_result.bool_at("writes_performed"), Some(true));
    assert_eq!(faults_result.bool_at("state_mutated"), Some(true));
    assert_eq!(faults_result.usize_at("a1_frames"), Some(5));
    assert_eq!(faults_result.usize_at("a2_frames"), Some(21));
    assert_eq!(
        faults_result.usize_at("mutation_observed_case_count"),
        Some(2)
    );
    let cases = faults.json.arr_at("cases").expect("cases");
    assert_eq!(cases.len(), 3);
    let case_a1_total: usize = cases
        .iter()
        .map(|case| case.usize_at("a1_frames").unwrap_or(0))
        .sum();
    let case_a2_total: usize = cases
        .iter()
        .map(|case| case.usize_at("a2_frames").unwrap_or(0))
        .sum();
    assert_eq!(case_a1_total, 5);
    assert_eq!(case_a2_total, 21);
    assert_eq!(
        faults.json.bool_at("state_mutated"),
        Some(
            cases
                .iter()
                .any(|case| case.bool_at("mutation_observed_in_readback") == Some(true))
        )
    );
    let mut saw_write_unknown = false;
    let mut saw_ack_rejected = false;
    for case in cases {
        assert_eq!(case.bool_at("ack_received"), Some(false));
        assert_eq!(case.bool_at("write_unknown_after_timeout"), Some(true));
        assert_eq!(case.bool_at("explicit_readback_recovery"), Some(true));
        assert_eq!(case.bool_at("session_recovered"), Some(true));
        assert_eq!(case.bool_at("final_block_matches_original"), Some(true));
        assert_eq!(case.bool_at("dsp_effect_verified"), Some(false));
        assert_eq!(case.bool_at("persisted_verified"), Some(false));
        match case.str_at("observed_error") {
            Some("WriteUnknownAfterTimeout") => saw_write_unknown = true,
            Some("AckRejected") => saw_ack_rejected = true,
            other => panic!("unexpected observed error {other:?}"),
        }
        if case.str_at("fault") == Some("timeout") {
            assert_eq!(case.bool_at("mutation_observed_in_readback"), Some(false));
            assert_eq!(case.bool_at("restore_applied"), Some(false));
        } else {
            assert_eq!(case.bool_at("mutation_observed_in_readback"), Some(true));
            assert_eq!(case.bool_at("restore_applied"), Some(true));
            assert_eq!(case.bool_at("restore_ack_received"), Some(true));
            assert_eq!(case.bool_at("restore_readback_matches"), Some(true));
        }
        assert!(!case.arr_at("steps").expect("case steps").is_empty());
    }
    assert!(saw_write_unknown);
    assert!(saw_ack_rejected);
}

#[test]
fn diagnostics_reports_state_and_deterministic_log() {
    let temp = TempDir::new("diagnostics");
    let log_path = temp.path_str("diag.jsonl");
    let diag = cli_ok(&["diagnostics", "--log-output", &log_path]);
    let json = &diag.json;
    assert_eq!(json.bool_at("no_hardware_probe"), Some(true));
    assert_eq!(json.bool_at("hardware_access"), Some(false));
    assert_eq!(json.bool_at("os_hid_access"), Some(false));
    assert_eq!(
        json.get("session").and_then(|s| s.str_at("write_policy")),
        Some("read-only")
    );
    let simulator = json.get("simulator").expect("simulator");
    assert_eq!(simulator.str_at("serial"), Some("ZAC009-SIMULATOR"));
    assert_eq!(simulator.str_at("vendor_id_hex"), Some("0x0483"));
    assert_eq!(simulator.str_at("product_id_hex"), Some("0x5750"));
    assert_eq!(simulator.str_at("state"), Some("ready"));
    assert_eq!(simulator.bool_at("is_simulator"), Some(true));
    let hashes = json.arr_at("fixture_hashes").expect("fixture hashes");
    assert_eq!(hashes.len(), 2);
    assert!(
        hashes
            .iter()
            .any(|entry| entry.str_at("sha256") == Some(&sha256_hex(&fixture_bank4())))
    );
    let supported = json.arr_at("supported").expect("supported");
    assert!(!supported.is_empty());
    assert!(
        supported
            .iter()
            .any(|entry| entry.as_str().is_some_and(|text| {
                text.contains("zac009-simulator library capability")
                    && text.contains("no CLI command surface yet")
                    && text.contains("nominal-unmeasured")
            }))
    );
    assert!(!supported.iter().any(|entry| {
        entry.as_str() == Some(
            "nominal RBJ PEQ response model (labeled nominal-unmeasured, not measured hardware response)",
        )
    }));
    assert!(!json.arr_at("unsupported").expect("unsupported").is_empty());
    let state = json.get("device_state").expect("state");
    assert_eq!(state.bool_at("pending_flush"), Some(false));
    assert_eq!(state.usize_at("dirty_mask"), Some(0));
    assert_eq!(json.usize_at("a1_frames"), Some(0));
    let log_meta = json.get("log_output").expect("log_output");
    assert_eq!(log_meta.str_at("path"), Some(log_path.as_str()));
    let entries = log_meta.usize_at("entries").unwrap_or(0);
    assert!(entries >= 4);
    let log_text = fs::read_to_string(&log_path).expect("read log");
    let lines: Vec<&str> = log_text.lines().collect();
    assert_eq!(lines.len(), entries);
    for line in &lines {
        let value = parse_json(line);
        assert!(value.get("seq").is_some());
        assert!(!value.has_key("ts"));
        assert!(value.get("direction").is_some());
        assert!(value.get("hex").is_some());
    }
    assert_a1_log_count(std::path::Path::new(&log_path), 0);
}

#[test]
fn outputs_and_docs_avoid_personal_absolute_paths() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    for args in [
        vec!["devices"],
        vec!["info"],
        vec!["read-channel", "H3"],
        vec!["diagnostics"],
        vec!["simulator"],
    ] {
        let output = cli_ok(&args);
        assert!(
            !output.stdout.contains(manifest_dir),
            "output for {args:?} leaked workspace manifest path"
        );
        assert!(
            !output.stdout.contains("/home/"),
            "output for {args:?} leaked personal path"
        );
        assert!(!output.stdout.contains("\\Users\\"));
    }
    let readme = fs::read_to_string(std::path::Path::new(manifest_dir).join("README.md"))
        .expect("read CLI README");
    assert!(!readme.contains(manifest_dir));
    assert!(!readme.contains("/home/"));
    assert!(!readme.contains("\\Users\\"));
}

fn assert_write_accounting(
    json: &J,
    expected_a1: usize,
    expected_a2: Option<usize>,
    expected_state_mutated: bool,
) {
    let a1 = json.usize_at("a1_frames").expect("a1_frames");
    let a2 = json.usize_at("a2_frames").expect("a2_frames");
    let writes = json.bool_at("writes_performed").expect("writes_performed");
    let state_mutated = json
        .get("state_mutated")
        .expect("state_mutated")
        .as_bool()
        .expect("state_mutated boolean");
    assert_eq!(a1, expected_a1, "unexpected a1_frames");
    if let Some(expected) = expected_a2 {
        assert_eq!(a2, expected, "unexpected a2_frames");
    }
    assert_eq!(
        writes,
        a1 > 0,
        "writes_performed must equal (a1_frames > 0)"
    );
    assert_eq!(state_mutated, expected_state_mutated);
}

#[test]
fn all_commands_report_consistent_write_accounting() {
    let temp = TempDir::new("accounting");
    let snapshot_path = temp.path_str("device.zacdev");

    let devices = cli_ok(&["devices"]);
    assert_write_accounting(&devices.json, 0, Some(0), false);

    let info = cli_ok(&["info"]);
    assert_write_accounting(&info.json, 0, None, false);

    let read = cli_ok(&["read-channel", "H3"]);
    assert_write_accounting(&read.json, 0, None, false);

    let snapshot = cli_ok(&["snapshot", "--output", &snapshot_path]);
    assert_write_accounting(&snapshot.json, 0, None, false);

    let diff = cli(&["diff", &snapshot_path, &snapshot_path]);
    assert_eq!(diff.code, 0);
    assert_write_accounting(&diff.json, 0, Some(0), false);

    let validate = cli_ok(&["validate-preset", &snapshot_path]);
    assert_write_accounting(&validate.json, 0, Some(0), false);

    let (plan_json, plan_id, _log) = plan_for_block2_record17(&temp, "acct-plan.log");
    assert_write_accounting(&plan_json, 0, None, false);

    let applied = cli_ok(&[
        "apply",
        "--block",
        "2",
        "--record",
        "17",
        "--set-record",
        PEQ_PROPOSED_HEX,
        "--confirm",
        &plan_id,
    ]);
    assert_write_accounting(&applied.json, 1, None, true);

    let roundtrip = cli_ok(&["simulator", "--scenario", "roundtrip"]);
    assert_write_accounting(&roundtrip.json, 2, Some(9), true);

    let faults = cli_ok(&["simulator", "--scenario", "faults"]);
    assert_write_accounting(&faults.json, 5, Some(21), true);

    let diagnostics = cli_ok(&["diagnostics"]);
    assert_write_accounting(&diagnostics.json, 0, None, false);

    // Every successful command populates all accounting fields, and offline
    // commands never claim writes.
    for (name, output) in [
        ("devices", &devices.json),
        ("info", &info.json),
        ("read-channel", &read.json),
        ("snapshot", &snapshot.json),
        ("diff", &diff.json),
        ("validate-preset", &validate.json),
        ("plan", &plan_json),
        ("apply", &applied.json),
        ("roundtrip", &roundtrip.json),
        ("faults", &faults.json),
        ("diagnostics", &diagnostics.json),
    ] {
        assert!(
            output.get("writes_performed").is_some()
                && output.get("a1_frames").is_some()
                && output.get("a2_frames").is_some()
                && output.get("state_mutated").is_some(),
            "missing accounting field for {name}"
        );
    }
    for offline in [&devices.json, &diff.json, &validate.json] {
        assert_eq!(offline.bool_at("writes_performed"), Some(false));
        assert_eq!(offline.usize_at("a1_frames"), Some(0));
        assert_eq!(offline.usize_at("a2_frames"), Some(0));
        assert_eq!(offline.bool_at("state_mutated"), Some(false));
    }
}

#[test]
fn fixture_options_rejected_on_commands_that_do_not_load_fixtures() {
    let temp = TempDir::new("fixture-flags");
    let snapshot_path = temp.path_str("device.zacdev");
    cli_ok(&["snapshot", "--output", &snapshot_path]);

    let fixture_dir = TempDir::new("fixture-flags-dir");
    fs::copy(fixture_path("bank-03.bin"), fixture_dir.join("bank-03.bin")).unwrap();
    fs::copy(fixture_path("bank-04.bin"), fixture_dir.join("bank-04.bin")).unwrap();
    let valid_dir = fixture_dir.path().to_string_lossy().into_owned();
    let valid_bank4 = fixture_dir
        .join("bank-04.bin")
        .to_string_lossy()
        .into_owned();
    let nonexistent = temp.path_str("nonexistent-fixture");
    let nonexistent_file = temp.path_str("nonexistent-bank-04.bin");

    let commands: Vec<(&str, Vec<String>)> = vec![
        ("devices", vec!["devices".to_owned()]),
        (
            "diff",
            vec![
                "diff".to_owned(),
                snapshot_path.clone(),
                snapshot_path.clone(),
            ],
        ),
        (
            "validate-preset",
            vec!["validate-preset".to_owned(), snapshot_path.clone()],
        ),
    ];
    let fixture_options = [
        ("--fixture-dir", nonexistent.as_str()),
        ("--fixture-dir", valid_dir.as_str()),
        ("--fixture-bank03", nonexistent.as_str()),
        ("--fixture-bank03", valid_dir.as_str()),
        ("--fixture-bank04", nonexistent_file.as_str()),
        ("--fixture-bank04", valid_bank4.as_str()),
    ];
    for (command_name, base_args) in &commands {
        for (option, value) in fixture_options {
            let mut args = base_args.clone();
            args.push(option.to_owned());
            args.push(value.to_owned());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let output = cli_err(&refs, 2);
            assert_no_transport_error_discriminator(&output.json);
            let error = output.json.get("error").expect("error");
            assert_eq!(error.str_at("code"), Some("invalid_arguments"));
            let message = error.str_at("message").unwrap_or("");
            assert!(
                message.contains(option),
                "error for {command_name} missing option {option}: {message}"
            );
            assert!(
                message.contains(command_name),
                "error for {command_name} missing command name: {message}"
            );
        }
    }
}
