//! Command handlers for the headless `zac009` CLI.

use std::collections::BTreeMap;
use std::path::Path;

use zac009_core::{BlockSnapshot, ChannelId, WritePlan};
use zac009_protocol::BankGroup;
use zac009_simulator::{
    APP_VERSION_STR, FixtureMetadata, IS_SIMULATOR, SIMULATOR_FIRMWARE, SIMULATOR_PRODUCT_ID,
    SIMULATOR_SERIAL, SIMULATOR_VENDOR_ID, SimulatorDevice, SimulatorTransport, sha256_hex,
};
use zac009_transport::{DeviceIdentity, Transport};

use crate::args::{ParsedCli, SubParser};
use crate::error::{CliError, EXIT_NEGATIVE, EXIT_OK, EXIT_POLICY};
use crate::fixtures::load_fixtures;
use crate::io::{
    LoadedSnapshot, SnapshotKind, count_request_kind, export_log, hex_encode, load_snapshot,
    write_atomic,
};
use crate::json::{Json, arr, obj};
use crate::render::{
    ack_json, add_fixture_context, base_success, block_snapshot_json, connection_state_str,
    decoded_channel_json, device_snapshot_json, identity_json, log_counts_json, plan_json,
    set_write_accounting, simulator_state_json, snapshot_metadata_json, standard_limitations,
};
use crate::runtime::{apply_error, open_simulator_session, plan_error, session_error};
use crate::scenario;
use crate::validate::validate_snapshot;

/// Result of one CLI command: JSON document + exit code.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub json: Json,
    pub exit: u8,
}

impl CommandOutput {
    fn ok(json: Json) -> Self {
        Self {
            json,
            exit: EXIT_OK,
        }
    }
}

type CmdResult = Result<CommandOutput, CliError>;

/// Accounting for a policy error envelope.
///
/// `writes_performed` follows the documented definition: at least one A1
/// write-request frame was sent to the transport (an attempted write,
/// including timeout/corrupted-ACK attempts). It does not prove ACK, readback
/// or mutation. `state_mutated` is `false` when zero A1 frames were sent (no
/// write could have mutated state) and `null` (unknown) when a frame was sent,
/// because a pre-dispatch timeout may send a frame without mutating state.
fn policy_error_accounting(a1_frames: usize) -> (bool, Json) {
    let state_mutated = if a1_frames == 0 {
        Json::from(false)
    } else {
        Json::Null
    };
    (a1_frames > 0, state_mutated)
}

fn enrich_policy_error(error: CliError, device: &SimulatorDevice) -> CliError {
    if error.exit == EXIT_POLICY {
        let a1 = count_request_kind(device, 0xA1);
        let (writes_performed, state_mutated) = policy_error_accounting(a1);
        error
            .with_detail("writes_performed", writes_performed.into())
            .with_detail("a1_frames", a1.into())
            .with_detail("state_mutated", state_mutated)
    } else {
        error
    }
}

fn attach_log_output(
    result: CmdResult,
    device: &SimulatorDevice,
    log_output: Option<&Path>,
) -> CmdResult {
    match log_output {
        None => result,
        Some(path) => {
            let export_result = export_log(path, device);
            match result {
                Ok(mut output) => {
                    let metadata = export_result?;
                    output.json.insert("log_output", metadata);
                    Ok(output)
                }
                Err(error) => {
                    let _ = export_result;
                    Err(error)
                }
            }
        }
    }
}

fn attach_log_output_error_only(
    error: CliError,
    log_output: Option<&Path>,
) -> Result<CommandOutput, CliError> {
    if let Some(path) = log_output {
        let device = SimulatorDevice::new();
        let _ = export_log(path, &device);
    }
    Err(error)
}

/// Dispatch a parsed command.
///
/// # Errors
///
/// Returns a structured `CliError` for usage, protocol/IO, policy or
/// unsupported-transport failures.
pub fn dispatch(parsed: &ParsedCli) -> CmdResult {
    if parsed.global.transport == crate::args::TransportKind::Usb {
        return Err(CliError::unsupported(
            "unsupported_transport",
            "--transport usb is unsupported in this phase; only the in-memory simulator is implemented",
        )
        .with_detail("requested_transport", "usb".into())
        .with_detail("hardware_access", false.into())
        .with_detail("os_hid_access", false.into())
        .with_detail(
            "reason",
            "USB HID transport is not implemented; no device enumeration, OS/HID access, write, reset, save or probing was attempted"
                .into(),
        ));
    }
    let command = parsed.command.as_deref().ok_or_else(|| {
        CliError::usage(
            "missing_command",
            "no command specified; run `zac009 --help` for the command list",
        )
    })?;
    match command {
        "devices" => cmd_devices(parsed),
        "info" => cmd_info(parsed),
        "read-channel" => cmd_read_channel(parsed),
        "snapshot" => cmd_snapshot(parsed),
        "diff" => cmd_diff(parsed),
        "validate-preset" => cmd_validate_preset(parsed),
        "plan" => cmd_plan(parsed),
        "apply" => cmd_apply(parsed),
        "simulator" => cmd_simulator(parsed),
        "diagnostics" => cmd_diagnostics(parsed),
        other => Err(CliError::usage(
            "unknown_command",
            format!("unknown command {other:?}; run `zac009 --help` for the command list"),
        )),
    }
}

fn reject_offline_log_output(
    global: &crate::args::GlobalOptions,
    command: &str,
) -> Result<(), CliError> {
    if global.log_output.is_some() {
        Err(CliError::usage(
            "invalid_arguments",
            format!("--log-output is not supported for offline {command} (no simulator session)"),
        ))
    } else {
        Ok(())
    }
}

/// Reject fixture-selection options on commands that never load fixtures
/// (`devices`, `diff`, `validate-preset`) instead of silently ignoring them.
fn reject_fixture_options(
    global: &crate::args::GlobalOptions,
    command: &str,
) -> Result<(), CliError> {
    for (name, present) in [
        ("--fixture-dir", global.fixture_dir.is_some()),
        ("--fixture-bank03", global.fixture_bank03.is_some()),
        ("--fixture-bank04", global.fixture_bank04.is_some()),
    ] {
        if present {
            return Err(CliError::usage(
                "invalid_arguments",
                format!(
                    "{name} is not supported for {command} (this command does not load fixtures)"
                ),
            ));
        }
    }
    Ok(())
}

fn require_no_positionals(parser: &SubParser, usage: &str) -> Result<(), CliError> {
    parser.expect_positionals(0, usage)
}

fn cmd_devices(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &[], &[])?;
    require_no_positionals(&parser, "zac009 devices")?;
    reject_fixture_options(&parsed.global, "devices")?;
    let device = SimulatorDevice::new();
    let transport = SimulatorTransport::new(device.clone());
    let identity = transport.identity().clone();
    let state = transport.state();
    drop(transport);
    let entry = obj([
        ("id", "simulator-0".into()),
        ("simulated", true.into()),
        ("transport", "simulator".into()),
        ("vendor_id", identity.vendor_id.into()),
        ("product_id", identity.product_id.into()),
        (
            "vid",
            identity.vendor_id.map(|value| format!("0x{value:04x}")).into(),
        ),
        (
            "pid",
            identity.product_id.map(|value| format!("0x{value:04x}")).into(),
        ),
        ("firmware", SIMULATOR_FIRMWARE.into()),
        ("firmware_version", APP_VERSION_STR.into()),
        ("serial", identity.serial.clone().into()),
        ("state", connection_state_str(state).into()),
        ("mode", Json::Null),
        ("mode_status", "unknown".into()),
        ("read_only_default", true.into()),
        ("hardware_access", false.into()),
        ("os_hid_access", false.into()),
        (
            "note",
            "logical simulator identity only; no physical device enumeration or OS/HID access occurred"
                .into(),
        ),
    ]);
    let mut json = base_success("devices");
    set_write_accounting(&mut json, 0, 0, Some(false));
    json.insert("device_count", 1_u8.into());
    json.insert("devices", arr(vec![entry]));
    json.insert("hardware_access", false.into());
    json.insert("os_hid_access", false.into());
    json.insert("limitations", standard_limitations());
    let result = Ok(CommandOutput::ok(json));
    attach_log_output(result, &device, parsed.global.log_output.as_deref())
}

fn session_identity_json(identity: &DeviceIdentity) -> Json {
    identity_json(identity)
}

fn cmd_info(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &[], &[])?;
    require_no_positionals(&parser, "zac009 info")?;
    let bundle = load_fixtures(&parsed.global)?;
    let device = bundle.new_device()?;
    let mut session = open_simulator_session(&device, false)?;
    let identity = session.identity();
    let firmware = session.firmware_version().unwrap_or("").to_owned();
    let write_policy = if session.write_policy().allows_writes() {
        "allow-writes"
    } else {
        "read-only"
    };
    let session_json = obj([
        ("address", session.address().into()),
        ("session_id", session.session_id().raw().into()),
        ("simulated", IS_SIMULATOR.into()),
        ("transport", "simulator".into()),
        ("verified", session.is_verified().into()),
        ("firmware_version", firmware.clone().into()),
        (
            "device_identity_verified",
            session.is_device_identity_verified().into(),
        ),
        ("identity", session_identity_json(session.device_identity())),
        ("identity_binding", identity_json(&identity.device)),
        (
            "firmware_binding",
            identity.firmware_version.as_str().into(),
        ),
        ("write_policy", write_policy.into()),
        (
            "write_policy_allows_writes",
            session.write_policy().allows_writes().into(),
        ),
        ("is_faulted", session.is_faulted().into()),
        ("write_recovery_state", "clear".into()),
        ("dsp_effect_verified", false.into()),
        ("persisted_verified", false.into()),
        (
            "timeout_ms",
            u64::try_from(session.timeout().as_millis())
                .unwrap_or(u64::MAX)
                .into(),
        ),
    ]);
    let _ = session.close();
    let a1_frames = count_request_kind(&device, 0xA1);
    let a2_frames = count_request_kind(&device, 0xA2);
    let mut json = base_success("info");
    add_fixture_context(&mut json, &bundle, &device);
    json.insert("firmware", firmware.clone().into());
    json.insert("firmware_version", firmware.into());
    json.insert("firmware_verified", true.into());
    json.insert("identity", identity_json(&identity.device));
    json.insert("write_policy", write_policy.into());
    json.insert("session", session_json);
    json.insert("mode", Json::Null);
    json.insert("mode_status", "unknown".into());
    set_write_accounting(&mut json, a1_frames, a2_frames, Some(false));
    json.insert(
        "simulator",
        obj([
            ("simulated", true.into()),
            ("transport", "simulator".into()),
        ]),
    );
    json.insert(
        "evidence_labels",
        obj([
            ("firmware", "VERIFIED_RUNTIME (exact MLPH-EV1.03 reply)".into()),
            (
                "device_identity",
                "simulator logical identity 0483:5750 serial ZAC009-SIMULATOR; not a physical enumeration"
                    .into(),
            ),
            ("mode", "UNKNOWN (mode: null; no mode mapping invented)".into()),
            (
                "ack_vs_readback_vs_effect_vs_persistence",
                "ACK, RAM readback, DSP audio effect and EEPROM persistence are distinct states"
                    .into(),
            ),
        ]),
    );
    json.insert("limitations", standard_limitations());
    let result = Ok(CommandOutput::ok(json));
    attach_log_output(result, &device, parsed.global.log_output.as_deref())
}

fn cmd_read_channel(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &[], &[])?;
    parser.expect_positionals(1, "zac009 read-channel <H1..H10>")?;
    let channel_text = &parser.positionals()[0];
    let channel = ChannelId::parse(channel_text).map_err(|error| {
        CliError::usage(
            "invalid_channel",
            format!("{error}; usage: zac009 read-channel <H1..H10>"),
        )
    })?;
    let bundle = load_fixtures(&parsed.global)?;
    let device = bundle.new_device()?;
    let mut session = open_simulator_session(&device, false)?;
    let block_read = session
        .read_block(BankGroup::Bank4, channel.block_index())
        .map_err(session_error)?;
    let _ = session.close();
    let decoded =
        decoded_channel_json(channel, &block_read.bytes).map_err(CliError::in_simulator)?;
    let a1_frames = count_request_kind(&device, 0xA1);
    let a2_frames = count_request_kind(&device, 0xA2);
    let mut json = base_success("read-channel");
    add_fixture_context(&mut json, &bundle, &device);
    json.insert("channel", channel.label().into());
    json.insert("channel_number", channel.number().into());
    json.insert("block", channel.block_index().into());
    json.insert("group", 4_u8.into());
    json.insert("group_hex", "0x04".into());
    json.insert("block_size", block_read.bytes.len().into());
    json.insert("block_sha256", sha256_hex(&block_read.bytes).into());
    json.insert("decoded", decoded);
    set_write_accounting(&mut json, a1_frames, a2_frames, Some(false));
    json.insert("limitations", standard_limitations());
    let result = Ok(CommandOutput::ok(json));
    attach_log_output(result, &device, parsed.global.log_output.as_deref())
}

fn cmd_snapshot(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &["--output", "--block", "--blocks"], &[])?;
    require_no_positionals(
        &parser,
        "zac009 snapshot --output <path> [--blocks all|0,1,...] [--block <0..9>]",
    )?;
    let output_text = parser
        .value("--output")
        .ok_or_else(|| CliError::usage("missing_argument", "snapshot requires --output <path>"))?;
    let output_path = Path::new(output_text);
    let block_option = parser
        .value("--block")
        .map(crate::args::parse_block)
        .transpose()?;
    let blocks_option = parser
        .value("--blocks")
        .map(crate::args::parse_blocks_list)
        .transpose()?;
    if block_option.is_some() && blocks_option.is_some() {
        return Err(CliError::usage(
            "conflicting_options",
            "--block cannot be combined with --blocks",
        ));
    }
    let bundle = load_fixtures(&parsed.global)?;
    let device = bundle.new_device()?;
    let mut session = open_simulator_session(&device, false)?;

    let (format, encoded, snapshot_summary, snapshot_json, blocks_list) =
        if let Some(block) = block_option {
            let snapshot = session.snapshot_block(block).map_err(session_error)?;
            let encoded = snapshot.encode().map_err(|error| {
                CliError::protocol("snapshot_encode_error", error.to_string()).in_simulator()
            })?;
            let summary = obj([
                ("group", snapshot.group().wire_byte().into()),
                ("block", snapshot.block().into()),
                ("size", snapshot.bytes().len().into()),
                ("sha256", snapshot.sha256_hex().into()),
                ("mode", Json::Null),
            ]);
            (
                "ZACBLK01",
                encoded,
                summary,
                block_snapshot_json(&snapshot),
                vec![snapshot.block()],
            )
        } else {
            let blocks = blocks_option.unwrap_or_else(|| (0_u8..10).collect());
            let snapshot = session
                .snapshot_device(&blocks, true)
                .map_err(session_error)?;
            let encoded = snapshot.encode().map_err(|error| {
                CliError::protocol("snapshot_encode_error", error.to_string()).in_simulator()
            })?;
            let blocks_summary = arr(snapshot
                .blocks()
                .iter()
                .map(|block| {
                    obj([
                        ("group", block.group().wire_byte().into()),
                        ("block", block.block().into()),
                        ("size", block.bytes().len().into()),
                        ("sha256", block.sha256_hex().into()),
                        ("mode", Json::Null),
                    ])
                })
                .collect());
            let summary = obj([
                ("group", 4_u8.into()),
                ("group_name", "bank4".into()),
                ("blocks", blocks_summary),
                ("block_count", snapshot.blocks().len().into()),
                (
                    "globals",
                    snapshot
                        .globals()
                        .map_or(Json::Null, |globals| hex_encode(globals).into()),
                ),
            ]);
            (
                "ZACDEV01",
                encoded,
                summary,
                device_snapshot_json(&snapshot),
                blocks,
            )
        };
    let _ = session.close();
    let file_sha = sha256_hex(&encoded);
    write_atomic(output_path, &encoded)?;
    let a1_frames = count_request_kind(&device, 0xA1);
    let a2_frames = count_request_kind(&device, 0xA2);
    let mut json = base_success("snapshot");
    add_fixture_context(&mut json, &bundle, &device);
    json.insert("format", format.into());
    json.insert("format_version", 1_u8.into());
    json.insert("path", output_text.into());
    json.insert("sha256", file_sha.as_str().into());
    json.insert("size", encoded.len().into());
    json.insert("block_count", blocks_list.len().into());
    json.insert(
        "blocks",
        arr(blocks_list.into_iter().map(Json::from).collect()),
    );
    json.insert("snapshot_summary", snapshot_summary);
    json.insert("snapshot", snapshot_json);
    json.insert("mode", Json::Null);
    json.insert("mode_status", "unknown".into());
    set_write_accounting(&mut json, a1_frames, a2_frames, Some(false));
    json.insert("limitations", standard_limitations());
    let result = Ok(CommandOutput::ok(json));
    attach_log_output(result, &device, parsed.global.log_output.as_deref())
}

fn snapshot_metadata_differences(before: &SnapshotKind, after: &SnapshotKind, out: &mut Vec<Json>) {
    fn push(out: &mut Vec<Json>, field: &str, before: Json, after: Json) {
        if before != after {
            out.push(obj([
                ("field", field.into()),
                ("before", before),
                ("after", after),
            ]));
        }
    }
    fn compare_identity(before: &DeviceIdentity, after: &DeviceIdentity, out: &mut Vec<Json>) {
        push(
            out,
            "device.vendor_id",
            before.vendor_id.into(),
            after.vendor_id.into(),
        );
        push(
            out,
            "device.product_id",
            before.product_id.into(),
            after.product_id.into(),
        );
        push(
            out,
            "device.serial",
            before.serial.clone().into(),
            after.serial.clone().into(),
        );
        push(
            out,
            "device.firmware",
            before.firmware.clone().into(),
            after.firmware.clone().into(),
        );
    }
    match (before, after) {
        (SnapshotKind::Device(before), SnapshotKind::Device(after)) => {
            push(
                out,
                "address",
                before.address().into(),
                after.address().into(),
            );
            push(
                out,
                "firmware_version",
                before.firmware_version().into(),
                after.firmware_version().into(),
            );
            push(out, "mode", before.mode().into(), after.mode().into());
            compare_identity(before.device(), after.device(), out);
        }
        (SnapshotKind::Block(before), SnapshotKind::Block(after)) => {
            push(
                out,
                "address",
                before.address().into(),
                after.address().into(),
            );
            push(
                out,
                "firmware_version",
                before.firmware_version().into(),
                after.firmware_version().into(),
            );
            push(out, "mode", before.mode().into(), after.mode().into());
            push(
                out,
                "group",
                before.group().wire_byte().into(),
                after.group().wire_byte().into(),
            );
            push(out, "block", before.block().into(), after.block().into());
            compare_identity(before.device(), after.device(), out);
        }
        _ => {}
    }
}

fn collect_block_map(snapshot: &SnapshotKind) -> BTreeMap<(u8, u8), &BlockSnapshot> {
    let mut map = BTreeMap::new();
    match snapshot {
        SnapshotKind::Device(device) => {
            for block in device.blocks() {
                map.insert((block.group().wire_byte(), block.block()), block);
            }
        }
        SnapshotKind::Block(block) => {
            map.insert((block.group().wire_byte(), block.block()), block);
        }
    }
    map
}

fn compare_blocks(
    before: &SnapshotKind,
    after: &SnapshotKind,
) -> (Vec<Json>, Vec<Json>, Vec<Json>, Vec<Json>, usize) {
    let before_map = collect_block_map(before);
    let after_map = collect_block_map(after);
    let mut byte_differences = Vec::new();
    let mut record_differences = Vec::new();
    let mut missing_in_after = Vec::new();
    let mut missing_in_before = Vec::new();
    let mut compared = Vec::new();
    let mut missing_count = 0_usize;
    for (key, before_block) in &before_map {
        let Some(after_block) = after_map.get(key) else {
            missing_in_after.push(obj([("group", key.0.into()), ("block", key.1.into())]));
            missing_count += 1;
            continue;
        };
        compared.push(obj([("group", key.0.into()), ("block", key.1.into())]));
        let group = key.0;
        let block_index = key.1;
        let before_bytes = before_block.bytes();
        let after_bytes = after_block.bytes();
        let max_len = before_bytes.len().max(after_bytes.len());
        let mut offset = 0_usize;
        while offset < max_len {
            let record = u8::try_from(offset / 8).unwrap_or(u8::MAX);
            let record_start = offset / 8 * 8;
            let record_end = record_start + 8;
            let old_record = before_bytes.get(record_start..record_end);
            let new_record = after_bytes.get(record_start..record_end);
            if old_record != new_record {
                let old_hex = old_record.map_or_else(String::new, hex_encode);
                let new_hex = new_record.map_or_else(String::new, hex_encode);
                record_differences.push(obj([
                    ("group", group.into()),
                    ("block", block_index.into()),
                    ("record", record.into()),
                    ("offset", record_start.into()),
                    ("block_offset", record_start.into()),
                    ("old", old_hex.as_str().into()),
                    ("new", new_hex.as_str().into()),
                    ("old_hex", old_hex.as_str().into()),
                    ("new_hex", new_hex.as_str().into()),
                ]));
            }
            for lane_offset in record_start..record_end {
                let old_byte = before_bytes.get(lane_offset).copied();
                let new_byte = after_bytes.get(lane_offset).copied();
                if old_byte != new_byte {
                    let old_hex = old_byte.map_or_else(String::new, |byte| format!("{byte:02x}"));
                    let new_hex = new_byte.map_or_else(String::new, |byte| format!("{byte:02x}"));
                    byte_differences.push(obj([
                        ("group", group.into()),
                        ("block", block_index.into()),
                        ("record", record.into()),
                        ("record_offset", (lane_offset % 8).into()),
                        ("block_offset", lane_offset.into()),
                        ("offset", lane_offset.into()),
                        ("old", old_hex.as_str().into()),
                        ("new", new_hex.as_str().into()),
                        ("old_hex", old_hex.as_str().into()),
                        ("new_hex", new_hex.as_str().into()),
                    ]));
                }
            }
            offset = record_end;
        }
    }
    for key in after_map.keys() {
        if !before_map.contains_key(key) {
            missing_in_before.push(obj([("group", key.0.into()), ("block", key.1.into())]));
            missing_count += 1;
        }
    }
    (
        byte_differences,
        record_differences,
        missing_in_after,
        missing_in_before,
        missing_count,
    )
}

fn globals_difference(before: &SnapshotKind, after: &SnapshotKind) -> (Json, usize) {
    let before_globals = match before {
        SnapshotKind::Device(device) => device.globals().copied(),
        SnapshotKind::Block(_) => None,
    };
    let after_globals = match after {
        SnapshotKind::Device(device) => device.globals().copied(),
        SnapshotKind::Block(_) => None,
    };
    match (before_globals, after_globals) {
        (Some(old), Some(new)) if old == new => (Json::Null, 0),
        (None, None) => (Json::Null, 0),
        (old, new) => {
            let mut bytes = Vec::new();
            if let (Some(old), Some(new)) = (old, new) {
                for (offset, (old_byte, new_byte)) in old.iter().zip(new.iter()).enumerate() {
                    if old_byte != new_byte {
                        let old_hex = format!("{old_byte:02x}");
                        let new_hex = format!("{new_byte:02x}");
                        bytes.push(obj([
                            ("offset", offset.into()),
                            ("old", old_hex.as_str().into()),
                            ("new", new_hex.as_str().into()),
                            ("old_hex", old_hex.as_str().into()),
                            ("new_hex", new_hex.as_str().into()),
                        ]));
                    }
                }
            }
            let count = if old.is_some() == new.is_some() {
                bytes.len()
            } else {
                bytes.len().max(1)
            };
            let value = obj([
                (
                    "before_hex",
                    old.map_or(Json::Null, |raw| Json::from(hex_encode(&raw))),
                ),
                (
                    "after_hex",
                    new.map_or(Json::Null, |raw| Json::from(hex_encode(&raw))),
                ),
                ("byte_differences", arr(bytes)),
            ]);
            (value, count)
        }
    }
}

fn snapshot_input_json(path: &str, loaded: &LoadedSnapshot) -> Json {
    obj([
        ("path", path.into()),
        ("format", loaded.kind.format().into()),
        ("kind", loaded.kind.label().into()),
        ("file_sha256", loaded.sha256.as_str().into()),
        ("file_size", loaded.bytes.len().into()),
        ("snapshot", snapshot_metadata_json(&loaded.kind)),
    ])
}

fn cmd_diff(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &[], &[])?;
    parser.expect_positionals(2, "zac009 diff <before-snapshot> <after-snapshot>")?;
    reject_offline_log_output(&parsed.global, "diff")?;
    reject_fixture_options(&parsed.global, "diff")?;
    let before_path_text = &parser.positionals()[0];
    let after_path_text = &parser.positionals()[1];
    let before = load_snapshot(Path::new(before_path_text))?;
    let after = load_snapshot(Path::new(after_path_text))?;
    if std::mem::discriminant(&before.kind) != std::mem::discriminant(&after.kind) {
        return Err(CliError::protocol(
            "snapshot_type_mismatch",
            format!(
                "cannot diff different snapshot formats: {} vs {}",
                before.kind.format(),
                after.kind.format()
            ),
        ));
    }
    let mut metadata_differences = Vec::new();
    snapshot_metadata_differences(&before.kind, &after.kind, &mut metadata_differences);
    let (byte_differences, record_differences, missing_in_after, missing_in_before, missing_count) =
        compare_blocks(&before.kind, &after.kind);
    let (globals_diff, globals_count) = globals_difference(&before.kind, &after.kind);
    let metadata_count = metadata_differences.len();
    let byte_count = byte_differences.len();
    let record_count = record_differences.len();
    let equal = byte_count == 0
        && record_count == 0
        && globals_count == 0
        && missing_count == 0
        && metadata_count == 0;
    let difference_count = byte_count + globals_count + missing_count + metadata_count;
    let mut json = base_success("diff");
    json.insert("offline", true.into());
    json.insert("before", snapshot_input_json(before_path_text, &before));
    json.insert("after", snapshot_input_json(after_path_text, &after));
    json.insert("equal", equal.into());
    json.insert(
        "equal_bytes",
        (byte_count == 0 && globals_count == 0 && missing_count == 0).into(),
    );
    json.insert("difference_count", difference_count.into());
    json.insert("byte_difference_count", byte_count.into());
    json.insert("record_difference_count", record_count.into());
    json.insert("metadata_difference_count", metadata_count.into());
    json.insert("missing_block_count", missing_count.into());
    json.insert("globals_difference_count", globals_count.into());
    json.insert("byte_differences", arr(byte_differences));
    json.insert("record_differences", arr(record_differences));
    json.insert("metadata_differences", arr(metadata_differences));
    json.insert("missing_in_after", arr(missing_in_after));
    json.insert("missing_in_before", arr(missing_in_before));
    json.insert("globals_difference", globals_diff);
    set_write_accounting(&mut json, 0, 0, Some(false));
    json.insert("limitations", standard_limitations());
    Ok(CommandOutput {
        json,
        exit: if equal { EXIT_OK } else { EXIT_NEGATIVE },
    })
}

fn cmd_validate_preset(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &[], &[])?;
    parser.expect_positionals(1, "zac009 validate-preset <snapshot-file>")?;
    reject_offline_log_output(&parsed.global, "validate-preset")?;
    reject_fixture_options(&parsed.global, "validate-preset")?;
    let path_text = &parser.positionals()[0];
    let loaded = load_snapshot(Path::new(path_text))?;
    let report = validate_snapshot(&loaded.kind);
    let valid = report.valid();
    let mut json = base_success("validate-preset");
    json.insert("offline", true.into());
    json.insert("device_io", false.into());
    json.insert("path", path_text.as_str().into());
    json.insert("format", loaded.kind.format().into());
    json.insert("kind", loaded.kind.label().into());
    json.insert("file_sha256", loaded.sha256.as_str().into());
    json.insert("file_size", loaded.bytes.len().into());
    json.insert("snapshot", snapshot_metadata_json(&loaded.kind));
    json.insert("valid", valid.into());
    json.insert("error_count", report.errors().into());
    json.insert("warning_count", report.warnings().into());
    json.insert("info_count", report.infos().into());
    json.insert("blocks_checked", report.blocks_checked.into());
    json.insert("records_checked", report.records_checked.into());
    json.insert("globals_checked", report.globals_checked.into());
    json.insert("issues", report.issues_json());
    set_write_accounting(&mut json, 0, 0, Some(false));
    json.insert("validation_limitations", arr(vec![
        "Offline snapshot validation only; no device or simulator session I/O was performed."
            .into(),
        "Errors reflect conservative codec/policy bounds; warnings/info (including unsupported/unknown fields) do not invalidate the snapshot."
            .into(),
    ]));
    json.insert("limitations", standard_limitations());
    Ok(CommandOutput {
        json,
        exit: if valid { EXIT_OK } else { EXIT_NEGATIVE },
    })
}

#[derive(Debug, Clone)]
enum SelectionSource {
    SetRecord {
        bytes: [u8; 8],
        hex: String,
    },
    RestoreSnapshot {
        path_display: String,
        snapshot: BlockSnapshot,
    },
}

#[derive(Debug, Clone)]
struct WriteSelection {
    block: u8,
    record: u8,
    source: SelectionSource,
}

impl WriteSelection {
    fn confirmation_hint(&self, plan_id: &str) -> String {
        match &self.source {
            SelectionSource::SetRecord { hex, .. } => format!(
                "zac009 apply --block {} --record {} --set-record {} --confirm {}",
                self.block, self.record, hex, plan_id
            ),
            SelectionSource::RestoreSnapshot { path_display, .. } => format!(
                "zac009 apply --restore-snapshot {} --block {} --record {} --confirm {}",
                path_display, self.block, self.record, plan_id
            ),
        }
    }
}

fn parse_write_selection(parser: &SubParser) -> Result<WriteSelection, CliError> {
    let block_text = parser.value("--block").ok_or_else(|| {
        CliError::usage(
            "missing_argument",
            "write selection requires --block <0..9>",
        )
    })?;
    let block = crate::args::parse_block(block_text)?;
    let record_text = parser.value("--record").ok_or_else(|| {
        CliError::usage(
            "missing_argument",
            "write selection requires --record <0..36>",
        )
    })?;
    let record = crate::args::parse_record(record_text)?;
    let set_record = parser.value("--set-record");
    let restore_snapshot = parser.value("--restore-snapshot");
    let source = match (set_record, restore_snapshot) {
        (Some(_), Some(_)) => {
            return Err(CliError::usage(
                "conflicting_options",
                "--set-record and --restore-snapshot are mutually exclusive",
            ));
        }
        (None, None) => {
            return Err(CliError::usage(
                "missing_argument",
                "write selection requires either --set-record <16 hex> or --restore-snapshot <ZACBLK01>",
            ));
        }
        (Some(hex_text), None) => {
            let bytes = crate::args::parse_record_hex(hex_text)?;
            SelectionSource::SetRecord {
                hex: hex_encode(&bytes),
                bytes,
            }
        }
        (None, Some(path_text)) => {
            let loaded = load_snapshot(Path::new(path_text))?;
            match loaded.kind {
                SnapshotKind::Block(snapshot) => SelectionSource::RestoreSnapshot {
                    path_display: path_text.to_owned(),
                    snapshot,
                },
                SnapshotKind::Device(_) => {
                    return Err(CliError::usage(
                        "invalid_restore_snapshot",
                        "restore snapshot must be a ZACBLK01 block snapshot, not a ZACDEV01 device snapshot",
                    ));
                }
            }
            // `loaded.bytes` is only kept for validation; snapshot owns bytes.
        }
    };
    Ok(WriteSelection {
        block,
        record,
        source,
    })
}

fn build_plan(
    session: &mut zac009_core::Session<SimulatorTransport>,
    selection: &WriteSelection,
) -> Result<WritePlan, CliError> {
    let current_block = session
        .read_block(BankGroup::Bank4, selection.block)
        .map_err(session_error)?;
    match &selection.source {
        SelectionSource::SetRecord { bytes, .. } => session
            .plan_record_write(&current_block, selection.record, *bytes)
            .map_err(plan_error),
        SelectionSource::RestoreSnapshot { snapshot, .. } => session
            .plan_restore_record(snapshot, &current_block, selection.record)
            .map_err(plan_error),
    }
}

fn cmd_plan(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(
        &parsed.args,
        &["--block", "--record", "--set-record", "--restore-snapshot"],
        &[],
    )?;
    require_no_positionals(
        &parser,
        "zac009 plan --block <0..9> --record <0..36> (--set-record <16 hex> | --restore-snapshot <ZACBLK01>)",
    )?;
    let selection = parse_write_selection(&parser)?;
    let bundle = load_fixtures(&parsed.global)?;
    let device = bundle.new_device()?;
    let result: CmdResult = (|| {
        let mut session = open_simulator_session(&device, true)?;
        let plan = build_plan(&mut session, &selection)?;
        let a1_frames = count_request_kind(&device, 0xA1);
        if a1_frames != 0 {
            return Err(CliError::protocol(
                "internal_safety_violation",
                format!("dry-run plan emitted {a1_frames} A1 write frame(s)"),
            )
            .in_simulator());
        }
        let _ = session.close();
        let a2_frames = count_request_kind(&device, 0xA2);
        let plan_id = plan.id().to_hex();
        let plan_summary = plan_json(&plan);
        let mut json = base_success("plan");
        add_fixture_context(&mut json, &bundle, &device);
        json.insert("plan_id", plan_id.as_str().into());
        json.insert("plan", plan_summary);
        json.insert("kind", plan.kind().as_str().into());
        json.insert("block", plan.block().into());
        json.insert("record", plan.record().into());
        json.insert(
            "predecessor_record_hex",
            hex_encode(plan.predecessor_record()).into(),
        );
        json.insert(
            "proposed_record_hex",
            hex_encode(plan.proposed_record()).into(),
        );
        json.insert("byte_diff_count", plan.byte_diff().len().into());
        json.insert(
            "expected_readback_sha256",
            hex_encode(&plan.expected_block_sha256()).into(),
        );
        set_write_accounting(&mut json, a1_frames, a2_frames, Some(false));
        json.insert(
            "confirmation_binding",
            obj([
                ("plan_id", plan_id.clone().into()),
                ("session_id", plan.session_id().raw().into()),
                ("address", plan.address().into()),
                (
                    "predecessor_block_sha256",
                    hex_encode(&plan.predecessor_block_sha256()).into(),
                ),
                ("explicit_confirmation_required", true.into()),
            ]),
        );
        json.insert(
            "confirmation_hint",
            selection.confirmation_hint(&plan_id).into(),
        );
        json.insert(
            "confirmation_note",
            "plan IDs bind session/plan/predecessor bytes; apply recomputes the plan in a fresh deterministic simulator process and requires --confirm <plan_id>; no A1 frame is sent by plan"
                .into(),
        );
        json.insert("limitations", standard_limitations());
        Ok(CommandOutput::ok(json))
    })();
    let result = match result {
        Ok(output) => Ok(output),
        Err(error) => Err(enrich_policy_error(error, &device)),
    };
    attach_log_output(result, &device, parsed.global.log_output.as_deref())
}

fn cmd_apply(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(
        &parsed.args,
        &[
            "--block",
            "--record",
            "--set-record",
            "--restore-snapshot",
            "--confirm",
        ],
        &[],
    )?;
    require_no_positionals(
        &parser,
        "zac009 apply --block <0..9> --record <0..36> (--set-record <16 hex> | --restore-snapshot <ZACBLK01>) --confirm <plan_id>",
    )?;
    let selection = parse_write_selection(&parser)?;
    let supplied_confirmation = match parser.value("--confirm").map(str::trim) {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => {
            let error = CliError::policy(
                "confirmation_missing",
                "apply requires explicit --confirm <plan_id> matching the recomputed plan ID; no default or automatic confirmation exists",
            )
            .with_detail("writes_performed", false.into())
            .with_detail("a1_frames", 0_u8.into())
            .with_detail("state_mutated", false.into());
            return attach_log_output_error_only(error, parsed.global.log_output.as_deref());
        }
    };
    let bundle = load_fixtures(&parsed.global)?;
    let device = bundle.new_device()?;
    let result: CmdResult = (|| {
        let mut session = open_simulator_session(&device, true)?;
        let plan = build_plan(&mut session, &selection)?;
        let recomputed_id = plan.id().to_hex();
        if !supplied_confirmation.eq_ignore_ascii_case(&recomputed_id) {
            return Err(CliError::policy(
                "confirmation_mismatch",
                "supplied --confirm value does not match the recomputed plan ID; no write was attempted",
            )
            .in_simulator()
            .with_detail("recomputed_plan_id", recomputed_id.into())
            .with_detail("supplied_confirmation", supplied_confirmation.as_str().into()));
        }
        let confirmation = session.confirm_plan(&plan).map_err(plan_error)?;
        let plan_summary = plan_json(&plan);
        let plan_id = recomputed_id.clone();
        let outcome = match &selection.source {
            SelectionSource::SetRecord { .. } => session
                .apply(plan.clone(), Some(confirmation))
                .map_err(apply_error)?,
            SelectionSource::RestoreSnapshot { .. } => session
                .apply_restore(plan.clone(), Some(confirmation))
                .map_err(apply_error)?,
        };
        let a1_frames = count_request_kind(&device, 0xA1);
        let a2_frames = count_request_kind(&device, 0xA2);
        let record_offset = usize::from(outcome.record) * 8;
        let readback_record_hex = outcome
            .readback_block
            .get(record_offset..record_offset + 8)
            .map_or_else(String::new, hex_encode);
        let _ = session.close();
        let mut json = base_success("apply");
        add_fixture_context(&mut json, &bundle, &device);
        json.insert("plan_id", plan_id.as_str().into());
        json.insert("plan", plan_summary);
        json.insert("kind", outcome.kind.as_str().into());
        json.insert("block", outcome.block.into());
        json.insert("record", outcome.record.into());
        json.insert("ack_received", outcome.flags.ack_received.into());
        json.insert("readback_matches", outcome.flags.readback_matches.into());
        json.insert(
            "dsp_effect_verified",
            outcome.flags.dsp_effect_verified.into(),
        );
        json.insert(
            "persisted_verified",
            outcome.flags.persisted_verified.into(),
        );
        json.insert("ack", ack_json(&outcome.ack));
        json.insert(
            "verification",
            obj([
                ("ack_received", outcome.flags.ack_received.into()),
                ("readback_matches", outcome.flags.readback_matches.into()),
                ("dsp_effect_verified", outcome.flags.dsp_effect_verified.into()),
                ("persisted_verified", outcome.flags.persisted_verified.into()),
                (
                    "note",
                    "ACK is MCU/transport acknowledgement only; RAM readback is not DSP audio effect proof or EEPROM persistence proof"
                        .into(),
                ),
            ]),
        );
        json.insert(
            "readback",
            obj([
                (
                    "block_sha256_before",
                    hex_encode(&outcome.block_sha256_before).into(),
                ),
                (
                    "block_sha256_after",
                    hex_encode(&outcome.block_sha256_after).into(),
                ),
                ("block_size", outcome.readback_block.len().into()),
                ("record_hex", readback_record_hex.as_str().into()),
                (
                    "readback_matches_expected",
                    outcome.flags.readback_matches.into(),
                ),
            ]),
        );
        json.insert(
            "confirmation",
            obj([
                ("explicit", true.into()),
                ("supplied_plan_id", supplied_confirmation.as_str().into()),
                ("plan_id_matched", true.into()),
                ("session_id", plan.session_id().raw().into()),
                (
                    "predecessor_block_sha256",
                    hex_encode(&plan.predecessor_block_sha256()).into(),
                ),
            ]),
        );
        let state_mutated = outcome.block_sha256_before != outcome.block_sha256_after;
        set_write_accounting(&mut json, a1_frames, a2_frames, Some(state_mutated));
        json.insert("simulator_state", simulator_state_json(&device));
        json.insert("limitations", standard_limitations());
        Ok(CommandOutput::ok(json))
    })();
    let result = match result {
        Ok(output) => Ok(output),
        Err(error) => Err(enrich_policy_error(error, &device)),
    };
    attach_log_output(result, &device, parsed.global.log_output.as_deref())
}

fn cmd_simulator(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &["--scenario"], &[])?;
    require_no_positionals(&parser, "zac009 simulator [--scenario roundtrip|faults]")?;
    if parsed.global.log_output.is_some() {
        return Err(CliError::usage(
            "invalid_arguments",
            "--log-output is not supported for the in-process simulator scenario command",
        ));
    }
    let scenario_name = parser.value("--scenario").unwrap_or("roundtrip");
    let bundle = load_fixtures(&parsed.global)?;
    let json = if scenario_name.eq_ignore_ascii_case("roundtrip") {
        scenario::run_roundtrip(&bundle).map_err(CliError::in_simulator)?
    } else if scenario_name.eq_ignore_ascii_case("faults") {
        scenario::run_faults(&bundle).map_err(CliError::in_simulator)?
    } else {
        return Err(CliError::usage(
            "invalid_scenario",
            format!("unknown simulator scenario {scenario_name:?}; expected roundtrip or faults"),
        ));
    };
    Ok(CommandOutput::ok(json))
}

fn cmd_diagnostics(parsed: &ParsedCli) -> CmdResult {
    let parser = SubParser::parse(&parsed.args, &[], &[])?;
    require_no_positionals(&parser, "zac009 diagnostics")?;
    let bundle = load_fixtures(&parsed.global)?;
    let device = bundle.new_device()?;
    let mut session = open_simulator_session(&device, false)?;
    let identity = session.identity();
    let firmware = session.firmware_version().unwrap_or("").to_owned();
    let write_policy = if session.write_policy().allows_writes() {
        "allow-writes"
    } else {
        "read-only"
    };
    let session_json = obj([
        ("address", session.address().into()),
        ("session_id", session.session_id().raw().into()),
        ("verified", session.is_verified().into()),
        ("firmware_version", firmware.clone().into()),
        (
            "device_identity_verified",
            session.is_device_identity_verified().into(),
        ),
        ("identity", identity_json(session.device_identity())),
        ("write_policy", write_policy.into()),
        (
            "write_policy_allows_writes",
            session.write_policy().allows_writes().into(),
        ),
        ("is_faulted", session.is_faulted().into()),
        ("dsp_effect_verified", false.into()),
        ("persisted_verified", false.into()),
        (
            "write_recovery_state",
            crate::runtime::write_recovery_state_str(session.write_recovery_state()).into(),
        ),
    ]);
    let _ = session.close();
    let transport = SimulatorTransport::new(device.clone());
    let transport_identity = transport.identity().clone();
    let transport_state = transport.state();
    let transport_is_simulator = transport.is_simulator();
    drop(transport);
    let a1_frames = count_request_kind(&device, 0xA1);
    let a2_frames = count_request_kind(&device, 0xA2);
    let mut json = base_success("diagnostics");
    add_fixture_context(&mut json, &bundle, &device);
    json.insert("firmware", firmware.clone().into());
    json.insert("firmware_version", firmware.into());
    json.insert("identity", identity_json(&identity.device));
    json.insert("write_policy", write_policy.into());
    json.insert("session", session_json);
    json.insert(
        "simulator",
        obj([
            ("simulated", true.into()),
            ("transport", "simulator".into()),
            ("is_simulator", transport_is_simulator.into()),
            ("vendor_id", transport_identity.vendor_id.into()),
            ("product_id", transport_identity.product_id.into()),
            ("vendor_id_hex", simulator_vendor_id_hex().into()),
            ("product_id_hex", simulator_product_id_hex().into()),
            ("serial", SIMULATOR_SERIAL.into()),
            ("firmware", SIMULATOR_FIRMWARE.into()),
            ("state", connection_state_str(transport_state).into()),
            ("identity", identity_json(&transport_identity)),
            ("fault_queue_len", device.fault_queue_len().into()),
        ]),
    );
    json.insert("device_state", simulator_state_json(&device));
    json.insert(
        "fixture_hashes",
        arr(bundle.metadatas.iter().map(fixture_hash_json).collect()),
    );
    json.insert(
        "globals_hashes",
        obj([
            ("live_sha256", sha256_hex(&device.read_globals_raw()).into()),
            (
                "eeprom_sha256",
                sha256_hex(&device.eeprom_globals_raw()).into(),
            ),
            ("dirty", device.globals_dirty().into()),
        ]),
    );
    json.insert(
        "supported",
        arr(vec![
            "version read (A2/09/04) and exact MLPH-EV1.03 verification".into(),
            "read-only globals G0/G1/G2 and Bank04/Bank03 block reads".into(),
            "typed decode of r31 output/time alignment, PEQ r00..r30, r32 crossover frequencies, r33 routing lanes".into(),
            "dry-run write plans for conservative single-record updates r00..r30/r31/r32/r33 and explicit snapshot restore".into(),
            "explicit confirmation-bound apply with full-block readback verification".into(),
            "offline snapshots ZACDEV01/ZACBLK01, diff and typed conservative validation".into(),
            "simulator fault injection, dirty/EEPROM state model and deterministic JSONL log".into(),
            "zac009-simulator library capability (no CLI command surface yet): nominal RBJ PEQ response model, labeled nominal-unmeasured and not a measured hardware response".into(),
        ]),
    );
    json.insert(
        "unsupported",
        arr(vec![
            "USB HID transport in this phase (--transport usb exits 5 without OS/HID access)".into(),
            "limiter/unknown record controls r34..r36 (read-only; LIMITER_SUPPORTED=false)".into(),
            "r31 bytes 6..7 unknown flags, r32 type/slope/filter-code bytes, non-conservative r33 lanes".into(),
            "device global writes (Core SDK exposes no global write path)".into(),
            "automatic EEPROM flush or persistence verification, DSP audio effect verification, hardware probing".into(),
            "Hardware gates H1/H2 (unauthorized)".into(),
        ]),
    );
    json.insert(
        "protocol_log",
        obj([
            ("deterministic", true.into()),
            ("timestamps", false.into()),
            ("counts", log_counts_json(&device)),
        ]),
    );
    set_write_accounting(&mut json, a1_frames, a2_frames, Some(false));
    json.insert("hardware_access", false.into());
    json.insert("os_hid_access", false.into());
    json.insert("no_hardware_probe", true.into());
    json.insert(
        "no_hardware_probe_note",
        "diagnostics inspects only the in-memory simulator state and fixture metadata; no OS/HID/USB/UART/device-node probe or access occurred"
            .into(),
    );
    json.insert("limitations", standard_limitations());
    let result = Ok(CommandOutput::ok(json));
    attach_log_output(result, &device, parsed.global.log_output.as_deref())
}

fn simulator_vendor_id_hex() -> String {
    format!("0x{SIMULATOR_VENDOR_ID:04x}")
}

fn simulator_product_id_hex() -> String {
    format!("0x{SIMULATOR_PRODUCT_ID:04x}")
}

fn fixture_hash_json(metadata: &FixtureMetadata) -> Json {
    obj([
        ("kind", metadata.kind.relative_path().into()),
        ("size", metadata.size.into()),
        ("sha256", metadata.sha256.as_str().into()),
        ("evidence_class", metadata.evidence_class.into()),
        ("mode", metadata.mode.into()),
        ("firmware_version", metadata.firmware_version.into()),
        ("provenance", metadata.provenance.into()),
        ("limitations", metadata.limitations.into()),
    ])
}

/// Plain-text help printed for `--help`/`help`.
pub const HELP_TEXT: &str = "\
zac009 — ZAC Studio headless JSON CLI (offline simulator mode)

Usage:
  zac009 [--transport simulator|usb] [--fixture-dir <dir> |
          --fixture-bank03 <path> --fixture-bank04 <path>]
          [--pretty] [--json] [--log-output <path>] <command> [args]

Commands:
  devices
      List logical simulator device identity (no hardware enumeration).
  info
      Open a read-only version-only session; show identity, firmware,
      write policy, mode null and fixture/global provenance.
  read-channel <H1..H10>
      Read and decode one Bank04 output block (r31, PEQ, r32, r33, time).
  snapshot --output <path> [--blocks all|0,1,...] [--block <0..9>]
      Capture read-only ZACDEV01 device snapshot (default all 10 Bank04
      blocks + globals) or ZACBLK01 block snapshot, atomically.
  diff <before> <after>
      Offline byte/record/metadata diff of ZACDEV01/ZACBLK01 files.
      Exit 0 equal, 1 differences.
  validate-preset <file>
      Offline typed conservative validation of a snapshot.
      Exit 0 valid, 1 invalid.
  plan --block <0..9> --record <0..36>
       (--set-record <16 hex> | --restore-snapshot <ZACBLK01>)
      Dry-run write plan (zero A1 frames).
  apply --block <0..9> --record <0..36>
        (--set-record <16 hex> | --restore-snapshot <ZACBLK01>)
        --confirm <plan_id>
      Recompute plan in a fresh deterministic simulator session and apply
      only when --confirm matches; reports ACK vs readback vs DSP vs EEPROM.
  simulator [--scenario roundtrip|faults]
      In-process explicit mock workflow trace (default roundtrip).
  diagnostics
      Simulator identity/state, fixture hashes, policy and supported/
      unsupported summary; optional --log-output writes deterministic JSONL.
  help / --help
      Show this text.

Exit codes:
  0  success (including diff equal / validate-preset valid)
  1  negative result: diff differences or validate-preset invalid
  2  usage / argument error
  3  protocol / transport / session / I/O / snapshot decode error
  4  safety / policy / confirmation / stale / readback refusal
  5  unsupported transport or feature (--transport usb in this phase)

Write accounting (all success envelopes):
  writes_performed  true iff at least one A1 write-request frame was sent to
                    the transport (attempted write, including timeout or
                    corrupted-ACK attempts). It does NOT prove ACK, RAM
                    readback match, DSP audio effect, EEPROM persistence or
                    state mutation. Always equals (a1_frames > 0).
  a1_frames         A1 write-request frames sent; a2_frames: A2 read requests.
  state_mutated     true/false when the command observed whether simulated
                    state changed during the command (not necessarily final
                    state; see restore/verify evidence); null when unknown.
  Offline commands (devices, diff, validate-preset) report zero frames.

Option applicability:
  Fixture options (--fixture-dir/--fixture-bank03/--fixture-bank04) apply only
  to commands that load fixtures (info, read-channel, snapshot, plan, apply,
  simulator, diagnostics); devices, diff and validate-preset reject them
  (exit 2). --log-output applies only to devices, info, read-channel,
  snapshot, plan, apply and diagnostics; other commands reject it (exit 2).

Error envelopes carry simulated=true, transport=simulator (JSON strings) for
errors from in-memory simulator session/plan/apply/scenario operations; usage
errors, --transport usb (requested_transport=usb), offline-command errors,
pre-session fixture/snapshot load errors and apply missing --confirm refusals
carry simulated=false, transport=none.

All command output is one JSON document on stdout. --json is accepted as a
no-op; --pretty enables pretty-printed JSON. Simulator mode never opens real
hardware; hardware gates H1/H2 remain unauthorized.
";

#[cfg(test)]
mod tests {
    use super::*;

    fn field<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
        match value {
            Json::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    #[test]
    fn policy_error_accounting_uses_attempted_write_definition() {
        let (writes, mutated) = policy_error_accounting(0);
        assert!(!writes);
        assert_eq!(mutated, Json::Bool(false));

        // One attempted A1 frame (for example a pre-dispatch timeout or
        // corrupted ACK) is a write attempt but mutation is unknown.
        let (writes, mutated) = policy_error_accounting(1);
        assert!(writes);
        assert_eq!(mutated, Json::Null);
    }

    #[test]
    fn error_envelopes_distinguish_pre_transport_and_simulator_context() {
        let usage = CliError::usage("invalid_arguments", "bad option")
            .with_detail("writes_performed", false.into())
            .with_detail("a1_frames", 0_u8.into())
            .with_detail("state_mutated", false.into())
            .to_json();
        assert_eq!(field(&usage, "simulated"), Some(&Json::Bool(false)));
        assert_eq!(field(&usage, "transport"), Some(&Json::Str("none".into())));
        let usage_error = field(&usage, "error").expect("error object");
        assert_eq!(
            field(usage_error, "writes_performed"),
            Some(&Json::Bool(false))
        );
        assert_eq!(field(usage_error, "a1_frames"), Some(&Json::Uint(0)));
        assert_eq!(
            field(usage_error, "state_mutated"),
            Some(&Json::Bool(false))
        );

        let (writes, mutated) = policy_error_accounting(1);
        let simulator_error = CliError::policy("write_unknown_after_timeout", "timeout")
            .in_simulator()
            .with_detail("writes_performed", writes.into())
            .with_detail("a1_frames", 1_u8.into())
            .with_detail("state_mutated", mutated)
            .to_json();
        assert_eq!(
            field(&simulator_error, "simulated"),
            Some(&Json::Bool(true))
        );
        assert_eq!(
            field(&simulator_error, "transport"),
            Some(&Json::Str("simulator".into()))
        );
        let error = field(&simulator_error, "error").expect("error object");
        assert_eq!(field(error, "writes_performed"), Some(&Json::Bool(true)));
        assert_eq!(field(error, "a1_frames"), Some(&Json::Uint(1)));
        assert_eq!(field(error, "state_mutated"), Some(&Json::Null));
    }
}
