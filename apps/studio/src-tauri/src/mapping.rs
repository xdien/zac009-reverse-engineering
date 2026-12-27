//! Conversion from `zac009-core`/`zac009-simulator` values into typed DTOs.
//!
//! Pure mapping only: no session mutation, no writes and no host paths.

use serde_json::json;
use zac009_core::Session;
use zac009_core::evidence::{
    AuxiliaryEvidenceMarker, EVIDENCE_LEVELS, FieldEvidence, field_evidence,
};
use zac009_core::fields::crossover::{
    CROSSOVER_TOGGLES_SUPPORTED, CrossoverCodeState, CrossoverFreqState,
    HYPOTHESIS as R32_HYPOTHESIS, R32_OFFSET, R32_RECORD, decode_r32,
};
use zac009_core::fields::output::{
    R31_GAIN_RAW_MAX, R31_GAIN_RAW_MIN, R31_OFFSET, R31_RECORD, decode_output,
};
use zac009_core::fields::peq::{
    PEQ_RUNTIME_VERIFIED_SCOPE, PEQ_VERIFIED_BLOCK, PEQ_VERIFIED_CHANNEL, PEQ_VERIFIED_RECORD,
    PeqBand, decode_block,
};
use zac009_core::fields::routing::{
    HYPOTHESIS as R33_HYPOTHESIS, R33_OFFSET, R33_RECORD, decode_r33_block,
};
use zac009_core::fields::time_alignment::TIME_ALIGNMENT_VERIFIED_RAW_VALUES;
use zac009_core::fields::{BLOCK_SIZE, RECORD_SIZE, RECORDS_PER_BLOCK};
use zac009_core::{
    ChannelId, EXPECTED_USB_PRODUCT_ID, EXPECTED_USB_VENDOR_ID, WritePolicy, WriteRecoveryState,
};
use zac009_protocol::{BankGroup, HID_REPORT_SIZE};
use zac009_simulator::{
    DEFAULT_GLOBALS, FixtureMetadata, SIMULATOR_FIRMWARE, SimulatorTransport, sha256_hex,
};

use crate::dto::{
    ChannelReadResponse, ConnectionResponse, CrossoverCodeDto, CrossoverDto, CrossoverFreqDto,
    DeviceInfo, EvidenceEntryDto, EvidenceSummary, FixtureInfo, GlobalsInfo, OutputEnableDto,
    OutputGainDto, OutputPolarityDto, OutputRecordDto, OutputTimeDto, OutputUnknownBytesDto,
    PeqBandDto, PeqBandwidthDto, PeqDto, PeqFreqDto, PeqGainDto, PeqPadDto, PeqVerifiedScopeDto,
    ProtocolInfo, RawRecordDto, RoutingDto, RoutingLaneDto, RoutingOutsideDto, STUDIO_APP_VERSION,
    STUDIO_CONTRACT_VERSION, SessionInfo, UnknownRecordDto, VerificationFlags,
};
use crate::error::StudioError;
use crate::messages::{channel_unsupported, connection_warnings, standard_limitations};

const R34_RECORD: u8 = 34;
const R35_RECORD: u8 = 35;
const R36_RECORD: u8 = 36;
const ROUTING_VERIFIED_BLOCK: u8 = 7;

/// Lowercase hex encoding without external dependencies.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        let high = usize::from(byte >> 4);
        let low = usize::from(byte & 0x0f);
        out.push(char::from(DIGITS[high]));
        out.push(char::from(DIGITS[low]));
    }
    out
}

fn evidence_class(evidence: &FieldEvidence) -> String {
    evidence.class.as_str().to_owned()
}

fn optional_evidence_class(evidence: &FieldEvidence) -> Option<String> {
    evidence.encoding.map(|class| class.as_str().to_owned())
}

/// Convert validated fixture metadata to a path-free fixture DTO.
#[must_use]
pub fn fixture_info(metadata: &FixtureMetadata) -> FixtureInfo {
    FixtureInfo {
        name: metadata.kind.relative_path().to_owned(),
        sha256: metadata.sha256.clone(),
        expected_sha256: metadata.expected_sha256.to_owned(),
        size: metadata.size,
        evidence_class: metadata.evidence_class.to_owned(),
        mode: metadata.mode,
        firmware_version: metadata.firmware_version.to_owned(),
        provenance: metadata.provenance.to_owned(),
        limitations: metadata.limitations.to_owned(),
    }
}

/// Simulator default globals metadata, explicitly not a device capture.
#[must_use]
pub fn globals_info() -> GlobalsInfo {
    let raw = DEFAULT_GLOBALS;
    GlobalsInfo {
        source: "simulator-default".to_owned(),
        not_device_capture: true,
        raw_hex: hex(&raw),
        size: raw.len(),
        sha256: sha256_hex(&raw),
        note: "Simulator default globals (G0/G1/G2) matching Python mock_dsp defaults; not a captured device global read.".to_owned(),
    }
}

/// Evidence vocabulary summary for diagnostics.
#[must_use]
pub fn evidence_summary() -> EvidenceSummary {
    EvidenceSummary {
        source: "zac009-core evidence vocabulary (ADR-0003)".to_owned(),
        classes: EVIDENCE_LEVELS
            .iter()
            .map(|class| class.as_str().to_owned())
            .collect(),
        auxiliary_markers: vec![AuxiliaryEvidenceMarker::Synthetic.as_str().to_owned()],
        note: "SYNTHETIC is an auxiliary fixture-source marker, not a hardware evidence class; persisted_verified and dsp_effect_verified are never promoted to true."
            .to_owned(),
    }
}

/// Device identity and read-only state for the open simulator session.
#[must_use]
pub fn device_info(session: &Session<SimulatorTransport>) -> DeviceInfo {
    let identity = session.device_identity();
    let vendor_id = identity.vendor_id;
    let product_id = identity.product_id;
    let identity_label = match (vendor_id, product_id) {
        (Some(vendor), Some(product)) => format!("{vendor:04x}:{product:04x}"),
        _ => "unknown".to_owned(),
    };
    let firmware = session.firmware_version().map_or_else(
        || identity.firmware.clone().unwrap_or_default(),
        str::to_owned,
    );
    let serial = identity.serial.clone().unwrap_or_default();
    let state = if session.is_closed() {
        "closed"
    } else if session.is_faulted() {
        "faulted"
    } else if session.is_verified() {
        "ready"
    } else {
        "unverified"
    };
    let read_only = !session.write_policy().allows_writes();
    DeviceInfo {
        identity: identity_label,
        vendor_id,
        product_id,
        firmware,
        serial,
        state: state.to_owned(),
        mode: None,
        mode_status: "unknown".to_owned(),
        read_only,
        write_policy: write_policy_label(session.write_policy()),
    }
}

/// Protocol/version metadata for the session.
#[must_use]
pub fn protocol_info(session: &Session<SimulatorTransport>) -> ProtocolInfo {
    let identity = session.device_identity();
    let identity_matches_expected = identity.vendor_id == Some(EXPECTED_USB_VENDOR_ID)
        && identity.product_id == Some(EXPECTED_USB_PRODUCT_ID);
    let firmware_matches_expected = session.firmware_version() == Some(SIMULATOR_FIRMWARE);
    ProtocolInfo {
        name: "ZAC-009 USB HID control protocol (simulator transport)".to_owned(),
        report_size: HID_REPORT_SIZE,
        framing: "64-byte reports; host/device frames use 77 77 77 EE sync.".to_owned(),
        expected_firmware: SIMULATOR_FIRMWARE.to_owned(),
        expected_identity: format!("{EXPECTED_USB_VENDOR_ID:04x}:{EXPECTED_USB_PRODUCT_ID:04x}"),
        firmware_matches_expected,
        identity_matches_expected,
        session_version_verified: session.is_verified(),
    }
}

/// Session health summary for diagnostics.
#[must_use]
pub fn session_info(session: &Session<SimulatorTransport>, read_calls: u64) -> SessionInfo {
    SessionInfo {
        write_policy: write_policy_label(session.write_policy()),
        verified: session.is_verified(),
        faulted: session.is_faulted(),
        closed: session.is_closed(),
        device_identity_matches: session.is_device_identity_verified(),
        write_recovery_state: recovery_state_label(session.write_recovery_state()),
        dsp_effect_verified: session.dsp_effect_verified(),
        persisted_verified: session.persisted_verified(),
        read_calls,
    }
}

fn write_policy_label(policy: WritePolicy) -> String {
    if policy.allows_writes() {
        "writes-allowed".to_owned()
    } else {
        "read-only".to_owned()
    }
}

fn recovery_state_label(state: WriteRecoveryState) -> String {
    match state {
        WriteRecoveryState::Clear => "clear".to_owned(),
        WriteRecoveryState::WriteUnknownAfterTimeout { block, record } => {
            format!("write-unknown-after-timeout(block={block},record={record})")
        }
    }
}

/// Build the connection response from an open read-only simulator session.
#[must_use]
pub fn build_connection(
    session: &Session<SimulatorTransport>,
    fixtures: &[FixtureInfo],
    fixture_source: &str,
) -> ConnectionResponse {
    ConnectionResponse {
        ok: true,
        simulated: true,
        transport: "simulator".to_owned(),
        read_only: !session.write_policy().allows_writes(),
        app_version: STUDIO_APP_VERSION.to_owned(),
        contract_version: STUDIO_CONTRACT_VERSION,
        fixture_source: fixture_source.to_owned(),
        device: device_info(session),
        fixtures: fixtures.to_vec(),
        globals: globals_info(),
        protocol: protocol_info(session),
        verification: VerificationFlags::none(),
        warnings: connection_warnings(),
        limitations: standard_limitations(),
    }
}

fn record_hex(bytes: &[u8], record: usize) -> String {
    let start = record.saturating_mul(RECORD_SIZE);
    bytes
        .get(start..start.saturating_add(RECORD_SIZE))
        .map_or_else(String::new, hex)
}

fn record_kind(record: usize) -> &'static str {
    match record {
        0..=30 => "peq",
        31 => "output",
        32 => "crossover",
        33 => "routing",
        _ => "unknown",
    }
}

/// Decode a 296-byte Bank04 block into the typed read-only channel DTO.
///
/// # Errors
///
/// Returns a structured `decode_failed` error if the block length or any core
/// field decoder rejects the bytes. Never panics on malformed data.
pub fn build_channel_response(
    channel: ChannelId,
    bytes: &[u8],
) -> Result<ChannelReadResponse, StudioError> {
    if bytes.len() != BLOCK_SIZE {
        return Err(StudioError::new(
            "decode_failed",
            format!(
                "Channel {} block must be exactly {BLOCK_SIZE} bytes, got {} bytes.",
                channel.label(),
                bytes.len()
            ),
        )
        .with_details(json!({
            "channel": channel.label(),
            "reason": "unexpected_block_length",
            "expectedSize": BLOCK_SIZE,
            "actualSize": bytes.len(),
        })));
    }
    let block_index = channel.block_index();
    let output = decode_output(bytes)
        .map_err(|error| StudioError::decode_failed(channel.label(), &error))?;
    let peq = decode_block(bytes, Some(block_index))
        .map_err(|error| StudioError::decode_failed(channel.label(), &error))?;
    let crossover =
        decode_r32(bytes).map_err(|error| StudioError::decode_failed(channel.label(), &error))?;
    let routing = decode_r33_block(bytes, Some(block_index))
        .map_err(|error| StudioError::decode_failed(channel.label(), &error))?;

    let mut records = Vec::with_capacity(RECORDS_PER_BLOCK);
    for record in 0..RECORDS_PER_BLOCK {
        let Ok(record_u8) = u8::try_from(record) else {
            continue;
        };
        records.push(RawRecordDto {
            record: record_u8,
            offset: record.saturating_mul(RECORD_SIZE),
            raw_hex: record_hex(bytes, record),
            kind: record_kind(record).to_owned(),
        });
    }

    let mut unknown_records = Vec::with_capacity(3);
    for record in [R34_RECORD, R35_RECORD, R36_RECORD] {
        let field = match record {
            R34_RECORD => "r34",
            R35_RECORD => "r35",
            _ => "r36",
        };
        let note = field_evidence(field).map_or_else(
            || "opaque/unsupported record; not writable through Core.".to_owned(),
            |evidence| evidence.basis.to_owned(),
        );
        unknown_records.push(UnknownRecordDto {
            record,
            offset: usize::from(record).saturating_mul(RECORD_SIZE),
            raw_hex: record_hex(bytes, usize::from(record)),
            evidence_class: "UNKNOWN".to_owned(),
            read_only: true,
            note,
        });
    }

    let evidence = evidence_entries();

    Ok(ChannelReadResponse {
        ok: true,
        simulated: true,
        transport: "simulator".to_owned(),
        read_only: true,
        channel: channel.label().to_owned(),
        channel_number: channel.number(),
        block_index,
        group: BankGroup::Bank4.wire_byte(),
        block_size: bytes.len(),
        block_sha256: sha256_hex(bytes),
        raw_hex: hex(bytes),
        records,
        output: output_record_dto(&output),
        peq: peq_dto(&peq, block_index),
        crossover: crossover_dto(&crossover),
        routing: routing_dto(&routing, block_index),
        unknown_records,
        evidence,
        unsupported: channel_unsupported(),
        limitations: standard_limitations(),
        verification: VerificationFlags::none(),
    })
}

fn output_record_dto(output: &zac009_core::fields::output::OutputState) -> OutputRecordDto {
    OutputRecordDto {
        record: R31_RECORD,
        offset: R31_OFFSET,
        raw_hex: hex(&output.record),
        enable: OutputEnableDto {
            raw: output.enable.raw,
            raw_hex: format!("0x{:02x}", output.enable.raw),
            enabled: output.enable.enabled,
            legacy_display: output.enable.legacy_display.to_owned(),
            within_verified_values: output.enable.within_verified_values,
            evidence_class: evidence_class(output.enable.evidence),
        },
        polarity: OutputPolarityDto {
            raw: output.polarity.raw,
            raw_hex: format!("0x{:02x}", output.polarity.raw),
            inverted: output.polarity.inverted,
            label: output.polarity.label.to_owned(),
            legacy_sdk_label: output.polarity.legacy_sdk_label.map(str::to_owned),
            within_verified_values: output.polarity.within_verified_values,
            evidence_class: evidence_class(output.polarity.evidence),
        },
        gain: OutputGainDto {
            raw: output.gain.raw,
            gain_db: output.gain.gain_db,
            panel_level: output.gain.panel_level,
            in_verified_window: output.gain.in_verified_window,
            evidence_class: evidence_class(output.gain.evidence),
            verified_window_min: R31_GAIN_RAW_MIN,
            verified_window_max: R31_GAIN_RAW_MAX,
        },
        time: OutputTimeDto {
            raw: output.time.raw,
            runtime_verified_value: output.time.runtime_verified_value,
            inferred_delay_seconds: output.time.inferred_delay_seconds,
            inferred_delay_ms: output.time.inferred_delay_ms,
            inferred_delay_us: output.time.inferred_delay_us,
            dcp680_hypothesis_ms: output.time.dcp680_hypothesis_ms,
            dcp680_display: output.time.dcp680.display.clone(),
            dcp680_hypothesis: output.time.dcp680.hypothesis.to_owned(),
            dcp680_legacy_confidence: output.time.dcp680.legacy_confidence.as_str().to_owned(),
            dcp680_evidence_class: output.time.dcp680.evidence.class.as_str().to_owned(),
            functional_evidence_class: evidence_class(output.time.functional_evidence),
            encoding_evidence_class: evidence_class(output.time.encoding_evidence),
            max_delay_evidence_class: evidence_class(output.time.max_delay_evidence),
            persistence_evidence_class: evidence_class(output.time.persistence_evidence),
            tested_safe_raw_values: TIME_ALIGNMENT_VERIFIED_RAW_VALUES.to_vec(),
        },
        unknown_bytes: OutputUnknownBytesDto {
            eq_on_raw: output.eq_on_raw,
            eq_on_hex: format!("0x{:02x}", output.eq_on_raw),
            eq_preset_raw: output.eq_preset_raw,
            eq_preset_hex: format!("0x{:02x}", output.eq_preset_raw),
            hex: hex(&output.unknown_bytes()),
            eq_on_evidence_class: evidence_class(output.eq_on_evidence),
            eq_preset_evidence_class: evidence_class(output.eq_preset_evidence),
            note: "UNKNOWN for ZAC-009; preserved byte-for-byte by RMW and never exposed as EQ controls."
                .to_owned(),
        },
    }
}

fn peq_dto(peq: &zac009_core::fields::peq::PeqBlockDecoded, block_index: u8) -> PeqDto {
    let bands = peq
        .bands
        .iter()
        .enumerate()
        .map(|(index, band)| peq_band_dto(band, index, block_index))
        .collect();
    PeqDto {
        bands,
        tail_hex: hex(&peq.tail),
        band_count: u8::try_from(peq.bands.len()).unwrap_or(u8::MAX),
        verified_scope: PeqVerifiedScopeDto {
            channel: PEQ_VERIFIED_CHANNEL.to_owned(),
            block: PEQ_VERIFIED_BLOCK,
            record: PEQ_VERIFIED_RECORD,
            note: PEQ_RUNTIME_VERIFIED_SCOPE.to_owned(),
        },
    }
}

fn peq_band_dto(band: &PeqBand, index: usize, block_index: u8) -> PeqBandDto {
    let record = band
        .index
        .unwrap_or_else(|| u8::try_from(index).unwrap_or(u8::MAX));
    PeqBandDto {
        record,
        offset: usize::from(record).saturating_mul(RECORD_SIZE),
        raw_hex: hex(&band.record),
        freq: PeqFreqDto {
            raw: band.freq.raw,
            hz: band.freq.hz,
            runtime_verified_value: band.freq.runtime_verified_value,
            in_static_candidate_range: band.freq.in_static_candidate_range,
            evidence_class: evidence_class(band.freq.evidence),
            encoding_evidence_class: evidence_class(band.freq.encoding_evidence),
        },
        gain: PeqGainDto {
            raw: band.gain.raw,
            db: band.gain.db,
            runtime_verified_value: band.gain.runtime_verified_value,
            in_software_range: band.gain.in_software_range,
            evidence_class: evidence_class(band.gain.evidence),
            encoding_evidence_class: evidence_class(band.gain.encoding_evidence),
        },
        bandwidth: PeqBandwidthDto {
            raw: band.bandwidth.raw,
            octaves: band.bandwidth.octaves,
            encoding_status: band.bandwidth.encoding_status.to_owned(),
            runtime_verified_value: band.bandwidth.runtime_verified_value,
            in_software_range: band.bandwidth.in_software_range,
            evidence_class: evidence_class(band.bandwidth.evidence),
            encoding_evidence_class: evidence_class(band.bandwidth.encoding_evidence),
        },
        pad: PeqPadDto {
            hex: hex(&band.pad),
            evidence_class: evidence_class(band.pad_evidence),
        },
        runtime_verified_scope: band.runtime_verified_scope(block_index),
    }
}

fn crossover_freq_dto(state: &CrossoverFreqState) -> CrossoverFreqDto {
    CrossoverFreqDto {
        raw: state.raw,
        hz: state.hz,
        runtime_verified_value: state.runtime_verified_value,
        evidence_class: evidence_class(state.evidence),
    }
}

fn crossover_code_dto(state: &CrossoverCodeState) -> CrossoverCodeDto {
    CrossoverCodeDto {
        raw: state.raw,
        raw_hex: format!("0x{:02x}", state.raw),
        dcp680_candidate_label: state.dcp680_candidate_label.map(str::to_owned),
        evidence_class: evidence_class(state.evidence),
        note: state.note.to_owned(),
    }
}

fn crossover_dto(crossover: &zac009_core::fields::crossover::CrossoverState) -> CrossoverDto {
    CrossoverDto {
        record: R32_RECORD,
        offset: R32_OFFSET,
        raw_hex: hex(&crossover.record),
        hpf_freq: crossover_freq_dto(&crossover.hpf_freq),
        hpf_type: crossover_code_dto(&crossover.hpf_type),
        hpf_slope: crossover_code_dto(&crossover.hpf_slope),
        lpf_freq: crossover_freq_dto(&crossover.lpf_freq),
        lpf_type: crossover_code_dto(&crossover.lpf_type),
        lpf_slope: crossover_code_dto(&crossover.lpf_slope),
        toggles_supported: CROSSOVER_TOGGLES_SUPPORTED && crossover.toggles_supported,
        note: format!(
            "candidate frequency range 1..=20000 Hz; type/slope/filter-code bytes preserved; toggles unsupported ({R32_HYPOTHESIS})"
        ),
    }
}

fn routing_dto(routing: &zac009_core::fields::routing::RoutingRow, block_index: u8) -> RoutingDto {
    let lanes = routing
        .lanes
        .iter()
        .map(|lane| RoutingLaneDto {
            lane: lane.index,
            raw: lane.raw,
            raw_hex: format!("0x{:02x}", lane.raw),
            physical_percent_candidate: lane.physical_percent_candidate,
            in_candidate_range: lane.in_candidate_range,
            in_conservative_verified_values: lane.in_conservative_verified_values,
            side_hypothesis: lane.side_hypothesis.as_str().to_owned(),
            evidence_class: evidence_class(lane.evidence),
            semantics_evidence_class: evidence_class(lane.semantics_evidence),
        })
        .collect();
    let outside_verified_values = routing
        .outside_verified_values
        .iter()
        .map(|(lane, raw)| RoutingOutsideDto {
            lane: *lane,
            raw: *raw,
            raw_hex: format!("0x{raw:02x}"),
        })
        .collect();
    RoutingDto {
        record: R33_RECORD,
        offset: R33_OFFSET,
        raw_hex: hex(&routing.record),
        output: routing.output,
        active_lanes: routing.active_lanes.clone(),
        off_lanes: routing.off_lanes.clone(),
        outside_verified_values,
        lanes,
        runtime_verified_scope: block_index == ROUTING_VERIFIED_BLOCK,
        hypothesis: R33_HYPOTHESIS.to_owned(),
    }
}

fn evidence_entries() -> Vec<EvidenceEntryDto> {
    const FIELDS: [&str; 27] = [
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
    ];
    FIELDS
        .iter()
        .filter_map(|field| {
            field_evidence(field).map(|evidence| EvidenceEntryDto {
                field: (*field).to_owned(),
                evidence_class: evidence.class.as_str().to_owned(),
                encoding_evidence_class: optional_evidence_class(evidence),
                basis: evidence.basis.to_owned(),
            })
        })
        .collect()
}

/// Group byte label for diagnostics/tests (Bank04 = 0x04).
#[must_use]
pub fn bank04_group_byte() -> u8 {
    BankGroup::Bank4.wire_byte()
}

#[cfg(test)]
mod tests {
    use super::hex;

    #[test]
    fn hex_encodes_lowercase() {
        assert_eq!(hex(&[0x00, 0xab, 0xff]), "00abff");
    }
}
