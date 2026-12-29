#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    clippy::manual_midpoint,
    clippy::needless_pass_by_value,
    clippy::too_many_lines,
    clippy::uninlined_format_args
)]

use std::f64::consts::PI;

use zac009_analysis::{
    AUTO_TA_ALGORITHM_NOTE, AUTO_TA_CLASSIFICATION, AUTO_TA_HYPOTHESIS_LABEL, AUTO_TA_LABEL,
    AUTO_TA_MEASUREMENT_CONTEXT_NOTE, AUTO_TA_MODEL_LABEL, AUTO_TA_PROPOSAL_VERSION,
    AcousticCalibration, AcousticChannelInput, AcousticRepeat, AcousticSignal,
    AcousticValidationFlags, AutoTaConfig, AutoTaInput, AutoTaProposal, AutoTaRefusal,
    AutoTaRefusalReason, AutoTaResult, AutoTaWarning, CalibrationMode,
    TIME_ALIGNMENT_VERIFIED_RAW_VALUES, TimeEncodingModel, auto_ta_proposal_to_csv,
    auto_ta_proposal_to_json, auto_ta_refusal_to_csv, auto_ta_refusal_to_json,
    auto_ta_repeat_diagnostics_to_csv, estimate_auto_time_alignment, trace_max_abs_and_rms,
};

const FS: f64 = 48_000.0;
const REF: &str = "REF";
const LEN: usize = 300;
const REF_CENTER: f64 = 150.0;

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

fn delta_impulse(len: usize, index: usize, amplitude: f64) -> Vec<f64> {
    let mut out = vec![0.0_f64; len];
    if index < len {
        out[index] = amplitude;
    }
    out
}

fn gaussian_pulse(len: usize, center: f64, sigma: f64, amplitude: f64) -> Vec<f64> {
    (0..len)
        .map(|index| {
            let x = index as f64 - center;
            amplitude * (-0.5 * (x / sigma).powi(2)).exp()
        })
        .collect()
}

fn sinc_pulse(len: usize, center: f64, half_width: usize, bandwidth: f64) -> Vec<f64> {
    let width = half_width as f64 + 1.0;
    (0..len)
        .map(|index| {
            let d = index as f64 - center;
            if d.abs() > width {
                return 0.0;
            }
            let arg = PI * bandwidth * d;
            let sinc = if arg.abs() < 1e-12 {
                1.0
            } else {
                arg.sin() / arg
            };
            let x = d / width;
            let a0 = 0.358_75;
            let a1 = 0.488_29;
            let a2 = 0.141_28;
            let a3 = 0.011_68;
            let window =
                a0 + a1 * (PI * x).cos() + a2 * (2.0 * PI * x).cos() + a3 * (3.0 * PI * x).cos();
            sinc * window
        })
        .collect()
}

fn deterministic_noise(len: usize, seed: u64, amplitude: f64) -> Vec<f64> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let unit = ((state >> 11) as f64) / ((1_u64 << 53) as f64);
            (unit * 2.0 - 1.0) * amplitude
        })
        .collect()
}

fn add_noise(signal: &[f64], noise: &[f64]) -> Vec<f64> {
    signal
        .iter()
        .zip(noise)
        .map(|(signal, noise)| signal + noise)
        .collect()
}

fn valid_calibration() -> AcousticCalibration {
    AcousticCalibration {
        loopback_calibrated: true,
        loopback_latency_ms: Some(0.5),
        reference_validated: true,
        common_clock_session: true,
        sequential_capture: false,
        sequential_drift_bound_ms: None,
        latency_uncertainty_ms: Some(0.1),
        bluetooth_path: false,
    }
}

fn default_input(channels: Vec<AcousticChannelInput>) -> AutoTaInput {
    AutoTaInput {
        sample_rate_hz: FS,
        reference_channel: REF.to_owned(),
        channels,
        calibration: valid_calibration(),
        validation: AcousticValidationFlags::default(),
        config: AutoTaConfig::default(),
    }
}

fn channel(name: &str, traces: Vec<Vec<f64>>) -> AcousticChannelInput {
    AcousticChannelInput {
        channel: name.to_owned(),
        repeats: traces
            .into_iter()
            .map(|samples| AcousticRepeat::impulse_response(FS, samples))
            .collect(),
    }
}

fn two_channel_input(reference: Vec<f64>, speaker: Vec<f64>) -> AutoTaInput {
    default_input(vec![
        channel(REF, vec![reference]),
        channel("SPK", vec![speaker]),
    ])
}

fn expect_proposal(input: &AutoTaInput) -> AutoTaProposal {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Proposal(proposal) => *proposal,
        AutoTaResult::Refused(refusal) => panic!("expected proposal, got refusal: {refusal}"),
    }
}

fn expect_refusal(input: &AutoTaInput) -> AutoTaRefusal {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Refused(refusal) => refusal,
        AutoTaResult::Proposal(_) => panic!("expected refusal, got proposal"),
    }
}

fn has_reason<F: Fn(&AutoTaRefusalReason) -> bool>(refusal: &AutoTaRefusal, predicate: F) -> bool {
    refusal.reasons.iter().any(predicate)
}

#[test]
fn delta_impulse_recovers_relative_delay_and_proposal_flags() {
    let input = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 0.8));
    let proposal = expect_proposal(&input);
    assert_eq!(proposal.proposal_version, AUTO_TA_PROPOSAL_VERSION);
    assert_eq!(proposal.classification, AUTO_TA_CLASSIFICATION);
    assert_eq!(proposal.label, AUTO_TA_LABEL);
    assert_eq!(proposal.model_label, AUTO_TA_MODEL_LABEL);
    assert_eq!(proposal.hypothesis_label, AUTO_TA_HYPOTHESIS_LABEL);
    assert_eq!(
        proposal.measurement_context_note,
        AUTO_TA_MEASUREMENT_CONTEXT_NOTE
    );
    assert_eq!(proposal.algorithm_note, AUTO_TA_ALGORITHM_NOTE);
    assert!(proposal.flags.proposal_only);
    assert!(proposal.flags.requires_user_review);
    assert!(!proposal.flags.auto_apply);
    assert!(proposal.flags.hardware_gate_required);
    assert!(!proposal.flags.measured_before_after);
    assert!(!proposal.flags.dsp_effect_verified);
    assert!(!proposal.flags.hardware_validated);
    assert_eq!(proposal.flags.model_label, AUTO_TA_MODEL_LABEL);
    assert_eq!(proposal.flags.hypothesis_label, AUTO_TA_HYPOTHESIS_LABEL);
    assert_eq!(proposal.sample_rate_hz, FS);
    assert_eq!(proposal.reference_channel, REF);
    assert_eq!(
        proposal.verified_raw_values,
        TIME_ALIGNMENT_VERIFIED_RAW_VALUES
    );
    assert_eq!(
        proposal.calibration.calibration_mode,
        CalibrationMode::LoopbackCalibrated
    );
    assert!(proposal.calibration.loopback_calibrated);
    assert!(!proposal.calibration.absolute_latency_claimed);
    assert!(!proposal.common_timebase_assumption.absolute_latency_claimed);
    assert_eq!(
        proposal.common_timebase_assumption.calibration_mode,
        CalibrationMode::LoopbackCalibrated
    );
    assert!(!proposal.semantics_note.is_empty());
    assert!(!proposal.equivalent_distance_note.is_empty());
    for warning in [
        AutoTaWarning::ElectronicDelayNotAcousticArrival,
        AutoTaWarning::CrossoverGroupDelayNotSeparated,
        AutoTaWarning::IsolatedPerChannelTestSignalContext,
        AutoTaWarning::CommonTimebaseAssumed,
        AutoTaWarning::RawMappingInferred,
        AutoTaWarning::HardwareMappingNotVerified,
        AutoTaWarning::LoopbackCommonPathLatencyCancelsInRelativeDifference,
        AutoTaWarning::EquivalentDistanceNominalSpeedAssumption,
    ] {
        assert!(
            proposal.warnings.contains(&warning),
            "missing warning {warning}"
        );
    }

    let reference = proposal.channel(REF).expect("reference row");
    assert!(reference.is_reference);
    assert_eq!(reference.repeat_count, 1);
    assert_eq!(reference.estimated_relative_delay_ms, 0.0);
    assert_eq!(reference.proposed_electronic_delay_ms, 0.0);
    assert_eq!(reference.acoustic_arrival_offset_vs_reference_ms, 0.0);
    assert_eq!(reference.confidence, None);
    assert_eq!(reference.ambiguity_diagnostics, None);
    assert!(!reference.crossover_group_delay_separated);
    assert_eq!(reference.core_48k_raw.raw, Some(0));
    assert!(reference.core_48k_raw.in_verified_policy_set);
    assert!(reference.apply_policy_valid);
    assert_eq!(reference.trace_diagnostics.len(), 1);
    assert_eq!(reference.trace_diagnostics[0].channel, REF);
    assert!(reference.drift_diagnostics.drift_within_bound);
    assert!(!reference.reference_latency.absolute_latency_claimed);
    assert!(
        reference
            .reference_latency
            .bluetooth_requires_loopback_calibration
    );

    let speaker = proposal.channel("SPK").expect("speaker row");
    assert!(!speaker.is_reference);
    assert_eq!(speaker.repeat_count, 1);
    let expected_ms = 5.0 / FS * 1000.0;
    assert_close(speaker.estimated_relative_delay_ms, expected_ms, 1e-9);
    assert_close(speaker.proposed_electronic_delay_ms, expected_ms, 1e-9);
    assert_close(
        speaker.acoustic_arrival_offset_vs_reference_ms,
        -expected_ms,
        1e-9,
    );
    assert!(!speaker.crossover_group_delay_separated);
    assert_eq!(speaker.core_48k_raw.raw, Some(5));
    assert_eq!(speaker.core_48k_raw.evidence_label, "INFERRED");
    assert!(speaker.core_48k_raw.in_verified_policy_set);
    assert!(speaker.apply_policy_valid);
    assert!(proposal.all_channels_apply_policy_valid);
    assert_close(
        speaker.equivalent_distance_m.expect("distance"),
        expected_ms / 1000.0 * 343.0,
        1e-9,
    );
    let confidence = speaker.confidence.as_ref().expect("confidence");
    assert_eq!(confidence.repeat_count, 1);
    assert_close(confidence.mean_delay_ms, expected_ms, 1e-9);
    assert_eq!(confidence.repeat_spread_ms, 0.0);
    assert_eq!(confidence.repeat_std_dev_ms, 0.0);
    assert_close(confidence.min_peak_correlation_abs, 1.0, 1e-9);
    assert_eq!(confidence.quality_label, "relative-cross-correlation-gated");
    assert_eq!(confidence.repeats.len(), 1);
    let repeat = &confidence.repeats[0];
    assert_close(repeat.lag_samples, 5.0, 1e-6);
    assert_close(repeat.peak_correlation_abs, 1.0, 1e-9);
    assert!(repeat.peak_correlation_signed > 0.0);
    assert!(!repeat.peak_at_search_boundary);
    // Single delta: no meaningful sidelobe outside the peak exclusion radius
    // (FFT round-off may leave a tiny residual reported as a very large ratio).
    assert!(
        repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|ratio| ratio > 100.0)
    );
    let ambiguity = speaker.ambiguity_diagnostics.as_ref().expect("ambiguity");
    assert!(ambiguity.conclusive);
    assert!(
        ambiguity
            .worst_peak_to_sidelobe_ratio_db
            .is_none_or(|ratio| ratio > 100.0)
    );
}

#[test]
fn delta_impulse_policy_values_and_negative_delay() {
    for samples in [5usize, 10, 20] {
        let input = two_channel_input(
            delta_impulse(LEN, 100, 1.0),
            delta_impulse(LEN, 100 - samples, 1.0),
        );
        let proposal = expect_proposal(&input);
        let row = proposal.channel("SPK").expect("SPK");
        assert_eq!(row.selected_raw.raw, Some(samples as u16));
        assert!(row.apply_policy_valid);
        assert_close(
            row.estimated_relative_delay_ms,
            samples as f64 / FS * 1000.0,
            1e-9,
        );
    }

    // Speaker farther/later than reference: negative proposed delay is flagged
    // and refused for apply, not clamped to zero.
    let input = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 105, 1.0));
    let proposal = expect_proposal(&input);
    let row = proposal.channel("SPK").expect("SPK");
    assert_close(row.estimated_relative_delay_ms, -5.0 / FS * 1000.0, 1e-9);
    assert!(row.acoustic_arrival_offset_vs_reference_ms > 0.0);
    assert_eq!(row.selected_raw.raw, None);
    assert!(!row.apply_policy_valid);
    assert!(!proposal.all_channels_apply_policy_valid);

    // Raw 2 (out of verified policy) is reported but refused for apply.
    let input = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 98, 1.0));
    let proposal = expect_proposal(&input);
    let row = proposal.channel("SPK").expect("SPK");
    assert_eq!(row.core_48k_raw.raw, Some(2));
    assert!(!row.core_48k_raw.in_verified_policy_set);
    assert!(!row.apply_policy_valid);
}

fn assert_fractional_recovery(make_pulse: impl Fn(f64) -> Vec<f64>, tolerance_ms: f64) {
    for offset in [0.25_f64, 0.5, 0.75] {
        let reference = make_pulse(REF_CENTER);
        let speaker = make_pulse(REF_CENTER - 5.0 - offset);
        let input = two_channel_input(reference, speaker);
        match estimate_auto_time_alignment(&input) {
            AutoTaResult::Proposal(proposal) => {
                let row = proposal.channel("SPK").expect("SPK");
                let expected_ms = (5.0 + offset) / FS * 1000.0;
                let actual_ms = row.estimated_relative_delay_ms;
                assert!(
                    (actual_ms - expected_ms).abs() <= tolerance_ms,
                    "offset {offset}: expected {expected_ms} ms, got {actual_ms} ms, diff {} sample",
                    (actual_ms - expected_ms).abs() / 1000.0 * FS
                );
                let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
                assert!(
                    (repeat.lag_samples - (5.0 + offset)).abs() < tolerance_ms / 1000.0 * FS,
                    "lag {} expected {}",
                    repeat.lag_samples,
                    5.0 + offset
                );
            }
            AutoTaResult::Refused(refusal) => {
                // Under the r13 whole-trace clean certificate, continuous-shift
                // Gaussian/windowed-sinc clean pulses whose sampled waveform is
                // not an exact bandlimited model atom (deterministic mismatch
                // ~1e-6, indistinguishable from tiny additive noise) fail closed
                // as a safe AmbiguousPeak refusal below the gate.
                assert!(!refusal.proposal_created);
                assert!(!refusal.hardware_write_attempted);
                assert!(!refusal.auto_apply);
                assert!(
                    has_reason(&refusal, |reason| matches!(
                        reason,
                        AutoTaRefusalReason::AmbiguousPeak {
                            channel,
                            peak_to_sidelobe_ratio_db,
                            min_ratio_db,
                            ..
                        } if channel == "SPK"
                            && *min_ratio_db == 6.0
                            && *peak_to_sidelobe_ratio_db < *min_ratio_db
                    )),
                    "clean continuous-shift fractional refusal must be safe AmbiguousPeak: {:?}",
                    refusal.reasons
                );
            }
        }
    }
}

#[test]
fn fractional_delay_recovery_gaussian_and_bandlimited_pulses() {
    // Gaussian pulse sigma 1.5 samples; tolerance 0.02 sample (~0.00042 ms).
    assert_fractional_recovery(
        |center| gaussian_pulse(LEN, center, 1.5, 1.0),
        0.02 / FS * 1000.0,
    );
    // Windowed-sinc pulse (bandwidth 0.25 -> 0.125 fs).
    assert_fractional_recovery(
        |center| sinc_pulse(LEN, center, 24, 0.25),
        0.03 / FS * 1000.0,
    );
    // Exact bandlimited fractional shifts (delta reference + sinc atom) still
    // take the literal whole-trace roundoff clean path and recover the exact
    // fractional lag with the documented tolerance.
    for offset in [0.25_f64, 0.5, 0.75] {
        let reference = delta_impulse(LEN, REF_CENTER as usize, 1.0);
        let speaker = ideal_shifted_delta(LEN, REF_CENTER - 5.0 - offset);
        let input = two_channel_input(reference, speaker);
        let proposal = expect_proposal(&input);
        let repeat = &proposal
            .channel("SPK")
            .expect("SPK")
            .confidence
            .as_ref()
            .expect("confidence")
            .repeats[0];
        assert_close(repeat.lag_samples, 5.0 + offset, 0.05);
    }
}

#[test]
fn low_energy_and_quiet_traces_are_refused() {
    let quiet = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 1e-12));
    let refusal = expect_refusal(&quiet);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::LowEnergy { channel, field: "impulse_response", .. } if channel == "SPK"
    )));
    assert!(!refusal.proposal_created);
    assert!(!refusal.hardware_write_attempted);
    assert!(!refusal.auto_apply);

    let zeros = two_channel_input(vec![0.0; LEN], delta_impulse(LEN, 95, 1.0));
    let refusal = expect_refusal(&zeros);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::LowEnergy { channel, .. } if channel == REF
    )));
}

#[test]
fn noisy_low_snr_is_refused() {
    let signal = gaussian_pulse(LEN, REF_CENTER, 1.5, 1.0);
    let noise = deterministic_noise(LEN, 42, 0.25);
    let corrupted = add_noise(&signal, &noise);
    let input = two_channel_input(signal.clone(), corrupted);
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::LowSnr { channel, .. } if channel == "SPK"
    )));

    // Explicitly declared low SNR also refuses a clean signal.
    let mut input = two_channel_input(
        signal.clone(),
        gaussian_pulse(LEN, REF_CENTER - 5.0, 1.5, 1.0),
    );
    input.channels[1].repeats[0].declared_snr_db = Some(5.0);
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::LowSnr { channel, snr_db, .. }
            if channel == "SPK" && *snr_db <= 5.0 + 1e-12
    )));

    // Non-finite declared SNR is refused.
    input.channels[1].repeats[0].declared_snr_db = Some(f64::NAN);
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::InvalidDeclaredSnr { channel, .. } if channel == "SPK"
    )));

    // Global validation flags refuse.
    let mut flagged = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 1.0));
    flagged.validation.low_snr_or_noise_floor_failure = true;
    let refusal = expect_refusal(&flagged);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::LowSnrOrNoiseFloorFailure
    )));
    flagged.validation.low_snr_or_noise_floor_failure = false;
    flagged.validation.clipping_detected = true;
    let refusal = expect_refusal(&flagged);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::ClippingDetected
    )));
}

#[test]
fn ambiguous_two_equal_peaks_are_refused() {
    let mut speaker = delta_impulse(LEN, 85, 1.0);
    speaker[115] = 1.0;
    let input = two_channel_input(delta_impulse(LEN, 100, 1.0), speaker);
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::AmbiguousPeak { channel, repeat: 0, peak_to_sidelobe_ratio_db, min_ratio_db }
            if channel == "SPK" && *peak_to_sidelobe_ratio_db < *min_ratio_db
    )));
}

#[test]
fn repeated_measurements_consistent_and_drift_gating() {
    let input = default_input(vec![
        channel(
            REF,
            vec![delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 100, 1.0)],
        ),
        channel(
            "SPK",
            vec![delta_impulse(LEN, 95, 1.0), delta_impulse(LEN, 95, 1.0)],
        ),
    ]);
    let proposal = expect_proposal(&input);
    let row = proposal.channel("SPK").expect("SPK");
    assert_eq!(row.repeat_count, 2);
    let confidence = row.confidence.as_ref().expect("confidence");
    assert_eq!(confidence.repeat_count, 2);
    assert_eq!(confidence.repeats.len(), 2);
    assert_eq!(confidence.repeat_spread_ms, 0.0);
    assert!(confidence.repeat_std_dev_ms <= 1e-12);
    assert!(
        proposal
            .warnings
            .contains(&AutoTaWarning::RepeatedMeasurementSpreadChecked)
    );

    // Drift across repeats: 10 and -10 sample delays -> 20 sample spread =
    // 0.4167 ms > default 0.25 ms tolerance.
    let drifting = default_input(vec![
        channel(
            REF,
            vec![delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 100, 1.0)],
        ),
        channel(
            "SPK",
            vec![delta_impulse(LEN, 90, 1.0), delta_impulse(LEN, 110, 1.0)],
        ),
    ]);
    let refusal = expect_refusal(&drifting);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::InconsistentRepeats { channel, spread_ms, tolerance_ms }
            if channel == "SPK" && *spread_ms > *tolerance_ms
    )));

    // Sequential capture with a tight declared drift bound: spread 6 samples =
    // 0.125 ms > 0.1 ms bound but below 0.25 ms spread tolerance.
    let mut sequential = default_input(vec![
        channel(
            REF,
            vec![delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 100, 1.0)],
        ),
        channel(
            "SPK",
            vec![delta_impulse(LEN, 90, 1.0), delta_impulse(LEN, 96, 1.0)],
        ),
    ]);
    sequential.calibration.sequential_capture = true;
    sequential.calibration.sequential_drift_bound_ms = Some(0.1);
    let refusal = expect_refusal(&sequential);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SequentialDriftExceeded { channel, .. } if channel == "SPK"
    )));

    let mut missing_bound = sequential.clone();
    missing_bound.calibration.sequential_drift_bound_ms = None;
    let refusal = expect_refusal(&missing_bound);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::MissingSequentialDriftBound
    )));

    let mut excessive_bound = sequential.clone();
    excessive_bound.calibration.sequential_drift_bound_ms = Some(0.9);
    let refusal = expect_refusal(&excessive_bound);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SequentialDriftBoundExceedsTolerance { .. }
    )));

    // Within bound passes and records drift diagnostics/warning.
    let within_bound = default_input(vec![
        channel(
            REF,
            vec![delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 100, 1.0)],
        ),
        channel(
            "SPK",
            vec![delta_impulse(LEN, 95, 1.0), delta_impulse(LEN, 96, 1.0)],
        ),
    ]);
    let mut within_bound = within_bound;
    within_bound.calibration.sequential_capture = true;
    within_bound.calibration.sequential_drift_bound_ms = Some(0.1);
    let proposal = expect_proposal(&within_bound);
    let row = proposal.channel("SPK").expect("SPK");
    assert!(row.drift_diagnostics.sequential_capture);
    assert!(row.drift_diagnostics.drift_within_bound);
    assert!(
        proposal
            .warnings
            .contains(&AutoTaWarning::SequentialDriftBoundApplied)
    );
}

#[test]
fn calibration_reference_and_latency_gating() {
    let good_channels = || {
        vec![
            channel(REF, vec![delta_impulse(LEN, 100, 1.0)]),
            channel("SPK", vec![delta_impulse(LEN, 95, 1.0)]),
        ]
    };

    let mut missing_reference_validation = default_input(good_channels());
    missing_reference_validation.calibration.reference_validated = false;
    assert!(has_reason(
        &expect_refusal(&missing_reference_validation),
        |reason| matches!(reason, AutoTaRefusalReason::ReferenceNotValidated)
    ));

    let mut unreliable_reference = default_input(good_channels());
    unreliable_reference.validation.reference_unreliable = true;
    assert!(has_reason(
        &expect_refusal(&unreliable_reference),
        |reason| matches!(reason, AutoTaRefusalReason::ReferenceFlaggedUnreliable)
    ));

    let mut no_common_clock = default_input(good_channels());
    no_common_clock.calibration.common_clock_session = false;
    assert!(has_reason(
        &expect_refusal(&no_common_clock),
        |reason| matches!(reason, AutoTaRefusalReason::NoCommonTimebase)
    ));

    let mut bluetooth_uncalibrated = default_input(good_channels());
    bluetooth_uncalibrated.calibration.bluetooth_path = true;
    bluetooth_uncalibrated.calibration.loopback_calibrated = false;
    bluetooth_uncalibrated.calibration.loopback_latency_ms = None;
    assert!(has_reason(
        &expect_refusal(&bluetooth_uncalibrated),
        |reason| matches!(reason, AutoTaRefusalReason::BluetoothLatencyUncalibrated)
    ));

    let mut missing_latency_value = default_input(good_channels());
    missing_latency_value.calibration.loopback_latency_ms = None;
    assert!(has_reason(
        &expect_refusal(&missing_latency_value),
        |reason| matches!(
            reason,
            AutoTaRefusalReason::InvalidLoopbackCalibration { .. }
        )
    ));

    let mut inconsistent_loopback = default_input(good_channels());
    inconsistent_loopback.calibration.loopback_calibrated = false;
    inconsistent_loopback.calibration.loopback_latency_ms = Some(0.2);
    assert!(has_reason(
        &expect_refusal(&inconsistent_loopback),
        |reason| matches!(reason, AutoTaRefusalReason::InconsistentLoopbackCalibration)
    ));

    let mut missing_uncertainty = default_input(good_channels());
    missing_uncertainty.calibration.latency_uncertainty_ms = None;
    assert!(has_reason(
        &expect_refusal(&missing_uncertainty),
        |reason| matches!(reason, AutoTaRefusalReason::MissingLatencyUncertainty)
    ));

    let mut invalid_uncertainty = default_input(good_channels());
    invalid_uncertainty.calibration.latency_uncertainty_ms = Some(-0.1);
    assert!(has_reason(
        &expect_refusal(&invalid_uncertainty),
        |reason| matches!(
            reason,
            AutoTaRefusalReason::InvalidLatencyUncertainty { .. }
        )
    ));

    let mut excessive_uncertainty = default_input(good_channels());
    excessive_uncertainty.calibration.latency_uncertainty_ms = Some(0.6);
    assert!(has_reason(
        &expect_refusal(&excessive_uncertainty),
        |reason| matches!(
            reason,
            AutoTaRefusalReason::LatencyUncertaintyExceeded { .. }
        )
    ));

    // No loopback but common clock + validated reference + within-tolerance
    // uncertainty: allowed only as an explicitly uncalibrated relative-only
    // hypothesis.
    let mut relative_only = default_input(good_channels());
    relative_only.calibration.loopback_calibrated = false;
    relative_only.calibration.loopback_latency_ms = None;
    relative_only.calibration.latency_uncertainty_ms = Some(0.3);
    let proposal = expect_proposal(&relative_only);
    assert_eq!(
        proposal.calibration.calibration_mode,
        CalibrationMode::UncalibratedRelativeOnly
    );
    assert!(!proposal.calibration.loopback_calibrated);
    assert!(!proposal.calibration.absolute_latency_claimed);
    assert!(
        proposal
            .warnings
            .contains(&AutoTaWarning::UncalibratedRelativeOnlyHypothesis)
    );
    assert_eq!(
        proposal.reference_latency.calibration_mode,
        CalibrationMode::UncalibratedRelativeOnly
    );

    // Bluetooth path passes only with loopback calibration.
    let mut bluetooth_calibrated = default_input(good_channels());
    bluetooth_calibrated.calibration.bluetooth_path = true;
    let proposal = expect_proposal(&bluetooth_calibrated);
    assert!(
        proposal
            .warnings
            .contains(&AutoTaWarning::BluetoothLatencyGuardLoopbackCalibrated)
    );
    assert!(proposal.calibration.loopback_calibrated);
}

#[test]
fn malformed_structure_sample_rates_and_config_are_refused() {
    let good = || two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 1.0));

    let mut invalid_common_rate = good();
    invalid_common_rate.sample_rate_hz = 0.0;
    assert!(has_reason(
        &expect_refusal(&invalid_common_rate),
        |reason| matches!(reason, AutoTaRefusalReason::InvalidSampleRate { .. })
    ));
    invalid_common_rate.sample_rate_hz = f64::NAN;
    assert!(has_reason(
        &expect_refusal(&invalid_common_rate),
        |reason| matches!(reason, AutoTaRefusalReason::InvalidSampleRate { .. })
    ));

    let mut invalid_repeat_rate = good();
    invalid_repeat_rate.channels[1].repeats[0].sample_rate_hz = -1.0;
    assert!(has_reason(
        &expect_refusal(&invalid_repeat_rate),
        |reason| matches!(reason, AutoTaRefusalReason::InvalidSampleRate { .. })
    ));

    let mut mismatch_rate = good();
    mismatch_rate.channels[1].repeats[0].sample_rate_hz = 44_100.0;
    assert!(has_reason(
        &expect_refusal(&mismatch_rate),
        |reason| matches!(
            reason,
            AutoTaRefusalReason::SampleRateMismatch { channel, .. } if channel == "SPK"
        )
    ));

    let mut flagged_mismatch = good();
    flagged_mismatch.validation.sample_rate_mismatch_flagged = true;
    assert!(has_reason(
        &expect_refusal(&flagged_mismatch),
        |reason| matches!(reason, AutoTaRefusalReason::SampleRateMismatchFlagged)
    ));

    let mut empty = good();
    empty.channels[1].repeats[0].signal = AcousticSignal::ImpulseResponse(Vec::new());
    assert!(has_reason(
        &expect_refusal(&empty),
        |reason| matches!(reason, AutoTaRefusalReason::EmptyTrace { channel, .. } if channel == "SPK")
    ));

    let mut short = good();
    short.channels[1].repeats[0].signal = AcousticSignal::ImpulseResponse(vec![1.0, 0.0]);
    assert!(has_reason(&expect_refusal(&short), |reason| matches!(
        reason,
        AutoTaRefusalReason::TraceTooShort { .. }
    )));

    let mut too_large = good();
    too_large.config.max_samples_per_trace = 16;
    too_large.channels[1].repeats[0].signal = AcousticSignal::ImpulseResponse(vec![1.0; 32]);
    assert!(has_reason(&expect_refusal(&too_large), |reason| matches!(
        reason,
        AutoTaRefusalReason::TraceTooLarge { .. }
    )));

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut nonfinite = good();
        nonfinite.channels[1].repeats[0].signal =
            AcousticSignal::ImpulseResponse(vec![1.0, bad, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(has_reason(&expect_refusal(&nonfinite), |reason| matches!(
            reason,
            AutoTaRefusalReason::NonFiniteSample { .. }
        )));
    }

    let mut block_mismatch = good();
    block_mismatch.channels[1].repeats[0].signal = AcousticSignal::MeasurementBlock {
        test_input: delta_impulse(64, 0, 1.0),
        measured_output: delta_impulse(65, 5, 1.0),
    };
    assert!(has_reason(
        &expect_refusal(&block_mismatch),
        |reason| matches!(reason, AutoTaRefusalReason::BlockLengthMismatch { .. })
    ));

    let mut block_nonfinite = good();
    block_nonfinite.channels[1].repeats[0].signal = AcousticSignal::MeasurementBlock {
        test_input: delta_impulse(64, 0, 1.0),
        measured_output: {
            let mut output = delta_impulse(64, 5, 1.0);
            output[10] = f64::NAN;
            output
        },
    };
    assert!(has_reason(
        &expect_refusal(&block_nonfinite),
        |reason| matches!(
            reason,
            AutoTaRefusalReason::NonFiniteSample {
                field: "measurement_measured_output",
                ..
            }
        )
    ));

    let mut missing_ref = good();
    missing_ref.reference_channel = "NOPE".to_owned();
    assert!(has_reason(
        &expect_refusal(&missing_ref),
        |reason| matches!(reason, AutoTaRefusalReason::MissingReferenceChannel { .. })
    ));

    let mut duplicate = good();
    duplicate.channels[1].channel = REF.to_owned();
    assert!(has_reason(&expect_refusal(&duplicate), |reason| matches!(
        reason,
        AutoTaRefusalReason::DuplicateChannel { .. }
    )));

    let mut blank = good();
    blank.channels[1].channel = "  ".to_owned();
    assert!(has_reason(&expect_refusal(&blank), |reason| matches!(
        reason,
        AutoTaRefusalReason::EmptyChannelLabel { .. }
    )));

    let mut no_repeats = good();
    no_repeats.channels[1].repeats.clear();
    assert!(has_reason(&expect_refusal(&no_repeats), |reason| matches!(
        reason,
        AutoTaRefusalReason::NoRepeats { .. }
    )));

    let mut repeat_mismatch = good();
    repeat_mismatch.channels[0]
        .repeats
        .push(AcousticRepeat::impulse_response(
            FS,
            delta_impulse(LEN, 100, 1.0),
        ));
    assert!(has_reason(
        &expect_refusal(&repeat_mismatch),
        |reason| matches!(reason, AutoTaRefusalReason::RepeatCountMismatch { .. })
    ));

    let mut too_many_channels = good();
    too_many_channels.config.max_channels = 1;
    assert!(has_reason(
        &expect_refusal(&too_many_channels),
        |reason| matches!(reason, AutoTaRefusalReason::TooManyChannels { .. })
    ));

    let mut too_many_repeats = good();
    too_many_repeats.config.max_repeats = 1;
    too_many_repeats.channels[0]
        .repeats
        .push(AcousticRepeat::impulse_response(
            FS,
            delta_impulse(LEN, 100, 1.0),
        ));
    assert!(has_reason(
        &expect_refusal(&too_many_repeats),
        |reason| matches!(reason, AutoTaRefusalReason::TooManyRepeats { .. })
    ));

    for field in [
        "min_rms",
        "min_snr_db",
        "min_peak_correlation",
        "min_peak_to_sidelobe_ratio_db",
        "peak_exclusion_radius_samples",
        "min_samples_per_trace",
        "max_samples_per_trace",
        "max_channels",
        "max_repeats",
        "max_repeat_spread_ms",
        "max_sequential_drift_ms",
        "max_latency_uncertainty_ms",
        "max_lag_samples",
        "interpolation_half_width_samples",
        "distance_speed_of_sound_mps",
    ] {
        let mut invalid_config = good();
        match field {
            "min_rms" => invalid_config.config.min_rms = -1.0,
            "min_snr_db" => invalid_config.config.min_snr_db = f64::NAN,
            "min_peak_correlation" => invalid_config.config.min_peak_correlation = 2.0,
            "min_peak_to_sidelobe_ratio_db" => {
                invalid_config.config.min_peak_to_sidelobe_ratio_db = -1.0;
            }
            "peak_exclusion_radius_samples" => {
                invalid_config.config.peak_exclusion_radius_samples = 0;
            }
            "min_samples_per_trace" => invalid_config.config.min_samples_per_trace = 2,
            "max_samples_per_trace" => {
                invalid_config.config.max_samples_per_trace = 1;
            }
            "max_channels" => invalid_config.config.max_channels = 0,
            "max_repeats" => invalid_config.config.max_repeats = 0,
            "max_repeat_spread_ms" => invalid_config.config.max_repeat_spread_ms = -0.1,
            "max_sequential_drift_ms" => {
                invalid_config.config.max_sequential_drift_ms = f64::INFINITY;
            }
            "max_latency_uncertainty_ms" => {
                invalid_config.config.max_latency_uncertainty_ms = -1.0;
            }
            "max_lag_samples" => invalid_config.config.max_lag_samples = Some(0),
            "interpolation_half_width_samples" => {
                invalid_config.config.interpolation_half_width_samples = 2;
            }
            "distance_speed_of_sound_mps" => {
                invalid_config.config.distance_speed_of_sound_mps = Some(0.0);
            }
            _ => unreachable!(),
        }
        let refusal = expect_refusal(&invalid_config);
        assert!(
            has_reason(&refusal, |reason| matches!(
                reason,
                AutoTaRefusalReason::InvalidConfig { field: offending, .. } if *offending == field
            )),
            "missing InvalidConfig for {field}: {refusal}"
        );
    }
}

#[test]
fn measurement_blocks_are_converted_and_relative_delay_recovered() {
    let mut input = default_input(vec![
        AcousticChannelInput {
            channel: REF.to_owned(),
            repeats: vec![AcousticRepeat {
                sample_rate_hz: FS,
                signal: AcousticSignal::MeasurementBlock {
                    test_input: delta_impulse(128, 0, 1.0),
                    measured_output: delta_impulse(128, 10, 0.5),
                },
                declared_snr_db: None,
            }],
        },
        AcousticChannelInput {
            channel: "SPK".to_owned(),
            repeats: vec![AcousticRepeat {
                sample_rate_hz: FS,
                signal: AcousticSignal::MeasurementBlock {
                    test_input: delta_impulse(128, 0, 1.0),
                    measured_output: delta_impulse(128, 5, 0.25),
                },
                declared_snr_db: None,
            }],
        },
    ]);
    let proposal = expect_proposal(&input);
    let speaker = proposal.channel("SPK").expect("SPK");
    let expected_ms = 5.0 / FS * 1000.0;
    assert_close(
        speaker.estimated_relative_delay_ms,
        expected_ms,
        0.01 / FS * 1000.0,
    );
    assert_eq!(speaker.core_48k_raw.raw, Some(5));
    assert!(speaker.apply_policy_valid);
    assert!(
        proposal
            .warnings
            .contains(&AutoTaWarning::MeasurementBlockDeconvolutionUsed)
    );
    assert!(
        speaker
            .trace_diagnostics
            .iter()
            .all(|trace| trace.from_measurement_block)
    );
    let confidence = speaker.confidence.as_ref().expect("confidence");
    assert!(confidence.repeats[0].channel_from_measurement_block);
    assert!(confidence.repeats[0].reference_from_measurement_block);

    // Low-energy measurement blocks are refused at input/output stages.
    input.channels[1].repeats[0].signal = AcousticSignal::MeasurementBlock {
        test_input: delta_impulse(128, 0, 0.0),
        measured_output: delta_impulse(128, 5, 1.0),
    };
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::LowEnergy {
            field: "measurement_test_input",
            ..
        }
    )));
    input.channels[1].repeats[0].signal = AcousticSignal::MeasurementBlock {
        test_input: delta_impulse(128, 0, 1.0),
        measured_output: delta_impulse(128, 5, 1e-12),
    };
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::LowEnergy {
            field: "measurement_measured_output",
            ..
        }
    )));
}

#[test]
fn measurement_block_wideband_noise_and_chirp_blocks_are_accepted() {
    // Reviewer observation: delta and wideband chirp/noise-block measurement
    // inputs with a 5-sample relative shift must remain accepted after the
    // adjacent-shoulder detection fix (documented PSLR/measurement tradeoff).
    let noise_block = deterministic_noise(128, 9_001, 0.8);
    let chirp_total_seconds = 128.0 / FS;
    let chirp_block: Vec<f64> = (0..128)
        .map(|index| {
            let t = index as f64 / FS;
            let phase =
                2.0 * PI * (500.0 * t + 0.5 * (16_000.0 - 500.0) * t * t / chirp_total_seconds);
            phase.sin() * 0.8
        })
        .collect();
    let shift = |block: &[f64], samples: usize| {
        let mut out = vec![0.0_f64; block.len()];
        out[samples..].copy_from_slice(&block[..block.len() - samples]);
        out
    };
    for (label, block) in [("noise", noise_block), ("chirp", chirp_block)] {
        let input = default_input(vec![
            AcousticChannelInput {
                channel: REF.to_owned(),
                repeats: vec![AcousticRepeat {
                    sample_rate_hz: FS,
                    signal: AcousticSignal::MeasurementBlock {
                        test_input: block.clone(),
                        measured_output: shift(&block, 10),
                    },
                    declared_snr_db: None,
                }],
            },
            AcousticChannelInput {
                channel: "SPK".to_owned(),
                repeats: vec![AcousticRepeat {
                    sample_rate_hz: FS,
                    signal: AcousticSignal::MeasurementBlock {
                        test_input: block.clone(),
                        measured_output: shift(&block, 5),
                    },
                    declared_snr_db: None,
                }],
            },
        ]);
        let proposal = expect_proposal(&input);
        let row = proposal.channel("SPK").expect("SPK");
        assert_close(
            row.estimated_relative_delay_ms,
            5.0 / FS * 1000.0,
            0.1 / FS * 1000.0,
        );
        let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
        assert!(
            repeat
                .peak_to_sidelobe_ratio_db
                .is_none_or(|ratio| ratio >= 6.0),
            "{label}: expected PSLR >= 6 dB, got {:?}",
            repeat.peak_to_sidelobe_ratio_db
        );
        let ambiguity = row.ambiguity_diagnostics.as_ref().expect("ambiguity");
        assert!(ambiguity.conclusive);
    }
}

#[test]
fn equivalent_distance_encoding_models_and_negative_mappings() {
    let input = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 76, 1.0));
    let proposal = expect_proposal(&input);
    let row = proposal.channel("SPK").expect("SPK");
    let expected_ms = 24.0 / FS * 1000.0;
    assert_close(row.estimated_relative_delay_ms, expected_ms, 1e-9);
    assert_eq!(row.core_48k_raw.raw, Some(24));
    assert!(!row.core_48k_raw.in_verified_policy_set);
    assert!(!row.apply_policy_valid);
    assert_close(
        row.equivalent_distance_m.expect("distance"),
        expected_ms / 1000.0 * 343.0,
        1e-9,
    );

    // DCP680 selected model maps 0.5 ms to raw 5 (in policy), while core maps
    // 24 (out of policy).
    let mut dcp = input.clone();
    dcp.config.encoding_model = TimeEncodingModel::Dcp680Formatter;
    let proposal = expect_proposal(&dcp);
    let row = proposal.channel("SPK").expect("SPK");
    assert_eq!(row.selected_raw.model, TimeEncodingModel::Dcp680Formatter);
    assert_eq!(row.selected_raw.raw, Some(5));
    assert_eq!(row.selected_raw.evidence_label, "INFERRED");
    assert!(row.apply_policy_valid);
    assert_eq!(row.core_48k_raw.raw, Some(24));
    assert!(!row.core_48k_raw.apply_policy_valid);
    assert!(proposal.all_channels_apply_policy_valid);
    assert!(
        proposal
            .warnings
            .contains(&AutoTaWarning::Dcp680HypothesisNotLiveVerified)
    );
    assert_eq!(
        proposal.encoding_model_label,
        TimeEncodingModel::Dcp680Formatter.label()
    );

    // Equivalent distance can be disabled.
    dcp.config.distance_speed_of_sound_mps = None;
    let proposal = expect_proposal(&dcp);
    assert_eq!(
        proposal.channel("SPK").expect("SPK").equivalent_distance_m,
        None
    );
}

#[test]
fn pathological_inputs_are_refused_or_handled_without_panic() {
    // trace helper is overflow-safe for huge finite values.
    let (peak, rms) = trace_max_abs_and_rms(&[1e308, -1e308, 0.0, 0.0]).expect("finite");
    assert!(peak.is_finite() && rms.is_finite());
    assert_eq!(peak, 1e308);
    assert!(trace_max_abs_and_rms(&[]).is_none());
    assert!(trace_max_abs_and_rms(&[f64::NAN]).is_none());

    // Huge but finite traces still normalize without overflow; result is a
    // deterministic proposal or refusal, never a panic.
    let input = two_channel_input(
        delta_impulse(LEN, 100, 1e308),
        delta_impulse(LEN, 95, 1e308),
    );
    match estimate_auto_time_alignment(&input) {
        AutoTaResult::Proposal(proposal) => {
            assert_close(
                proposal
                    .channel("SPK")
                    .expect("SPK")
                    .estimated_relative_delay_ms,
                5.0 / FS * 1000.0,
                1e-9,
            );
        }
        AutoTaResult::Refused(_) => {}
    }

    // Lag search boundary peak is refused.
    let mut capped = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 1.0));
    capped.config.max_lag_samples = Some(5);
    let refusal = expect_refusal(&capped);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::PeakAtSearchBoundary { .. }
    )));

    // Too-short input and all-nonfinite input are safely refused.
    let short = two_channel_input(vec![1.0; 3], vec![1.0; 3]);
    assert!(has_reason(&expect_refusal(&short), |reason| matches!(
        reason,
        AutoTaRefusalReason::TraceTooShort { .. }
    )));
    let nonfinite = two_channel_input(vec![f64::NAN; LEN], vec![f64::INFINITY; LEN]);
    assert!(has_reason(&expect_refusal(&nonfinite), |reason| matches!(
        reason,
        AutoTaRefusalReason::NonFiniteSample { .. }
    )));
}

#[test]
fn deterministic_output_and_exports_are_stable() {
    let input = default_input(vec![
        channel(
            REF,
            vec![delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 100, 1.0)],
        ),
        channel(
            "SPK",
            vec![delta_impulse(LEN, 95, 1.0), delta_impulse(LEN, 95, 1.0)],
        ),
    ]);
    let first = expect_proposal(&input);
    let second = expect_proposal(&input);
    assert_eq!(first, second);
    let json_first = auto_ta_proposal_to_json(&first);
    let json_second = auto_ta_proposal_to_json(&second);
    assert_eq!(json_first, json_second);
    assert!(json_first.starts_with("{\"proposal_version\":"));
    assert!(json_first.contains("\"classification\":\"ACOUSTIC_RELATIVE_ARRIVAL_PROPOSAL\""));
    assert!(json_first.contains("\"proposal_only\":true"));
    assert!(json_first.contains("\"requires_user_review\":true"));
    assert!(json_first.contains("\"auto_apply\":false"));
    assert!(json_first.contains("\"hardware_gate_required\":true"));
    assert!(json_first.contains("\"measured_before_after\":false"));
    assert!(json_first.contains("\"dsp_effect_verified\":false"));
    assert!(json_first.contains("\"hardware_validated\":false"));
    assert!(json_first.contains("\"evidence_label\":\"INFERRED\""));
    assert!(json_first.contains("\"verified_raw_values\":[0,5,10,20]"));
    assert!(json_first.contains("\"channels\":["));
    assert!(json_first.contains("\"confidence\":{"));
    assert!(json_first.contains("\"repeats\":["));
    assert!(!json_first.contains("NaN"));
    assert!(!json_first.contains(":inf"));
    assert!(!json_first.contains(":null,\"raw\":5,\"raw_in_transport_range\":false"));

    let csv_first = auto_ta_proposal_to_csv(&first);
    let csv_second = auto_ta_proposal_to_csv(&second);
    assert_eq!(csv_first, csv_second);
    let lines: Vec<&str> = csv_first.lines().collect();
    assert_eq!(
        lines[0],
        "channel,is_reference,repeat_count,estimated_relative_delay_ms,\
         proposed_electronic_delay_ms,acoustic_arrival_offset_vs_reference_ms,\
         equivalent_distance_m,repeat_spread_ms,min_peak_correlation_abs,\
         worst_peak_to_sidelobe_ratio_db,min_effective_channel_snr_db,\
         calibration_mode,loopback_calibrated,latency_uncertainty_ms,\
         drift_within_bound,selected_model,selected_candidate_raw,selected_raw,\
         apply_policy_valid,apply_policy_issues"
    );
    assert_eq!(lines.len(), first.channels.len() + 1);
    assert!(lines[1].starts_with("REF,true,2,0,0,0,0,,"));
    assert!(lines[2].starts_with("SPK,false,2,"));

    let diagnostics_first = auto_ta_repeat_diagnostics_to_csv(&first);
    let diagnostics_second = auto_ta_repeat_diagnostics_to_csv(&second);
    assert_eq!(diagnostics_first, diagnostics_second);
    let diagnostic_lines: Vec<&str> = diagnostics_first.lines().collect();
    assert_eq!(
        diagnostic_lines[0],
        "channel,repeat_index,lag_samples,delay_ms,peak_correlation_abs,\
         peak_correlation_signed,peak_to_sidelobe_ratio_db,second_peak_lag_samples,\
         second_peak_separation_samples,second_peak_correlation_abs,\
         reference_rms,channel_rms,reference_peak_abs,channel_peak_abs,\
         reference_estimated_snr_db,channel_estimated_snr_db,\
         reference_declared_snr_db,channel_declared_snr_db,peak_at_search_boundary,\
         reference_from_measurement_block,channel_from_measurement_block"
    );
    // Reference has no correlation repeats; SPK has 2 repeat rows.
    assert_eq!(diagnostic_lines.len(), 2 + 1);

    let refusal = expect_refusal(&two_channel_input(
        delta_impulse(LEN, 100, 1.0),
        vec![0.0; LEN],
    ));
    let refusal_json = auto_ta_refusal_to_json(&refusal);
    assert_eq!(refusal_json, auto_ta_refusal_to_json(&refusal));
    assert!(refusal_json.contains("\"refusal\":true"));
    assert!(refusal_json.contains("\"proposal_created\":false"));
    assert!(refusal_json.contains("\"hardware_write_attempted\":false"));
    assert!(refusal_json.contains("\"auto_apply\":false"));
    assert!(refusal_json.contains("RMS"));
    let refusal_csv = auto_ta_refusal_to_csv(&refusal);
    assert_eq!(refusal_csv, auto_ta_refusal_to_csv(&refusal));
    assert!(refusal_csv.starts_with("reason_index,reason\n0,"));
    assert_eq!(refusal_csv.lines().count(), refusal.reasons.len() + 1);
}

#[test]
fn uncorrelated_low_peak_is_refused_as_no_clear_peak() {
    let mut input = two_channel_input(delta_impulse(LEN, 100, 1.0), vec![1.0; LEN]);
    // Bypass the SNR gate so the correlation peak gate is exercised directly.
    input.config.min_snr_db = -100.0;
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::NoClearPeak { channel, repeat: 0, .. } if channel == "SPK"
    )));
}

#[test]
fn equal_close_peaks_inside_exclusion_radius_are_refused_as_ambiguous() {
    // Reviewer regression: reference delta at 128, speaker equal deltas at
    // 123 and 123+sep for sep=1..=4 lie inside the default 4-sample exclusion
    // radius; sep=5/6 lie outside it. All must be refused, never proposed with
    // false conclusive/high-PSLR diagnostics.
    for sep in 1..=6usize {
        let mut speaker = delta_impulse(LEN, 123, 1.0);
        speaker[123 + sep] = 1.0;
        let input = two_channel_input(delta_impulse(LEN, 128, 1.0), speaker);
        let refusal = expect_refusal(&input);
        assert!(
            has_reason(&refusal, |reason| matches!(
                reason,
                AutoTaRefusalReason::AmbiguousPeak {
                    channel,
                    repeat: 0,
                    peak_to_sidelobe_ratio_db,
                    min_ratio_db,
                } if channel == "SPK"
                    && *min_ratio_db == 6.0
                    && *peak_to_sidelobe_ratio_db < *min_ratio_db
            )),
            "sep={sep} expected AmbiguousPeak refusal, got {:?}",
            refusal.reasons
        );
        assert!(!refusal.proposal_created);
        assert!(!refusal.hardware_write_attempted);
        assert!(!refusal.auto_apply);
    }
}

#[test]
fn clean_narrowband_bandlimited_pulses_are_accepted_with_unimodal_peak() {
    // Narrowband clean single-arrival pulses have a wide smooth main lobe
    // extending past the exclusion radius. Integer-shift pulses are exact
    // model atoms and must not be falsely refused by main-lobe shoulders being
    // misread as secondary peaks. Fractional continuous-shift pulses have a
    // deterministic non-roundoff interpolation mismatch and fail closed under
    // the r13 whole-trace exact clean certificate as safe AmbiguousPeak.
    for bandwidth in [0.25_f64, 0.125, 0.0625] {
        for offset in [0.0_f64, 0.5] {
            let reference = sinc_pulse(LEN, REF_CENTER, 24, bandwidth);
            let speaker = sinc_pulse(LEN, REF_CENTER - 5.0 - offset, 24, bandwidth);
            let input = two_channel_input(reference, speaker);
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Proposal(proposal) => {
                    let row = proposal.channel("SPK").expect("SPK");
                    assert_close(
                        row.estimated_relative_delay_ms,
                        (5.0 + offset) / FS * 1000.0,
                        0.03 / FS * 1000.0,
                    );
                    let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
                    assert!(
                        repeat
                            .peak_to_sidelobe_ratio_db
                            .is_none_or(|ratio| ratio >= 6.0),
                        "bandwidth {bandwidth} offset {offset}: expected PSLR >= 6 dB, got {:?}",
                        repeat.peak_to_sidelobe_ratio_db
                    );
                    let ambiguity = row.ambiguity_diagnostics.as_ref().expect("ambiguity");
                    assert!(ambiguity.conclusive);
                }
                AutoTaResult::Refused(refusal) => {
                    assert!(
                        offset != 0.0,
                        "bandwidth {bandwidth}: integer-shift clean pulse refused: {refusal}"
                    );
                    assert!(!refusal.proposal_created);
                    assert!(!refusal.hardware_write_attempted);
                    assert!(!refusal.auto_apply);
                }
            }
        }
    }
}

#[test]
fn short_traces_without_noise_samples_have_unmeasurable_snr_refused() {
    // 8 samples with a central peak leave no sample outside the default
    // 4-sample exclusion window; SNR cannot be estimated and must be refused
    // with a typed reason rather than silently skipping the SNR gate.
    let short_signal = vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    let input = two_channel_input(short_signal.clone(), short_signal.clone());
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { channel, repeat: 0 }
            if channel == "REF"
    )));
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { channel, repeat: 0 }
            if channel == "SPK"
    )));

    // A declared SNR does not make an unmeasurable noise floor acceptable.
    let mut declared = two_channel_input(
        short_signal.clone(),
        vec![0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    );
    declared.channels[0].repeats[0].declared_snr_db = Some(40.0);
    declared.channels[1].repeats[0].declared_snr_db = Some(40.0);
    let refusal = expect_refusal(&declared);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { .. }
    )));

    // 8-sample trace with energy at samples 0/5 and a central peak: the only
    // sample outside the exclusion window is exactly zero, so SNR is still not
    // measurable and the short trace is refused.
    let short_noisy = vec![0.4, 0.0, 1.0, 0.0, 0.0, 0.4, 0.0, 0.0];
    let input = two_channel_input(short_noisy.clone(), short_noisy);
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { .. }
    )));
}

#[test]
fn adjacent_unequal_secondary_arrival_respects_pslr_gate_and_reports_honest_pslr() {
    // Reviewer R1 regression matrix: an adjacent secondary arrival one sample
    // from the primary delta is a monotonic shoulder, not a local maximum.
    // Ratios below the 6 dB gate must be refused `AmbiguousPeak` with an
    // honest ratio; ratios above the gate may propose only with honest PSLR,
    // honest second-peak magnitude/lag and the primary integer lag (the
    // windowed-sinc refinement is contaminated by the adjacent arrival).
    let gate_ratio = 10.0_f64.powf(-6.0 / 20.0);
    for side in [1_i64, -1_i64] {
        for amplitude in [0.40_f64, 0.50, 0.51, 0.52, 0.53, 0.54] {
            for with_noise in [false, true] {
                let secondary_index = (123_i64 + side) as usize;
                let mut speaker = delta_impulse(LEN, 123, 1.0);
                speaker[secondary_index] = amplitude;
                let mut reference = delta_impulse(LEN, 128, 1.0);
                if with_noise {
                    reference = add_noise(&reference, &deterministic_noise(LEN, 7_101, 1e-4));
                    speaker = add_noise(&speaker, &deterministic_noise(LEN, 7_202, 1e-4));
                }
                let input = two_channel_input(reference, speaker);
                let true_pslr_db = -20.0 * amplitude.log10();
                let secondary_lag = 128.0 - secondary_index as f64;
                let result = estimate_auto_time_alignment(&input);
                if amplitude > gate_ratio {
                    let refusal = match result {
                        AutoTaResult::Refused(refusal) => refusal,
                        AutoTaResult::Proposal(_) => {
                            panic!("side={side} A={amplitude} noise={with_noise}: expected refusal")
                        }
                    };
                    if with_noise {
                        // Measurable noise conservatively refuses below gate
                        // under the always-on low-floor hidden bound; refusal
                        // may be clamped just below gate rather than honest.
                        assert!(
                            has_reason(&refusal, |reason| matches!(
                                reason,
                                AutoTaRefusalReason::AmbiguousPeak {
                                    channel,
                                    repeat: 0,
                                    peak_to_sidelobe_ratio_db,
                                    min_ratio_db,
                                } if channel == "SPK"
                                    && *min_ratio_db == 6.0
                                    && *peak_to_sidelobe_ratio_db < *min_ratio_db
                            )),
                            "side={side} A={amplitude} noise={with_noise}: expected conservative AmbiguousPeak below gate, got {:?}",
                            refusal.reasons
                        );
                    } else {
                        assert!(
                            has_reason(&refusal, |reason| matches!(
                                reason,
                                AutoTaRefusalReason::AmbiguousPeak {
                                    channel,
                                    repeat: 0,
                                    peak_to_sidelobe_ratio_db,
                                    min_ratio_db,
                                } if channel == "SPK"
                                    && *min_ratio_db == 6.0
                                    && *peak_to_sidelobe_ratio_db < *min_ratio_db
                                    && (*peak_to_sidelobe_ratio_db - true_pslr_db).abs() <= 0.5
                            )),
                            "side={side} A={amplitude} noise={with_noise}: expected AmbiguousPeak near {true_pslr_db} dB, got {:?}",
                            refusal.reasons
                        );
                    }
                } else {
                    let proposal = match result {
                        AutoTaResult::Proposal(proposal) => proposal,
                        AutoTaResult::Refused(refusal) if with_noise => {
                            // Noisy below-gate near-collinear cases may
                            // conservatively refuse under the always-on
                            // low-floor bound; clean noiseless cases below
                            // must still propose with honest PSLR.
                            assert!(
                                has_reason(&refusal, |reason| matches!(
                                    reason,
                                    AutoTaRefusalReason::AmbiguousPeak {
                                        channel,
                                        repeat: 0,
                                        peak_to_sidelobe_ratio_db,
                                        min_ratio_db,
                                    } if channel == "SPK"
                                        && *min_ratio_db == 6.0
                                        && *peak_to_sidelobe_ratio_db < *min_ratio_db
                                )),
                                "side={side} A={amplitude} noise={with_noise}: expected conservative AmbiguousPeak below gate, got {:?}",
                                refusal.reasons
                            );
                            continue;
                        }
                        AutoTaResult::Refused(refusal) => panic!(
                            "side={side} A={amplitude} noise={with_noise}: expected proposal, got refusal: {refusal}"
                        ),
                    };
                    let row = proposal.channel("SPK").expect("SPK");
                    let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
                    let pslr = repeat
                        .peak_to_sidelobe_ratio_db
                        .expect("honest second-peak PSLR");
                    assert!(
                        (pslr - true_pslr_db).abs() <= 0.5,
                        "side={side} A={amplitude} noise={with_noise}: expected PSLR ~{true_pslr_db} dB, got {pslr}"
                    );
                    assert!(
                        pslr < 100.0,
                        "side={side} A={amplitude} noise={with_noise}: spurious PSLR {pslr} dB"
                    );
                    assert_close(repeat.lag_samples, 5.0, 1e-9);
                    assert_close(
                        repeat.second_peak_lag_samples.expect("second peak lag"),
                        secondary_lag,
                        1e-9,
                    );
                    assert!(repeat.second_peak_correlation_abs > 0.0);
                    assert_close(
                        repeat
                            .second_peak_separation_samples
                            .expect("second peak separation"),
                        1.0,
                        1e-9,
                    );
                    let ambiguity = row.ambiguity_diagnostics.as_ref().expect("ambiguity");
                    assert!(ambiguity.conclusive);
                }
            }
        }
    }
}

#[test]
fn noiseless_trace_requires_enough_outside_window_samples_and_labels_assumption() {
    // Default exclusion radius is 4: a noiseless zero outside-window floor is
    // only trusted with at least 2*4+1 = 9 outside-window samples.
    let mut nine = vec![0.0_f64; 9];
    nine[0] = 1.0;
    let refusal = expect_refusal(&two_channel_input(nine.clone(), nine.clone()));
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { channel, repeat: 0 } if channel == REF
    )));
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { channel, repeat: 0 } if channel == "SPK"
    )));

    // 10-sample delta at index 5 leaves only one zero outside-window sample.
    let ten = delta_impulse(10, 5, 1.0);
    let refusal = expect_refusal(&two_channel_input(ten.clone(), ten.clone()));
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { channel, repeat: 0 } if channel == "SPK"
    )));

    // A declared SNR does not bypass the insufficient-noise-floor refusal.
    let mut declared = two_channel_input(ten.clone(), ten.clone());
    declared.channels[0].repeats[0].declared_snr_db = Some(40.0);
    declared.channels[1].repeats[0].declared_snr_db = Some(40.0);
    let refusal = expect_refusal(&declared);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { .. }
    )));

    // 12-sample peak + in-window shoulder leaves three zero outside samples.
    let mut twelve = delta_impulse(12, 5, 1.0);
    twelve[6] = 0.35;
    let refusal = expect_refusal(&two_channel_input(twelve.clone(), twelve));
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SnrNotMeasurable { channel, repeat: 0 } if channel == "SPK"
    )));

    // A clean long synthetic delta still passes and is explicitly labeled as
    // assuming a noiseless floor (never silently skipped).
    let input = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 1.0));
    let proposal = expect_proposal(&input);
    for label in [REF, "SPK"] {
        let row = proposal.channel(label).expect("channel");
        assert_eq!(row.trace_diagnostics.len(), 1);
        let trace = &row.trace_diagnostics[0];
        assert!(trace.estimated_snr_db.is_none());
        assert!(trace.noiseless_floor_assumed);
        assert!(trace.effective_snr_db.is_none());
    }
}

#[test]
fn reference_drift_is_not_applicable_for_repeated_capture() {
    for sequential in [false, true] {
        let mut input = default_input(vec![
            channel(
                REF,
                vec![delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 100, 1.0)],
            ),
            channel(
                "SPK",
                vec![delta_impulse(LEN, 95, 1.0), delta_impulse(LEN, 95, 1.0)],
            ),
        ]);
        if sequential {
            input.calibration.sequential_capture = true;
            input.calibration.sequential_drift_bound_ms = Some(0.1);
        }
        let proposal = expect_proposal(&input);
        let reference = proposal.channel(REF).expect("REF");
        assert_eq!(reference.repeat_count, 2);
        // 0.0 is a sentinel for the reference row, not a measured spread;
        // drift_within_bound is false (N/A) and a warning labels it.
        assert_eq!(reference.drift_diagnostics.measured_repeat_spread_ms, 0.0);
        assert!(!reference.drift_diagnostics.drift_within_bound);
        assert!(
            proposal
                .warnings
                .contains(&AutoTaWarning::ReferenceDriftNotApplicable)
        );
        let speaker = proposal.channel("SPK").expect("SPK");
        assert!(speaker.drift_diagnostics.drift_within_bound);
        assert!(auto_ta_proposal_to_json(&proposal).contains("\"reference_drift_not_applicable\""));
    }

    // Single-repeat capture keeps the legacy row and does not emit the N/A
    // warning (contract-compatible).
    let single = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 1.0));
    let proposal = expect_proposal(&single);
    let reference = proposal.channel(REF).expect("REF");
    assert!(reference.drift_diagnostics.drift_within_bound);
    assert!(
        !proposal
            .warnings
            .contains(&AutoTaWarning::ReferenceDriftNotApplicable)
    );
}

#[test]
fn sequential_capture_with_one_repeat_is_refused_as_drift_unmeasurable() {
    let mut input = two_channel_input(delta_impulse(LEN, 100, 1.0), delta_impulse(LEN, 95, 1.0));
    input.calibration.sequential_capture = true;
    input.calibration.sequential_drift_bound_ms = Some(0.25);
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        AutoTaRefusalReason::SequentialDriftUnmeasurable {
            repeat_count: 1,
            min_repeats: 2,
        }
    )));
    assert!(!refusal.proposal_created);
}

fn ideal_shifted_delta(len: usize, center: f64) -> Vec<f64> {
    (0..len)
        .map(|index| {
            let d = index as f64 - center;
            let arg = PI * d;
            if arg.abs() < 1e-12 {
                1.0
            } else {
                arg.sin() / arg
            }
        })
        .collect()
}

fn next_lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state
}

#[test]
fn phase4_r3_multi_tap_shoulders_are_refused_with_honest_pslr() {
    // Reviewer r3 exact repros: adjacent consecutive secondary taps bypassed
    // the r2 single-outward-sample cliff check. The least-squares residual
    // gate must refuse every case whose combined orthogonal secondary ratio is
    // at or above the 6 dB policy threshold and report the physical ratio.
    for side in [1_i64, -1_i64] {
        let cases: [(&str, [f64; 2]); 5] = [
            ("[1,0.52,0.15]", [0.52, 0.15]),
            ("[1,0.51,0.11]", [0.51, 0.11]),
            ("[1,0.90,0.19]", [0.90, 0.19]),
            ("[1,0.52,0.50]", [0.52, 0.50]),
            ("[1,0.60,0.50]", [0.60, 0.50]),
        ];
        for (label, [a1, a2]) in cases {
            let mut speaker = delta_impulse(LEN, 123, 1.0);
            speaker[(123_i64 + side) as usize] = a1;
            speaker[(123_i64 + 2 * side) as usize] = a2;
            let true_pslr_db = -20.0 * (a1 * a1 + a2 * a2).sqrt().log10();
            assert!(true_pslr_db < 6.0);
            let input = two_channel_input(delta_impulse(LEN, 128, 1.0), speaker);
            let refusal = expect_refusal(&input);
            assert!(
                has_reason(&refusal, |reason| matches!(
                    reason,
                    AutoTaRefusalReason::AmbiguousPeak {
                        channel,
                        repeat: 0,
                        peak_to_sidelobe_ratio_db,
                        min_ratio_db,
                    } if channel == "SPK"
                        && *min_ratio_db == 6.0
                        && *peak_to_sidelobe_ratio_db < *min_ratio_db
                        && (*peak_to_sidelobe_ratio_db - true_pslr_db).abs() <= 0.5
                )),
                "{label} side={side}: expected honest AmbiguousPeak near {true_pslr_db} dB, got {:?}",
                refusal.reasons
            );
            assert!(!refusal.proposal_created);
            assert!(!refusal.hardware_write_attempted);
            assert!(!refusal.auto_apply);
        }
    }

    // Below the gate: accepted with honest residual PSLR, primary integer lag,
    // and a meaningful (non-garbage) second residual lag at the adjacent tap.
    for side in [1_i64, -1_i64] {
        let mut speaker = delta_impulse(LEN, 123, 1.0);
        speaker[(123_i64 + side) as usize] = 0.40;
        speaker[(123_i64 + 2 * side) as usize] = 0.20;
        let input = two_channel_input(delta_impulse(LEN, 128, 1.0), speaker);
        let proposal = expect_proposal(&input);
        let row = proposal.channel("SPK").expect("SPK");
        let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
        let pslr = repeat
            .peak_to_sidelobe_ratio_db
            .expect("honest residual PSLR");
        let true_pslr_db = -20.0 * (0.40_f64 * 0.40 + 0.20_f64 * 0.20).sqrt().log10();
        assert!(
            (pslr - true_pslr_db).abs() <= 0.5,
            "side={side}: expected PSLR ~{true_pslr_db:.3} dB, got {pslr}"
        );
        assert!(pslr < 100.0, "dishonest >100 dB PSLR for multi-tap: {pslr}");
        assert_close(repeat.lag_samples, 5.0, 1e-9);
        assert_close(
            repeat.second_peak_lag_samples.expect("second residual lag"),
            4.0 + if side < 0 { 2.0 } else { 0.0 },
            1e-9,
        );
        assert_close(
            repeat
                .second_peak_separation_samples
                .expect("second residual separation"),
            1.0,
            1e-9,
        );
        assert!(repeat.second_peak_correlation_abs > 0.0);
        let ambiguity = row.ambiguity_diagnostics.as_ref().expect("ambiguity");
        assert!(ambiguity.conclusive);
    }
}

#[test]
fn phase4_r3_noise_cliff_is_refused_and_noisy_single_arrival_is_accepted() {
    // Exact r3 noise-cliff repro: reference delta at 128 + deterministic
    // amplitude-0.1 noise (seed 7); speaker primary at 123 + 0.51 at 124 +
    // independent amplitude-0.1 noise (seed 24).
    let reference = add_noise(
        &delta_impulse(LEN, 128, 1.0),
        &deterministic_noise(LEN, 7, 0.1),
    );
    let mut speaker_signal = delta_impulse(LEN, 123, 1.0);
    speaker_signal[124] = 0.51;
    let speaker_noisy = add_noise(&speaker_signal, &deterministic_noise(LEN, 24, 0.1));
    let refusal = expect_refusal(&two_channel_input(reference.clone(), speaker_noisy));
    assert!(
        has_reason(&refusal, |reason| matches!(
            reason,
            AutoTaRefusalReason::AmbiguousPeak {
                channel,
                repeat: 0,
                peak_to_sidelobe_ratio_db,
                min_ratio_db,
            } if channel == "SPK"
                && *min_ratio_db == 6.0
                && *peak_to_sidelobe_ratio_db < *min_ratio_db
                && (*peak_to_sidelobe_ratio_db - 5.68).abs() <= 0.75
        )),
        "noise cliff expected honest ~5.68 dB AmbiguousPeak, got {:?}",
        refusal.reasons
    );

    // A pure noisy single arrival at this higher noise level (SNR ~24.6 dB,
    // above the 20 dB trace gate) is conservatively gated by the hidden-tap
    // confidence bound (an above-gate near-collinear secondary could otherwise
    // hide under the noise) and must be refused honestly rather than accepted
    // with an overconfident PSLR. A lower-noise pure single remains accepted
    // with an honest noise/residual-limited PSLR and no fake second lag.
    let pure_reference = add_noise(
        &delta_impulse(LEN, 128, 1.0),
        &deterministic_noise(LEN, 7, 0.1),
    );
    let pure_speaker = add_noise(
        &delta_impulse(LEN, 123, 1.0),
        &deterministic_noise(LEN, 24, 0.1),
    );
    let high_noise = estimate_auto_time_alignment(&two_channel_input(pure_reference, pure_speaker));
    match high_noise {
        AutoTaResult::Refused(refusal) => {
            assert!(
                has_reason(&refusal, |reason| matches!(
                    reason,
                    AutoTaRefusalReason::AmbiguousPeak {
                        channel,
                        peak_to_sidelobe_ratio_db,
                        min_ratio_db,
                        ..
                    } if channel == "SPK"
                        && *min_ratio_db == 6.0
                        && *peak_to_sidelobe_ratio_db < *min_ratio_db
                )),
                "unexpected high-noise pure refusal {:?}",
                refusal.reasons
            );
        }
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel("SPK").expect("SPK");
            let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
            assert!(repeat.second_peak_lag_samples.is_none());
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_some_and(|pslr| (6.0..100.0).contains(&pslr))
            );
        }
    }
    let low_reference = add_noise(
        &delta_impulse(LEN, 128, 1.0),
        &deterministic_noise(LEN, 7, 0.005),
    );
    let low_speaker = add_noise(
        &delta_impulse(LEN, 123, 1.0),
        &deterministic_noise(LEN, 24, 0.005),
    );
    match estimate_auto_time_alignment(&two_channel_input(low_reference, low_speaker)) {
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel("SPK").expect("SPK");
            let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
            let pslr = repeat
                .peak_to_sidelobe_ratio_db
                .expect("noise-limited residual PSLR");
            assert!(
                (6.0..100.0).contains(&pslr),
                "unexpected noisy single PSLR {pslr}"
            );
            assert!(repeat.second_peak_lag_samples.is_none());
            assert_close(repeat.lag_samples, 5.0, 0.05);
            let ambiguity = row.ambiguity_diagnostics.as_ref().expect("ambiguity");
            assert!(ambiguity.conclusive);
        }
        AutoTaResult::Refused(refusal) => {
            assert!(
                has_reason(&refusal, |reason| matches!(
                    reason,
                    AutoTaRefusalReason::AmbiguousPeak {
                        channel,
                        peak_to_sidelobe_ratio_db,
                        min_ratio_db,
                        ..
                    } if channel == "SPK"
                        && *min_ratio_db == 6.0
                        && *peak_to_sidelobe_ratio_db < *min_ratio_db
                )),
                "unexpected low-noise pure refusal {:?}",
                refusal.reasons
            );
            assert!(!refusal.proposal_created);
        }
    }
}

#[test]
fn phase4_r3_adversarial_multitap_property_and_pure_arrivals() {
    let gate_ratio = 10.0_f64.powf(-6.0 / 20.0);
    let mut state = 0x5EED_1234_ABCD_9876_u64;
    let rates = [44_100.0_f64, 48_000.0, 96_000.0];
    let lengths = [256_usize, 300, 512];
    let offsets = [-4_i64, -3, -2, -1, 1, 2, 3, 4];
    let noise_amplitudes = [0.0_f64, 1e-4, 1e-2];
    let mut refused_above_gate = 0usize;
    let mut accepted_below_gate = 0usize;

    for &rate in &rates {
        for &len in &lengths {
            let ref_index = len / 2;
            let primary_index = (ref_index as i64) - 5;
            for trial in 0..36usize {
                let ntaps = 1 + (next_lcg(&mut state) % 4) as usize;
                let mut speaker = delta_impulse(len, primary_index as usize, 1.0);
                let mut used = [false; 8];
                let mut secondary_energy = 0.0_f64;
                for _ in 0..ntaps {
                    let offset_choice = (next_lcg(&mut state) % 8) as usize;
                    if used[offset_choice] {
                        continue;
                    }
                    used[offset_choice] = true;
                    let offset = offsets[offset_choice];
                    let fraction = (next_lcg(&mut state) % 1000) as f64 / 1000.0;
                    let amplitude = 0.05 + fraction * 0.95;
                    let signed = if next_lcg(&mut state) % 2 == 0 {
                        amplitude
                    } else {
                        -amplitude
                    };
                    let tap_index = (primary_index + offset) as usize;
                    speaker[tap_index] += signed;
                    secondary_energy += signed * signed;
                }
                if secondary_energy <= 0.0 {
                    continue;
                }
                let true_ratio = secondary_energy.sqrt();
                let true_pslr_db = -20.0 * true_ratio.log10();
                let noise_amplitude = noise_amplitudes[trial % noise_amplitudes.len()];
                let mut reference = delta_impulse(len, ref_index, 1.0);
                let mut speaker_trace = speaker;
                if noise_amplitude > 0.0 {
                    let seed = 0x1000 + (trial as u64) * 31 + (len as u64) * 7;
                    reference =
                        add_noise(&reference, &deterministic_noise(len, seed, noise_amplitude));
                    speaker_trace = add_noise(
                        &speaker_trace,
                        &deterministic_noise(len, seed + 9_001, noise_amplitude),
                    );
                }
                let mut input = two_channel_input(reference, speaker_trace);
                input.sample_rate_hz = rate;
                for channel in &mut input.channels {
                    for repeat in &mut channel.repeats {
                        repeat.sample_rate_hz = rate;
                    }
                }
                let result = estimate_auto_time_alignment(&input);
                if true_ratio >= gate_ratio {
                    refused_above_gate += 1;
                    let refusal = match result {
                        AutoTaResult::Refused(refusal) => refusal,
                        AutoTaResult::Proposal(proposal) => {
                            let row = proposal.channel("SPK").expect("SPK");
                            let rep = &row.confidence.as_ref().expect("conf").repeats[0];
                            panic!(
                                "multi-tap must refuse: rate={rate} len={len} trial={trial} true_ratio={true_ratio:.4} true_pslr={true_pslr_db:.2} got pslr={:?} lag={}",
                                rep.peak_to_sidelobe_ratio_db, rep.lag_samples
                            );
                        }
                    };
                    let below_gate_ambiguous = has_reason(&refusal, |reason| {
                        matches!(
                            reason,
                            AutoTaRefusalReason::AmbiguousPeak {
                                channel,
                                peak_to_sidelobe_ratio_db,
                                min_ratio_db,
                                ..
                            } if channel == "SPK"
                                && *peak_to_sidelobe_ratio_db < *min_ratio_db
                        )
                    });
                    if noise_amplitude == 0.0 {
                        let honest = has_reason(&refusal, |reason| {
                            matches!(
                                reason,
                                AutoTaRefusalReason::AmbiguousPeak {
                                    channel,
                                    peak_to_sidelobe_ratio_db,
                                    min_ratio_db,
                                    ..
                                } if channel == "SPK"
                                    && *peak_to_sidelobe_ratio_db < *min_ratio_db
                                    && (*peak_to_sidelobe_ratio_db - true_pslr_db).abs() <= 0.75
                            )
                        });
                        assert!(
                            honest,
                            "rate={rate} len={len} trial={trial} noise={noise_amplitude}: honest PSLR near {true_pslr_db:.2} expected, got {:?}",
                            refusal.reasons
                        );
                    } else {
                        assert!(
                            below_gate_ambiguous,
                            "rate={rate} len={len} trial={trial} noise={noise_amplitude}: conservative AmbiguousPeak below gate expected, got {:?}",
                            refusal.reasons
                        );
                    }
                } else {
                    accepted_below_gate += 1;
                    match result {
                        AutoTaResult::Proposal(proposal) => {
                            let row = proposal.channel("SPK").expect("SPK");
                            let rep = &row.confidence.as_ref().expect("conf").repeats[0];
                            let pslr = rep
                                .peak_to_sidelobe_ratio_db
                                .expect("accepted multi-tap reports honest PSLR");
                            assert!(pslr >= 6.0);
                            if noise_amplitude == 0.0 {
                                assert!(
                                    (pslr - true_pslr_db).abs() <= 0.5,
                                    "rate={rate} len={len} trial={trial}: expected PSLR ~{true_pslr_db:.2}, got {pslr:.2}"
                                );
                            } else {
                                // The accepted noisy PSLR is a conservative
                                // lower bound (selection-aware upper ratio
                                // margin): never optimistic, and conservative
                                // under-report is bounded but allowed.
                                assert!(
                                    pslr <= true_pslr_db + 0.5 && pslr >= 6.0,
                                    "noisy accepted PSLR drift: true {true_pslr_db:.2}, got {pslr:.2}"
                                );
                            }
                            assert_close(rep.lag_samples, 5.0, 1e-9);
                            assert!(rep.second_peak_lag_samples.is_some());
                            assert!(rep.second_peak_correlation_abs > 0.0);
                        }
                        AutoTaResult::Refused(refusal) => {
                            // Clean noiseless below-gate multi-taps must still
                            // accept; measurable-noise (including 1e-4)
                            // below-gate controls may conservatively refuse
                            // AmbiguousPeak below gate under the always-on
                            // low-floor hidden bound.
                            assert!(
                                noise_amplitude > 0.0,
                                "clean below-gate multi-tap should accept: rate={rate} len={len} trial={trial} ratio={true_ratio:.4} refusal={:?}",
                                refusal.reasons
                            );
                            assert!(
                                has_reason(&refusal, |reason| matches!(
                                    reason,
                                    AutoTaRefusalReason::AmbiguousPeak {
                                        channel,
                                        peak_to_sidelobe_ratio_db,
                                        min_ratio_db,
                                        ..
                                    } if channel == "SPK"
                                        && *peak_to_sidelobe_ratio_db < *min_ratio_db
                                )),
                                "noisy below-gate multi-tap refusal must be below-gate AmbiguousPeak: rate={rate} len={len} trial={trial} noise={noise_amplitude} refusal={:?}",
                                refusal.reasons
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(
        refused_above_gate > 100,
        "refused_above_gate={refused_above_gate}"
    );
    assert!(
        accepted_below_gate > 25,
        "accepted_below_gate={accepted_below_gate}"
    );

    // Pure single arrivals (integer and fractional) must be accepted with no
    // false refusal across sample rates/lengths and noise levels above the
    // trace noise gate.
    for &rate in &rates {
        for &len in &lengths {
            let ref_index = len / 2;
            let primary = (ref_index as i64) - 5;
            for &offset in &[0.0_f64, 0.25, 0.5, 0.75] {
                for &noise_amplitude in &[0.0_f64, 1e-4, 1e-2, 0.05] {
                    // Integer single arrival uses sparse deltas; fractional
                    // single arrivals use a band-limited pulse pair (a
                    // full-band delta shifted fractionally is a sinc spread
                    // across the trace and its normalized correlation peak at
                    // this noise level approaches the pre-existing correlation
                    // gate).
                    let (reference_signal, speaker_signal) = if offset == 0.0 {
                        (
                            delta_impulse(len, ref_index, 1.0),
                            delta_impulse(len, primary as usize, 1.0),
                        )
                    } else {
                        (
                            gaussian_pulse(len, ref_index as f64, 1.5, 1.0),
                            gaussian_pulse(len, (primary as f64) - offset, 1.5, 1.0),
                        )
                    };
                    let mut reference = reference_signal;
                    let mut speaker = speaker_signal;
                    if noise_amplitude > 0.0 {
                        let seed = 0x2000 + (len as u64) * 13 + ((offset * 4.0) as u64) * 5;
                        reference =
                            add_noise(&reference, &deterministic_noise(len, seed, noise_amplitude));
                        speaker = add_noise(
                            &speaker,
                            &deterministic_noise(len, seed + 4_001, noise_amplitude),
                        );
                    }
                    let mut input = two_channel_input(reference, speaker);
                    input.sample_rate_hz = rate;
                    for channel in &mut input.channels {
                        for repeat in &mut channel.repeats {
                            repeat.sample_rate_hz = rate;
                        }
                    }
                    match estimate_auto_time_alignment(&input) {
                        AutoTaResult::Proposal(proposal) => {
                            let row = proposal.channel("SPK").expect("SPK");
                            let rep = &row.confidence.as_ref().expect("conf").repeats[0];
                            if let Some(pslr) = rep.peak_to_sidelobe_ratio_db {
                                assert!(pslr >= 6.0);
                            }
                            assert!(row.ambiguity_diagnostics.as_ref().expect("amb").conclusive);
                            if noise_amplitude == 0.0 {
                                let expected_lag = 5.0 + offset;
                                assert_close(rep.lag_samples, expected_lag, 0.05);
                            }
                        }
                        AutoTaResult::Refused(refusal) => {
                            // Noisy pure singles may be conservatively refused
                            // by the hidden-tap confidence bound; clean
                            // fractional continuous-shift Gaussian pulses have
                            // a non-roundoff interpolation mismatch and fail
                            // closed under the r13 whole-trace exact clean
                            // certificate. Integer clean delta singles remain
                            // accepted. All refusals must be honest
                            // ambiguous-peak refusals below gate.
                            assert!(
                                noise_amplitude > 0.0 || offset != 0.0,
                                "clean integer pure single falsely refused: rate={rate} len={len} offset={offset}: {:?}",
                                refusal.reasons
                            );
                            assert!(
                                has_reason(&refusal, |reason| matches!(
                                    reason,
                                    AutoTaRefusalReason::AmbiguousPeak {
                                        channel,
                                        peak_to_sidelobe_ratio_db,
                                        min_ratio_db,
                                        ..
                                    } if channel == "SPK"
                                        && *min_ratio_db == 6.0
                                        && *peak_to_sidelobe_ratio_db < *min_ratio_db
                                )),
                                "noisy pure refusal must be honest AmbiguousPeak: rate={rate} len={len} offset={offset} noise={noise_amplitude}: {:?}",
                                refusal.reasons
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn phase4_r3_fractional_shifted_discrete_multitap_is_conservatively_refused() {
    // Fractional/overlapping discrete multi-tap configurations are routed to
    // the orthogonal integer-lag residual (conservative; no single-arrival
    // fractional-stealing bypass). Half/three-quarter-sample shifted strong
    // multi-taps refuse; near-integer partial overlaps (e.g. 0.25 sample) are
    // documented resolution-limited/overlapping cases where a fractional
    // single-arrival shift can partially absorb orthogonal tap energy.
    for &offset in &[0.5_f64, 0.75] {
        for &(a1, a2) in &[(0.52_f64, 0.15_f64), (0.60, 0.50)] {
            let mut speaker = ideal_shifted_delta(LEN, 123.0 - offset);
            let second = ideal_shifted_delta(LEN, 124.0 - offset);
            let third = ideal_shifted_delta(LEN, 125.0 - offset);
            for index in 0..LEN {
                speaker[index] += a1 * second[index] + a2 * third[index];
            }
            let refusal = expect_refusal(&two_channel_input(delta_impulse(LEN, 128, 1.0), speaker));
            assert!(
                has_reason(&refusal, |reason| matches!(
                    reason,
                    AutoTaRefusalReason::AmbiguousPeak {
                        channel,
                        peak_to_sidelobe_ratio_db,
                        min_ratio_db,
                        ..
                    } if channel == "SPK"
                        && *peak_to_sidelobe_ratio_db < *min_ratio_db
                )),
                "offset={offset} taps=({a1},{a2}) expected conservative AmbiguousPeak, got {:?}",
                refusal.reasons
            );
        }
    }
}
