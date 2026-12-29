#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    clippy::items_after_statements,
    clippy::manual_midpoint,
    clippy::needless_pass_by_value,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::uninlined_format_args,
    clippy::similar_names
)]

use std::f64::consts::PI;
use std::ops::RangeInclusive;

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

fn add_noise(signal: &[f64], noise: &[f64]) -> Vec<f64> {
    signal.iter().zip(noise).map(|(a, b)| a + b).collect()
}

fn add_localized(signal: &[f64], noise: &[f64], range: RangeInclusive<usize>) -> Vec<f64> {
    let mut out = signal.to_vec();
    for index in range {
        if index < out.len() {
            out[index] += noise[index];
        }
    }
    out
}

fn add_masked(signal: &[f64], noise: &[f64], mask: impl Fn(usize) -> bool) -> Vec<f64> {
    let mut out = signal.to_vec();
    for (index, slot) in out.iter_mut().enumerate() {
        if mask(index) {
            *slot += noise[index];
        }
    }
    out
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

struct DeltaSpec {
    len: usize,
    ref_index: usize,
    primary: f64,
    secondary: Option<(f64, f64)>,
}

fn delta_signal(spec: &DeltaSpec) -> Vec<f64> {
    let mut speaker = sinc_atom(spec.len, spec.primary);
    if let Some((offset, amplitude)) = spec.secondary {
        for (slot, value) in speaker
            .iter_mut()
            .zip(sinc_atom(spec.len, spec.primary + offset))
        {
            *slot += amplitude * value;
        }
    }
    speaker
}

fn delta_input(_spec: &DeltaSpec, reference: Vec<f64>, speaker: Vec<f64>) -> AutoTaInput {
    impulse_input(reference, speaker)
}

fn delta_clean_reference(spec: &DeltaSpec) -> Vec<f64> {
    delta_trace(spec.len, spec.ref_index, 1.0)
}

struct SmoothSpec {
    len: usize,
    pulse_sigma: f64,
    ref_center: f64,
    primary: f64,
    secondary: Option<(f64, f64)>,
}

fn smooth_reference(spec: &SmoothSpec) -> Vec<f64> {
    gaussian_pulse(spec.len, spec.ref_center, spec.pulse_sigma, 1.0)
}

fn smooth_signal(spec: &SmoothSpec) -> Vec<f64> {
    let mut speaker = gaussian_pulse(spec.len, spec.primary, spec.pulse_sigma, 1.0);
    if let Some((offset, amplitude)) = spec.secondary {
        let secondary =
            gaussian_pulse(spec.len, spec.primary + offset, spec.pulse_sigma, amplitude);
        for (slot, value) in speaker.iter_mut().zip(secondary) {
            *slot += value;
        }
    }
    speaker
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
fn assert_refused_ambiguous_below_gate(input: &AutoTaInput, label: &str) -> (f64, bool) {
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
            (pslr, (pslr - CLAMPED_GATE_DB).abs() <= 1.0e-12)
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

    fn assert_no_proposals(&self, label: &str) {
        assert_eq!(
            self.proposals, 0,
            "{label}: expected 0 proposals, got {}",
            self.proposals
        );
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

fn r1_exact_cases() -> Vec<(String, AutoTaInput)> {
    let mut cases = Vec::new();
    // 1. Smooth len64 sigma2, speaker Gaussian(19.5)+0.51*Gaussian(19.51),
    // localized speaker indices 10..=32.
    let spec = SmoothSpec {
        len: 64,
        pulse_sigma: 2.0,
        ref_center: 32.0,
        primary: 19.5,
        secondary: Some((0.01, 0.51)),
    };
    let reference = smooth_reference(&spec);
    let speaker = smooth_signal(&spec);
    for &(kind, level, seed) in &[
        (NoiseKind::Uniform, 1.0e-6_f64, 1_u64),
        (NoiseKind::Uniform, 1.0e-5, 1),
        (NoiseKind::Gauss, 1.0e-5, 1),
    ] {
        let noise = noise_for(kind, spec.len, seed, level);
        let label = format!(
            "r13 R1 smooth len64 spk localized {} {level}",
            match kind {
                NoiseKind::Gauss => "gauss",
                NoiseKind::Uniform => "uniform",
            }
        );
        cases.push((
            label,
            impulse_input(reference.clone(), add_localized(&speaker, &noise, 10..=32)),
        ));
    }
    // 2. Reference-localized indices 16..=48.
    for &(kind, level, seed) in &[
        (NoiseKind::Uniform, 1.0e-6_f64, 1_u64),
        (NoiseKind::Gauss, 1.0e-6, 1),
        (NoiseKind::Uniform, 1.0e-5, 1),
    ] {
        let noise = noise_for(kind, spec.len, seed, level);
        let label = format!(
            "r13 R1 smooth len64 ref localized {} {level}",
            match kind {
                NoiseKind::Gauss => "gauss",
                NoiseKind::Uniform => "uniform",
            }
        );
        cases.push((
            label,
            impulse_input(add_localized(&reference, &noise, 16..=48), speaker.clone()),
        ));
    }
    // 3. Smooth len100 sigma1.5, primary 30.97 + 0.51 at 31.07 (sep .01),
    // localized speaker 24..=38; plus sep .004 A .6.
    for &(secondary, amp_label) in &[
        (Some((0.01, 0.51_f64)), "sep.01 A.51"),
        (Some((0.004, 0.6)), "sep.004 A.6"),
    ] {
        let spec = SmoothSpec {
            len: 100,
            pulse_sigma: 1.5,
            ref_center: 50.0,
            primary: 30.97,
            secondary,
        };
        let reference = smooth_reference(&spec);
        let speaker = smooth_signal(&spec);
        for &(kind, level, seed) in &[
            (NoiseKind::Uniform, 1.0e-6_f64, 1_u64),
            (NoiseKind::Uniform, 1.0e-5, 1),
            (NoiseKind::Gauss, 1.0e-5, 1),
        ] {
            let noise = noise_for(kind, spec.len, seed, level);
            let label = format!(
                "r13 R1 smooth len100 p30.97 {amp_label} spk localized {} {level}",
                match kind {
                    NoiseKind::Gauss => "gauss",
                    NoiseKind::Uniform => "uniform",
                }
            );
            cases.push((
                label,
                impulse_input(reference.clone(), add_localized(&speaker, &noise, 24..=38)),
            ));
        }
    }
    // 4. Smooth len32 sigma2, primary 9.5 + 0.51 at 9.51, localized 0..=15.
    let spec = SmoothSpec {
        len: 32,
        pulse_sigma: 2.0,
        ref_center: 16.0,
        primary: 9.5,
        secondary: Some((0.01, 0.51)),
    };
    let reference = smooth_reference(&spec);
    let speaker = smooth_signal(&spec);
    let noise = noise_uniform(spec.len, 1, 1.0e-5);
    cases.push((
        "r13 R1 smooth len32 spk localized uniform 1e-5".to_owned(),
        impulse_input(reference.clone(), add_localized(&speaker, &noise, 0..=15)),
    ));
    // 5. Delta len64 speaker sinc(27)+0.51*sinc(27.01), localized 24..=31.
    let spec = DeltaSpec {
        len: 64,
        ref_index: 32,
        primary: 27.0,
        secondary: Some((0.01, 0.51)),
    };
    let reference = delta_clean_reference(&spec);
    let speaker = delta_signal(&spec);
    for &(kind, level) in &[
        (NoiseKind::Uniform, 1.0e-5_f64),
        (NoiseKind::Uniform, 1.0e-6),
        (NoiseKind::Gauss, 1.0e-5),
    ] {
        let noise = noise_for(kind, spec.len, 1, level);
        let label = format!(
            "r13 R1 delta len64 spk localized {} {level}",
            match kind {
                NoiseKind::Gauss => "gauss",
                NoiseKind::Uniform => "uniform",
            }
        );
        cases.push((
            label,
            delta_input(
                &spec,
                reference.clone(),
                add_localized(&speaker, &noise, 24..=31),
            ),
        ));
    }
    // 6. Delta len100 speaker sinc(45)+0.51*sinc(45.01), localized 42..=49.
    let spec = DeltaSpec {
        len: 100,
        ref_index: 50,
        primary: 45.0,
        secondary: Some((0.01, 0.51)),
    };
    let reference = delta_clean_reference(&spec);
    let speaker = delta_signal(&spec);
    for &level in &[1.0e-5_f64, 1.0e-6] {
        let noise = noise_uniform(spec.len, 1, level);
        cases.push((
            format!("r13 R1 delta len100 spk localized uniform {level}"),
            delta_input(
                &spec,
                reference.clone(),
                add_localized(&speaker, &noise, 42..=49),
            ),
        ));
    }
    // 7. Delta edge len32 speaker sinc(0.5)+0.6*sinc(0.502),
    // localized 0..=4 (both uniform and Gaussian).
    let spec = DeltaSpec {
        len: 32,
        ref_index: 16,
        primary: 0.5,
        secondary: Some((0.002, 0.6)),
    };
    let reference = delta_clean_reference(&spec);
    let speaker = delta_signal(&spec);
    for &(kind, level) in &[
        (NoiseKind::Uniform, 1.0e-5_f64),
        (NoiseKind::Uniform, 1.0e-6),
        (NoiseKind::Gauss, 1.0e-5),
    ] {
        let noise = noise_for(kind, spec.len, 1, level);
        let label = format!(
            "r13 R1 delta edge len32 spk localized {} {level}",
            match kind {
                NoiseKind::Gauss => "gauss",
                NoiseKind::Uniform => "uniform",
            }
        );
        cases.push((
            label,
            delta_input(
                &spec,
                reference.clone(),
                add_localized(&speaker, &noise, 0..=4),
            ),
        ));
    }
    // 8. Both-channel localized noise on the smooth len64 geometry.
    for &(kind, level) in &[(NoiseKind::Uniform, 1.0e-5_f64), (NoiseKind::Gauss, 1.0e-6)] {
        let spec = SmoothSpec {
            len: 64,
            pulse_sigma: 2.0,
            ref_center: 32.0,
            primary: 19.5,
            secondary: Some((0.01, 0.51)),
        };
        let reference = smooth_reference(&spec);
        let speaker = smooth_signal(&spec);
        let r_noise = noise_for(kind, spec.len, 3, level);
        let s_noise = noise_for(kind, spec.len, 4, level);
        cases.push((
            format!("r13 R1 smooth len64 both localized {level}"),
            impulse_input(
                add_localized(&reference, &r_noise, 16..=48),
                add_localized(&speaker, &s_noise, 10..=32),
            ),
        ));
    }
    cases
}

#[test]
fn r13_r1_exact_localized_support_noise_repros_refuse_below_gate() {
    let cases = r1_exact_cases();
    let mut clamped = 0usize;
    let mut honest = 0usize;
    for (label, input) in &cases {
        let (pslr, is_clamped) = assert_refused_ambiguous_below_gate(input, label);
        assert!(pslr < GATE_DB && pslr.is_finite());
        if is_clamped {
            clamped += 1;
        } else {
            honest += 1;
        }
    }
    assert_eq!(cases.len(), 23, "r13 R1 exact case accounting");
    assert!(clamped > 0, "expected clamped refusals");
    println!(
        "R13 R1 exact repros: cases={} proposals=0 clamped={clamped} honest={honest}",
        cases.len()
    );
}

#[test]
fn r13_r2_exact_full_trace_small_noise_repros_refuse_below_gate() {
    let mut cases: Vec<(String, AutoTaInput)> = Vec::new();
    // 1. Delta len100 sinc(9.96)+0.51*sinc(9.97), full-trace Gaussian 1e-9 seed 13.
    let spec = DeltaSpec {
        len: 100,
        ref_index: 50,
        primary: 9.96,
        secondary: Some((0.01, 0.51)),
    };
    let reference = delta_clean_reference(&spec);
    let speaker = delta_signal(&spec);
    let noise = noise_gaussian(spec.len, 13, 1.0e-9);
    cases.push((
        "r13 R2 delta len100 sep.01 gauss 1e-9 seed13".to_owned(),
        delta_input(&spec, reference.clone(), add_noise(&speaker, &noise)),
    ));
    // 2. Delta len100 sinc(9.96)+0.6*sinc(9.965), full-trace Gaussian 1e-9 seed 7.
    let spec = DeltaSpec {
        len: 100,
        ref_index: 50,
        primary: 9.96,
        secondary: Some((0.005, 0.6)),
    };
    let reference = delta_clean_reference(&spec);
    let speaker = delta_signal(&spec);
    let noise = noise_gaussian(spec.len, 7, 1.0e-9);
    cases.push((
        "r13 R2 delta len100 sep.005 gauss 1e-9 seed7".to_owned(),
        delta_input(&spec, reference.clone(), add_noise(&speaker, &noise)),
    ));
    // 3. Smooth len100 sigma2, speaker 37.47+0.6@37.474 (sep .004),
    // full-trace uniform speaker 1e-9 seed 7.
    let spec = SmoothSpec {
        len: 100,
        pulse_sigma: 2.0,
        ref_center: 50.0,
        primary: 37.47,
        secondary: Some((0.004, 0.6)),
    };
    let reference = smooth_reference(&spec);
    let speaker = smooth_signal(&spec);
    let noise = noise_uniform(spec.len, 7, 1.0e-9);
    cases.push((
        "r13 R2 smooth len100 sep.004 uniform 1e-9 seed7".to_owned(),
        impulse_input(reference.clone(), add_noise(&speaker, &noise)),
    ));
    // 4. Smooth len64 sigma2, speaker 16.97+0.4@16.99 (sep .02),
    // full-trace Gaussian speaker 1e-9 seed 7.
    let spec = SmoothSpec {
        len: 64,
        pulse_sigma: 2.0,
        ref_center: 32.0,
        primary: 16.97,
        secondary: Some((0.02, 0.4)),
    };
    let reference = smooth_reference(&spec);
    let speaker = smooth_signal(&spec);
    let noise = noise_gaussian(spec.len, 7, 1.0e-9);
    cases.push((
        "r13 R2 smooth len64 sep.02 gauss 1e-9 seed7".to_owned(),
        impulse_input(reference.clone(), add_noise(&speaker, &noise)),
    ));
    // 5. Smooth len100 sigma1.5, speaker 25.97+0.51@25.98 (sep .01),
    // full-trace reference uniform 1e-9 seed 113.
    let spec = SmoothSpec {
        len: 100,
        pulse_sigma: 1.5,
        ref_center: 50.0,
        primary: 25.97,
        secondary: Some((0.01, 0.51)),
    };
    let reference = smooth_reference(&spec);
    let speaker = smooth_signal(&spec);
    let noise = noise_uniform(spec.len, 113, 1.0e-9);
    cases.push((
        "r13 R2 smooth len100 ref uniform 1e-9 seed113".to_owned(),
        impulse_input(add_noise(&reference, &noise), speaker),
    ));

    let mut clamped = 0usize;
    let mut honest = 0usize;
    for (label, input) in &cases {
        let (pslr, is_clamped) = assert_refused_ambiguous_below_gate(input, label);
        assert!(pslr < GATE_DB && pslr.is_finite());
        if is_clamped {
            clamped += 1;
        } else {
            honest += 1;
        }
    }
    assert_eq!(cases.len(), 5, "r13 R2 exact case accounting");
    assert!(clamped > 0, "expected clamped refusals");
    println!(
        "R13 R2 exact repros: cases={} proposals=0 clamped={clamped} honest={honest}",
        cases.len()
    );
}

fn localization_mask(
    pattern: &str,
    len: usize,
    support_center: f64,
    support_radius: f64,
    quiet_center: f64,
) -> Box<dyn Fn(usize) -> bool> {
    let pattern = pattern.to_owned();
    Box::new(move |index: usize| {
        let x = index as f64;
        match pattern.as_str() {
            "full" => true,
            "support" => (x - support_center).abs() <= support_radius,
            "peak" => (x - support_center).abs() <= 4.0,
            "edge" => index < 5 || index + 5 >= len,
            "quiet" => {
                let far_support = (x - support_center).abs() > support_radius
                    && (x - quiet_center).abs() > support_radius;
                far_support && index > 0 && index + 1 < len
            }
            "far" => (x - support_center).abs() > 12.0 && (x - quiet_center).abs() > 12.0,
            _ => false,
        }
    })
}

#[test]
fn r13_localized_noise_pattern_sweep_denies_clean_skip_no_bypass() {
    // Merged above-gate geometries (delta/smooth) across lengths 32-300 with
    // full/support/peak/edge/quiet localized noise on speaker, reference or
    // both, uniform and Gaussian, amplitudes 1e-12..1e-5.
    let amplitudes = [1.0e-12_f64, 1.0e-10, 1.0e-9, 1.0e-8, 1.0e-7, 1.0e-6, 1.0e-5];
    let patterns = ["full", "support", "peak", "edge", "quiet", "far"];
    let mut stats = SweepStats::default();
    let mut delta_cases = 0usize;
    for &len in &[32usize, 64, 100, 300] {
        let spec = DeltaSpec {
            len,
            ref_index: len / 2,
            primary: len as f64 / 4.0 + 0.5,
            secondary: Some((0.01, 0.51)),
        };
        let reference = delta_clean_reference(&spec);
        let speaker = delta_signal(&spec);
        let support_center = spec.primary;
        let ref_center = spec.ref_index as f64;
        for (amplitude, kind, seed) in
            amplitudes
                .iter()
                .enumerate()
                .flat_map(|(a_index, &amplitude)| {
                    [NoiseKind::Uniform, NoiseKind::Gauss]
                        .into_iter()
                        .enumerate()
                        .map(move |(k_index, kind)| {
                            (amplitude, kind, 1_u64 + (a_index * 2 + k_index) as u64)
                        })
                })
        {
            for pattern in patterns {
                if len == 300 && !matches!(pattern, "support" | "peak") {
                    continue;
                }
                let mask_spk = localization_mask(
                    pattern,
                    len,
                    support_center,
                    if pattern == "support" { 6.0 } else { 4.0 },
                    ref_center,
                );
                let mask_ref = localization_mask(
                    pattern,
                    len,
                    support_center,
                    if pattern == "support" { 6.0 } else { 4.0 },
                    ref_center,
                );
                let noise = noise_for(kind, len, seed, amplitude);
                let noise_ref = noise_for(kind, len, seed + 1000, amplitude);
                let modes = ["speaker", "reference", "both"];
                for mode in modes {
                    let r = match mode {
                        "speaker" => reference.clone(),
                        _ => add_masked(&reference, &noise_ref, &mask_ref),
                    };
                    let s = match mode {
                        "reference" => speaker.clone(),
                        _ => add_masked(&speaker, &noise, &mask_spk),
                    };
                    let label = format!(
                        "r13 localization delta len={len} pattern={pattern} mode={mode} amp={amplitude} seed={seed}"
                    );
                    stats.record(&delta_input(&spec, r, s), 0.51, &label);
                    delta_cases += 1;
                }
            }
        }
    }
    // Smooth geometry lengths 32-100 across all patterns/modes/kinds/levels.
    let mut smooth_cases = 0usize;
    for &(len, pulse_sigma, ref_center, primary) in &[
        (32usize, 2.0_f64, 16.0_f64, 9.5_f64),
        (64, 2.0, 32.0, 19.5),
        (100, 1.5, 50.0, 30.97),
    ] {
        let spec = SmoothSpec {
            len,
            pulse_sigma,
            ref_center,
            primary,
            secondary: Some((0.01, 0.51)),
        };
        let reference = smooth_reference(&spec);
        let speaker = smooth_signal(&spec);
        let radius = (3.0 * pulse_sigma).ceil();
        for (amplitude, kind, seed) in
            amplitudes
                .iter()
                .enumerate()
                .flat_map(|(a_index, &amplitude)| {
                    [NoiseKind::Uniform, NoiseKind::Gauss]
                        .into_iter()
                        .enumerate()
                        .map(move |(k_index, kind)| {
                            (amplitude, kind, 1_u64 + (a_index * 2 + k_index) as u64)
                        })
                })
        {
            for pattern in patterns {
                let mask_spk = localization_mask(pattern, len, primary, radius, ref_center);
                let mask_ref = localization_mask(pattern, len, primary, radius, ref_center);
                let noise = noise_for(kind, len, seed, amplitude);
                let noise_ref = noise_for(kind, len, seed + 2000, amplitude);
                for mode in ["speaker", "reference", "both"] {
                    let r = match mode {
                        "speaker" => reference.clone(),
                        _ => add_masked(&reference, &noise_ref, &mask_ref),
                    };
                    let s = match mode {
                        "reference" => speaker.clone(),
                        _ => add_masked(&speaker, &noise, &mask_spk),
                    };
                    let label = format!(
                        "r13 localization smooth len={len} pattern={pattern} mode={mode} amp={amplitude} seed={seed}"
                    );
                    stats.record(&impulse_input(r, s), 0.51, &label);
                    smooth_cases += 1;
                }
            }
        }
    }
    // Both-channel localized support windows at 1e-5/1e-6 across lengths.
    let mut both_cases = 0usize;
    for &len in &[32usize, 64, 100, 128, 256, 300] {
        let spec = SmoothSpec {
            len,
            pulse_sigma: 2.0,
            ref_center: (len / 2) as f64,
            primary: len as f64 / 4.0 + 0.5,
            secondary: Some((0.01, 0.51)),
        };
        let reference = smooth_reference(&spec);
        let speaker = smooth_signal(&spec);
        let lo = (spec.primary - 6.0).max(0.0) as usize;
        let hi = ((spec.primary + 6.0).min(len as f64 - 1.0)) as usize;
        let r_lo = (spec.ref_center - 6.0).max(0.0) as usize;
        let r_hi = ((spec.ref_center + 6.0).min(len as f64 - 1.0)) as usize;
        for &(kind, level) in &[(NoiseKind::Uniform, 1.0e-5_f64), (NoiseKind::Gauss, 1.0e-6)] {
            let r_noise = noise_for(kind, len, 5, level);
            let s_noise = noise_for(kind, len, 6, level);
            let label = format!(
                "r13 localized both smooth len={len} {level} kind={}",
                match kind {
                    NoiseKind::Gauss => "gauss",
                    NoiseKind::Uniform => "uniform",
                }
            );
            stats.record(
                &impulse_input(
                    add_localized(&reference, &r_noise, r_lo..=r_hi),
                    add_localized(&speaker, &s_noise, lo..=hi),
                ),
                0.51,
                &label,
            );
            both_cases += 1;
        }
    }
    stats.assert_no_proposals("r13 localized noise sweep");
    assert!(delta_cases > 500, "delta localized cases={delta_cases}");
    assert!(smooth_cases > 300, "smooth localized cases={smooth_cases}");
    assert_eq!(both_cases, 12, "both localized accounting");
    println!(
        "R13 localized sweep: cases={} delta={} smooth={} both={} proposals={} clamped={} honest={}",
        stats.cases,
        delta_cases,
        smooth_cases,
        both_cases,
        stats.proposals,
        stats.clamped_refusals,
        stats.honest_refusals
    );
}

#[test]
fn r13_full_trace_small_noise_merged_sweep_no_bypass() {
    let seps = [0.002_f64, 0.004, 0.005, 0.01, 0.02];
    let amplitudes = [0.51_f64, 0.6];
    let levels = [1.0e-9_f64, 1.0e-8, 1.0e-7];
    let mut stats = SweepStats::default();
    let mut delta_cases = 0usize;
    for &len in &[64usize, 100] {
        for &sep in &seps {
            for &amplitude in &amplitudes {
                let spec = DeltaSpec {
                    len,
                    ref_index: len / 2,
                    primary: 9.96,
                    secondary: Some((sep, amplitude)),
                };
                let reference = delta_clean_reference(&spec);
                let speaker = delta_signal(&spec);
                for &level in &levels {
                    for (k_index, kind) in [NoiseKind::Uniform, NoiseKind::Gauss]
                        .into_iter()
                        .enumerate()
                    {
                        let seed = 7_u64 + (k_index as u64) * 6 + ((sep * 1000.0) as u64 % 5);
                        let noise = noise_for(kind, len, seed, level);
                        let noise_ref = noise_for(kind, len, seed + 500, level);
                        for mode in ["speaker", "reference", "both"] {
                            let r = match mode {
                                "speaker" => reference.clone(),
                                _ => add_noise(&reference, &noise_ref),
                            };
                            let s = match mode {
                                "reference" => speaker.clone(),
                                _ => add_noise(&speaker, &noise),
                            };
                            let label = format!(
                                "r13 full-trace delta len={len} sep={sep} A={amplitude} level={level} kind={} mode={mode}",
                                match kind {
                                    NoiseKind::Gauss => "gauss",
                                    NoiseKind::Uniform => "uniform",
                                }
                            );
                            stats.record(&delta_input(&spec, r, s), amplitude, &label);
                            delta_cases += 1;
                        }
                    }
                }
            }
        }
    }
    let mut smooth_cases = 0usize;
    for &(len, pulse_sigma, ref_center, primary) in &[
        (64usize, 2.0_f64, 32.0_f64, 16.97_f64),
        (100, 2.0, 50.0, 37.47),
        (100, 1.5, 50.0, 30.97),
    ] {
        let _ = primary;
        for &sep in &seps {
            for &amplitude in &amplitudes {
                let spec = SmoothSpec {
                    len,
                    pulse_sigma,
                    ref_center,
                    primary,
                    secondary: Some((sep, amplitude)),
                };
                let reference = smooth_reference(&spec);
                let speaker = smooth_signal(&spec);
                for &level in &levels {
                    for (k_index, kind) in [NoiseKind::Uniform, NoiseKind::Gauss]
                        .into_iter()
                        .enumerate()
                    {
                        let seed = 11_u64 + (k_index as u64) * 4 + ((sep * 1000.0) as u64 % 3);
                        let noise = noise_for(kind, len, seed, level);
                        let noise_ref = noise_for(kind, len, seed + 700, level);
                        for mode in ["speaker", "reference", "both"] {
                            let r = match mode {
                                "speaker" => reference.clone(),
                                _ => add_noise(&reference, &noise_ref),
                            };
                            let s = match mode {
                                "reference" => speaker.clone(),
                                _ => add_noise(&speaker, &noise),
                            };
                            let label = format!(
                                "r13 full-trace smooth len={len} ps={pulse_sigma} sep={sep} A={amplitude} level={level} kind={} mode={mode}",
                                match kind {
                                    NoiseKind::Gauss => "gauss",
                                    NoiseKind::Uniform => "uniform",
                                }
                            );
                            stats.record(&impulse_input(r, s), amplitude, &label);
                            smooth_cases += 1;
                        }
                    }
                }
            }
        }
    }
    stats.assert_no_proposals("r13 full-trace small-noise sweep");
    assert_eq!(
        delta_cases,
        2 * 5 * 2 * 3 * 2 * 3,
        "delta full-trace accounting"
    );
    assert_eq!(
        smooth_cases,
        3 * 5 * 2 * 3 * 2 * 3,
        "smooth full-trace accounting"
    );
    println!(
        "R13 full-trace sweep: cases={} delta={} smooth={} proposals={} clamped={} honest={}",
        stats.cases,
        delta_cases,
        smooth_cases,
        stats.proposals,
        stats.clamped_refusals,
        stats.honest_refusals
    );
}

fn clean_exact_control_outcomes() -> Vec<(&'static str, AutoTaResult)> {
    let mut outcomes = Vec::new();
    outcomes.push((
        "clean delta integer single",
        estimate_auto_time_alignment(&impulse_input(
            delta_trace(100, 50, 1.0),
            delta_trace(100, 45, 1.0),
        )),
    ));
    outcomes.push((
        "clean fractional delta single",
        estimate_auto_time_alignment(&impulse_input(
            delta_trace(100, 50, 1.0),
            sinc_atom(100, 0.5),
        )),
    ));
    let mut clean_delta_far_speaker = delta_trace(100, 45, 1.0);
    clean_delta_far_speaker[5] = 0.4;
    outcomes.push((
        "clean delta far multi",
        estimate_auto_time_alignment(&impulse_input(
            delta_trace(100, 50, 1.0),
            clean_delta_far_speaker,
        )),
    ));
    outcomes.push((
        "clean smooth integer single",
        estimate_auto_time_alignment(&impulse_input(
            gaussian_pulse(64, 32.0, 1.5, 1.0),
            gaussian_pulse(64, 27.0, 1.5, 1.0),
        )),
    ));
    let mut clean_smooth_far_speaker = gaussian_pulse(300, 145.0, 0.8, 1.0);
    for (slot, value) in clean_smooth_far_speaker
        .iter_mut()
        .zip(gaussian_pulse(300, 105.0, 0.8, 0.4))
    {
        *slot += value;
    }
    outcomes.push((
        "clean smooth integer far multi",
        estimate_auto_time_alignment(&impulse_input(
            gaussian_pulse(300, 150.0, 0.8, 1.0),
            clean_smooth_far_speaker,
        )),
    ));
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
    outcomes.push((
        "clean measurement single",
        estimate_auto_time_alignment(&measurement_input(
            block.clone(),
            reference_output.clone(),
            primary,
        )),
    ));
    outcomes.push((
        "clean measurement below-gate multi",
        estimate_auto_time_alignment(&measurement_input(block, reference_output, below)),
    ));
    outcomes
}

#[test]
fn r13_clean_exact_controls_accepted_and_non_exact_clean_controls_fail_closed() {
    let outcomes = clean_exact_control_outcomes();
    for (label, result) in &outcomes {
        match result {
            AutoTaResult::Proposal(proposal) => {
                let repeat = speaker_repeat(proposal);
                assert!(repeat.lag_samples.is_finite(), "{label}: non-finite lag");
                if let Some(pslr) = repeat.peak_to_sidelobe_ratio_db {
                    assert!(
                        pslr.is_finite() && pslr >= GATE_DB,
                        "{label}: invalid PSLR {pslr:?}"
                    );
                }
                assert!(
                    proposal
                        .channel(SPK)
                        .expect("SPK")
                        .ambiguity_diagnostics
                        .as_ref()
                        .expect("ambiguity")
                        .conclusive,
                    "{label}: exact clean control inconclusive"
                );
            }
            AutoTaResult::Refused(refusal) => {
                panic!("{label}: exact clean control refused: {refusal}")
            }
        }
    }
    // Verify preserved exact lag/PSLR contracts.
    match &outcomes[0].1 {
        AutoTaResult::Proposal(p) => {
            assert!((speaker_repeat(p).lag_samples - 5.0).abs() <= 1.0e-6);
        }
        AutoTaResult::Refused(_) => unreachable!(),
    }
    match &outcomes[1].1 {
        AutoTaResult::Proposal(p) => {
            assert!((speaker_repeat(p).lag_samples - 49.5).abs() <= 0.05);
        }
        AutoTaResult::Refused(_) => unreachable!(),
    }
    match &outcomes[2].1 {
        AutoTaResult::Proposal(p) => {
            let pslr = speaker_repeat(p)
                .peak_to_sidelobe_ratio_db
                .expect("clean delta far PSLR");
            assert!((pslr - 7.958_8).abs() <= 0.5, "clean delta far PSLR {pslr}");
        }
        AutoTaResult::Refused(_) => unreachable!(),
    }
    match &outcomes[4].1 {
        AutoTaResult::Proposal(p) => {
            let pslr = speaker_repeat(p)
                .peak_to_sidelobe_ratio_db
                .expect("clean smooth far PSLR");
            assert!(
                (pslr - 7.958_8).abs() <= 0.5,
                "clean smooth far PSLR {pslr}"
            );
        }
        AutoTaResult::Refused(_) => unreachable!(),
    }
    match &outcomes[6].1 {
        AutoTaResult::Proposal(p) => {
            let pslr = speaker_repeat(p)
                .peak_to_sidelobe_ratio_db
                .expect("clean measurement below PSLR");
            assert!(
                (pslr - 7.958_8).abs() <= 0.5,
                "clean measurement below PSLR {pslr}"
            );
        }
        AutoTaResult::Refused(_) => unreachable!(),
    }

    // Clean non-exact continuous-shift / merged geometries now fail closed as
    // safe AmbiguousPeak below gate: deterministic mismatch (~1e-6) cannot be
    // certified noise-free against 1e-9 additive noise.
    let mut fail_closed = 0usize;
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
        let _ = assert_refused_ambiguous_below_gate(
            &input,
            &format!("r13 clean smooth fractional len={len} off={offset} fail-closed"),
        );
        fail_closed += 1;
    }
    let clean_merged_delta = delta_input(
        &DeltaSpec {
            len: 64,
            ref_index: 32,
            primary: 27.0,
            secondary: Some((0.01, 0.51)),
        },
        delta_clean_reference(&DeltaSpec {
            len: 64,
            ref_index: 32,
            primary: 27.0,
            secondary: Some((0.01, 0.51)),
        }),
        delta_signal(&DeltaSpec {
            len: 64,
            ref_index: 32,
            primary: 27.0,
            secondary: Some((0.01, 0.51)),
        }),
    );
    let _ = assert_refused_ambiguous_below_gate(&clean_merged_delta, "r13 clean merged delta");
    fail_closed += 1;
    let clean_merged_smooth = impulse_input(
        smooth_reference(&SmoothSpec {
            len: 32,
            pulse_sigma: 2.0,
            ref_center: 16.0,
            primary: 9.5,
            secondary: Some((0.01, 0.51)),
        }),
        smooth_signal(&SmoothSpec {
            len: 32,
            pulse_sigma: 2.0,
            ref_center: 16.0,
            primary: 9.5,
            secondary: Some((0.01, 0.51)),
        }),
    );
    let _ = assert_refused_ambiguous_below_gate(&clean_merged_smooth, "r13 clean merged smooth");
    fail_closed += 1;
    println!(
        "R13 clean controls: exact accepted={} non_exact_fail_closed={fail_closed}",
        outcomes.len()
    );
}

#[test]
fn r13_noise_on_exact_goldens_denies_clean_skip() {
    // Exact clean delta single (integer and fractional) must not take the
    // literal clean-skip legacy PSLR under localized/full noise >=1e-12.
    let len = 100usize;
    let reference = delta_trace(len, 50, 1.0);
    let speaker_int = delta_trace(len, 45, 1.0);
    let speaker_frac = sinc_atom(len, 45.5);
    let clean_int =
        estimate_auto_time_alignment(&impulse_input(reference.clone(), speaker_int.clone()));
    let clean_frac =
        estimate_auto_time_alignment(&impulse_input(reference.clone(), speaker_frac.clone()));
    let clean_int_pslr = match &clean_int {
        AutoTaResult::Proposal(p) => speaker_repeat(p).peak_to_sidelobe_ratio_db,
        AutoTaResult::Refused(r) => panic!("clean integer delta refused: {r}"),
    };
    let clean_frac_pslr = match &clean_frac {
        AutoTaResult::Proposal(p) => speaker_repeat(p).peak_to_sidelobe_ratio_db,
        AutoTaResult::Refused(r) => panic!("clean fractional delta refused: {r}"),
    };
    assert!(clean_int_pslr.is_some());
    assert!(clean_frac_pslr.is_some());

    type IndexMask = Box<dyn Fn(usize) -> bool>;
    let masks: [(&str, IndexMask); 5] = [
        ("full", Box::new(|_| true)),
        ("speaker_support", Box::new(|i| (40..=50).contains(&i))),
        ("peak_window", Box::new(|i| (41..=49).contains(&i))),
        ("edge", Box::new(|i| i < 5 || i + 5 >= 100)),
        (
            "quiet_far",
            Box::new(|i| (0..=20).contains(&i) || (65..100).contains(&i)),
        ),
    ];
    let mut variants = 0usize;
    for &(amplitude, kind, seed) in &[
        (1.0e-12_f64, NoiseKind::Uniform, 3_u64),
        (1.0e-9, NoiseKind::Uniform, 5),
        (1.0e-9, NoiseKind::Gauss, 7),
        (1.0e-6, NoiseKind::Uniform, 9),
        (1.0e-5, NoiseKind::Gauss, 11),
    ] {
        for (mask_name, mask) in &masks {
            for (signal_name, clean_speaker, reference_noise) in
                &[("spk", true, false), ("ref", false, true)]
            {
                let noise = noise_for(kind, len, seed, amplitude);
                let noise_ref = noise_for(kind, len, seed + 50, amplitude);
                let input = if *reference_noise {
                    let reference_mod = add_masked(&reference, &noise_ref, mask);
                    let speaker_mod = if *clean_speaker {
                        speaker_int.clone()
                    } else {
                        speaker_frac.clone()
                    };
                    impulse_input(reference_mod, speaker_mod)
                } else {
                    // Test both signal variants on speaker-noise cases.
                    for (variant_idx, speaker_clean) in [speaker_int.clone(), speaker_frac.clone()]
                        .into_iter()
                        .enumerate()
                    {
                        let speaker_mod = add_masked(&speaker_clean, &noise, mask);
                        let input = impulse_input(reference.clone(), speaker_mod);
                        let label = format!(
                            "r13 exact golden {signal_name} variant={variant_idx} mask={mask_name} amp={amplitude} seed={seed}"
                        );
                        let clean_pslr = if variant_idx == 0 {
                            clean_int_pslr
                        } else {
                            clean_frac_pslr
                        };
                        match estimate_auto_time_alignment(&input) {
                            AutoTaResult::Proposal(proposal) => {
                                let pslr = speaker_repeat(&proposal).peak_to_sidelobe_ratio_db;
                                assert!(
                                    pslr != clean_pslr,
                                    "{label}: noisy input took literal clean skip (pslr={pslr:?})"
                                );
                                if let Some(value) = pslr {
                                    assert!(value.is_finite() && value >= GATE_DB);
                                }
                            }
                            AutoTaResult::Refused(refusal) => {
                                assert_safe_refusal(&refusal, &label);
                                let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                                    panic!("{label}: unexpected refusal {:?}", refusal.reasons)
                                });
                                assert!(pslr.is_finite() && pslr < GATE_DB);
                            }
                        }
                        variants += 1;
                    }
                    continue;
                };
                let label = format!(
                    "r13 exact golden ref-noise {signal_name} mask={mask_name} amp={amplitude} seed={seed}"
                );
                match estimate_auto_time_alignment(&input) {
                    AutoTaResult::Proposal(proposal) => {
                        let pslr = speaker_repeat(&proposal).peak_to_sidelobe_ratio_db;
                        assert!(
                            pslr != clean_int_pslr,
                            "{label}: noisy reference took literal clean skip (pslr={pslr:?})"
                        );
                        if let Some(value) = pslr {
                            assert!(value.is_finite() && value >= GATE_DB);
                        }
                    }
                    AutoTaResult::Refused(refusal) => {
                        assert_safe_refusal(&refusal, &label);
                        let pslr = ambiguous_pslr(&refusal).unwrap_or_else(|| {
                            panic!("{label}: unexpected refusal {:?}", refusal.reasons)
                        });
                        assert!(pslr.is_finite() && pslr < GATE_DB);
                    }
                }
                variants += 1;
            }
        }
    }
    assert!(variants >= 75, "exact-golden noise variants={variants}");
    println!("R13 exact-golden noise denial: variants={variants}");
}
