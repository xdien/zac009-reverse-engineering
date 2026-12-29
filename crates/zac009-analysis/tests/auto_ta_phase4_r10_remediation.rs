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
    clippy::too_many_arguments,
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
const CLAMPED_GATE_DB: f64 = GATE_DB - 1.0e-9;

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

/// Assert the case refuses `AmbiguousPeak` with the non-finite residual-ratio
/// clamp just below the 6 dB gate (`5.999999999`).
fn assert_refused_ambiguous_clamped(input: &AutoTaInput, label: &str) -> f64 {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel(SPK).expect("SPK");
            let repeat = speaker_repeat(&proposal);
            let conclusive = row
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
            let Some(pslr) = ambiguous_pslr(&refusal) else {
                panic!(
                    "{label}: expected AmbiguousPeak refusal, got {:?}",
                    refusal.reasons
                );
            };
            assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr} >= gate");
            assert!(
                (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-6,
                "{label}: expected clamped refusal PSLR ~{CLAMPED_GATE_DB}, got {pslr}"
            );
            pslr
        }
    }
}

/// Assert any accepted proposal has a finite PSLR (no noisy `None`), and any
/// above-gate case either refuses `AmbiguousPeak` below gate or never accepts
/// conclusively above the true ratio beyond tolerance.
fn assert_fail_closed_or_honest(
    input: &AutoTaInput,
    true_pslr_db: Option<f64>,
    max_overstatement_db: f64,
    label: &str,
) -> bool {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel(SPK).expect("SPK");
            let repeat = speaker_repeat(&proposal);
            let conclusive = row
                .ambiguity_diagnostics
                .as_ref()
                .is_some_and(|diagnostics| diagnostics.conclusive);
            let pslr = repeat.peak_to_sidelobe_ratio_db.unwrap_or_else(|| {
                panic!(
                    "{label}: accepted proposal has pslr=None (conclusive={conclusive} lag={})",
                    repeat.lag_samples
                )
            });
            assert!(pslr.is_finite(), "{label}: non-finite accepted PSLR {pslr}");
            assert!(pslr >= GATE_DB, "{label}: accepted PSLR {pslr} below gate");
            assert!(
                row.ambiguity_diagnostics
                    .as_ref()
                    .is_some_and(|diagnostics| diagnostics.conclusive),
                "{label}: inconclusive accepted proposal"
            );
            if let Some(true_pslr_db) = true_pslr_db {
                let error = pslr - true_pslr_db;
                assert!(
                    error <= max_overstatement_db,
                    "{label}: accepted PSLR {pslr:.4} overstates true {true_pslr_db:.4} by {error:+.3} dB"
                );
            }
            let _ = conclusive;
            true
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
            false
        }
    }
}

#[derive(Clone)]
struct SmoothCase {
    len: usize,
    pulse_sigma: f64,
    ref_center: f64,
    primary_center: f64,
    secondary: Option<(f64, f64)>,
    far: Option<(f64, f64)>,
    speaker_noise: Option<(u64, f64)>,
    reference_noise: Option<(u64, f64)>,
}

fn smooth_input(case: &SmoothCase) -> AutoTaInput {
    let mut reference = gaussian_pulse(case.len, case.ref_center, case.pulse_sigma, 1.0);
    if let Some((seed, sigma)) = case.reference_noise {
        reference = add_noise(&reference, &noise_gaussian(case.len, seed, sigma));
    }
    let mut speaker = gaussian_pulse(case.len, case.primary_center, case.pulse_sigma, 1.0);
    if let Some((offset, amp)) = case.secondary {
        let secondary = gaussian_pulse(
            case.len,
            case.primary_center + offset,
            case.pulse_sigma,
            amp,
        );
        for (slot, value) in speaker.iter_mut().zip(&secondary) {
            *slot += value;
        }
    }
    if let Some((center, amp)) = case.far {
        let far = gaussian_pulse(case.len, center, case.pulse_sigma, amp);
        for (slot, value) in speaker.iter_mut().zip(&far) {
            *slot += value;
        }
    }
    if let Some((seed, sigma)) = case.speaker_noise {
        speaker = add_noise(&speaker, &noise_gaussian(case.len, seed, sigma));
    }
    impulse_input(reference, speaker)
}

#[test]
fn r10_exact_f1_to_f6_nonfinite_ratio_refuses_clamped() {
    let exact: Vec<(&str, AutoTaInput)> = vec![
        (
            "F1 both noise wide pulse edge len300 sep.35 sigma2",
            smooth_input(&SmoothCase {
                len: 300,
                pulse_sigma: 2.0,
                ref_center: 150.0,
                primary_center: 2.0,
                secondary: Some((0.35, 0.51)),
                far: None,
                speaker_noise: Some((2, 0.001)),
                reference_noise: Some((102, 0.001)),
            }),
        ),
        (
            "summary example len128 p=5 sign=1 sigma2 sep.35 A=.6 ref-noise .003 seed2",
            smooth_input(&SmoothCase {
                len: 128,
                pulse_sigma: 2.0,
                ref_center: 64.0,
                primary_center: 5.0,
                secondary: Some((0.35, 0.6)),
                far: None,
                speaker_noise: None,
                reference_noise: Some((2, 0.003)),
            }),
        ),
        (
            "summary example sigma1.5 len300 p=5 A=.6 sep.5 ref-noise .003 seed2",
            smooth_input(&SmoothCase {
                len: 300,
                pulse_sigma: 1.5,
                ref_center: 150.0,
                primary_center: 5.0,
                secondary: Some((0.5, 0.6)),
                far: None,
                speaker_noise: None,
                reference_noise: Some((2, 0.003)),
            }),
        ),
        (
            "F2 ref-only noise wide pulse edge len300 sep.35 sigma2",
            smooth_input(&SmoothCase {
                len: 300,
                pulse_sigma: 2.0,
                ref_center: 150.0,
                primary_center: 2.0,
                secondary: Some((0.35, 0.51)),
                far: None,
                speaker_noise: None,
                reference_noise: Some((102, 0.001)),
            }),
        ),
        (
            "F3 ref-only noise wide pulse edge len64 sep.5 sigma2",
            smooth_input(&SmoothCase {
                len: 64,
                pulse_sigma: 2.0,
                ref_center: 32.0,
                primary_center: 2.0,
                secondary: Some((0.5, 0.51)),
                far: None,
                speaker_noise: None,
                reference_noise: Some((102, 0.002)),
            }),
        ),
        (
            "F4 strong-far+hidden ref-only noise sigma.8 len512",
            smooth_input(&SmoothCase {
                len: 512,
                pulse_sigma: 0.8,
                ref_center: 256.0,
                primary_center: 2.0,
                secondary: Some((0.35, 0.51)),
                far: Some((32.0, 0.2)),
                speaker_noise: None,
                reference_noise: Some((12, 0.02)),
            }),
        ),
        (
            "F5 sigma1.5 edge both noise .02 len256",
            smooth_input(&SmoothCase {
                len: 256,
                pulse_sigma: 1.5,
                ref_center: 128.0,
                primary_center: 1.0,
                secondary: Some((0.35, 0.51)),
                far: None,
                speaker_noise: Some((7, 0.02)),
                reference_noise: Some((107, 0.02)),
            }),
        ),
        (
            "F6 pure single edge both noise .02 len256",
            smooth_input(&SmoothCase {
                len: 256,
                pulse_sigma: 0.8,
                ref_center: 2.0,
                primary_center: 0.0,
                secondary: None,
                far: None,
                speaker_noise: Some((7, 0.02)),
                reference_noise: Some((107, 0.02)),
            }),
        ),
    ];
    for (label, input) in &exact {
        let pslr = assert_refused_ambiguous_clamped(input, label);
        println!("{label}: refused AmbiguousPeak pslr={pslr:.9}");
    }
}

#[test]
fn r10_wide_pulse_edge_refnoise_and_both_noise_matrix_refuses_clamped() {
    let mut total = 0usize;
    let mut clamped = 0usize;
    for &pulse_sigma in &[0.8_f64, 1.5, 2.0] {
        for &len in &[64usize, 128, 300] {
            for &sep in &[0.22_f64, 0.35, 0.5] {
                for &amp in &[0.51_f64, 0.6] {
                    let true_pslr = -20.0 * amp.log10();
                    for &(profile, spk_noise, ref_noise) in &[
                        ("ref", None, Some((102u64, 0.001_f64))),
                        ("both", Some((2u64, 0.001_f64)), Some((102, 0.001))),
                        ("ref", None, Some((101, 0.003))),
                        ("both", Some((3, 0.003)), Some((103, 0.003))),
                        ("ref", None, Some((104, 0.006))),
                        ("both", Some((4, 0.006)), Some((105, 0.006))),
                    ] {
                        let label = format!(
                            "wide ps={pulse_sigma} len={len} sep={sep} amp={amp} profile={profile}"
                        );
                        let input = smooth_input(&SmoothCase {
                            len,
                            pulse_sigma,
                            ref_center: len as f64 / 2.0,
                            primary_center: 2.0,
                            secondary: Some((sep, amp)),
                            far: None,
                            speaker_noise: spk_noise,
                            reference_noise: ref_noise,
                        });
                        total += 1;
                        match estimate_auto_time_alignment(&input) {
                            AutoTaResult::Proposal(proposal) => {
                                let repeat = speaker_repeat(&proposal);
                                panic!(
                                    "{label}: accepted (true {true_pslr:.3} dB) lag={} pslr={:?}",
                                    repeat.lag_samples, repeat.peak_to_sidelobe_ratio_db
                                );
                            }
                            AutoTaResult::Refused(refusal) => {
                                assert_safe_refusal(&refusal, &label);
                                let Some(pslr) = ambiguous_pslr(&refusal) else {
                                    panic!(
                                        "{label}: expected AmbiguousPeak, got {:?}",
                                        refusal.reasons
                                    );
                                };
                                assert!(pslr < GATE_DB, "{label}: refusal pslr {pslr}");
                                if (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-6 {
                                    clamped += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(total >= 300, "wide matrix cases {total}");
    assert!(
        clamped > 0,
        "expected at least some non-finite-ratio clamped refusals, got {clamped}/{total}"
    );
    println!("R10 wide matrix: total={total} clamped={clamped}");
}

#[test]
fn r10_strong_far_hidden_reference_noise_matrix_refuses() {
    let mut total = 0usize;
    let mut clamped = 0usize;
    for &len in &[64usize, 128, 300, 512] {
        for &pulse_sigma in &[0.8_f64, 1.5, 2.0] {
            for &(far_amp, ref_sigma, ref_seed) in &[
                (0.2_f64, 0.02_f64, 12u64),
                (0.3, 0.02, 13),
                (0.2, 0.01, 14),
                (0.3, 0.01, 15),
            ] {
                for &edge in &[true, false] {
                    let primary_center = if edge { 2.0 } else { len as f64 / 2.0 - 5.0 };
                    let far_center = if edge {
                        32.0_f64.min(len as f64 - 5.0)
                    } else {
                        primary_center + 30.0
                    };
                    for &profile in &["ref", "both"] {
                        let label = format!(
                            "strong-far len={len} ps={pulse_sigma} far={far_amp} edge={edge} profile={profile}"
                        );
                        let input = smooth_input(&SmoothCase {
                            len,
                            pulse_sigma,
                            ref_center: len as f64 / 2.0,
                            primary_center,
                            secondary: Some((0.35, 0.51)),
                            far: Some((far_center, far_amp)),
                            speaker_noise: if profile == "both" {
                                Some((2, 0.006))
                            } else {
                                None
                            },
                            reference_noise: Some((ref_seed, ref_sigma)),
                        });
                        total += 1;
                        match estimate_auto_time_alignment(&input) {
                            AutoTaResult::Proposal(proposal) => {
                                let repeat = speaker_repeat(&proposal);
                                panic!(
                                    "{label}: accepted lag={} pslr={:?}",
                                    repeat.lag_samples, repeat.peak_to_sidelobe_ratio_db
                                );
                            }
                            AutoTaResult::Refused(refusal) => {
                                assert_safe_refusal(&refusal, &label);
                                let Some(pslr) = ambiguous_pslr(&refusal) else {
                                    panic!(
                                        "{label}: expected AmbiguousPeak, got {:?}",
                                        refusal.reasons
                                    );
                                };
                                assert!(pslr < GATE_DB, "{label}: refusal pslr {pslr}");
                                if (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-6 {
                                    clamped += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(total >= 150, "strong-far cases {total}");
    assert!(
        clamped > 0,
        "expected clamped refusals, got {clamped}/{total}"
    );
    println!("R10 strong-far matrix: total={total} clamped={clamped}");
}

#[test]
fn r10_pure_single_edge_and_reference_noise_matrix_refuses_clamped() {
    let mut total = 0usize;
    let mut clamped = 0usize;
    for &pulse_sigma in &[0.8_f64, 1.5, 2.0] {
        for &len in &[64usize, 128, 256, 300] {
            for &(profile, spk_noise, ref_noise) in &[
                ("ref", None, Some((107u64, 0.02_f64))),
                ("both", Some((7u64, 0.02_f64)), Some((107, 0.02))),
                ("ref", None, Some((102, 0.003))),
                ("both", Some((2, 0.003)), Some((102, 0.003))),
            ] {
                for &primary_center in &[0.0_f64, 2.0, len as f64 - 3.0] {
                    let label = format!(
                        "pure ps={pulse_sigma} len={len} p={primary_center} profile={profile}"
                    );
                    let input = smooth_input(&SmoothCase {
                        len,
                        pulse_sigma,
                        ref_center: len as f64 / 2.0,
                        primary_center,
                        secondary: None,
                        far: None,
                        speaker_noise: spk_noise,
                        reference_noise: ref_noise,
                    });
                    total += 1;
                    match estimate_auto_time_alignment(&input) {
                        AutoTaResult::Proposal(proposal) => {
                            let repeat = speaker_repeat(&proposal);
                            panic!(
                                "{label}: accepted lag={} pslr={:?}",
                                repeat.lag_samples, repeat.peak_to_sidelobe_ratio_db
                            );
                        }
                        AutoTaResult::Refused(refusal) => {
                            assert_safe_refusal(&refusal, &label);
                            let Some(pslr) = ambiguous_pslr(&refusal) else {
                                panic!(
                                    "{label}: expected AmbiguousPeak, got {:?}",
                                    refusal.reasons
                                );
                            };
                            assert!(pslr < GATE_DB, "{label}: refusal pslr {pslr}");
                            if (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-6 {
                                clamped += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(total >= 140, "pure-single cases {total}");
    assert!(
        clamped > 0,
        "expected clamped refusals, got {clamped}/{total}"
    );
    println!("R10 pure-single matrix: total={total} clamped={clamped}");
}

#[test]
fn r10_clean_and_low_noise_controls_remain_non_vacuous() {
    // Clean/noiseless single legacy delta keeps its contract (a missing PSLR
    // bound is only allowed here; FFT round-off may instead report a very
    // large finite ratio) and still proposes conclusively.
    let mut reference = vec![0.0_f64; 300];
    reference[150] = 1.0;
    let mut speaker = vec![0.0_f64; 300];
    speaker[145] = 1.0;
    let clean = impulse_input(reference, speaker);
    match estimate_auto_time_alignment(&clean) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!((repeat.lag_samples - 5.0).abs() <= 1.0e-6);
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_none_or(|pslr| pslr > 100.0),
                "clean delta PSLR {:?}",
                repeat.peak_to_sidelobe_ratio_db
            );
            let row = proposal.channel(SPK).expect("SPK");
            assert!(
                row.ambiguity_diagnostics
                    .as_ref()
                    .is_some_and(|diagnostics| diagnostics.conclusive)
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean delta refused: {refusal}"),
    }
    // Clean smooth single remains accepted and honest.
    let clean_smooth = smooth_input(&SmoothCase {
        len: 300,
        pulse_sigma: 0.8,
        ref_center: 150.0,
        primary_center: 145.0,
        secondary: None,
        far: None,
        speaker_noise: None,
        reference_noise: None,
    });
    match estimate_auto_time_alignment(&clean_smooth) {
        AutoTaResult::Proposal(proposal) => {
            let row = proposal.channel(SPK).expect("SPK");
            assert!(
                row.ambiguity_diagnostics
                    .as_ref()
                    .is_some_and(|diagnostics| diagnostics.conclusive)
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean smooth refused: {refusal}"),
    }
    // Very-low-noise below-gate far multi-tap controls stay accepted/honest
    // when the hidden bound clears; conservative refusal is allowed.
    let far_control = smooth_input(&SmoothCase {
        len: 300,
        pulse_sigma: 0.8,
        ref_center: 150.0,
        primary_center: 145.0,
        secondary: Some((-40.0, 0.4)),
        far: None,
        speaker_noise: Some((7, 1.0e-4)),
        reference_noise: None,
    });
    let _ = assert_fail_closed_or_honest(
        &far_control,
        Some(-20.0 * 0.4_f64.log10()),
        0.2,
        "low-noise far control",
    );
}

#[test]
fn r10_below_gate_pulsefix_and_edge_scan_refuse_or_stay_finite_honest() {
    // Pulsefix breadth (below-gate amplitudes): pulse widths .8/1.5/2.0,
    // lengths 64/128/300, seps .22/.35/.5, reference-only/both noise. No
    // noisy accepted proposal may omit a finite PSLR; accepted values stay
    // honest and above-gate hidden amplitudes never accept.
    let mut below_cases = 0usize;
    let mut below_accepted = 0usize;
    for &pulse_sigma in &[0.8_f64, 1.5, 2.0] {
        for &len in &[64usize, 128, 300] {
            for &sep in &[0.22_f64, 0.35, 0.5] {
                for &amp in &[0.3_f64, 0.4] {
                    let true_pslr = -20.0 * amp.log10();
                    for &(profile, spk_noise, ref_noise) in &[
                        ("ref", None, Some((102u64, 0.001_f64))),
                        ("both", Some((2u64, 0.001_f64)), Some((102, 0.001))),
                    ] {
                        let label = format!(
                            "pulsefix below ps={pulse_sigma} len={len} sep={sep} amp={amp} profile={profile}"
                        );
                        let input = smooth_input(&SmoothCase {
                            len,
                            pulse_sigma,
                            ref_center: len as f64 / 2.0,
                            primary_center: 2.0,
                            secondary: Some((sep, amp)),
                            far: None,
                            speaker_noise: spk_noise,
                            reference_noise: ref_noise,
                        });
                        below_cases += 1;
                        if assert_fail_closed_or_honest(&input, Some(true_pslr), 0.2, &label) {
                            below_accepted += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(below_cases >= 100, "pulsefix below cases {below_cases}");
    println!("R10 pulsefix below: cases={below_cases} accepted={below_accepted}");

    // Edge scan: ref centers at edge 2 and center N/2, primary 0-3, pure
    // single (sep 0) and absorbed/far separations, reference-only and
    // both-channel noise, widths .8 and 2.0. Above-gate hidden arrivals must
    // never accept; pure singles must never accept with a missing PSLR.
    let mut edge_cases = 0usize;
    let mut edge_hidden_cases = 0usize;
    let mut edge_clamped = 0usize;
    for &pulse_sigma in &[0.8_f64, 2.0] {
        for &len in &[64usize, 128] {
            for &ref_center in &[2.0_f64, len as f64 / 2.0] {
                for &primary in &[0.0_f64, 1.0, 2.0, 3.0] {
                    for &sep in &[0.0_f64, 0.35, 1.0, 5.0] {
                        for &(profile, spk_noise, ref_noise) in &[
                            ("ref", None, Some((102u64, 0.001_f64))),
                            ("both", Some((2u64, 0.001_f64)), Some((102, 0.001))),
                        ] {
                            let secondary = if sep == 0.0 { None } else { Some((sep, 0.51)) };
                            let label = format!(
                                "edge scan ps={pulse_sigma} len={len} refc={ref_center} p={primary} sep={sep} profile={profile}"
                            );
                            let input = smooth_input(&SmoothCase {
                                len,
                                pulse_sigma,
                                ref_center,
                                primary_center: primary,
                                secondary,
                                far: None,
                                speaker_noise: spk_noise,
                                reference_noise: ref_noise,
                            });
                            edge_cases += 1;
                            if secondary.is_some() {
                                edge_hidden_cases += 1;
                                match estimate_auto_time_alignment(&input) {
                                    AutoTaResult::Proposal(proposal) => {
                                        let repeat = speaker_repeat(&proposal);
                                        panic!(
                                            "{label}: above-gate hidden accepted lag={} pslr={:?}",
                                            repeat.lag_samples, repeat.peak_to_sidelobe_ratio_db
                                        );
                                    }
                                    AutoTaResult::Refused(refusal) => {
                                        assert_safe_refusal(&refusal, &label);
                                        let low_snr_only = refusal.reasons.iter().all(|reason| {
                                            matches!(reason, AutoTaRefusalReason::LowSnr { .. })
                                        });
                                        let Some(pslr) = ambiguous_pslr(&refusal) else {
                                            assert!(
                                                low_snr_only,
                                                "{label}: expected AmbiguousPeak or LowSnr, got {:?}",
                                                refusal.reasons
                                            );
                                            continue;
                                        };
                                        assert!(pslr < GATE_DB, "{label}: refusal pslr {pslr}");
                                        if (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-6 {
                                            edge_clamped += 1;
                                        }
                                    }
                                }
                            } else {
                                let _ = assert_fail_closed_or_honest(&input, None, 0.0, &label);
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(edge_cases >= 120, "edge scan cases {edge_cases}");
    assert!(
        edge_hidden_cases >= 90,
        "edge hidden cases {edge_hidden_cases}"
    );
    assert!(
        edge_clamped > 0,
        "expected clamped edge-scan refusals, got {edge_clamped}/{edge_hidden_cases}"
    );
    println!("R10 edge scan: cases={edge_cases} hidden={edge_hidden_cases} clamped={edge_clamped}");

    // Speaker-only noise variants remain refused (never a missing-PSLR
    // conclusive proposal).
    let mut speaker_only_cases = 0usize;
    for &pulse_sigma in &[0.8_f64, 1.5, 2.0] {
        for &len in &[64usize, 128, 300] {
            for &sep in &[0.22_f64, 0.35, 0.5] {
                for &amp in &[0.51_f64, 0.6] {
                    let label =
                        format!("speaker-only ps={pulse_sigma} len={len} sep={sep} amp={amp}");
                    let input = smooth_input(&SmoothCase {
                        len,
                        pulse_sigma,
                        ref_center: len as f64 / 2.0,
                        primary_center: 2.0,
                        secondary: Some((sep, amp)),
                        far: None,
                        speaker_noise: Some((2, 0.001)),
                        reference_noise: None,
                    });
                    speaker_only_cases += 1;
                    match estimate_auto_time_alignment(&input) {
                        AutoTaResult::Proposal(proposal) => {
                            let repeat = speaker_repeat(&proposal);
                            let pslr = repeat.peak_to_sidelobe_ratio_db.unwrap_or_else(|| {
                                panic!(
                                    "{label}: speaker-only accepted with pslr=None lag={}",
                                    repeat.lag_samples
                                )
                            });
                            assert!(pslr.is_finite(), "{label}: non-finite PSLR {pslr}");
                            panic!(
                                "{label}: speaker-only noise accepted lag={} pslr={pslr}",
                                repeat.lag_samples
                            );
                        }
                        AutoTaResult::Refused(refusal) => {
                            assert_safe_refusal(&refusal, &label);
                            assert!(
                                ambiguous_pslr(&refusal).is_some()
                                    || refusal.reasons.iter().all(|reason| matches!(
                                        reason,
                                        AutoTaRefusalReason::LowSnr { .. }
                                    )),
                                "{label}: unexpected refusal {:?}",
                                refusal.reasons
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(
        speaker_only_cases >= 50,
        "speaker-only cases {speaker_only_cases}"
    );
}
