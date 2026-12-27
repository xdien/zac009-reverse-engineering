#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::uninlined_format_args
)]

use zac009_analysis::{
    CORE_SPEED_OF_SOUND_20C_M_S, DelayDisplayUnit, DisplayRounding, DistanceUnit,
    MANUAL_TA_CLASSIFICATION, MANUAL_TA_LABEL, MANUAL_TA_MODEL_LABEL, ManualChannelDistance,
    ManualReference, ManualTaRefusalReason, ManualTaResult, ManualTaWarning,
    ManualTimeAlignmentInput, RawPolicyIssue, TIME_ALIGNMENT_VERIFIED_RAW_VALUES,
    TimeEncodingModel, assess_raw_delay, calculate_manual_time_alignment, format_delay_value,
    manual_proposal_to_csv, manual_proposal_to_json, manual_refusal_to_csv, manual_refusal_to_json,
    meters_to_distance, parse_display_unit, parse_distance_unit, parse_encoding_model,
    round_half_up, speed_of_sound_mps,
};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

fn base_input(channels: Vec<ManualChannelDistance>) -> ManualTimeAlignmentInput {
    ManualTimeAlignmentInput {
        channels,
        ..ManualTimeAlignmentInput::default()
    }
}

fn expect_proposal(
    input: &ManualTimeAlignmentInput,
) -> zac009_analysis::ManualTimeAlignmentProposal {
    match calculate_manual_time_alignment(input) {
        ManualTaResult::Proposal(proposal) => *proposal,
        ManualTaResult::Refused(refusal) => panic!("expected proposal, got refusal: {refusal}"),
    }
}

fn expect_refusal(input: &ManualTimeAlignmentInput) -> zac009_analysis::ManualTaRefusal {
    match calculate_manual_time_alignment(input) {
        ManualTaResult::Refused(refusal) => refusal,
        ManualTaResult::Proposal(_) => panic!("expected refusal, got proposal"),
    }
}

fn has_reason<F: Fn(&ManualTaRefusalReason) -> bool>(
    refusal: &zac009_analysis::ManualTaRefusal,
    predicate: F,
) -> bool {
    refusal.reasons.iter().any(predicate)
}

#[test]
fn known_distance_example_matches_formula_and_flags_policy() {
    let input = base_input(vec![
        ManualChannelDistance::new("H1", 300.0),
        ManualChannelDistance::new("H2", 100.0),
    ]);
    let proposal = expect_proposal(&input);
    assert_eq!(proposal.classification, MANUAL_TA_CLASSIFICATION);
    assert_eq!(proposal.label, MANUAL_TA_LABEL);
    assert_eq!(proposal.model_label, MANUAL_TA_MODEL_LABEL);
    assert_eq!(proposal.reference_channel, "H1");
    assert_eq!(proposal.reference_mode.as_str(), "auto");
    assert_close(
        proposal.speed_of_sound_mps,
        CORE_SPEED_OF_SOUND_20C_M_S,
        1e-12,
    );
    assert_close(proposal.reference_distance_m, 3.0, 1e-12);
    assert_eq!(
        proposal.verified_raw_values,
        TIME_ALIGNMENT_VERIFIED_RAW_VALUES
    );
    assert!(proposal.flags.proposal_only);
    assert!(proposal.flags.requires_user_review);
    assert!(!proposal.flags.auto_apply);
    assert!(proposal.flags.hardware_gate_required);
    assert!(!proposal.flags.measured_before_after);
    assert!(!proposal.flags.dsp_effect_verified);
    assert!(!proposal.flags.hardware_validated);
    assert!(!proposal.semantics.crossover_group_delay_note.is_empty());
    assert!(
        proposal
            .warnings
            .contains(&ManualTaWarning::CrossoverGroupDelayNotModeled)
    );
    assert!(
        proposal
            .warnings
            .contains(&ManualTaWarning::RawMappingInferred)
    );
    assert!(
        proposal
            .warnings
            .contains(&ManualTaWarning::HardwareMappingNotVerified)
    );

    let reference = proposal.channel("H1").expect("H1 row");
    assert!(reference.is_reference);
    assert_close(reference.distance_m, 3.0, 1e-12);
    assert_close(reference.proposed_electronic_delay_ms, 0.0, 1e-12);
    assert_close(
        reference.acoustic_arrival_offset_vs_reference_ms,
        0.0,
        1e-12,
    );
    assert_eq!(reference.core_48k_raw.raw, Some(0));
    assert!(reference.apply_policy_valid);

    let speaker = proposal.channel("H2").expect("H2 row");
    assert!(!speaker.is_reference);
    assert_close(speaker.distance_m, 1.0, 1e-12);
    let expected_seconds = 2.0 / 343.0;
    let expected_ms = expected_seconds * 1000.0;
    assert_close(
        speaker.proposed_electronic_delay_seconds,
        expected_seconds,
        1e-15,
    );
    assert_close(speaker.proposed_electronic_delay_ms, expected_ms, 1e-12);
    assert_close(
        speaker.acoustic_arrival_offset_vs_reference_ms,
        -expected_ms,
        1e-12,
    );
    assert_close(speaker.delay_cm, 200.0, 1e-9);
    assert_close(speaker.delay_inches, 200.0 / 2.54, 1e-9);
    assert_eq!(speaker.display_unit, DelayDisplayUnit::Milliseconds);
    assert_close(speaker.display_value, expected_ms, 1e-12);
    assert_eq!(speaker.display_text, "5.831");
    assert!(!speaker.crossover_group_delay_included);
    // Core 48 kHz mapping is INFERRED; delay maps to raw ~280, outside the
    // H3-verified policy set, so apply is refused without clamping.
    assert_eq!(speaker.core_48k_raw.evidence_label, "INFERRED");
    assert_eq!(speaker.core_48k_raw.raw, Some(280));
    assert!(!speaker.core_48k_raw.in_verified_policy_set);
    assert!(!speaker.core_48k_raw.apply_policy_valid);
    assert!(
        speaker
            .core_48k_raw
            .issues
            .iter()
            .any(|issue| matches!(issue, RawPolicyIssue::OutsideVerifiedPolicy { raw: 280 }))
    );
    assert_eq!(speaker.dcp680_raw.raw, Some(58));
    assert!(!speaker.dcp680_raw.apply_policy_valid);
    assert!(!speaker.apply_policy_valid);
    assert!(!proposal.all_channels_apply_policy_valid);
}

#[test]
fn farthest_reference_default_and_tie_bias_are_deterministic() {
    let proposal = expect_proposal(&base_input(vec![
        ManualChannelDistance::new("H1", 300.0),
        ManualChannelDistance::new("H2", 300.0),
        ManualChannelDistance::new("H3", 100.0),
    ]));
    // Exact tie between H1 and H2: earliest input channel (lowest index) wins.
    assert_eq!(proposal.reference_channel, "H1");
    assert_eq!(proposal.reference_mode.as_str(), "auto");
    assert!(proposal.channel("H1").expect("H1").is_reference);
    assert!(!proposal.channel("H2").expect("H2").is_reference);
    assert_close(
        proposal
            .channel("H2")
            .expect("H2")
            .proposed_electronic_delay_ms,
        0.0,
        1e-12,
    );

    // Reversing input order changes the tie winner deterministically.
    let proposal_reversed = expect_proposal(&base_input(vec![
        ManualChannelDistance::new("H2", 300.0),
        ManualChannelDistance::new("H1", 300.0),
    ]));
    assert_eq!(proposal_reversed.reference_channel, "H2");

    // Farthest is chosen regardless of order.
    let proposal_far = expect_proposal(&base_input(vec![
        ManualChannelDistance::new("H1", 100.0),
        ManualChannelDistance::new("H2", 350.0),
        ManualChannelDistance::new("H3", 250.0),
    ]));
    assert_eq!(proposal_far.reference_channel, "H2");
    assert!(
        proposal_far
            .channel("H1")
            .expect("H1")
            .proposed_electronic_delay_ms
            > 0.0
    );
}

#[test]
fn custom_reference_negative_delay_is_flagged_not_clamped() {
    let mut input = base_input(vec![
        ManualChannelDistance::new("H1", 300.0),
        ManualChannelDistance::new("H2", 100.0),
    ]);
    input.reference = ManualReference::Channel("H2".to_owned());
    let proposal = expect_proposal(&input);
    assert_eq!(proposal.reference_mode.as_str(), "explicit");
    assert_eq!(proposal.reference_channel, "H2");
    let h1 = proposal.channel("H1").expect("H1");
    assert!(h1.proposed_electronic_delay_ms < 0.0);
    assert_close(
        h1.proposed_electronic_delay_ms,
        -2.0 / 343.0 * 1000.0,
        1e-12,
    );
    assert!(h1.acoustic_arrival_offset_vs_reference_ms > 0.0);
    assert!(!h1.apply_policy_valid);
    assert_eq!(h1.core_48k_raw.raw, None);
    assert!(h1.core_48k_raw.candidate_raw.is_none());
    assert!(
        h1.core_48k_raw
            .issues
            .iter()
            .any(|issue| matches!(issue, RawPolicyIssue::NegativeDelay { .. }))
    );
    assert_eq!(h1.dcp680_raw.raw, None);
    assert!(h1.display_text.starts_with('-'));
    assert!(!proposal.all_channels_apply_policy_valid);
    let h2 = proposal.channel("H2").expect("H2");
    assert!(h2.is_reference);
    assert_eq!(h2.core_48k_raw.raw, Some(0));
    assert!(h2.apply_policy_valid);
}

#[test]
fn temperature_formula_and_sensitivity() {
    assert_close(speed_of_sound_mps(20.0).expect("20C"), 343.0, 1e-12);
    assert!(speed_of_sound_mps(-273.15).is_none());
    assert!(speed_of_sound_mps(-300.0).is_none());
    assert!(speed_of_sound_mps(f64::NAN).is_none());
    assert!(speed_of_sound_mps(f64::INFINITY).is_none());
    let cold = speed_of_sound_mps(0.0).expect("0C");
    let hot = speed_of_sound_mps(30.0).expect("30C");
    assert_close(cold, 343.0 * (273.15_f64 / 293.15).sqrt(), 1e-12);
    assert_close(hot, 343.0 * (303.15_f64 / 293.15).sqrt(), 1e-12);
    assert!(cold < 343.0 && hot > 343.0);

    let mut input = base_input(vec![
        ManualChannelDistance::new("REF", 300.0),
        ManualChannelDistance::new("SPK", 100.0),
    ]);
    let warm = expect_proposal(&input);
    input.temperature_c = 0.0;
    let cold_proposal = expect_proposal(&input);
    assert_close(cold_proposal.speed_of_sound_mps, cold, 1e-12);
    let warm_ms = warm
        .channel("SPK")
        .expect("SPK")
        .proposed_electronic_delay_ms;
    let cold_ms = cold_proposal
        .channel("SPK")
        .expect("SPK")
        .proposed_electronic_delay_ms;
    assert!(cold_ms > warm_ms);
    assert_close(cold_ms / warm_ms, 343.0 / cold, 1e-12);
    // Propagation distance display in cm is geometry-only and temperature
    // independent; millisecond delay changes with speed of sound.
    assert_close(warm.channel("SPK").expect("SPK").delay_cm, 200.0, 1e-9);
    assert_close(
        cold_proposal.channel("SPK").expect("SPK").delay_cm,
        200.0,
        1e-9,
    );

    input.temperature_c = -273.15;
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        ManualTaRefusalReason::InvalidTemperature { .. }
    )));
    input.temperature_c = f64::NAN;
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        ManualTaRefusalReason::InvalidTemperature { .. }
    )));
}

#[test]
fn distance_unit_conversions_and_display_rounding() {
    assert_close(
        meters_to_distance(2.54, DistanceUnit::Inches).expect("inches"),
        100.0,
        1e-12,
    );
    assert_close(
        zac009_analysis::distance_to_meters(100.0, DistanceUnit::Inches).expect("meters"),
        2.54,
        1e-12,
    );
    let mut cm_input = base_input(vec![
        ManualChannelDistance::new("REF", 300.0),
        ManualChannelDistance::new("SPK", 100.0),
    ]);
    let mut in_input = cm_input.clone();
    in_input.distance_unit = DistanceUnit::Inches;
    in_input.channels = vec![
        ManualChannelDistance::new("REF", 300.0 / 2.54),
        ManualChannelDistance::new("SPK", 100.0 / 2.54),
    ];
    let cm_proposal = expect_proposal(&cm_input);
    let in_proposal = expect_proposal(&in_input);
    assert_close(
        cm_proposal
            .channel("SPK")
            .expect("SPK")
            .proposed_electronic_delay_ms,
        in_proposal
            .channel("SPK")
            .expect("SPK")
            .proposed_electronic_delay_ms,
        1e-12,
    );

    // Display unit conversions for cm/in; values remain unrounded in fields.
    cm_input.display_unit = DelayDisplayUnit::Centimeters;
    let cm_display = expect_proposal(&cm_input);
    let spk = cm_display.channel("SPK").expect("SPK");
    assert_close(spk.display_value, spk.delay_cm, 1e-12);
    assert_eq!(spk.display_text, "200.00");
    cm_input.display_unit = DelayDisplayUnit::Inches;
    let in_display = expect_proposal(&cm_input);
    let spk_in = in_display.channel("SPK").expect("SPK");
    assert_close(spk_in.display_value, 200.0 / 2.54, 1e-9);
    assert_eq!(spk_in.display_text, "78.74");

    // Rounding affects display only, never calculations or raw mapping.
    let mut rounded = base_input(vec![
        ManualChannelDistance::new("H1", 300.0),
        ManualChannelDistance::new("H2", 100.0),
    ]);
    rounded.rounding = DisplayRounding {
        ms_decimals: 1,
        distance_decimals: 0,
    };
    let rounded_proposal = expect_proposal(&rounded);
    let narrow = rounded_proposal.channel("H2").expect("H2");
    assert_eq!(narrow.display_text, "5.8");
    assert_close(narrow.proposed_electronic_delay_ms, 2000.0 / 343.0, 1e-12);
    assert_eq!(narrow.core_48k_raw.raw, Some(280));

    assert_eq!(round_half_up(1.2345, 3), 1.235);
    assert_eq!(round_half_up(-1.2345, 3), -1.235);
    assert_eq!(round_half_up(-0.0001, 3), 0.0);
    assert_eq!(
        format_delay_value(
            1.2345,
            DelayDisplayUnit::Milliseconds,
            DisplayRounding::default()
        ),
        "1.235"
    );
    assert_eq!(
        format_delay_value(
            -1.2345,
            DelayDisplayUnit::Milliseconds,
            DisplayRounding::default()
        ),
        "-1.235"
    );
    assert_eq!(
        format_delay_value(
            f64::NAN,
            DelayDisplayUnit::Milliseconds,
            DisplayRounding::default()
        ),
        "n/a"
    );

    let mut invalid_rounding = base_input(vec![ManualChannelDistance::new("H1", 100.0)]);
    invalid_rounding.rounding.ms_decimals = 10;
    let refusal = expect_refusal(&invalid_rounding);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        ManualTaRefusalReason::InvalidDisplayPrecision {
            field: "ms_decimals",
            ..
        }
    )));
}

#[test]
fn zero_delay_reference_and_policy_valid_raw_mapping() {
    // Identical distances: zero delay and raw 0 in verified policy.
    let zero = expect_proposal(&base_input(vec![
        ManualChannelDistance::new("H1", 250.0),
        ManualChannelDistance::new("H2", 250.0),
    ]));
    assert_eq!(zero.reference_channel, "H1");
    for row in &zero.channels {
        assert_close(row.proposed_electronic_delay_ms, 0.0, 1e-12);
        assert_eq!(row.core_48k_raw.raw, Some(0));
        assert_eq!(row.dcp680_raw.raw, Some(0));
        assert!(row.apply_policy_valid);
    }
    assert!(zero.all_channels_apply_policy_valid);

    // Distance difference of 5 raw core units at 48 kHz: 5/48 ms =>
    // 343 m/s * 5/48000 s = 0.035729... m = 3.5729... cm.
    let diff_cm = 343.0 * 5.0 / 48_000.0 * 100.0;
    let proposal = expect_proposal(&base_input(vec![
        ManualChannelDistance::new("REF", 300.0),
        ManualChannelDistance::new("SPK", 300.0 - diff_cm),
    ]));
    let row = proposal.channel("SPK").expect("SPK");
    assert_eq!(row.core_48k_raw.raw, Some(5));
    assert!(row.core_48k_raw.in_verified_policy_set);
    assert!(row.apply_policy_valid);
    assert!(proposal.all_channels_apply_policy_valid);
}

#[test]
fn invalid_inputs_are_refused_with_reasons_not_clamped() {
    let empty = expect_refusal(&base_input(Vec::new()));
    assert!(has_reason(&empty, |reason| matches!(
        reason,
        ManualTaRefusalReason::NoChannels
    )));
    assert!(!empty.proposal_created);
    assert!(!empty.hardware_write_attempted);
    assert!(!empty.auto_apply);

    let missing = expect_refusal(&base_input(vec![
        ManualChannelDistance::new("H1", 300.0),
        ManualChannelDistance::missing("H2"),
    ]));
    assert!(has_reason(&missing, |reason| matches!(
        reason,
        ManualTaRefusalReason::MissingDistance { channel } if channel == "H2"
    )));

    let negative = expect_refusal(&base_input(vec![ManualChannelDistance::new("H1", -1.0)]));
    assert!(has_reason(&negative, |reason| matches!(
        reason,
        ManualTaRefusalReason::NegativeDistance { channel, .. } if channel == "H1"
    )));

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let refusal = expect_refusal(&base_input(vec![ManualChannelDistance::new("H1", bad)]));
        assert!(has_reason(&refusal, |reason| matches!(
            reason,
            ManualTaRefusalReason::NonFiniteDistance { channel } if channel == "H1"
        )));
    }

    let duplicate = expect_refusal(&base_input(vec![
        ManualChannelDistance::new("H1", 100.0),
        ManualChannelDistance::new("H1", 200.0),
    ]));
    assert!(has_reason(&duplicate, |reason| matches!(
        reason,
        ManualTaRefusalReason::DuplicateChannel { channel } if channel == "H1"
    )));

    let blank = expect_refusal(&base_input(vec![ManualChannelDistance::new("   ", 100.0)]));
    assert!(has_reason(&blank, |reason| matches!(
        reason,
        ManualTaRefusalReason::EmptyChannelLabel { index: 0 }
    )));

    let mut unknown_ref = base_input(vec![ManualChannelDistance::new("H1", 100.0)]);
    unknown_ref.reference = ManualReference::Channel("H9".to_owned());
    let refusal = expect_refusal(&unknown_ref);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        ManualTaRefusalReason::UnknownReference { channel } if channel == "H9"
    )));
}

#[test]
fn raw_mapping_policy_hypotheses_flag_never_clamp() {
    // Core 48 kHz: verified policy set only {0, 5, 10, 20}.
    for raw in [0_u16, 5, 10, 20] {
        let binding = assess_raw_delay(f64::from(raw) / 48.0, TimeEncodingModel::Core48k);
        assert_eq!(binding.raw, Some(raw));
        assert!(binding.in_verified_policy_set);
        assert!(binding.apply_policy_valid);
        assert!(binding.issues.is_empty());
        assert_eq!(binding.evidence_label, "INFERRED");
    }
    let out_of_policy = assess_raw_delay(3.0 / 48.0, TimeEncodingModel::Core48k);
    assert_eq!(out_of_policy.raw, Some(3));
    assert!(!out_of_policy.apply_policy_valid);
    assert!(
        out_of_policy
            .issues
            .iter()
            .any(|issue| matches!(issue, RawPolicyIssue::OutsideVerifiedPolicy { raw: 3 }))
    );

    let negative = assess_raw_delay(-1.0, TimeEncodingModel::Core48k);
    assert_eq!(negative.raw, None);
    assert!(!negative.apply_policy_valid);
    assert!(
        negative
            .issues
            .iter()
            .any(|issue| matches!(issue, RawPolicyIssue::NegativeDelay { .. }))
    );

    let overflow = assess_raw_delay(2_000.0, TimeEncodingModel::Core48k);
    assert_eq!(overflow.raw, None);
    assert!(!overflow.apply_policy_valid);
    assert!(overflow.candidate_raw.is_some());
    let candidate = overflow.candidate_raw.expect("candidate");
    assert!(candidate > 65535.0);
    assert!(overflow.issues.iter().any(|issue| matches!(
        issue,
        RawPolicyIssue::OutOfRange { candidate_raw, .. } if *candidate_raw > 65535.0
    )));

    let nonfinite = assess_raw_delay(f64::NAN, TimeEncodingModel::Core48k);
    assert_eq!(nonfinite.raw, None);
    assert!(
        nonfinite
            .issues
            .iter()
            .any(|issue| matches!(issue, RawPolicyIssue::NonFiniteDelay))
    );

    // DCP680 formatter hypothesis.
    let dcp_sub = assess_raw_delay(0.5, TimeEncodingModel::Dcp680Formatter);
    assert_eq!(dcp_sub.raw, Some(5));
    assert!(dcp_sub.apply_policy_valid);
    assert_close(dcp_sub.decoded_delay_ms.expect("decoded"), 0.5, 1e-12);
    let dcp_ten = assess_raw_delay(10.0, TimeEncodingModel::Dcp680Formatter);
    assert_eq!(dcp_ten.raw, Some(100));
    assert_close(dcp_ten.decoded_delay_ms.expect("decoded"), 10.0, 1e-12);
    assert!(!dcp_ten.apply_policy_valid);
    let dcp_two_hundred = assess_raw_delay(200.0, TimeEncodingModel::Dcp680Formatter);
    assert_eq!(dcp_two_hundred.raw, Some(290));
    assert_close(
        dcp_two_hundred.decoded_delay_ms.expect("decoded"),
        200.0,
        1e-12,
    );
    assert!(!dcp_two_hundred.apply_policy_valid);
    // Sub-10 ms branch rounding to 100 is out of branch range, not clamped and
    // not silently moved to the >=10 ms branch.
    let dcp_boundary = assess_raw_delay(9.999, TimeEncodingModel::Dcp680Formatter);
    assert_eq!(dcp_boundary.raw, None);
    assert_eq!(dcp_boundary.candidate_raw, Some(100.0));
    assert!(
        dcp_boundary
            .issues
            .iter()
            .any(|issue| matches!(issue, RawPolicyIssue::OutOfRange { max: 99, .. }))
    );
    let dcp_overflow = assess_raw_delay(70_000.0, TimeEncodingModel::Dcp680Formatter);
    assert_eq!(dcp_overflow.raw, None);
    assert!(
        dcp_overflow
            .issues
            .iter()
            .any(|issue| matches!(issue, RawPolicyIssue::OutOfRange { .. }))
    );

    // Selected DCP680 model carries explicit warning and uses DCP mapping.
    let mut input = base_input(vec![
        ManualChannelDistance::new("REF", 300.0),
        ManualChannelDistance::new("SPK", 300.0 - 343.0 * 0.0005 * 100.0),
    ]);
    input.encoding_model = TimeEncodingModel::Dcp680Formatter;
    let proposal = expect_proposal(&input);
    let spk = proposal.channel("SPK").expect("SPK");
    assert_close(spk.proposed_electronic_delay_ms, 0.5, 1e-9);
    assert_eq!(spk.selected_raw.model, TimeEncodingModel::Dcp680Formatter);
    assert_eq!(spk.selected_raw.raw, Some(5));
    assert!(spk.apply_policy_valid);
    assert!(
        proposal
            .warnings
            .contains(&ManualTaWarning::Dcp680HypothesisNotLiveVerified)
    );
    assert_eq!(
        proposal.encoding_model_label,
        TimeEncodingModel::Dcp680Formatter.label()
    );
}

#[test]
fn exports_are_deterministic_and_stable() {
    let input = base_input(vec![
        ManualChannelDistance::new("H1", 300.0),
        ManualChannelDistance::new("H2", 100.0),
    ]);
    let proposal = expect_proposal(&input);
    let json_first = manual_proposal_to_json(&proposal);
    let json_second = manual_proposal_to_json(&proposal);
    assert_eq!(json_first, json_second);
    assert!(json_first.starts_with("{\"proposal_version\":"));
    assert!(json_first.contains("\"classification\":\"LOCAL_GEOMETRIC_MODEL_PROPOSAL\""));
    assert!(json_first.contains("\"proposal_only\":true"));
    assert!(json_first.contains("\"auto_apply\":false"));
    assert!(json_first.contains("\"hardware_gate_required\":true"));
    assert!(json_first.contains("\"evidence_label\":\"INFERRED\""));
    assert!(json_first.contains("\"verified_raw_values\":[0,5,10,20]"));
    assert!(json_first.contains("\"apply_policy_valid\":false"));
    assert!(json_first.contains("\"channels\":["));
    assert!(!json_first.contains("NaN"));

    let csv_first = manual_proposal_to_csv(&proposal);
    let csv_second = manual_proposal_to_csv(&proposal);
    assert_eq!(csv_first, csv_second);
    let lines: Vec<&str> = csv_first.lines().collect();
    assert_eq!(
        lines[0],
        "channel,is_reference,input_distance_value,input_distance_unit,distance_m,\
         proposed_electronic_delay_ms,acoustic_arrival_offset_vs_reference_ms,delay_cm,\
         delay_inches,display_unit,display_value,display_text,core48k_raw,\
         core48k_policy_verified,core48k_apply_policy_valid,dcp680_raw,\
         dcp680_policy_verified,dcp680_apply_policy_valid,selected_model,\
         selected_candidate_raw,selected_raw,apply_policy_valid,apply_policy_issues"
    );
    assert_eq!(lines.len(), proposal.channels.len() + 1);
    assert!(lines[2].contains("H2,false"));
    assert!(lines[2].contains("outside the H3-verified policy set"));

    let refusal = expect_refusal(&base_input(vec![ManualChannelDistance::new("H1", -2.0)]));
    let refusal_json = manual_refusal_to_json(&refusal);
    assert_eq!(refusal_json, manual_refusal_to_json(&refusal));
    assert!(refusal_json.contains("\"refusal\":true"));
    assert!(refusal_json.contains("\"proposal_created\":false"));
    assert!(refusal_json.contains("\"hardware_write_attempted\":false"));
    assert!(refusal_json.contains("\"auto_apply\":false"));
    assert!(refusal_json.contains("non-negative"));
    let refusal_csv = manual_refusal_to_csv(&refusal);
    assert_eq!(refusal_csv, manual_refusal_to_csv(&refusal));
    assert!(refusal_csv.starts_with("reason_index,reason\n0,"));
    assert_eq!(refusal_csv.lines().count(), refusal.reasons.len() + 1);
}

#[test]
fn strict_unit_and_model_labels_parse_or_refuse() {
    assert_eq!(
        parse_distance_unit("cm").expect("cm"),
        DistanceUnit::Centimeters
    );
    assert_eq!(
        parse_distance_unit(" IN ").expect("in"),
        DistanceUnit::Inches
    );
    assert!(matches!(
        parse_distance_unit("ft"),
        Err(ManualTaRefusalReason::UnsupportedDistanceUnit { .. })
    ));
    assert_eq!(
        parse_display_unit("ms").expect("ms"),
        DelayDisplayUnit::Milliseconds
    );
    assert!(matches!(
        parse_display_unit("samples"),
        Err(ManualTaRefusalReason::UnsupportedDisplayUnit { .. })
    ));
    assert_eq!(
        parse_encoding_model("core48k").expect("core48k"),
        TimeEncodingModel::Core48k
    );
    assert_eq!(
        parse_encoding_model("DCP680").expect("dcp680"),
        TimeEncodingModel::Dcp680Formatter
    );
    assert!(matches!(
        parse_encoding_model("mystery"),
        Err(ManualTaRefusalReason::UnsupportedEncodingModel { .. })
    ));
}
