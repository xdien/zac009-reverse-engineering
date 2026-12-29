#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::if_same_then_else,
    clippy::match_same_arms,
    clippy::unnecessary_cast,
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
    AcousticValidationFlags, AutoTaConfig, AutoTaInput, AutoTaProposal, AutoTaRefusal,
    AutoTaRefusalReason, AutoTaResult, estimate_auto_time_alignment,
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

fn assert_no_conclusive_above_gate(input: &AutoTaInput, label: &str) {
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
        }
    }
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
            let Some(pslr) = ambiguous_pslr(&refusal) else {
                panic!(
                    "{label}: expected AmbiguousPeak refusal, got {:?}",
                    refusal.reasons
                );
            };
            assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr} >= gate");
            None
        }
    }
}

fn smooth_pair(
    len: usize,
    primary_center: f64,
    secondary_center: f64,
    secondary_amp: f64,
    speaker_noise: Option<(u64, f64)>,
    reference_noise: Option<(u64, f64)>,
) -> AutoTaInput {
    let reference_center = if len == 256 { 150.0 } else { len as f64 / 2.0 };
    let mut reference = gaussian_pulse(len, reference_center, 0.8, 1.0);
    if let Some((seed, sigma)) = reference_noise {
        reference = add_noise(&reference, &noise_gaussian(len, seed, sigma));
    }
    let mut speaker = gaussian_pulse(len, primary_center, 0.8, 1.0);
    let secondary = gaussian_pulse(len, secondary_center, 0.8, secondary_amp);
    for (slot, value) in speaker.iter_mut().zip(&secondary) {
        *slot += value;
    }
    if let Some((seed, sigma)) = speaker_noise {
        speaker = add_noise(&speaker, &noise_gaussian(len, seed, sigma));
    }
    impulse_input(reference, speaker)
}

fn delta_pair(
    len: usize,
    primary_center: f64,
    secondary_center: f64,
    secondary_amp: f64,
    noise: Option<(u64, f64)>,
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
    if let Some((seed, sigma)) = noise {
        speaker = add_noise(&speaker, &noise_gaussian(len, seed, sigma));
    }
    impulse_input(reference, speaker)
}

#[test]
fn r8_r1_delta_noisy_absorbed_hidden_arrivals_refuse() {
    // Exact r8 R1a repros (true above-gate ratio 0.51 = 5.8486 dB).
    let exact: Vec<(&str, AutoTaInput)> = vec![
        (
            "R1a len300 sigma=.012 seed4",
            delta_pair(300, 145.0, 144.65, 0.51, Some((4, 0.012))),
        ),
        (
            "R1a len300 sigma=.02 seed4",
            delta_pair(300, 145.0, 144.65, 0.51, Some((4, 0.02))),
        ),
        (
            "R1a len300 amp=.6 sigma=.012 seed4",
            delta_pair(300, 145.0, 144.65, 0.6, Some((4, 0.012))),
        ),
        (
            "R1a edge p=0 sep=.35 amp=.51 sigma=.012 seed4",
            delta_pair(300, 0.0, 0.35, 0.51, Some((4, 0.012))),
        ),
        (
            "R1a len64 p=0 sep=.36 amp=.6 sigma=.006 seed9001",
            delta_pair(64, 0.0, 0.36, 0.6, Some((9001, 0.006))),
        ),
        (
            "R1a len256 p=255 inward sep=.4 amp=.51 sigma=.006 seed1",
            delta_pair(256, 255.0, 254.6, 0.51, Some((1, 0.006))),
        ),
        (
            "R1a len256 p=255 inward sep=.4 amp=.6 sigma=.006 seed5",
            delta_pair(256, 255.0, 254.6, 0.6, Some((5, 0.006))),
        ),
    ];
    for (label, input) in &exact {
        assert_no_conclusive_above_gate(input, label);
    }

    // Stratified delta sweep across lengths, edges/interior, separations,
    // amplitudes, noise levels and seeds (including the observed absorption
    // range around 0.22-0.24 relative to the fitted tap).
    let lengths = [64usize, 256, 300, 512];
    let noises = [
        (4_u64, 0.006_f64),
        (4, 0.012),
        (4, 0.02),
        (9001, 0.006),
        (1, 0.006),
        (5, 0.006),
    ];
    let mut cases = 0usize;
    for (length_index, &len) in lengths.iter().enumerate() {
        let positions = [
            0.0_f64,
            len as f64 - 1.0,
            if len == 300 {
                145.0
            } else {
                len as f64 / 2.0 - 5.0
            },
        ];
        for (position_index, &primary) in positions.iter().enumerate() {
            for (sep_index, &sep) in [0.35_f64, 0.36, 0.4, 0.5].iter().enumerate() {
                for (amp_index, &amp) in [0.51_f64, 0.6].iter().enumerate() {
                    let (seed, sigma) =
                        noises[(length_index + position_index + sep_index + 2 * amp_index)
                            % noises.len()];
                    let sign = if (shape_index(length_index, position_index, sep_index) % 2) == 0 {
                        -1.0
                    } else {
                        1.0
                    };
                    let secondary = primary + sign * sep;
                    if secondary < -1.0 || secondary > len as f64 {
                        continue;
                    }
                    let input = delta_pair(len, primary, secondary, amp, Some((seed, sigma)));
                    assert_no_conclusive_above_gate(
                        &input,
                        &format!(
                            "delta sweep len={len} p={primary} sep={sep} sign={sign} amp={amp} seed={seed} sigma={sigma}"
                        ),
                    );
                    cases += 1;
                }
            }
        }
    }
    assert!(cases >= 96, "delta sweep accounting {cases}");
    println!("R8 R1 delta sweep: cases={cases} conclusive_above_gate=0");
}

fn shape_index(a: usize, b: usize, c: usize) -> usize {
    a.wrapping_mul(7) ^ b.wrapping_mul(3) ^ c.wrapping_mul(5)
}

#[test]
fn r8_r1_smooth_noisy_absorbed_hidden_arrivals_refuse() {
    // Exact r8 R1b repros (true above-gate ratio 0.51 = 5.8486 dB).
    let exact: Vec<(&str, AutoTaInput)> = vec![
        (
            "R1b len300 center145+0.35 sigma=.006 seed2",
            smooth_pair(300, 145.0, 145.35, 0.51, Some((2, 0.006)), None),
        ),
        (
            "R1b len128 center59+0.35 sigma=.006 seed2",
            smooth_pair(128, 59.0, 59.35, 0.51, Some((2, 0.006)), None),
        ),
        (
            "R1b len128 center59+0.35 sigma=.006 seed3",
            smooth_pair(128, 59.0, 59.35, 0.51, Some((3, 0.006)), None),
        ),
        (
            "R1b len128 center59+0.35 sigma=.006 seed5",
            smooth_pair(128, 59.0, 59.35, 0.51, Some((5, 0.006)), None),
        ),
        (
            "R1b len128 center59+0.35 amp=.6 sigma=.006 seed3",
            smooth_pair(128, 59.0, 59.35, 0.6, Some((3, 0.006)), None),
        ),
        (
            "R1b len256 center2+0.35 amp=.51 sigma=.006 seed2",
            smooth_pair(256, 2.0, 2.35, 0.51, Some((2, 0.006)), None),
        ),
        (
            "R1b len256 center2+0.35 amp=.6 sigma=.006 seed2",
            smooth_pair(256, 2.0, 2.35, 0.6, Some((2, 0.006)), None),
        ),
        (
            "R1b len512 center251+0.35 amp=.51 sigma=.006 seed3",
            smooth_pair(512, 251.0, 251.35, 0.51, Some((3, 0.006)), None),
        ),
        (
            "R1b len512 center251+0.35 amp=.501 sigma=.006 seed3",
            smooth_pair(512, 251.0, 251.35, 0.501, Some((3, 0.006)), None),
        ),
        (
            "R1b len128 reference-noise .003 seed11 amp=.51",
            smooth_pair(128, 59.0, 59.35, 0.51, None, Some((11, 0.003))),
        ),
        (
            "R1b len128 reference-noise .003 seed11 amp=.6",
            smooth_pair(128, 59.0, 59.35, 0.6, None, Some((11, 0.003))),
        ),
    ];
    for (label, input) in &exact {
        assert_no_conclusive_above_gate(input, label);
    }

    let lengths = [128usize, 256, 300, 512];
    let noise_profiles = [
        (2_u64, 0.006_f64, false),
        (3, 0.006, false),
        (5, 0.006, false),
        (2, 0.003, false),
        (3, 0.003, false),
        (5, 0.003, false),
        (11, 0.003, true),
    ];
    let mut cases = 0usize;
    for (length_index, &len) in lengths.iter().enumerate() {
        let positions = if len == 128 {
            vec![2.0_f64, 59.0, len as f64 - 2.0]
        } else if len == 256 {
            vec![2.0_f64, 145.0, len as f64 - 2.0]
        } else if len == 300 {
            vec![2.0_f64, 145.0, len as f64 - 2.0]
        } else {
            vec![2.0_f64, 251.0, len as f64 - 2.0]
        };
        for (position_index, &primary) in positions.iter().enumerate() {
            for (sep_index, &sep) in [0.35_f64, 0.5].iter().enumerate() {
                for (sign_index, &sign) in [1.0_f64, -1.0].iter().enumerate() {
                    for (amp_index, &amp) in [0.51_f64, 0.6].iter().enumerate() {
                        let (seed, sigma, reference_noise) = noise_profiles[(length_index * 2
                            + position_index
                            + sep_index * 3
                            + sign_index * 5
                            + amp_index * 2)
                            % noise_profiles.len()];
                        let input = if reference_noise {
                            smooth_pair(
                                len,
                                primary,
                                primary + sign * sep,
                                amp,
                                None,
                                Some((seed, sigma)),
                            )
                        } else {
                            smooth_pair(
                                len,
                                primary,
                                primary + sign * sep,
                                amp,
                                Some((seed, sigma)),
                                None,
                            )
                        };
                        assert_no_conclusive_above_gate(
                            &input,
                            &format!(
                                "smooth sweep len={len} p={primary} sep={sep} sign={sign} amp={amp} seed={seed} sigma={sigma} refnoise={reference_noise}"
                            ),
                        );
                        cases += 1;
                    }
                }
            }
        }
    }
    assert!(cases >= 96, "smooth sweep accounting {cases}");
    println!("R8 R1 smooth sweep: cases={cases} conclusive_above_gate=0");
}

#[test]
fn r8_r2_below_gate_noisy_near_collinear_pslr_is_honest() {
    // Exact r8 R2a delta repros (true PSLR in dB).
    let r2a = [
        (
            "R2a len300 A=.4 sep=.35",
            300usize,
            145.0,
            144.65,
            0.4_f64,
            4_u64,
            0.02_f64,
        ),
        (
            "R2a len300 A=.48 sep=.35",
            300,
            145.0,
            144.65,
            0.48,
            4,
            0.02,
        ),
        ("R2a len300 A=.3 sep=.35", 300, 145.0, 144.65, 0.3, 4, 0.02),
        ("R2a len300 A=.4 sep=.5", 300, 145.0, 144.5, 0.4, 4, 0.02),
        (
            "R2a len128 A=.501 sep=.35",
            128,
            59.0,
            58.65,
            0.501,
            4,
            0.02,
        ),
    ];
    for (label, len, p, sec, amp, seed, sigma) in r2a {
        let input = delta_pair(len, p, sec, amp, Some((seed, sigma)));
        let true_pslr = -20.0 * amp.log10();
        let _ =
            assert_honest_below_gate(estimate_auto_time_alignment(&input), true_pslr, 0.2, label);
    }
    // Exact r8 R2b smooth repros.
    let r2b = [
        (
            "R2b len300 A=.3 sigma=.003 seed5",
            300usize,
            145.0,
            145.35,
            0.3_f64,
            5_u64,
            0.003_f64,
        ),
        (
            "R2b len128 A=.48 sigma=.006 seed3",
            128,
            59.0,
            58.65,
            0.48,
            3,
            0.006,
        ),
        (
            "R2b len512 A=.501 sigma=.006 seed3",
            512,
            251.0,
            250.65,
            0.501,
            3,
            0.006,
        ),
    ];
    for (label, len, p, sec, amp, seed, sigma) in r2b {
        let input = smooth_pair(len, p, sec, amp, Some((seed, sigma)), None);
        let true_pslr = -20.0 * amp.log10();
        let _ =
            assert_honest_below_gate(estimate_auto_time_alignment(&input), true_pslr, 0.2, label);
    }

    // Stratified seed sweeps for noisy near-collinear below-gate arrivals:
    // accepted PSLR must never overstate the true coherent ratio by >0.2 dB.
    let mut accepted = 0usize;
    let mut refused = 0usize;
    let mut overstatements = 0usize;
    let mut max_error = f64::NEG_INFINITY;
    let mut sum_error = 0.0_f64;
    let smooth_lengths = [128usize, 300, 512];
    let delta_lengths = [128usize, 300, 512];
    for (length_index, &len) in smooth_lengths.iter().enumerate() {
        for (case_index, &(amp, sep)) in [
            (0.3_f64, 0.35_f64),
            (0.4, 0.35),
            (0.48, 0.35),
            (0.3, 0.5),
            (0.4, 0.5),
            (0.48, 0.5),
        ]
        .iter()
        .enumerate()
        {
            if (length_index + case_index) % 2 == 1 {
                continue;
            }
            let primary = if len == 300 {
                145.0
            } else if len == 512 {
                251.0
            } else {
                59.0
            };
            let secondary = if (length_index + case_index) % 2 == 0 {
                primary + sep
            } else {
                primary - sep
            };
            let true_pslr = -20.0 * amp.log10();
            for (seed, sigma) in [
                (2_u64, 0.006_f64),
                (3, 0.006),
                (5, 0.006),
                (5, 0.003),
                (3, 0.003),
            ] {
                let input = smooth_pair(len, primary, secondary, amp, Some((seed, sigma)), None);
                let label = format!(
                    "R2 smooth sweep len={len} A={amp} sep={sep} seed={seed} sigma={sigma}"
                );
                if let Some(error) = assert_honest_below_gate(
                    estimate_auto_time_alignment(&input),
                    true_pslr,
                    0.2,
                    &label,
                ) {
                    accepted += 1;
                    sum_error += error;
                    if error > max_error {
                        max_error = error;
                    }
                    if error > 0.2 {
                        overstatements += 1;
                    }
                } else {
                    refused += 1;
                }
            }
        }
    }
    for (length_index, &len) in delta_lengths.iter().enumerate() {
        for (case_index, &(amp, sep)) in [
            (0.3_f64, 0.35_f64),
            (0.4, 0.35),
            (0.48, 0.35),
            (0.3, 0.5),
            (0.4, 0.5),
            (0.48, 0.5),
        ]
        .iter()
        .enumerate()
        {
            if (length_index + case_index) % 2 == 1 {
                continue;
            }
            let primary = if len == 300 {
                145.0
            } else if len == 512 {
                251.0
            } else {
                59.0
            };
            let secondary = if (length_index + case_index) % 2 == 0 {
                primary + sep
            } else {
                primary - sep
            };
            let true_pslr = -20.0 * amp.log10();
            for (seed, sigma) in [(4_u64, 0.02_f64), (4, 0.012), (4, 0.006), (2, 0.006)] {
                let input = delta_pair(len, primary, secondary, amp, Some((seed, sigma)));
                let label =
                    format!("R2 delta sweep len={len} A={amp} sep={sep} seed={seed} sigma={sigma}");
                if let Some(error) = assert_honest_below_gate(
                    estimate_auto_time_alignment(&input),
                    true_pslr,
                    0.2,
                    &label,
                ) {
                    accepted += 1;
                    sum_error += error;
                    if error > max_error {
                        max_error = error;
                    }
                    if error > 0.2 {
                        overstatements += 1;
                    }
                } else {
                    refused += 1;
                }
            }
        }
    }
    assert!(accepted + refused > 0, "R2 sweep accounting");
    assert_eq!(overstatements, 0, "accepted PSLR overstatement count");
    assert!(max_error <= 0.2, "max accepted error {max_error}");
    if accepted > 0 {
        let mean = sum_error / accepted as f64;
        assert!(mean <= 0.2, "mean accepted error {mean}");
        println!(
            "R8 R2 sweep: accepted={accepted} refused={refused} max_error={max_error:+.3} mean_error={mean:+.3}"
        );
    } else {
        println!("R8 R2 sweep: accepted=0 refused={refused}");
    }
}

#[test]
fn r8_absorbed_offset_matrix_and_clean_controls() {
    // Near-collinear absorbed-offset matrix (true separations 0.35-0.5 across
    // lengths, edges, noise and reference noise): above-gate arrivals must
    // not be conclusively proposed.
    let mut cases = 0usize;
    for &len in &[128usize, 256, 300, 512] {
        let positions: &[f64] = match len {
            128 => &[2.0, 59.0],
            256 => &[2.0, 145.0],
            300 => &[2.0, 145.0],
            _ => &[2.0, 251.0],
        };
        for &primary in positions {
            for &sep in &[0.35_f64, 0.4, 0.5] {
                for &amp in &[0.51_f64, 0.6] {
                    for &sign in &[-1.0_f64, 1.0] {
                        let secondary = primary + sign * sep;
                        let smooth = smooth_pair(
                            len,
                            primary,
                            secondary,
                            amp,
                            Some((2 + (cases as u64 % 4), 0.006)),
                            if cases % 5 == 0 {
                                Some((11, 0.003))
                            } else {
                                None
                            },
                        );
                        assert_no_conclusive_above_gate(
                            &smooth,
                            &format!(
                                "absorbed smooth len={len} p={primary} sep={sep} sign={sign} amp={amp}"
                            ),
                        );
                        let delta_input = delta_pair(
                            len,
                            primary,
                            secondary,
                            amp,
                            Some((if cases % 2 == 0 { 4 } else { 1 }, 0.012)),
                        );
                        assert_no_conclusive_above_gate(
                            &delta_input,
                            &format!(
                                "absorbed delta len={len} p={primary} sep={sep} sign={sign} amp={amp}"
                            ),
                        );
                        cases += 1;
                    }
                }
            }
        }
    }
    assert!(cases >= 32, "absorbed matrix accounting {cases}");
    println!("R8 absorbed offset matrix: cases={cases} conclusive_above_gate=0");

    // Clean below-gate multi-tap controls remain accepted with honest PSLR.
    for &len in &[128usize, 256, 300] {
        let primary = if len == 300 {
            145.0
        } else {
            len as f64 / 2.0 - 5.0
        };
        let secondary = primary - 40.0;
        let smooth = smooth_pair(len, primary, secondary, 0.4, None, None);
        let _ = assert_honest_below_gate(
            estimate_auto_time_alignment(&smooth),
            -20.0_f64 * 0.4_f64.log10(),
            0.5,
            &format!("clean smooth multi len={len}"),
        );
        let label = format!("clean smooth multi len={len}");
        match estimate_auto_time_alignment(&smooth) {
            AutoTaResult::Proposal(proposal) => {
                assert!(speaker_repeat(&proposal).second_peak_lag_samples.is_some());
                println!("{label}: accepted");
            }
            AutoTaResult::Refused(refusal) => panic!("{label}: refused {refusal}"),
        }
        let delta_input = impulse_input(delta(len, len / 2, 1.0), {
            let mut speaker = delta(len, len / 2 - 5, 1.0);
            speaker[(len / 2 - 5) as usize - 40] = 0.4;
            speaker
        });
        let label = format!("clean delta multi len={len}");
        match estimate_auto_time_alignment(&delta_input) {
            AutoTaResult::Proposal(proposal) => {
                let pslr = speaker_repeat(&proposal)
                    .peak_to_sidelobe_ratio_db
                    .expect("clean delta PSLR");
                assert!((pslr - 7.9588).abs() <= 0.5, "{label}: PSLR {pslr}");
            }
            AutoTaResult::Refused(refusal) => panic!("{label}: refused {refusal}"),
        }
    }

    // Clean single arrivals remain accepted and honest.
    let clean_smooth = impulse_input(
        gaussian_pulse(256, 150.0, 0.8, 1.0),
        gaussian_pulse(256, 145.0, 0.8, 1.0),
    );
    match estimate_auto_time_alignment(&clean_smooth) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!((repeat.lag_samples - 5.0).abs() <= 0.1);
            assert!(repeat.second_peak_lag_samples.is_none());
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_none_or(|pslr| pslr >= GATE_DB)
            );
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
        AutoTaResult::Refused(refusal) => panic!("clean smooth single refused: {refusal}"),
    }
    let clean_delta = impulse_input(delta(300, 150, 1.0), delta(300, 145, 1.0));
    match estimate_auto_time_alignment(&clean_delta) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!((repeat.lag_samples - 5.0).abs() <= 0.1);
            // Clean noiseless delta singles keep the legacy zero-correlation
            // secondary local-max diagnostic (r4/r5 contract); it is never a
            // fitted second tap and carries zero secondary correlation.
            assert!(repeat.second_peak_correlation_abs <= 1e-12);
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_none_or(|pslr| pslr >= GATE_DB)
            );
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
        AutoTaResult::Refused(refusal) => panic!("clean delta single refused: {refusal}"),
    }
}
