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
    clippy::uninlined_format_args,
    clippy::similar_names
)]

use std::f64::consts::PI;

use zac009_analysis::{
    AcousticCalibration, AcousticChannelInput, AcousticRepeat, AcousticRepeatEstimate,
    AcousticSignal, AcousticValidationFlags, AutoTaConfig, AutoTaInput, AutoTaProposal,
    AutoTaRefusal, AutoTaRefusalReason, AutoTaResult, estimate_auto_time_alignment,
};

const FS: f64 = 48_000.0;
const REF: &str = "REF";
const SPK: &str = "SPK";
const GATE_DB: f64 = 6.0;

fn gate_ratio() -> f64 {
    10.0_f64.powf(-GATE_DB / 20.0)
}

fn assert_close(actual: f64, expected: f64, tolerance: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{label}: expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

fn next_lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state
}

fn noise_uniform(len: usize, seed: u64, amplitude: f64) -> Vec<f64> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = next_lcg(&mut state);
            let unit = ((state >> 11) as f64) / ((1_u64 << 53) as f64);
            (unit * 2.0 - 1.0) * amplitude
        })
        .collect()
}

fn noise_gaussian(len: usize, seed: u64, sigma: f64) -> Vec<f64> {
    let mut state = seed.wrapping_mul(7_919_999_311).wrapping_add(17);
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let u1 = {
            state = next_lcg(&mut state);
            (((state >> 11) as f64) + 0.5) / ((1_u64 << 53) as f64)
        };
        let u2 = {
            state = next_lcg(&mut state);
            ((state >> 11) as f64) / ((1_u64 << 53) as f64)
        };
        out.push(sigma * (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos());
    }
    out
}

fn add_noise(signal: &[f64], noise: &[f64]) -> Vec<f64> {
    signal.iter().zip(noise).map(|(a, b)| a + b).collect()
}

fn delta(len: usize, index: usize, amplitude: f64) -> Vec<f64> {
    let mut out = vec![0.0_f64; len];
    if index < len {
        out[index] = amplitude;
    }
    out
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let px = PI * x;
        px.sin() / px
    }
}

fn ideal_shifted_delta(len: usize, center: f64) -> Vec<f64> {
    (0..len).map(|index| sinc(index as f64 - center)).collect()
}

fn gaussian_pulse(len: usize, center: f64, sigma: f64, amplitude: f64) -> Vec<f64> {
    (0..len)
        .map(|index| {
            let x = index as f64 - center;
            amplitude * (-0.5 * (x / sigma).powi(2)).exp()
        })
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

fn input_with_rate(reference: Vec<f64>, speaker: Vec<f64>, rate: f64) -> AutoTaInput {
    AutoTaInput {
        sample_rate_hz: rate,
        reference_channel: REF.to_owned(),
        channels: vec![
            AcousticChannelInput {
                channel: REF.to_owned(),
                repeats: vec![AcousticRepeat::impulse_response(rate, reference)],
            },
            AcousticChannelInput {
                channel: SPK.to_owned(),
                repeats: vec![AcousticRepeat::impulse_response(rate, speaker)],
            },
        ],
        calibration: valid_calibration(),
        validation: AcousticValidationFlags::default(),
        config: AutoTaConfig::default(),
    }
}

fn impulse_input(reference: Vec<f64>, speaker: Vec<f64>) -> AutoTaInput {
    input_with_rate(reference, speaker, FS)
}

fn measurement_input(
    block: Vec<f64>,
    reference_output: Vec<f64>,
    speaker_output: Vec<f64>,
) -> AutoTaInput {
    AutoTaInput {
        sample_rate_hz: FS,
        reference_channel: REF.to_owned(),
        channels: vec![
            AcousticChannelInput {
                channel: REF.to_owned(),
                repeats: vec![AcousticRepeat {
                    sample_rate_hz: FS,
                    signal: AcousticSignal::MeasurementBlock {
                        test_input: block.clone(),
                        measured_output: reference_output,
                    },
                    declared_snr_db: None,
                }],
            },
            AcousticChannelInput {
                channel: SPK.to_owned(),
                repeats: vec![AcousticRepeat {
                    sample_rate_hz: FS,
                    signal: AcousticSignal::MeasurementBlock {
                        test_input: block,
                        measured_output: speaker_output,
                    },
                    declared_snr_db: None,
                }],
            },
        ],
        calibration: valid_calibration(),
        validation: AcousticValidationFlags::default(),
        config: AutoTaConfig::default(),
    }
}

fn chirp(len: usize, f0: f64, f1: f64, amp: f64) -> Vec<f64> {
    let total = len as f64 / FS;
    (0..len)
        .map(|index| {
            let t = index as f64 / FS;
            let phase = 2.0 * PI * (f0 * t + 0.5 * (f1 - f0) * t * t / total);
            phase.sin() * amp
        })
        .collect()
}

fn shift(block: &[f64], samples: usize) -> Vec<f64> {
    let mut out = vec![0.0_f64; block.len()];
    out[samples..].copy_from_slice(&block[..block.len() - samples]);
    out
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
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel(SPK).expect("SPK");
            let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
            panic!(
                "expected refusal, got proposal lag={} pslr={:?} conclusive={:?}",
                repeat.lag_samples,
                repeat.peak_to_sidelobe_ratio_db,
                row.ambiguity_diagnostics.as_ref().map(|a| a.conclusive)
            );
        }
    }
}

fn speaker_repeat(proposal: &AutoTaProposal) -> &AcousticRepeatEstimate {
    &proposal
        .channel(SPK)
        .expect("SPK row")
        .confidence
        .as_ref()
        .expect("SPK confidence")
        .repeats[0]
}

fn ambiguous_pslr(refusal: &AutoTaRefusal) -> Option<f64> {
    refusal.reasons.iter().find_map(|reason| match reason {
        AutoTaRefusalReason::AmbiguousPeak {
            channel,
            peak_to_sidelobe_ratio_db,
            min_ratio_db,
            ..
        } if channel == SPK
            && *min_ratio_db == GATE_DB
            && *peak_to_sidelobe_ratio_db < *min_ratio_db =>
        {
            Some(*peak_to_sidelobe_ratio_db)
        }
        _ => None,
    })
}

fn assert_refused_ambiguous(
    input: &AutoTaInput,
    true_pslr_db: Option<f64>,
    tolerance_db: f64,
    label: &str,
) -> f64 {
    let refusal = expect_refusal(input);
    let Some(pslr) = ambiguous_pslr(&refusal) else {
        panic!(
            "{label}: expected honest AmbiguousPeak, got {:?}",
            refusal.reasons
        );
    };
    if let Some(true_pslr_db) = true_pslr_db {
        assert!(
            (pslr - true_pslr_db).abs() <= tolerance_db,
            "{label}: expected PSLR near {true_pslr_db:.3} dB, got {pslr:.3} dB"
        );
    }
    assert!(!refusal.proposal_created);
    assert!(!refusal.hardware_write_attempted);
    assert!(!refusal.auto_apply);
    pslr
}

fn assert_refused_safely(input: &AutoTaInput, label: &str) {
    let refusal = expect_refusal(input);
    assert!(!refusal.proposal_created, "{label}: proposal_created");
    assert!(!refusal.hardware_write_attempted, "{label}");
    assert!(!refusal.auto_apply, "{label}");
}

fn assert_any_proposal_is_fail_closed(input: &AutoTaInput, label: &str) -> Option<AutoTaProposal> {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Refused(_) => None,
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel(SPK).expect("SPK row");
            let ambiguity = row.ambiguity_diagnostics.as_ref().expect("ambiguity");
            assert!(
                ambiguity.conclusive,
                "{label}: inconclusive proposal is forbidden (fail-closed refusal required)"
            );
            let repeat = speaker_repeat(&proposal);
            if let Some(pslr) = repeat.peak_to_sidelobe_ratio_db {
                assert!(
                    pslr >= GATE_DB,
                    "{label}: proposal with below-gate PSLR {pslr} dB"
                );
            }
            Some(*proposal)
        }
    }
}

fn assert_no_fake_second_tap(
    repeat: &AcousticRepeatEstimate,
    allow_legacy_zero_correlation_lag: bool,
    label: &str,
) {
    assert!(
        repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr >= GATE_DB),
        "{label}: low PSLR {:?}",
        repeat.peak_to_sidelobe_ratio_db
    );
    assert!(
        repeat.second_peak_correlation_abs <= 1.0e-12,
        "{label}: fake second correlation {}",
        repeat.second_peak_correlation_abs
    );
    if !allow_legacy_zero_correlation_lag {
        assert!(
            repeat.second_peak_lag_samples.is_none(),
            "{label}: fake second lag {:?}",
            repeat.second_peak_lag_samples
        );
    }
}

#[test]
fn r5_r1_full_range_and_edge_secondary_arrivals_are_refused() {
    // Exact r5 R1 clean repro across the full separation band on both sides.
    let len = 300usize;
    for side in [-1_i64, 1] {
        for sep in 32..=50_i64 {
            let mut speaker_signal = delta(len, 145, 1.0);
            speaker_signal[(145_i64 + side * sep) as usize] = 0.51;
            let input = impulse_input(delta(len, 150, 1.0), speaker_signal);
            assert_refused_ambiguous(
                &input,
                Some(5.849_072),
                0.35,
                &format!("far sep={sep} side={side}"),
            );
        }
    }
    // A=0.6 and A=1.0 beyond the old +/-32 search window (true PSLR 4.437/0).
    for (secondary, true_pslr) in [(0.6_f64, 4.436_975), (1.0, 0.0)] {
        for sep in [33_i64, 38, 45, 50] {
            let mut speaker_signal = delta(len, 145, 1.0);
            speaker_signal[(145 + sep) as usize] = secondary;
            let input = impulse_input(delta(len, 150, 1.0), speaker_signal);
            assert_refused_ambiguous(
                &input,
                Some(true_pslr),
                0.6,
                &format!("far A={secondary} sep={sep}"),
            );
        }
    }
    // Length sweep.
    for &len in &[100usize, 128, 256, 300, 512, 1000] {
        let center = len / 2;
        let mut speaker_signal = delta(len, center - 5, 1.0);
        speaker_signal[center - 5 + 38] = 0.51;
        let input = impulse_input(delta(len, center, 1.0), speaker_signal);
        assert_refused_ambiguous(&input, Some(5.849_072), 0.5, &format!("far len={len}"));
    }
    // Edge exact-delta arrivals at samples 0..2 and N-3..N-1.
    for &edge in &[0usize, 1, 2, 297, 298, 299] {
        let mut speaker_signal = delta(len, 145, 1.0);
        speaker_signal[edge] += 0.51;
        let input = impulse_input(delta(len, 150, 1.0), speaker_signal);
        assert_refused_safely(&input, &format!("edge sample={edge}"));
        let refusal = expect_refusal(&input);
        assert!(
            refusal
                .reasons
                .iter()
                .any(|reason| matches!(reason, AutoTaRefusalReason::AmbiguousPeak { .. })),
            "edge {edge}: expected AmbiguousPeak, got {:?}",
            refusal.reasons
        );
    }
    // Fractional-sinc arrivals truncated at the trace edges.
    for &pos in &[0.5_f64, 2.0, 5.0, 290.0, 295.0, 299.5] {
        let mut speaker_signal = ideal_shifted_delta(len, 145.0);
        let secondary = ideal_shifted_delta(len, pos);
        for index in 0..len {
            speaker_signal[index] += 0.51 * secondary[index];
        }
        let input = impulse_input(delta(len, 150, 1.0), speaker_signal);
        let refusal = expect_refusal(&input);
        let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
            panic!(
                "fractional edge pos={pos}: expected AmbiguousPeak, got {:?}",
                refusal.reasons
            )
        });
        assert!(pslr < GATE_DB, "fractional edge pos={pos}: PSLR {pslr}");
    }
    // Noisy beyond-window arrivals (uniform 0.02 both traces, speaker seed 1 / ref 48).
    for side in [-1_i64, 1] {
        for sep in 33..=50_i64 {
            let reference = add_noise(&delta(len, 150, 1.0), &noise_uniform(len, 48, 0.02));
            let mut speaker_signal = delta(len, 145, 1.0);
            speaker_signal[(145_i64 + side * sep) as usize] = 0.51;
            let speaker = add_noise(&speaker_signal, &noise_uniform(len, 1, 0.02));
            let input = impulse_input(reference, speaker);
            assert_refused_ambiguous(
                &input,
                None,
                0.0,
                &format!("noisy far sep={sep} side={side}"),
            );
        }
    }
    // Below-gate far secondary is still accepted honestly (full-range fit, no
    // trace-SNR noise whitelisting) with an unblended primary lag.
    let mut speaker_signal = delta(len, 145, 1.0);
    speaker_signal[145 - 38] = 0.4;
    let proposal = expect_proposal(&impulse_input(delta(len, 150, 1.0), speaker_signal));
    let repeat = speaker_repeat(&proposal);
    assert_close(repeat.lag_samples, 5.0, 1.0e-6, "far below-gate lag");
    assert_close(
        repeat.peak_to_sidelobe_ratio_db.expect("PSLR"),
        7.958_800,
        0.5,
        "far below-gate PSLR",
    );
    assert_close(
        repeat.second_peak_lag_samples.expect("second lag"),
        43.0,
        1.0e-6,
        "far below-gate second lag",
    );
}

#[test]
fn r5_r2_measurement_raw_noise_gating_and_pure_single_no_fake_taps() {
    let len = 128usize;
    let block = chirp(len, 500.0, 16_000.0, 0.8);
    let reference_output = shift(&block, 10);
    let primary = shift(&block, 5);
    let secondary = shift(&block, 6);
    let multi = |amplitude: f64| -> Vec<f64> {
        primary
            .iter()
            .zip(&secondary)
            .map(|(p, s)| p + amplitude * s)
            .collect()
    };

    // Clean controls: single accepted, multi above gate refused honestly,
    // multi below gate accepted honestly.
    let single_input = measurement_input(block.clone(), reference_output.clone(), primary.clone());
    let single = expect_proposal(&single_input);
    let single_repeat = speaker_repeat(&single);
    assert!(
        single_repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr >= GATE_DB)
    );
    assert_close(
        single_repeat.lag_samples,
        5.0,
        0.1,
        "clean chirp single lag",
    );
    for (amplitude, true_pslr) in [
        (0.51_f64, 5.849_072),
        (0.6, 4.436_975),
        (0.9, 0.915_150),
        (1.0, 0.0),
    ] {
        let input = measurement_input(block.clone(), reference_output.clone(), multi(amplitude));
        let refusal = expect_refusal(&input);
        assert!(
            ambiguous_pslr(&refusal).is_some(),
            "clean chirp multi {amplitude}: expected AmbiguousPeak, got {:?}",
            refusal.reasons
        );
        let pslr = ambiguous_pslr(&refusal).expect("PSLR");
        assert!(
            (pslr - true_pslr).abs() <= 0.35,
            "clean chirp multi {amplitude}: true {true_pslr:.3}, got {pslr:.3}"
        );
    }
    let below = measurement_input(block.clone(), reference_output.clone(), multi(0.4));
    let below_proposal = expect_proposal(&below);
    let below_repeat = speaker_repeat(&below_proposal);
    assert_close(
        below_repeat.peak_to_sidelobe_ratio_db.expect("PSLR"),
        7.958_800,
        0.5,
        "clean chirp below-gate PSLR",
    );
    assert_close(
        below_repeat.lag_samples,
        5.0,
        0.1,
        "clean chirp below-gate lag",
    );
    assert_close(
        below_repeat.second_peak_lag_samples.expect("second lag"),
        4.0,
        0.1,
        "clean chirp below-gate second lag",
    );

    // Pure noisy measurement singles: 30 deterministic seeds per noise level
    // must never gain fake second taps or a below-gate/low-PSLR proposal.
    // Under the r6 raw-domain/orthogonalized hidden-tap confidence bound,
    // higher-noise pure singles are conservatively refused AmbiguousPeak;
    // low-noise singles stay accepted with honest conclusions.
    let mut pure_proposals = 0usize;
    let mut pure_refusals = 0usize;
    for (kind, amplitude) in [
        ("uniform", 0.005_f64),
        ("uniform", 0.01),
        ("uniform", 0.02),
        ("uniform", 0.05),
        ("gaussian", 0.05),
        ("gaussian", 0.08),
    ] {
        for seed in 1000_u64..1030 {
            let noise = if kind == "uniform" {
                noise_uniform(len, seed, amplitude)
            } else {
                noise_gaussian(len, seed, amplitude)
            };
            let speaker = add_noise(&primary, &noise);
            let input = measurement_input(block.clone(), reference_output.clone(), speaker);
            let label = format!("measurement pure {kind} {amplitude} seed {seed}");
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Proposal(proposal) => {
                    pure_proposals += 1;
                    let repeat = speaker_repeat(&proposal);
                    assert!(
                        proposal
                            .channel(SPK)
                            .expect("SPK")
                            .ambiguity_diagnostics
                            .as_ref()
                            .expect("ambiguity")
                            .conclusive,
                        "{label}: inconclusive proposal"
                    );
                    assert_no_fake_second_tap(repeat, false, &label);
                }
                AutoTaResult::Refused(refusal) => {
                    pure_refusals += 1;
                    let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                        panic!(
                            "{label}: expected honest AmbiguousPeak, got {:?}",
                            refusal.reasons
                        )
                    });
                    assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr}");
                    assert_refused_safely(&input, &label);
                }
            }
        }
    }
    assert_eq!(pure_proposals + pure_refusals, 180, "pure accounting");
    // Under the unified floorless absorbed hidden bound noisy measurement
    // singles are conservatively refused; accepted proposals (if any) remain
    // honest and fake-tap-free.
    assert!(
        pure_refusals > 0,
        "noisy measurement should fail closed conservatively"
    );

    // Noisy above-gate multi-taps are conservatively refused across many
    // deterministic seeds (uniform and Gaussian noise, several amplitudes).
    let multi_cases: [(&str, f64, f64, usize); 7] = [
        ("uniform", 0.01, 0.51, 20),
        ("uniform", 0.02, 0.51, 20),
        ("uniform", 0.05, 0.51, 30),
        ("uniform", 0.05, 0.6, 20),
        ("gaussian", 0.05, 0.51, 30),
        ("gaussian", 0.05, 0.6, 30),
        ("gaussian", 0.05, 0.52, 20),
    ];
    for (kind, noise_amp, secondary_amp, count) in multi_cases {
        let true_pslr = -20.0 * secondary_amp.log10();
        for seed in 1001_u64..(1001 + count as u64) {
            let noise = if kind == "uniform" {
                noise_uniform(len, seed, noise_amp)
            } else {
                noise_gaussian(len, seed, noise_amp)
            };
            let speaker = add_noise(&multi(secondary_amp), &noise);
            let input = measurement_input(block.clone(), reference_output.clone(), speaker);
            let refusal = expect_refusal(&input);
            let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                panic!(
                    "noisy multi {kind} {noise_amp} A={secondary_amp} seed {seed}: expected AmbiguousPeak, got {:?}",
                    refusal.reasons
                )
            });
            assert!(pslr < GATE_DB);
            assert!(
                pslr > true_pslr - 3.0 && pslr <= GATE_DB,
                "noisy multi {kind} {noise_amp} A={secondary_amp} seed {seed}: true {true_pslr:.2}, got {pslr:.2}"
            );
        }
    }
    // Reviewer exact seeds: refusal PSLR must be honest (not the old 6.5-8.8 dB).
    let reviewer_cases: [(&str, f64, f64, f64, f64, u64); 3] = [
        ("uniform", 0.05, 0.51, 5.849_072, 0.5, 1003),
        ("gaussian", 0.05, 0.51, 5.849_072, 0.5, 1002),
        ("gaussian", 0.05, 0.6, 4.436_975, 0.5, 1002),
    ];
    for (kind, noise_amp, secondary_amp, true_pslr, tolerance, seed) in reviewer_cases {
        let noise = if kind == "uniform" {
            noise_uniform(len, seed, noise_amp)
        } else {
            noise_gaussian(len, seed, noise_amp)
        };
        let input = measurement_input(
            block.clone(),
            reference_output.clone(),
            add_noise(&multi(secondary_amp), &noise),
        );
        assert_refused_ambiguous(
            &input,
            Some(true_pslr),
            tolerance,
            &format!("reviewer chirp {kind} A={secondary_amp} seed={seed}"),
        );
    }
    // Longer chirp exact-ish probe.
    let len_long = 256usize;
    let block_long = chirp(len_long, 300.0, 18_000.0, 0.7);
    let long_primary = shift(&block_long, 5);
    let long_secondary = shift(&block_long, 6);
    let long_speaker: Vec<f64> = long_primary
        .iter()
        .zip(&long_secondary)
        .map(|(p, s)| p + 0.51 * s)
        .collect();
    let long_input = measurement_input(
        block_long.clone(),
        shift(&block_long, 10),
        add_noise(&long_speaker, &noise_uniform(len_long, 777, 0.02)),
    );
    assert_refused_ambiguous(&long_input, Some(5.849_072), 0.6, "longer chirp A=.51");

    // Noise on reference only or both channels is conservatively refused for
    // multi-taps (uniform/Gaussian, above/below gate amplitudes).
    for &amplitude in &[0.4_f64, 0.51, 0.6, 0.9, 1.0] {
        for (kind, noise_amp) in [("uniform", 0.05_f64), ("gaussian", 0.05)] {
            let noise = |seed: u64| {
                if kind == "uniform" {
                    noise_uniform(len, seed, noise_amp)
                } else {
                    noise_gaussian(len, seed, noise_amp)
                }
            };
            let noisy_ref = add_noise(&reference_output, &noise(2001));
            let noisy_spk = add_noise(&multi(amplitude), &noise(2002));
            let ref_only = measurement_input(block.clone(), noisy_ref.clone(), multi(amplitude));
            let both = measurement_input(block.clone(), noisy_ref, noisy_spk);
            assert_refused_safely(&ref_only, &format!("ref-only {kind} A={amplitude}"));
            assert_refused_safely(&both, &format!("both {kind} A={amplitude}"));
        }
    }
}

#[test]
fn r5_r3_fractional_noise_near_threshold_refuses_and_clean_matrix_holds() {
    let len = 300usize;
    let reference = delta(len, 150, 1.0);
    let make_pair = |offset: f64, amplitude: f64| -> Vec<f64> {
        (0..len)
            .map(|index| {
                sinc(index as f64 - 150.0 + 5.0 + offset)
                    + amplitude * sinc(index as f64 - 150.0 + 4.0 + offset)
            })
            .collect()
    };

    // Exact r5 R3 near-threshold near-integer offset seeds.
    for (amplitude, noise_amp, count) in [
        (0.502_f64, 0.005_f64, 50usize),
        (0.505, 0.005, 50),
        (0.501_2, 0.005, 20),
        (0.51, 0.005, 20),
    ] {
        for seed in 1_u64..=(count as u64) {
            let noisy_ref = add_noise(&reference, &noise_uniform(len, 300 + seed, noise_amp));
            let noisy_spk = add_noise(
                &make_pair(0.01, amplitude),
                &noise_uniform(len, 700 + seed, noise_amp),
            );
            let input = impulse_input(noisy_ref, noisy_spk);
            let refusal = expect_refusal(&input);
            assert!(
                ambiguous_pslr(&refusal).is_some(),
                "off .01 A={amplitude} seed {seed}: expected AmbiguousPeak, got {:?}",
                refusal.reasons
            );
        }
    }
    // Offsets 0.05/0.5/0.75 at A=0.502, noise 0.005.
    for &offset in &[0.05_f64, 0.5, 0.75] {
        for seed in 1_u64..=20 {
            let noisy_ref = add_noise(&reference, &noise_uniform(len, 300 + seed, 0.005));
            let noisy_spk = add_noise(
                &make_pair(offset, 0.502),
                &noise_uniform(len, 700 + seed, 0.005),
            );
            assert_refused_safely(
                &impulse_input(noisy_ref, noisy_spk),
                &format!("off {offset} A=.502 seed {seed}"),
            );
        }
    }
    // Stronger noisy fractional probes from the review.
    for seed in 1_u64..=25 {
        let noisy_ref = add_noise(&reference, &noise_uniform(len, 300 + seed, 0.01));
        let noisy_spk = add_noise(&make_pair(0.1, 0.51), &noise_uniform(len, 700 + seed, 0.01));
        assert_refused_ambiguous(
            &impulse_input(noisy_ref, noisy_spk),
            None,
            0.0,
            &format!("off .1 A=.51 seed {seed}"),
        );
    }
    for seed in 1_u64..=25 {
        let noisy_ref = add_noise(&reference, &noise_gaussian(len, 300 + seed, 0.05));
        let noisy_spk = add_noise(
            &make_pair(0.25, 0.6),
            &noise_gaussian(len, 700 + seed, 0.05),
        );
        assert_refused_ambiguous(
            &impulse_input(noisy_ref, noisy_spk),
            None,
            0.0,
            &format!("off .25 A=.6 seed {seed}"),
        );
    }
    // Reviewer exact off=.1 seed24 and off=.25 seed25 with honest-ish PSLR
    // bounded below threshold (fit noise bias must not mint above-gate PSLR).
    let noisy_ref = add_noise(&reference, &noise_uniform(len, 324, 0.01));
    let noisy_spk = add_noise(&make_pair(0.1, 0.51), &noise_uniform(len, 724, 0.01));
    assert_refused_ambiguous(
        &impulse_input(noisy_ref, noisy_spk),
        None,
        0.0,
        "reviewer off .1 seed24",
    );
    let noisy_ref = add_noise(&reference, &noise_gaussian(len, 325, 0.05));
    let noisy_spk = add_noise(&make_pair(0.25, 0.6), &noise_gaussian(len, 725, 0.05));
    let pslr = assert_refused_ambiguous(
        &impulse_input(noisy_ref, noisy_spk),
        None,
        0.0,
        "reviewer off .25 seed25",
    );
    assert!(pslr < 5.5, "off .25 seed25 refusal PSLR {pslr}");

    // Clean fractional controls still refuse honestly and accept below gate.
    for offset in [0.0_f64, 0.01, 0.1, 0.25, 0.5, 0.75] {
        for amplitude in [0.51_f64, 0.6, 0.9, 1.0] {
            let true_pslr = -20.0 * amplitude.log10();
            let input = impulse_input(reference.clone(), make_pair(offset, amplitude));
            assert_refused_ambiguous(
                &input,
                Some(true_pslr),
                0.5,
                &format!("clean fractional off={offset} A={amplitude}"),
            );
        }
        let input = impulse_input(reference.clone(), make_pair(offset, 0.4));
        let proposal = expect_proposal(&input);
        let repeat = speaker_repeat(&proposal);
        assert_close(
            repeat.lag_samples,
            5.0 + offset,
            0.02,
            &format!("clean low primary lag off={offset}"),
        );
        assert_close(
            repeat.second_peak_lag_samples.expect("second lag"),
            4.0 + offset,
            0.02,
            &format!("clean low second lag off={offset}"),
        );
        assert_close(
            repeat.peak_to_sidelobe_ratio_db.expect("PSLR"),
            7.958_800,
            0.5,
            &format!("clean low PSLR off={offset}"),
        );
    }
    // Clean off=.01 A=.502 refuses honestly (true 5.9859 dB).
    assert_refused_ambiguous(
        &impulse_input(reference.clone(), make_pair(0.01, 0.502)),
        Some(5.985_926),
        0.2,
        "clean near-gate off .01 A .502",
    );
    // Cumulative triple-tap fractional refuse.
    for offset in [0.01_f64, 0.1, 0.25, 0.5, 0.75] {
        let speaker: Vec<f64> = (0..len)
            .map(|index| {
                sinc(index as f64 - 150.0 + 5.0 + offset)
                    + 0.5 * sinc(index as f64 - 150.0 + 4.0 + offset)
                    + 0.5 * sinc(index as f64 - 150.0 + 3.0 + offset)
            })
            .collect();
        let input = impulse_input(reference.clone(), speaker);
        assert_refused_ambiguous(
            &input,
            Some(3.010_300),
            0.5,
            &format!("triple off={offset}"),
        );
    }
}

#[test]
fn r5_clean_controls_r2_sep1_equal_close_and_l2_pure_singles() {
    let len = 300usize;
    let reference = delta(len, 150, 1.0);
    // r2 sep=1 matrix preserved.
    for (amplitude, expected) in [(0.4_f64, 7.958_800), (0.5, 6.020_600), (0.501, 6.003_245)] {
        let mut speaker = delta(len, 145, 1.0);
        speaker[146] = amplitude;
        let proposal = expect_proposal(&impulse_input(reference.clone(), speaker));
        let repeat = speaker_repeat(&proposal);
        assert_close(
            repeat.peak_to_sidelobe_ratio_db.expect("PSLR"),
            expected,
            0.2,
            &format!("sep1 A={amplitude}"),
        );
        assert_close(
            repeat.lag_samples,
            5.0,
            1.0e-9,
            &format!("sep1 lag A={amplitude}"),
        );
    }
    for (amplitude, expected) in [(0.51_f64, 5.848_596), (0.52, 5.679_934)] {
        let mut speaker = delta(len, 145, 1.0);
        speaker[146] = amplitude;
        assert_refused_ambiguous(
            &impulse_input(reference.clone(), speaker),
            Some(expected),
            0.2,
            &format!("sep1 refuse A={amplitude}"),
        );
    }
    // Equal-close pairs sep=1..=12 both sides refuse safely.
    for side in [-1_i64, 1] {
        for sep in 1..=12_i64 {
            let mut speaker = delta(len, 145, 1.0);
            speaker[(145 + side * sep) as usize] = 1.0;
            let input = impulse_input(reference.clone(), speaker);
            assert_refused_safely(&input, &format!("equal-close sep={sep} side={side}"));
        }
    }
    // L2 pure noisy single: no fake second taps across direct-delta Gaussian
    // seeds and the Gaussian-pulse seed6 variants (must not return a low-PSLR
    // proposal; refusal or an honest >=gate PSLR is required). Under the r6
    // hidden-tap confidence bound the sigma=0.08 seeds are conservatively
    // refused AmbiguousPeak; low-noise delta seeds remain accepted.
    let mut proposal_count = 0usize;
    let mut conservative_refusals = 0usize;
    for seed in 1_u64..=60 {
        let noisy_ref = add_noise(&delta(100, 50, 1.0), &noise_gaussian(100, 500 + seed, 0.08));
        let noisy_spk = add_noise(
            &delta(100, 45, 1.0),
            &noise_gaussian(100, 1000 + seed, 0.08),
        );
        let input = impulse_input(noisy_ref, noisy_spk);
        if let Some(proposal) =
            assert_any_proposal_is_fail_closed(&input, &format!("L2 delta seed {seed}"))
        {
            proposal_count += 1;
            assert_no_fake_second_tap(
                speaker_repeat(&proposal),
                false,
                &format!("L2 delta seed {seed}"),
            );
        } else {
            let refusal = expect_refusal(&input);
            let low_snr_only = refusal
                .reasons
                .iter()
                .all(|reason| matches!(reason, AutoTaRefusalReason::LowSnr { .. }));
            assert!(
                low_snr_only || ambiguous_pslr(&refusal).is_some(),
                "L2 delta seed {seed}: conservative refusal must be AmbiguousPeak or LowSnr: {:?}",
                refusal.reasons
            );
            conservative_refusals += 1;
        }
    }
    assert_eq!(
        proposal_count + conservative_refusals,
        60,
        "L2 delta accounting"
    );
    let mut low_proposal_count = 0usize;
    for seed in 1_u64..=30 {
        let noisy_ref = add_noise(
            &delta(100, 50, 1.0),
            &noise_gaussian(100, 500 + seed, 0.005),
        );
        let noisy_spk = add_noise(
            &delta(100, 45, 1.0),
            &noise_gaussian(100, 1000 + seed, 0.005),
        );
        let input = impulse_input(noisy_ref, noisy_spk);
        if let Some(proposal) =
            assert_any_proposal_is_fail_closed(&input, &format!("L2 low delta seed {seed}"))
        {
            low_proposal_count += 1;
            assert_no_fake_second_tap(
                speaker_repeat(&proposal),
                false,
                &format!("L2 low delta seed {seed}"),
            );
        } else {
            let refusal = expect_refusal(&input);
            let low_snr_only = refusal
                .reasons
                .iter()
                .all(|reason| matches!(reason, AutoTaRefusalReason::LowSnr { .. }));
            assert!(
                low_snr_only || ambiguous_pslr(&refusal).is_some(),
                "L2 low delta seed {seed}: conservative refusal must be AmbiguousPeak or LowSnr: {:?}",
                refusal.reasons
            );
            assert!(!refusal.proposal_created);
            assert!(!refusal.hardware_write_attempted);
            assert!(!refusal.auto_apply);
        }
    }
    // Low-noise noisy pure singles are conservatively refused by the
    // floorless absorbed-phase bound.
    assert_eq!(
        low_proposal_count, 0,
        "L2 low-noise delta pure accounting {low_proposal_count}/30"
    );
    let len2 = 256usize;
    let reference_pulse = gaussian_pulse(len2, 128.0, 1.5, 1.0);
    let speaker_pulse = gaussian_pulse(len2, 123.0, 1.5, 1.0);
    for (ref_seed, spk_seed) in [(6_u64, 6_u64), (6, 7), (5, 6)] {
        let input = impulse_input(
            add_noise(&reference_pulse, &noise_gaussian(len2, ref_seed, 0.08)),
            add_noise(&speaker_pulse, &noise_gaussian(len2, spk_seed, 0.08)),
        );
        if let Some(proposal) = assert_any_proposal_is_fail_closed(
            &input,
            &format!("L2 gaussian pulse {ref_seed}/{spk_seed}"),
        ) {
            assert_no_fake_second_tap(
                speaker_repeat(&proposal),
                false,
                &format!("L2 gaussian pulse {ref_seed}/{spk_seed}"),
            );
        }
    }
    // Clean pure singleton goldens: exact delta/fractional-delta model atoms
    // keep their deterministic legacy/accepted behavior; continuous-shift
    // Gaussian fractional pulses have a non-roundoff interpolation mismatch
    // that cannot be certified noise-free under r13, so they conservatively
    // refuse AmbiguousPeak below gate.
    let clean_delta = expect_proposal(&impulse_input(reference.clone(), delta(len, 145, 1.0)));
    let clean_delta_repeat = speaker_repeat(&clean_delta);
    assert_close(
        clean_delta_repeat.lag_samples,
        5.0,
        1.0e-6,
        "clean delta lag",
    );
    assert!(clean_delta_repeat.second_peak_correlation_abs <= 1.0e-12);
    assert!(
        clean_delta_repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr > 100.0)
    );
    for &(len_s, offset) in &[
        (100usize, 0.25_f64),
        (100, 0.75),
        (64, 0.5),
        (128, 0.5),
        (256, 0.5),
    ] {
        let center = len_s / 2;
        let reference = gaussian_pulse(len_s, center as f64, 1.5, 1.0);
        let speaker = gaussian_pulse(len_s, center as f64 - 5.0 - offset, 1.5, 1.0);
        let input = impulse_input(reference, speaker);
        let label = format!("clean continuous-shift smooth singleton len={len_s} off={offset}");
        let _ = assert_refused_ambiguous(&input, None, 0.0, &label);
    }
    // Clean fractional delta singles 0..0.75.
    for offset in [0.0_f64, 0.25, 0.5, 0.75] {
        let speaker = if offset == 0.0 {
            delta(len, 145, 1.0)
        } else {
            ideal_shifted_delta(len, 150.0 - 5.0 - offset)
        };
        let proposal = expect_proposal(&impulse_input(reference.clone(), speaker));
        assert_close(
            speaker_repeat(&proposal).lag_samples,
            5.0 + offset,
            0.05,
            &format!("clean fractional singleton off={offset}"),
        );
    }
}

#[test]
fn r5_property_adversarial_matrix_and_cumulative_taps() {
    let gate = gate_ratio();
    let lengths = [64usize, 100, 128, 256, 300, 512];
    let rates = [44_100.0_f64, 48_000.0, 96_000.0];
    let mut state = 0x1234_5678_9abc_def0_u64;
    let mut above_gate_cases = 0usize;
    let mut below_gate_accepted = 0usize;
    for case in 0..80usize {
        let len = lengths[(next_lcg(&mut state) % lengths.len() as u64) as usize];
        let rate = rates[(next_lcg(&mut state) % rates.len() as u64) as usize];
        let center = len / 2;
        let side = if next_lcg(&mut state) % 2 == 0 {
            -1_i64
        } else {
            1
        };
        let offset = [0.0_f64, 0.01, 0.1, 0.25, 0.5, 0.75][(next_lcg(&mut state) % 6) as usize];
        let amplitude =
            [0.3_f64, 0.4, 0.49, 0.501, 0.51, 0.6, 0.9][(next_lcg(&mut state) % 7) as usize];
        let far = next_lcg(&mut state) % 2 == 0;
        let sep = if far {
            33 + (next_lcg(&mut state) % 18) as i64
        } else {
            [1_i64, 2, 4, 8][(next_lcg(&mut state) % 4) as usize]
        };
        let prim_idx = center as i64 - 5;
        let sec_idx = prim_idx + side * sep;
        if sec_idx < 3 || sec_idx >= len as i64 - 3 {
            continue;
        }
        let reference = if offset == 0.0 {
            delta(len, center, 1.0)
        } else {
            ideal_shifted_delta(len, center as f64)
        };
        let mut speaker_signal = if offset == 0.0 {
            delta(len, prim_idx as usize, 1.0)
        } else {
            ideal_shifted_delta(len, prim_idx as f64 - offset)
        };
        let secondary = if offset == 0.0 {
            delta(len, sec_idx as usize, amplitude)
        } else {
            ideal_shifted_delta(len, sec_idx as f64 - offset)
                .iter()
                .map(|value| value * amplitude)
                .collect()
        };
        for index in 0..len {
            speaker_signal[index] += secondary[index];
        }
        let noise_mode = next_lcg(&mut state) % 6;
        let noise_amp = [0.0_f64, 0.005, 0.01, 0.02, 0.05][(next_lcg(&mut state) % 5) as usize];
        let gaussian = next_lcg(&mut state) % 2 == 0;
        let ref_seed = next_lcg(&mut state);
        let spk_seed = next_lcg(&mut state);
        let gen_noise = |seed: u64| {
            if gaussian {
                noise_gaussian(len, seed, noise_amp)
            } else {
                noise_uniform(len, seed, noise_amp)
            }
        };
        let reference = match noise_mode {
            0 | 3 => reference,
            _ => add_noise(&reference, &gen_noise(ref_seed)),
        };
        let speaker = match noise_mode {
            1 | 3 => speaker_signal,
            _ => add_noise(&speaker_signal, &gen_noise(spk_seed)),
        };
        let input = input_with_rate(reference, speaker, rate);
        let true_pslr = -20.0 * amplitude.log10();
        let label = format!(
            "property case {case} len={len} off={offset} sep={sep} far={far} A={amplitude} noise={noise_amp} g={gaussian} mode={noise_mode}"
        );
        if amplitude >= gate {
            above_gate_cases += 1;
            assert!(
                assert_any_proposal_is_fail_closed(&input, &label).is_none(),
                "{label}: above-gate case returned a proposal"
            );
        } else if let Some(proposal) = assert_any_proposal_is_fail_closed(&input, &label) {
            below_gate_accepted += 1;
            let repeat = speaker_repeat(&proposal);
            if let Some(pslr) = repeat.peak_to_sidelobe_ratio_db {
                if noise_amp <= 0.01 {
                    assert!(
                        (pslr - true_pslr).abs() <= 2.5,
                        "{label}: below-gate PSLR true {true_pslr:.2}, got {pslr:.2}"
                    );
                }
            }
            assert!(
                (repeat.lag_samples - (5.0 + offset)).abs() <= 0.1,
                "{label}: accepted lag {} vs {}",
                repeat.lag_samples,
                5.0 + offset
            );
        }
    }
    assert!(
        above_gate_cases >= 25,
        "above_gate_cases={above_gate_cases}"
    );
    assert!(
        below_gate_accepted >= 8,
        "below_gate_accepted={below_gate_accepted}"
    );

    // Cumulative multi-tap energies: total coherent ratio gates, not each tap
    // individually (three equal taps: 0.3 -> 0.52 above gate; 0.25 -> 0.433
    // below gate).
    for side in [-1_i64, 1] {
        let mut speaker = delta(300, 145, 1.0);
        for step in 1..=3_i64 {
            speaker[(145 + side * step) as usize] = 0.3;
        }
        assert_refused_ambiguous(
            &impulse_input(delta(300, 150, 1.0), speaker),
            Some(-20.0 * (3.0_f64 * 0.3 * 0.3).sqrt().log10()),
            0.5,
            &format!("cumulative 3x.3 side={side}"),
        );
        let mut speaker = delta(300, 145, 1.0);
        for step in 1..=3_i64 {
            speaker[(145 + side * step) as usize] = 0.25;
        }
        let proposal = expect_proposal(&impulse_input(delta(300, 150, 1.0), speaker));
        let repeat = speaker_repeat(&proposal);
        assert_close(
            repeat.peak_to_sidelobe_ratio_db.expect("PSLR"),
            -20.0 * (3.0_f64 * 0.25 * 0.25).sqrt().log10(),
            0.5,
            &format!("cumulative 3x.25 side={side}"),
        );
        assert_close(repeat.lag_samples, 5.0, 1.0e-9, "cumulative lag");
    }
    // Noisy cumulative multi-taps above gate refuse (close and far).
    for side in [-1_i64, 1] {
        for &far_sep in &[1_i64, 2, 38] {
            let mut speaker_signal = delta(300, 145, 1.0);
            speaker_signal[(145 + side * far_sep) as usize] = 0.37;
            speaker_signal[(145 + side * (far_sep + 1)) as usize] = 0.37;
            let reference = add_noise(&delta(300, 150, 1.0), &noise_uniform(300, 41, 0.01));
            let speaker = add_noise(&speaker_signal, &noise_uniform(300, 42, 0.01));
            assert_refused_ambiguous(
                &impulse_input(reference, speaker),
                None,
                0.0,
                &format!("noisy cumulative side={side} sep={far_sep}"),
            );
        }
    }

    // Pure singletons across lengths/rates/noise positions: accepted proposals
    // never contain a fake second tap and always report >=gate PSLR; noisy
    // pure singles may be conservatively refused AmbiguousPeak under the r6
    // hidden-tap confidence bound.
    let mut pure_accepted = 0usize;
    let mut pure_conservatively_refused = 0usize;
    for _ in 0..60usize {
        let len = lengths[(next_lcg(&mut state) % lengths.len() as u64) as usize];
        let rate = rates[(next_lcg(&mut state) % rates.len() as u64) as usize];
        let center = len / 2;
        let offset = [0.0_f64, 0.25, 0.5, 0.75][(next_lcg(&mut state) % 4) as usize];
        let reference = if offset == 0.0 {
            delta(len, center, 1.0)
        } else {
            gaussian_pulse(len, center as f64, 1.5, 1.0)
        };
        let speaker_signal = if offset == 0.0 {
            delta(len, center - 5, 1.0)
        } else {
            gaussian_pulse(len, center as f64 - 5.0 - offset, 1.5, 1.0)
        };
        let noise_amp = [0.0_f64, 0.005, 0.01, 0.02, 0.05][(next_lcg(&mut state) % 5) as usize];
        let gaussian = next_lcg(&mut state) % 2 == 0;
        let seed = next_lcg(&mut state);
        let noise = |s: u64| {
            if gaussian {
                noise_gaussian(len, s, noise_amp)
            } else {
                noise_uniform(len, s, noise_amp)
            }
        };
        let (reference, speaker) = if noise_amp == 0.0 {
            (reference.clone(), speaker_signal.clone())
        } else {
            let add = next_lcg(&mut state) % 3;
            let r = if add == 1 {
                reference.clone()
            } else {
                add_noise(&reference, &noise(seed))
            };
            let s = if add == 2 {
                speaker_signal.clone()
            } else {
                add_noise(&speaker_signal, &noise(seed + 7777))
            };
            (r, s)
        };
        let input = input_with_rate(reference, speaker, rate);
        let label =
            format!("pure len={len} rate={rate} off={offset} noise={noise_amp} g={gaussian}");
        if let Some(proposal) = assert_any_proposal_is_fail_closed(&input, &label) {
            pure_accepted += 1;
            let repeat = speaker_repeat(&proposal);
            let legacy_zero_lag = noise_amp == 0.0 && offset == 0.0;
            assert_no_fake_second_tap(repeat, legacy_zero_lag, &label);
            if noise_amp == 0.0 {
                assert_close(repeat.lag_samples, 5.0 + offset, 0.05, &label);
            }
        } else {
            let refusal = expect_refusal(&input);
            assert!(
                ambiguous_pslr(&refusal).is_some(),
                "{label}: conservative refusal must be AmbiguousPeak: {:?}",
                refusal.reasons
            );
            pure_conservatively_refused += 1;
        }
    }
    assert_eq!(
        pure_accepted + pure_conservatively_refused,
        60,
        "pure accounting"
    );
    // Under the r13 exact clean certificate, clean continuous-shift Gaussian
    // fractional singletons are conservatively refused; exact delta singletons
    // and enough noisy Pure cases still accept (non-vacuous conservative mix).
    assert!(pure_accepted >= 5, "pure_accepted={pure_accepted}");
    assert!(
        pure_conservatively_refused > 0,
        "expected conservative refusals"
    );
}
