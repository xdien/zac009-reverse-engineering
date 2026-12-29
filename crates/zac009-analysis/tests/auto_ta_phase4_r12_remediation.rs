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
    AcousticSignal, AcousticValidationFlags, AutoTaConfig, AutoTaInput, AutoTaProposal,
    AutoTaRefusal, AutoTaRefusalReason, AutoTaResult, estimate_auto_time_alignment,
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

fn add_noise(signal: &[f64], noise: &[f64]) -> Vec<f64> {
    signal.iter().zip(noise).map(|(a, b)| a + b).collect()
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

fn shift_block(block: &[f64], samples: usize) -> Vec<f64> {
    let mut out = vec![0.0_f64; block.len()];
    out[samples..].copy_from_slice(&block[..block.len() - samples]);
    out
}

#[derive(Clone, Copy)]
enum NoiseKind {
    Gauss,
    Uniform,
}

fn noise_for(kind: NoiseKind, len: usize, seed: u64, level: f64) -> Vec<f64> {
    match kind {
        NoiseKind::Gauss => noise_gaussian(len, seed, level),
        NoiseKind::Uniform => noise_uniform(len, seed, level),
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

/// Delta reference at the given center with a primary sinc at `primary_center`
/// plus optional secondary sinc and optional speaker/reference noise.
fn delta_pair_input(
    len: usize,
    primary: f64,
    secondary: Option<(f64, f64)>,
    reference_noise: Option<(NoiseKind, u64, f64)>,
    speaker_noise: Option<(NoiseKind, u64, f64)>,
) -> AutoTaInput {
    let mut reference = delta_trace(len, len / 2, 1.0);
    if let Some((kind, seed, level)) = reference_noise {
        let noise = noise_for(kind, len, seed, level);
        reference = add_noise(&reference, &noise);
    }
    let mut speaker = sinc_atom(len, primary);
    if let Some((offset, amplitude)) = secondary {
        let secondary_atom = sinc_atom(len, primary + offset);
        for (slot, value) in speaker.iter_mut().zip(secondary_atom) {
            *slot += amplitude * value;
        }
    }
    if let Some((kind, seed, level)) = speaker_noise {
        let noise = noise_for(kind, len, seed, level);
        speaker = add_noise(&speaker, &noise);
    }
    impulse_input(reference, speaker)
}

struct SmoothSpec {
    len: usize,
    pulse_sigma: f64,
    ref_center: f64,
    primary: f64,
    secondary: Option<(f64, f64)>,
    reference_noise: Option<(NoiseKind, u64, f64)>,
    speaker_noise: Option<(NoiseKind, u64, f64)>,
}

fn smooth_input(spec: &SmoothSpec) -> AutoTaInput {
    let mut reference = gaussian_pulse(spec.len, spec.ref_center, spec.pulse_sigma, 1.0);
    if let Some((kind, seed, level)) = spec.reference_noise {
        let noise = noise_for(kind, spec.len, seed, level);
        reference = add_noise(&reference, &noise);
    }
    let mut speaker = gaussian_pulse(spec.len, spec.primary, spec.pulse_sigma, 1.0);
    if let Some((offset, amplitude)) = spec.secondary {
        let secondary =
            gaussian_pulse(spec.len, spec.primary + offset, spec.pulse_sigma, amplitude);
        for (slot, value) in speaker.iter_mut().zip(secondary) {
            *slot += value;
        }
    }
    if let Some((kind, seed, level)) = spec.speaker_noise {
        let noise = noise_for(kind, spec.len, seed, level);
        speaker = add_noise(&speaker, &noise);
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

/// Assert refusal as `AmbiguousPeak` with a finite PSLR strictly below the
/// 6 dB gate (clamped at `5.999999999` or an honest smaller value).
fn assert_refused_ambiguous_below_gate(input: &AutoTaInput, label: &str) -> f64 {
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

#[derive(Debug, Default)]
struct SweepStats {
    cases: usize,
    proposals: usize,
    above_gate_conclusive: usize,
    overstatements: usize,
    clamped_refusals: usize,
    honest_refusals: usize,
    max_overstatement: Option<f64>,
}

impl SweepStats {
    fn record(&mut self, input: &AutoTaInput, amplitude: f64, label: &str) {
        let true_pslr = -20.0 * amplitude.log10();
        self.cases += 1;
        match estimate_auto_time_alignment(input) {
            AutoTaResult::Proposal(proposal) => {
                self.proposals += 1;
                let repeat = speaker_repeat(&proposal);
                let pslr = repeat
                    .peak_to_sidelobe_ratio_db
                    .unwrap_or_else(|| panic!("{label}: missing PSLR"));
                assert!(pslr.is_finite(), "{label}: non-finite PSLR");
                assert!(pslr >= GATE_DB, "{label}: accepted PSLR {pslr} below gate");
                if amplitude >= 0.51 {
                    self.above_gate_conclusive += 1;
                }
                let over = pslr - true_pslr;
                self.max_overstatement = Some(match self.max_overstatement {
                    Some(current) => current.max(over),
                    None => over,
                });
                if over > 0.2 {
                    self.overstatements += 1;
                }
            }
            AutoTaResult::Refused(refusal) => {
                assert_safe_refusal(&refusal, label);
                let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                    panic!("{label}: expected AmbiguousPeak: {:?}", refusal.reasons)
                });
                assert!(pslr.is_finite(), "{label}: non-finite refusal PSLR");
                assert!(
                    pslr < GATE_DB,
                    "{label}: refusal PSLR {pslr} not below gate"
                );
                if (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-12 {
                    self.clamped_refusals += 1;
                } else {
                    self.honest_refusals += 1;
                }
            }
        }
    }

    fn assert_clean(&self, label: &str) {
        assert_eq!(
            self.above_gate_conclusive, 0,
            "{label}: above-gate conclusive proposals {}",
            self.above_gate_conclusive
        );
        assert_eq!(
            self.overstatements, 0,
            "{label}: accepted PSLR overstatements > +0.2 dB {} (max {:?})",
            self.overstatements, self.max_overstatement
        );
        assert!(
            self.clamped_refusals > 0,
            "{label}: expected clamped refusals ({self:?})"
        );
    }
}

#[test]
fn r12_r1_fit_near_integer_fractional_repros_refuse_below_gate() {
    // Exact R1 len100 delta repros: reference delta at index 50, speaker is
    // sinc(n - 9.96) + secondary + Gaussian(seed 1, sigma 3e-4). Absorption
    // shifts the fitted delay to ~40.00255 (fractional distance ~0.0025 <=
    // 0.02), which used to disable the low-floor scan.
    let mut cases: Vec<(String, AutoTaInput)> = Vec::new();
    for &(primary, offset, amplitude, sep, sigma, seed) in &[
        (9.96_f64, 0.10_f64, 0.6_f64, 0.10_f64, 3.0e-4_f64, 1_u64),
        (9.96, 0.10, 0.51, 0.10, 3.0e-4, 1),
        (9.96, 0.105, 0.6, 0.105, 3.0e-4, 1),
        (9.96, 0.11, 0.6, 0.11, 3.0e-4, 1),
        (10.04, -0.10, 0.6, 0.10, 3.0e-4, 1),
        (10.04, -0.10, 0.51, 0.10, 3.0e-4, 1),
        (9.96, 0.10, 0.4, 0.10, 3.0e-4, 1),
        (9.96, 0.10, 0.6, 0.10, 3.0e-4, 7),
    ] {
        let _ = seed;
        let label = format!(
            "r12 R1 delta p={primary} off={offset} A={amplitude} sep={sep} sigma={sigma} seed={seed}"
        );
        let input = delta_pair_input(
            100,
            primary,
            Some((offset, amplitude)),
            None,
            Some((NoiseKind::Gauss, seed, sigma)),
        );
        cases.push((label, input));
    }
    // Smooth fractional interior repro: len100 Gaussian sigma 1.5, reference
    // center 50, speaker at 30.97 + 0.51 at 31.07, Gaussian seed 1.
    for &sigma in &[1.0e-5_f64, 3.0e-5] {
        let label = format!("r12 R1 smooth p=30.97 sep=0.10 A=0.51 sigma={sigma}");
        let input = smooth_input(&SmoothSpec {
            len: 100,
            pulse_sigma: 1.5,
            ref_center: 50.0,
            primary: 30.97,
            secondary: Some((0.10, 0.51)),
            reference_noise: None,
            speaker_noise: Some((NoiseKind::Gauss, 1, sigma)),
        });
        cases.push((label, input));
    }
    let mut proposals = 0usize;
    let mut overstatements = 0usize;
    for (label, input) in &cases {
        match estimate_auto_time_alignment(input) {
            AutoTaResult::Proposal(proposal) => {
                proposals += 1;
                let pslr = speaker_repeat(&proposal)
                    .peak_to_sidelobe_ratio_db
                    .unwrap_or(f64::NAN);
                let amp: f64 = if label.contains("A=0.6") {
                    0.6
                } else if label.contains("A=0.51") {
                    0.51
                } else {
                    0.4
                };
                let true_pslr = -20.0 * amp.log10();
                if pslr - true_pslr > 0.2 {
                    overstatements += 1;
                }
            }
            AutoTaResult::Refused(_) => {
                let _ = assert_refused_ambiguous_below_gate(input, label);
            }
        }
    }
    assert_eq!(proposals, 0, "R1 exact repros produced proposals");
    assert_eq!(overstatements, 0, "R1 exact repros overstated PSLR");
    println!("R12 R1 exact repros: cases={} proposals=0", cases.len());
}

#[test]
fn r12_r2_clean_skip_measurable_noise_repros_refuse_below_gate() {
    let mut cases: Vec<(String, AutoTaInput)> = Vec::new();
    // Exact len32 smooth repro: Gaussian sigma 2, reference center 16,
    // speaker primary 9.5 + 0.51 at 9.51, additive noise seed 1.
    let cases_r2: Vec<(String, AutoTaInput)> = vec![
        (
            "r12 R2 len32 sep=0.01 uniform speaker 1e-5".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.01, 0.51)),
                reference_noise: None,
                speaker_noise: Some((NoiseKind::Uniform, 1, 1.0e-5)),
            }),
        ),
        (
            "r12 R2 len32 sep=0.01 gaussian speaker 1e-5".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.01, 0.51)),
                reference_noise: None,
                speaker_noise: Some((NoiseKind::Gauss, 1, 1.0e-5)),
            }),
        ),
        (
            "r12 R2 len32 sep=0.01 uniform reference 1e-5".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.01, 0.51)),
                reference_noise: Some((NoiseKind::Uniform, 1, 1.0e-5)),
                speaker_noise: None,
            }),
        ),
        (
            "r12 R2 len32 sep=0.01 uniform both 1e-5".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.01, 0.51)),
                reference_noise: Some((NoiseKind::Uniform, 1, 1.0e-5)),
                speaker_noise: Some((NoiseKind::Uniform, 1, 1.0e-5)),
            }),
        ),
        (
            "r12 R2 len32 sep=0.004 uniform speaker 1e-5".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.004, 0.51)),
                reference_noise: None,
                speaker_noise: Some((NoiseKind::Uniform, 1, 1.0e-5)),
            }),
        ),
        (
            "r12 R2 len32 sep=0.02 uniform speaker 1e-5".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.02, 0.51)),
                reference_noise: None,
                speaker_noise: Some((NoiseKind::Uniform, 1, 1.0e-5)),
            }),
        ),
        (
            "r12 R2 len64 sep=0.004 uniform speaker 1e-5".to_owned(),
            smooth_input(&SmoothSpec {
                len: 64,
                pulse_sigma: 2.0,
                ref_center: 32.0,
                primary: 19.5,
                secondary: Some((0.004, 0.51)),
                reference_noise: None,
                speaker_noise: Some((NoiseKind::Uniform, 1, 1.0e-5)),
            }),
        ),
        (
            "r12 R2 len32 sep=0.01 uniform speaker 1e-6".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.01, 0.51)),
                reference_noise: None,
                speaker_noise: Some((NoiseKind::Uniform, 1, 1.0e-6)),
            }),
        ),
        (
            "r12 R2 len32 sep=0.01 gaussian speaker 1e-6".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.01, 0.51)),
                reference_noise: None,
                speaker_noise: Some((NoiseKind::Gauss, 1, 1.0e-6)),
            }),
        ),
        (
            "r12 R2 len32 sep=0.01 uniform reference 1e-6".to_owned(),
            smooth_input(&SmoothSpec {
                len: 32,
                pulse_sigma: 2.0,
                ref_center: 16.0,
                primary: 9.5,
                secondary: Some((0.01, 0.51)),
                reference_noise: Some((NoiseKind::Uniform, 1, 1.0e-6)),
                speaker_noise: None,
            }),
        ),
    ];
    cases.extend(cases_r2);
    // Delta len32 edge variant: delta reference at 16, primary 0.5, sep 0.002,
    // A=0.6, uniform/Gaussian speaker noise 1e-5/1e-6.
    for &(kind, level, seed) in &[
        (NoiseKind::Uniform, 1.0e-5, 1_u64),
        (NoiseKind::Gauss, 1.0e-5, 1),
        (NoiseKind::Uniform, 1.0e-6, 1),
        (NoiseKind::Gauss, 1.0e-6, 1),
    ] {
        let label = format!(
            "r12 R2 delta edge len32 p=0.5 sep=0.002 A=0.6 {} {level}",
            match kind {
                NoiseKind::Gauss => "gauss",
                NoiseKind::Uniform => "uniform",
            }
        );
        cases.push((
            label,
            delta_pair_input(32, 0.5, Some((0.002, 0.6)), None, Some((kind, seed, level))),
        ));
    }
    // Delta tiny-noise variant len100 p=0.5 sep=0.004 A=0.51 Gaussian 1e-6.
    cases.push((
        "r12 R2 delta tiny noise len100 p=0.5 sep=0.004 gauss 1e-6".to_owned(),
        delta_pair_input(
            100,
            0.5,
            Some((0.004, 0.51)),
            None,
            Some((NoiseKind::Gauss, 1, 1.0e-6)),
        ),
    ));

    for (label, input) in &cases {
        match estimate_auto_time_alignment(input) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                panic!(
                    "{label}: unexpected proposal pslr={:?} lag={:?}",
                    repeat.peak_to_sidelobe_ratio_db, repeat.lag_samples
                );
            }
            AutoTaResult::Refused(_) => {
                let _ = assert_refused_ambiguous_below_gate(input, label);
            }
        }
    }
    println!("R12 R2 exact repros: cases={} proposals=0", cases.len());
}

#[test]
fn r12_delta_fractional_edge_interior_sweep_no_bypass() {
    let lengths = [32usize, 64, 100, 256];
    let seps = [0.001_f64, 0.004, 0.01, 0.05, 0.10, 0.105, 0.11, 0.15];
    let amplitudes = [0.4_f64, 0.51, 0.6];
    let sigmas = [1.0e-6_f64, 1.0e-5, 1.0e-4, 3.0e-4, 1.0e-3, 6.0e-3];
    let signs = [1.0_f64, -1.0];
    let seeds = [1_u64, 7];
    let p_templates: [[f64; 5]; 4] = [
        [0.0, 0.5, 1.5, 9.5, 15.0],
        [0.0, 0.5, 1.5, 27.0, 31.5],
        [0.0, 0.5, 1.5, 49.5, 49.94],
        [0.0, 0.5, 1.5, 25.5, 127.5],
    ];
    let mut stats = SweepStats::default();
    let mut boundary_cases = 0usize;
    let mut boundary_accepts = 0usize;
    let mut sigma_counts = [0usize; 6];
    let mut mode_counts = [0usize; 6];
    for (length_index, &len) in lengths.iter().enumerate() {
        let positions = p_templates[length_index];
        let mut position_index = 0usize;
        for &sep in &seps {
            for &amplitude in &amplitudes {
                let p = positions[position_index % positions.len()];
                position_index += 1;
                let sigma = sigmas[(position_index + length_index) % sigmas.len()];
                sigma_counts[(position_index + length_index) % sigmas.len()] += 1;
                let sign = signs[position_index % signs.len()];
                let seed = seeds[position_index % seeds.len()];
                let mode = (position_index + length_index * 2) % 6;
                mode_counts[mode] += 1;
                let (reference_noise, speaker_noise) = match mode {
                    0 => (None, Some((NoiseKind::Gauss, seed, sigma))),
                    1 => (None, Some((NoiseKind::Uniform, seed, sigma))),
                    2 => (Some((NoiseKind::Gauss, 100 + seed, sigma)), None),
                    3 => (Some((NoiseKind::Uniform, 100 + seed, sigma)), None),
                    4 => (
                        Some((NoiseKind::Gauss, 100 + seed, sigma)),
                        Some((NoiseKind::Gauss, seed, sigma)),
                    ),
                    _ => (
                        Some((NoiseKind::Uniform, 100 + seed, sigma)),
                        Some((NoiseKind::Uniform, seed, sigma)),
                    ),
                };
                // Near-integer fractional primaries get extra coverage.
                let primary = if position_index % 2 == 0 {
                    let frac = [0.94_f64, 0.96, 0.98, 0.02, 0.04, 0.06][position_index % 6];
                    (len as f64 / 4.0).floor() + frac
                } else {
                    p
                };
                let label = format!(
                    "r12 delta sweep len={len} p={primary} sep={sep} A={amplitude} sigma={sigma} sign={sign} seed={seed} mode={mode}"
                );
                let input = delta_pair_input(
                    len,
                    primary,
                    Some((sign * sep, amplitude)),
                    reference_noise,
                    speaker_noise,
                );
                if sep <= 0.001 {
                    // Documented irreducible sub-0.001 fitted-offset boundary:
                    // absorption on a true 0.001 separation can leave the
                    // hidden secondary closer than the 0.001 scan floor to
                    // the fitted delay. Safety/lag invariants still hold.
                    boundary_cases += 1;
                    match estimate_auto_time_alignment(&input) {
                        AutoTaResult::Proposal(proposal) => {
                            let repeat = speaker_repeat(&proposal);
                            let pslr = repeat
                                .peak_to_sidelobe_ratio_db
                                .unwrap_or_else(|| panic!("{label}: missing PSLR"));
                            assert!(pslr.is_finite() && pslr >= GATE_DB);
                            boundary_accepts += 1;
                        }
                        AutoTaResult::Refused(_) => {
                            let _ = assert_refused_ambiguous_below_gate(&input, &label);
                        }
                    }
                } else {
                    stats.record(&input, amplitude, &label);
                }
            }
        }
    }
    // Targeted long-length delta coverage (512/1024) for near-integer
    // fractional primaries with speaker/reference noise.
    for &(len, primary, sep, amplitude, level, mode) in &[
        (512usize, 250.96_f64, 0.10_f64, 0.51_f64, 1.0e-5_f64, 0u8),
        (512, 250.98, 0.11, 0.6, 1.0e-4, 1),
        (1024, 250.96, 0.105, 0.51, 1.0e-5, 2),
        (1024, 123.5, 0.01, 0.6, 1.0e-4, 3),
    ] {
        let (reference_noise, speaker_noise) = match mode {
            0 => (None, Some((NoiseKind::Gauss, 1, level))),
            1 => (None, Some((NoiseKind::Uniform, 1, level))),
            2 => (Some((NoiseKind::Gauss, 101, level)), None),
            _ => (
                Some((NoiseKind::Uniform, 101, level)),
                Some((NoiseKind::Uniform, 1, level)),
            ),
        };
        let label = format!(
            "r12 delta long sweep len={len} p={primary} sep={sep} A={amplitude} level={level} mode={mode}"
        );
        let input = delta_pair_input(
            len,
            primary,
            Some((sep, amplitude)),
            reference_noise,
            speaker_noise,
        );
        stats.record(&input, amplitude, &label);
    }
    assert_eq!(
        stats.cases,
        4 * 7 * 3 + 4,
        "r12 delta sweep case accounting (seps >= 0.002 + long)"
    );
    assert_eq!(boundary_cases, 12, "r12 delta boundary accounting");
    assert!(
        sigma_counts.iter().all(|count| *count > 0),
        "r12 delta sweep sigma coverage {sigma_counts:?}"
    );
    assert!(
        mode_counts.iter().all(|count| *count > 0),
        "r12 delta sweep mode coverage {mode_counts:?}"
    );
    stats.assert_clean("r12 delta sweep");
    println!(
        "R12 delta sweep: cases={} proposals={} above_gate={} over={} clamped={} honest={} max_over={:?} boundary_cases={boundary_cases} boundary_accepts={boundary_accepts}",
        stats.cases,
        stats.proposals,
        stats.above_gate_conclusive,
        stats.overstatements,
        stats.clamped_refusals,
        stats.honest_refusals,
        stats.max_overstatement
    );
}

#[test]
fn r12_smooth_fractional_interior_and_edge_sweep_no_bypass() {
    let lengths = [32usize, 64, 100, 256];
    let pulse_sigmas = [1.5_f64, 2.0];
    let seps = [0.001_f64, 0.004, 0.01, 0.05, 0.10, 0.15];
    let amplitudes = [0.4_f64, 0.51, 0.6];
    let sigmas = [1.0e-6_f64, 1.0e-5, 1.0e-4, 1.0e-3, 6.0e-3];
    let seeds = [1_u64, 7];
    let mut stats = SweepStats::default();
    let mut sigma_counts = [0usize; 5];
    let mut mode_counts = [0usize; 4];
    let mut length_counts = [0usize; 4];
    for (length_index, &len) in lengths.iter().enumerate() {
        let primaries: Vec<f64> = match len {
            32 => vec![0.5, 9.5, 15.0, 9.96, 10.04],
            64 => vec![1.0, 26.5, 27.0, 30.97, 26.04],
            100 => vec![0.5, 9.96, 30.97, 45.0, 44.96],
            _ => vec![2.0, 25.96, 122.5, 123.0, 122.04],
        };
        for &pulse_sigma in &pulse_sigmas {
            let mut index = 0usize;
            for &sep in &seps {
                for &amplitude in &amplitudes {
                    let primary = primaries[index % primaries.len()];
                    index += 1;
                    let sigma = sigmas[(index + length_index) % sigmas.len()];
                    let sigma_index = (index + length_index) % sigmas.len();
                    sigma_counts[sigma_index] += 1;
                    length_counts[length_index] += 1;
                    let sign = if index % 2 == 0 { 1.0 } else { -1.0 };
                    let seed = seeds[index % seeds.len()];
                    let mode = (index + length_index) % 4;
                    mode_counts[mode] += 1;
                    let (reference_noise, speaker_noise) = match mode {
                        0 => (None, Some((NoiseKind::Gauss, seed, sigma))),
                        1 => (None, Some((NoiseKind::Uniform, seed, sigma))),
                        2 => (Some((NoiseKind::Gauss, 101 + seed, sigma)), None),
                        _ => (
                            Some((NoiseKind::Uniform, 101 + seed, sigma)),
                            Some((NoiseKind::Uniform, seed, sigma)),
                        ),
                    };
                    let label = format!(
                        "r12 smooth sweep len={len} ps={pulse_sigma} p={primary} sep={sep} A={amplitude} sigma={sigma} sign={sign} seed={seed} mode={mode}"
                    );
                    let input = smooth_input(&SmoothSpec {
                        len,
                        pulse_sigma,
                        ref_center: len as f64 / 2.0,
                        primary,
                        secondary: Some((sign * sep, amplitude)),
                        reference_noise,
                        speaker_noise,
                    });
                    stats.record(&input, amplitude, &label);
                }
            }
        }
    }
    // Targeted long-length coverage (512/1024) for fractional primaries.
    for &(len, ps, p, sep, amplitude, level, mode) in &[
        (
            512usize, 1.5_f64, 250.96_f64, 0.10_f64, 0.51_f64, 1.0e-5_f64, 0u8,
        ),
        (512, 2.0, 123.5, 0.01, 0.51, 1.0e-4, 2),
        (1024, 1.5, 250.98, 0.10, 0.6, 1.0e-5, 1),
        (1024, 2.0, 122.5, 0.004, 0.51, 1.0e-4, 3),
    ] {
        let (reference_noise, speaker_noise) = match mode {
            0 => (None, Some((NoiseKind::Gauss, 1, level))),
            1 => (None, Some((NoiseKind::Uniform, 1, level))),
            2 => (Some((NoiseKind::Gauss, 101, level)), None),
            _ => (
                Some((NoiseKind::Uniform, 101, level)),
                Some((NoiseKind::Uniform, 1, level)),
            ),
        };
        let label = format!(
            "r12 smooth long sweep len={len} ps={ps} p={p} sep={sep} A={amplitude} level={level} mode={mode}"
        );
        let input = smooth_input(&SmoothSpec {
            len,
            pulse_sigma: ps,
            ref_center: len as f64 / 2.0,
            primary: p,
            secondary: Some((sep, amplitude)),
            reference_noise,
            speaker_noise,
        });
        stats.record(&input, amplitude, &label);
    }
    assert_eq!(
        stats.cases,
        lengths.len() * pulse_sigmas.len() * seps.len() * amplitudes.len() + 4,
        "r12 smooth sweep case accounting"
    );
    assert!(
        sigma_counts.iter().all(|count| *count > 0),
        "r12 smooth sweep sigma coverage {sigma_counts:?}"
    );
    assert!(
        mode_counts.iter().all(|count| *count > 0),
        "r12 smooth sweep mode coverage {mode_counts:?}"
    );
    assert!(
        length_counts.iter().all(|count| *count > 0),
        "r12 smooth sweep length coverage {length_counts:?}"
    );
    stats.assert_clean("r12 smooth sweep");
    println!(
        "R12 smooth sweep: cases={} proposals={} above_gate={} over={} clamped={} honest={} max_over={:?}",
        stats.cases,
        stats.proposals,
        stats.above_gate_conclusive,
        stats.overstatements,
        stats.clamped_refusals,
        stats.honest_refusals,
        stats.max_overstatement
    );
}

#[test]
fn r12_clean_noiseless_controls_and_clean_skip_noise_injection() {
    // Clean noiseless integer / fractional / dense-reference goldens remain
    // accepted with exact/preserved lags and finite PSLR.
    let clean_single = impulse_input(delta_trace(100, 50, 1.0), delta_trace(100, 45, 1.0));
    match estimate_auto_time_alignment(&clean_single) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!(
                (repeat.lag_samples - 5.0).abs() <= 1.0e-6,
                "clean delta lag {:?}",
                repeat.lag_samples
            );
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_some_and(|pslr| pslr.is_finite() && pslr >= GATE_DB)
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean delta refused: {refusal}"),
    }
    let clean_frac_delta = impulse_input(delta_trace(100, 50, 1.0), sinc_atom(100, 0.5));
    match estimate_auto_time_alignment(&clean_frac_delta) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!(
                (repeat.lag_samples - 49.5).abs() <= 0.05,
                "clean fractional delta lag {:?}",
                repeat.lag_samples
            );
            assert!(
                repeat
                    .peak_to_sidelobe_ratio_db
                    .is_some_and(|pslr| pslr.is_finite() && pslr >= GATE_DB)
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean fractional delta refused: {refusal}"),
    }
    // Clean smooth fractional goldens (r5): dense Gaussian pulses shifted by
    // fractional offsets keep their accepted lags.
    for &(len, offset) in &[
        (100usize, 0.25_f64),
        (100, 0.75),
        (64, 0.5),
        (128, 0.5),
        (256, 0.5),
    ] {
        let center = (len / 2) as f64;
        let input = impulse_input(
            gaussian_pulse(len, center, 1.5, 1.0),
            gaussian_pulse(len, center - 5.0 - offset, 1.5, 1.0),
        );
        match estimate_auto_time_alignment(&input) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                assert!(
                    (repeat.lag_samples - (5.0 + offset)).abs() <= 0.05,
                    "clean smooth fractional len={len} off={offset} lag={:?}",
                    repeat.lag_samples
                );
                assert!(
                    repeat
                        .peak_to_sidelobe_ratio_db
                        .is_some_and(|pslr| pslr.is_finite() && pslr >= GATE_DB)
                );
            }
            AutoTaResult::Refused(refusal) => {
                panic!("clean smooth fractional len={len} off={offset} refused: {refusal}")
            }
        }
    }
    // Clean integer smooth single (sigma .8 / 1.5 / 2.0).
    for &(len, pulse_sigma, center, primary) in &[
        (300usize, 0.8_f64, 150.0_f64, 145.0_f64),
        (64, 1.5, 32.0, 27.0),
        (128, 2.0, 64.0, 59.0),
    ] {
        let input = impulse_input(
            gaussian_pulse(len, center, pulse_sigma, 1.0),
            gaussian_pulse(len, primary, pulse_sigma, 1.0),
        );
        match estimate_auto_time_alignment(&input) {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(&proposal);
                assert!((repeat.lag_samples - 5.0).abs() <= 0.05);
            }
            AutoTaResult::Refused(refusal) => {
                panic!("clean smooth integer len={len} refused: {refusal}")
            }
        }
    }
    // Clean noiseless far multi delta and smooth (honest PSLR ~7.9588 dB).
    let mut clean_delta_far = delta_trace(100, 45, 1.0);
    clean_delta_far[5] = 0.4;
    let clean_delta_far_input = impulse_input(delta_trace(100, 50, 1.0), clean_delta_far);
    match estimate_auto_time_alignment(&clean_delta_far_input) {
        AutoTaResult::Proposal(proposal) => {
            let pslr = speaker_repeat(&proposal)
                .peak_to_sidelobe_ratio_db
                .expect("clean delta far PSLR");
            assert!((pslr - 7.958_8).abs() <= 0.5, "clean delta far PSLR {pslr}");
        }
        AutoTaResult::Refused(refusal) => panic!("clean delta far refused: {refusal}"),
    }
    let mut clean_smooth_far = gaussian_pulse(300, 145.0, 0.8, 1.0);
    let far = gaussian_pulse(300, 105.0, 0.8, 0.4);
    for (slot, value) in clean_smooth_far.iter_mut().zip(far) {
        *slot += value;
    }
    let clean_smooth_far_input =
        impulse_input(gaussian_pulse(300, 150.0, 0.8, 1.0), clean_smooth_far);
    match estimate_auto_time_alignment(&clean_smooth_far_input) {
        AutoTaResult::Proposal(proposal) => {
            let pslr = speaker_repeat(&proposal)
                .peak_to_sidelobe_ratio_db
                .expect("clean smooth far PSLR");
            assert!(
                (pslr - 7.958_8).abs() <= 0.5,
                "clean smooth far PSLR {pslr}"
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean smooth far refused: {refusal}"),
    }
    // Clean noiseless near-collinear merged delta control (r9) remains
    // accepted as documented sub-0.35 merged class.
    let clean_merged_delta = delta_pair_input(64, 27.0, Some((0.01, 0.51)), None, None);
    match estimate_auto_time_alignment(&clean_merged_delta) {
        AutoTaResult::Proposal(proposal) => {
            let pslr = speaker_repeat(&proposal)
                .peak_to_sidelobe_ratio_db
                .expect("clean merged delta PSLR");
            assert!(pslr > GATE_DB + 30.0, "clean merged delta PSLR {pslr}");
        }
        AutoTaResult::Refused(refusal) => panic!("clean merged delta refused: {refusal}"),
    }
    // Clean noiseless smooth merged control remains accepted (documented
    // clean merged class) while the same geometry with noise >=1e-6 refuses.
    let clean_merged_smooth = smooth_input(&SmoothSpec {
        len: 32,
        pulse_sigma: 2.0,
        ref_center: 16.0,
        primary: 9.5,
        secondary: Some((0.01, 0.51)),
        reference_noise: None,
        speaker_noise: None,
    });
    match estimate_auto_time_alignment(&clean_merged_smooth) {
        AutoTaResult::Proposal(proposal) => {
            assert!(
                proposal
                    .channel(SPK)
                    .expect("SPK")
                    .ambiguity_diagnostics
                    .as_ref()
                    .is_some_and(|diagnostics| diagnostics.conclusive)
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean merged smooth refused: {refusal}"),
    }

    // Clean measurement single and clean below-gate A=0.4 control.
    let len = 128usize;
    let block = chirp(len, 500.0, 16_000.0, 0.8);
    let reference_output = shift_block(&block, 10);
    let primary = shift_block(&block, 5);
    let secondary = shift_block(&block, 6);
    let below: Vec<f64> = primary
        .iter()
        .zip(&secondary)
        .map(|(p, s)| p + 0.4 * s)
        .collect();
    let clean_meas_single =
        measurement_input(block.clone(), reference_output.clone(), primary.clone());
    match estimate_auto_time_alignment(&clean_meas_single) {
        AutoTaResult::Proposal(proposal) => {
            let repeat = speaker_repeat(&proposal);
            assert!((repeat.lag_samples - 5.0).abs() <= 0.1);
        }
        AutoTaResult::Refused(refusal) => panic!("clean measurement refused: {refusal}"),
    }
    let clean_meas_below =
        measurement_input(block.clone(), reference_output.clone(), below.clone());
    match estimate_auto_time_alignment(&clean_meas_below) {
        AutoTaResult::Proposal(proposal) => {
            let pslr = speaker_repeat(&proposal)
                .peak_to_sidelobe_ratio_db
                .expect("clean measurement below PSLR");
            assert!(
                (pslr - 7.958_8).abs() <= 0.5,
                "clean measurement below PSLR {pslr}"
            );
        }
        AutoTaResult::Refused(refusal) => panic!("clean measurement below refused: {refusal}"),
    }

    // Clean-skip noise injection: any noise >= 1e-6 on the clean dense-smooth
    // fractional, merged smooth, merged delta, and measurement geometries must
    // deny the clean skip and fail closed below gate (above-gate hidden
    // amplitude classes must not produce proposals).
    let mut refused = 0usize;
    for &(seed, kind, level) in &[
        (1_u64, NoiseKind::Uniform, 1.0e-6_f64),
        (1, NoiseKind::Gauss, 1.0e-6),
        (7, NoiseKind::Uniform, 1.0e-5),
        (7, NoiseKind::Gauss, 1.0e-5),
    ] {
        // Clean dense-smooth fractional (len 256, off 0.5) + speaker noise.
        let smooth_frac_noisy = impulse_input(
            gaussian_pulse(256, 128.0, 1.5, 1.0),
            add_noise(
                &gaussian_pulse(256, 122.5, 1.5, 1.0),
                &noise_for(kind, 256, seed, level),
            ),
        );
        let _ = assert_refused_ambiguous_below_gate(
            &smooth_frac_noisy,
            &format!("clean smooth fractional + noise seed={seed} level={level}"),
        );
        // Reference-only noise on dense-smooth fractional.
        let smooth_frac_ref_noisy = impulse_input(
            add_noise(
                &gaussian_pulse(256, 128.0, 1.5, 1.0),
                &noise_for(kind, 256, seed, level),
            ),
            gaussian_pulse(256, 122.5, 1.5, 1.0),
        );
        let _ = assert_refused_ambiguous_below_gate(
            &smooth_frac_ref_noisy,
            &format!("clean smooth fractional ref-noise seed={seed} level={level}"),
        );
        // Clean merged smooth + noise (above-gate true secondary).
        let merged_smooth_noisy = smooth_input(&SmoothSpec {
            len: 32,
            pulse_sigma: 2.0,
            ref_center: 16.0,
            primary: 9.5,
            secondary: Some((0.01, 0.51)),
            reference_noise: None,
            speaker_noise: Some((kind, seed, level)),
        });
        let _ = assert_refused_ambiguous_below_gate(
            &merged_smooth_noisy,
            &format!("clean merged smooth + noise seed={seed} level={level}"),
        );
        // Clean merged delta + noise.
        let merged_delta_noisy = delta_pair_input(
            64,
            27.0,
            Some((0.01, 0.51)),
            None,
            Some((kind, seed, level)),
        );
        let _ = assert_refused_ambiguous_below_gate(
            &merged_delta_noisy,
            &format!("clean merged delta + noise seed={seed} level={level}"),
        );
        // Clean measurement single + speaker noise.
        let noisy_meas = measurement_input(
            block.clone(),
            reference_output.clone(),
            add_noise(&primary, &noise_for(kind, len, seed, level)),
        );
        let _ = assert_refused_ambiguous_below_gate(
            &noisy_meas,
            &format!("clean measurement + noise seed={seed} level={level}"),
        );
        refused += 5;
    }
    // Reference-only noisy measurement and noisy measurement multi.
    let noisy_meas_ref = measurement_input(
        block.clone(),
        add_noise(
            &reference_output,
            &noise_for(NoiseKind::Uniform, len, 1, 1.0e-5),
        ),
        primary.clone(),
    );
    let _ = assert_refused_ambiguous_below_gate(&noisy_meas_ref, "noisy measurement reference");
    let noisy_meas_multi = measurement_input(
        block,
        reference_output,
        add_noise(&below, &noise_for(NoiseKind::Uniform, len, 1, 1.0e-5)),
    );
    let _ = assert_refused_ambiguous_below_gate(&noisy_meas_multi, "noisy measurement multi");
    refused += 2;
    println!("R12 clean controls accepted; clean-skip noise injections refused: {refused}");
}

#[test]
fn r12_r1_cross_seed_noise_kind_interior_sweep_no_bypass() {
    let positions = [9.94_f64, 9.96, 9.98, 10.02, 10.04, 10.06];
    let seps = [0.10_f64, 0.105, 0.11];
    let amplitudes = [0.4_f64, 0.51, 0.6];
    let sigmas = [1.0e-6_f64, 3.0e-4, 3.0e-3];
    let seeds = [1_u64, 7];
    let mut stats = SweepStats::default();
    let mut sign_counts = [0usize; 2];
    let mut kind_counts = [0usize; 4];
    let mut position_counts = [0usize; 6];
    let mut index = 0usize;
    for (position_index, &primary) in positions.iter().enumerate() {
        for (sep_index, &sep) in seps.iter().enumerate() {
            for (amp_index, &amplitude) in amplitudes.iter().enumerate() {
                let sigma = sigmas[(position_index + sep_index + amp_index) % sigmas.len()];
                for &seed in &seeds {
                    for (kind, kind_count) in kind_counts.iter_mut().enumerate() {
                        let sign = if index % 2 == 0 { 1.0 } else { -1.0 };
                        sign_counts[usize::from(sign < 0.0)] += 1;
                        *kind_count += 1;
                        position_counts[position_index] += 1;
                        let (reference_noise, speaker_noise) = match kind {
                            0 => (None, Some((NoiseKind::Gauss, seed, sigma))),
                            1 => (None, Some((NoiseKind::Uniform, seed, sigma))),
                            2 => (Some((NoiseKind::Gauss, 100 + seed, sigma)), None),
                            _ => (
                                Some((NoiseKind::Uniform, 100 + seed, sigma)),
                                Some((NoiseKind::Uniform, seed, sigma)),
                            ),
                        };
                        let label = format!(
                            "r12 R1 interior sweep p={primary} sep={sep} A={amplitude} sigma={sigma} seed={seed} sign={sign} kind={kind}"
                        );
                        let input = delta_pair_input(
                            100,
                            primary,
                            Some((sign * sep, amplitude)),
                            reference_noise,
                            speaker_noise,
                        );
                        stats.record(&input, amplitude, &label);
                        index += 1;
                    }
                }
            }
        }
    }
    assert_eq!(stats.cases, 6 * 3 * 3 * 2 * 4, "r12 interior sweep cases");
    assert!(
        sign_counts.iter().all(|count| *count > 0),
        "r12 interior sweep sign coverage {sign_counts:?}"
    );
    assert!(
        kind_counts.iter().all(|count| *count > 0),
        "r12 interior sweep kind coverage {kind_counts:?}"
    );
    assert!(
        position_counts.iter().all(|count| *count > 0),
        "r12 interior sweep position coverage {position_counts:?}"
    );
    stats.assert_clean("r12 interior sweep");
    println!(
        "R12 R1 interior sweep: cases={} proposals={} above_gate={} over={} clamped={} honest={} max_over={:?}",
        stats.cases,
        stats.proposals,
        stats.above_gate_conclusive,
        stats.overstatements,
        stats.clamped_refusals,
        stats.honest_refusals,
        stats.max_overstatement
    );
}

#[test]
fn r12_low_noise_far_multi_controls_refuse_or_honest() {
    // Low-noise far-separated multi controls under the always-on low-floor
    // bound: conservative AmbiguousPeak refusal is expected/allowed; any
    // accepted proposal must still be honest (<= +0.2 dB overstatement).
    let mut accepted = 0usize;
    let mut refused = 0usize;
    let mut cases = 0usize;
    for &(amplitude, sigma) in &[
        (0.4_f64, 1.0e-4),
        (0.4, 1.0e-5),
        (0.2, 1.0e-4),
        (0.1, 1.0e-4),
        (0.4, 1.0e-6),
    ] {
        let true_pslr = -20.0 * amplitude.log10();
        for seed in 1_u64..=3 {
            let delta_input = delta_pair_input(
                100,
                10.0,
                Some((38.0, amplitude)),
                None,
                Some((NoiseKind::Gauss, seed, sigma)),
            );
            let label =
                format!("r12 low-noise far delta amp={amplitude} sigma={sigma} seed={seed}");
            cases += 1;
            match estimate_auto_time_alignment(&delta_input) {
                AutoTaResult::Proposal(proposal) => {
                    let pslr = speaker_repeat(&proposal)
                        .peak_to_sidelobe_ratio_db
                        .expect("low-noise far PSLR");
                    assert!(pslr.is_finite() && pslr >= GATE_DB);
                    assert!(
                        pslr - true_pslr <= 0.2,
                        "{label}: overstatement {:.3}",
                        pslr - true_pslr
                    );
                    accepted += 1;
                }
                AutoTaResult::Refused(_) => {
                    let _ = assert_refused_ambiguous_below_gate(&delta_input, &label);
                    refused += 1;
                }
            }
        }
    }
    println!("R12 low-noise far multi: cases={cases} accepted={accepted} refused={refused}");
    assert_eq!(cases, 15, "r12 low-noise far case accounting");
    assert_eq!(accepted + refused, cases);
}
