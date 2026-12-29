#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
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

fn chirp_shifted(len: usize, f0: f64, f1: f64, amp: f64, delay: f64) -> Vec<f64> {
    let total = len as f64 / FS;
    (0..len)
        .map(|index| {
            let t = index as f64 - delay;
            if t < 0.0 {
                0.0
            } else {
                let tau = t / FS;
                let phase = 2.0 * PI * (f0 * tau + 0.5 * (f1 - f0) * tau * tau / total);
                phase.sin() * amp
            }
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
        } if channel == SPK && *min_ratio_db == GATE_DB => Some(*peak_to_sidelobe_ratio_db),
        _ => None,
    })
}

fn assert_safe_refusal(refusal: &AutoTaRefusal, label: &str) {
    assert!(!refusal.proposal_created, "{label}: proposal_created");
    assert!(
        !refusal.hardware_write_attempted,
        "{label}: hardware_write_attempted"
    );
    assert!(!refusal.auto_apply, "{label}: auto_apply");
}

fn assert_refused_no_conclusive(input: &AutoTaInput, label: &str) -> AutoTaRefusal {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            let conclusive = proposal
                .channel(SPK)
                .expect("SPK")
                .ambiguity_diagnostics
                .as_ref()
                .is_some_and(|diagnostics| diagnostics.conclusive);
            panic!(
                "{label}: unexpected proposal conclusive={conclusive} lag={} pslr={:?}",
                repeat.lag_samples, repeat.peak_to_sidelobe_ratio_db
            );
        }
        AutoTaResult::Refused(refusal) => {
            assert_safe_refusal(&refusal, label);
            if let Some(pslr) = ambiguous_pslr(&refusal) {
                assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr} >= gate");
            }
            refusal
        }
    }
}

fn assert_refused_ambiguous(input: &AutoTaInput, label: &str) -> f64 {
    let refusal = assert_refused_no_conclusive(input, label);
    let Some(pslr) = ambiguous_pslr(&refusal) else {
        panic!(
            "{label}: expected AmbiguousPeak refusal, got {:?}",
            refusal.reasons
        );
    };
    assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr} >= gate");
    pslr
}

fn assert_honest_below_gate(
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
            let pslr = speaker_repeat(&proposal)
                .peak_to_sidelobe_ratio_db
                .expect("accepted PSLR");
            assert!(pslr >= GATE_DB, "{label}: accepted PSLR {pslr} < gate");
            let error = pslr - true_pslr_db;
            assert!(
                error <= max_overstatement_db,
                "{label}: overstatement {error:+.3} dB (reported {pslr:.3}, true {true_pslr_db:.3})"
            );
            Some(error)
        }
        AutoTaResult::Refused(refusal) => {
            assert_safe_refusal(&refusal, label);
            if let Some(pslr) = ambiguous_pslr(&refusal) {
                assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr} >= gate");
            } else {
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
                    pre_gate,
                    "{label}: unexpected refusal {:?}",
                    refusal.reasons
                );
            }
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn smooth_strong_multi(
    len: usize,
    sigma_pulse: f64,
    primary_center: f64,
    hidden_offset: f64,
    hidden_amp: f64,
    far_center: f64,
    far_amp: f64,
    noise: Option<(u64, f64)>,
    reference_noise: Option<(u64, f64)>,
) -> AutoTaInput {
    let reference_center = len as f64 / 2.0;
    let mut reference = gaussian_pulse(len, reference_center, sigma_pulse, 1.0);
    if let Some((seed, sigma)) = reference_noise {
        reference = add_noise(&reference, &noise_gaussian(len, seed, sigma));
    }
    let mut speaker = gaussian_pulse(len, primary_center, sigma_pulse, 1.0);
    if hidden_amp != 0.0 {
        for (slot, value) in
            gaussian_pulse(len, primary_center + hidden_offset, sigma_pulse, hidden_amp)
                .iter()
                .enumerate()
        {
            speaker[slot] += value;
        }
    }
    if far_amp != 0.0 {
        for (slot, value) in gaussian_pulse(len, far_center, sigma_pulse, far_amp)
            .iter()
            .enumerate()
        {
            speaker[slot] += value;
        }
    }
    if let Some((seed, sigma)) = noise {
        speaker = add_noise(&speaker, &noise_gaussian(len, seed, sigma));
    }
    impulse_input(reference, speaker)
}

fn delta_strong_multi(
    len: usize,
    primary: f64,
    hidden_offset: f64,
    hidden_amp: f64,
    far: f64,
    far_amp: f64,
    noise: Option<(u64, f64)>,
) -> AutoTaInput {
    let reference = delta(len, len / 2, 1.0);
    let mut speaker = vec![0.0_f64; len];
    for (index, slot) in speaker.iter_mut().enumerate() {
        let n = index as f64;
        *slot = sinc(n - primary)
            + hidden_amp * sinc(n - (primary + hidden_offset))
            + far_amp * sinc(n - far);
    }
    if let Some((seed, sigma)) = noise {
        speaker = add_noise(&speaker, &noise_gaussian(len, seed, sigma));
    }
    impulse_input(reference, speaker)
}

fn delta_pair_input(
    len: usize,
    primary: f64,
    secondary: f64,
    secondary_amp: f64,
    noise: Option<(u64, f64)>,
) -> AutoTaInput {
    let reference = delta(len, len / 2, 1.0);
    let mut speaker = vec![0.0_f64; len];
    for (index, slot) in speaker.iter_mut().enumerate() {
        let n = index as f64;
        *slot = sinc(n - primary) + secondary_amp * sinc(n - secondary);
    }
    if let Some((seed, sigma)) = noise {
        speaker = add_noise(&speaker, &noise_gaussian(len, seed, sigma));
    }
    impulse_input(reference, speaker)
}

fn smooth_pair_input(
    len: usize,
    primary: f64,
    secondary: f64,
    secondary_amp: f64,
    sigma_pulse: f64,
    noise: Option<(u64, f64)>,
    reference_noise: Option<(u64, f64)>,
) -> AutoTaInput {
    let reference_center = if len == 256 { 150.0 } else { len as f64 / 2.0 };
    let mut reference = gaussian_pulse(len, reference_center, sigma_pulse, 1.0);
    if let Some((seed, sigma)) = reference_noise {
        reference = add_noise(&reference, &noise_gaussian(len, seed, sigma));
    }
    let mut speaker = gaussian_pulse(len, primary, sigma_pulse, 1.0);
    for (slot, value) in gaussian_pulse(len, secondary, sigma_pulse, secondary_amp)
        .iter()
        .enumerate()
    {
        speaker[slot] += value;
    }
    if let Some((seed, sigma)) = noise {
        speaker = add_noise(&speaker, &noise_gaussian(len, seed, sigma));
    }
    impulse_input(reference, speaker)
}

fn measurement_hidden(
    len: usize,
    primary_delay: f64,
    hidden_offset: f64,
    hidden_amp: f64,
    speaker_noise: Option<(u64, f64, bool)>,
    reference_noise: Option<(u64, f64)>,
) -> AutoTaInput {
    let block = chirp_shifted(len, 500.0, 16_000.0, 0.8, 0.0);
    let mut reference = chirp_shifted(len, 500.0, 16_000.0, 0.8, 10.0);
    if let Some((seed, sigma)) = reference_noise {
        reference = add_noise(&reference, &noise_gaussian(len, seed, sigma));
    }
    let primary = chirp_shifted(len, 500.0, 16_000.0, 0.8, primary_delay);
    let hidden = chirp_shifted(len, 500.0, 16_000.0, 0.8, primary_delay - hidden_offset);
    let mut speaker: Vec<f64> = primary
        .iter()
        .zip(&hidden)
        .map(|(p, h)| p + hidden_amp * h)
        .collect();
    if let Some((seed, sigma, uniform)) = speaker_noise {
        let noise = if uniform {
            noise_uniform(len, seed, sigma)
        } else {
            noise_gaussian(len, seed, sigma)
        };
        speaker = add_noise(&speaker, &noise);
    }
    measurement_input(block, reference, speaker)
}

#[test]
fn r9_r1_strong_multi_never_disables_hidden_bound() {
    // Exact R1a smooth repros: far tap lag -35 (center 185) plus absorbed
    // near-collinear hidden arrival at sep 0.35.
    let exact_smooth: Vec<(&str, AutoTaInput)> = vec![
        (
            "R1a smooth A=.51 far=.2 seed2",
            smooth_strong_multi(
                300,
                0.8,
                145.0,
                -0.35,
                0.51,
                185.0,
                0.2,
                Some((2, 0.006)),
                None,
            ),
        ),
        (
            "R1a smooth A=.6 far=.2 seed3",
            smooth_strong_multi(
                300,
                0.8,
                145.0,
                -0.35,
                0.6,
                185.0,
                0.2,
                Some((3, 0.006)),
                None,
            ),
        ),
        (
            "R1a smooth A=.51 far=.3 seed2",
            smooth_strong_multi(
                300,
                0.8,
                145.0,
                -0.35,
                0.51,
                185.0,
                0.3,
                Some((2, 0.006)),
                None,
            ),
        ),
    ];
    for (label, input) in &exact_smooth {
        let _ = assert_refused_ambiguous(input, label);
    }
    // Controls: hidden-only refuses; far-only accepts conservatively (or may
    // conservatively refuse under noise; if accepted the PSLR must not
    // overstate the true ratio).
    let hidden_only = smooth_strong_multi(
        300,
        0.8,
        145.0,
        -0.35,
        0.51,
        185.0,
        0.0,
        Some((2, 0.006)),
        None,
    );
    let _ = assert_refused_ambiguous(&hidden_only, "R1a smooth hidden-only control");
    let far_only = smooth_strong_multi(
        300,
        0.8,
        145.0,
        0.0,
        0.0,
        185.0,
        0.2,
        Some((2, 0.006)),
        None,
    );
    let _ = assert_honest_below_gate(
        estimate_auto_time_alignment(&far_only),
        -20.0 * 0.2_f64.log10(),
        0.2,
        "R1a smooth far-only control",
    );

    // Exact R1b delta repros: far tap lag -40 (center 190) plus absorbed
    // near-collinear hidden arrival at sep 0.35.
    let exact_delta: Vec<(&str, AutoTaInput)> = vec![
        (
            "R1b delta A=.51 far=.2 seed4",
            delta_strong_multi(300, 145.0, -0.35, 0.51, 190.0, 0.2, Some((4, 0.012))),
        ),
        (
            "R1b delta A=.6 far=.2 seed4",
            delta_strong_multi(300, 145.0, -0.35, 0.6, 190.0, 0.2, Some((4, 0.012))),
        ),
        (
            "R1b delta A=.51 far=.3 seed4",
            delta_strong_multi(300, 145.0, -0.35, 0.51, 190.0, 0.3, Some((4, 0.012))),
        ),
    ];
    for (label, input) in &exact_delta {
        let _ = assert_refused_ambiguous(input, label);
    }
    let delta_hidden_only =
        delta_strong_multi(300, 145.0, -0.35, 0.51, 190.0, 0.0, Some((4, 0.012)));
    let _ = assert_refused_ambiguous(&delta_hidden_only, "R1b delta hidden-only control");
    let delta_far_only = delta_strong_multi(300, 145.0, 0.0, 0.0, 190.0, 0.2, Some((4, 0.012)));
    let _ = assert_honest_below_gate(
        estimate_auto_time_alignment(&delta_far_only),
        -20.0 * 0.2_f64.log10(),
        0.2,
        "R1b delta far-only control",
    );

    // Stratified strong-far + hidden sweep: above-gate hidden arrivals never
    // produce a conclusive proposal; below-gate ones stay honest or refuse.
    let mut above_cases = 0usize;
    let mut below_accepted = 0usize;
    for &len in &[64usize, 128, 300] {
        for &(kind, primary, far, far_amp) in &[
            (
                "smooth",
                len as f64 / 2.0 - 5.0,
                len as f64 / 2.0 + 30.0,
                0.2_f64,
            ),
            (
                "delta",
                len as f64 / 2.0 - 5.0,
                len as f64 / 2.0 + 30.0,
                0.2_f64,
            ),
            (
                "smooth",
                len as f64 / 2.0 - 5.0,
                len as f64 / 2.0 + 35.0,
                0.3_f64,
            ),
        ] {
            for &hidden_amp in &[0.3_f64, 0.4, 0.51, 0.6] {
                let input = if kind == "smooth" {
                    smooth_strong_multi(
                        len,
                        0.8,
                        primary,
                        -0.35,
                        hidden_amp,
                        far,
                        far_amp,
                        Some((2 + (len as u64 % 3), 0.006)),
                        None,
                    )
                } else {
                    delta_strong_multi(
                        len,
                        primary,
                        -0.35,
                        hidden_amp,
                        far,
                        far_amp,
                        Some((4, 0.012)),
                    )
                };
                let label = format!("R1 sweep {kind} len={len} A={hidden_amp} far={far_amp}");
                let true_pslr = -20.0 * hidden_amp.log10();
                if hidden_amp > 0.5012 {
                    above_cases += 1;
                    let _ = assert_refused_no_conclusive(&input, &label);
                } else if assert_honest_below_gate(
                    estimate_auto_time_alignment(&input),
                    true_pslr,
                    0.2,
                    &label,
                )
                .is_some()
                {
                    below_accepted += 1;
                }
            }
        }
    }
    assert!(above_cases >= 12, "R1 above sweep accounting {above_cases}");
    println!("R9 R1 sweep: above_cases={above_cases} below_accepted={below_accepted}");
}

#[test]
fn r9_r2_measurement_uses_floorless_absorbed_hidden_bound() {
    // Exact R2 reproduction: len128 chirp, sep .35, A .51, Gaussian .01.
    for seed in 1..=5u64 {
        let input = measurement_hidden(128, 5.0, 0.35, 0.51, Some((seed, 0.01, false)), None);
        let _ = assert_refused_ambiguous(&input, &format!("R2 exact seed={seed}"));
    }
    // Noise amplitude sweep.
    for &(sigma, uniform) in &[
        (0.005_f64, false),
        (0.02, false),
        (0.03, false),
        (0.01, true),
        (0.02, true),
    ] {
        let input = measurement_hidden(128, 5.0, 0.35, 0.51, Some((1, sigma, uniform)), None);
        let _ = assert_refused_ambiguous(&input, &format!("R2 sigma={sigma} uniform={uniform}"));
    }
    // Both-channel noise: speaker seed 1 / reference seed 51, sigma .01.
    for seed in 1..=3u64 {
        let input = measurement_hidden(
            128,
            5.0,
            0.35,
            0.51,
            Some((seed, 0.01, false)),
            Some((51, 0.01)),
        );
        let true_pslr = -20.0 * 0.51_f64.log10();
        let _ = assert_honest_below_gate(
            estimate_auto_time_alignment(&input),
            true_pslr,
            0.2,
            &format!("R2 both-channel seed={seed}"),
        );
    }
    // Below-gate A=.48 exact seeds: accepted PSLR must never overstate.
    for seed in 1..=3u64 {
        let input = measurement_hidden(128, 5.0, 0.35, 0.48, Some((seed, 0.01, false)), None);
        let true_pslr = -20.0 * 0.48_f64.log10();
        let _ = assert_honest_below_gate(
            estimate_auto_time_alignment(&input),
            true_pslr,
            0.2,
            &format!("R2 A=.48 seed={seed}"),
        );
    }

    // Stratified measurement matrix: lengths 128/256, amplitudes .3-.6,
    // separations .25-.40, clean/noisy/speaker/reference/both-channel.
    let mut above_cases = 0usize;
    let mut above_accepted = 0usize;
    let mut below_cases = 0usize;
    let mut below_accepted = 0usize;
    for &len in &[128usize, 256] {
        for &amp in &[0.3_f64, 0.4, 0.48, 0.51, 0.6] {
            for &sep in &[0.25_f64, 0.30, 0.35, 0.40] {
                let true_pslr = -20.0 * amp.log10();
                let above = amp > 0.5012;
                let profiles: Vec<(&str, AutoTaInput)> = vec![
                    ("clean", measurement_hidden(len, 5.0, sep, amp, None, None)),
                    (
                        "spk_g.01_s1",
                        measurement_hidden(len, 5.0, sep, amp, Some((1, 0.01, false)), None),
                    ),
                    (
                        "spk_g.02_s2",
                        measurement_hidden(len, 5.0, sep, amp, Some((2, 0.02, false)), None),
                    ),
                    (
                        "spk_u.01_s1",
                        measurement_hidden(len, 5.0, sep, amp, Some((1, 0.01, true)), None),
                    ),
                    (
                        "both_g.01_s1",
                        measurement_hidden(
                            len,
                            5.0,
                            sep,
                            amp,
                            Some((1, 0.01, false)),
                            Some((51, 0.01)),
                        ),
                    ),
                ];
                for (profile, input) in profiles {
                    let label = format!("R2 matrix len={len} A={amp} sep={sep} profile={profile}");
                    if above {
                        above_cases += 1;
                        match estimate_auto_time_alignment(&input) {
                            AutoTaResult::Proposal(proposal) => {
                                let repeat = speaker_repeat(&proposal);
                                let conclusive = proposal
                                    .channel(SPK)
                                    .expect("SPK")
                                    .ambiguity_diagnostics
                                    .as_ref()
                                    .is_some_and(|d| d.conclusive);
                                if conclusive {
                                    above_accepted += 1;
                                    println!(
                                        "R9 unexpected R2 accept: {label} lag={} pslr={:?}",
                                        repeat.lag_samples, repeat.peak_to_sidelobe_ratio_db
                                    );
                                }
                            }
                            AutoTaResult::Refused(refusal) => {
                                // Refusals must stay truthful.
                                assert_safe_refusal(&refusal, &label);
                                if let Some(pslr) = ambiguous_pslr(&refusal) {
                                    assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr}");
                                }
                            }
                        }
                    } else {
                        below_cases += 1;
                        if assert_honest_below_gate(
                            estimate_auto_time_alignment(&input),
                            true_pslr,
                            0.2,
                            &label,
                        )
                        .is_some()
                        {
                            below_accepted += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(above_cases >= 80, "R2 above cases {above_cases}");
    assert_eq!(above_accepted, 0, "R2 conclusive above-gate accepts");
    assert!(below_cases >= 80, "R2 below cases {below_cases}");
    println!(
        "R9 R2 matrix: above_cases={above_cases} above_accepted={above_accepted} below_cases={below_cases} below_accepted={below_accepted}"
    );

    // Clean controls remain non-vacuous and honest.
    let clean_single = measurement_input(
        chirp_shifted(128, 500.0, 16_000.0, 0.8, 0.0),
        chirp_shifted(128, 500.0, 16_000.0, 0.8, 10.0),
        chirp_shifted(128, 500.0, 16_000.0, 0.8, 5.0),
    );
    let proposal = match estimate_auto_time_alignment(&clean_single) {
        AutoTaResult::Proposal(proposal) => proposal,
        AutoTaResult::Refused(refusal) => panic!("clean measurement refused: {refusal}"),
    };
    let repeat = speaker_repeat(&proposal);
    assert!((repeat.lag_samples - 5.0).abs() <= 0.1);
    assert!(
        repeat
            .peak_to_sidelobe_ratio_db
            .is_none_or(|pslr| pslr >= GATE_DB)
    );
    let clean_below = measurement_input(
        chirp_shifted(128, 500.0, 16_000.0, 0.8, 0.0),
        chirp_shifted(128, 500.0, 16_000.0, 0.8, 10.0),
        {
            let p = chirp_shifted(128, 500.0, 16_000.0, 0.8, 5.0);
            let s = chirp_shifted(128, 500.0, 16_000.0, 0.8, 4.0);
            p.iter()
                .zip(&s)
                .map(|(a, b)| a + 0.4 * b)
                .collect::<Vec<_>>()
        },
    );
    let below_pslr = match estimate_auto_time_alignment(&clean_below) {
        AutoTaResult::Proposal(prop) => speaker_repeat(&prop)
            .peak_to_sidelobe_ratio_db
            .expect("clean below PSLR"),
        AutoTaResult::Refused(refusal) => panic!("clean measurement below-gate refused: {refusal}"),
    };
    assert!(
        (below_pslr - (-20.0 * 0.4_f64.log10())).abs() <= 0.5,
        "clean measurement below PSLR {below_pslr}"
    );
    // Clean near-collinear sep .35 still refuses honestly.
    let _ = assert_refused_ambiguous(
        &measurement_hidden(128, 5.0, 0.35, 0.51, None, None),
        "R2 clean sep=.35 control",
    );
}

#[test]
fn r9_r3_low_noise_wide_pulse_and_subfloor_absorbed_refuse() {
    // Exact R3 wide-pulse smooth repros (sigma pulse 1.5, sep .35, noise
    // sigma .001).
    let wide_exact: Vec<(&str, f64, f64, f64, f64, u64, f64)> = vec![
        ("len64 A=.6 seed20", 64.0, 27.0, 0.35, 0.6, 20, 0.001),
        ("len128 A=.6 seed2", 128.0, 59.0, 0.35, 0.6, 2, 0.001),
        ("len300 A=.48 seed38", 300.0, 145.0, 0.35, 0.48, 38, 0.001),
        ("len300 A=.51 seed12", 300.0, 145.0, 0.35, 0.51, 12, 0.001),
    ];
    for (label, len_f, primary, sep, amp, seed, sigma) in wide_exact {
        let len = len_f as usize;
        let input = smooth_pair_input(
            len,
            primary,
            primary + sep,
            amp,
            1.5,
            Some((seed, sigma)),
            None,
        );
        let true_pslr = -20.0 * amp.log10();
        if amp > 0.5012 {
            let _ = assert_refused_no_conclusive(&input, &format!("R3 wide {label}"));
        } else {
            let _ = assert_honest_below_gate(
                estimate_auto_time_alignment(&input),
                true_pslr,
                0.2,
                &format!("R3 wide {label}"),
            );
        }
    }
    // Wide-pulse seed sweeps (above-gate and below-gate).
    let mut above_cases = 0usize;
    let mut below_accepted = 0usize;
    for &(len, primary) in &[(64usize, 27.0), (128, 59.0), (300, 145.0)] {
        for &amp in &[0.48_f64, 0.51, 0.6] {
            let true_pslr = -20.0 * amp.log10();
            for seed in 1..=10u64 {
                let input = smooth_pair_input(
                    len,
                    primary,
                    primary + 0.35,
                    amp,
                    1.5,
                    Some((seed, 0.001)),
                    None,
                );
                let label = format!("R3 wide sweep len={len} A={amp} seed={seed}");
                if amp > 0.5012 {
                    above_cases += 1;
                    let _ = assert_refused_no_conclusive(&input, &label);
                } else if assert_honest_below_gate(
                    estimate_auto_time_alignment(&input),
                    true_pslr,
                    0.2,
                    &label,
                )
                .is_some()
                {
                    below_accepted += 1;
                }
            }
        }
    }
    assert!(above_cases >= 60, "R3 wide above cases {above_cases}");
    println!("R9 R3 wide sweep: above={above_cases} below_accepted={below_accepted}");

    // Canonical pulse sigma .8 edge case: edge primary at 2, hidden at 1.65.
    let edge = smooth_pair_input(300, 2.0, 1.65, 0.51, 0.8, Some((2, 0.003)), None);
    let _ = assert_refused_ambiguous(&edge, "R3 canonical edge seed2");

    // Delta sub-0.35 absorbed offsets (below old fixed 0.22 floor).
    for &(sep, amp, sign) in &[
        (0.22_f64, 0.51_f64, 1.0_f64),
        (0.22, 0.6, 1.0),
        (0.25, 0.51, -1.0),
        (0.25, 0.6, -1.0),
        (0.30, 0.51, 1.0),
        (0.30, 0.6, 1.0),
        (0.35, 0.51, 1.0),
        (0.35, 0.6, 1.0),
    ] {
        for &seed in &[1u64, 2, 3] {
            let input = delta_pair_input(64, 27.0, 27.0 + sign * sep, amp, Some((seed, 0.006)));
            let _ = assert_refused_ambiguous(
                &input,
                &format!("R3 delta sep={sep} A={amp} sign={sign} seed={seed}"),
            );
        }
    }

    // Clean delta merged-class control (.01 sep) remains accepted
    // (documented model-relative Low), and clean separations .35 refuse.
    let clean_merged = delta_pair_input(64, 27.0, 27.01, 0.51, None);
    let proposal = match estimate_auto_time_alignment(&clean_merged) {
        AutoTaResult::Proposal(proposal) => proposal,
        AutoTaResult::Refused(refusal) => panic!("clean merged delta refused: {refusal}"),
    };
    let merged_pslr = speaker_repeat(&proposal)
        .peak_to_sidelobe_ratio_db
        .expect("clean merged PSLR");
    assert!(
        merged_pslr > GATE_DB + 30.0,
        "clean merged delta PSLR {merged_pslr}"
    );
    let _ = assert_refused_ambiguous(
        &delta_pair_input(64, 27.0, 27.35, 0.51, None),
        "clean delta sep=.35 control",
    );
}

#[test]
fn r9_randomized_sweeps_above_gate_refuse_and_accepted_ratios_are_honest() {
    // Stratified sweep across pulse widths .8/1.5/2.0, offsets .15-.6,
    // smooth and delta references, lengths, edges, rates, and noise profiles
    // (including reference noise and low noise).
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let lengths = [64usize, 128, 256, 300];
    let rates = [44_100.0_f64, 48_000.0, 96_000.0];
    let mut above_cases = 0usize;
    let mut below_cases = 0usize;
    let mut below_accepted = 0usize;
    let mut max_error = f64::NEG_INFINITY;
    for case in 0..120usize {
        let len = lengths[(next_lcg(&mut state) % lengths.len() as u64) as usize];
        let rate = rates[(next_lcg(&mut state) % rates.len() as u64) as usize];
        let smooth = next_lcg(&mut state) % 2 == 0;
        let offset =
            [0.15_f64, 0.22, 0.25, 0.35, 0.4, 0.5, 0.6][(next_lcg(&mut state) % 7) as usize];
        let edge = next_lcg(&mut state) % 5 == 0;
        let primary = if edge {
            if next_lcg(&mut state) % 2 == 0 {
                2.0
            } else {
                len as f64 - 3.0
            }
        } else {
            len as f64 / 2.0 - 5.0
        };
        let sign = if next_lcg(&mut state) % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        let amp = [0.16_f64, 0.3, 0.4, 0.51, 0.6][(next_lcg(&mut state) % 5) as usize];
        let true_pslr = -20.0 * amp.log10();
        let above = amp > 0.5012;
        let sigma = [0.001_f64, 0.003, 0.006][(next_lcg(&mut state) % 3) as usize];
        let noise_seed = 1 + (next_lcg(&mut state) % 10_000);
        let ref_noise = next_lcg(&mut state) % 4 == 0;
        let pulse_sigma = if smooth {
            [0.8_f64, 1.5, 2.0][(next_lcg(&mut state) % 3) as usize]
        } else {
            0.0
        };
        let secondary = primary + sign * offset;
        let mut input = if smooth {
            smooth_pair_input(
                len,
                primary,
                secondary,
                amp,
                pulse_sigma,
                if ref_noise {
                    None
                } else {
                    Some((noise_seed, sigma))
                },
                if ref_noise {
                    Some((noise_seed + 31, sigma))
                } else {
                    None
                },
            )
        } else {
            let mut inp = delta_pair_input(len, primary, secondary, amp, Some((noise_seed, sigma)));
            if ref_noise {
                let ref_signal = add_noise(
                    &delta(len, len / 2, 1.0),
                    &noise_gaussian(len, noise_seed + 31, sigma),
                );
                inp.channels[0].repeats[0].signal = AcousticSignal::ImpulseResponse(ref_signal);
            }
            inp
        };
        input.sample_rate_hz = rate;
        for channel in &mut input.channels {
            for repeat in &mut channel.repeats {
                repeat.sample_rate_hz = rate;
            }
        }
        let label = format!(
            "R9 sweep case={case} smooth={smooth} ps={pulse_sigma} len={len} rate={rate} off={offset} amp={amp} edge={edge} sigma={sigma} refnoise={ref_noise}"
        );
        if above {
            above_cases += 1;
            let _ = assert_refused_no_conclusive(&input, &label);
        } else {
            below_cases += 1;
            if let Some(error) = assert_honest_below_gate(
                estimate_auto_time_alignment(&input),
                true_pslr,
                0.2,
                &label,
            ) {
                below_accepted += 1;
                if error > max_error {
                    max_error = error;
                }
                assert!(error <= 0.2, "{label}: overstatement {error}");
            }
        }
    }
    assert!(above_cases >= 50, "R9 sweep above cases {above_cases}");
    assert!(below_cases >= 50, "R9 sweep below cases {below_cases}");
    println!(
        "R9 sweep: above={above_cases} below={below_cases} below_accepted={below_accepted} max_error={max_error:+.3}"
    );

    // Low-noise (1e-4) below-gate far multi-tap controls: under the always-on
    // low-floor absorbed hidden bound these conservatively refuse
    // AmbiguousPeak (accepted noisy behavior is no longer required to be
    // non-vacuous here; clean noiseless far/single controls remain asserted
    // accepted elsewhere). Any accepted control must still be honest, and any
    // refusal must be a safe below-gate AmbiguousPeak.
    let mut low_accepted = 0usize;
    let mut low_cases = 0usize;
    for &(len, smooth, pulse_sigma) in &[
        (300usize, false, 0.0_f64),
        (256, true, 0.8),
        (300, true, 1.5),
    ] {
        let primary = 145.0;
        let input = if smooth {
            smooth_pair_input(
                len,
                primary,
                primary - 40.0,
                0.4,
                pulse_sigma,
                Some((7, 0.0001)),
                None,
            )
        } else {
            let reference = delta(len, len / 2, 1.0);
            let mut speaker = delta(len, len / 2 - 5, 1.0);
            speaker[len / 2 - 5 - 40] = 0.4;
            let speaker = add_noise(&speaker, &noise_gaussian(len, 7, 0.0001));
            impulse_input(reference, speaker)
        };
        let true_pslr = -20.0 * 0.4_f64.log10();
        let label = format!("R9 low-noise control len={len} smooth={smooth} ps={pulse_sigma}");
        low_cases += 1;
        match estimate_auto_time_alignment(&input) {
            AutoTaResult::Proposal(_) => {
                assert!(
                    assert_honest_below_gate(
                        estimate_auto_time_alignment(&input),
                        true_pslr,
                        0.2,
                        &label,
                    )
                    .is_some(),
                    "{label}: accepted control accounting"
                );
                low_accepted += 1;
            }
            AutoTaResult::Refused(refusal) => {
                assert_safe_refusal(&refusal, &label);
                let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                    panic!("{label}: expected AmbiguousPeak: {:?}", refusal.reasons)
                });
                assert!(pslr.is_finite(), "{label}: non-finite refusal PSLR");
                assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr} above gate");
            }
        }
    }
    println!(
        "R9 low-noise accepted controls: {low_accepted}/{low_cases} (conservative refusals allowed)"
    );
    assert_eq!(low_cases, 3, "r9 low-noise control accounting");
}

#[test]
fn r9_low_noise_near_collinear_sweeps_are_honest_or_refuse() {
    // Low-noise (1e-4 / 3e-4) near-collinear/absorbed sweep covering pulse
    // widths .8/1.5/2.0, offsets .15-.6, edges, and reference noise. Any
    // accepted proposal must keep accepted-PSLR overstatement <= +0.2 dB.
    let mut state = 0xD1B5_4A32_D192_ED03_u64;
    let lengths = [128usize, 300];
    let mut above_cases = 0usize;
    let mut below_cases = 0usize;
    let mut below_accepted = 0usize;
    let mut max_error = f64::NEG_INFINITY;
    for case in 0..36usize {
        let len = lengths[case % lengths.len()];
        let smooth = next_lcg(&mut state) % 2 == 0;
        let offset = [0.15_f64, 0.22, 0.25, 0.35, 0.5, 0.6][case % 6];
        let amp = [0.16_f64, 0.3, 0.4, 0.51, 0.6][(next_lcg(&mut state) % 5) as usize];
        let true_pslr = -20.0 * amp.log10();
        let above = amp > 0.5012;
        let sigma = if case % 2 == 0 { 1.0e-4 } else { 3.0e-4 };
        let seed = 1 + (next_lcg(&mut state) % 10_000);
        let edge = case % 7 == 0;
        let primary = if edge {
            if case % 2 == 0 { 2.0 } else { len as f64 - 3.0 }
        } else {
            len as f64 / 2.0 - 5.0
        };
        let pulse_sigma = if smooth {
            [0.8_f64, 1.5, 2.0][(next_lcg(&mut state) % 3) as usize]
        } else {
            0.0
        };
        let ref_noise = case % 5 == 0;
        let secondary = primary + offset;
        let mut input = if smooth {
            smooth_pair_input(
                len,
                primary,
                secondary,
                amp,
                pulse_sigma,
                if ref_noise { None } else { Some((seed, sigma)) },
                if ref_noise {
                    Some((seed + 17, sigma))
                } else {
                    None
                },
            )
        } else {
            let mut inp = delta_pair_input(len, primary, secondary, amp, Some((seed, sigma)));
            if ref_noise {
                let ref_signal = add_noise(
                    &delta(len, len / 2, 1.0),
                    &noise_gaussian(len, seed + 17, sigma),
                );
                inp.channels[0].repeats[0].signal = AcousticSignal::ImpulseResponse(ref_signal);
            }
            inp
        };
        let _ = &mut input;
        let label = format!(
            "R9 low-noise near case={case} smooth={smooth} ps={pulse_sigma} len={len} off={offset} amp={amp} sigma={sigma} edge={edge} refnoise={ref_noise}"
        );
        if above {
            above_cases += 1;
            let _ = assert_refused_no_conclusive(&input, &label);
        } else {
            below_cases += 1;
            if let Some(error) = assert_honest_below_gate(
                estimate_auto_time_alignment(&input),
                true_pslr,
                0.2,
                &label,
            ) {
                below_accepted += 1;
                if error > max_error {
                    max_error = error;
                }
            }
        }
    }
    assert!(above_cases >= 10, "low-noise above cases {above_cases}");
    assert!(below_cases >= 10, "low-noise below cases {below_cases}");
    println!(
        "R9 low-noise near sweep: above={above_cases} below={below_cases} below_accepted={below_accepted} max_error={max_error:+.3}"
    );
}
