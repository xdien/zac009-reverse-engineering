#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::excessive_precision,
    clippy::float_cmp,
    clippy::manual_midpoint,
    clippy::needless_pass_by_value,
    clippy::too_many_lines,
    clippy::uninlined_format_args
)]

use zac009_analysis::PeqBandSpec;
use zac009_analysis::{
    AUTO_EQ_CLASSIFICATION, AUTO_EQ_LABEL, AUTO_EQ_POLICY_NOTE, AUTO_EQ_PROPOSAL_VERSION,
    AutoEqConstraints, AutoEqInput, AutoEqProposal, AutoEqRefusal, AutoEqResult, BandDirection,
    Bandwidth, MAX_ABS_LEVEL_DB, MeasurementFlags, MeasurementInput, MeasurementPosition,
    MeasurementUnits, PEQ_RESPONSE_LABEL, PEQ_RESPONSE_MODEL, PositionAveraging, ProposalStatus,
    ProposalWarning, RefusalReason, ResidualConfidence, ResidualReason, StopReason, TargetCurve,
    TargetSource, TargetSpec, bandwidth_oct_to_q, log_spaced_frequencies, optimize_auto_eq,
    peq_cascade_db_sum, peq_response_db, proposal_bands_to_csv, proposal_diagnostics_to_csv,
    proposal_to_json, refusal_to_json,
};

const FS: f64 = 48_000.0;

fn analysis_grid(points: usize) -> Vec<f64> {
    log_spaced_frequencies(20.0, 20_000.0, points).expect("log grid")
}

fn make_input(grid: Vec<f64>, measured_db: Vec<f64>) -> AutoEqInput {
    let target = TargetSpec {
        curve: TargetCurve::PerGrid {
            values_db: vec![0.0_f64; grid.len()],
        },
        source: TargetSource::Global,
        label: Some("flat".to_owned()),
    };
    AutoEqInput {
        channel_label: None,
        sample_rate_hz: FS,
        measurement: MeasurementInput {
            positions: vec![MeasurementPosition {
                frequencies_hz: grid.clone(),
                magnitude_db: measured_db,
                uncertainty_db: None,
            }],
            flags: MeasurementFlags::default(),
            averaging: PositionAveraging::PowerEnergy,
        },
        target,
        grid_hz: grid,
        constraints: AutoEqConstraints::default(),
        weights: None,
    }
}

fn band_curve(grid: &[f64], center_hz: f64, gain_db: f64, bandwidth_oct: f64) -> Vec<f64> {
    peq_response_db(
        grid,
        center_hz,
        gain_db,
        Bandwidth::Octaves(bandwidth_oct),
        FS,
    )
    .expect("nominal band response")
}

fn sum_curves(curves: &[Vec<f64>]) -> Vec<f64> {
    let len = curves[0].len();
    let mut out = vec![0.0_f64; len];
    for curve in curves {
        for (out_value, value) in out.iter_mut().zip(curve) {
            *out_value += value;
        }
    }
    out
}

fn expect_proposal(input: &AutoEqInput) -> AutoEqProposal {
    match optimize_auto_eq(input) {
        AutoEqResult::Proposal(proposal) => *proposal,
        AutoEqResult::Refused(refusal) => {
            panic!("expected proposal, got refusal: {refusal}");
        }
    }
}

fn expect_refusal(input: &AutoEqInput) -> AutoEqRefusal {
    match optimize_auto_eq(input) {
        AutoEqResult::Refused(refusal) => refusal,
        AutoEqResult::Proposal(_) => panic!("expected refusal, got proposal"),
    }
}

fn has_reason<F: Fn(&RefusalReason) -> bool>(refusal: &AutoEqRefusal, predicate: F) -> bool {
    refusal.reasons.iter().any(predicate)
}

fn assert_finite_proposal(proposal: &AutoEqProposal) {
    assert!(proposal.metrics.baseline.weighted_rms_error_db.is_finite());
    assert!(proposal.metrics.proposed.weighted_rms_error_db.is_finite());
    for band in &proposal.bands {
        assert!(band.frequency_hz.is_finite());
        assert!(band.gain_db.is_finite());
        assert!(band.bandwidth_oct.is_finite());
        assert!(band.q.is_finite());
        assert!(band.frequency_hz > 0.0);
        assert!(band.bandwidth_oct > 0.0);
        assert!(band.q > 0.0);
    }
    for value in &proposal.metrics.correction_db {
        assert!(value.is_finite());
    }
    for value in &proposal.metrics.proposed_modeled_db {
        assert!(value.is_finite());
    }
    for value in &proposal.metrics.proposed_error_db {
        assert!(value.is_finite());
    }
}

#[test]
fn no_op_flat_response_returns_clear_status_and_proposal_flags() {
    let grid = analysis_grid(120);
    let measured = vec![0.0_f64; grid.len()];
    let input = make_input(grid.clone(), measured.clone());
    let proposal = expect_proposal(&input);

    assert_eq!(proposal.status, ProposalStatus::NoCorrectionNeeded);
    assert_eq!(proposal.stop_reason, StopReason::NoCorrectionNeeded);
    assert!(proposal.bands.is_empty());
    assert_eq!(proposal.filter_count, 0);
    assert_eq!(proposal.optimizer.iterations, 0);
    assert_eq!(proposal.optimizer.candidate_evaluations, 0);

    assert_eq!(proposal.proposal_version, AUTO_EQ_PROPOSAL_VERSION);
    assert_eq!(proposal.classification, AUTO_EQ_CLASSIFICATION);
    assert_eq!(proposal.label, AUTO_EQ_LABEL);
    assert_eq!(proposal.policy_note, AUTO_EQ_POLICY_NOTE);
    assert_eq!(proposal.model, PEQ_RESPONSE_MODEL);
    assert_eq!(proposal.flags.model_label, PEQ_RESPONSE_LABEL);

    assert!(proposal.flags.proposal_only);
    assert!(proposal.flags.requires_user_review);
    assert!(!proposal.flags.auto_apply);
    assert!(proposal.flags.hardware_gate_required);
    assert!(!proposal.flags.measured_before_after);
    assert!(!proposal.flags.dsp_effect_verified);
    assert!(!proposal.flags.hardware_validated);
    assert!(!proposal.flags.input_calibrated_spl);
    assert!(!proposal.effective_measurement.calibrated_spl);
    assert!(proposal.effective_measurement.uncalibrated_relative);

    assert!(
        proposal
            .warnings
            .contains(&ProposalWarning::UncalibratedRelativeInput)
    );
    assert!(
        proposal
            .warnings
            .contains(&ProposalWarning::NominalModelUnmeasured)
    );
    assert!(
        proposal
            .warnings
            .contains(&ProposalWarning::NoMeasuredBeforeAfter)
    );
    assert!(
        proposal
            .warnings
            .contains(&ProposalWarning::UncertaintyNotSupplied)
    );
    assert_eq!(
        proposal.uncertainty.confidence,
        ResidualConfidence::UncertaintyNotSupplied
    );
    assert!(!proposal.uncertainty.supplied);

    assert_eq!(proposal.metrics.baseline_modeled_db, measured);
    assert_eq!(proposal.metrics.proposed_modeled_db, measured);
    assert!(proposal.metrics.correction_db.iter().all(|v| *v == 0.0));
    assert!(proposal.residual_issues.is_empty());
    assert!(proposal.metrics.baseline.weighted_rms_error_db <= 1e-12);
    assert!(proposal.metrics.proposed.weighted_rms_error_db <= 1e-12);
    assert_finite_proposal(&proposal);
}

#[test]
fn broad_peak_proposal_reduces_modeled_error_and_respects_constraints() {
    let grid = analysis_grid(140);
    let measured = band_curve(&grid, 1000.0, 8.0, 1.0);
    let input = make_input(grid.clone(), measured.clone());
    let proposal = expect_proposal(&input);
    assert_finite_proposal(&proposal);

    assert!(!proposal.bands.is_empty());
    assert_eq!(proposal.filter_count, proposal.bands.len());
    assert!(proposal.metrics.baseline.weighted_rms_error_db > 0.5);
    assert!(
        proposal.metrics.proposed.weighted_rms_error_db
            < proposal.metrics.baseline.weighted_rms_error_db * 0.5
    );
    assert!(proposal.metrics.weighted_rms_improvement_db > 0.0);
    assert!(proposal.metrics.max_abs_improvement_db > 0.0);
    assert!(
        proposal.metrics.proposed.max_abs_error_db < proposal.metrics.baseline.max_abs_error_db
    );
    assert_eq!(
        proposal.metrics.weighted_rms_improvement_db,
        proposal.metrics.baseline.weighted_rms_error_db
            - proposal.metrics.proposed.weighted_rms_error_db
    );

    let constraints = &proposal.constraints;
    let mut slots = Vec::new();
    for band in &proposal.bands {
        assert!(band.frequency_hz >= constraints.min_frequency_hz);
        assert!(band.frequency_hz <= constraints.max_frequency_hz);
        assert!(band.frequency_hz < FS / 2.0);
        assert!(band.gain_db >= -constraints.max_cut_db);
        assert!(band.gain_db <= constraints.max_boost_db);
        assert!(band.bandwidth_oct >= constraints.min_bandwidth_oct);
        assert!(band.bandwidth_oct <= constraints.max_bandwidth_oct);
        if band.gain_db > 0.0 {
            assert!(band.bandwidth_oct >= constraints.min_boost_bandwidth_oct);
            assert_eq!(band.direction, BandDirection::Boost);
        } else {
            assert_eq!(band.direction, BandDirection::Cut);
        }
        let expected_q = bandwidth_oct_to_q(band.bandwidth_oct).expect("q");
        assert!((band.q - expected_q).abs() <= 1e-12);
        assert!(band.proposed_slot < constraints.available_band_slots);
        assert!(!constraints.blocked_slots.contains(&band.proposed_slot));
        assert!(!slots.contains(&band.proposed_slot));
        slots.push(band.proposed_slot);
    }
    assert!(proposal.bands.len() <= constraints.max_filter_count);
    assert!(proposal.optimizer.iterations <= constraints.max_iterations);
    assert!(
        proposal
            .bands
            .iter()
            .any(|band| band.direction == BandDirection::Cut)
    );
    assert!(proposal.bands.iter().any(|band| {
        band.direction == BandDirection::Cut
            && band.frequency_hz >= 500.0
            && band.frequency_hz <= 2000.0
            && band.gain_db <= -3.0
    }));
    assert!(
        proposal.metrics.proposed.total_positive_gain_db <= constraints.max_total_boost_db + 1e-9
    );
    assert!(
        proposal.metrics.proposed.predicted_max_boost_db
            <= constraints.max_predicted_boost_db + 1e-9
    );

    // Baseline is the measured response unchanged; proposed = baseline + correction.
    assert_eq!(proposal.metrics.baseline_modeled_db, measured);
    assert_eq!(
        proposal.metrics.baseline_modeled_db,
        input.measurement.positions[0].magnitude_db
    );
    for index in 0..grid.len() {
        let expected = measured[index] + proposal.metrics.correction_db[index];
        assert!((proposal.metrics.proposed_modeled_db[index] - expected).abs() <= 1e-9);
        assert!(
            (proposal.metrics.proposed_error_db[index]
                - proposal.metrics.proposed_modeled_db[index])
                .abs()
                <= 1e-9
        );
    }

    // Replay the proposed bands through the shared RBJ cascade model.
    let specs: Vec<PeqBandSpec> = proposal
        .bands
        .iter()
        .map(|band| {
            PeqBandSpec::new(
                band.frequency_hz,
                band.gain_db,
                Bandwidth::Octaves(band.bandwidth_oct),
            )
        })
        .collect();
    let replayed = peq_cascade_db_sum(&grid, &specs, FS).expect("cascade replay");
    for (actual, expected) in replayed.iter().zip(&proposal.metrics.correction_db) {
        assert!((actual - expected).abs() <= 1e-9);
    }
}

#[test]
fn narrow_deep_cancellation_is_not_filled_with_huge_or_narrow_boost() {
    let grid = analysis_grid(360);
    let measured = band_curve(&grid, 2500.0, -18.0, 0.1);
    let input = make_input(grid.clone(), measured);
    let proposal = expect_proposal(&input);
    assert_finite_proposal(&proposal);

    let constraints = &proposal.constraints;
    for band in &proposal.bands {
        assert!(band.gain_db <= constraints.max_boost_db + 1e-9);
        assert!(band.gain_db >= -constraints.max_cut_db - 1e-9);
        if band.gain_db > 0.0 {
            assert!(
                band.bandwidth_oct >= constraints.min_boost_bandwidth_oct - 1e-9,
                "narrow boost proposed: {band:?}"
            );
            assert!(
                band.gain_db <= constraints.max_boost_db + 1e-9,
                "excessive boost proposed: {band:?}"
            );
        }
    }
    assert!(
        proposal.metrics.proposed.total_positive_gain_db <= constraints.max_total_boost_db + 1e-9
    );
    assert!(
        proposal.metrics.proposed.predicted_max_boost_db
            <= constraints.max_predicted_boost_db + 1e-9
    );
    assert!(
        proposal.metrics.proposed.min_residual_db <= -6.0,
        "deep cancellation should not be promised flat"
    );
    assert!(
        proposal.residual_issues.iter().any(|issue| matches!(
            issue.reason,
            ResidualReason::DeepCancellationNotFilled
                | ResidualReason::BoostBudgetExhausted
                | ResidualReason::NarrowNotchBoostExcluded
        )),
        "expected deep-cancellation/budget reason, got {:?}",
        proposal.residual_issues
    );
}

#[test]
fn editable_control_point_target_overrides_global_and_changes_proposal() {
    let grid = analysis_grid(120);
    let measured = vec![0.0_f64; grid.len()];

    let global_input = make_input(grid.clone(), measured.clone());
    let global_proposal = expect_proposal(&global_input);
    assert!(global_proposal.bands.is_empty());

    let mut edited_input = make_input(grid.clone(), measured);
    edited_input.target = TargetSpec {
        curve: TargetCurve::ControlPoints {
            frequencies_hz: vec![20.0, 1000.0, 20_000.0],
            values_db: vec![6.0, 0.0, -6.0],
        },
        source: TargetSource::UserEdited,
        label: Some("user-house-tilt".to_owned()),
    };
    let proposal = expect_proposal(&edited_input);
    assert_finite_proposal(&proposal);

    assert_eq!(proposal.target_used.source, TargetSource::UserEdited);
    assert!(proposal.target_used.overrides_global_target);
    assert_eq!(
        proposal.target_used.label.as_deref(),
        Some("user-house-tilt")
    );
    assert_eq!(
        proposal.target_used.control_point_frequencies_hz.as_deref(),
        Some(&[20.0, 1000.0, 20_000.0][..])
    );
    assert_eq!(
        proposal.target_used.control_point_values_db.as_deref(),
        Some(&[6.0, 0.0, -6.0][..])
    );
    assert_eq!(proposal.target_used.frequencies_hz, grid);
    assert!((proposal.target_used.target_db[0] - 6.0).abs() <= 1e-9);
    assert!((proposal.target_used.target_db[grid.len() - 1] + 6.0).abs() <= 1e-9);
    assert!(!proposal.bands.is_empty());
    assert!(
        proposal.metrics.proposed.weighted_rms_error_db
            < proposal.metrics.baseline.weighted_rms_error_db
    );
    assert_ne!(proposal.bands, global_proposal.bands);
}

#[test]
fn multi_position_averaging_strategies_and_uncertainty_combination() {
    let grid = analysis_grid(40);
    let n = grid.len();
    let pos1 = MeasurementPosition {
        frequencies_hz: grid.clone(),
        magnitude_db: vec![0.0_f64; n],
        uncertainty_db: Some(vec![1.0_f64; n]),
    };
    let pos2 = MeasurementPosition {
        frequencies_hz: grid.clone(),
        magnitude_db: vec![6.0_f64; n],
        uncertainty_db: Some(vec![3.0_f64; n]),
    };

    let mut arithmetic = make_input(grid.clone(), vec![0.0_f64; n]);
    arithmetic.measurement.positions = vec![pos1.clone(), pos2.clone()];
    arithmetic.measurement.averaging = PositionAveraging::ArithmeticDb;
    let proposal = expect_proposal(&arithmetic);
    assert_eq!(proposal.effective_measurement.position_count, 2);
    assert_eq!(
        proposal.effective_measurement.averaging,
        PositionAveraging::ArithmeticDb
    );
    for value in &proposal.effective_measurement.measured_db {
        assert!((value - 3.0).abs() <= 1e-12);
    }
    let expected_uncertainty = 10.0_f64.sqrt() / 2.0;
    for value in proposal
        .effective_measurement
        .uncertainty_db
        .as_ref()
        .expect("combined uncertainty")
    {
        assert!((value - expected_uncertainty).abs() <= 1e-12);
    }
    assert!(proposal.uncertainty.supplied);
    assert!(
        (proposal.uncertainty.max_uncertainty_db.expect("max") - expected_uncertainty).abs()
            <= 1e-12
    );
    assert_eq!(
        proposal
            .uncertainty
            .points_within_uncertainty
            .expect("within")
            + proposal
                .uncertainty
                .points_beyond_uncertainty
                .expect("beyond"),
        n
    );

    let mut power = make_input(grid.clone(), vec![0.0_f64; n]);
    power.measurement.positions = vec![pos1, pos2];
    power.measurement.averaging = PositionAveraging::PowerEnergy;
    let power_proposal = expect_proposal(&power);
    let expected_power_db = 10.0 * ((1.0 + 10.0_f64.powf(0.6)) / 2.0).log10();
    assert!(expected_power_db > 3.0);
    for value in &power_proposal.effective_measurement.measured_db {
        assert!((value - expected_power_db).abs() <= 1e-9);
    }
}

#[test]
fn incompatible_multi_position_inputs_are_refused() {
    let grid = analysis_grid(40);
    let n = grid.len();
    let pos1 = MeasurementPosition {
        frequencies_hz: grid.clone(),
        magnitude_db: vec![0.0_f64; n],
        uncertainty_db: None,
    };
    let pos2_bad_grid = MeasurementPosition {
        frequencies_hz: grid[..n - 1].to_vec(),
        magnitude_db: vec![0.0_f64; n - 1],
        uncertainty_db: None,
    };
    let mut input = make_input(grid.clone(), vec![0.0_f64; n]);
    input.measurement.positions = vec![pos1.clone(), pos2_bad_grid];
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::IncompatiblePositionGrids { .. }
    )));
    assert!(!refusal.proposal_created);
    assert!(!refusal.hardware_write_attempted);
    assert!(!refusal.auto_apply);

    let pos2_with_uncertainty = MeasurementPosition {
        frequencies_hz: grid.clone(),
        magnitude_db: vec![0.0_f64; n],
        uncertainty_db: Some(vec![1.0_f64; n]),
    };
    let mut input = make_input(grid.clone(), vec![0.0_f64; n]);
    input.measurement.positions = vec![pos1, pos2_with_uncertainty];
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::IncompatibleUncertaintyAcrossPositions
    )));

    let mut input = make_input(grid.clone(), vec![0.0_f64; n]);
    input.measurement.flags.units = MeasurementUnits::LinearMagnitude;
    let refusal = expect_refusal(&input);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::IncompatibleUnits { .. }
    )));
}

#[test]
fn uncalibrated_phone_mic_remains_labeled_uncalibrated() {
    let grid = analysis_grid(40);
    let mut input = make_input(grid.clone(), vec![0.0_f64; grid.len()]);
    input.measurement.flags.phone_mic = true;
    input.measurement.flags.calibrated_spl = false;
    input.measurement.flags.calibration_validated = false;
    let proposal = expect_proposal(&input);
    assert!(!proposal.flags.input_calibrated_spl);
    assert!(!proposal.effective_measurement.calibrated_spl);
    assert!(proposal.effective_measurement.uncalibrated_relative);
    assert!(proposal.effective_measurement.flags.phone_mic);
    assert!(
        proposal
            .warnings
            .contains(&ProposalWarning::UncalibratedRelativeInput)
    );
}

#[test]
fn cuts_only_mode_forbids_boosts_and_reports_cut_only_stop() {
    let grid = analysis_grid(120);
    let mut cuts_only = make_input(grid.clone(), band_curve(&grid, 3000.0, -8.0, 1.0));
    cuts_only.constraints.cuts_only = true;
    let proposal = expect_proposal(&cuts_only);
    assert_finite_proposal(&proposal);
    assert!(proposal.bands.is_empty());
    assert_eq!(proposal.status, ProposalStatus::NoImprovingBandFound);
    assert_eq!(proposal.stop_reason, StopReason::CutOnly);
    assert!(proposal.warnings.contains(&ProposalWarning::CutsOnlyMode));
    assert!(
        proposal
            .residual_issues
            .iter()
            .any(|issue| issue.reason == ResidualReason::CutOnlyMode)
    );

    let mixed = sum_curves(&[
        band_curve(&grid, 800.0, 8.0, 1.0),
        band_curve(&grid, 5000.0, -8.0, 1.0),
    ]);
    let mut cuts_input = make_input(grid.clone(), mixed);
    cuts_input.constraints.cuts_only = true;
    let mixed_proposal = expect_proposal(&cuts_input);
    for band in &mixed_proposal.bands {
        assert!(band.gain_db <= 0.0);
        assert_eq!(band.direction, BandDirection::Cut);
    }
    assert_eq!(mixed_proposal.metrics.proposed.total_positive_gain_db, 0.0);
    assert_eq!(mixed_proposal.metrics.proposed.predicted_max_boost_db, 0.0);
    assert!(
        mixed_proposal
            .warnings
            .contains(&ProposalWarning::CutsOnlyMode)
    );
}

#[test]
fn boost_budget_caps_positive_gain_and_predicted_boost() {
    let grid = analysis_grid(120);
    let mut input = make_input(grid.clone(), band_curve(&grid, 3000.0, -12.0, 1.0));
    input.constraints.max_total_boost_db = 2.0;
    input.constraints.max_predicted_boost_db = 2.0;
    input.constraints.max_boost_db = 6.0;
    let proposal = expect_proposal(&input);
    assert_finite_proposal(&proposal);

    assert!(
        proposal.metrics.proposed.total_positive_gain_db <= 2.0 + 1e-9,
        "total positive gain {}",
        proposal.metrics.proposed.total_positive_gain_db
    );
    assert!(
        proposal.metrics.proposed.predicted_max_boost_db <= 2.0 + 1e-9,
        "predicted max boost {}",
        proposal.metrics.proposed.predicted_max_boost_db
    );
    for band in &proposal.bands {
        assert!(band.gain_db <= input.constraints.max_boost_db + 1e-9);
    }
    assert_eq!(proposal.stop_reason, StopReason::BoostBudget);
    assert!(
        proposal
            .warnings
            .contains(&ProposalWarning::BoostBudgetLimited)
    );
    assert!(proposal.residual_issues.iter().any(|issue| matches!(
        issue.reason,
        ResidualReason::BoostBudgetExhausted | ResidualReason::DeepCancellationNotFilled
    )));
}

#[test]
fn filter_count_limit_and_constraint_ranges_and_blocked_slots_are_respected() {
    let grid = analysis_grid(120);
    let mixed = sum_curves(&[
        band_curve(&grid, 500.0, 6.0, 0.5),
        band_curve(&grid, 3000.0, -6.0, 0.5),
        band_curve(&grid, 15_000.0, 5.0, 0.5),
    ]);
    let mut input = make_input(grid.clone(), mixed);
    input.constraints.min_frequency_hz = 100.0;
    input.constraints.max_frequency_hz = 5_000.0;
    input.constraints.max_boost_db = 3.0;
    input.constraints.max_cut_db = 4.0;
    input.constraints.min_bandwidth_oct = 0.5;
    input.constraints.max_bandwidth_oct = 2.0;
    input.constraints.min_boost_bandwidth_oct = 1.0;
    input.constraints.available_band_slots = 6;
    input.constraints.blocked_slots = vec![0, 2, 5];
    input.constraints.max_filter_count = 2;
    input.constraints.min_frequency_separation_oct = 0.5;
    let proposal = expect_proposal(&input);
    assert_finite_proposal(&proposal);
    let constraints = &proposal.constraints;
    assert!(proposal.bands.len() <= 2);
    assert!(proposal.filter_count <= 2);
    let mut slots = Vec::new();
    for band in &proposal.bands {
        assert!(band.frequency_hz >= 100.0);
        assert!(band.frequency_hz <= 5_000.0);
        assert!(band.gain_db >= -4.0 - 1e-9);
        assert!(band.gain_db <= 3.0 + 1e-9);
        assert!(band.bandwidth_oct >= 0.5 - 1e-9);
        assert!(band.bandwidth_oct <= 2.0 + 1e-9);
        if band.gain_db > 0.0 {
            assert!(band.bandwidth_oct >= 1.0 - 1e-9);
        }
        assert!(!constraints.blocked_slots.contains(&band.proposed_slot));
        assert!(band.proposed_slot < 6);
        assert!(!slots.contains(&band.proposed_slot));
        slots.push(band.proposed_slot);
    }
    for i in 0..proposal.bands.len() {
        for j in (i + 1)..proposal.bands.len() {
            let distance = (proposal.bands[i].frequency_hz / proposal.bands[j].frequency_hz)
                .log2()
                .abs();
            assert!(distance >= 0.5 - 1e-9);
        }
    }
    if proposal.bands.len() == 2
        && proposal.metrics.proposed.weighted_rms_error_db > constraints.convergence_tolerance_db
    {
        assert_eq!(proposal.stop_reason, StopReason::FilterLimit);
    }

    let mut single = make_input(grid.clone(), mixed_with_filter_limit(&grid));
    single.constraints.max_filter_count = 1;
    let single_proposal = expect_proposal(&single);
    assert!(single_proposal.bands.len() <= 1);
    assert!(single_proposal.filter_count <= 1);
    if single_proposal.metrics.proposed.weighted_rms_error_db
        > single.constraints.convergence_tolerance_db
    {
        assert_eq!(single_proposal.stop_reason, StopReason::FilterLimit);
    }
}

fn mixed_with_filter_limit(grid: &[f64]) -> Vec<f64> {
    sum_curves(&[
        band_curve(grid, 500.0, 6.0, 0.5),
        band_curve(grid, 3000.0, -6.0, 0.5),
    ])
}

#[test]
fn invalid_measurement_flags_and_data_return_typed_refusals() {
    let grid = analysis_grid(40);
    let n = grid.len();
    let base = make_input(grid.clone(), vec![0.0_f64; n]);

    let mut clipping = base.clone();
    clipping.measurement.flags.clipping_detected = true;
    assert!(has_reason(&expect_refusal(&clipping), |reason| matches!(
        reason,
        RefusalReason::ClippingDetected
    )));

    let mut low_snr = base.clone();
    low_snr.measurement.flags.low_snr_or_noise_floor_failure = true;
    assert!(has_reason(&expect_refusal(&low_snr), |reason| matches!(
        reason,
        RefusalReason::LowSnrOrNoiseFloorFailure
    )));

    let mut unvalidated = base.clone();
    unvalidated.measurement.flags.calibrated_spl = true;
    unvalidated.measurement.flags.calibration_validated = false;
    assert!(has_reason(
        &expect_refusal(&unvalidated),
        |reason| matches!(reason, RefusalReason::UnvalidatedCalibrationClaim)
    ));

    let mut phone_calibrated = base.clone();
    phone_calibrated.measurement.flags.calibrated_spl = true;
    phone_calibrated.measurement.flags.calibration_validated = true;
    phone_calibrated.measurement.flags.phone_mic = true;
    assert!(has_reason(
        &expect_refusal(&phone_calibrated),
        |reason| matches!(reason, RefusalReason::IncompatibleCalibration { .. })
    ));

    let mut non_finite = base.clone();
    non_finite.measurement.positions[0].magnitude_db[2] = f64::NAN;
    assert!(has_reason(&expect_refusal(&non_finite), |reason| matches!(
        reason,
        RefusalReason::NonFiniteValue { .. }
    )));

    let mut non_monotonic = base.clone();
    non_monotonic.measurement.positions[0].frequencies_hz = vec![20.0, 1000.0, 500.0, 20_000.0];
    assert!(has_reason(
        &expect_refusal(&non_monotonic),
        |reason| matches!(reason, RefusalReason::NonMonotonicGrid { .. })
    ));

    let mut duplicate = base.clone();
    duplicate.measurement.positions[0].frequencies_hz = vec![20.0, 100.0, 100.0, 1000.0];
    duplicate.grid_hz = vec![20.0, 100.0, 100.0, 1000.0];
    assert!(has_reason(&expect_refusal(&duplicate), |reason| matches!(
        reason,
        RefusalReason::DuplicateFrequency { .. }
    )));

    let mut too_few = base.clone();
    too_few.measurement.positions[0].frequencies_hz = vec![20.0, 1000.0, 20_000.0];
    too_few.measurement.positions[0].magnitude_db = vec![0.0; 3];
    assert!(has_reason(&expect_refusal(&too_few), |reason| matches!(
        reason,
        RefusalReason::InsufficientMeasurementPoints { .. }
    )));

    let mut bad_uncertainty = base.clone();
    bad_uncertainty.measurement.positions[0].uncertainty_db = Some(vec![-1.0; n]);
    assert!(has_reason(
        &expect_refusal(&bad_uncertainty),
        |reason| matches!(reason, RefusalReason::InvalidUncertainty { .. })
    ));

    let mut bad_rate = base.clone();
    bad_rate.sample_rate_hz = 0.0;
    assert!(has_reason(&expect_refusal(&bad_rate), |reason| matches!(
        reason,
        RefusalReason::InvalidSampleRate { .. }
    )));

    let mut incompatible_rate = base.clone();
    incompatible_rate.measurement.flags.sample_rate_hz = Some(44_100.0);
    assert!(has_reason(
        &expect_refusal(&incompatible_rate),
        |reason| matches!(reason, RefusalReason::IncompatibleSampleRate { .. })
    ));

    let mut above_nyquist = base.clone();
    above_nyquist.measurement.positions[0].frequencies_hz = vec![20.0, 1000.0, 20_000.0, 30_000.0];
    above_nyquist.grid_hz = vec![20.0, 1000.0, 20_000.0, 30_000.0];
    assert!(has_reason(
        &expect_refusal(&above_nyquist),
        |reason| matches!(reason, RefusalReason::FrequencyAboveNyquist { .. })
    ));

    let mut missing = base.clone();
    missing.measurement.positions.clear();
    assert!(has_reason(&expect_refusal(&missing), |reason| matches!(
        reason,
        RefusalReason::MissingMeasurement
    )));

    let mut huge_measured = base;
    huge_measured.measurement.positions[0].magnitude_db[0] = MAX_ABS_LEVEL_DB + 100.0;
    assert!(has_reason(
        &expect_refusal(&huge_measured),
        |reason| matches!(reason, RefusalReason::InputLevelOutOfRange { .. })
    ));
}

#[test]
fn invalid_targets_constraints_grids_and_weights_return_typed_refusals() {
    let grid = analysis_grid(40);
    let n = grid.len();
    let base = make_input(grid.clone(), vec![0.0_f64; n]);

    let mut empty_grid = base.clone();
    empty_grid.grid_hz = Vec::new();
    empty_grid.measurement.positions[0].frequencies_hz = Vec::new();
    empty_grid.measurement.positions[0].magnitude_db = Vec::new();
    empty_grid.target.curve = TargetCurve::PerGrid {
        values_db: Vec::new(),
    };
    assert!(has_reason(&expect_refusal(&empty_grid), |reason| matches!(
        reason,
        RefusalReason::InsufficientGridPoints { .. }
    )));

    let mut dc_grid = base.clone();
    dc_grid.grid_hz = vec![0.0, 100.0, 1000.0, 10_000.0];
    dc_grid.measurement.positions[0].frequencies_hz = dc_grid.grid_hz.clone();
    dc_grid.measurement.positions[0].magnitude_db = vec![0.0; 4];
    dc_grid.target.curve = TargetCurve::PerGrid {
        values_db: vec![0.0; 4],
    };
    assert!(has_reason(&expect_refusal(&dc_grid), |reason| matches!(
        reason,
        RefusalReason::NonPositiveValue { .. }
    )));

    let mut tiny_grid = base.clone();
    tiny_grid.grid_hz = vec![0.001, 0.002, 0.003, 0.004];
    tiny_grid.measurement.positions[0].frequencies_hz = tiny_grid.grid_hz.clone();
    tiny_grid.measurement.positions[0].magnitude_db = vec![0.0; 4];
    tiny_grid.target.curve = TargetCurve::PerGrid {
        values_db: vec![0.0; 4],
    };
    assert!(has_reason(&expect_refusal(&tiny_grid), |reason| matches!(
        reason,
        RefusalReason::NoEligibleFilterFrequencies { .. }
    )));

    let mut grid_outside = base.clone();
    grid_outside.grid_hz = vec![10.0, 100.0, 1000.0, 10_000.0];
    grid_outside.target.curve = TargetCurve::PerGrid {
        values_db: vec![0.0; 4],
    };
    assert!(has_reason(
        &expect_refusal(&grid_outside),
        |reason| matches!(reason, RefusalReason::GridOutsideMeasurementRange { .. })
    ));

    let mut target_length = base.clone();
    target_length.target.curve = TargetCurve::PerGrid {
        values_db: vec![0.0; n - 1],
    };
    assert!(has_reason(
        &expect_refusal(&target_length),
        |reason| matches!(reason, RefusalReason::LengthMismatch { .. })
    ));

    let mut target_range = base.clone();
    target_range.target.curve = TargetCurve::ControlPoints {
        frequencies_hz: vec![100.0, 1000.0, 10_000.0],
        values_db: vec![0.0, 0.0, 0.0],
    };
    assert!(has_reason(
        &expect_refusal(&target_range),
        |reason| matches!(reason, RefusalReason::InvalidTargetCurve { .. })
    ));

    let mut target_non_monotonic = base.clone();
    target_non_monotonic.target.curve = TargetCurve::ControlPoints {
        frequencies_hz: vec![20.0, 1000.0, 500.0, 20_000.0],
        values_db: vec![0.0; 4],
    };
    assert!(has_reason(
        &expect_refusal(&target_non_monotonic),
        |reason| matches!(reason, RefusalReason::InvalidTargetCurve { .. })
    ));

    let mut huge_target = base.clone();
    huge_target.target.curve = TargetCurve::PerGrid {
        values_db: vec![1.0e6; n],
    };
    assert!(has_reason(
        &expect_refusal(&huge_target),
        |reason| matches!(reason, RefusalReason::InputLevelOutOfRange { .. })
    ));

    let mut bad_weight_len = base.clone();
    bad_weight_len.weights = Some(vec![1.0; n - 1]);
    assert!(has_reason(
        &expect_refusal(&bad_weight_len),
        |reason| matches!(reason, RefusalReason::LengthMismatch { .. })
    ));

    let mut zero_weights = base.clone();
    zero_weights.weights = Some(vec![0.0; n]);
    assert!(has_reason(
        &expect_refusal(&zero_weights),
        |reason| matches!(reason, RefusalReason::InvalidWeights { .. })
    ));

    let mut huge_weights = base.clone();
    huge_weights.weights = Some(vec![f64::MAX; n]);
    assert!(has_reason(
        &expect_refusal(&huge_weights),
        |reason| matches!(reason, RefusalReason::InvalidWeights { .. })
    ));

    let mut bad_boost = base.clone();
    bad_boost.constraints.max_boost_db = 20.0;
    assert!(has_reason(&expect_refusal(&bad_boost), |reason| matches!(
        reason,
        RefusalReason::InvalidConstraints {
            field: "max_boost_db",
            ..
        }
    )));

    let mut bad_min_freq = base.clone();
    bad_min_freq.constraints.min_frequency_hz = 10.0;
    assert!(has_reason(
        &expect_refusal(&bad_min_freq),
        |reason| matches!(
            reason,
            RefusalReason::InvalidConstraints {
                field: "min_frequency_hz",
                ..
            }
        )
    ));

    let mut bad_max_freq = base.clone();
    bad_max_freq.constraints.max_frequency_hz = 25_000.0;
    assert!(has_reason(
        &expect_refusal(&bad_max_freq),
        |reason| matches!(
            reason,
            RefusalReason::InvalidConstraints {
                field: "max_frequency_hz",
                ..
            }
        )
    ));

    let mut bad_bandwidth = base.clone();
    bad_bandwidth.constraints.min_bandwidth_oct = 0.01;
    assert!(has_reason(
        &expect_refusal(&bad_bandwidth),
        |reason| matches!(
            reason,
            RefusalReason::InvalidConstraints {
                field: "min_bandwidth_oct",
                ..
            }
        )
    ));

    let mut bad_filter_count = base.clone();
    bad_filter_count.constraints.max_filter_count = 40;
    assert!(has_reason(
        &expect_refusal(&bad_filter_count),
        |reason| matches!(
            reason,
            RefusalReason::InvalidConstraints {
                field: "max_filter_count",
                ..
            }
        )
    ));

    let mut bad_blocked = base.clone();
    bad_blocked.constraints.blocked_slots = vec![0, 0];
    assert!(has_reason(
        &expect_refusal(&bad_blocked),
        |reason| matches!(
            reason,
            RefusalReason::InvalidConstraints {
                field: "blocked_slots",
                ..
            }
        )
    ));

    let mut bad_iterations = base.clone();
    bad_iterations.constraints.max_iterations = 0;
    assert!(has_reason(
        &expect_refusal(&bad_iterations),
        |reason| matches!(
            reason,
            RefusalReason::InvalidConstraints {
                field: "max_iterations",
                ..
            }
        )
    ));

    let mut empty_gain = base;
    empty_gain.constraints.max_boost_db = 0.0;
    empty_gain.constraints.max_cut_db = 0.0;
    assert!(has_reason(&expect_refusal(&empty_gain), |reason| matches!(
        reason,
        RefusalReason::InvalidConstraints {
            field: "max_cut_db",
            ..
        }
    )));
}

#[test]
fn pathological_grids_are_handled_safely_without_panicking() {
    // A grid that ends exactly at Nyquist is valid and handled deterministically.
    let grid = vec![100.0, 1000.0, 10_000.0, 24_000.0];
    let mut nyquist_input = make_input(grid.clone(), vec![0.0_f64; 4]);
    nyquist_input.measurement.positions[0].frequencies_hz = grid;
    nyquist_input.target.curve = TargetCurve::PerGrid {
        values_db: vec![0.0; 4],
    };
    match optimize_auto_eq(&nyquist_input) {
        AutoEqResult::Proposal(proposal) => assert_finite_proposal(&proposal),
        AutoEqResult::Refused(refusal) => assert!(!refusal.reasons.is_empty()),
    }

    // A single-point grid is refused, not panicked on.
    let mut single = make_input(analysis_grid(4), vec![0.0; 4]);
    single.grid_hz = vec![1000.0];
    single.measurement.positions[0].frequencies_hz = vec![1000.0];
    single.measurement.positions[0].magnitude_db = vec![0.0];
    single.target.curve = TargetCurve::PerGrid {
        values_db: vec![0.0],
    };
    let refusal = expect_refusal(&single);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::InsufficientGridPoints { .. }
            | RefusalReason::InsufficientMeasurementPoints { .. }
    )));
}

#[test]
fn uncertainty_summary_and_explicit_weights_are_reported_truthfully() {
    let grid = analysis_grid(60);
    let n = grid.len();

    let mut flat = make_input(grid.clone(), vec![0.0_f64; n]);
    flat.measurement.positions[0].uncertainty_db = Some(vec![0.5_f64; n]);
    flat.weights = Some(vec![2.0_f64; n]);
    let proposal = expect_proposal(&flat);
    assert_eq!(proposal.effective_measurement.weights, vec![2.0_f64; n]);
    assert!(proposal.uncertainty.supplied);
    assert_eq!(proposal.uncertainty.max_uncertainty_db, Some(0.5));
    assert_eq!(proposal.uncertainty.points_within_uncertainty, Some(n));
    assert_eq!(proposal.uncertainty.points_beyond_uncertainty, Some(0));
    assert_eq!(
        proposal.uncertainty.confidence,
        ResidualConfidence::WithinMeasurementUncertainty
    );
    assert!(
        !proposal
            .warnings
            .contains(&ProposalWarning::UncertaintyNotSupplied)
    );

    let peak = band_curve(&grid, 1000.0, 6.0, 1.0);
    let mut beyond = make_input(grid, peak);
    beyond.measurement.positions[0].uncertainty_db = Some(vec![0.001_f64; n]);
    let proposal = expect_proposal(&beyond);
    assert_eq!(
        proposal.uncertainty.confidence,
        ResidualConfidence::BeyondMeasurementUncertainty
    );
    assert!(proposal.uncertainty.points_beyond_uncertainty.unwrap_or(0) > 0);
}

#[test]
fn repeatability_bounded_iterations_and_exports_are_deterministic() {
    let grid = analysis_grid(120);
    let measured = band_curve(&grid, 1000.0, 8.0, 1.0);
    let input = make_input(grid.clone(), measured);
    let first = optimize_auto_eq(&input);
    let second = optimize_auto_eq(&input);
    assert_eq!(first, second);
    let proposal = match &first {
        AutoEqResult::Proposal(proposal) => proposal.clone(),
        AutoEqResult::Refused(refusal) => panic!("unexpected refusal: {refusal}"),
    };

    let json_first = proposal_to_json(&proposal);
    let json_second = proposal_to_json(&proposal);
    assert_eq!(json_first, json_second);
    assert!(json_first.contains("\"proposal_version\":\"zac009-auto-eq-proposal-v1\""));
    assert!(json_first.contains("\"label\":\"proposal-only-nominal-unmeasured\""));
    assert!(json_first.contains("\"proposal_only\":true"));
    assert!(json_first.contains("\"requires_user_review\":true"));
    assert!(json_first.contains("\"auto_apply\":false"));
    assert!(json_first.contains("\"hardware_gate_required\":true"));
    assert!(json_first.contains("\"measured_before_after\":false"));
    assert!(json_first.contains("\"dsp_effect_verified\":false"));
    assert!(json_first.contains("\"hardware_validated\":false"));
    assert!(json_first.contains("\"model_label\":\"nominal-unmeasured\""));
    assert!(json_first.contains("\"constraints\":{"));
    assert!(json_first.contains("\"target\":{"));
    assert!(json_first.contains("\"baseline\":{"));
    assert!(json_first.contains("\"proposed\":{"));
    assert!(json_first.contains("\"uncertainty\":{"));
    assert!(json_first.contains("\"optimizer\":{"));
    assert!(json_first.contains("\"residual_issues\":["));

    let bands_csv_first = proposal_bands_to_csv(&proposal);
    let bands_csv_second = proposal_bands_to_csv(&proposal);
    assert_eq!(bands_csv_first, bands_csv_second);
    let band_lines: Vec<&str> = bands_csv_first.lines().collect();
    assert_eq!(
        band_lines[0],
        "proposed_slot,frequency_hz,gain_db,bandwidth_oct,q,direction"
    );
    assert_eq!(band_lines.len(), proposal.bands.len() + 1);

    let diagnostics_first = proposal_diagnostics_to_csv(&proposal);
    let diagnostics_second = proposal_diagnostics_to_csv(&proposal);
    assert_eq!(diagnostics_first, diagnostics_second);
    let diagnostic_lines: Vec<&str> = diagnostics_first.lines().collect();
    assert_eq!(
        diagnostic_lines[0],
        "frequency_hz,weight,measured_db,target_db,baseline_error_db,proposed_error_db,\
         correction_db,uncertainty_db"
    );
    assert_eq!(diagnostic_lines.len(), grid.len() + 1);

    // Bounded iterations: one greedy iteration can add at most one band.
    let mut capped = make_input(
        analysis_grid(120),
        sum_curves(&[
            band_curve(&analysis_grid(120), 500.0, 6.0, 0.5),
            band_curve(&analysis_grid(120), 3000.0, -6.0, 0.5),
        ]),
    );
    capped.constraints.max_iterations = 1;
    let capped_proposal = expect_proposal(&capped);
    assert!(capped_proposal.optimizer.iterations <= 1);
    assert!(capped_proposal.optimizer.iterations <= capped.constraints.max_iterations);
    assert!(capped_proposal.bands.len() <= 1);
    assert!(capped_proposal.optimizer.candidate_evaluations > 0);
    assert_finite_proposal(&capped_proposal);
}

#[test]
fn imported_measurement_db_position_and_channel_label_flow_into_proposal() {
    let csv = include_str!("fixtures/measurement_synthetic.csv");
    let measurement = zac009_analysis::parse_measurement_csv(csv).expect("fixture CSV");
    let position =
        MeasurementPosition::from_measurement_db(&measurement).expect("dB measurement position");
    let grid = measurement.frequencies_hz.clone();
    let n = grid.len();
    let mut input = make_input(grid, vec![0.0_f64; n]);
    input.measurement.positions = vec![position];
    input.measurement.flags.sample_rate_hz = measurement.metadata.sample_rate_hz;
    input.channel_label = Some("left".to_owned());
    let proposal = expect_proposal(&input);
    assert_eq!(proposal.channel_label.as_deref(), Some("left"));
    assert!(proposal_to_json(&proposal).contains("\"channel\":\"left\""));
    assert!(!proposal.flags.input_calibrated_spl);
    assert!(!proposal.effective_measurement.calibrated_spl);
    assert_finite_proposal(&proposal);
}

#[test]
fn refusal_serialization_is_deterministic_and_marks_no_proposal() {
    let grid = analysis_grid(40);
    let mut input = make_input(grid, vec![0.0; 40]);
    input.measurement.flags.clipping_detected = true;
    let refusal = expect_refusal(&input);
    let json = refusal_to_json(&refusal);
    assert_eq!(json, refusal_to_json(&refusal));
    assert!(json.contains("\"refusal\":true"));
    assert!(json.contains("\"proposal_created\":false"));
    assert!(json.contains("\"hardware_write_attempted\":false"));
    assert!(json.contains("\"auto_apply\":false"));
    assert!(json.contains("clipping"));
}

#[test]
fn target_control_points_above_nyquist_are_refused() {
    let grid = analysis_grid(40);
    let n = grid.len();
    let base = make_input(grid, vec![0.0_f64; n]);

    for (freqs, expected_bad) in [
        (vec![20.0, 100_000.0], 100_000.0_f64),
        (vec![20.0, 24_001.0], 24_001.0_f64),
    ] {
        let mut input = base.clone();
        input.target.curve = TargetCurve::ControlPoints {
            frequencies_hz: freqs,
            values_db: vec![0.0, 0.0],
        };
        let refusal = expect_refusal(&input);
        assert!(
            has_reason(&refusal, |reason| matches!(
                reason,
                RefusalReason::FrequencyAboveNyquist {
                    field: "target control point frequency_hz",
                    frequency_hz,
                    nyquist_hz,
                } if *frequency_hz == expected_bad && *nyquist_hz == 24_000.0
            )),
            "expected Nyquist refusal for {expected_bad} Hz, got {:?}",
            refusal.reasons
        );
    }

    // A control point exactly at Nyquist remains allowed (same boundary as
    // measurement/grid validation) as long as the grid fits its range.
    let mut at_nyquist = base;
    at_nyquist.target.curve = TargetCurve::ControlPoints {
        frequencies_hz: vec![20.0, 24_000.0],
        values_db: vec![0.0, 0.0],
    };
    let proposal = expect_proposal(&at_nyquist);
    assert_finite_proposal(&proposal);
}

#[test]
fn caller_self_declared_calibration_flags_are_flagged_not_treated_as_validated() {
    let grid = analysis_grid(40);
    let n = grid.len();

    // Both true: library accepts the generic caller flags but explicitly warns
    // that the claim is self-declared only (no calibration validation exists).
    let mut declared = make_input(grid.clone(), vec![0.0_f64; n]);
    declared.measurement.flags.calibrated_spl = true;
    declared.measurement.flags.calibration_validated = true;
    let proposal = expect_proposal(&declared);
    assert!(proposal.flags.input_calibrated_spl);
    assert!(proposal.effective_measurement.calibrated_spl);
    assert!(
        proposal
            .warnings
            .contains(&ProposalWarning::CalibrationClaimSelfDeclaredUnvalidated)
    );
    let json = proposal_to_json(&proposal);
    assert!(json.contains("\"calibration_claim_self_declared_unvalidated\""));

    // Claimed without a validation flag: refused, and the refusal explicitly
    // records that calibration flags are caller self-declared only.
    let mut unvalidated = make_input(grid.clone(), vec![0.0_f64; n]);
    unvalidated.measurement.flags.calibrated_spl = true;
    unvalidated.measurement.flags.calibration_validated = false;
    let refusal = expect_refusal(&unvalidated);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::UnvalidatedCalibrationClaim
    )));
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::SelfDeclaredCalibrationUnvalidated
    )));
    let refusal_json = refusal_to_json(&refusal);
    assert!(refusal_json.contains("self-declared"));

    // Any refusal that accompanies caller-true flags also carries the marker.
    let mut clipped = make_input(grid, vec![0.0_f64; n]);
    clipped.measurement.flags.clipping_detected = true;
    clipped.measurement.flags.calibrated_spl = true;
    clipped.measurement.flags.calibration_validated = true;
    let refusal = expect_refusal(&clipped);
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::ClippingDetected
    )));
    assert!(has_reason(&refusal, |reason| matches!(
        reason,
        RefusalReason::SelfDeclaredCalibrationUnvalidated
    )));
}

#[test]
fn residual_excess_with_zero_cut_cap_reports_cut_cap_limit_not_boost_cap() {
    let grid = analysis_grid(140);
    let excess = band_curve(&grid, 1000.0, 8.0, 1.0);
    let mut input = make_input(grid, excess);
    input.constraints.max_cut_db = 0.0;
    input.constraints.max_boost_db = 6.0;
    let proposal = expect_proposal(&input);
    assert_finite_proposal(&proposal);
    assert!(proposal.bands.iter().all(|band| band.gain_db >= -1e-9));
    assert!(
        proposal
            .residual_issues
            .iter()
            .any(|issue| issue.reason == ResidualReason::CutCapLimit),
        "expected CutCapLimit, got {:?}",
        proposal.residual_issues
    );
    assert!(
        !proposal
            .residual_issues
            .iter()
            .any(|issue| issue.reason == ResidualReason::BoostCapLimit),
        "excess must not be mislabeled BoostCapLimit: {:?}",
        proposal.residual_issues
    );
}

#[test]
fn narrow_deep_cancellation_emits_narrow_notch_boost_excluded_reason() {
    let grid = analysis_grid(360);
    let measured = band_curve(&grid, 2500.0, -18.0, 0.1);
    let input = make_input(grid, measured);
    let proposal = expect_proposal(&input);
    assert!(
        proposal
            .residual_issues
            .iter()
            .any(|issue| issue.reason == ResidualReason::NarrowNotchBoostExcluded),
        "expected NarrowNotchBoostExcluded, got {:?}",
        proposal.residual_issues
    );
}

#[test]
fn min_frequency_separation_blocked_residual_reports_min_separation_constraint() {
    let grid = analysis_grid(240);
    let measured = sum_curves(&[
        band_curve(&grid, 500.0, -12.0, 0.3),
        band_curve(&grid, 900.0, -12.0, 0.3),
    ]);
    let mut input = make_input(grid, measured);
    input.constraints.min_boost_bandwidth_oct = 0.1;
    input.constraints.min_bandwidth_oct = 0.05;
    input.constraints.max_bandwidth_oct = 0.5;
    input.constraints.min_frequency_separation_oct = 1.5;
    input.constraints.max_boost_db = 12.0;
    input.constraints.max_total_boost_db = 24.0;
    input.constraints.max_predicted_boost_db = 12.0;
    input.constraints.max_filter_count = 10;
    let proposal = expect_proposal(&input);
    assert_finite_proposal(&proposal);
    assert!(
        proposal
            .residual_issues
            .iter()
            .any(|issue| issue.reason == ResidualReason::MinSeparationConstraint),
        "expected MinSeparationConstraint, got {:?}",
        proposal.residual_issues
    );
}

#[test]
fn boost_cap_blocked_deep_residual_reports_boost_cap_limit() {
    let grid = analysis_grid(140);
    let measured = band_curve(&grid, 1000.0, -12.0, 1.0);
    let mut input = make_input(grid, measured);
    input.constraints.max_boost_db = 0.0;
    input.constraints.max_cut_db = 6.0;
    let proposal = expect_proposal(&input);
    assert_finite_proposal(&proposal);
    assert!(
        proposal
            .residual_issues
            .iter()
            .any(|issue| issue.reason == ResidualReason::BoostCapLimit),
        "expected BoostCapLimit, got {:?}",
        proposal.residual_issues
    );
}
