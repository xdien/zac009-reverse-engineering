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

fn sinc(x: f64) -> f64 {
    if x.abs() < 1.0e-12 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

fn sinc_atom(len: usize, center: f64) -> Vec<f64> {
    (0..len).map(|index| sinc(index as f64 - center)).collect()
}

fn delta_trace(len: usize, index: usize, amplitude: f64) -> Vec<f64> {
    let mut out = vec![0.0; len];
    out[index] = amplitude;
    out
}

#[derive(Clone, Copy)]
enum NoiseKind {
    Gauss,
    Uniform,
}

fn apply_noise(signal: &mut [f64], kind: NoiseKind, seed: u64, sigma: f64) {
    let noise = match kind {
        NoiseKind::Gauss => noise_gaussian(signal.len(), seed, sigma),
        NoiseKind::Uniform => noise_uniform(signal.len(), seed, sigma),
    };
    for (value, sample) in signal.iter_mut().zip(noise) {
        *value += sample;
    }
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

fn delta_pair_input(
    len: usize,
    primary: f64,
    sep: f64,
    amplitude: f64,
    sign: f64,
    reference_noise: Option<(NoiseKind, u64, f64)>,
    speaker_noise: Option<(NoiseKind, u64, f64)>,
) -> AutoTaInput {
    let mut reference = delta_trace(len, len / 2, 1.0);
    if let Some((kind, seed, sigma)) = reference_noise {
        apply_noise(&mut reference, kind, seed, sigma);
    }
    let mut speaker = sinc_atom(len, primary);
    if amplitude != 0.0 {
        let secondary = sinc_atom(len, primary + sep);
        for (slot, value) in speaker.iter_mut().zip(secondary) {
            *slot += sign * amplitude * value;
        }
    }
    if let Some((kind, seed, sigma)) = speaker_noise {
        apply_noise(&mut speaker, kind, seed, sigma);
    }
    impulse_input(reference, speaker)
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
    assert!(
        !refusal
            .reasons
            .iter()
            .any(|reason| matches!(reason, AutoTaRefusalReason::NonFiniteResult { .. })),
        "{label}: unexpected NonFiniteResult: {:?}",
        refusal.reasons
    );
}

fn assert_refused_below_gate(input: &AutoTaInput, label: &str) -> f64 {
    match estimate_auto_time_alignment(input) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            panic!(
                "{label}: expected refusal, got proposal pslr={:?} lag={:?}",
                repeat.peak_to_sidelobe_ratio_db, repeat.lag_samples
            );
        }
        AutoTaResult::Refused(refusal) => {
            assert_safe_refusal(&refusal, label);
            let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                panic!("{label}: expected AmbiguousPeak: {:?}", refusal.reasons)
            });
            assert!(pslr.is_finite(), "{label}: non-finite refusal PSLR");
            assert!(pslr < GATE_DB, "{label}: refusal PSLR {pslr} above gate");
            pslr
        }
    }
}

#[test]
fn r11_exact_fractional_edge_repros_refuse_below_gate() {
    let cases = vec![
        (
            "r11 repro1 p=0.5 sep=0.10 A=0.51 gauss seed=1 speaker",
            delta_pair_input(
                100,
                0.5,
                0.10,
                0.51,
                1.0,
                None,
                Some((NoiseKind::Gauss, 1, 1.0e-4)),
            ),
        ),
        (
            "r11 repro2 p=1.5 sep=0.10 A=0.6 gauss seed=1 speaker",
            delta_pair_input(
                100,
                1.5,
                0.10,
                0.6,
                1.0,
                None,
                Some((NoiseKind::Gauss, 1, 1.0e-4)),
            ),
        ),
        (
            "r11 repro3 p=0.5 sep=0.10 A=0.6 gauss seed=1 speaker",
            delta_pair_input(
                100,
                0.5,
                0.10,
                0.6,
                1.0,
                None,
                Some((NoiseKind::Gauss, 1, 1.0e-4)),
            ),
        ),
        (
            "r11 repro4 p=1.5 sep=0.11 A=0.51 gauss seed=1 speaker",
            delta_pair_input(
                100,
                1.5,
                0.11,
                0.51,
                1.0,
                None,
                Some((NoiseKind::Gauss, 1, 1.0e-4)),
            ),
        ),
        (
            "r11 repro5 p=1.5 sep=0.11 A=0.6 gauss seed=1 speaker",
            delta_pair_input(
                100,
                1.5,
                0.11,
                0.6,
                1.0,
                None,
                Some((NoiseKind::Gauss, 1, 1.0e-4)),
            ),
        ),
        (
            "r11 repro6 p=0.5 sep=0.105 A=0.51 gauss seed=1 speaker",
            delta_pair_input(
                100,
                0.5,
                0.105,
                0.51,
                1.0,
                None,
                Some((NoiseKind::Gauss, 1, 1.0e-4)),
            ),
        ),
        (
            "r11 repro7 p=0.0 sep=0.10 A=0.51 gauss seed=7 speaker",
            delta_pair_input(
                100,
                0.0,
                0.10,
                0.51,
                1.0,
                None,
                Some((NoiseKind::Gauss, 7, 1.0e-4)),
            ),
        ),
        (
            "r11 repro8 p=0.5 sep=0.10 A=0.51 negative sign",
            delta_pair_input(
                100,
                0.5,
                0.10,
                0.51,
                -1.0,
                None,
                Some((NoiseKind::Gauss, 1, 1.0e-4)),
            ),
        ),
        (
            "r11 repro9 p=0.5 sep=0.11 A=0.51 reference-only seed=101",
            delta_pair_input(
                100,
                0.5,
                0.11,
                0.51,
                1.0,
                Some((NoiseKind::Gauss, 101, 1.0e-4)),
                None,
            ),
        ),
        (
            "r11 repro10 p=1.46 sep=0.10 A=0.4 independent seed",
            delta_pair_input(
                100,
                1.46,
                0.10,
                0.4,
                1.0,
                None,
                Some((NoiseKind::Gauss, 3_841_156_988_080_631_976, 1.0e-4)),
            ),
        ),
    ];
    for (label, input) in cases {
        let pslr = assert_refused_below_gate(&input, label);
        let _ = pslr;
    }
    // Interior fractional-primary geometry also had the same absorbed-offset
    // gap; assert it fails closed too.
    for &primary in &[25.5_f64, 45.5, 49.5] {
        let input = delta_pair_input(
            100,
            primary,
            0.10,
            0.51,
            1.0,
            None,
            Some((NoiseKind::Gauss, 1, 1.0e-4)),
        );
        let _ = assert_refused_below_gate(
            &input,
            &format!("r11 interior fractional primary={primary} sep=0.10 A=0.51"),
        );
    }
}

#[test]
fn r11_fractional_edge_delta_separation_matrix_no_above_gate_or_overstatement() {
    let len = 100usize;
    let positions = [0.0_f64, 0.5, 1.0, 1.5, 2.0, 99.0, 98.5, 98.0, 97.5, 97.0];
    let seps = [0.105_f64, 0.12, 0.15, 0.10, 0.11];
    let amplitudes = [0.4_f64, 0.51, 0.6];
    let signs = [1.0_f64, -1.0];
    let mut cases = 0usize;
    let mut profile_counts = [0usize; 5];
    let mut seed_counts = [0usize; 5];
    let mut proposals = 0usize;
    let mut above_gate_true_proposals = 0usize;
    let mut overstatements = 0usize;
    let mut max_overstatement = f64::NEG_INFINITY;
    let mut below_accepted = 0usize;
    let mut below_refused = 0usize;
    let mut clamped_refusals = 0usize;
    let mut honest_refusals = 0usize;

    for (position_index, &primary) in positions.iter().enumerate() {
        for (sep_index, &sep) in seps.iter().enumerate() {
            for (amp_index, &amplitude) in amplitudes.iter().enumerate() {
                let true_pslr = -20.0 * amplitude.log10();
                for (sign_index, &sign) in signs.iter().enumerate() {
                    // Deterministic stratified assignment covers every profile
                    // and seed across the matrix without a 3600-case Cartesian
                    // product (keeps debug test runtime bounded).
                    let profile_index = (position_index + sep_index + amp_index + sign_index) % 5;
                    let seed = 1
                        + ((position_index * 3 + sep_index * 2 + amp_index + sign_index) % 5)
                            as u64;
                    profile_counts[profile_index] += 1;
                    seed_counts[(seed - 1) as usize] += 1;
                    let profile = match profile_index {
                        0 => (
                            "speaker-gauss",
                            None,
                            Some((NoiseKind::Gauss, seed, 1.0e-4)),
                        ),
                        1 => (
                            "reference-gauss",
                            Some((NoiseKind::Gauss, 101 + seed, 1.0e-4)),
                            None,
                        ),
                        2 => (
                            "both-gauss",
                            Some((NoiseKind::Gauss, 101 + seed, 1.0e-4)),
                            Some((NoiseKind::Gauss, seed, 1.0e-4)),
                        ),
                        3 => (
                            "speaker-uniform",
                            None,
                            Some((NoiseKind::Uniform, seed, 1.0e-4)),
                        ),
                        _ => (
                            "both-uniform",
                            Some((NoiseKind::Uniform, 101 + seed, 1.0e-4)),
                            Some((NoiseKind::Uniform, seed, 1.0e-4)),
                        ),
                    };
                    let (profile_name, ref_noise, spk_noise) = profile;
                    let label = format!(
                        "r11 matrix p={primary} sep={sep} A={amplitude} sign={sign} seed={seed} profile={profile_name}"
                    );
                    let input =
                        delta_pair_input(len, primary, sep, amplitude, sign, ref_noise, spk_noise);
                    cases += 1;
                    match estimate_auto_time_alignment(&input) {
                        AutoTaResult::Proposal(proposal) => {
                            proposals += 1;
                            let repeat = speaker_repeat(&proposal);
                            let pslr = repeat
                                .peak_to_sidelobe_ratio_db
                                .unwrap_or_else(|| panic!("{label}: missing PSLR"));
                            assert!(pslr.is_finite(), "{label}: non-finite PSLR");
                            assert!(pslr >= GATE_DB, "{label}: accepted PSLR {pslr}");
                            let over = pslr - true_pslr;
                            max_overstatement = max_overstatement.max(over);
                            if amplitude >= 0.51 {
                                above_gate_true_proposals += 1;
                            }
                            if over > 0.2 {
                                overstatements += 1;
                            }
                            if amplitude == 0.4 {
                                below_accepted += 1;
                            }
                        }
                        AutoTaResult::Refused(refusal) => {
                            assert_safe_refusal(&refusal, &label);
                            let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                                panic!("{label}: expected AmbiguousPeak: {:?}", refusal.reasons)
                            });
                            assert!(pslr.is_finite(), "{label}: non-finite refusal PSLR");
                            assert!(
                                pslr < GATE_DB,
                                "{label}: refusal PSLR {pslr} not below gate"
                            );
                            if (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-12 {
                                clamped_refusals += 1;
                            } else {
                                honest_refusals += 1;
                            }
                            if amplitude == 0.4 {
                                below_refused += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 300, "r11 matrix case accounting");
    assert_eq!(
        above_gate_true_proposals, 0,
        "r11 above-gate conclusive proposals {above_gate_true_proposals}"
    );
    assert_eq!(
        overstatements, 0,
        "r11 accepted PSLR overstatements > +0.2 dB {overstatements}"
    );
    assert_eq!(
        below_accepted + below_refused,
        100,
        "r11 below-gate case accounting"
    );
    assert!(
        clamped_refusals > 0 && honest_refusals > 0,
        "r11 refusal kinds clamped={clamped_refusals} honest={honest_refusals}"
    );
    assert_eq!(proposals, below_accepted, "r11 proposal accounting");
    assert!(
        profile_counts.iter().all(|count| *count > 0),
        "r11 profile coverage {profile_counts:?}"
    );
    assert!(
        seed_counts.iter().all(|count| *count > 0),
        "r11 seed coverage {seed_counts:?}"
    );
    println!(
        "R11 matrix: cases={cases} proposals={proposals} below_accepted={below_accepted} below_refused={below_refused} clamped={clamped_refusals} honest={honest_refusals} max_over={max_overstatement:+.3} profiles={profile_counts:?} seeds={seed_counts:?}"
    );
}

// Exact Cartesian matrix over low true separations and fractional edge
// primaries where absorption can leave the hidden arrival only ~0.001-0.02
// samples from the fitted delay. Split by (amplitude, sigma) across four
// tests so the harness runs the 1920-case exact matrix in parallel; every case
// is above the true 6 dB gate (A=0.51/0.60) so the fail-closed expectation is
// zero above-gate conclusive proposals and no accepted PSLR overstatement.
const R11_EXACT_MATRIX_PRIMARIES: [f64; 5] = [0.0, 0.5, 1.0, 1.5, 2.0];
const R11_EXACT_MATRIX_SEPS: [f64; 8] = [0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.08, 0.10];
const R11_EXACT_MATRIX_SIGNS: [f64; 2] = [1.0, -1.0];
const R11_EXACT_MATRIX_SEEDS: [u64; 2] = [1, 7];
const R11_EXACT_MATRIX_MODES: [&str; 3] = ["speaker-gauss", "reference-gauss", "both-gauss"];

fn r11_exact_fractional_edge_matrix(amplitude: f64, sigma: f64) {
    let len = 100usize;
    let true_pslr = -20.0 * amplitude.log10();
    let mut cases = 0usize;
    let mut proposals = 0usize;
    let mut above_gate_conclusive = 0usize;
    let mut overstatements = 0usize;
    let mut max_overstatement = f64::NEG_INFINITY;
    let mut clamped_refusals = 0usize;
    let mut honest_refusals = 0usize;

    for &primary in &R11_EXACT_MATRIX_PRIMARIES {
        for &sep in &R11_EXACT_MATRIX_SEPS {
            for &sign in &R11_EXACT_MATRIX_SIGNS {
                for &seed in &R11_EXACT_MATRIX_SEEDS {
                    for &mode in &R11_EXACT_MATRIX_MODES {
                        let (ref_noise, spk_noise) = match mode {
                            "speaker-gauss" => (None, Some((NoiseKind::Gauss, seed, sigma))),
                            "reference-gauss" => {
                                (Some((NoiseKind::Gauss, 101 + seed, sigma)), None)
                            }
                            _ => (
                                Some((NoiseKind::Gauss, 101 + seed, sigma)),
                                Some((NoiseKind::Gauss, seed, sigma)),
                            ),
                        };
                        let label = format!(
                            "r11 exact matrix p={primary} sep={sep} A={amplitude} sigma={sigma} sign={sign} seed={seed} mode={mode}"
                        );
                        let input = delta_pair_input(
                            len, primary, sep, amplitude, sign, ref_noise, spk_noise,
                        );
                        cases += 1;
                        match estimate_auto_time_alignment(&input) {
                            AutoTaResult::Proposal(proposal) => {
                                proposals += 1;
                                let repeat = speaker_repeat(&proposal);
                                let pslr = repeat
                                    .peak_to_sidelobe_ratio_db
                                    .unwrap_or_else(|| panic!("{label}: missing PSLR"));
                                assert!(pslr.is_finite(), "{label}: non-finite PSLR");
                                assert!(pslr >= GATE_DB, "{label}: accepted PSLR {pslr}");
                                if amplitude >= 0.51 {
                                    above_gate_conclusive += 1;
                                }
                                let over = pslr - true_pslr;
                                max_overstatement = max_overstatement.max(over);
                                if over > 0.2 {
                                    overstatements += 1;
                                }
                            }
                            AutoTaResult::Refused(refusal) => {
                                assert_safe_refusal(&refusal, &label);
                                let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                                    panic!("{label}: expected AmbiguousPeak: {:?}", refusal.reasons)
                                });
                                assert!(pslr.is_finite(), "{label}: non-finite refusal PSLR");
                                assert!(
                                    pslr < GATE_DB,
                                    "{label}: refusal PSLR {pslr} not below gate"
                                );
                                if (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-12 {
                                    clamped_refusals += 1;
                                } else {
                                    honest_refusals += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(
        cases, 480,
        "r11 exact matrix bucket case accounting for A={amplitude} sigma={sigma}"
    );
    assert_eq!(
        above_gate_conclusive, 0,
        "r11 exact matrix above-gate conclusive proposals {above_gate_conclusive} A={amplitude} sigma={sigma}"
    );
    assert_eq!(
        proposals, 0,
        "r11 exact matrix proposals {proposals} A={amplitude} sigma={sigma} (all cases are above-gate)"
    );
    assert_eq!(
        overstatements, 0,
        "r11 exact matrix accepted overstatements > +0.2 dB {overstatements} A={amplitude} sigma={sigma}"
    );
    assert!(
        clamped_refusals > 0,
        "r11 exact matrix expected clamped refusals A={amplitude} sigma={sigma}"
    );
    println!(
        "R11 exact matrix A={amplitude} sigma={sigma}: cases={cases} proposals={proposals} clamped={clamped_refusals} honest={honest_refusals} max_over={max_overstatement:+.3}"
    );
}

#[test]
fn r11_exact_fractional_edge_matrix_a051_sigma1e4() {
    r11_exact_fractional_edge_matrix(0.51, 1.0e-4);
}

#[test]
fn r11_exact_fractional_edge_matrix_a051_sigma1e3() {
    r11_exact_fractional_edge_matrix(0.51, 1.0e-3);
}

#[test]
fn r11_exact_fractional_edge_matrix_a060_sigma1e4() {
    r11_exact_fractional_edge_matrix(0.6, 1.0e-4);
}

#[test]
fn r11_exact_fractional_edge_matrix_a060_sigma1e3() {
    r11_exact_fractional_edge_matrix(0.6, 1.0e-3);
}

#[test]
fn r11_reference_and_both_channel_noise_variants_refuse() {
    let mut cases = 0usize;
    for &primary in &[0.5_f64, 1.5] {
        for &sep in &[0.10_f64, 0.11] {
            for &amplitude in &[0.51_f64, 0.6] {
                for &sigma in &[1.0e-4_f64, 1.0e-3] {
                    for seed in 1_u64..=5 {
                        for mode in ["reference-only", "both"] {
                            let reference_noise = Some((NoiseKind::Gauss, 100 + seed, sigma));
                            let speaker_noise = if mode == "both" {
                                Some((NoiseKind::Gauss, seed, sigma))
                            } else {
                                None
                            };
                            let label = format!(
                                "r11 noise matrix p={primary} sep={sep} A={amplitude} sigma={sigma} seed={seed} mode={mode}"
                            );
                            let input = delta_pair_input(
                                100,
                                primary,
                                sep,
                                amplitude,
                                1.0,
                                reference_noise,
                                speaker_noise,
                            );
                            cases += 1;
                            let _ = assert_refused_below_gate(&input, &label);
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 160, "r11 reference/both noise case accounting");
    println!("R11 reference/both noise: cases={cases} refused={cases}");
}

#[test]
fn r11_clean_and_low_noise_far_controls_remain_non_vacuous() {
    // Clean noiseless integer single delta (legacy path).
    let clean_single = impulse_input(delta_trace(100, 50, 1.0), delta_trace(100, 45, 1.0));
    match estimate_auto_time_alignment(&clean_single) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!(
                (repeat.lag_samples - 5.0).abs() <= 1.0e-6,
                "clean single lag {:?}",
                repeat.lag_samples
            );
            let pslr = repeat.peak_to_sidelobe_ratio_db.expect("clean single PSLR");
            assert!(pslr.is_finite() && pslr >= GATE_DB);
            assert!(
                proposal
                    .channel(SPK)
                    .expect("SPK")
                    .ambiguity_diagnostics
                    .as_ref()
                    .is_some_and(|diagnostics| diagnostics.conclusive)
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean single refused: {refusal}"),
    }

    // Clean noiseless fractional single sinc arrival.
    let clean_fractional = impulse_input(delta_trace(100, 50, 1.0), sinc_atom(100, 0.5));
    match estimate_auto_time_alignment(&clean_fractional) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!(
                (repeat.lag_samples - 49.5).abs() <= 0.05,
                "clean fractional lag {:?}",
                repeat.lag_samples
            );
            let pslr = repeat
                .peak_to_sidelobe_ratio_db
                .expect("clean fractional PSLR");
            assert!(pslr.is_finite() && pslr >= GATE_DB);
        }
        AutoTaResult::Refused(refusal) => panic!("clean fractional single refused: {refusal}"),
    }

    // Clean below-gate far multi-tap delta (honest PSLR).
    let mut clean_far_speaker = sinc_atom(100, 10.0);
    for (slot, value) in clean_far_speaker.iter_mut().zip(sinc_atom(100, 48.0)) {
        *slot += 0.4 * value;
    }
    let clean_far = impulse_input(delta_trace(100, 50, 1.0), clean_far_speaker);
    let true_far_pslr = -20.0 * 0.4_f64.log10();
    match estimate_auto_time_alignment(&clean_far) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            let pslr = repeat
                .peak_to_sidelobe_ratio_db
                .expect("clean far multi PSLR");
            assert!(
                (pslr - true_far_pslr).abs() <= 0.3,
                "clean far multi PSLR {pslr} vs {true_far_pslr}"
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean far multi refused: {refusal}"),
    }

    // Low-noise far multi-tap controls: under the always-on low-floor
    // absorbed hidden bound they conservatively refuse AmbiguousPeak (the
    // low-floor probe near the fitted tap reaches the gate even for a far
    // resolved secondary). Conservative refusal is the documented tradeoff;
    // any accepted control must still be honest, and clean noiseless far/
    // single controls above are asserted accepted.
    let mut accepted = 0usize;
    let mut cases = 0usize;
    for &(amplitude, sigma) in &[
        (0.4_f64, 1.0e-4),
        (0.4, 1.0e-5),
        (0.2, 1.0e-4),
        (0.1, 1.0e-4),
    ] {
        let true_pslr = -20.0 * amplitude.log10();
        for seed in 1_u64..=3 {
            let input = delta_pair_input(
                100,
                10.0,
                38.0,
                amplitude,
                1.0,
                None,
                Some((NoiseKind::Gauss, seed, sigma)),
            );
            let label = format!("r11 low-noise far amp={amplitude} sigma={sigma} seed={seed}");
            cases += 1;
            match estimate_auto_time_alignment(&input) {
                AutoTaResult::Proposal(proposal) => {
                    let repeat = speaker_repeat(&proposal);
                    let pslr = repeat
                        .peak_to_sidelobe_ratio_db
                        .unwrap_or_else(|| panic!("{label}: missing PSLR"));
                    assert!(pslr.is_finite() && pslr >= GATE_DB, "{label}: PSLR {pslr}");
                    assert!(
                        pslr - true_pslr <= 0.2,
                        "{label}: overstatement {:.3}",
                        pslr - true_pslr
                    );
                    accepted += 1;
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
    }
    println!(
        "R11 low-noise far multi accepted: {accepted}/{cases} (conservative refusals allowed)"
    );
    assert_eq!(cases, 12, "r11 low-noise far multi case accounting");
}
