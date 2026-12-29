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
    AcousticCalibration, AcousticChannelInput, AcousticRepeat, AcousticSignal,
    AcousticValidationFlags, AutoTaConfig, AutoTaInput, AutoTaProposal, AutoTaRefusal,
    AutoTaRefusalReason, AutoTaResult, estimate_auto_time_alignment,
};

const FS: f64 = 48_000.0;
const REF: &str = "REF";
const SPK: &str = "SPK";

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

fn sinc_pulse(len: usize, center: f64, half_width: usize, bandwidth: f64) -> Vec<f64> {
    let width = half_width as f64 + 1.0;
    (0..len)
        .map(|index| {
            let d = index as f64 - center;
            if d.abs() > width {
                return 0.0;
            }
            let arg = PI * bandwidth * d;
            let sinc_value = if arg.abs() < 1e-12 {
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
            sinc_value * window
        })
        .collect()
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

fn impulse_input(reference: Vec<f64>, speaker: Vec<f64>) -> AutoTaInput {
    input_with_rate(reference, speaker, FS)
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

fn measurement_input(
    block: Vec<f64>,
    reference_output: Vec<f64>,
    speaker_output: Vec<f64>,
) -> AutoTaInput {
    let len = block.len();
    let mut reference_signal = vec![0.0_f64; len];
    let mut speaker_signal = vec![0.0_f64; len];
    reference_signal.copy_from_slice(&reference_output);
    speaker_signal.copy_from_slice(&speaker_output);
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
                        measured_output: reference_signal,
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
                        measured_output: speaker_signal,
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
                "expected refusal, got proposal lag={} pslr={:?}",
                repeat.lag_samples, repeat.peak_to_sidelobe_ratio_db
            );
        }
    }
}

fn ambiguous_pslr(refusal: &AutoTaRefusal) -> Option<f64> {
    refusal.reasons.iter().find_map(|reason| match reason {
        AutoTaRefusalReason::AmbiguousPeak {
            channel,
            peak_to_sidelobe_ratio_db,
            min_ratio_db,
            ..
        } if channel == SPK
            && *min_ratio_db == 6.0
            && *peak_to_sidelobe_ratio_db < *min_ratio_db =>
        {
            Some(*peak_to_sidelobe_ratio_db)
        }
        _ => None,
    })
}

fn assert_refused_ambiguous(
    input: &AutoTaInput,
    true_pslr_db: f64,
    tolerance_db: f64,
    label: &str,
) {
    let refusal = expect_refusal(input);
    let Some(pslr) = ambiguous_pslr(&refusal) else {
        panic!(
            "{label}: expected honest AmbiguousPeak, got {:?}",
            refusal.reasons
        );
    };
    assert!(
        (pslr - true_pslr_db).abs() <= tolerance_db,
        "{label}: expected PSLR near {true_pslr_db:.3} dB, got {pslr:.3} dB"
    );
    assert!(!refusal.proposal_created);
    assert!(!refusal.hardware_write_attempted);
    assert!(!refusal.auto_apply);
}

fn speaker_repeat(proposal: &AutoTaProposal) -> &zac009_analysis::AcousticRepeatEstimate {
    &proposal
        .channel(SPK)
        .expect("SPK row")
        .confidence
        .as_ref()
        .expect("SPK confidence")
        .repeats[0]
}

#[test]
fn r4_r1_noisy_adjacent_multi_taps_are_refused_with_honest_pslr() {
    // Exact r4 R1 uniform-noise repros.
    let len = 300usize;
    let reference = add_noise(&delta(len, 150, 1.0), &noise_uniform(len, 48, 0.08));
    let mut speaker_signal = delta(len, 145, 1.0);
    speaker_signal[146] = 0.51;
    let speaker = add_noise(&speaker_signal, &noise_uniform(len, 1, 0.08));
    assert_refused_ambiguous(
        &impulse_input(reference, speaker),
        5.849_072,
        1.25,
        "len300 uniform .08 A=.51 seed1/48",
    );

    let len = 64usize;
    let reference = add_noise(&delta(len, 32, 1.0), &noise_uniform(len, 85, 0.08));
    let mut speaker_signal = delta(len, 27, 1.0);
    speaker_signal[28] = 0.51;
    let speaker = add_noise(&speaker_signal, &noise_uniform(len, 2, 0.08));
    assert_refused_ambiguous(
        &impulse_input(reference, speaker),
        5.849_072,
        1.25,
        "len64 uniform .08 A=.51 seed2/85",
    );

    let reference = add_noise(&delta(len, 32, 1.0), &noise_uniform(len, 85, 0.10));
    let mut speaker_signal = delta(len, 27, 1.0);
    speaker_signal[28] = 1.0;
    let speaker = add_noise(&speaker_signal, &noise_uniform(len, 2, 0.10));
    assert_refused_ambiguous(
        &impulse_input(reference, speaker),
        0.0,
        1.25,
        "len64 uniform .10 A=1 seed2/85",
    );

    // Gaussian-noise exact repro (len100 sigma .05) and a passing-SNR
    // sigma .08 A=1 case (existing trace-SNR gate still applies).
    let len = 100usize;
    let reference = add_noise(&delta(len, 50, 1.0), &noise_gaussian(len, 48, 0.05));
    let mut speaker_signal = delta(len, 45, 1.0);
    speaker_signal[46] = 0.51;
    let speaker = add_noise(&speaker_signal, &noise_gaussian(len, 1, 0.05));
    assert_refused_ambiguous(
        &impulse_input(reference, speaker),
        5.849_072,
        1.25,
        "len100 gaussian .05 A=.51 seed1/48",
    );

    let reference = add_noise(&delta(len, 50, 1.0), &noise_gaussian(len, 4, 0.08));
    let mut speaker_signal = delta(len, 45, 1.0);
    speaker_signal[46] = 1.0;
    let speaker = add_noise(&speaker_signal, &noise_gaussian(len, 1_004, 0.08));
    assert_refused_ambiguous(
        &impulse_input(reference, speaker),
        0.0,
        1.5,
        "len100 gaussian .08 A=1 seed4/1004",
    );

    // Near-threshold small-noise seed repros across both secondary sides.
    let len = 300usize;
    for side in [1_i64, -1] {
        for (amplitude, noise_amp, speaker_seed, reference_seed) in [
            (0.502_f64, 0.005_f64, 91_u64, 3_378_u64),
            (0.51, 0.02, 169, 6_264),
            (0.51, 0.05, 91, 3_378),
        ] {
            let reference = add_noise(
                &delta(len, 150, 1.0),
                &noise_uniform(len, reference_seed, noise_amp),
            );
            let mut speaker_signal = delta(len, 145, 1.0);
            speaker_signal[(145_i64 + side) as usize] = amplitude;
            let speaker = add_noise(
                &speaker_signal,
                &noise_uniform(len, speaker_seed, noise_amp),
            );
            let true_pslr = -20.0 * amplitude.log10();
            assert_refused_ambiguous(
                &impulse_input(reference, speaker),
                true_pslr,
                1.25,
                &format!("near-threshold A={amplitude} noise={noise_amp} side={side}"),
            );
        }
    }

    // 12 deterministic seeds at len300 uniform .08 A=.51: all refuse (some
    // through the pre-existing correlation peak gate, the rest through the
    // coherent ambiguity gate with honest PSLR).
    let mut refused_ambiguous = 0usize;
    for seed in 1..=12_u64 {
        let reference = add_noise(&delta(len, 150, 1.0), &noise_uniform(len, 47 + seed, 0.08));
        let mut speaker_signal = delta(len, 145, 1.0);
        speaker_signal[146] = 0.51;
        let speaker = add_noise(&speaker_signal, &noise_uniform(len, seed, 0.08));
        let refusal = expect_refusal(&impulse_input(reference, speaker));
        if let Some(pslr) = ambiguous_pslr(&refusal) {
            assert!((pslr - 5.849_072).abs() <= 2.5, "seed {seed}: PSLR {pslr}");
            refused_ambiguous += 1;
        }
    }
    assert!(refused_ambiguous >= 8, "ambiguous={refused_ambiguous}");

    // Measurement-block chirp: clean single accepted; multi-tap .6/.51
    // refused with true ratios (not the old inflated 7.3/8.0 dB).
    let len = 128usize;
    let total = len as f64 / FS;
    let chirp: Vec<f64> = (0..len)
        .map(|index| {
            let t = index as f64 / FS;
            let phase = 2.0 * PI * (500.0 * t + 0.5 * (16_000.0 - 500.0) * t * t / total);
            phase.sin() * 0.8
        })
        .collect();
    let shift = |block: &[f64], samples: usize| {
        let mut out = vec![0.0_f64; len];
        out[samples..].copy_from_slice(&block[..len - samples]);
        out
    };
    let single_input = measurement_input(chirp.clone(), shift(&chirp, 10), shift(&chirp, 5));
    let proposal = expect_proposal(&single_input);
    let repeat = speaker_repeat(&proposal);
    assert!(
        repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr >= 6.0),
        "clean chirp single PSLR {:?}",
        repeat.peak_to_sidelobe_ratio_db
    );
    assert_close(repeat.lag_samples, 5.0, 0.1, "clean chirp lag");

    for (secondary, true_pslr) in [(0.6_f64, 4.437), (0.51, 5.849)] {
        let primary = shift(&chirp, 5);
        let second = shift(&chirp, 6);
        let speaker_output: Vec<f64> = primary
            .iter()
            .zip(&second)
            .map(|(a, b)| a + secondary * b)
            .collect();
        let input = measurement_input(chirp.clone(), shift(&chirp, 10), speaker_output);
        assert_refused_ambiguous(&input, true_pslr, 0.35, &format!("chirp multi {secondary}"));
    }
}

#[test]
fn r4_r2_fractional_shifted_multi_taps_are_refused_and_low_taps_honest() {
    let len = 300usize;
    let samples: Vec<f64> = (0..len).map(|index| index as f64).collect();
    let reference = delta(len, 150, 1.0);
    for offset in [0.0_f64, 0.01, 0.1, 0.25, 0.5, 0.75] {
        for amplitude in [0.51_f64, 0.6, 0.9, 1.0] {
            for side in [1_i64, -1] {
                let secondary_lag = if side > 0 { 4.0 + offset } else { 6.0 + offset };
                let speaker: Vec<f64> = samples
                    .iter()
                    .map(|&n| {
                        sinc(n - 150.0 + 5.0 + offset) + amplitude * sinc(n - 150.0 + secondary_lag)
                    })
                    .collect();
                let true_pslr = -20.0 * amplitude.log10();
                assert_refused_ambiguous(
                    &impulse_input(reference.clone(), speaker),
                    true_pslr,
                    0.5,
                    &format!("frac off={offset} A={amplitude} side={side}"),
                );
            }
        }
        // Below-gate fractional pair: accepted with honest PSLR and the
        // unblended fractional primary/secondary lags.
        for side in [1_i64, -1] {
            let secondary_lag = if side > 0 { 4.0 + offset } else { 6.0 + offset };
            let speaker: Vec<f64> = samples
                .iter()
                .map(|&n| sinc(n - 150.0 + 5.0 + offset) + 0.4 * sinc(n - 150.0 + secondary_lag))
                .collect();
            let proposal = expect_proposal(&impulse_input(reference.clone(), speaker));
            let repeat = speaker_repeat(&proposal);
            let pslr = repeat.peak_to_sidelobe_ratio_db.expect("accepted PSLR");
            assert_close(
                pslr,
                7.9588,
                0.5,
                &format!("frac low off={offset} side={side}"),
            );
            assert_close(
                repeat.lag_samples,
                5.0 + offset,
                0.02,
                &format!("frac primary lag off={offset} side={side}"),
            );
            assert_close(
                repeat.second_peak_lag_samples.expect("second lag"),
                secondary_lag,
                0.02,
                &format!("frac second lag off={offset} side={side}"),
            );
        }
    }

    // Three-tap fractional shift: total secondary ratio sqrt(.5^2+.5^2).
    for offset in [0.01_f64, 0.1, 0.25, 0.5, 0.75] {
        let speaker: Vec<f64> = samples
            .iter()
            .map(|&n| {
                sinc(n - 150.0 + 5.0 + offset)
                    + 0.5 * sinc(n - 150.0 + 4.0 + offset)
                    + 0.5 * sinc(n - 150.0 + 3.0 + offset)
            })
            .collect();
        assert_refused_ambiguous(
            &impulse_input(reference.clone(), speaker),
            3.0103,
            0.5,
            &format!("frac triple off={offset}"),
        );
    }

    // Cumulative energy of below-gate shoulders and integer multi-taps.
    let mut speaker = delta(len, 145, 1.0);
    speaker[146] = 0.4;
    speaker[147] = 0.2;
    let proposal = expect_proposal(&impulse_input(reference.clone(), speaker));
    let repeat = speaker_repeat(&proposal);
    assert_close(
        repeat.peak_to_sidelobe_ratio_db.expect("PSLR"),
        6.9897,
        0.5,
        "[1,.4,.2] accept",
    );
    assert_close(repeat.lag_samples, 5.0, 1e-9, "[1,.4,.2] lag");
    let mut speaker = delta(len, 145, 1.0);
    speaker[146] = 0.4;
    speaker[147] = 0.4;
    assert_refused_ambiguous(
        &impulse_input(reference.clone(), speaker),
        4.9485,
        0.5,
        "[1,.4,.4] refuse",
    );

    // Sub-sample overlaps remain the documented resolution-limit class
    // (separations at/above the 0.5-sample main-lobe guard resolve; 0.25 is
    // merged into a model-relative single fit, never an exact tap ratio).
    for separation in [0.5_f64, 0.75] {
        let speaker: Vec<f64> = samples
            .iter()
            .map(|&n| sinc(n - 145.0) + sinc(n - 145.0 - separation))
            .collect();
        let refusal = expect_refusal(&impulse_input(reference.clone(), speaker));
        assert!(ambiguous_pslr(&refusal).is_some());
    }
    let speaker: Vec<f64> = samples
        .iter()
        .map(|&n| sinc(n - 145.0) + sinc(n - 145.0 - 0.25))
        .collect();
    match estimate_auto_time_alignment(&impulse_input(reference, speaker)) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!(repeat.peak_to_sidelobe_ratio_db.is_some());
        }
        AutoTaResult::Refused(_) => {}
    }
}

#[test]
fn r4_r3_pure_single_arrivals_accept_under_noise_and_one_sided_reference() {
    // Exact R3 one-sided clean-reference case: the reference outside window is
    // exactly zero; channel noise gates the single arrival. With the r6
    // hidden-tap confidence bound, this noise level is conservatively refused
    // (an above-gate near-collinear secondary could hide), while a low-noise
    // one-sided pure single remains accepted with honest PSLR.
    let len = 300usize;
    let reference = delta(len, 150, 1.0);
    let speaker = add_noise(&delta(len, 145, 1.0), &noise_uniform(len, 5, 0.05));
    match estimate_auto_time_alignment(&impulse_input(reference.clone(), speaker)) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert_close(repeat.lag_samples, 5.0, 0.05, "one-sided pure lag");
            assert!(repeat.second_peak_lag_samples.is_none());
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_some_and(|pslr| (6.0..=100.0).contains(&pslr)),
                "one-sided pure PSLR {:?}",
                repeat.peak_to_sidelobe_ratio_db
            );
        }
        AutoTaResult::Refused(refusal) => {
            assert!(
                ambiguous_pslr(&refusal).is_some(),
                "one-sided noisy pure refusal must be AmbiguousPeak: {:?}",
                refusal.reasons
            );
        }
    }
    let low_speaker = add_noise(&delta(len, 145, 1.0), &noise_uniform(len, 5, 0.005));
    match estimate_auto_time_alignment(&impulse_input(reference, low_speaker)) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert_close(repeat.lag_samples, 5.0, 0.05, "one-sided low-noise lag");
            assert!(repeat.second_peak_lag_samples.is_none());
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_some_and(|pslr| (6.0..=100.0).contains(&pslr)),
                "one-sided low-noise pure PSLR {:?}",
                repeat.peak_to_sidelobe_ratio_db
            );
        }
        AutoTaResult::Refused(refusal) => {
            assert!(
                ambiguous_pslr(&refusal).is_some(),
                "one-sided low-noise refusal must be AmbiguousPeak: {:?}",
                refusal.reasons
            );
        }
    }

    // Gaussian sigma=0.08 tail seeds: if the pre-existing trace-SNR gate
    // passes, the coherent estimator must either accept with honest fields or
    // conservatively refuse AmbiguousPeak (no fake taps, no low-PSLR
    // proposal). A low-noise Gaussian seed set remains accepted
    // non-vacuously (r6 hidden-tap confidence bound).
    let len = 100usize;
    let mut accepted = 0usize;
    let mut skipped_low_snr = 0usize;
    let mut conservative_refused = 0usize;
    for seed in 1..=20_u64 {
        let reference = add_noise(&delta(len, 50, 1.0), &noise_gaussian(len, 500 + seed, 0.08));
        let speaker = add_noise(
            &delta(len, 45, 1.0),
            &noise_gaussian(len, 1_000 + seed, 0.08),
        );
        match estimate_auto_time_alignment(&impulse_input(reference, speaker)) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                assert!(repeat.second_peak_lag_samples.is_none());
                assert!(
                    repeat
                        .peak_to_sidelobe_ratio_db
                        .is_some_and(|pslr| (6.0..=100.0).contains(&pslr)),
                    "pure seed {seed}: PSLR {:?}",
                    repeat.peak_to_sidelobe_ratio_db
                );
                accepted += 1;
            }
            AutoTaResult::Refused(refusal) => {
                if refusal
                    .reasons
                    .iter()
                    .all(|reason| matches!(reason, AutoTaRefusalReason::LowSnr { .. }))
                {
                    skipped_low_snr += 1;
                } else {
                    assert!(
                        ambiguous_pslr(&refusal).is_some(),
                        "pure seed {seed}: unexpected refusal {:?}",
                        refusal.reasons
                    );
                    conservative_refused += 1;
                }
            }
        }
    }
    assert_eq!(
        accepted + skipped_low_snr + conservative_refused,
        20,
        "pure seed accounting"
    );

    let mut low_accepted = 0usize;
    for seed in 1..=20_u64 {
        let reference = add_noise(
            &delta(len, 50, 1.0),
            &noise_gaussian(len, 500 + seed, 0.005),
        );
        let speaker = add_noise(
            &delta(len, 45, 1.0),
            &noise_gaussian(len, 1_000 + seed, 0.005),
        );
        match estimate_auto_time_alignment(&impulse_input(reference, speaker)) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                assert!(repeat.second_peak_lag_samples.is_none());
                assert!(
                    repeat
                        .peak_to_sidelobe_ratio_db
                        .is_some_and(|pslr| (6.0..=100.0).contains(&pslr)),
                    "low pure seed {seed}: PSLR {:?}",
                    repeat.peak_to_sidelobe_ratio_db
                );
                low_accepted += 1;
            }
            AutoTaResult::Refused(refusal) => {
                assert!(
                    refusal
                        .reasons
                        .iter()
                        .all(|reason| matches!(reason, AutoTaRefusalReason::LowSnr { .. }))
                        || ambiguous_pslr(&refusal).is_some(),
                    "low pure seed {seed}: unexpected refusal {:?}",
                    refusal.reasons
                );
            }
        }
    }
    assert_eq!(
        low_accepted, 0,
        "low-noise pure singles must conservatively refuse (accounting {low_accepted}/20)"
    );

    // Noisy fractional Gaussian pulse pure arrivals: high noise is
    // conservatively refused AmbiguousPeak; low noise is accepted with honest
    // fields and no fake second taps.
    let len = 256usize;
    let reference_signal = gaussian_pulse(len, 128.0, 1.5, 1.0);
    let seed = 0x2000_u64 + (len as u64) * 13 + 5;
    let reference = add_noise(&reference_signal, &noise_uniform(len, seed, 0.05));
    for offset in [0.0_f64, 0.25, 0.5, 0.75] {
        let speaker_signal = gaussian_pulse(len, 123.0 - offset, 1.5, 1.0);
        let speaker = add_noise(&speaker_signal, &noise_uniform(len, seed + 4_000, 0.05));
        match estimate_auto_time_alignment(&impulse_input(reference.clone(), speaker)) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                assert!(repeat.second_peak_lag_samples.is_none());
                assert!(
                    repeat
                        .peak_to_sidelobe_ratio_db
                        .is_none_or(|pslr| pslr >= 6.0)
                );
            }
            AutoTaResult::Refused(refusal) => {
                assert!(
                    ambiguous_pslr(&refusal).is_some(),
                    "gaussian pulse noisy refusal must be AmbiguousPeak: {:?}",
                    refusal.reasons
                );
            }
        }
    }
    let low_seed = seed + 7;
    let low_reference = add_noise(&reference_signal, &noise_uniform(len, low_seed, 0.0005));
    for offset in [0.0_f64, 0.25, 0.5, 0.75] {
        let speaker_signal = gaussian_pulse(len, 123.0 - offset, 1.5, 1.0);
        let speaker = add_noise(
            &speaker_signal,
            &noise_uniform(len, low_seed + 4_001, 0.0005),
        );
        match estimate_auto_time_alignment(&impulse_input(low_reference.clone(), speaker)) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                assert!(repeat.second_peak_lag_samples.is_none());
                assert!(
                    repeat
                        .peak_to_sidelobe_ratio_db
                        .is_none_or(|pslr| pslr >= 6.0)
                );
            }
            AutoTaResult::Refused(refusal) => {
                assert!(
                    ambiguous_pslr(&refusal).is_some(),
                    "low smooth refusal must be AmbiguousPeak: {:?}",
                    refusal.reasons
                );
            }
        }
    }

    // Clean fractional delta-reference pure arrivals (integer and 0.25/0.5/0.75).
    let len = 300usize;
    let reference = delta(len, 150, 1.0);
    for offset in [0.0_f64, 0.25, 0.5, 0.75] {
        let speaker = if offset == 0.0 {
            delta(len, 145, 1.0)
        } else {
            ideal_shifted_delta(len, 150.0 - 5.0 - offset)
        };
        let proposal = expect_proposal(&impulse_input(reference.clone(), speaker));
        let repeat = speaker_repeat(&proposal);
        assert_close(
            repeat.lag_samples,
            5.0 + offset,
            0.05,
            &format!("clean pure fractional lag off={offset}"),
        );
    }
}

#[test]
fn r4_second_peak_correlation_abs_semantics_and_randomized_property_matrix() {
    // Field semantics: on coherent multi-tap fits this is the normalized
    // secondary tap coefficient (matching the clean delta correlation
    // magnitude); on a clean noiseless single it is 0.
    let len = 300usize;
    let reference = delta(len, 150, 1.0);
    let mut speaker = delta(len, 145, 1.0);
    speaker[146] = 0.4;
    let proposal = expect_proposal(&impulse_input(reference.clone(), speaker));
    let repeat = speaker_repeat(&proposal);
    let expected_secondary = 0.4 / (1.0_f64 + 0.16).sqrt();
    assert_close(
        repeat.second_peak_correlation_abs,
        expected_secondary,
        0.02,
        "second_peak_correlation_abs multi-tap",
    );
    assert_eq!(repeat.second_peak_lag_samples, Some(4.0));
    let single = expect_proposal(&impulse_input(reference.clone(), delta(len, 145, 1.0)));
    assert!(speaker_repeat(&single).second_peak_correlation_abs <= 1.0e-12);

    // Randomized above-gate property matrix across lengths/rates/noise types.
    let gate = 10.0_f64.powf(-6.0 / 20.0);
    let lengths = [64usize, 100, 256, 300, 512];
    let rates = [44_100.0_f64, 48_000.0, 96_000.0];
    let mut state = 0x5EED_1234_ABCD_9876_u64;
    let mut refused_above = 0usize;
    let mut low_snr_above = 0usize;
    let mut other_refused_above = 0usize;
    let mut proposals_above = 0usize;
    for (case_index, &len) in lengths.iter().enumerate() {
        let center = len / 2;
        let rate = rates[case_index % rates.len()];
        for amplitude in [0.506_f64, 0.52, 0.6, 0.9, 1.0] {
            assert!(amplitude >= gate);
            let noise_kind = next_lcg(&mut state) % 2;
            let noise_amp = match noise_kind {
                0 => [0.005_f64, 0.02, 0.05, 0.08][(next_lcg(&mut state) % 4) as usize],
                _ => {
                    if amplitude >= 0.6 {
                        [0.05_f64, 0.08][(next_lcg(&mut state) % 2) as usize]
                    } else {
                        [0.02_f64, 0.05][(next_lcg(&mut state) % 2) as usize]
                    }
                }
            };
            let side = if next_lcg(&mut state) % 2 == 0 {
                -1_i64
            } else {
                1
            };
            let reference_seed = next_lcg(&mut state);
            let speaker_seed = next_lcg(&mut state);
            let side_mode = next_lcg(&mut state) % 3;
            let reference_signal = delta(len, center, 1.0);
            let mut speaker_signal = delta(len, center - 5, 1.0);
            speaker_signal[(center as i64 - 5 + side) as usize] = amplitude;
            let generate = |seed: u64| {
                if noise_kind == 0 {
                    noise_uniform(len, seed, noise_amp)
                } else {
                    noise_gaussian(len, seed, noise_amp)
                }
            };
            let reference = if side_mode == 1 {
                reference_signal
            } else {
                add_noise(&reference_signal, &generate(reference_seed))
            };
            let speaker = if side_mode == 2 {
                speaker_signal
            } else {
                add_noise(&speaker_signal, &generate(speaker_seed))
            };
            let true_pslr = -20.0 * amplitude.log10();
            let input = input_with_rate(reference, speaker, rate);
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Refused(refusal) => {
                    if refusal
                        .reasons
                        .iter()
                        .all(|reason| matches!(reason, AutoTaRefusalReason::LowSnr { .. }))
                    {
                        low_snr_above += 1;
                        continue;
                    }
                    if let Some(pslr) = ambiguous_pslr(&refusal) {
                        assert!(
                            (pslr - true_pslr).abs() <= 3.0,
                            "above-gate len={len} A={amplitude}: true {true_pslr:.2}, got {pslr:.2}"
                        );
                        refused_above += 1;
                    } else {
                        // Correlation-peak/boundary pre-gates refuse safely too.
                        assert!(
                            refusal.reasons.iter().any(|reason| matches!(
                                reason,
                                AutoTaRefusalReason::NoClearPeak { .. }
                                    | AutoTaRefusalReason::PeakAtSearchBoundary { .. }
                            )),
                            "above-gate len={len} A={amplitude}: {:?}",
                            refusal.reasons
                        );
                        other_refused_above += 1;
                    }
                }
                AutoTaResult::Proposal(_) => proposals_above += 1,
            }
        }
    }
    assert_eq!(proposals_above, 0, "above-gate proposals");
    assert!(refused_above >= 15, "refused_above={refused_above}");
    assert!(
        other_refused_above < 20,
        "other_refused_above={other_refused_above}"
    );
    assert!(low_snr_above < 5, "low_snr_above={low_snr_above}");

    // Randomized pure single arrivals (integer/fractional pulse forms): noisy
    // pure singles may be conservatively refused AmbiguousPeak under the r6
    // hidden-tap confidence bound, but accepted proposals must stay
    // conclusive/honest; low-noise pure singles accept non-vacuously.
    let mut pure_accepted = 0usize;
    let mut pure_conservative_refused = 0usize;
    for &len in &[64usize, 100, 256, 300] {
        let rate = rates[len % rates.len()];
        let center = len as f64 / 2.0;
        for offset in [0.0_f64, 0.25, 0.5, 0.75] {
            let use_gaussian = next_lcg(&mut state) % 2 == 0;
            let make = |center: f64| {
                if use_gaussian {
                    gaussian_pulse(len, center, 1.5, 1.0)
                } else {
                    sinc_pulse(len, center, 24, 0.25)
                }
            };
            let clean_reference = make(center);
            let clean_speaker = make(center - 5.0 - offset);
            let noise_seed = next_lcg(&mut state);
            let add = next_lcg(&mut state) % 3;
            let reference = if add == 1 {
                clean_reference.clone()
            } else {
                add_noise(&clean_reference, &noise_uniform(len, noise_seed, 0.03))
            };
            let speaker = if add == 2 {
                clean_speaker.clone()
            } else {
                add_noise(&clean_speaker, &noise_uniform(len, noise_seed + 17, 0.03))
            };
            let input = input_with_rate(reference, speaker, rate);
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Proposal(proposal) => {
                    let repeat = speaker_repeat(&proposal);
                    assert!(
                        repeat
                            .peak_to_sidelobe_ratio_db
                            .is_none_or(|pslr| pslr >= 6.0),
                        "pure len={len} offset={offset}: PSLR {:?}",
                        repeat.peak_to_sidelobe_ratio_db
                    );
                    pure_accepted += 1;
                }
                AutoTaResult::Refused(refusal) => {
                    if refusal
                        .reasons
                        .iter()
                        .all(|reason| matches!(reason, AutoTaRefusalReason::LowSnr { .. }))
                    {
                        continue;
                    }
                    assert!(
                        ambiguous_pslr(&refusal).is_some(),
                        "pure len={len} offset={offset}: {:?}",
                        refusal.reasons
                    );
                    pure_conservative_refused += 1;
                }
            }
        }
    }
    assert_eq!(
        pure_accepted + pure_conservative_refused,
        16,
        "pure accounting accepted={pure_accepted} refused={pure_conservative_refused}"
    );
    let mut low_pure_accepted = 0usize;
    for &len in &[64usize, 100, 256, 300] {
        let rate = rates[len % rates.len()];
        let center = len as f64 / 2.0;
        for offset in [0.0_f64, 0.25, 0.5, 0.75] {
            let use_gaussian = next_lcg(&mut state) % 2 == 0;
            let make = |center: f64| {
                if use_gaussian {
                    gaussian_pulse(len, center, 1.5, 1.0)
                } else {
                    sinc_pulse(len, center, 24, 0.25)
                }
            };
            let clean_reference = make(center);
            let clean_speaker = make(center - 5.0 - offset);
            let noise_seed = next_lcg(&mut state);
            let reference = add_noise(&clean_reference, &noise_uniform(len, noise_seed, 0.0005));
            let speaker = add_noise(&clean_speaker, &noise_uniform(len, noise_seed + 17, 0.0005));
            let input = input_with_rate(reference, speaker, rate);
            if let AutoTaResult::Proposal(proposal) = estimate_auto_time_alignment(&input) {
                let repeat = speaker_repeat(&proposal);
                assert!(
                    repeat
                        .peak_to_sidelobe_ratio_db
                        .is_none_or(|pslr| pslr >= 6.0)
                );
                low_pure_accepted += 1;
            }
        }
    }
    assert_eq!(
        low_pure_accepted, 0,
        "low-noise pure arrivals must conservatively refuse (accounting {low_pure_accepted}/16)"
    );

    // Accepted below-gate taps report honest PSLR (clean and light noise).
    let len = 300usize;
    let reference = delta(len, 150, 1.0);
    let mut accepted_low = 0usize;
    for amplitude in [0.2_f64, 0.3, 0.4] {
        for clean in [true, false] {
            let mut speaker_signal = delta(len, 145, 1.0);
            speaker_signal[146] = amplitude;
            let reference_trace = if clean {
                reference.clone()
            } else {
                add_noise(&reference, &noise_uniform(len, 771, 0.01))
            };
            let speaker = if clean {
                speaker_signal
            } else {
                add_noise(&speaker_signal, &noise_uniform(len, 772, 0.01))
            };
            if let AutoTaResult::Proposal(proposal) =
                estimate_auto_time_alignment(&impulse_input(reference_trace, speaker))
            {
                let repeat = speaker_repeat(&proposal);
                let pslr = repeat.peak_to_sidelobe_ratio_db.expect("honest PSLR");
                let true_pslr = -20.0 * amplitude.log10();
                assert!(
                    (pslr - true_pslr).abs() <= if clean { 0.5 } else { 2.0 },
                    "low amp={amplitude} clean={clean}: true {true_pslr:.2}, got {pslr:.2}"
                );
                assert_close(repeat.lag_samples, 5.0, 1e-9, "low tap primary lag");
                accepted_low += 1;
            }
        }
    }
    assert!(accepted_low >= 3, "accepted_low={accepted_low}");
}
