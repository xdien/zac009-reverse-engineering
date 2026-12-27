//! Deterministic pure-string JSON/CSV exports for manual and acoustic Auto TA
//! proposals/refusals. No filesystem or network I/O is performed.

use std::fmt::Write as _;

use super::acoustic::{
    AUTO_TA_CLASSIFICATION, AUTO_TA_LABEL, AUTO_TA_MODEL_LABEL, AutoTaCalibrationSummary,
    AutoTaChannelProposal, AutoTaConfig, AutoTaProposal, AutoTaRefusal, CommonTimebaseAssumption,
    ReferenceLatencyDiagnostics,
};
use super::manual::{
    MANUAL_TA_CLASSIFICATION, MANUAL_TA_LABEL, MANUAL_TA_MODEL_LABEL, ManualChannelDelay,
    ManualTaRefusal, ManualTaSemantics, ManualTimeAlignmentProposal,
};
use super::{
    AUTO_TA_PROPOSAL_VERSION, DisplayRounding, MANUAL_TA_PROPOSAL_VERSION, RawDelayMapping,
    TaProposalFlags,
};

fn json_escape(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if u32::from(other) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(other));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

fn json_f64(out: &mut String, value: f64) {
    if !value.is_finite() {
        out.push_str("null");
        return;
    }
    let value = if value == 0.0 { 0.0 } else { value };
    let _ = write!(out, "{value}");
}

fn json_bool(out: &mut String, value: bool) {
    out.push_str(if value { "true" } else { "false" });
}

fn json_opt_f64(out: &mut String, value: Option<f64>) {
    match value {
        Some(value) => json_f64(out, value),
        None => out.push_str("null"),
    }
}

fn json_opt_usize(out: &mut String, value: Option<usize>) {
    match value {
        Some(value) => {
            let _ = write!(out, "{value}");
        }
        None => out.push_str("null"),
    }
}

fn json_string_array(out: &mut String, values: &[String]) {
    out.push('[');
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        json_escape(out, value);
    }
    out.push(']');
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        let mut escaped = String::with_capacity(value.len() + 2);
        escaped.push('"');
        for ch in value.chars() {
            if ch == '"' {
                escaped.push('"');
            }
            escaped.push(ch);
        }
        escaped.push('"');
        escaped
    } else {
        value.to_owned()
    }
}

fn csv_f64(value: f64) -> String {
    if !value.is_finite() {
        "null".to_owned()
    } else if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
}

fn csv_opt_f64(value: Option<f64>) -> String {
    value.map_or_else(String::new, csv_f64)
}

fn csv_opt_u16(value: Option<u16>) -> String {
    value.map_or_else(String::new, |value| value.to_string())
}

fn csv_bool(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn push_flags_json(out: &mut String, flags: &TaProposalFlags) {
    out.push_str("{\"proposal_only\":");
    json_bool(out, flags.proposal_only);
    out.push_str(",\"requires_user_review\":");
    json_bool(out, flags.requires_user_review);
    out.push_str(",\"auto_apply\":");
    json_bool(out, flags.auto_apply);
    out.push_str(",\"hardware_gate_required\":");
    json_bool(out, flags.hardware_gate_required);
    out.push_str(",\"measured_before_after\":");
    json_bool(out, flags.measured_before_after);
    out.push_str(",\"dsp_effect_verified\":");
    json_bool(out, flags.dsp_effect_verified);
    out.push_str(",\"hardware_validated\":");
    json_bool(out, flags.hardware_validated);
    out.push_str(",\"model_label\":");
    json_escape(out, flags.model_label);
    out.push_str(",\"hypothesis_label\":");
    json_escape(out, flags.hypothesis_label);
    out.push('}');
}

fn push_rounding_json(out: &mut String, rounding: DisplayRounding) {
    let _ = write!(
        out,
        "{{\"ms_decimals\":{},\"distance_decimals\":{}}}",
        rounding.ms_decimals, rounding.distance_decimals
    );
}

fn push_raw_mapping_json(out: &mut String, mapping: &RawDelayMapping) {
    out.push_str("{\"model\":");
    json_escape(out, mapping.model.as_str());
    out.push_str(",\"model_label\":");
    json_escape(out, mapping.model_label);
    out.push_str(",\"evidence_label\":");
    json_escape(out, mapping.evidence_label);
    out.push_str(",\"mapping_note\":");
    json_escape(out, mapping.mapping_note);
    out.push_str(",\"candidate_raw\":");
    json_opt_f64(out, mapping.candidate_raw);
    out.push_str(",\"raw\":");
    match mapping.raw {
        Some(value) => {
            let _ = write!(out, "{value}");
        }
        None => out.push_str("null"),
    }
    out.push_str(",\"raw_in_transport_range\":");
    json_bool(out, mapping.raw_in_transport_range);
    out.push_str(",\"decoded_delay_ms\":");
    json_opt_f64(out, mapping.decoded_delay_ms);
    out.push_str(",\"quantization_error_ms\":");
    json_opt_f64(out, mapping.quantization_error_ms);
    out.push_str(",\"in_verified_policy_set\":");
    json_bool(out, mapping.in_verified_policy_set);
    out.push_str(",\"apply_policy_valid\":");
    json_bool(out, mapping.apply_policy_valid);
    out.push_str(",\"issues\":");
    let issues = mapping.issue_messages();
    json_string_array(out, &issues);
    out.push('}');
}

fn push_manual_semantics_json(out: &mut String, semantics: &ManualTaSemantics) {
    out.push_str("{\"electronic_delay_note\":");
    json_escape(out, semantics.electronic_delay_note);
    out.push_str(",\"acoustic_arrival_note\":");
    json_escape(out, semantics.acoustic_arrival_note);
    out.push_str(",\"crossover_group_delay_note\":");
    json_escape(out, semantics.crossover_group_delay_note);
    out.push_str(",\"distance_hypothesis_note\":");
    json_escape(out, semantics.distance_hypothesis_note);
    out.push('}');
}

fn push_manual_channel_json(out: &mut String, row: &ManualChannelDelay) {
    out.push_str("{\"channel\":");
    json_escape(out, &row.channel);
    out.push_str(",\"is_reference\":");
    json_bool(out, row.is_reference);
    out.push_str(",\"input_distance_value\":");
    json_f64(out, row.input_distance_value);
    out.push_str(",\"input_distance_unit\":");
    json_escape(out, row.input_distance_unit.as_str());
    out.push_str(",\"distance_m\":");
    json_f64(out, row.distance_m);
    out.push_str(",\"proposed_electronic_delay_seconds\":");
    json_f64(out, row.proposed_electronic_delay_seconds);
    out.push_str(",\"proposed_electronic_delay_ms\":");
    json_f64(out, row.proposed_electronic_delay_ms);
    out.push_str(",\"acoustic_arrival_offset_vs_reference_ms\":");
    json_f64(out, row.acoustic_arrival_offset_vs_reference_ms);
    out.push_str(",\"delay_cm\":");
    json_f64(out, row.delay_cm);
    out.push_str(",\"delay_inches\":");
    json_f64(out, row.delay_inches);
    out.push_str(",\"display_unit\":");
    json_escape(out, row.display_unit.as_str());
    out.push_str(",\"display_value\":");
    json_f64(out, row.display_value);
    out.push_str(",\"display_text\":");
    json_escape(out, &row.display_text);
    out.push_str(",\"rounding\":");
    push_rounding_json(out, row.rounding);
    out.push_str(",\"crossover_group_delay_included\":");
    json_bool(out, row.crossover_group_delay_included);
    out.push_str(",\"core_48k_raw\":");
    push_raw_mapping_json(out, &row.core_48k_raw);
    out.push_str(",\"dcp680_raw\":");
    push_raw_mapping_json(out, &row.dcp680_raw);
    out.push_str(",\"selected_raw\":");
    push_raw_mapping_json(out, &row.selected_raw);
    out.push_str(",\"apply_policy_valid\":");
    json_bool(out, row.apply_policy_valid);
    out.push('}');
}

/// Serialize a manual proposal to deterministic JSON (stable field order).
#[must_use]
pub fn manual_proposal_to_json(proposal: &ManualTimeAlignmentProposal) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str("\"proposal_version\":");
    json_escape(&mut out, proposal.proposal_version);
    out.push_str(",\"classification\":");
    json_escape(&mut out, proposal.classification);
    out.push_str(",\"label\":");
    json_escape(&mut out, proposal.label);
    out.push_str(",\"policy_note\":");
    json_escape(&mut out, proposal.policy_note);
    out.push_str(",\"flags\":");
    push_flags_json(&mut out, &proposal.flags);
    out.push_str(",\"model_label\":");
    json_escape(&mut out, proposal.model_label);
    out.push_str(",\"speed_of_sound_mps\":");
    json_f64(&mut out, proposal.speed_of_sound_mps);
    out.push_str(",\"speed_of_sound_formula\":");
    json_escape(&mut out, proposal.speed_of_sound_formula);
    out.push_str(",\"temperature_c\":");
    json_f64(&mut out, proposal.temperature_c);
    out.push_str(",\"distance_unit\":");
    json_escape(&mut out, proposal.distance_unit.as_str());
    out.push_str(",\"display_unit\":");
    json_escape(&mut out, proposal.display_unit.as_str());
    out.push_str(",\"rounding\":");
    push_rounding_json(&mut out, proposal.rounding);
    out.push_str(",\"display_rounding_note\":");
    json_escape(&mut out, proposal.display_rounding_note);
    out.push_str(",\"reference_mode\":");
    json_escape(&mut out, proposal.reference_mode.as_str());
    out.push_str(",\"reference_channel\":");
    json_escape(&mut out, &proposal.reference_channel);
    out.push_str(",\"reference_distance_m\":");
    json_f64(&mut out, proposal.reference_distance_m);
    out.push_str(",\"reference_tie_break_note\":");
    json_escape(&mut out, proposal.reference_tie_break_note);
    out.push_str(",\"encoding_model\":");
    json_escape(&mut out, proposal.encoding_model.as_str());
    out.push_str(",\"encoding_model_label\":");
    json_escape(&mut out, proposal.encoding_model_label);
    out.push_str(",\"verified_raw_values\":[");
    for (index, value) in proposal.verified_raw_values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(out, "{value}");
    }
    out.push(']');
    out.push_str(",\"raw_policy_note\":");
    json_escape(&mut out, proposal.raw_policy_note);
    out.push_str(",\"semantics\":");
    push_manual_semantics_json(&mut out, &proposal.semantics);
    out.push_str(",\"all_channels_apply_policy_valid\":");
    json_bool(&mut out, proposal.all_channels_apply_policy_valid);
    out.push_str(",\"warnings\":[");
    for (index, warning) in proposal.warnings.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        json_escape(&mut out, warning.as_str());
    }
    out.push(']');
    out.push_str(",\"channels\":[");
    for (index, row) in proposal.channels.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_manual_channel_json(&mut out, row);
    }
    out.push_str("]}");
    out
}

/// Serialize a manual refusal to deterministic JSON.
#[must_use]
pub fn manual_refusal_to_json(refusal: &ManualTaRefusal) -> String {
    let reasons: Vec<String> = refusal.reasons.iter().map(ToString::to_string).collect();
    let mut out = String::new();
    out.push_str("{\"refusal\":true,\"proposal_version\":");
    json_escape(&mut out, MANUAL_TA_PROPOSAL_VERSION);
    out.push_str(",\"classification\":");
    json_escape(&mut out, MANUAL_TA_CLASSIFICATION);
    out.push_str(",\"label\":");
    json_escape(&mut out, MANUAL_TA_LABEL);
    out.push_str(",\"model_label\":");
    json_escape(&mut out, MANUAL_TA_MODEL_LABEL);
    out.push_str(",\"policy_note\":");
    json_escape(&mut out, refusal.policy_note());
    out.push_str(",\"proposal_created\":");
    json_bool(&mut out, refusal.proposal_created);
    out.push_str(",\"hardware_write_attempted\":");
    json_bool(&mut out, refusal.hardware_write_attempted);
    out.push_str(",\"auto_apply\":");
    json_bool(&mut out, refusal.auto_apply);
    out.push_str(",\"reasons\":");
    json_string_array(&mut out, &reasons);
    out.push('}');
    out
}

/// Deterministic CSV of manual proposal rows (one row per channel, stable
/// column/row order).
#[must_use]
pub fn manual_proposal_to_csv(proposal: &ManualTimeAlignmentProposal) -> String {
    let mut out = String::from(
        "channel,is_reference,input_distance_value,input_distance_unit,distance_m,\
         proposed_electronic_delay_ms,acoustic_arrival_offset_vs_reference_ms,delay_cm,\
         delay_inches,display_unit,display_value,display_text,core48k_raw,\
         core48k_policy_verified,core48k_apply_policy_valid,dcp680_raw,\
         dcp680_policy_verified,dcp680_apply_policy_valid,selected_model,\
         selected_candidate_raw,selected_raw,apply_policy_valid,apply_policy_issues\n",
    );
    for row in &proposal.channels {
        let issues = row.selected_raw.issue_messages().join("; ");
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_escape(&row.channel),
            csv_bool(row.is_reference),
            csv_f64(row.input_distance_value),
            row.input_distance_unit.as_str(),
            csv_f64(row.distance_m),
            csv_f64(row.proposed_electronic_delay_ms),
            csv_f64(row.acoustic_arrival_offset_vs_reference_ms),
            csv_f64(row.delay_cm),
            csv_f64(row.delay_inches),
            row.display_unit.as_str(),
            csv_f64(row.display_value),
            csv_escape(&row.display_text),
            csv_opt_u16(row.core_48k_raw.raw),
            csv_bool(row.core_48k_raw.in_verified_policy_set),
            csv_bool(row.core_48k_raw.apply_policy_valid),
            csv_opt_u16(row.dcp680_raw.raw),
            csv_bool(row.dcp680_raw.in_verified_policy_set),
            csv_bool(row.dcp680_raw.apply_policy_valid),
            row.selected_raw.model.as_str(),
            csv_opt_f64(row.selected_raw.candidate_raw),
            csv_opt_u16(row.selected_raw.raw),
            csv_bool(row.apply_policy_valid),
            csv_escape(&issues)
        );
    }
    out
}

/// Deterministic CSV of a manual refusal's reasons.
#[must_use]
pub fn manual_refusal_to_csv(refusal: &ManualTaRefusal) -> String {
    let mut out = String::from("reason_index,reason\n");
    for (index, reason) in refusal.reasons.iter().enumerate() {
        let _ = writeln!(out, "{},{}", index, csv_escape(&reason.to_string()));
    }
    out
}

fn push_config_json(out: &mut String, config: &AutoTaConfig) {
    out.push_str("{\"min_rms\":");
    json_f64(out, config.min_rms);
    out.push_str(",\"min_snr_db\":");
    json_f64(out, config.min_snr_db);
    out.push_str(",\"min_peak_correlation\":");
    json_f64(out, config.min_peak_correlation);
    out.push_str(",\"min_peak_to_sidelobe_ratio_db\":");
    json_f64(out, config.min_peak_to_sidelobe_ratio_db);
    let _ = write!(
        out,
        ",\"peak_exclusion_radius_samples\":{},\"min_samples_per_trace\":{},\
         \"max_samples_per_trace\":{},\"max_channels\":{},\"max_repeats\":{}",
        config.peak_exclusion_radius_samples,
        config.min_samples_per_trace,
        config.max_samples_per_trace,
        config.max_channels,
        config.max_repeats
    );
    out.push_str(",\"max_repeat_spread_ms\":");
    json_f64(out, config.max_repeat_spread_ms);
    out.push_str(",\"max_sequential_drift_ms\":");
    json_f64(out, config.max_sequential_drift_ms);
    out.push_str(",\"max_latency_uncertainty_ms\":");
    json_f64(out, config.max_latency_uncertainty_ms);
    out.push_str(",\"max_lag_samples\":");
    json_opt_usize(out, config.max_lag_samples);
    let _ = write!(
        out,
        ",\"interpolation_half_width_samples\":{}",
        config.interpolation_half_width_samples
    );
    out.push_str(",\"encoding_model\":");
    json_escape(out, config.encoding_model.as_str());
    out.push_str(",\"distance_speed_of_sound_mps\":");
    json_opt_f64(out, config.distance_speed_of_sound_mps);
    out.push('}');
}

fn push_calibration_json(out: &mut String, calibration: &AutoTaCalibrationSummary) {
    out.push_str("{\"calibration_mode\":");
    json_escape(out, calibration.calibration_mode.as_str());
    out.push_str(",\"loopback_calibrated\":");
    json_bool(out, calibration.loopback_calibrated);
    out.push_str(",\"loopback_latency_ms\":");
    json_opt_f64(out, calibration.loopback_latency_ms);
    out.push_str(",\"reference_validated\":");
    json_bool(out, calibration.reference_validated);
    out.push_str(",\"common_clock_session\":");
    json_bool(out, calibration.common_clock_session);
    out.push_str(",\"sequential_capture\":");
    json_bool(out, calibration.sequential_capture);
    out.push_str(",\"sequential_drift_bound_ms\":");
    json_opt_f64(out, calibration.sequential_drift_bound_ms);
    out.push_str(",\"latency_uncertainty_ms\":");
    json_f64(out, calibration.latency_uncertainty_ms);
    out.push_str(",\"max_latency_uncertainty_ms\":");
    json_f64(out, calibration.max_latency_uncertainty_ms);
    out.push_str(",\"bluetooth_path\":");
    json_bool(out, calibration.bluetooth_path);
    out.push_str(",\"common_path_latency_cancels_in_relative_difference\":");
    json_bool(
        out,
        calibration.common_path_latency_cancels_in_relative_difference,
    );
    out.push_str(",\"absolute_latency_claimed\":");
    json_bool(out, calibration.absolute_latency_claimed);
    out.push('}');
}

fn push_reference_latency_json(out: &mut String, diagnostics: &ReferenceLatencyDiagnostics) {
    out.push_str("{\"reference_channel\":");
    json_escape(out, &diagnostics.reference_channel);
    out.push_str(",\"calibration_mode\":");
    json_escape(out, diagnostics.calibration_mode.as_str());
    out.push_str(",\"loopback_calibrated\":");
    json_bool(out, diagnostics.loopback_calibrated);
    out.push_str(",\"loopback_latency_ms\":");
    json_opt_f64(out, diagnostics.loopback_latency_ms);
    out.push_str(",\"latency_uncertainty_ms\":");
    json_f64(out, diagnostics.latency_uncertainty_ms);
    out.push_str(",\"max_latency_uncertainty_ms\":");
    json_f64(out, diagnostics.max_latency_uncertainty_ms);
    out.push_str(",\"common_clock_session\":");
    json_bool(out, diagnostics.common_clock_session);
    out.push_str(",\"sequential_capture\":");
    json_bool(out, diagnostics.sequential_capture);
    out.push_str(",\"sequential_drift_bound_ms\":");
    json_opt_f64(out, diagnostics.sequential_drift_bound_ms);
    out.push_str(",\"bluetooth_path\":");
    json_bool(out, diagnostics.bluetooth_path);
    out.push_str(",\"bluetooth_requires_loopback_calibration\":");
    json_bool(out, diagnostics.bluetooth_requires_loopback_calibration);
    out.push_str(",\"absolute_latency_claimed\":");
    json_bool(out, diagnostics.absolute_latency_claimed);
    out.push_str(",\"note\":");
    json_escape(out, diagnostics.note);
    out.push('}');
}

fn push_common_timebase_json(out: &mut String, assumption: &CommonTimebaseAssumption) {
    out.push_str("{\"sample_rate_hz\":");
    json_f64(out, assumption.sample_rate_hz);
    out.push_str(",\"reference_channel\":");
    json_escape(out, &assumption.reference_channel);
    out.push_str(",\"common_clock_session\":");
    json_bool(out, assumption.common_clock_session);
    out.push_str(",\"calibration_mode\":");
    json_escape(out, assumption.calibration_mode.as_str());
    out.push_str(",\"absolute_latency_claimed\":");
    json_bool(out, assumption.absolute_latency_claimed);
    out.push_str(",\"note\":");
    json_escape(out, assumption.note);
    out.push('}');
}

fn push_trace_diagnostics_array_json(
    out: &mut String,
    diagnostics: &[super::AcousticTraceDiagnostics],
) {
    out.push('[');
    for (index, trace) in diagnostics.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"channel\":");
        json_escape(out, &trace.channel);
        let _ = write!(
            out,
            ",\"repeat_index\":{},\"sample_rate_hz\":",
            trace.repeat_index
        );
        json_f64(out, trace.sample_rate_hz);
        out.push_str(",\"rms\":");
        json_f64(out, trace.rms);
        out.push_str(",\"peak_abs\":");
        json_f64(out, trace.peak_abs);
        out.push_str(",\"estimated_snr_db\":");
        json_opt_f64(out, trace.estimated_snr_db);
        out.push_str(",\"declared_snr_db\":");
        json_opt_f64(out, trace.declared_snr_db);
        out.push_str(",\"effective_snr_db\":");
        json_opt_f64(out, trace.effective_snr_db);
        out.push_str(",\"from_measurement_block\":");
        json_bool(out, trace.from_measurement_block);
        out.push('}');
    }
    out.push(']');
}

fn push_repeat_estimates_json(out: &mut String, repeats: &[super::AcousticRepeatEstimate]) {
    out.push('[');
    for (index, repeat) in repeats.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"repeat_index\":{},\"lag_samples\":",
            repeat.repeat_index
        );
        json_f64(out, repeat.lag_samples);
        out.push_str(",\"delay_ms\":");
        json_f64(out, repeat.delay_ms);
        out.push_str(",\"peak_correlation_abs\":");
        json_f64(out, repeat.peak_correlation_abs);
        out.push_str(",\"peak_correlation_signed\":");
        json_f64(out, repeat.peak_correlation_signed);
        out.push_str(",\"peak_to_sidelobe_ratio_db\":");
        json_opt_f64(out, repeat.peak_to_sidelobe_ratio_db);
        out.push_str(",\"second_peak_correlation_abs\":");
        json_f64(out, repeat.second_peak_correlation_abs);
        out.push_str(",\"second_peak_lag_samples\":");
        json_opt_f64(out, repeat.second_peak_lag_samples);
        out.push_str(",\"second_peak_separation_samples\":");
        json_opt_f64(out, repeat.second_peak_separation_samples);
        out.push_str(",\"peak_at_search_boundary\":");
        json_bool(out, repeat.peak_at_search_boundary);
        out.push_str(",\"reference_estimated_snr_db\":");
        json_opt_f64(out, repeat.reference_estimated_snr_db);
        out.push_str(",\"channel_estimated_snr_db\":");
        json_opt_f64(out, repeat.channel_estimated_snr_db);
        out.push_str(",\"reference_declared_snr_db\":");
        json_opt_f64(out, repeat.reference_declared_snr_db);
        out.push_str(",\"channel_declared_snr_db\":");
        json_opt_f64(out, repeat.channel_declared_snr_db);
        out.push_str(",\"reference_effective_snr_db\":");
        json_opt_f64(out, repeat.reference_effective_snr_db);
        out.push_str(",\"channel_effective_snr_db\":");
        json_opt_f64(out, repeat.channel_effective_snr_db);
        out.push_str(",\"reference_rms\":");
        json_f64(out, repeat.reference_rms);
        out.push_str(",\"channel_rms\":");
        json_f64(out, repeat.channel_rms);
        out.push_str(",\"reference_peak_abs\":");
        json_f64(out, repeat.reference_peak_abs);
        out.push_str(",\"channel_peak_abs\":");
        json_f64(out, repeat.channel_peak_abs);
        out.push_str(",\"reference_from_measurement_block\":");
        json_bool(out, repeat.reference_from_measurement_block);
        out.push_str(",\"channel_from_measurement_block\":");
        json_bool(out, repeat.channel_from_measurement_block);
        out.push('}');
    }
    out.push(']');
}

fn push_confidence_json(out: &mut String, confidence: &super::AcousticConfidenceMetrics) {
    let _ = write!(
        out,
        "{{\"repeat_count\":{},\"mean_delay_ms\":",
        confidence.repeat_count
    );
    json_f64(out, confidence.mean_delay_ms);
    out.push_str(",\"min_repeat_delay_ms\":");
    json_f64(out, confidence.min_repeat_delay_ms);
    out.push_str(",\"max_repeat_delay_ms\":");
    json_f64(out, confidence.max_repeat_delay_ms);
    out.push_str(",\"repeat_spread_ms\":");
    json_f64(out, confidence.repeat_spread_ms);
    out.push_str(",\"repeat_std_dev_ms\":");
    json_f64(out, confidence.repeat_std_dev_ms);
    out.push_str(",\"min_peak_correlation_abs\":");
    json_f64(out, confidence.min_peak_correlation_abs);
    out.push_str(",\"max_peak_correlation_abs\":");
    json_f64(out, confidence.max_peak_correlation_abs);
    out.push_str(",\"mean_peak_correlation_abs\":");
    json_f64(out, confidence.mean_peak_correlation_abs);
    out.push_str(",\"worst_peak_to_sidelobe_ratio_db\":");
    json_opt_f64(out, confidence.worst_peak_to_sidelobe_ratio_db);
    out.push_str(",\"mean_peak_to_sidelobe_ratio_db\":");
    json_opt_f64(out, confidence.mean_peak_to_sidelobe_ratio_db);
    out.push_str(",\"min_reference_effective_snr_db\":");
    json_opt_f64(out, confidence.min_reference_effective_snr_db);
    out.push_str(",\"min_channel_effective_snr_db\":");
    json_opt_f64(out, confidence.min_channel_effective_snr_db);
    out.push_str(",\"quality_label\":");
    json_escape(out, confidence.quality_label);
    out.push_str(",\"repeats\":");
    push_repeat_estimates_json(out, &confidence.repeats);
    out.push('}');
}

fn push_auto_ta_channel_json(out: &mut String, row: &AutoTaChannelProposal) {
    out.push_str("{\"channel\":");
    json_escape(out, &row.channel);
    out.push_str(",\"is_reference\":");
    json_bool(out, row.is_reference);
    let _ = write!(out, ",\"repeat_count\":{}", row.repeat_count);
    out.push_str(",\"estimated_relative_delay_ms\":");
    json_f64(out, row.estimated_relative_delay_ms);
    out.push_str(",\"proposed_electronic_delay_ms\":");
    json_f64(out, row.proposed_electronic_delay_ms);
    out.push_str(",\"acoustic_arrival_offset_vs_reference_ms\":");
    json_f64(out, row.acoustic_arrival_offset_vs_reference_ms);
    out.push_str(",\"equivalent_distance_m\":");
    json_opt_f64(out, row.equivalent_distance_m);
    out.push_str(",\"crossover_group_delay_separated\":");
    json_bool(out, row.crossover_group_delay_separated);
    out.push_str(",\"confidence\":");
    match &row.confidence {
        Some(confidence) => push_confidence_json(out, confidence),
        None => out.push_str("null"),
    }
    out.push_str(",\"ambiguity_diagnostics\":");
    match &row.ambiguity_diagnostics {
        Some(ambiguity) => {
            out.push_str("{\"min_peak_correlation_abs\":");
            json_f64(out, ambiguity.min_peak_correlation_abs);
            out.push_str(",\"min_required_peak_correlation\":");
            json_f64(out, ambiguity.min_required_peak_correlation);
            out.push_str(",\"worst_peak_to_sidelobe_ratio_db\":");
            json_opt_f64(out, ambiguity.worst_peak_to_sidelobe_ratio_db);
            out.push_str(",\"min_required_peak_to_sidelobe_ratio_db\":");
            json_f64(out, ambiguity.min_required_peak_to_sidelobe_ratio_db);
            out.push_str(",\"conclusive\":");
            json_bool(out, ambiguity.conclusive);
            out.push('}');
        }
        None => out.push_str("null"),
    }
    out.push_str(",\"drift_diagnostics\":{\"sequential_capture\":");
    json_bool(out, row.drift_diagnostics.sequential_capture);
    out.push_str(",\"sequential_drift_bound_ms\":");
    json_opt_f64(out, row.drift_diagnostics.sequential_drift_bound_ms);
    out.push_str(",\"measured_repeat_spread_ms\":");
    json_f64(out, row.drift_diagnostics.measured_repeat_spread_ms);
    out.push_str(",\"max_repeat_spread_ms\":");
    json_f64(out, row.drift_diagnostics.max_repeat_spread_ms);
    out.push_str(",\"drift_within_bound\":");
    json_bool(out, row.drift_diagnostics.drift_within_bound);
    out.push('}');
    out.push_str(",\"reference_latency\":");
    push_reference_latency_json(out, &row.reference_latency);
    out.push_str(",\"trace_diagnostics\":");
    push_trace_diagnostics_array_json(out, &row.trace_diagnostics);
    out.push_str(",\"core_48k_raw\":");
    push_raw_mapping_json(out, &row.core_48k_raw);
    out.push_str(",\"dcp680_raw\":");
    push_raw_mapping_json(out, &row.dcp680_raw);
    out.push_str(",\"selected_raw\":");
    push_raw_mapping_json(out, &row.selected_raw);
    out.push_str(",\"apply_policy_valid\":");
    json_bool(out, row.apply_policy_valid);
    out.push('}');
}

/// Serialize an acoustic proposal to deterministic JSON (stable field order).
#[must_use]
pub fn auto_ta_proposal_to_json(proposal: &AutoTaProposal) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str("\"proposal_version\":");
    json_escape(&mut out, proposal.proposal_version);
    out.push_str(",\"classification\":");
    json_escape(&mut out, proposal.classification);
    out.push_str(",\"label\":");
    json_escape(&mut out, proposal.label);
    out.push_str(",\"policy_note\":");
    json_escape(&mut out, proposal.policy_note);
    out.push_str(",\"flags\":");
    push_flags_json(&mut out, &proposal.flags);
    out.push_str(",\"model_label\":");
    json_escape(&mut out, proposal.model_label);
    out.push_str(",\"hypothesis_label\":");
    json_escape(&mut out, proposal.hypothesis_label);
    out.push_str(",\"measurement_context_note\":");
    json_escape(&mut out, proposal.measurement_context_note);
    out.push_str(",\"algorithm_note\":");
    json_escape(&mut out, proposal.algorithm_note);
    out.push_str(",\"interpolation_note\":");
    json_escape(&mut out, proposal.interpolation_note);
    out.push_str(",\"sample_rate_hz\":");
    json_f64(&mut out, proposal.sample_rate_hz);
    out.push_str(",\"reference_channel\":");
    json_escape(&mut out, &proposal.reference_channel);
    out.push_str(",\"common_timebase_assumption\":");
    push_common_timebase_json(&mut out, &proposal.common_timebase_assumption);
    out.push_str(",\"calibration\":");
    push_calibration_json(&mut out, &proposal.calibration);
    out.push_str(",\"reference_latency\":");
    push_reference_latency_json(&mut out, &proposal.reference_latency);
    out.push_str(",\"config\":");
    push_config_json(&mut out, &proposal.config);
    out.push_str(",\"encoding_model\":");
    json_escape(&mut out, proposal.encoding_model.as_str());
    out.push_str(",\"encoding_model_label\":");
    json_escape(&mut out, proposal.encoding_model_label);
    out.push_str(",\"verified_raw_values\":[");
    for (index, value) in proposal.verified_raw_values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(out, "{value}");
    }
    out.push(']');
    out.push_str(",\"raw_policy_note\":");
    json_escape(&mut out, proposal.raw_policy_note);
    out.push_str(",\"semantics_note\":");
    json_escape(&mut out, proposal.semantics_note);
    out.push_str(",\"equivalent_distance_note\":");
    json_escape(&mut out, proposal.equivalent_distance_note);
    out.push_str(",\"all_channels_apply_policy_valid\":");
    json_bool(&mut out, proposal.all_channels_apply_policy_valid);
    out.push_str(",\"warnings\":[");
    for (index, warning) in proposal.warnings.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        json_escape(&mut out, warning.as_str());
    }
    out.push(']');
    out.push_str(",\"channels\":[");
    for (index, row) in proposal.channels.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_auto_ta_channel_json(&mut out, row);
    }
    out.push_str("]}");
    out
}

/// Serialize an acoustic refusal to deterministic JSON.
#[must_use]
pub fn auto_ta_refusal_to_json(refusal: &AutoTaRefusal) -> String {
    let reasons: Vec<String> = refusal.reasons.iter().map(ToString::to_string).collect();
    let mut out = String::new();
    out.push_str("{\"refusal\":true,\"proposal_version\":");
    json_escape(&mut out, AUTO_TA_PROPOSAL_VERSION);
    out.push_str(",\"classification\":");
    json_escape(&mut out, AUTO_TA_CLASSIFICATION);
    out.push_str(",\"label\":");
    json_escape(&mut out, AUTO_TA_LABEL);
    out.push_str(",\"model_label\":");
    json_escape(&mut out, AUTO_TA_MODEL_LABEL);
    out.push_str(",\"policy_note\":");
    json_escape(&mut out, refusal.policy_note());
    out.push_str(",\"proposal_created\":");
    json_bool(&mut out, refusal.proposal_created);
    out.push_str(",\"hardware_write_attempted\":");
    json_bool(&mut out, refusal.hardware_write_attempted);
    out.push_str(",\"auto_apply\":");
    json_bool(&mut out, refusal.auto_apply);
    out.push_str(",\"reasons\":");
    json_string_array(&mut out, &reasons);
    out.push('}');
    out
}

/// Deterministic CSV of acoustic proposal rows (one row per channel, stable
/// column/row order).
#[must_use]
pub fn auto_ta_proposal_to_csv(proposal: &AutoTaProposal) -> String {
    let mut out = String::from(
        "channel,is_reference,repeat_count,estimated_relative_delay_ms,\
         proposed_electronic_delay_ms,acoustic_arrival_offset_vs_reference_ms,\
         equivalent_distance_m,repeat_spread_ms,min_peak_correlation_abs,\
         worst_peak_to_sidelobe_ratio_db,min_effective_channel_snr_db,\
         calibration_mode,loopback_calibrated,latency_uncertainty_ms,\
         drift_within_bound,selected_model,selected_candidate_raw,selected_raw,\
         apply_policy_valid,apply_policy_issues\n",
    );
    for row in &proposal.channels {
        let spread = row
            .confidence
            .as_ref()
            .map_or_else(String::new, |confidence| {
                csv_f64(confidence.repeat_spread_ms)
            });
        let min_peak = row
            .confidence
            .as_ref()
            .map_or_else(String::new, |confidence| {
                csv_f64(confidence.min_peak_correlation_abs)
            });
        let worst_ratio = row
            .confidence
            .as_ref()
            .map_or_else(String::new, |confidence| {
                csv_opt_f64(confidence.worst_peak_to_sidelobe_ratio_db)
            });
        let min_snr = row
            .confidence
            .as_ref()
            .map_or_else(String::new, |confidence| {
                csv_opt_f64(confidence.min_channel_effective_snr_db)
            });
        let issues = row.selected_raw.issue_messages().join("; ");
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_escape(&row.channel),
            csv_bool(row.is_reference),
            row.repeat_count,
            csv_f64(row.estimated_relative_delay_ms),
            csv_f64(row.proposed_electronic_delay_ms),
            csv_f64(row.acoustic_arrival_offset_vs_reference_ms),
            csv_opt_f64(row.equivalent_distance_m),
            spread,
            min_peak,
            worst_ratio,
            min_snr,
            row.reference_latency.calibration_mode.as_str(),
            csv_bool(row.reference_latency.loopback_calibrated),
            csv_f64(row.reference_latency.latency_uncertainty_ms),
            csv_bool(row.drift_diagnostics.drift_within_bound),
            row.selected_raw.model.as_str(),
            csv_opt_f64(row.selected_raw.candidate_raw),
            csv_opt_u16(row.selected_raw.raw),
            csv_bool(row.apply_policy_valid),
            csv_escape(&issues)
        );
    }
    out
}

/// Deterministic CSV of per-repeat acoustic diagnostics (non-reference
/// channels have one row per repeat; reference rows have no correlation
/// repeats).
#[must_use]
pub fn auto_ta_repeat_diagnostics_to_csv(proposal: &AutoTaProposal) -> String {
    let mut out = String::from(
        "channel,repeat_index,lag_samples,delay_ms,peak_correlation_abs,\
         peak_correlation_signed,peak_to_sidelobe_ratio_db,second_peak_lag_samples,\
         second_peak_separation_samples,second_peak_correlation_abs,\
         reference_rms,channel_rms,reference_peak_abs,channel_peak_abs,\
         reference_estimated_snr_db,channel_estimated_snr_db,\
         reference_declared_snr_db,channel_declared_snr_db,peak_at_search_boundary,\
         reference_from_measurement_block,channel_from_measurement_block\n",
    );
    for row in &proposal.channels {
        let Some(confidence) = &row.confidence else {
            continue;
        };
        for repeat in &confidence.repeats {
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                csv_escape(&row.channel),
                repeat.repeat_index,
                csv_f64(repeat.lag_samples),
                csv_f64(repeat.delay_ms),
                csv_f64(repeat.peak_correlation_abs),
                csv_f64(repeat.peak_correlation_signed),
                csv_opt_f64(repeat.peak_to_sidelobe_ratio_db),
                csv_opt_f64(repeat.second_peak_lag_samples),
                csv_opt_f64(repeat.second_peak_separation_samples),
                csv_f64(repeat.second_peak_correlation_abs),
                csv_f64(repeat.reference_rms),
                csv_f64(repeat.channel_rms),
                csv_f64(repeat.reference_peak_abs),
                csv_f64(repeat.channel_peak_abs),
                csv_opt_f64(repeat.reference_estimated_snr_db),
                csv_opt_f64(repeat.channel_estimated_snr_db),
                csv_opt_f64(repeat.reference_declared_snr_db),
                csv_opt_f64(repeat.channel_declared_snr_db),
                csv_bool(repeat.peak_at_search_boundary),
                csv_bool(repeat.reference_from_measurement_block),
                csv_bool(repeat.channel_from_measurement_block)
            );
        }
    }
    out
}

/// Deterministic CSV of an acoustic refusal's reasons.
#[must_use]
pub fn auto_ta_refusal_to_csv(refusal: &AutoTaRefusal) -> String {
    let mut out = String::from("reason_index,reason\n");
    for (index, reason) in refusal.reasons.iter().enumerate() {
        let _ = writeln!(out, "{},{}", index, csv_escape(&reason.to_string()));
    }
    out
}
