//! Service-level tests for P4-04a measurement import/store, Auto EQ and Auto
//! TA proposal bridge commands. All inputs are synthetic; no hardware,
//! network, filesystem measurement I/O or device writes are involved.

use serde_json::{Value, json};
use zac_studio_lib::analysis::{
    AutoEqRequest, AutoTaAcousticRequest, ManualTaRequest, PROPOSAL_ONLY_NOTE,
};
use zac_studio_lib::measurements::{
    MAX_CSV_CONTENT_BYTES, MAX_MEASUREMENT_COUNT, MAX_PREVIEW_POINTS, MeasurementIdRequest,
    MeasurementImportCsvRequest, MeasurementImportWavRequest, RecordingKind,
};
use zac_studio_lib::service::StudioService;

const CSV_RESPONSE: &str = "# source: synthetic-unit-test\n# sample_rate_hz: 48000\nfrequency_hz,magnitude_db\n100,0.5\n200,1.0\n400,2.0\n800,3.5\n1600,2.5\n3200,1.0\n6400,0.3\n10000,0.0\n";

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

fn wav_container(
    format_tag: u16,
    channels: u16,
    sample_rate: u32,
    bits: u16,
    data: &[u8],
) -> Vec<u8> {
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&format_tag.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&sample_rate.to_le_bytes());
    fmt.extend_from_slice(&byte_rate.to_le_bytes());
    fmt.extend_from_slice(&block_align.to_le_bytes());
    fmt.extend_from_slice(&bits.to_le_bytes());
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    body.extend_from_slice(&wav_chunk(b"fmt ", &fmt));
    body.extend_from_slice(&wav_chunk(b"data", data));
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn pcm16_mono_wav(samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    wav_container(1, 1, 48_000, 16, &data)
}

fn delta_pcm16(len: usize, index: usize, amplitude: i16) -> Vec<i16> {
    let mut out = vec![0_i16; len];
    if index < len {
        out[index] = amplitude;
    }
    out
}

fn float32_stereo_wav(frames: usize, samples: &[f32]) -> Vec<u8> {
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    assert_eq!(samples.len(), frames * 2);
    wav_container(3, 2, 48_000, 32, &data)
}

fn import_csv(service: &StudioService, content: &str) -> MeasurementImportResponseLite {
    let response = service
        .measurement_import_csv(MeasurementImportCsvRequest {
            content: content.to_owned(),
            source_name: Some("/home/someone/private/response.csv".to_owned()),
            channel_label: Some("Left".to_owned()),
        })
        .expect("import csv");
    let id = response.measurement.measurement_id.clone();
    MeasurementImportResponseLite { id, response }
}

struct MeasurementImportResponseLite {
    id: String,
    response: zac_studio_lib::measurements::MeasurementImportResponse,
}

fn import_wav(
    service: &StudioService,
    bytes: &[u8],
    recording_kind: RecordingKind,
) -> MeasurementImportResponseLite {
    let response = service
        .measurement_import_wav(MeasurementImportWavRequest {
            content_base64: encode_base64(bytes),
            recording_kind,
            source_name: Some("C:\\Users\\someone\\ta.wav".to_owned()),
            channel_label: Some("H1".to_owned()),
        })
        .expect("import wav");
    let id = response.measurement.measurement_id.clone();
    MeasurementImportResponseLite { id, response }
}

fn assert_no_host_paths(label: &str, value: &impl serde::Serialize) {
    let text = serde_json::to_string(value).expect("serialize");
    assert!(!text.contains("/home/"), "{label} leaked /home/ path");
    assert!(!text.contains("Users\\"), "{label} leaked Windows path");
    assert!(
        !text.contains(env!("CARGO_MANIFEST_DIR")),
        "{label} leaked manifest path"
    );
}

fn trace_accounting(service: &StudioService) -> (u32, u32, u64, usize, u64) {
    let trace = service.diagnostics_trace();
    let diagnostics = service.diagnostics();
    let read_calls = diagnostics.session.map_or(0, |session| session.read_calls);
    (
        trace.a1_frames_total,
        trace.a2_frames_total,
        trace.history_total,
        trace.log_total,
        read_calls,
    )
}

fn assert_zero_device_accounting_response(
    service: &StudioService,
    label: &str,
    baseline: (u32, u32, u64, usize, u64),
) {
    // Analysis/measurement commands must not touch simulator state, logs,
    // operation history or A1/A2 frames.
    let after = trace_accounting(service);
    assert_eq!(
        after, baseline,
        "{label} changed simulator/device accounting"
    );
    let trace = service.diagnostics_trace();
    assert_eq!(
        trace.a1_frames_total, baseline.0,
        "{label} produced A1 frames"
    );
    assert_eq!(
        trace.a2_frames_total, baseline.1,
        "{label} produced A2 frames"
    );
    assert_eq!(
        trace.history_total, baseline.2,
        "{label} wrote simulator history"
    );
    assert_eq!(trace.log_total, baseline.3, "{label} wrote simulator log");
}

fn auto_eq_request_json(measurement_id: &str) -> Value {
    json!({
        "channelLabel": "H1",
        "sampleRateHz": 48000.0,
        "measurementIds": [measurement_id],
        "positionAveraging": "arithmetic_db",
        "measurementFlags": {
            "calibratedSpl": false,
            "calibrationValidated": false,
            "phoneMic": false,
            "clippingDetected": false,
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
        "constraints": {
            "maxBoostDb": 6.0,
            "maxCutDb": 12.0,
            "maxFilterCount": 4
        },
        "regularization": {
            "filterCountPenalty": 0.01
        }
    })
}

fn valid_acoustic_calibration() -> Value {
    json!({
        "loopbackCalibrated": true,
        "loopbackLatencyMs": 0.5,
        "referenceValidated": true,
        "commonClockSession": true,
        "sequentialCapture": false,
        "sequentialDriftBoundMs": null,
        "latencyUncertaintyMs": 0.1,
        "bluetoothPath": false
    })
}

fn valid_acoustic_validation() -> Value {
    json!({
        "clippingDetected": false,
        "lowSnrOrNoiseFloorFailure": false,
        "referenceUnreliable": false,
        "sampleRateMismatchFlagged": false
    })
}

fn acoustic_request_json(reference_id: &str, ref_id: &str, spk_id: &str) -> Value {
    json!({
        "referenceMeasurementId": reference_id,
        "channels": [
            {"label": "REF", "measurementIds": [ref_id], "declaredSnrDb": null},
            {"label": "SPK", "measurementIds": [spk_id], "declaredSnrDb": null}
        ],
        "calibration": valid_acoustic_calibration(),
        "validation": valid_acoustic_validation()
    })
}

#[test]
fn csv_import_summary_sanitizes_source_and_preview_respects_cap() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let imported = import_csv(&service, CSV_RESPONSE);
    assert_eq!(imported.id, "m1");
    assert_eq!(imported.response.measurement.kind.as_str(), "csv_response");
    assert_eq!(imported.response.measurement.source_name, "response.csv");
    assert_eq!(
        imported.response.measurement.channel_label.as_deref(),
        Some("Left")
    );
    assert_eq!(imported.response.measurement.frequency_count, Some(8));
    assert_eq!(imported.response.measurement.frequency_min_hz, Some(100.0));
    assert_eq!(
        imported.response.measurement.frequency_max_hz,
        Some(10_000.0)
    );
    assert_eq!(
        imported.response.measurement.magnitude_unit.as_deref(),
        Some("dB")
    );
    assert_eq!(imported.response.measurement.sample_rate_hz, Some(48_000.0));
    assert!(!imported.response.measurement.calibrated_spl);
    assert!(!imported.response.measurement.calibration_validated);
    assert!(!imported.response.measurement.warnings.is_empty());
    assert_eq!(imported.response.writes_attempted, 0);
    assert_eq!(imported.response.a1_frames, 0);
    assert_eq!(imported.response.a2_frames, 0);
    assert!(!imported.response.hardware_access);
    assert!(!imported.response.network_access);
    assert!(!imported.response.hardware_validated);
    assert_no_host_paths("csv import", &imported.response);

    let preview = service
        .measurement_preview(MeasurementIdRequest {
            measurement_id: imported.id.clone(),
        })
        .expect("preview csv");
    assert_eq!(preview.preview.kind.as_str(), "frequency_response");
    assert_eq!(preview.preview.returned_points, 8);
    assert!(preview.preview.waveform_points.is_empty());
    assert_no_host_paths("csv preview", &preview);
    assert_zero_device_accounting_response(&service, "csv import/preview", baseline);
}

#[test]
fn csv_preview_decimates_large_response_to_bound() {
    let mut content = String::from("frequency_hz,magnitude_db\n");
    for index in 0..1000 {
        let frequency = 20.0 + index as f64 * 10.0;
        let magnitude = (index as f64 / 100.0) - 5.0;
        content.push_str(&format!("{frequency},{magnitude}\n"));
    }
    let service = StudioService::new();
    let response = service
        .measurement_import_csv(MeasurementImportCsvRequest {
            content,
            source_name: None,
            channel_label: None,
        })
        .expect("import large csv");
    let id = response.measurement.measurement_id;
    let preview = service
        .measurement_preview(MeasurementIdRequest { measurement_id: id })
        .expect("preview");
    assert!(preview.preview.returned_points <= MAX_PREVIEW_POINTS);
    assert!(preview.preview.returned_points > 0);
    assert_eq!(preview.preview.total_points, 1000);
    assert!(
        preview
            .preview
            .frequency_points
            .windows(2)
            .all(|pair| { pair[0].frequency_hz < pair[1].frequency_hz })
    );
}

#[test]
fn csv_import_rejects_oversize_malformed_and_invalid_requests() {
    let service = StudioService::new();
    let oversize = "a".repeat(MAX_CSV_CONTENT_BYTES + 1);
    let error = service
        .measurement_import_csv(MeasurementImportCsvRequest {
            content: oversize,
            source_name: None,
            channel_label: None,
        })
        .expect_err("oversize csv must reject");
    assert_eq!(error.code, "measurement_import_rejected");
    assert_eq!(
        error.details.as_ref().expect("details")["reason"],
        "content_too_large"
    );
    assert_no_host_paths("csv oversize error", &error);

    for (csv, expected_reason) in [
        ("frequency_hz\n100\n", "missing_required_column"),
        (
            "frequency_hz,magnitude_db\n100,1\n50,2\n",
            "non_monotonic_frequency",
        ),
        ("frequency_hz,magnitude_db\n100,NaN\n", "non_finite"),
        (
            "frequency_hz,magnitude_db\n100,1\n100,2\n",
            "duplicate_frequency",
        ),
    ] {
        let error = service
            .measurement_import_csv(MeasurementImportCsvRequest {
                content: csv.to_owned(),
                source_name: None,
                channel_label: None,
            })
            .expect_err("malformed csv must reject");
        assert_eq!(error.code, "measurement_import_rejected");
        assert_eq!(
            error.details.as_ref().expect("details")["reason"],
            expected_reason
        );
        assert_no_host_paths("csv malformed error", &error);
    }

    let unknown_field = zac_studio_lib::commands::parse_request::<MeasurementImportCsvRequest>(
        "studio_measurement_import_csv",
        json!({"content": CSV_RESPONSE, "path": "/etc/passwd"}),
    )
    .expect_err("unknown fields must reject");
    assert_eq!(unknown_field.code, "invalid_request");

    let invalid_id = service
        .measurement_preview(MeasurementIdRequest {
            measurement_id: "../m1".to_owned(),
        })
        .expect_err("path-like id must reject");
    assert_eq!(invalid_id.code, "invalid_measurement_id");
    let unknown_id = service
        .measurement_preview(MeasurementIdRequest {
            measurement_id: "m999".to_owned(),
        })
        .expect_err("unknown id must reject");
    assert_eq!(unknown_id.code, "measurement_not_found");
    assert_no_host_paths("id errors", &(invalid_id, unknown_id));
    assert_eq!(service.measurement_list().count, 0);
}

#[test]
fn wav_import_parses_summary_preview_and_measurement_block_role() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let samples = delta_pcm16(1000, 500, 20_000);
    let bytes = pcm16_mono_wav(&samples);
    let imported = import_wav(&service, &bytes, RecordingKind::ImpulseResponse);
    assert_eq!(imported.id, "m1");
    assert_eq!(imported.response.measurement.kind.as_str(), "wav");
    assert_eq!(
        imported.response.measurement.recording_kind.as_deref(),
        Some("impulse_response")
    );
    assert_eq!(imported.response.measurement.channel_count, Some(1));
    assert_eq!(imported.response.measurement.frame_count, Some(1000));
    assert_eq!(imported.response.measurement.sample_rate_hz, Some(48_000.0));
    assert_eq!(
        imported.response.measurement.encoding.as_deref(),
        Some("pcm_integer")
    );
    assert_eq!(imported.response.measurement.bits_per_sample, Some(16));
    assert!(!imported.response.measurement.calibrated_spl);
    assert_eq!(imported.response.measurement.source_name, "ta.wav");

    let preview = service
        .measurement_preview(MeasurementIdRequest {
            measurement_id: imported.id.clone(),
        })
        .expect("preview wav");
    assert_eq!(preview.preview.kind.as_str(), "waveform");
    assert_eq!(preview.preview.channel_index, Some(0));
    assert!(preview.preview.returned_points <= MAX_PREVIEW_POINTS);
    assert_eq!(preview.preview.total_points, 1000);
    let last = preview
        .preview
        .waveform_points
        .last()
        .expect("last preview point");
    assert!((last.time_seconds - 999.0 / 48_000.0).abs() < 1e-12);
    assert!(preview.preview.frequency_points.is_empty());

    let block_bytes = float32_stereo_wav(4, &[0.0, 0.0, 1.0, 0.5, 0.0, -0.25, 0.0, 0.0]);
    let block = import_wav(&service, &block_bytes, RecordingKind::MeasurementBlock);
    assert_eq!(
        block.response.measurement.recording_kind.as_deref(),
        Some("measurement_block")
    );
    assert_eq!(block.response.measurement.channel_count, Some(2));
    assert_eq!(block.response.measurement.frame_count, Some(4));
    assert_no_host_paths("wav import", &imported.response);
    assert_zero_device_accounting_response(&service, "wav import/preview", baseline);
}

fn assert_wav_rejected(service: &StudioService, base64: &str, expected_reason: &str) {
    let error = service
        .measurement_import_wav(MeasurementImportWavRequest {
            content_base64: base64.to_owned(),
            recording_kind: RecordingKind::ImpulseResponse,
            source_name: None,
            channel_label: None,
        })
        .expect_err("wav must reject");
    assert_eq!(error.code, "measurement_import_rejected");
    assert_eq!(
        error.details.as_ref().expect("details")["reason"],
        expected_reason
    );
    assert_no_host_paths("wav error", &error);
    assert_eq!(service.measurement_list().count, 0);
}

#[test]
fn wav_import_rejects_corrupt_compressed_nonfinite_oversize_and_bad_base64() {
    let service = StudioService::new();
    // Malformed base64.
    assert_wav_rejected(&service, "not-base64!!", "base64_invalid_character");
    assert_wav_rejected(&service, "AAAAA", "base64_invalid_length");
    assert_wav_rejected(&service, "AA=A", "base64_invalid_padding");
    let too_large = "A".repeat(zac_studio_lib::measurements::MAX_WAV_BASE64_BYTES + 4);
    assert_wav_rejected(&service, &too_large, "base64_too_large");

    // Truncated / invalid RIFF.
    assert_wav_rejected(&service, &encode_base64(b"RIFF"), "truncated");
    assert_wav_rejected(
        &service,
        &encode_base64(b"not-a-wav-file"),
        "invalid_riff_header",
    );

    // Compressed format tag 2 (ADPCM-like) unsupported.
    let compressed = wav_container(2, 1, 48_000, 16, &[0, 0, 0, 0]);
    assert_wav_rejected(&service, &encode_base64(&compressed), "unsupported_format");

    // Non-finite float sample.
    let nan = f32::NAN.to_le_bytes();
    let mut float_data = Vec::new();
    float_data.extend_from_slice(&nan);
    let float_wav = wav_container(3, 1, 48_000, 32, &float_data);
    assert_wav_rejected(&service, &encode_base64(&float_wav), "non_finite_sample");

    // WAV parser byte cap reached via a valid but oversized header is
    // unreachable through base64 cap; decoder cap test above covers bridge
    // oversize rejection.
    let error = zac_studio_lib::commands::parse_request::<MeasurementImportWavRequest>(
        "studio_measurement_import_wav",
        json!({
            "contentBase64": encode_base64(&pcm16_mono_wav(&[0, 0])),
            "recordingKind": "impulse_response",
            "extra": true
        }),
    )
    .expect_err("unknown fields reject");
    assert_eq!(error.code, "invalid_request");
}

#[test]
fn measurement_list_delete_and_store_bounds_are_deterministic() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let first = import_csv(&service, CSV_RESPONSE);
    let second = import_csv(&service, CSV_RESPONSE);
    assert_eq!(first.id, "m1");
    assert_eq!(second.id, "m2");
    let list = service.measurement_list();
    assert_eq!(list.count, 2);
    assert_eq!(list.measurements.len(), 2);
    assert_eq!(list.measurements[0].measurement_id, "m1");
    assert_eq!(list.measurements[1].measurement_id, "m2");
    assert_eq!(list.max_measurements, MAX_MEASUREMENT_COUNT);
    assert!(list.max_preview_points == MAX_PREVIEW_POINTS);
    assert_no_host_paths("list", &list);

    let deleted = service
        .measurement_delete(MeasurementIdRequest {
            measurement_id: "m1".to_owned(),
        })
        .expect("delete");
    assert_eq!(deleted.deleted_measurement_id, "m1");
    assert_eq!(deleted.remaining_count, 1);
    let error = service
        .measurement_delete(MeasurementIdRequest {
            measurement_id: "m1".to_owned(),
        })
        .expect_err("double delete");
    assert_eq!(error.code, "measurement_not_found");
    let next = import_csv(&service, CSV_RESPONSE);
    assert_eq!(next.id, "m3", "ids are not reused after deletion");
    assert_zero_device_accounting_response(&service, "list/delete", baseline);

    // Count bound: 32 measurements allowed per session.
    let bounded = StudioService::new();
    for index in 0..MAX_MEASUREMENT_COUNT {
        let imported = bounded
            .measurement_import_csv(MeasurementImportCsvRequest {
                content: CSV_RESPONSE.to_owned(),
                source_name: None,
                channel_label: None,
            })
            .expect("within count bound");
        assert_eq!(
            imported.measurement.measurement_id,
            format!("m{}", index + 1)
        );
    }
    let limit_error = bounded
        .measurement_import_csv(MeasurementImportCsvRequest {
            content: CSV_RESPONSE.to_owned(),
            source_name: None,
            channel_label: None,
        })
        .expect_err("33rd measurement must hit count bound");
    assert_eq!(limit_error.code, "measurement_store_limit");
    assert_eq!(
        limit_error.details.as_ref().expect("details")["reason"],
        "max_measurements"
    );
}

#[test]
fn measurement_store_byte_bound_is_enforced() {
    let service = StudioService::new();
    // Stereo float32 350,000 frames: 700,000 samples -> ~5.6 MiB estimated
    // stored bytes per measurement; six exceed the 32 MiB session cap.
    let frames = 350_000_usize;
    let silence = vec![0.0_f32; frames * 2];
    let bytes = float32_stereo_wav(frames, &silence);
    let base64 = encode_base64(&bytes);
    let mut last_error = None;
    for _ in 0..7 {
        match service.measurement_import_wav(MeasurementImportWavRequest {
            content_base64: base64.clone(),
            recording_kind: RecordingKind::ImpulseResponse,
            source_name: None,
            channel_label: None,
        }) {
            Ok(_) => {}
            Err(error) => {
                last_error = Some(error);
                break;
            }
        }
    }
    let error = last_error.expect("byte bound eventually rejects");
    assert_eq!(error.code, "measurement_store_limit");
    assert_eq!(
        error.details.as_ref().expect("details")["reason"],
        "max_total_bytes"
    );
}

#[test]
fn auto_eq_proposal_and_refusal_use_library_outputs_and_zero_device_effects() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let imported = import_csv(&service, CSV_RESPONSE);
    let request: AutoEqRequest =
        serde_json::from_value(auto_eq_request_json(&imported.id)).expect("auto eq request");
    let response = service.auto_eq_propose(request).expect("auto eq proposal");
    assert_eq!(response.status, "proposal");
    assert!(response.proposal_only);
    assert!(!response.auto_apply);
    assert!(response.requires_user_review);
    assert!(response.hardware_gate_required);
    assert_eq!(response.writes_attempted, 0);
    assert_eq!(response.a1_frames, 0);
    assert_eq!(response.a2_frames, 0);
    assert!(!response.hardware_access);
    assert!(!response.network_access);
    assert!(!response.hardware_validated);
    assert!(response.refusal_json.is_none());
    assert!(response.export_csv.is_some());
    assert!(response.diagnostics_csv.is_some());
    assert!(response.refusal_json.is_none());
    let proposal_json = response.proposal_json.as_ref().expect("proposal json");
    let parsed: Value = serde_json::from_str(proposal_json).expect("valid proposal JSON");
    assert_eq!(parsed["flags"]["proposal_only"], Value::Bool(true));
    assert_eq!(parsed["flags"]["auto_apply"], Value::Bool(false));
    assert_eq!(parsed["flags"]["hardware_gate_required"], Value::Bool(true));
    assert_eq!(parsed["flags"]["hardware_validated"], Value::Bool(false));
    let summary = response.summary.as_ref().expect("summary");
    assert_eq!(summary.channel_label.as_deref(), Some("H1"));
    assert!(summary.target_overrides_global);
    assert_eq!(summary.target_source, "user_edited");
    assert!(!summary.flags.auto_apply);
    assert!(summary.flags.proposal_only);
    assert!(!summary.calibrated_spl);
    assert!(summary.uncalibrated_relative);
    assert!(!summary.flags.input_calibrated_spl);
    assert_eq!(
        parsed["effective_measurement"]["calibrated_spl"],
        Value::Bool(false)
    );
    assert_eq!(parsed["flags"]["input_calibrated_spl"], Value::Bool(false));
    assert!(
        summary
            .warnings
            .iter()
            .any(|w| w == "uncalibrated_relative_input")
    );
    assert!(response.limitations.iter().any(|l| l == PROPOSAL_ONLY_NOTE));
    assert_no_host_paths("auto eq proposal", &response);
    assert_zero_device_accounting_response(&service, "auto_eq proposal", baseline);

    // Studio never trusts or attests caller calibration booleans: any claim of
    // calibrated SPL or a validated calibration chain is a structured error,
    // not a proposal and not a refusal that could echo payload values.
    for (calibrated, validated) in [(true, false), (false, true), (true, true)] {
        let mut claim_json = auto_eq_request_json(&imported.id);
        claim_json["measurementFlags"]["calibratedSpl"] = json!(calibrated);
        claim_json["measurementFlags"]["calibrationValidated"] = json!(validated);
        let claim_request: AutoEqRequest =
            serde_json::from_value(claim_json).expect("claim request");
        let error = service
            .auto_eq_propose(claim_request)
            .expect_err("calibration claims must be rejected");
        assert_eq!(error.code, "calibration_validation_unsupported");
        let details = error.details.as_ref().expect("details");
        assert_eq!(details["reason"], "calibration_validation_unsupported");
        assert_eq!(details["unsupported"], "CalibrationValidationUnsupported");
        let rendered = serde_json::to_string(&error).expect("serialize error");
        assert!(!rendered.contains("calibratedSpl"));
        assert!(!rendered.contains("calibrationValidated"));
        assert!(!rendered.contains("measurementFlags"));
        assert_no_host_paths("auto eq calibration error", &error);
        assert_zero_device_accounting_response(&service, "auto eq calibration reject", baseline);
    }

    // Omitted/false flags still provide the uncalibrated warning.
    let mut omitted = auto_eq_request_json(&imported.id);
    omitted
        .as_object_mut()
        .expect("object")
        .remove("measurementFlags");
    let omitted_proposal = service
        .auto_eq_propose(serde_json::from_value(omitted).expect("omitted request"))
        .expect("proposal with default flags");
    assert_eq!(omitted_proposal.status, "proposal");
    let omitted_summary = omitted_proposal.summary.as_ref().expect("summary");
    assert!(!omitted_summary.calibrated_spl);
    assert!(omitted_summary.uncalibrated_relative);
    assert!(
        omitted_summary
            .warnings
            .iter()
            .any(|w| w == "uncalibrated_relative_input")
    );

    // Wrong measurement kind (WAV) -> structured incompatibility error.
    let wav = import_wav(
        &service,
        &pcm16_mono_wav(&delta_pcm16(64, 32, 10_000)),
        RecordingKind::ImpulseResponse,
    );
    let error = service
        .auto_eq_propose(serde_json::from_value(auto_eq_request_json(&wav.id)).expect("request"))
        .expect_err("wav in auto eq must reject");
    assert_eq!(error.code, "incompatible_measurement");
    assert_eq!(
        error.details.as_ref().expect("details")["reason"],
        "wrong_measurement_kind"
    );
    assert_no_host_paths("auto eq kind error", &error);

    // Empty measurementIds / unknown id / linear units / sample-rate mismatch.
    let mut empty = auto_eq_request_json("m1");
    empty["measurementIds"] = json!([]);
    let error = service
        .auto_eq_propose(serde_json::from_value(empty).expect("request"))
        .expect_err("empty ids reject");
    assert_eq!(error.code, "invalid_analysis_request");
    let error = service
        .auto_eq_propose(serde_json::from_value(auto_eq_request_json("m404")).expect("request"))
        .expect_err("unknown id rejects");
    assert_eq!(error.code, "measurement_not_found");

    let linear =
        "# source: synthetic-linear\nfrequency_hz,magnitude_linear\n100,1\n200,0.5\n400,2\n800,1\n";
    let linear_import = service
        .measurement_import_csv(MeasurementImportCsvRequest {
            content: linear.to_owned(),
            source_name: None,
            channel_label: None,
        })
        .expect("linear import");
    let linear_id = linear_import.measurement.measurement_id;
    let linear_response = service
        .auto_eq_propose(serde_json::from_value(auto_eq_request_json(&linear_id)).expect("request"))
        .expect("linear refusal outcome");
    assert_eq!(linear_response.status, "refused");
    assert!(
        linear_response
            .refusal_reasons
            .iter()
            .any(|reason| reason.contains("incompatible with dB"))
    );

    let mut mismatch = auto_eq_request_json(&imported.id);
    mismatch["sampleRateHz"] = json!(44_100.0);
    let mismatch_response = service
        .auto_eq_propose(serde_json::from_value(mismatch).expect("request"))
        .expect("sample rate refusal outcome");
    assert_eq!(mismatch_response.status, "refused");
    assert!(
        mismatch_response
            .refusal_reasons
            .iter()
            .any(|reason| reason.contains("declared measurement sample rate"))
    );
}

#[test]
fn auto_eq_rejects_unknown_fields_and_oversize_grid() {
    let unknown = serde_json::from_value::<AutoEqRequest>(json!({
        "channelLabel": "H1",
        "sampleRateHz": 48000.0,
        "measurementIds": ["m1"],
        "target": {
            "source": "global", "curve": "per_grid", "valuesDb": [0, 0, 0, 0]
        },
        "gridHz": [100, 200, 400, 800],
        "path": "/tmp/secret"
    }));
    assert!(unknown.is_err());
    let service = StudioService::new();
    let imported = import_csv(&service, CSV_RESPONSE);
    let mut request = auto_eq_request_json(&imported.id);
    request["gridHz"] = json!(vec![100.0; 3000]);
    let error = service
        .auto_eq_propose(serde_json::from_value(request).expect("request"))
        .expect_err("oversize grid");
    assert_eq!(error.code, "invalid_analysis_request");
    assert_eq!(
        error.details.as_ref().expect("details")["reason"],
        "grid_too_large"
    );
}

#[test]
fn manual_ta_proposal_flags_out_of_policy_without_clamping() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let request: ManualTaRequest = serde_json::from_value(json!({
        "channels": [
            {"channel": "H1", "distance": 300.0},
            {"channel": "H2", "distance": 100.0}
        ],
        "distanceUnit": "cm",
        "displayUnit": "ms",
        "temperatureC": 20.0,
        "encodingModel": "core48k"
    }))
    .expect("manual request");
    let response = service.auto_ta_manual(request).expect("manual proposal");
    assert_eq!(response.status, "proposal");
    assert!(response.proposal_only);
    assert!(!response.auto_apply);
    assert!(response.requires_user_review);
    assert!(response.hardware_gate_required);
    assert_eq!(response.writes_attempted, 0);
    assert_eq!(response.a1_frames, 0);
    assert_eq!(response.a2_frames, 0);
    assert!(!response.hardware_validated);
    assert!(response.proposal_json.is_some());
    assert!(response.refusal_json.is_none());
    assert!(response.export_csv.is_some());
    let summary = response.summary.as_ref().expect("summary");
    assert_eq!(summary.reference_mode, "auto");
    assert_eq!(summary.reference_channel, "H1");
    assert!((summary.speed_of_sound_mps - 343.0).abs() < 1e-9);
    assert_eq!(summary.channels.len(), 2);
    let reference = &summary.channels[0];
    assert!(reference.is_reference);
    assert!(reference.apply_policy_valid);
    let speaker = &summary.channels[1];
    assert!(!speaker.is_reference);
    assert!((speaker.proposed_electronic_delay_ms - 5.830_903_790_087_463).abs() < 1e-9);
    assert_eq!(speaker.display_text, "5.831");
    // Out-of-policy raw candidate is visible and never clamped:
    assert_eq!(speaker.selected_raw.raw, Some(280));
    assert!(!speaker.selected_raw.apply_policy_valid);
    assert!(!speaker.apply_policy_valid);
    assert!(
        speaker
            .issues
            .iter()
            .any(|issue| issue.contains("outside the H3-verified policy set"))
    );
    assert!(!summary.all_channels_apply_policy_valid);
    assert_no_host_paths("manual proposal", &response);
    assert_zero_device_accounting_response(&service, "manual proposal", baseline);

    // Explicit reference farther than another channel -> negative delay is
    // flagged/refused for apply but remains visible (no clamp).
    let negative: ManualTaRequest = serde_json::from_value(json!({
        "channels": [
            {"channel": "H1", "distance": 100.0},
            {"channel": "H2", "distance": 300.0}
        ],
        "distanceUnit": "cm",
        "reference": "H1",
        "encodingModel": "dcp680"
    }))
    .expect("negative request");
    let negative_response = service.auto_ta_manual(negative).expect("negative proposal");
    assert_eq!(negative_response.status, "proposal");
    let negative_summary = negative_response.summary.as_ref().expect("summary");
    assert_eq!(negative_summary.reference_channel, "H1");
    let far = &negative_summary.channels[1];
    assert!(far.proposed_electronic_delay_ms < 0.0);
    assert!(!far.apply_policy_valid);
    assert!(
        far.issues
            .iter()
            .any(|issue| issue.contains("negative delay"))
    );
    assert_eq!(far.selected_raw.model, "dcp680");
}

#[test]
fn manual_ta_refuses_invalid_inputs_with_library_exports() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let request: ManualTaRequest = serde_json::from_value(json!({
        "channels": [{"channel": "H1", "distance": null}],
        "distanceUnit": "cm"
    }))
    .expect("missing distance request");
    let response = service
        .auto_ta_manual(request)
        .expect("manual refusal outcome");
    assert_eq!(response.status, "refused");
    assert!(response.proposal_json.is_none());
    assert!(response.summary.is_none());
    assert!(response.export_csv.is_some());
    assert!(response.refusal_json.is_some());
    assert!(
        response
            .refusal_reasons
            .iter()
            .any(|reason| reason.contains("missing"))
    );
    let refusal = response.refusal.as_ref().expect("refusal summary");
    assert!(!refusal.proposal_created);
    assert!(!refusal.hardware_write_attempted);
    assert!(!refusal.auto_apply);
    assert_no_host_paths("manual refusal", &response);
    assert_zero_device_accounting_response(&service, "manual refusal", baseline);

    let bad_unit: ManualTaRequest = serde_json::from_value(json!({
        "channels": [{"channel": "H1", "distance": 120.0}],
        "distanceUnit": "meters"
    }))
    .expect("bad unit request");
    let bad_unit_response = service.auto_ta_manual(bad_unit).expect("bad unit refusal");
    assert_eq!(bad_unit_response.status, "refused");
    assert!(
        bad_unit_response
            .refusal_reasons
            .iter()
            .any(|reason| reason.contains("unsupported distance unit"))
    );

    let unknown_field = serde_json::from_value::<ManualTaRequest>(json!({
        "channels": [{"channel": "H1", "distance": 120.0}],
        "distanceUnit": "cm",
        "path": "/home/x"
    }));
    assert!(unknown_field.is_err());
}

#[test]
fn acoustic_ta_proposal_refusal_and_measurement_block_paths() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let reference_wav = pcm16_mono_wav(&delta_pcm16(128, 64, 32_767));
    let speaker_wav = pcm16_mono_wav(&delta_pcm16(128, 59, 26_214));
    let reference = import_wav(&service, &reference_wav, RecordingKind::ImpulseResponse);
    let speaker = import_wav(&service, &speaker_wav, RecordingKind::ImpulseResponse);
    let request: AutoTaAcousticRequest = serde_json::from_value(acoustic_request_json(
        &reference.id,
        &reference.id,
        &speaker.id,
    ))
    .expect("acoustic request");
    let response = service
        .auto_ta_acoustic(request)
        .expect("acoustic proposal");
    assert_eq!(response.status, "proposal");
    assert!(response.proposal_only);
    assert!(!response.auto_apply);
    assert!(response.requires_user_review);
    assert!(response.hardware_gate_required);
    assert_eq!(response.writes_attempted, 0);
    assert_eq!(response.a1_frames, 0);
    assert_eq!(response.a2_frames, 0);
    assert!(!response.hardware_validated);
    assert!(response.proposal_json.is_some());
    assert!(response.refusal_json.is_none());
    assert!(response.export_csv.is_some());
    assert!(response.repeat_diagnostics_csv.is_some());
    let summary = response.summary.as_ref().expect("summary");
    assert_eq!(summary.reference_channel, "REF");
    assert_eq!(summary.reference_measurement_id, "m1");
    assert_eq!(summary.sample_rate_hz, 48_000.0);
    assert_eq!(summary.calibration.calibration_mode, "loopback_calibrated");
    assert!(summary.calibration.loopback_calibrated);
    assert!(!summary.calibration.absolute_latency_claimed);
    assert_eq!(summary.channels.len(), 2);
    let reference_row = &summary.channels[0];
    assert!(reference_row.is_reference);
    assert!(reference_row.confidence.is_none());
    assert_eq!(reference_row.estimated_relative_delay_ms, 0.0);
    let speaker_row = &summary.channels[1];
    assert!(!speaker_row.is_reference);
    // 5 samples at 48 kHz = 0.104166... ms, maps to verified raw 5.
    assert!((speaker_row.estimated_relative_delay_ms - 5.0 / 48.0).abs() < 1e-9);
    assert_eq!(speaker_row.selected_raw.raw, Some(5));
    assert!(speaker_row.apply_policy_valid);
    let confidence = speaker_row.confidence.as_ref().expect("confidence");
    assert_eq!(confidence.repeat_count, 1);
    assert!(confidence.min_peak_correlation_abs > 0.9);
    assert!(
        speaker_row
            .ambiguity
            .as_ref()
            .expect("ambiguity")
            .conclusive
    );
    assert!(speaker_row.drift.drift_within_bound);
    assert_no_host_paths("acoustic proposal", &response);
    assert_zero_device_accounting_response(&service, "acoustic proposal", baseline);

    // Calibration gate refusal: no reference validation / common clock.
    let mut invalid_calibration = acoustic_request_json("m1", "m1", "m2");
    invalid_calibration["calibration"]["referenceValidated"] = json!(false);
    invalid_calibration["calibration"]["commonClockSession"] = json!(false);
    invalid_calibration["calibration"]["loopbackCalibrated"] = json!(false);
    invalid_calibration["calibration"]["loopbackLatencyMs"] = Value::Null;
    invalid_calibration["calibration"]["latencyUncertaintyMs"] = Value::Null;
    let refusal_request: AutoTaAcousticRequest =
        serde_json::from_value(invalid_calibration).expect("refusal request");
    let refusal = service
        .auto_ta_acoustic(refusal_request)
        .expect("acoustic refusal outcome");
    assert_eq!(refusal.status, "refused");
    assert!(refusal.proposal_json.is_none());
    assert!(refusal.summary.is_none());
    assert!(refusal.repeat_diagnostics_csv.is_none());
    assert!(refusal.refusal_json.is_some());
    assert!(refusal.export_csv.is_some());
    assert!(!refusal.refusal_reasons.is_empty());
    assert!(
        refusal
            .refusal_reasons
            .iter()
            .any(|reason| reason.contains("reference"))
    );
    let refusal_summary = refusal.refusal.as_ref().expect("refusal summary");
    assert!(!refusal_summary.proposal_created);
    assert!(!refusal_summary.hardware_write_attempted);
    assert!(!refusal_summary.auto_apply);
    assert_no_host_paths("acoustic refusal", &refusal);
    assert_zero_device_accounting_response(&service, "acoustic refusal", baseline);

    // Compatibility/gate errors: CSV id, unknown id, wrong layout, duplicate.
    let csv_id = import_csv(&service, CSV_RESPONSE).id;
    let error = service
        .auto_ta_acoustic(
            serde_json::from_value(acoustic_request_json(&csv_id, &csv_id, &speaker.id))
                .expect("request"),
        )
        .expect_err("csv reference must reject");
    assert_eq!(error.code, "incompatible_measurement");
    let error = service
        .auto_ta_acoustic(
            serde_json::from_value(acoustic_request_json("m404", "m404", &speaker.id))
                .expect("request"),
        )
        .expect_err("unknown reference must reject");
    assert_eq!(error.code, "measurement_not_found");
    let mut duplicate = acoustic_request_json("m1", "m1", "m1");
    duplicate["channels"][1]["measurementIds"] = json!(["m1"]);
    let error = service
        .auto_ta_acoustic(serde_json::from_value(duplicate).expect("request"))
        .expect_err("duplicate ids reject");
    assert_eq!(error.code, "invalid_analysis_request");

    // Stereo impulse_response is rejected at analysis mapping time.
    let stereo_block = float32_stereo_wav(4, &[0.0, 0.0, 1.0, 0.5, 0.0, -0.25, 0.0, 0.0]);
    let stereo = import_wav(&service, &stereo_block, RecordingKind::ImpulseResponse);
    let error = service
        .auto_ta_acoustic(
            serde_json::from_value(acoustic_request_json(
                &reference.id,
                &reference.id,
                &stereo.id,
            ))
            .expect("request"),
        )
        .expect_err("stereo impulse response layout rejects");
    assert_eq!(error.code, "incompatible_measurement");
    assert_eq!(
        error.details.as_ref().expect("details")["reason"],
        "unsupported_wav_channel_layout"
    );

    // Measurement-block WAV (channel 0 test input, channel 1 measured output)
    // maps through the library transfer estimator (proposal or typed refusal,
    // never a panic/error). Use a simple delayed impulse pair.
    let mut test_input = vec![0.0_f32; 64];
    test_input[20] = 1.0;
    let mut measured = vec![0.0_f32; 64];
    measured[20] = 0.5;
    let mut interleaved = Vec::with_capacity(128);
    for (input, output) in test_input.iter().zip(&measured) {
        interleaved.push(*input);
        interleaved.push(*output);
    }
    let block = import_wav(
        &service,
        &float32_stereo_wav(64, &interleaved),
        RecordingKind::MeasurementBlock,
    );
    let block_ref_wav = pcm16_mono_wav(&delta_pcm16(128, 64, 32_767));
    let block_ref = import_wav(&service, &block_ref_wav, RecordingKind::ImpulseResponse);
    let block_response = service
        .auto_ta_acoustic(
            serde_json::from_value(acoustic_request_json(
                &block_ref.id,
                &block_ref.id,
                &block.id,
            ))
            .expect("request"),
        )
        .expect("measurement block maps through library without structured error");
    assert!(matches!(
        block_response.status.as_str(),
        "proposal" | "refused"
    ));
}

#[test]
fn studio_auto_eq_rejects_calibration_claims_and_forces_uncalibrated_output() {
    let service = StudioService::new();
    let baseline = trace_accounting(&service);
    let imported = import_csv(&service, CSV_RESPONSE);

    for (calibrated_spl, calibration_validated) in [(true, false), (false, true), (true, true)] {
        let mut request_json = auto_eq_request_json(&imported.id);
        request_json["measurementFlags"]["calibratedSpl"] = json!(calibrated_spl);
        request_json["measurementFlags"]["calibrationValidated"] = json!(calibration_validated);
        let request: AutoEqRequest =
            serde_json::from_value(request_json).expect("calibration claim request");
        let error = service
            .auto_eq_propose(request)
            .expect_err("Studio must reject calibration claims");
        assert_eq!(error.code, "calibration_validation_unsupported");
        let details = error.details.as_ref().expect("structured details");
        assert_eq!(details["reason"], "calibration_validation_unsupported");
        assert_eq!(details["unsupported"], "CalibrationValidationUnsupported");
        let rendered = serde_json::to_string(&error).expect("serialize error");
        assert!(!rendered.contains("calibratedSpl"));
        assert!(!rendered.contains("calibrationValidated"));
        assert_no_host_paths("calibration rejection", &error);
        assert_zero_device_accounting_response(&service, "calibration rejection", baseline);
    }

    // Any accepted Studio Auto EQ request is constructed uncalibrated and
    // always emits calibrated_spl=false plus the uncalibrated warning, even
    // when flags are omitted or explicitly false.
    for flags in [
        Some(json!({
            "calibratedSpl": false,
            "calibrationValidated": false,
            "phoneMic": false,
            "clippingDetected": false,
            "lowSnrOrNoiseFloorFailure": false
        })),
        None,
    ] {
        let mut request_json = auto_eq_request_json(&imported.id);
        if let Some(flags) = flags {
            request_json["measurementFlags"] = flags;
        } else {
            request_json
                .as_object_mut()
                .expect("object")
                .remove("measurementFlags");
        }
        let response = service
            .auto_eq_propose(serde_json::from_value(request_json).expect("request"))
            .expect("uncalibrated proposal");
        assert_eq!(response.status, "proposal");
        let summary = response.summary.as_ref().expect("summary");
        assert!(!summary.calibrated_spl);
        assert!(summary.uncalibrated_relative);
        assert!(!summary.flags.input_calibrated_spl);
        assert!(
            summary
                .warnings
                .iter()
                .any(|warning| warning == "uncalibrated_relative_input")
        );
        let proposal_json = response.proposal_json.as_ref().expect("proposal json");
        let parsed: Value = serde_json::from_str(proposal_json).expect("proposal json");
        assert_eq!(
            parsed["effective_measurement"]["calibrated_spl"],
            Value::Bool(false)
        );
        assert_eq!(
            parsed["effective_measurement"]["flags"]["calibrated_spl"],
            Value::Bool(false)
        );
        assert_eq!(
            parsed["effective_measurement"]["flags"]["calibration_validated"],
            Value::Bool(false)
        );
        assert_eq!(parsed["flags"]["input_calibrated_spl"], Value::Bool(false));
        assert_no_host_paths("studio auto eq proposal", &response);
        assert_zero_device_accounting_response(&service, "studio auto eq proposal", baseline);
    }
}
