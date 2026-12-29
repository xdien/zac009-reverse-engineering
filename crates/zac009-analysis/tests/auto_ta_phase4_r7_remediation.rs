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

fn assert_refused_no_conclusive(input: &AutoTaInput, label: &str) -> AutoTaRefusal {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel(SPK).expect("SPK");
            let repeat = &row.confidence.as_ref().expect("confidence").repeats[0];
            panic!(
                "{label}: conclusive/false proposal lag={} pslr={:?} conclusive={:?} 2nd={:?}",
                repeat.lag_samples,
                repeat.peak_to_sidelobe_ratio_db,
                row.ambiguity_diagnostics.as_ref().map(|a| a.conclusive),
                repeat.second_peak_lag_samples
            );
        }
        AutoTaResult::Refused(refusal) => {
            assert!(!refusal.proposal_created, "{label}: proposal_created");
            assert!(
                !refusal.hardware_write_attempted,
                "{label}: hardware_write_attempted"
            );
            assert!(!refusal.auto_apply, "{label}: auto_apply");
            let safe = refusal.reasons.iter().any(|reason| {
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
            }) || refusal.reasons.iter().all(|reason| {
                matches!(
                    reason,
                    AutoTaRefusalReason::LowSnr { .. }
                        | AutoTaRefusalReason::NoClearPeak { .. }
                        | AutoTaRefusalReason::PeakAtSearchBoundary { .. }
                        | AutoTaRefusalReason::AmbiguousPeak { .. }
                )
            });
            assert!(
                safe,
                "{label}: expected safe refusal without conclusive proposal, got {:?}",
                refusal.reasons
            );
            refusal
        }
    }
}

fn assert_refused_ambiguous(input: &AutoTaInput, label: &str) -> f64 {
    let refusal = assert_refused_no_conclusive(input, label);
    let Some(pslr) = ambiguous_pslr(&refusal) else {
        panic!(
            "{label}: expected honest AmbiguousPeak, got {:?}",
            refusal.reasons
        );
    };
    assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr}");
    pslr
}

fn smooth_pair_input(
    len: usize,
    primary_center: f64,
    secondary_center: f64,
    secondary_amp: f64,
    noise: Option<(&str, u64, f64)>,
) -> AutoTaInput {
    let reference_center = if len == 256 { 150.0 } else { len as f64 / 2.0 };
    let reference = gaussian_pulse(len, reference_center, 0.8, 1.0);
    let mut speaker = gaussian_pulse(len, primary_center, 0.8, 1.0);
    let sec = gaussian_pulse(len, secondary_center, 0.8, secondary_amp);
    for (slot, value) in speaker.iter_mut().zip(&sec) {
        *slot += value;
    }
    if let Some((kind, seed, amplitude)) = noise {
        let noise = if kind == "gaussian" {
            noise_gaussian(len, seed, amplitude)
        } else {
            noise_uniform(len, seed, amplitude)
        };
        speaker = add_noise(&speaker, &noise);
    }
    impulse_input(reference, speaker)
}

fn delta_pair_input(
    len: usize,
    primary_center: f64,
    secondary_center: f64,
    secondary_amp: f64,
    noise: Option<(&str, u64, f64)>,
) -> AutoTaInput {
    let reference = delta(len, len / 2, 1.0);
    let mut speaker = vec![0.0_f64; len];
    if primary_center.fract() == 0.0 {
        let index = primary_center as usize;
        if index < len {
            speaker[index] = 1.0;
        }
    } else {
        for (index, slot) in speaker.iter_mut().enumerate() {
            *slot = sinc(index as f64 - primary_center);
        }
    }
    for (index, slot) in speaker.iter_mut().enumerate() {
        *slot += secondary_amp * sinc(index as f64 - secondary_center);
    }
    if let Some((kind, seed, amplitude)) = noise {
        let noise = if kind == "gaussian" {
            noise_gaussian(len, seed, amplitude)
        } else {
            noise_uniform(len, seed, amplitude)
        };
        speaker = add_noise(&speaker, &noise);
    }
    impulse_input(reference, speaker)
}

#[test]
fn r7_r1_smooth_near_collinear_and_edges_refuse_and_single_accepts() {
    let len = 256usize;
    // Exact R1 clean smooth near-collinear pairs (true ratio 0.51 = 5.8486 dB).
    for sep in [0.35_f64, 0.5] {
        let input = smooth_pair_input(len, 145.0, 145.0 - sep, 0.51, None);
        assert_refused_ambiguous(&input, &format!("smooth clean sep={sep}"));
    }
    // Clean sep=1.0 above-gate refusal remains honest near the true ratio.
    let sep_one = smooth_pair_input(len, 145.0, 144.0, 0.51, None);
    let pslr = assert_refused_ambiguous(&sep_one, "smooth clean sep=1");
    assert!(
        (pslr - 5.848_596).abs() <= 0.5,
        "smooth clean sep=1 PSLR {pslr}"
    );
    // Exact noisy R1 smooth repros.
    for (sep, sigma, seed) in [
        (0.35_f64, 0.001_f64, 1_u64),
        (0.5, 0.001, 1),
        (0.35, 0.006, 1),
    ] {
        let input = smooth_pair_input(
            len,
            145.0,
            145.0 - sep,
            0.51,
            Some(("gaussian", seed, sigma)),
        );
        assert_refused_ambiguous(
            &input,
            &format!("smooth noisy sep={sep} sigma={sigma} seed={seed}"),
        );
    }
    // Smooth edge case (primary near sample 2.0, secondary at 2.35).
    for (sigma, seed) in [(0.003_f64, 5_u64), (0.001, 1)] {
        let input = smooth_pair_input(len, 2.0, 2.35, 0.51, Some(("gaussian", seed, sigma)));
        assert_refused_ambiguous(&input, &format!("smooth edge sigma={sigma} seed={seed}"));
    }
    // Positive-only and sparse noise near-collinear smooth pairs.
    for seed in 1_u64..=3 {
        let mut positive = noise_uniform(len, seed, 0.001);
        for value in &mut positive {
            *value = value.abs();
        }
        let mut reference = gaussian_pulse(len, 150.0, 0.8, 1.0);
        let mut speaker = gaussian_pulse(len, 145.0, 0.8, 1.0);
        let sec = gaussian_pulse(len, 144.65, 0.8, 0.51);
        for (slot, value) in speaker.iter_mut().zip(&sec) {
            *slot += value;
        }
        speaker = add_noise(&speaker, &positive);
        assert_refused_ambiguous(
            &impulse_input(reference.clone(), speaker),
            &format!("smooth positive-only noise seed={seed}"),
        );

        reference = gaussian_pulse(len, 150.0, 0.8, 1.0);
        let mut sparse = noise_gaussian(len, seed, 0.001);
        for (index, value) in sparse.iter_mut().enumerate() {
            if index % 2 == 1 {
                *value = 0.0;
            }
        }
        let mut speaker = gaussian_pulse(len, 145.0, 0.8, 1.0);
        for (slot, value) in speaker.iter_mut().zip(&sec) {
            *slot += value;
        }
        speaker = add_noise(&speaker, &sparse);
        assert_refused_ambiguous(
            &impulse_input(reference, speaker),
            &format!("smooth sparse noise seed={seed}"),
        );
    }
    // Smooth breadth across lengths, amplitudes, fractional primary centers,
    // both edges and Gaussian/uniform noise (stratified to cover each factor
    // without a full Cartesian explosion).
    let smooth_lengths = [128usize, 256, 512];
    let smooth_noises = [
        ("gaussian", 1_u64, 0.001_f64),
        ("gaussian", 1, 0.006),
        ("uniform", 2, 0.012),
        ("gaussian", 9001, 0.006),
    ];
    let mut smooth_breadth = 0usize;
    for case in 0..24usize {
        let len_b = smooth_lengths[case % 3];
        let sep = if (case / 3) % 2 == 0 { 0.35 } else { 0.5 };
        let amp = [0.51_f64, 0.55, 0.6][(case / 6) % 3];
        let centers = [
            2.0_f64,
            len_b as f64 - 2.0,
            0.5,
            len_b as f64 - 0.5,
            145.0_f64.min(len_b as f64 - 5.0),
            145.35_f64.min(len_b as f64 - 5.0),
        ];
        let center = centers[case % centers.len()];
        let sign = if case % 2 == 0 { 1.0 } else { -1.0 };
        let (kind, seed, sigma) = smooth_noises[case % smooth_noises.len()];
        let input = smooth_pair_input(
            len_b,
            center,
            center + sign * sep,
            amp,
            Some((kind, seed, sigma)),
        );
        assert_refused_no_conclusive(
            &input,
            &format!("smooth breadth len={len_b} center={center} sep={sep} amp={amp} {kind}"),
        );
        smooth_breadth += 1;
    }
    assert_eq!(smooth_breadth, 24, "smooth breadth accounting");
    // Clean smooth single arrival still accepts honestly.
    let clean_single = impulse_input(
        gaussian_pulse(len, 150.0, 0.8, 1.0),
        gaussian_pulse(len, 145.0, 0.8, 1.0),
    );
    let proposal = match estimate_auto_time_alignment(&clean_single) {
        AutoTaResult::Proposal(proposal) => proposal,
        AutoTaResult::Refused(refusal) => panic!("clean smooth single refused: {refusal}"),
    };
    let repeat = speaker_repeat(&proposal);
    assert!(
        (repeat.lag_samples - 5.0).abs() <= 0.1,
        "clean smooth single lag {}",
        repeat.lag_samples
    );
    assert!(
        repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr >= GATE_DB)
    );
    assert!(repeat.second_peak_lag_samples.is_none());
    assert!(repeat.second_peak_correlation_abs <= 1.0e-12);
    assert!(
        proposal
            .channel(SPK)
            .expect("SPK")
            .ambiguity_diagnostics
            .as_ref()
            .expect("ambiguity")
            .conclusive
    );
}

#[test]
fn r7_r1_delta_interior_and_edge_hidden_refuse() {
    // Exact R1b interior near-collinear noisy repros (len=300, secondary at
    // delay 5.35 = separation 0.35 from the primary at 5.0).
    let dlen = 300usize;
    let mut interior_speaker = delta(dlen, 145, 1.0);
    for (index, slot) in interior_speaker.iter_mut().enumerate() {
        *slot += 0.51 * sinc(index as f64 - 144.65);
    }
    for (sigma, seed) in [(0.012_f64, 2_u64), (0.015, 2)] {
        let speaker = add_noise(&interior_speaker, &noise_gaussian(dlen, seed, sigma));
        let input = impulse_input(delta(dlen, 150, 1.0), speaker);
        assert_refused_ambiguous(
            &input,
            &format!("delta interior sep=0.35 sigma={sigma} seed={seed}"),
        );
    }
    // Clean interior counterpart refuses honestly near the true ratio.
    let clean_interior = impulse_input(delta(dlen, 150, 1.0), interior_speaker.clone());
    let pslr = assert_refused_ambiguous(&clean_interior, "delta interior clean sep=0.35");
    assert!(
        (pslr - 5.848_596).abs() <= 0.6,
        "delta interior clean PSLR {pslr}"
    );
    // Exact R1c edge-truncated repros p=0 and p=299, sep=+0.35, sigma=.006
    // seed 9001.
    for p in [0usize, 299] {
        let input = delta_pair_input(
            dlen,
            p as f64,
            p as f64 + 0.35,
            0.51,
            Some(("gaussian", 9001, 0.006)),
        );
        assert_refused_ambiguous(&input, &format!("delta edge p={p} sep=+0.35 seed=9001"));
    }
    // Edge breadth across lengths, both edges, fractional primary centers,
    // amplitudes, separations and Gaussian/uniform noise (stratified matrix).
    let delta_lengths = [128usize, 256, 512];
    let delta_noises = [
        ("gaussian", 0.006_f64, 9001_u64),
        ("gaussian", 0.012, 2),
        ("uniform", 0.012, 2),
    ];
    let mut delta_breadth = 0usize;
    for case in 0..60usize {
        let len = delta_lengths[case % 3];
        let centers = [0.0_f64, len as f64 - 1.0, 0.35, 0.5, len as f64 - 0.5];
        let center = centers[(case / 3) % centers.len()];
        let sep = if (case / 7) % 2 == 0 { 0.35 } else { 0.5 };
        let amp = [0.51_f64, 0.55, 0.6][(case / 11) % 3];
        let sign = if (case / 5) % 2 == 0 { 1.0 } else { -1.0 };
        let (kind, sigma, seed) = delta_noises[case % 3];
        let input = delta_pair_input(
            len,
            center,
            center + sign * sep,
            amp,
            Some((kind, seed, sigma)),
        );
        assert_refused_no_conclusive(
            &input,
            &format!(
                "delta breadth len={len} center={center} sep={sep} amp={amp} sign={sign} {kind} {sigma}"
            ),
        );
        delta_breadth += 1;
    }
    assert_eq!(delta_breadth, 60, "delta breadth accounting");
    // Clean edge sep=0.5 pair refuses (no conclusive proposal).
    for p in [0usize, 299] {
        let input = delta_pair_input(dlen, p as f64, p as f64 + 0.5, 0.51, None);
        assert_refused_ambiguous(&input, &format!("delta clean edge p={p} sep=.5"));
    }
}

fn assert_honest_no_overstatement(
    result: AutoTaResult,
    true_pslr_db: f64,
    max_overstatement_db: f64,
    label: &str,
) -> Option<f64> {
    match result {
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel(SPK).expect("SPK");
            assert!(
                row.ambiguity_diagnostics
                    .as_ref()
                    .expect("ambiguity")
                    .conclusive,
                "{label}: inconclusive proposal"
            );
            let repeat = speaker_repeat(&proposal);
            let pslr = repeat
                .peak_to_sidelobe_ratio_db
                .expect("accepted PSLR must be reported");
            assert!(pslr >= GATE_DB, "{label}: accepted PSLR {pslr} < gate");
            let error = pslr - true_pslr_db;
            assert!(
                error <= max_overstatement_db,
                "{label}: overstatement {error:+.3} dB (reported {pslr:.3}, true {true_pslr_db:.3})"
            );
            Some(error)
        }
        AutoTaResult::Refused(refusal) => {
            assert!(!refusal.proposal_created, "{label}: proposal_created");
            assert!(
                !refusal.hardware_write_attempted,
                "{label}: hardware_write_attempted"
            );
            assert!(!refusal.auto_apply, "{label}: auto_apply");
            let Some(pslr) = ambiguous_pslr(&refusal) else {
                panic!(
                    "{label}: expected honest AmbiguousPeak refusal, got {:?}",
                    refusal.reasons
                );
            };
            assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr}");
            None
        }
    }
}

#[test]
fn r7_r2_measurement_repros_and_seed_sweep_do_not_overstate() {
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
    // Exact r7 R2 measurement cases: must never accept an overstated PSLR.
    for (amplitude, kind, noise_amp, seed, both) in [
        (0.3_f64, "gaussian", 0.02_f64, 4_u64, false),
        (0.4, "gaussian", 0.01, 4, false),
        (0.3, "uniform", 0.05, 21, false),
        (0.3, "gaussian", 0.05, 10, false),
        (0.3, "both", 0.02, 14, true),
    ] {
        let speaker_noise = if kind == "uniform" {
            noise_uniform(len, seed, noise_amp)
        } else {
            noise_gaussian(len, seed, noise_amp)
        };
        let speaker = add_noise(&multi(amplitude), &speaker_noise);
        let reference = if both {
            add_noise(&reference_output, &noise_uniform(len, seed, noise_amp))
        } else {
            reference_output.clone()
        };
        let input = measurement_input(block.clone(), reference, speaker);
        let true_pslr = -20.0 * amplitude.log10();
        let _ = assert_honest_no_overstatement(
            estimate_auto_time_alignment(&input),
            true_pslr,
            0.2,
            &format!("measurement R2 A={amplitude} {kind} {noise_amp} seed={seed}"),
        );
    }
    // 100-seed sweep at Gaussian .02 A=.3: no accepted overstatement.
    let true_pslr = -20.0 * 0.3_f64.log10();
    let mut accepted = 0usize;
    let mut refused = 0usize;
    let mut max_error = f64::NEG_INFINITY;
    let mut sum_error = 0.0;
    let mut over_02 = 0usize;
    let mut over_01 = 0usize;
    for seed in 1_u64..=100 {
        let speaker = add_noise(&multi(0.3), &noise_gaussian(len, seed, 0.02));
        let input = measurement_input(block.clone(), reference_output.clone(), speaker);
        if let Some(error) = assert_honest_no_overstatement(
            estimate_auto_time_alignment(&input),
            true_pslr,
            0.2,
            &format!("measurement sweep seed={seed}"),
        ) {
            accepted += 1;
            sum_error += error;
            if error > max_error {
                max_error = error;
            }
            if error > 0.2 {
                over_02 += 1;
            }
            if error > 0.1 {
                over_01 += 1;
            }
        } else {
            refused += 1;
        }
    }
    assert_eq!(accepted + refused, 100, "measurement sweep accounting");
    assert_eq!(over_02, 0, "measurement sweep over +0.2 dB");
    assert_eq!(over_01, 0, "measurement sweep over +0.1 dB");
    if accepted > 0 {
        let mean = sum_error / accepted as f64;
        assert!(mean <= 0.0, "measurement sweep mean error {mean}");
        assert!(max_error <= 0.1, "measurement sweep max error {max_error}");
    }
    // Uniform/both-channel measurement sweeps: honest or conservative refusal.
    for (kind, noise_amp, both) in [
        ("uniform", 0.02_f64, false),
        ("uniform", 0.05, false),
        ("gaussian", 0.02, true),
    ] {
        for seed in 1_u64..=20 {
            let base_noise = if kind == "uniform" {
                noise_uniform(len, seed, noise_amp)
            } else {
                noise_gaussian(len, seed, noise_amp)
            };
            let speaker = add_noise(&multi(0.3), &base_noise);
            let reference = if both {
                add_noise(&reference_output, &noise_uniform(len, seed, noise_amp))
            } else {
                reference_output.clone()
            };
            let input = measurement_input(block.clone(), reference, speaker);
            let _ = assert_honest_no_overstatement(
                estimate_auto_time_alignment(&input),
                true_pslr,
                0.2,
                &format!("measurement {kind} both={both} seed={seed}"),
            );
        }
    }
}

#[test]
fn r7_r2_direct_delta_smooth_sweeps_report_conservative_pslr() {
    let dlen = 300usize;
    let delta_reference = delta(dlen, 150, 1.0);
    let slen = 256usize;
    let smooth_reference = gaussian_pulse(slen, 150.0, 0.8, 1.0);
    let make_direct = |kind: &str, amp: f64, sigma: f64, seed: u64, both: bool| {
        let noise_kind = seed % 2 == 0;
        if kind == "delta" {
            let mut speaker_signal = delta(dlen, 145, 1.0);
            speaker_signal[105] = amp;
            let speaker_noise = if noise_kind {
                noise_gaussian(dlen, seed, sigma)
            } else {
                noise_uniform(dlen, seed, sigma)
            };
            let speaker = add_noise(&speaker_signal, &speaker_noise);
            let reference = if both {
                let reference_noise = if noise_kind {
                    noise_gaussian(dlen, seed + 555, sigma)
                } else {
                    noise_uniform(dlen, seed + 555, sigma)
                };
                add_noise(&delta_reference, &reference_noise)
            } else {
                delta_reference.clone()
            };
            impulse_input(reference, speaker)
        } else {
            let mut speaker_signal = gaussian_pulse(slen, 145.0, 0.8, 1.0);
            let sec = gaussian_pulse(slen, 105.0, 0.8, amp);
            for (slot, value) in speaker_signal.iter_mut().zip(&sec) {
                *slot += value;
            }
            let speaker_noise = if noise_kind {
                noise_gaussian(slen, seed, sigma)
            } else {
                noise_uniform(slen, seed, sigma)
            };
            let speaker = add_noise(&speaker_signal, &speaker_noise);
            let reference = if both {
                let reference_noise = if noise_kind {
                    noise_gaussian(slen, seed + 555, sigma)
                } else {
                    noise_uniform(slen, seed + 555, sigma)
                };
                add_noise(&smooth_reference, &reference_noise)
            } else {
                smooth_reference.clone()
            };
            impulse_input(reference, speaker)
        }
    };

    let mut total_accepted = 0usize;
    let mut total_cases = 0usize;
    let mut worst_overstatement = f64::NEG_INFINITY;
    let mut error_sum = 0.0;
    for kind in ["delta", "smooth"] {
        for amp in [0.2_f64, 0.3, 0.4, 0.48] {
            let true_pslr = -20.0 * amp.log10();
            for sigma in [0.005_f64, 0.01, 0.02] {
                for both in [false, true] {
                    for seed in 1_u64..=3 {
                        total_cases += 1;
                        let input = make_direct(kind, amp, sigma, seed, both);
                        if let Some(error) = assert_honest_no_overstatement(
                            estimate_auto_time_alignment(&input),
                            true_pslr,
                            0.2,
                            &format!("direct {kind} A={amp} sigma={sigma} both={both} seed={seed}"),
                        ) {
                            total_accepted += 1;
                            error_sum += error;
                            if error > worst_overstatement {
                                worst_overstatement = error;
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(total_cases, 144, "direct sweep accounting");
    // Conservative refusal of noisy direct cases is allowed under the
    // floorless absorbed hidden bound; accepted proposals stay honest.
    assert!(
        worst_overstatement <= 0.1,
        "direct sweep worst overstatement {worst_overstatement} dB"
    );
    if total_accepted > 0 {
        let mean = error_sum / total_accepted as f64;
        assert!(mean <= 0.0, "direct sweep mean error {mean} dB");
    }
    assert!(gate_ratio() < 1.0);

    // Longer direct sweeps for the selection-bias-prone high-noise cases: no
    // accepted seed may exceed +0.1 dB over truth.
    for (kind, amp, sigma) in [("delta", 0.4_f64, 0.01_f64), ("smooth", 0.3, 0.02)] {
        let true_pslr = -20.0 * amp.log10();
        let mut accepted = 0usize;
        let mut sum = 0.0;
        let mut max_error = f64::NEG_INFINITY;
        for seed in 1_u64..=40 {
            let input = make_direct(kind, amp, sigma, seed, false);
            if let Some(error) = assert_honest_no_overstatement(
                estimate_auto_time_alignment(&input),
                true_pslr,
                0.2,
                &format!("direct 100 {kind} A={amp} sigma={sigma} seed={seed}"),
            ) {
                accepted += 1;
                sum += error;
                if error > max_error {
                    max_error = error;
                }
            }
        }
        assert_eq!(
            accepted, 0,
            "direct {kind} A={amp} sigma={sigma} must conservatively refuse (accounting {accepted}/40)"
        );
        if accepted > 0 {
            let mean = sum / accepted as f64;
            assert!(mean <= 0.0, "direct 100 {kind} mean error {mean}");
            assert!(
                max_error <= 0.1,
                "direct 100 {kind} A={amp} sigma={sigma} max error {max_error}"
            );
        }
    }
}

#[test]
fn r7_random_adversarial_near_collinear_edge_noise_matrix() {
    let mut state = 0x7A7C_2026_1208_0001_u64;
    let mut above_cases = 0usize;
    let mut below_accepted = 0usize;
    let mut below_cases = 0usize;
    for case in 0..48usize {
        let use_smooth = next_lcg(&mut state) % 2 == 0;
        let len = [128usize, 256, 300, 512][(next_lcg(&mut state) % 4) as usize];
        let edge_mode = next_lcg(&mut state) % 4;
        let center = match edge_mode {
            0 => {
                if use_smooth {
                    2.0
                } else {
                    0.0
                }
            }
            1 => len as f64 - if use_smooth { 2.0 } else { 1.0 },
            2 => 0.35,
            _ => len as f64 / 2.0 - 5.0,
        };
        let sign = if next_lcg(&mut state) % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        let separation = [0.35_f64, 0.5, 1.0, 2.0][(next_lcg(&mut state) % 4) as usize];
        let above = case % 2 == 0;
        let amp = if above {
            [0.51_f64, 0.55, 0.6][(next_lcg(&mut state) % 3) as usize]
        } else {
            [0.2_f64, 0.3, 0.4][(next_lcg(&mut state) % 3) as usize]
        };
        let sigma = [0.001_f64, 0.006, 0.012][(next_lcg(&mut state) % 3) as usize];
        let noise_kind = if next_lcg(&mut state) % 2 == 0 {
            "gaussian"
        } else {
            "uniform"
        };
        let seed = 1 + (next_lcg(&mut state) % 10_000);
        let secondary_center = center + sign * separation;
        let input = if use_smooth {
            smooth_pair_input(
                len,
                center,
                secondary_center,
                amp,
                Some((noise_kind, seed, sigma)),
            )
        } else {
            delta_pair_input(
                len,
                center,
                secondary_center,
                amp,
                Some((noise_kind, seed, sigma)),
            )
        };
        let true_pslr = -20.0 * amp.log10();
        let label = format!(
            "matrix case={case} smooth={use_smooth} len={len} center={center} sep={separation} amp={amp} {noise_kind} {sigma}"
        );
        if above {
            above_cases += 1;
            let _ = assert_refused_no_conclusive(&input, &label);
        } else {
            below_cases += 1;
            if let Some(error) = assert_honest_no_overstatement(
                estimate_auto_time_alignment(&input),
                true_pslr,
                0.2,
                &label,
            ) {
                below_accepted += 1;
                assert!(error <= 0.1, "{label}: overstatement {error}");
            }
        }
    }
    assert!(above_cases >= 20, "above_cases={above_cases}");
    assert!(below_cases >= 20, "below_cases={below_cases}");
    // Noisy below-gate near-collinear cases may conservatively refuse under
    // the unified floorless absorbed hidden bound; accepted values were
    // checked honest above.
    assert_eq!(
        below_accepted, 0,
        "noisy below-gate near-collinear cases must conservatively refuse (accounting {below_accepted}/{below_cases})"
    );
}
