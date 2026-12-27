//! JSON renderers for identity, snapshots, write plans and decoded records.

use zac009_core::evidence::{FieldEvidence, IntRange, TestedScope, field_evidence};
use zac009_core::fields::crossover::{CrossoverState, decode_r32};
use zac009_core::fields::output::{OutputState, TimeState, decode_output};
use zac009_core::fields::peq::{PeqBand, PeqBlockDecoded, decode_block};
use zac009_core::fields::routing::{RoutingRow, decode_r33_block};
use zac009_core::{BlockSnapshot, ChannelId, DeviceSnapshot, WritePlan};
use zac009_protocol::{Ack, BankGroup};
use zac009_simulator::{LogDirection, SimulatorDevice, sha256_hex};
use zac009_transport::{ConnectionState, DeviceIdentity};

use crate::error::CliError;
use crate::fixtures::{FixtureBundle, globals_metadata_json};
use crate::io::{count_request_kind, hex_encode};
use crate::json::{Json, arr, obj};

/// JSON identity object for a transport/session device.
#[must_use]
pub fn identity_json(identity: &DeviceIdentity) -> Json {
    let vendor_hex = identity.vendor_id.map(|value| format!("0x{value:04x}"));
    let product_hex = identity.product_id.map(|value| format!("0x{value:04x}"));
    obj([
        ("vendor_id", identity.vendor_id.into()),
        ("product_id", identity.product_id.into()),
        ("vid", vendor_hex.clone().into()),
        ("pid", product_hex.clone().into()),
        ("vendor_id_hex", vendor_hex.into()),
        ("product_id_hex", product_hex.into()),
        ("serial", identity.serial.clone().into()),
        ("firmware", identity.firmware.clone().into()),
    ])
}

/// Stable label for connection state.
#[must_use]
pub const fn connection_state_str(state: ConnectionState) -> &'static str {
    match state {
        ConnectionState::Disconnected => "disconnected",
        ConnectionState::ReadOnly => "read-only",
        ConnectionState::Ready => "ready",
    }
}

/// Base success envelope shared by every command result.
///
/// Write/frame accounting is intentionally **not** seeded here: every command
/// must call [`set_write_accounting`] explicitly so offline commands cannot
/// accidentally report a stale zero or default.
#[must_use]
pub fn base_success(command: &str) -> Json {
    obj([
        ("ok", true.into()),
        ("command", command.into()),
        ("simulated", true.into()),
        ("transport", "simulator".into()),
        ("mode", Json::Null),
        ("mode_status", "unknown".into()),
    ])
}

/// Attach the standard top-level write/frame accounting fields.
///
/// Semantics (documented in the CLI README and help text):
/// - `writes_performed` is `true` iff at least one A1 write-request frame was
///   sent to the transport (an attempted write, including timeout or
///   corrupted-ACK attempts). It does **not** prove ACK, RAM readback match,
///   DSP audio effect, EEPROM persistence or device-state mutation.
/// - `a1_frames` is the number of A1 request frames sent, so
///   `writes_performed == (a1_frames > 0)` always holds.
/// - `a2_frames` is the number of A2 request frames sent.
/// - `state_mutated` is `true`/`false` only when the command observed whether
///   simulated state changed during the command (not necessarily its final
///   state; see restore/verify evidence), and `null` when unknown.
pub fn set_write_accounting(
    json: &mut Json,
    a1_frames: usize,
    a2_frames: usize,
    state_mutated: Option<bool>,
) {
    json.insert("writes_performed", (a1_frames > 0).into());
    json.insert("a1_frames", a1_frames.into());
    json.insert("a2_frames", a2_frames.into());
    json.insert(
        "state_mutated",
        state_mutated.map_or(Json::Null, Json::from),
    );
}

/// Standard evidence/safety limitations shared across simulator results.
#[must_use]
pub fn standard_limitations() -> Json {
    arr(vec![
        "Simulator transport only; no hardware/HID/USB/UART/device node was opened, enumerated or probed."
            .into(),
        "Device/preset mode is unknown (mode: null); no mode mapping is invented.".into(),
        "ACK, RAM readback, DSP audio effect and EEPROM persistence are distinct states; dsp_effect_verified and persisted_verified are always false."
            .into(),
        "Hardware gates H1/H2 remain unauthorized; no hardware validation is claimed.".into(),
    ])
}

/// Add fixture provenance and default globals metadata to a result object.
pub fn add_fixture_context(json: &mut Json, bundle: &FixtureBundle, device: &SimulatorDevice) {
    json.insert("fixtures", bundle.metadata_json());
    json.insert("fixture_source", bundle.source.into());
    if let Some(note) = &bundle.note {
        json.insert("fixture_note", note.as_str().into());
    }
    json.insert("globals", globals_metadata_json(&device.read_globals_raw()));
}

/// Render a snapshot file's metadata summary.
#[must_use]
pub fn snapshot_metadata_json(snapshot: &crate::io::SnapshotKind) -> Json {
    match snapshot {
        crate::io::SnapshotKind::Device(device) => device_snapshot_json(device),
        crate::io::SnapshotKind::Block(block) => block_snapshot_json(block),
    }
}

/// Render `DeviceSnapshot` metadata (never invents mode).
#[must_use]
pub fn device_snapshot_json(snapshot: &DeviceSnapshot) -> Json {
    let blocks = snapshot
        .blocks()
        .iter()
        .map(block_summary_json)
        .collect::<Vec<_>>();
    let globals = snapshot.globals().map_or(Json::Null, |raw| {
        obj([
            ("present", true.into()),
            ("size", raw.len().into()),
            ("raw_hex", hex_encode(raw).into()),
            ("sha256", sha256_hex(raw).into()),
        ])
    });
    obj([
        ("format", "ZACDEV01".into()),
        ("kind", "device-snapshot".into()),
        ("sha256", snapshot.sha256_hex().into()),
        ("address", snapshot.address().into()),
        ("firmware_version", snapshot.firmware_version().into()),
        ("device", identity_json(snapshot.device())),
        ("mode", snapshot.mode().into()),
        ("globals", globals),
        ("block_count", snapshot.blocks().len().into()),
        ("blocks", arr(blocks)),
    ])
}

/// Render `BlockSnapshot` metadata (never invents mode).
#[must_use]
pub fn block_snapshot_json(snapshot: &BlockSnapshot) -> Json {
    obj([
        ("format", "ZACBLK01".into()),
        ("kind", "block-snapshot".into()),
        ("sha256", snapshot.sha256_hex().into()),
        ("address", snapshot.address().into()),
        ("firmware_version", snapshot.firmware_version().into()),
        ("device", identity_json(snapshot.device())),
        ("group", snapshot.group().wire_byte().into()),
        ("group_name", group_name(snapshot.group()).into()),
        ("block", snapshot.block().into()),
        ("size", snapshot.bytes().len().into()),
        ("mode", snapshot.mode().into()),
    ])
}

fn group_name(group: BankGroup) -> &'static str {
    match group {
        BankGroup::Bank3 => "bank3",
        BankGroup::Bank4 => "bank4",
    }
}

fn block_summary_json(snapshot: &BlockSnapshot) -> Json {
    obj([
        ("group", snapshot.group().wire_byte().into()),
        ("group_name", group_name(snapshot.group()).into()),
        ("block", snapshot.block().into()),
        ("size", snapshot.bytes().len().into()),
        ("sha256", snapshot.sha256_hex().into()),
        ("mode", snapshot.mode().into()),
    ])
}

/// Render one dry-run write plan.
#[must_use]
pub fn plan_json(plan: &WritePlan) -> Json {
    let identity = plan.identity();
    let byte_diff = arr(plan
        .byte_diff()
        .iter()
        .map(|diff| {
            obj([
                ("record_offset", diff.record_offset.into()),
                ("block_offset", diff.block_offset.into()),
                ("predecessor", diff.predecessor.into()),
                ("proposed", diff.proposed.into()),
                ("predecessor_hex", hex_encode(&[diff.predecessor]).into()),
                ("proposed_hex", hex_encode(&[diff.proposed]).into()),
            ])
        })
        .collect());
    obj([
        ("id", plan.id().to_hex().into()),
        ("kind", plan.kind().as_str().into()),
        ("block", plan.block().into()),
        ("record", plan.record().into()),
        (
            "predecessor_record_hex",
            hex_encode(plan.predecessor_record()).into(),
        ),
        (
            "proposed_record_hex",
            hex_encode(plan.proposed_record()).into(),
        ),
        (
            "predecessor_block_sha256",
            hex_encode(&plan.predecessor_block_sha256()).into(),
        ),
        (
            "expected_readback_sha256",
            hex_encode(&plan.expected_block_sha256()).into(),
        ),
        (
            "expected_readback_bytes",
            plan.expected_block().len().into(),
        ),
        ("byte_diff", byte_diff),
        (
            "assessment",
            obj([
                ("evidence_class", plan.evidence_class().as_str().into()),
                ("evidence_scope", plan.evidence_scope().into()),
                ("risk", plan.risk().as_str().into()),
            ]),
        ),
        (
            "session",
            obj([
                ("session_id", identity.session_id.raw().into()),
                ("address", plan.address().into()),
                ("device", identity_json(&identity.device)),
                (
                    "firmware_version",
                    identity.firmware_version.as_str().into(),
                ),
            ]),
        ),
        ("explicit_confirmation_required", true.into()),
    ])
}

/// Render a validated ACK.
#[must_use]
pub fn ack_json(ack: &Ack) -> Json {
    obj([
        ("kind", ack.kind.into()),
        ("address", ack.address.into()),
        ("slot", ack.slot.into()),
        ("group", ack.group.into()),
        ("index", ack.index.into()),
        ("selector", ack.selector.into()),
        ("echo_hex", hex_encode(&ack.echo).into()),
        ("payload_length", ack.payload_length.into()),
        ("dsp_effect_verified", false.into()),
        ("persisted_verified", false.into()),
    ])
}

/// Render simulator dirty/EEPROM state for diagnostics and apply results.
#[must_use]
pub fn simulator_state_json(device: &SimulatorDevice) -> Json {
    let dirty_mask = device.dirty_mask();
    let dirty_blocks: Vec<Json> = (0_u8..10)
        .filter(|block| dirty_mask & (1_u16 << block) != 0)
        .map(Json::from)
        .collect();
    let live_bank4 = device.read_bank4();
    let eeprom_bank4 = device.eeprom_bank4();
    let live_globals = device.read_globals_raw();
    let eeprom_globals = device.eeprom_globals_raw();
    obj([
        ("live_bank4_sha256", sha256_hex(&live_bank4).into()),
        ("eeprom_bank4_sha256", sha256_hex(&eeprom_bank4).into()),
        ("live_globals_sha256", sha256_hex(&live_globals).into()),
        ("eeprom_globals_sha256", sha256_hex(&eeprom_globals).into()),
        ("dirty_mask", dirty_mask.into()),
        ("dirty_blocks", arr(dirty_blocks)),
        ("globals_dirty", device.globals_dirty().into()),
        ("pending_flush", device.pending_flush().into()),
        ("persisted_verified", false.into()),
        (
            "note",
            "simulated writes mutate live RAM only; committed EEPROM changes only on an explicit simulated flush (never automatic)"
                .into(),
        ),
    ])
}

fn error_class(error: impl std::fmt::Display) -> CliError {
    CliError::protocol("decode_error", error.to_string())
}

/// Render decoded channel records (r31 output/time, PEQ, r32 crossover, r33
/// routing and raw unknown records r34..r36 with evidence metadata).
///
/// # Errors
///
/// Returns an exit-3 decode error if core field decoders reject the block.
pub fn decoded_channel_json(channel: ChannelId, bytes: &[u8]) -> Result<Json, CliError> {
    let block_index = channel.block_index();
    let output = decode_output(bytes).map_err(error_class)?;
    let peq = decode_block(bytes, Some(block_index)).map_err(error_class)?;
    let crossover = decode_r32(bytes).map_err(error_class)?;
    let routing = decode_r33_block(bytes, Some(block_index)).map_err(error_class)?;

    let peq_bands = arr(peq.bands.iter().map(peq_band_json).collect());
    let raw_peq = arr(peq
        .bands
        .iter()
        .map(|band| Json::from(hex_encode(&band.record)))
        .collect());
    let raw_records = |record: u8| -> String {
        let start = usize::from(record) * 8;
        hex_encode(&bytes[start..start + 8])
    };
    let unknown_records = arr(vec![34_u8, 35, 36]
        .into_iter()
        .map(|record| {
            let field = match record {
                34 => "r34",
                35 => "r35",
                _ => "r36",
            };
            let evidence = field_evidence(field);
            obj([
                ("record", record.into()),
                ("offset", (usize::from(record) * 8).into()),
                ("raw_hex", raw_records(record).into()),
                ("evidence_class", "UNKNOWN".into()),
                ("read_only", true.into()),
                (
                    "note",
                    evidence.map_or(
                        "opaque/unsupported record; not writable through Core".into(),
                        |ev| ev.basis.into(),
                    ),
                ),
            ])
        })
        .collect());

    let mut evidence_entries: Vec<(String, Json)> = Vec::new();
    for field in [
        "eq.freq",
        "eq.freq.encoding",
        "eq.gain",
        "eq.gain.encoding",
        "eq.bandwidth",
        "eq.bandwidth.encoding",
        "eq.unknown_pad",
        "output.enable",
        "output.polarity",
        "output.gain",
        "output.time_alignment",
        "output.time_alignment.encoding",
        "output.time_alignment.max_delay",
        "output.time_alignment.persistence",
        "output.eq_on",
        "output.eq_preset",
        "crossover.hpf_freq",
        "crossover.lpf_freq",
        "crossover.hpf_type_code",
        "crossover.hpf_filter_code",
        "crossover.lpf_type_code",
        "crossover.lpf_filter_code",
        "routing.lanes",
        "routing.lane_semantics",
        "r34",
        "r35",
        "r36",
    ] {
        if let Some(evidence) = field_evidence(field) {
            evidence_entries.push((field.to_owned(), field_evidence_json(evidence)));
        }
    }

    let unsupported_notes = arr(vec![
        "r31 bytes 6..7 are UNKNOWN; not EQ bypass/preset controls and preserved by RMW.".into(),
        "r34..r36 (including limiter-associated candidates) are opaque/unsupported and read-only; LIMITER_SUPPORTED=false."
            .into(),
        "r32 type/slope/filter-code bytes are UNKNOWN or INFERRED and not exposed as writable controls."
            .into(),
        "r33 even/odd lane side mapping is an unverified hypothesis; only 0x00/0x64 are conservative verified values."
            .into(),
        "PEQ numeric encodings are INFERRED; runtime PEQ scope is H3 block 2 r17 only; all 310 bands/channels are not independently verified."
            .into(),
    ]);

    Ok(obj([
        ("output_r31", output_json(&output)),
        ("time_alignment", time_alignment_json(&output.time)),
        ("peq_r00_r30", peq_bands),
        ("crossover_r32", crossover_json(&crossover)),
        ("routing_r33", routing_json(&routing, block_index)),
        ("unknown_r34_r36", unknown_records),
        (
            "raw_records",
            obj([
                ("peq_r00_r30", raw_peq),
                ("output_r31", raw_records(31).into()),
                ("crossover_r32", raw_records(32).into()),
                ("routing_r33", raw_records(33).into()),
                ("unknown_r34", raw_records(34).into()),
                ("unknown_r35", raw_records(35).into()),
                ("unknown_r36", raw_records(36).into()),
            ]),
        ),
        ("peq_tail_hex", hex_encode(&peq.tail).into()),
        ("evidence", Json::Object(evidence_entries)),
        ("unsupported_notes", unsupported_notes),
        (
            "record_offsets",
            obj([
                ("peq_start", 0_u32.into()),
                ("output_r31", 248_u32.into()),
                ("crossover_r32", 256_u32.into()),
                ("routing_r33", 264_u32.into()),
                ("unknown_r34", 272_u32.into()),
                ("unknown_r35", 280_u32.into()),
                ("unknown_r36", 288_u32.into()),
            ]),
        ),
    ]))
}

fn range_json(range: Option<IntRange>) -> Json {
    range.map_or(Json::Null, |range| {
        obj([("min", range.min.into()), ("max", range.max.into())])
    })
}

fn scope_json(scope: TestedScope) -> Json {
    obj([
        ("channel", scope.channel.into()),
        ("block", scope.block.into()),
        ("record", scope.record.into()),
        (
            "tested_values",
            arr(scope
                .tested_values
                .iter()
                .map(|value| Json::from(*value))
                .collect()),
        ),
        ("tested_range", range_json(scope.tested_range)),
        ("note", scope.note.into()),
    ])
}

/// Render one `FieldEvidence` entry with class/encoding/scope metadata.
#[must_use]
pub fn field_evidence_json(evidence: &FieldEvidence) -> Json {
    obj([
        ("field", evidence.field.into()),
        ("class", evidence.class.as_str().into()),
        ("basis", evidence.basis.into()),
        (
            "encoding",
            evidence
                .encoding
                .map(zac009_core::evidence::EvidenceClass::as_str)
                .into(),
        ),
        ("encoding_status", evidence.encoding_status.into()),
        ("scope", evidence.scope.map_or(Json::Null, scope_json)),
        ("transport_range", range_json(evidence.transport_range)),
        ("candidate_range", range_json(evidence.candidate_range)),
        ("software_range", range_json(evidence.software_range)),
        ("all_bands_verified", evidence.all_bands_verified.into()),
        ("persistence_verified", evidence.persistence_verified.into()),
    ])
}

fn output_json(output: &OutputState) -> Json {
    obj([
        ("record", 31_u8.into()),
        ("offset", 248_u32.into()),
        ("raw_hex", hex_encode(&output.record).into()),
        (
            "enable",
            obj([
                ("raw", output.enable.raw.into()),
                ("raw_hex", format!("0x{:02x}", output.enable.raw).into()),
                ("enabled", output.enable.enabled.into()),
                ("legacy_display", output.enable.legacy_display.into()),
                (
                    "within_verified_values",
                    output.enable.within_verified_values.into(),
                ),
                ("evidence_class", output.enable.evidence.class.as_str().into()),
            ]),
        ),
        (
            "polarity",
            obj([
                ("raw", output.polarity.raw.into()),
                ("raw_hex", format!("0x{:02x}", output.polarity.raw).into()),
                ("inverted", output.polarity.inverted.into()),
                ("label", output.polarity.label.into()),
                ("legacy_sdk_label", output.polarity.legacy_sdk_label.into()),
                (
                    "within_verified_values",
                    output.polarity.within_verified_values.into(),
                ),
                ("evidence_class", output.polarity.evidence.class.as_str().into()),
            ]),
        ),
        (
            "gain",
            obj([
                ("raw", output.gain.raw.into()),
                ("gain_db", output.gain.gain_db.into()),
                ("panel_level", output.gain.panel_level.into()),
                ("in_verified_window", output.gain.in_verified_window.into()),
                ("evidence_class", output.gain.evidence.class.as_str().into()),
                (
                    "policy_window",
                    obj([("min", 480_u16.into()), ("max", 600_u16.into())]),
                ),
            ]),
        ),
        ("time", time_alignment_json(&output.time)),
        (
            "unknown_bytes",
            obj([
                ("eq_on_raw", output.eq_on_raw.into()),
                ("eq_on_hex", format!("0x{:02x}", output.eq_on_raw).into()),
                ("eq_preset_raw", output.eq_preset_raw.into()),
                ("eq_preset_hex", format!("0x{:02x}", output.eq_preset_raw).into()),
                (
                    "hex",
                    hex_encode(&output.unknown_bytes()).into(),
                ),
                (
                    "eq_on_evidence_class",
                    output.eq_on_evidence.class.as_str().into(),
                ),
                (
                    "eq_preset_evidence_class",
                    output.eq_preset_evidence.class.as_str().into(),
                ),
                (
                    "note",
                    "UNKNOWN for ZAC-009; preserved byte-for-byte by RMW and never exposed as EQ controls"
                        .into(),
                ),
            ]),
        ),
    ])
}

fn time_alignment_json(time: &TimeState) -> Json {
    obj([
        ("record", 31_u8.into()),
        ("field", "r31[4..6]".into()),
        ("raw", time.raw.into()),
        ("runtime_verified_value", time.runtime_verified_value.into()),
        ("inferred_delay_seconds", time.inferred_delay_seconds.into()),
        ("inferred_delay_ms", time.inferred_delay_ms.into()),
        ("inferred_delay_us", time.inferred_delay_us.into()),
        ("dcp680_hypothesis_ms", time.dcp680_hypothesis_ms.into()),
        ("dcp680_display", time.dcp680.display.clone().into()),
        ("dcp680_hypothesis", time.dcp680.hypothesis.into()),
        (
            "dcp680_legacy_confidence",
            time.dcp680.legacy_confidence.as_str().into(),
        ),
        (
            "dcp680_evidence_class",
            time.dcp680.evidence.class.as_str().into(),
        ),
        (
            "functional_evidence_class",
            time.functional_evidence.class.as_str().into(),
        ),
        (
            "encoding_evidence_class",
            time.encoding_evidence.class.as_str().into(),
        ),
        (
            "max_delay_evidence_class",
            time.max_delay_evidence.class.as_str().into(),
        ),
        (
            "persistence_evidence_class",
            time.persistence_evidence.class.as_str().into(),
        ),
        (
            "tested_safe_raw_values",
            arr(vec![0_u8.into(), 5_u8.into(), 10_u8.into(), 20_u8.into()]),
        ),
    ])
}

fn peq_band_json(band: &PeqBand) -> Json {
    obj([
        ("record", band.index.into()),
        (
            "offset",
            band.index.map(|index| usize::from(index) * 8).into(),
        ),
        ("raw_hex", hex_encode(&band.record).into()),
        (
            "freq",
            obj([
                ("raw", band.freq.raw.into()),
                ("hz", band.freq.hz.into()),
                (
                    "runtime_verified_value",
                    band.freq.runtime_verified_value.into(),
                ),
                (
                    "in_static_candidate_range",
                    band.freq.in_static_candidate_range.into(),
                ),
                ("evidence_class", band.freq.evidence.class.as_str().into()),
                (
                    "encoding_evidence_class",
                    band.freq.encoding_evidence.class.as_str().into(),
                ),
            ]),
        ),
        (
            "gain",
            obj([
                ("raw", band.gain.raw.into()),
                ("db", band.gain.db.into()),
                (
                    "runtime_verified_value",
                    band.gain.runtime_verified_value.into(),
                ),
                ("in_software_range", band.gain.in_software_range.into()),
                ("evidence_class", band.gain.evidence.class.as_str().into()),
                (
                    "encoding_evidence_class",
                    band.gain.encoding_evidence.class.as_str().into(),
                ),
            ]),
        ),
        (
            "bandwidth",
            obj([
                ("raw", band.bandwidth.raw.into()),
                ("octaves", band.bandwidth.octaves.into()),
                ("encoding_status", band.bandwidth.encoding_status.into()),
                (
                    "runtime_verified_value",
                    band.bandwidth.runtime_verified_value.into(),
                ),
                ("in_software_range", band.bandwidth.in_software_range.into()),
                (
                    "evidence_class",
                    band.bandwidth.evidence.class.as_str().into(),
                ),
                (
                    "encoding_evidence_class",
                    band.bandwidth.encoding_evidence.class.as_str().into(),
                ),
            ]),
        ),
        (
            "pad",
            obj([
                ("hex", hex_encode(&band.pad).into()),
                (
                    "bytes",
                    arr(band.pad.iter().map(|byte| Json::from(*byte)).collect()),
                ),
                ("evidence_class", band.pad_evidence.class.as_str().into()),
                ("note", "unknown pad bytes preserved by RMW".into()),
            ]),
        ),
        (
            "runtime_verified_scope",
            band.runtime_verified_scope(2).into(),
        ),
    ])
}

fn crossover_json(crossover: &CrossoverState) -> Json {
    let code_json = |code: &zac009_core::fields::crossover::CrossoverCodeState| {
        obj([
            ("raw", code.raw.into()),
            ("raw_hex", format!("0x{:02x}", code.raw).into()),
            ("dcp680_candidate_label", code.dcp680_candidate_label.into()),
            ("evidence_class", code.evidence.class.as_str().into()),
            ("note", code.note.into()),
        ])
    };
    let freq_json = |freq: &zac009_core::fields::crossover::CrossoverFreqState| {
        obj([
            ("raw", freq.raw.into()),
            ("hz", freq.hz.into()),
            ("runtime_verified_value", freq.runtime_verified_value.into()),
            ("evidence_class", freq.evidence.class.as_str().into()),
        ])
    };
    obj([
        ("record", 32_u8.into()),
        ("offset", 256_u32.into()),
        ("raw_hex", hex_encode(&crossover.record).into()),
        ("hpf_freq", freq_json(&crossover.hpf_freq)),
        ("hpf_type", code_json(&crossover.hpf_type)),
        ("hpf_slope", code_json(&crossover.hpf_slope)),
        ("lpf_freq", freq_json(&crossover.lpf_freq)),
        ("lpf_type", code_json(&crossover.lpf_type)),
        ("lpf_slope", code_json(&crossover.lpf_slope)),
        ("toggles_supported", crossover.toggles_supported.into()),
        (
            "note",
            "candidate frequency range 1..=20000 Hz; type/slope/filter-code bytes preserved; toggles unsupported"
                .into(),
        ),
    ])
}

fn routing_json(routing: &RoutingRow, block_index: u8) -> Json {
    let lanes = routing
        .lanes
        .iter()
        .map(|lane| {
            obj([
                ("lane", lane.index.into()),
                ("raw", lane.raw.into()),
                ("raw_hex", format!("0x{:02x}", lane.raw).into()),
                (
                    "physical_percent_candidate",
                    lane.physical_percent_candidate.into(),
                ),
                ("in_candidate_range", lane.in_candidate_range.into()),
                (
                    "in_conservative_verified_values",
                    lane.in_conservative_verified_values.into(),
                ),
                ("side_hypothesis", lane.side_hypothesis.as_str().into()),
                ("evidence_class", lane.evidence.class.as_str().into()),
                (
                    "semantics_evidence_class",
                    lane.semantics_evidence.class.as_str().into(),
                ),
            ])
        })
        .collect();
    let outside = arr(routing
        .outside_verified_values
        .iter()
        .map(|(lane, raw)| {
            obj([
                ("lane", (*lane).into()),
                ("raw", (*raw).into()),
                ("raw_hex", format!("0x{raw:02x}").into()),
            ])
        })
        .collect());
    obj([
        ("record", 33_u8.into()),
        ("offset", 264_u32.into()),
        ("raw_hex", hex_encode(&routing.record).into()),
        ("output", routing.output.into()),
        (
            "active_lanes",
            arr(routing.active_lanes.iter().map(|lane| Json::from(*lane)).collect()),
        ),
        (
            "off_lanes",
            arr(routing.off_lanes.iter().map(|lane| Json::from(*lane)).collect()),
        ),
        ("outside_verified_values", outside),
        ("lanes", arr(lanes)),
        (
            "runtime_verified_scope",
            (block_index == 7).into(),
        ),
        (
            "hypothesis",
            "lane bytes 0x00/0x64 observed; 0x64=100% weight candidate; even=Left/odd=Right is an unverified hypothesis"
                .into(),
        ),
    ])
}

/// Count log entries for diagnostics convenience.
#[must_use]
pub fn log_counts_json(device: &SimulatorDevice) -> Json {
    obj([
        ("a1_frames", count_request_kind(device, 0xA1).into()),
        ("a2_frames", count_request_kind(device, 0xA2).into()),
        ("log_entries", device.log_len().into()),
        (
            "wire_tx",
            device
                .log()
                .iter()
                .filter(|entry| entry.direction == LogDirection::WireTx)
                .count()
                .into(),
        ),
    ])
}

/// Render a decoded `PeqBlockDecoded` summary (used in tests / diagnostics).
#[must_use]
pub fn peq_block_summary_json(decoded: &PeqBlockDecoded) -> Json {
    obj([
        ("block_index", decoded.block_index.into()),
        ("band_count", decoded.bands.len().into()),
        ("tail_hex", hex_encode(&decoded.tail).into()),
    ])
}
