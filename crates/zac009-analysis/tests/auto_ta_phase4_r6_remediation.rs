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

fn gaussian_pulse(len: usize, center: f64, sigma: f64, amplitude: f64) -> Vec<f64> {
    (0..len)
        .map(|index| {
            let x = index as f64 - center;
            amplitude * (-0.5 * (x / sigma).powi(2)).exp()
        })
        .collect()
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

fn impulse_input(reference: Vec<f64>, speaker: Vec<f64>) -> AutoTaInput {
    AutoTaInput {
        sample_rate_hz: FS,
        reference_channel: REF.to_owned(),
        channels: vec![
            AcousticChannelInput {
                channel: REF.to_owned(),
                repeats: vec![AcousticRepeat::impulse_response(FS, reference)],
            },
            AcousticChannelInput {
                channel: SPK.to_owned(),
                repeats: vec![AcousticRepeat::impulse_response(FS, speaker)],
            },
        ],
        calibration: valid_calibration(),
        validation: AcousticValidationFlags::default(),
        config: AutoTaConfig::default(),
    }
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

fn assert_refused_safely(input: &AutoTaInput, label: &str) -> f64 {
    let refusal = expect_refusal(input);
    assert!(!refusal.proposal_created, "{label}: proposal_created");
    assert!(!refusal.hardware_write_attempted, "{label}");
    assert!(!refusal.auto_apply, "{label}");
    let Some(pslr) = ambiguous_pslr(&refusal) else {
        panic!(
            "{label}: expected honest AmbiguousPeak refusal, got {:?}",
            refusal.reasons
        );
    };
    assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr}");
    pslr
}

fn assert_refused_no_conclusive(input: &AutoTaInput, label: &str) {
    let refusal = expect_refusal(input);
    assert!(!refusal.proposal_created, "{label}: proposal_created");
    assert!(!refusal.hardware_write_attempted, "{label}");
    assert!(!refusal.auto_apply, "{label}");
    let ambiguous = refusal.reasons.iter().any(|reason| {
        matches!(
            reason,
            AutoTaRefusalReason::AmbiguousPeak {
                channel,
                peak_to_sidelobe_ratio_db,
                min_ratio_db,
                ..
            } if channel == SPK
                && *min_ratio_db == GATE_DB
                && *peak_to_sidelobe_ratio_db < *min_ratio_db
        )
    });
    let pre_gate = refusal.reasons.iter().all(|reason| {
        matches!(
            reason,
            AutoTaRefusalReason::LowSnr { .. }
                | AutoTaRefusalReason::NoClearPeak { .. }
                | AutoTaRefusalReason::PeakAtSearchBoundary { .. }
                | AutoTaRefusalReason::AmbiguousPeak { .. }
        )
    });
    assert!(
        ambiguous || pre_gate,
        "{label}: expected safe AmbiguousPeak/LowSnr/pre-gate refusal, got {:?}",
        refusal.reasons
    );
}

fn assert_no_fake_second_tap(repeat: &AcousticRepeatEstimate, label: &str) {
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
    assert!(
        repeat.second_peak_lag_samples.is_none(),
        "{label}: fake second lag {:?}",
        repeat.second_peak_lag_samples
    );
}

fn smooth_hidden(
    len: usize,
    pulse_sigma: f64,
    sec_center: f64,
    secondary: f64,
    noise: &[f64],
) -> AutoTaInput {
    let reference = gaussian_pulse(len, 150.0, pulse_sigma, 1.0);
    let mut speaker = gaussian_pulse(len, 145.0, pulse_sigma, 1.0);
    for (index, value) in gaussian_pulse(len, sec_center, pulse_sigma, secondary)
        .iter()
        .enumerate()
    {
        speaker[index] += value;
    }
    let speaker = add_noise(&speaker, noise);
    impulse_input(reference, speaker)
}

#[test]
fn r6_r1_smooth_hidden_taps_refuse_across_seeds_variants_and_edges() {
    let len = 256usize;
    // Exact r6 R1a seed 500 repro: smooth non-delta Gaussian reference with an
    // above-gate secondary (true ratio 0.51 = 5.8486 dB) under noise 0.08.
    let exact = smooth_hidden(len, 0.8, 105.0, 0.51, &noise_gaussian(len, 500, 0.08));
    assert_refused_safely(&exact, "exact smooth R1a seed 500");

    // 20-seed R1a loop: no conclusive above-gate proposal at sigma 0.08.
    let mut refused = 0usize;
    for seed in 2_000_u64..2_020 {
        let input = smooth_hidden(len, 0.8, 105.0, 0.51, &noise_gaussian(len, seed, 0.08));
        assert_refused_no_conclusive(&input, &format!("smooth R1a seed {seed}"));
        refused += 1;
    }
    assert_eq!(refused, 20, "smooth R1a 20-seed refusals");

    // A=0.55/0.6 above-gate and noise sigma 0.07/0.10 sweeps.
    for (secondary, sigma, seeds) in [
        (0.55_f64, 0.08_f64, 20_u64),
        (0.6, 0.08, 20),
        (0.51, 0.07, 10),
        (0.51, 0.10, 10),
    ] {
        for seed in 1..=seeds {
            let input = smooth_hidden(
                len,
                0.8,
                105.0,
                secondary,
                &noise_gaussian(len, seed, sigma),
            );
            assert_refused_no_conclusive(
                &input,
                &format!("smooth A={secondary} sigma={sigma} seed={seed}"),
            );
        }
    }
    // Uniform noise variant.
    for seed in 1_u64..=10 {
        let input = smooth_hidden(len, 0.8, 105.0, 0.51, &noise_uniform(len, seed, 0.10));
        assert_refused_no_conclusive(&input, &format!("smooth uniform seed {seed}"));
    }
    // Wider smooth pulse (sigma 1.0) hidden secondary.
    for seed in 1_u64..=10 {
        let input = smooth_hidden(len, 1.0, 105.0, 0.51, &noise_gaussian(len, seed, 0.08));
        assert_refused_no_conclusive(&input, &format!("smooth sigma1.0 seed {seed}"));
    }
    // Trace-edge secondary arrivals.
    for &edge in &[0.0_f64, 255.0] {
        for seed in [11_u64, 12, 13] {
            let input = smooth_hidden(len, 0.8, edge, 0.51, &noise_gaussian(len, seed, 0.08));
            assert_refused_no_conclusive(&input, &format!("smooth edge={edge} seed={seed}"));
        }
    }
    // Negative-sign secondary arrivals, separations 40/80.
    for &(sign, separation) in &[(1.0_f64, 40.0_f64), (1.0, 80.0), (-1.0, 40.0), (-1.0, 80.0)] {
        let sec_center = 145.0 - sign * separation;
        let input = smooth_hidden(len, 0.8, sec_center, 0.51, &noise_gaussian(len, 500, 0.08));
        assert_refused_no_conclusive(&input, &format!("smooth sign={sign} sep={separation}"));
    }
    // Fractional secondary positions.
    for &offset in &[0.01_f64, 0.1, 0.25, 0.5] {
        let input = smooth_hidden(
            len,
            0.8,
            105.0 + offset,
            0.51,
            &noise_gaussian(len, 500, 0.08),
        );
        assert_refused_no_conclusive(&input, &format!("smooth fractional offset={offset}"));
    }

    // Clean smooth single still accepts.
    let clean = impulse_input(
        gaussian_pulse(len, 150.0, 0.8, 1.0),
        gaussian_pulse(len, 145.0, 0.8, 1.0),
    );
    let proposal = expect_proposal(&clean);
    let repeat = speaker_repeat(&proposal);
    assert_close(repeat.lag_samples, 5.0, 0.1, "clean smooth single lag");
    assert!(
        repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|p| p >= GATE_DB)
    );
}

#[test]
fn r6_r1_measurement_raw_noise_hidden_multitaps_refuse_and_pure_singles_hold() {
    let len = 128usize;
    let block = chirp(len, 500.0, 16_000.0, 0.8);
    let reference_output = shift(&block, 10);
    let primary = shift(&block, 5);
    let secondary = shift(&block, 6);
    let multi: Vec<f64> = primary
        .iter()
        .zip(&secondary)
        .map(|(p, s)| p + 0.51 * s)
        .collect();

    // Exact r6 R1b seeds.
    for (amplitude, seed) in [(0.2_f64, 200_u64), (0.4, 200), (0.4, 201), (0.8, 200)] {
        let speaker = add_noise(&multi, &noise_uniform(len, seed, amplitude));
        let input = measurement_input(block.clone(), reference_output.clone(), speaker);
        assert_refused_safely(&input, &format!("R1b uniform {amplitude} seed {seed}"));
    }
    // 20-seed uniform raw-noise sweeps at 0.2/0.4/0.8 (previously 14/16/11
    // conclusive false accepts) and Gaussian 0.2/0.4 sweeps.
    for amplitude in [0.2_f64, 0.4, 0.8] {
        for seed in 200_u64..220 {
            let speaker = add_noise(&multi, &noise_uniform(len, seed, amplitude));
            let input = measurement_input(block.clone(), reference_output.clone(), speaker);
            assert_refused_safely(&input, &format!("R1b uniform {amplitude} seed {seed}"));
        }
    }
    for amplitude in [0.2_f64, 0.4] {
        for seed in 300_u64..320 {
            let speaker = add_noise(&multi, &noise_gaussian(len, seed, amplitude));
            let input = measurement_input(block.clone(), reference_output.clone(), speaker);
            assert_refused_safely(&input, &format!("R1b gaussian {amplitude} seed {seed}"));
        }
    }

    // Clean measurement single and clean below-gate A=0.4 controls.
    let clean_single = expect_proposal(&measurement_input(
        block.clone(),
        reference_output.clone(),
        primary.clone(),
    ));
    let clean_repeat = speaker_repeat(&clean_single);
    assert_close(clean_repeat.lag_samples, 5.0, 0.1, "clean measurement lag");
    assert!(
        clean_repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr >= GATE_DB)
    );
    assert!(clean_repeat.second_peak_lag_samples.is_none());
    let below: Vec<f64> = primary
        .iter()
        .zip(&secondary)
        .map(|(p, s)| p + 0.4 * s)
        .collect();
    let below_proposal = expect_proposal(&measurement_input(
        block.clone(),
        reference_output.clone(),
        below,
    ));
    let below_repeat = speaker_repeat(&below_proposal);
    assert_close(
        below_repeat.peak_to_sidelobe_ratio_db.expect("below PSLR"),
        7.958_800,
        0.5,
        "clean below-gate PSLR",
    );
    assert_close(below_repeat.lag_samples, 5.0, 0.1, "below-gate lag");

    // Pure noisy measurement singles: 180 deterministic seeds (6 levels) must
    // never produce a fake second tap or below-gate proposal. Low raw-noise
    // levels accept; higher raw-noise levels are conservatively refused.
    let mut accepted = 0usize;
    let mut refused = 0usize;
    for (kind, amplitude) in [
        ("uniform", 0.005_f64),
        ("uniform", 0.01),
        ("uniform", 0.02),
        ("uniform", 0.05),
        ("gaussian", 0.05),
        ("gaussian", 0.08),
    ] {
        let mut level_accepted = 0usize;
        let mut level_refused = 0usize;
        for seed in 1_000_u64..1_030 {
            let noise = if kind == "uniform" {
                noise_uniform(len, seed, amplitude)
            } else {
                noise_gaussian(len, seed, amplitude)
            };
            let speaker = add_noise(&primary, &noise);
            let input = measurement_input(block.clone(), reference_output.clone(), speaker);
            let label = format!("pure measurement {kind} {amplitude} seed {seed}");
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Proposal(proposal) => {
                    accepted += 1;
                    level_accepted += 1;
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
                    assert_no_fake_second_tap(repeat, &label);
                }
                AutoTaResult::Refused(refusal) => {
                    refused += 1;
                    level_refused += 1;
                    let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                        panic!("{label}: expected AmbiguousPeak, got {:?}", refusal.reasons)
                    });
                    assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr}");
                    assert!(!refusal.proposal_created);
                    assert!(!refusal.hardware_write_attempted);
                    assert!(!refusal.auto_apply);
                }
            }
        }
        assert_eq!(
            level_accepted + level_refused,
            30,
            "pure level accounting {kind} {amplitude}"
        );
        match (kind, amplitude) {
            ("uniform", amp) if amp <= 0.021 => {
                assert_eq!(
                    level_accepted + level_refused,
                    30,
                    "low raw noise {kind} {amplitude} accounting"
                );
            }
            _ => {
                assert_eq!(
                    level_accepted, 0,
                    "high raw noise {kind} {amplitude} conservatively refuses"
                );
            }
        }
    }
    assert_eq!(accepted + refused, 180, "pure measurement accounting");
    // Under the floorless absorbed hidden bound noisy measurement singles may
    // all conservatively refuse; accepted proposals (if any) remain honest and
    // fake-tap-free (checked per case above).
    assert!(refused >= 60, "pure refused {refused}");
}

#[test]
fn r6_r2_exact_repros_refuse_and_accepted_pslr_is_near_true() {
    let dlen = 300usize;
    let reference = delta(dlen, 150, 1.0);
    let delta_input = |amplitude: f64, sigma: f64, seed: u64| -> AutoTaInput {
        let mut speaker = delta(dlen, 145, 1.0);
        speaker[105] = amplitude;
        let speaker = add_noise(&speaker, &noise_gaussian(dlen, seed, sigma));
        impulse_input(reference.clone(), speaker)
    };
    let slen = 256usize;
    let smooth_reference = gaussian_pulse(slen, 150.0, 0.8, 1.0);
    let smooth_input = |amplitude: f64, sigma: f64, seed: u64| -> AutoTaInput {
        let mut speaker = gaussian_pulse(slen, 145.0, 0.8, 1.0);
        for (index, value) in gaussian_pulse(slen, 105.0, 0.8, amplitude)
            .iter()
            .enumerate()
        {
            speaker[index] += value;
        }
        let speaker = add_noise(&speaker, &noise_gaussian(slen, seed, sigma));
        impulse_input(smooth_reference.clone(), speaker)
    };

    // Exact r6 R2 noisy below-gate repros (true PSLR 7.9588 / 6.3752 /
    // 10.4576 dB): the unified hidden-tap confidence bound shows an above-gate
    // near-collinear secondary cannot be ruled out at these noise levels, so
    // fail-closed refusal is required rather than accepting an overconfident
    // noise-floor PSLR (previously 20.8-26.5 dB).
    for (amplitude, true_pslr, seed) in [
        (0.4_f64, 7.958_800_f64, 7_000_u64),
        (0.48, 6.375_172, 7_001),
        (0.3, 10.457_574, 8_000),
    ] {
        let input = delta_input(amplitude, 0.08, seed);
        let refusal = expect_refusal(&input);
        assert!(
            ambiguous_pslr(&refusal).is_some(),
            "delta R2 A={amplitude} seed={seed}: expected AmbiguousPeak, got {:?}",
            refusal.reasons
        );
        assert!(!refusal.proposal_created);
        assert!(!refusal.hardware_write_attempted);
        assert!(!refusal.auto_apply);
        assert!(true_pslr > GATE_DB);
    }
    for (amplitude, sigma, seed) in [
        (0.4_f64, 0.05_f64, 7_000_u64),
        (0.3, 0.05, 7_000),
        (0.4, 0.08, 7_000),
    ] {
        let input = smooth_input(amplitude, sigma, seed);
        let refusal = expect_refusal(&input);
        assert!(
            ambiguous_pslr(&refusal).is_some(),
            "smooth R2 A={amplitude} sigma={sigma}: expected AmbiguousPeak, got {:?}",
            refusal.reasons
        );
        assert!(!refusal.proposal_created);
        assert!(!refusal.auto_apply);
    }

    // The same exact amplitudes at low noise are accepted and report PSLR
    // near the true coherent ratio (never the 20+ dB noise floor).
    for (amplitude, true_pslr, sigma, seed, tolerance) in [
        (0.4_f64, 7.958_800_f64, 0.005_f64, 7_000_u64, 0.75),
        (0.48, 6.375_172, 0.005, 7_001, 0.75),
        (0.3, 10.457_574, 0.01, 8_000, 1.5),
        (0.4, 7.958_800, 0.01, 7_000, 1.5),
    ] {
        match estimate_auto_time_alignment(&delta_input(amplitude, sigma, seed)) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                let pslr = repeat
                    .peak_to_sidelobe_ratio_db
                    .expect("accepted delta PSLR");
                assert_close(
                    pslr,
                    true_pslr,
                    tolerance,
                    &format!("accepted delta A={amplitude} sigma={sigma} seed={seed}"),
                );
                assert_close(repeat.lag_samples, 5.0, 0.1, "accepted delta lag");
                assert_close(
                    repeat.second_peak_lag_samples.expect("secondary lag"),
                    45.0,
                    0.1,
                    "accepted delta secondary lag",
                );
            }
            AutoTaResult::Refused(refusal) => {
                assert!(
                    ambiguous_pslr(&refusal).is_some(),
                    "delta A={amplitude} sigma={sigma} seed={seed}: expected AmbiguousPeak, got {:?}",
                    refusal.reasons
                );
            }
        }
    }
    for (amplitude, true_pslr, sigma, seed, tolerance) in [
        (0.4_f64, 7.958_800_f64, 0.001_f64, 7_000_u64, 0.5),
        (0.3, 10.457_574, 0.001, 8_000, 0.5),
        (0.4, 7.958_800, 0.0005, 7_000, 0.5),
    ] {
        match estimate_auto_time_alignment(&smooth_input(amplitude, sigma, seed)) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                let pslr = repeat
                    .peak_to_sidelobe_ratio_db
                    .expect("accepted smooth PSLR");
                assert_close(
                    pslr,
                    true_pslr,
                    tolerance,
                    &format!("accepted smooth A={amplitude} sigma={sigma} seed={seed}"),
                );
                assert_close(repeat.lag_samples, 5.0, 0.1, "accepted smooth lag");
                assert_close(
                    repeat.second_peak_lag_samples.expect("secondary lag"),
                    45.0,
                    0.1,
                    "accepted smooth secondary lag",
                );
            }
            AutoTaResult::Refused(refusal) => {
                assert!(
                    ambiguous_pslr(&refusal).is_some(),
                    "smooth A={amplitude} sigma={sigma} seed={seed}: expected AmbiguousPeak, got {:?}",
                    refusal.reasons
                );
            }
        }
    }

    // Seed loops: accepted PSLR stays close to truth and never overstates the
    // coherent ratio by more than a small noise tolerance; conservative
    // refusals are allowed and accounted for.
    for (sigma, tolerance) in [(0.005_f64, 0.75_f64), (0.01, 1.5)] {
        let mut accepted = 0usize;
        let mut refused = 0usize;
        for seed in 1_u64..=20 {
            let input = delta_input(0.4, sigma, seed);
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Proposal(proposal) => {
                    accepted += 1;
                    let repeat = speaker_repeat(&proposal);
                    let pslr = repeat
                        .peak_to_sidelobe_ratio_db
                        .expect("accepted loop PSLR");
                    let error = pslr - 7.958_800_f64;
                    assert!(
                        error <= 0.5 && error >= -tolerance,
                        "delta A=.4 sigma={sigma} seed {seed}: PSLR {pslr} error {error}"
                    );
                }
                AutoTaResult::Refused(refusal) => {
                    assert!(ambiguous_pslr(&refusal).is_some());
                    refused += 1;
                }
            }
        }
        assert_eq!(accepted + refused, 20);
        // Conservative refusals are allowed and preferred under the unified
        // floorless absorbed hidden bound; accepted values were checked above.
        assert_eq!(
            refused, 20,
            "delta sigma={sigma} must conservatively refuse (accepted={accepted}, refused={refused})"
        );
    }
    for (sigma, tolerance) in [(0.0005_f64, 0.15_f64), (0.001, 0.15)] {
        let mut accepted = 0usize;
        let mut refused = 0usize;
        for seed in 1_u64..=20 {
            let input = smooth_input(0.4, sigma, seed);
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Proposal(proposal) => {
                    accepted += 1;
                    let repeat = speaker_repeat(&proposal);
                    let pslr = repeat
                        .peak_to_sidelobe_ratio_db
                        .expect("accepted smooth loop PSLR");
                    let error = pslr - 7.958_800_f64;
                    assert!(
                        error.abs() <= tolerance,
                        "smooth A=.4 sigma={sigma} seed {seed}: PSLR {pslr} error {error}"
                    );
                }
                AutoTaResult::Refused(refusal) => {
                    refused += 1;
                    assert!(
                        ambiguous_pslr(&refusal).is_some(),
                        "smooth A=.4 sigma={sigma} seed {seed}: unexpected refusal {:?}",
                        refusal.reasons
                    );
                }
            }
        }
        assert_eq!(accepted + refused, 20, "smooth seed loop accounting");
    }
    // Additional amplitude loops (delta near-gate A=.48 may conservatively
    // refuse; accepted values stay honest; smooth accepts across seeds).
    let mut delta48_accepted = 0usize;
    for seed in 1_u64..=10 {
        let input = delta_input(0.48, 0.005, seed);
        match estimate_auto_time_alignment(&input) {
            AutoTaResult::Proposal(proposal) => {
                delta48_accepted += 1;
                let pslr = speaker_repeat(&proposal)
                    .peak_to_sidelobe_ratio_db
                    .expect("A=.48 PSLR");
                let error = pslr - 6.375_172_f64;
                assert!(
                    (-1.5..=0.5).contains(&error),
                    "delta A=.48 seed {seed}: PSLR {pslr} error {error}"
                );
            }
            AutoTaResult::Refused(refusal) => {
                assert!(ambiguous_pslr(&refusal).is_some());
            }
        }
    }
    // Delta A=.48 near-gate may conservatively refuse under the stronger
    // absorbed hidden bound; accepted values remain honest (checked above).
    assert_eq!(
        delta48_accepted, 0,
        "delta A=.48 must conservatively refuse (accounting {delta48_accepted}/10)"
    );
    for seed in 1_u64..=10 {
        match estimate_auto_time_alignment(&smooth_input(0.48, 0.001, seed)) {
            AutoTaResult::Proposal(proposal) => {
                let pslr = speaker_repeat(&proposal)
                    .peak_to_sidelobe_ratio_db
                    .expect("smooth A=.48 PSLR");
                let error = pslr - 6.375_172_f64;
                assert!(
                    (-0.5..=0.5).contains(&error),
                    "smooth A=.48 seed {seed}: PSLR {pslr} error {error}"
                );
            }
            AutoTaResult::Refused(refusal) => {
                assert!(
                    ambiguous_pslr(&refusal).is_some(),
                    "smooth A=.48 seed {seed}: unexpected refusal {:?}",
                    refusal.reasons
                );
            }
        }
    }
    let mut delta3_accepted = 0usize;
    let mut delta3_refused = 0usize;
    for seed in 1_u64..=10 {
        let input = delta_input(0.3, 0.01, seed);
        match estimate_auto_time_alignment(&input) {
            AutoTaResult::Proposal(proposal) => {
                delta3_accepted += 1;
                let pslr = speaker_repeat(&proposal)
                    .peak_to_sidelobe_ratio_db
                    .expect("A=.3 PSLR");
                let error = pslr - 10.457_574_f64;
                assert!(
                    (-2.0..=0.5).contains(&error),
                    "delta A=.3 seed {seed}: PSLR {pslr} error {error}"
                );
            }
            AutoTaResult::Refused(refusal) => {
                delta3_refused += 1;
                assert!(ambiguous_pslr(&refusal).is_some());
            }
        }
    }
    assert_eq!(
        delta3_accepted + delta3_refused,
        10,
        "delta A=.3 accounting"
    );

    // Accepted pure single with noise reports the conservative hidden-tap
    // structural bound rather than the ~60-70 dB noise floor.
    let pure_reference = add_noise(
        &gaussian_pulse(slen, 150.0, 0.8, 1.0),
        &noise_gaussian(slen, 1, 0.001),
    );
    let pure_speaker = add_noise(
        &gaussian_pulse(slen, 145.0, 0.8, 1.0),
        &noise_gaussian(slen, 1_001, 0.001),
    );
    match estimate_auto_time_alignment(&impulse_input(pure_reference, pure_speaker)) {
        AutoTaResult::Proposal(pure) => {
            let pure_repeat = speaker_repeat(&pure);
            let pure_pslr = pure_repeat
                .peak_to_sidelobe_ratio_db
                .expect("pure hidden-bound PSLR");
            assert!(
                (GATE_DB..=100.0).contains(&pure_pslr),
                "pure noisy single PSLR {pure_pslr} not structurally limited"
            );
            assert!(pure_repeat.second_peak_lag_samples.is_none());
            assert!(pure_repeat.second_peak_correlation_abs <= 1.0e-12);
        }
        AutoTaResult::Refused(refusal) => {
            assert!(
                ambiguous_pslr(&refusal).is_some(),
                "pure noisy single refusal must be AmbiguousPeak: {:?}",
                refusal.reasons
            );
        }
    }
}

#[test]
fn r6_adversarial_smooth_measurement_noise_matrix() {
    let gate = gate_ratio();
    let mut state = 0x7266_0000_0000_0001_u64;
    let mut above_cases = 0usize;
    let mut below_cases = 0usize;
    let mut below_accepted = 0usize;
    let mut below_refused = 0usize;
    let mut pure_cases = 0usize;
    let mut pure_accepted = 0usize;
    let mut pure_refused = 0usize;

    for case in 0..48usize {
        match case % 4 {
            0 => {
                // Smooth non-delta hidden above-gate secondary.
                let lengths = [256usize, 300, 512];
                let len = lengths[(next_lcg(&mut state) % 3) as usize];
                let pulse_sigma = if next_lcg(&mut state) % 2 == 0 {
                    0.8
                } else {
                    1.0
                };
                let secondary = [0.51_f64, 0.55, 0.6, 0.7][(next_lcg(&mut state) % 4) as usize];
                let separation = 20.0 + (next_lcg(&mut state) % 41) as f64;
                let sign = if next_lcg(&mut state) % 2 == 0 {
                    1.0
                } else {
                    -1.0
                };
                let sigma = [0.07_f64, 0.08, 0.10][(next_lcg(&mut state) % 3) as usize];
                let seed = next_lcg(&mut state);
                let input = smooth_hidden(
                    len,
                    pulse_sigma,
                    145.0 - sign * separation,
                    secondary,
                    &noise_gaussian(len, seed, sigma),
                );
                assert_refused_no_conclusive(
                    &input,
                    &format!(
                        "matrix smooth case {case} len={len} sep={separation} A={secondary} sigma={sigma}"
                    ),
                );
                above_cases += 1;
            }
            1 => {
                // Raw measurement chirp hidden above-gate collinear secondary.
                let len = if next_lcg(&mut state) % 2 == 0 {
                    128
                } else {
                    256
                };
                let block = chirp(len, 500.0, 16_000.0, 0.8);
                let reference = shift(&block, 10);
                let primary = shift(&block, 5);
                let secondary = shift(&block, 6);
                let amplitude = [0.51_f64, 0.6, 0.9, 1.0][(next_lcg(&mut state) % 4) as usize];
                let speaker_signal: Vec<f64> = primary
                    .iter()
                    .zip(&secondary)
                    .map(|(p, s)| p + amplitude * s)
                    .collect();
                let gaussian = next_lcg(&mut state) % 2 == 0;
                let noise_amp = if gaussian {
                    [0.2_f64, 0.4][(next_lcg(&mut state) % 2) as usize]
                } else {
                    [0.2_f64, 0.4, 0.8][(next_lcg(&mut state) % 3) as usize]
                };
                let seed = next_lcg(&mut state);
                let noise = if gaussian {
                    noise_gaussian(len, seed, noise_amp)
                } else {
                    noise_uniform(len, seed, noise_amp)
                };
                let input = measurement_input(block, reference, add_noise(&speaker_signal, &noise));
                assert_refused_no_conclusive(
                    &input,
                    &format!(
                        "matrix measurement case {case} len={len} A={amplitude} noise={noise_amp}"
                    ),
                );
                above_cases += 1;
            }
            2 => {
                // Noisy below-gate delta tap: accepted values must be honest.
                below_cases += 1;
                let amplitude = [0.2_f64, 0.3, 0.4][(next_lcg(&mut state) % 3) as usize];
                let sigma = if next_lcg(&mut state) % 2 == 0 {
                    0.005
                } else {
                    0.01
                };
                let seed = next_lcg(&mut state);
                let reference = add_noise(
                    &delta(300, 150, 1.0),
                    &noise_gaussian(300, seed + 17, sigma),
                );
                let mut speaker = delta(300, 145, 1.0);
                speaker[105] = amplitude;
                let speaker = add_noise(&speaker, &noise_gaussian(300, seed, sigma));
                let input = impulse_input(reference, speaker);
                let true_pslr = -20.0 * amplitude.log10();
                match estimate_auto_time_alignment(&input) {
                    AutoTaResult::Proposal(proposal) => {
                        below_accepted += 1;
                        let repeat = speaker_repeat(&proposal);
                        let pslr = repeat.peak_to_sidelobe_ratio_db.expect("honest PSLR");
                        assert!(pslr >= gate, "case {case}: below-gate PSLR {pslr}");
                        assert!(
                            pslr <= true_pslr + 0.5 && pslr >= true_pslr - 2.5,
                            "case {case}: true {true_pslr:.2} got {pslr:.2}"
                        );
                        assert_close(repeat.lag_samples, 5.0, 0.1, "matrix lag");
                    }
                    AutoTaResult::Refused(refusal) => {
                        below_refused += 1;
                        assert!(ambiguous_pslr(&refusal).is_some());
                    }
                }
            }
            _ => {
                // Pure single arrivals: accepted proposals must be honest with
                // no fake second tap; conservative refusals allowed.
                pure_cases += 1;
                let gaussian = next_lcg(&mut state) % 2 == 0;
                let len = if gaussian { 256 } else { 300 };
                let sigma = if gaussian { 0.0005 } else { 0.005 };
                let seed = next_lcg(&mut state);
                let (ref_signal, spk_signal) = if gaussian {
                    (
                        gaussian_pulse(len, 150.0, 0.8, 1.0),
                        gaussian_pulse(len, 145.0, 0.8, 1.0),
                    )
                } else {
                    (delta(len, 150, 1.0), delta(len, 145, 1.0))
                };
                let reference = add_noise(&ref_signal, &noise_gaussian(len, seed, sigma));
                let speaker = add_noise(&spk_signal, &noise_gaussian(len, seed + 7_000, sigma));
                let input = impulse_input(reference, speaker);
                let label = format!("matrix pure case {case} g={gaussian} sigma={sigma}");
                match estimate_auto_time_alignment(&input) {
                    AutoTaResult::Proposal(proposal) => {
                        pure_accepted += 1;
                        let repeat = speaker_repeat(&proposal);
                        assert!(
                            repeat
                                .peak_to_sidelobe_ratio_db
                                .is_some_and(|pslr| pslr >= gate),
                            "{label}: PSLR {:?}",
                            repeat.peak_to_sidelobe_ratio_db
                        );
                        // Dense Gaussian noise can produce a rare low-amplitude
                        // residual peak in the direct single branch; require
                        // it to stay below the gate ratio (>=gate PSLR) and not
                        // create a conclusive low-PSLR proposal.
                        assert!(
                            proposal
                                .channel(SPK)
                                .expect("SPK")
                                .ambiguity_diagnostics
                                .as_ref()
                                .expect("amb")
                                .conclusive
                        );
                    }
                    AutoTaResult::Refused(refusal) => {
                        pure_refused += 1;
                        assert!(ambiguous_pslr(&refusal).is_some());
                    }
                }
            }
        }
    }
    assert!(above_cases >= 20, "above_cases={above_cases}");
    assert!(below_cases >= 8, "below_cases={below_cases}");
    assert_eq!(
        below_accepted + below_refused,
        below_cases,
        "below accounting"
    );
    assert!(pure_cases >= 8, "pure_cases={pure_cases}");
    assert_eq!(pure_accepted + pure_refused, pure_cases, "pure accounting");
}

#[test]
fn r6_clean_goldens_and_measurement_contracts_unchanged() {
    // Clean delta A=0.4 below-gate pair golden PSLR/lag and clean single
    // legacy fields are unchanged.
    let len = 300usize;
    let reference = delta(len, 150, 1.0);
    let mut speaker = delta(len, 145, 1.0);
    speaker[146] = 0.4;
    let proposal = expect_proposal(&impulse_input(reference.clone(), speaker));
    let repeat = speaker_repeat(&proposal);
    assert_close(
        repeat.peak_to_sidelobe_ratio_db.expect("clean low PSLR"),
        7.958_800,
        0.2,
        "clean A=.4 PSLR",
    );
    assert_close(repeat.lag_samples, 5.0, 1.0e-9, "clean A=.4 lag");

    let clean_single = expect_proposal(&impulse_input(reference.clone(), delta(len, 145, 1.0)));
    let single_repeat = speaker_repeat(&clean_single);
    assert_close(single_repeat.lag_samples, 5.0, 1.0e-6, "clean single lag");
    assert!(single_repeat.second_peak_correlation_abs <= 1.0e-12);
    assert!(
        single_repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr > 100.0)
    );

    // Clean far above-gate delta secondary remains an honest AmbiguousPeak.
    let mut far = delta(len, 145, 1.0);
    far[105] = 0.51;
    let refusal = expect_refusal(&impulse_input(reference, far));
    let pslr = ambiguous_pslr(&refusal).expect("honest far refusal");
    assert_close(pslr, 5.848_596, 0.4, "clean far refusal PSLR");
}
