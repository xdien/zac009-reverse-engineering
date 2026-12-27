#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::excessive_precision,
    clippy::float_cmp,
    clippy::needless_pass_by_value,
    clippy::too_many_lines
)]

use std::f64::consts::PI;

use zac009_analysis::{
    Bandwidth, Complex, MAX_FFT_LENGTH, SignalError, TRANSFER_RESPONSE_CLASSIFICATION,
    TRANSFER_RESPONSE_LABEL, TRANSFER_RESPONSE_NOTE, TransferConfig, TransferFlag,
    estimate_coherence, estimate_transfer_response, peq_band_response_complex,
    peq_band_response_db,
};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

fn rbj_impulse_response(
    center_hz: f64,
    gain_db: f64,
    q: f64,
    sample_rate_hz: f64,
    len: usize,
) -> Vec<f64> {
    let amp = 10.0_f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * center_hz / sample_rate_hz;
    let alpha = w0.sin() / (2.0 * q);
    let b0 = 1.0 + alpha * amp;
    let b1 = -2.0 * w0.cos();
    let b2 = 1.0 - alpha * amp;
    let a0 = 1.0 + alpha / amp;
    let a1 = -2.0 * w0.cos();
    let a2 = 1.0 - alpha / amp;

    let mut out = vec![0.0_f64; len];
    let mut x1 = 0.0_f64;
    let mut x2 = 0.0_f64;
    let mut y1 = 0.0_f64;
    let mut y2 = 0.0_f64;
    for (index, slot) in out.iter_mut().enumerate() {
        let x0 = if index == 0 { 1.0 } else { 0.0 };
        let y0 = (b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
        *slot = y0;
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
    }
    out
}

fn deterministic_noise(len: usize, seed: u64) -> Vec<f64> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let unit = ((state >> 11) as f64) / ((1u64 << 53) as f64);
            unit * 2.0 - 1.0
        })
        .collect()
}

#[test]
fn explicit_fir_delay_response_and_impulse_are_recovered() {
    let len = 128usize;
    let transform_len = 256usize;
    let delay = 10usize;
    let gain = 0.5_f64;
    let mut input = vec![0.0_f64; len];
    input[0] = 1.0;
    let mut output = vec![0.0_f64; len];
    output[delay] = gain;
    let config = TransferConfig {
        fft_length: Some(transform_len),
        relative_regularization: 0.0,
        absolute_regularization: 0.0,
        min_input_rms: 1e-12,
        window: None,
    };
    let response =
        estimate_transfer_response(&input, 48_000.0, &output, 48_000.0, &config).expect("transfer");
    assert_eq!(response.label, TRANSFER_RESPONSE_LABEL);
    assert_eq!(response.classification, TRANSFER_RESPONSE_CLASSIFICATION);
    assert_eq!(response.note, TRANSFER_RESPONSE_NOTE);
    assert!(!response.calibrated_spl);
    assert_eq!(response.sample_rate_hz, 48_000.0);
    assert_eq!(response.input_len, len);
    assert_eq!(response.transform_len, transform_len);
    assert_eq!(response.diagnostics.coherence, None);
    assert_eq!(response.frequencies_hz.len(), transform_len / 2 + 1);
    assert_eq!(response.response.len(), transform_len / 2 + 1);
    assert_eq!(response.impulse_response.len(), transform_len);
    assert_close(response.impulse_response[delay], gain, 1e-12);
    assert_eq!(response.diagnostics.impulse_peak_index, delay);
    assert_close(response.diagnostics.impulse_peak_abs, gain, 1e-12);
    assert!(response.diagnostics.impulse_imag_max_abs < 1e-12);
    for (index, value) in response.impulse_response.iter().enumerate() {
        if index != delay {
            assert_close(*value, 0.0, 1e-12);
        }
    }
    assert!(
        response
            .diagnostics
            .flags
            .contains(&TransferFlag::CircularImpulseResponse)
    );
    assert!(
        !response
            .diagnostics
            .flags
            .contains(&TransferFlag::RegularizationApplied)
    );

    for (bin, value) in response.response.iter().enumerate() {
        let angle = -2.0 * PI * (bin as f64) * (delay as f64) / (transform_len as f64);
        assert_close(value.re, gain * angle.cos(), 1e-12);
        assert_close(value.im, gain * angle.sin(), 1e-12);
        assert_close(response.magnitude[bin], gain, 1e-12);
        assert_close(response.magnitude_db[bin], 20.0 * gain.log10(), 1e-12);
        assert_close(response.phase_rad[bin], value.arg(), 1e-12);
    }
}

#[test]
fn rbj_band_impulse_response_matches_nominal_model() {
    let len = 1024usize;
    let sample_rate = 48_000.0_f64;
    let center = 1_000.0;
    let gain = 6.0;
    let q = 2.0;
    let impulse_response = rbj_impulse_response(center, gain, q, sample_rate, len);
    let mut input = vec![0.0_f64; len];
    input[0] = 1.0;
    let config = TransferConfig {
        fft_length: Some(2048),
        relative_regularization: 1e-9,
        absolute_regularization: 0.0,
        min_input_rms: 1e-12,
        window: None,
    };
    let response =
        estimate_transfer_response(&input, sample_rate, &impulse_response, sample_rate, &config)
            .expect("rbj transfer");
    assert_eq!(response.transform_len, 2048);
    assert_eq!(response.diagnostics.impulse_peak_index, 0);
    assert_close(response.impulse_response[0], impulse_response[0], 1e-5);

    let mut max_db_error = 0.0_f64;
    let mut max_phase_error = 0.0_f64;
    for bin in 1..response.frequencies_hz.len() - 1 {
        let frequency = response.frequencies_hz[bin];
        let expected_db =
            peq_band_response_db(frequency, center, gain, Bandwidth::Q(q), sample_rate)
                .expect("nominal dB");
        let expected_complex =
            peq_band_response_complex(frequency, center, gain, Bandwidth::Q(q), sample_rate)
                .expect("nominal complex");
        let db_error = (response.magnitude_db[bin] - expected_db).abs();
        max_db_error = max_db_error.max(db_error);
        let phase_error =
            (response.response[bin] - expected_complex).abs() / expected_complex.abs().max(1e-12);
        max_phase_error = max_phase_error.max(phase_error);
    }
    assert!(max_db_error < 0.01, "max dB error {max_db_error} too large");
    assert!(
        max_phase_error < 0.01,
        "max complex error {max_phase_error} too large"
    );
}

#[test]
fn silent_or_low_energy_input_is_rejected_and_output_silence_is_flagged() {
    let input = vec![0.0_f64; 16];
    let output = deterministic_noise(16, 1);
    let error = estimate_transfer_response(
        &input,
        48_000.0,
        &output,
        48_000.0,
        &TransferConfig::default(),
    )
    .expect_err("silent input must fail");
    match error {
        SignalError::LowInputEnergy {
            input_rms,
            threshold,
        } => {
            assert_eq!(input_rms, 0.0);
            assert_eq!(threshold, 1e-9);
        }
        other => panic!("unexpected error: {other:?}"),
    }

    let quiet = vec![1e-12_f64; 16];
    assert!(matches!(
        estimate_transfer_response(
            &quiet,
            48_000.0,
            &quiet,
            48_000.0,
            &TransferConfig::default()
        ),
        Err(SignalError::LowInputEnergy { .. })
    ));
    let zero_threshold = TransferConfig {
        min_input_rms: 0.0,
        ..TransferConfig::default()
    };
    assert!(matches!(
        estimate_transfer_response(&input, 48_000.0, &output, 48_000.0, &zero_threshold),
        Err(SignalError::LowInputEnergy { .. })
    ));

    let input = deterministic_noise(64, 42);
    let silent_output = vec![0.0_f64; 64];
    let response = estimate_transfer_response(
        &input,
        48_000.0,
        &silent_output,
        48_000.0,
        &TransferConfig::default(),
    )
    .expect("silent output is flagged, not an error");
    assert_eq!(response.diagnostics.output_rms, 0.0);
    assert!(response.diagnostics.output_low_energy);
    assert!(
        response
            .diagnostics
            .flags
            .contains(&TransferFlag::OutputLowEnergy)
    );
    assert_eq!(response.diagnostics.coherence, None);
    assert!(response.magnitude.iter().all(|value| *value == 0.0));
    assert!(
        response
            .magnitude_db
            .iter()
            .all(|value| *value == f64::NEG_INFINITY)
    );
    assert!(response.impulse_response.iter().all(|value| *value == 0.0));
    assert!(response.diagnostics.regularization_lambda > 0.0);
    assert!(
        response
            .diagnostics
            .flags
            .contains(&TransferFlag::RegularizationApplied)
    );
}

#[test]
fn zero_denominator_bins_do_not_blow_up() {
    let input = [1.0, -1.0, 0.0, 0.0];
    let output = [1.0, -1.0, 0.0, 0.0];
    let config = TransferConfig {
        fft_length: Some(4),
        relative_regularization: 0.0,
        absolute_regularization: 0.0,
        min_input_rms: 0.1,
        window: None,
    };
    let response =
        estimate_transfer_response(&input, 48_000.0, &output, 48_000.0, &config).expect("transfer");
    assert!(response.diagnostics.zero_input_bins > 0);
    assert_eq!(
        response.diagnostics.zero_denominator_bins,
        response.diagnostics.zero_input_bins
    );
    assert!(
        response
            .diagnostics
            .flags
            .contains(&TransferFlag::ZeroDenominatorBins)
    );
    assert!(
        response
            .diagnostics
            .flags
            .contains(&TransferFlag::ZeroInputBins)
    );
    assert!(response.response.iter().all(|value| value.is_finite()));
    assert!(
        response
            .impulse_response
            .iter()
            .all(|value| value.is_finite())
    );
    for (bin, value) in response.response.iter().enumerate() {
        let expected = {
            // X[k] = 0 bins are forced to zero; other bins have Y == X so H = 1.
            let mut probe = vec![Complex::zero(); 4];
            for (n, x) in input.iter().enumerate() {
                probe[n] = Complex::new(*x, 0.0);
            }
            let spectrum = zac009_analysis::fft_radix2(&probe).expect("probe FFT");
            if spectrum[bin].norm_sqr() == 0.0 {
                Complex::zero()
            } else {
                Complex::one()
            }
        };
        assert_close(value.re, expected.re, 1e-12);
        assert_close(value.im, expected.im, 1e-12);
    }
}

#[test]
fn regularization_is_configurable_and_diagnosed() {
    let input = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let base = TransferConfig {
        fft_length: Some(8),
        relative_regularization: 0.0,
        absolute_regularization: 0.0,
        min_input_rms: 0.0,
        window: None,
    };
    let unregularized =
        estimate_transfer_response(&input, 48_000.0, &input, 48_000.0, &base).expect("base");
    assert_eq!(unregularized.diagnostics.regularization_lambda, 0.0);
    assert_eq!(unregularized.diagnostics.max_input_power, 1.0);
    assert_file_close(&unregularized.magnitude, 1.0);

    let absolute = TransferConfig {
        absolute_regularization: 1.0,
        ..base.clone()
    };
    let regularized = estimate_transfer_response(&input, 48_000.0, &input, 48_000.0, &absolute)
        .expect("absolute reg");
    assert_close(regularized.diagnostics.regularization_lambda, 1.0, 1e-15);
    assert_eq!(regularized.diagnostics.regularized_bins, 8);
    assert!(
        regularized
            .diagnostics
            .flags
            .contains(&TransferFlag::RegularizationApplied)
    );
    assert!(
        regularized
            .diagnostics
            .flags
            .contains(&TransferFlag::RegularizedBins)
    );
    assert_file_close(&regularized.magnitude, 0.5);

    let relative = TransferConfig {
        relative_regularization: 1.0 / 3.0,
        ..base
    };
    let rel = estimate_transfer_response(&input, 48_000.0, &input, 48_000.0, &relative)
        .expect("relative reg");
    assert_close(rel.diagnostics.regularization_lambda, 1.0 / 3.0, 1e-15);
    assert_eq!(rel.diagnostics.regularized_bins, 0);
    assert!(
        rel.diagnostics
            .flags
            .contains(&TransferFlag::RegularizationApplied)
    );
    assert!(
        !rel.diagnostics
            .flags
            .contains(&TransferFlag::RegularizedBins)
    );
    assert_file_close(&rel.magnitude, 0.75);
}

fn assert_file_close(values: &[f64], expected: f64) {
    for value in values {
        assert_close(*value, expected, 1e-12);
    }
}

#[test]
fn default_transform_length_and_optional_window() {
    let input = deterministic_noise(100, 7);
    let output = deterministic_noise(100, 8);
    let response = estimate_transfer_response(
        &input,
        48_000.0,
        &output,
        48_000.0,
        &TransferConfig {
            min_input_rms: 1e-6,
            ..TransferConfig::default()
        },
    )
    .expect("default transform");
    assert_eq!(response.input_len, 100);
    assert_eq!(response.transform_len, 256);
    assert!(
        !response
            .diagnostics
            .flags
            .contains(&TransferFlag::WindowApplied)
    );

    let windowed = estimate_transfer_response(
        &input,
        48_000.0,
        &output,
        48_000.0,
        &TransferConfig {
            window: Some(zac009_analysis::WindowKind::Hann),
            min_input_rms: 1e-6,
            ..TransferConfig::default()
        },
    )
    .expect("windowed");
    assert!(
        windowed
            .diagnostics
            .flags
            .contains(&TransferFlag::WindowApplied)
    );
    assert!(windowed.response.iter().all(|value| value.is_finite()));
}

#[test]
fn transfer_validates_lengths_rates_samples_and_config() {
    let signal = deterministic_noise(8, 3);
    let low = [1.0, 2.0, 3.0];
    let config = TransferConfig::default();

    assert_eq!(
        estimate_transfer_response(&[], 48_000.0, &[], 48_000.0, &config),
        Err(SignalError::EmptyInput)
    );
    assert_eq!(
        estimate_transfer_response(&signal, 48_000.0, &low, 48_000.0, &config),
        Err(SignalError::LengthMismatch { left: 8, right: 3 })
    );
    assert_eq!(
        estimate_transfer_response(&signal, 48_000.0, &signal, 44_100.0, &config),
        Err(SignalError::SampleRateMismatch {
            input_hz: 48_000.0,
            output_hz: 44_100.0
        })
    );
    assert_eq!(
        estimate_transfer_response(&signal, 0.0, &signal, 0.0, &config),
        Err(SignalError::InvalidSampleRate {
            field: "input_sample_rate_hz"
        })
    );
    assert_eq!(
        estimate_transfer_response(&signal, 48_000.0, &signal, f64::NAN, &config),
        Err(SignalError::InvalidSampleRate {
            field: "output_sample_rate_hz"
        })
    );
    let mut bad_input = signal.clone();
    bad_input[2] = f64::NAN;
    assert_eq!(
        estimate_transfer_response(&bad_input, 48_000.0, &signal, 48_000.0, &config),
        Err(SignalError::NonFiniteInput {
            field: "input",
            index: 2
        })
    );
    let mut bad_output = signal.clone();
    bad_output[5] = f64::INFINITY;
    assert_eq!(
        estimate_transfer_response(&signal, 48_000.0, &bad_output, 48_000.0, &config),
        Err(SignalError::NonFiniteInput {
            field: "output",
            index: 5
        })
    );

    for (config, field) in [
        (
            TransferConfig {
                relative_regularization: -1.0,
                ..TransferConfig::default()
            },
            "relative_regularization",
        ),
        (
            TransferConfig {
                relative_regularization: f64::NAN,
                ..TransferConfig::default()
            },
            "relative_regularization",
        ),
        (
            TransferConfig {
                absolute_regularization: -0.1,
                ..TransferConfig::default()
            },
            "absolute_regularization",
        ),
        (
            TransferConfig {
                min_input_rms: -1.0,
                ..TransferConfig::default()
            },
            "min_input_rms",
        ),
        (
            TransferConfig {
                min_input_rms: f64::INFINITY,
                ..TransferConfig::default()
            },
            "min_input_rms",
        ),
    ] {
        assert_eq!(
            estimate_transfer_response(&signal, 48_000.0, &signal, 48_000.0, &config),
            Err(SignalError::InvalidConfig { field })
        );
    }

    assert_eq!(
        estimate_transfer_response(
            &signal,
            48_000.0,
            &signal,
            48_000.0,
            &TransferConfig {
                fft_length: Some(4),
                ..TransferConfig::default()
            }
        ),
        Err(SignalError::InvalidTransformLength {
            requested: 4,
            minimum: 8
        })
    );
    assert_eq!(
        estimate_transfer_response(
            &signal,
            48_000.0,
            &signal,
            48_000.0,
            &TransferConfig {
                fft_length: Some(12),
                ..TransferConfig::default()
            }
        ),
        Err(SignalError::NotPowerOfTwo {
            field: "fft_length",
            len: 12
        })
    );
    assert_eq!(
        estimate_transfer_response(
            &signal,
            48_000.0,
            &signal,
            48_000.0,
            &TransferConfig {
                fft_length: Some(MAX_FFT_LENGTH * 2),
                ..TransferConfig::default()
            }
        ),
        Err(SignalError::BufferTooLarge {
            field: "fft_length",
            len: MAX_FFT_LENGTH * 2,
            max: MAX_FFT_LENGTH
        })
    );
}

#[test]
fn coherence_requires_multiple_frames_and_reports_truthfully() {
    let frame_len = 64usize;
    let sample_rate = 48_000.0;
    let frames: Vec<Vec<f64>> = (0..4)
        .map(|frame| {
            (0..frame_len)
                .map(|index| {
                    let x = index as f64;
                    let phase = (frame as f64) * 0.37;
                    (2.0 * PI * 4.0 * x / frame_len as f64 + phase).sin()
                        + 0.5 * (2.0 * PI * 8.0 * x / frame_len as f64).cos()
                })
                .collect()
        })
        .collect();
    let scaled_outputs: Vec<Vec<f64>> = frames
        .iter()
        .map(|frame| frame.iter().map(|value| value * 0.3).collect())
        .collect();
    let input_refs: Vec<&[f64]> = frames.iter().map(Vec::as_slice).collect();
    let output_refs: Vec<&[f64]> = scaled_outputs.iter().map(Vec::as_slice).collect();
    let coherence_config = TransferConfig {
        fft_length: Some(frame_len),
        ..TransferConfig::default()
    };
    let coherence = estimate_coherence(&input_refs, &output_refs, sample_rate, &coherence_config)
        .expect("coherence");
    assert!(!coherence.calibrated_spl);
    assert_eq!(coherence.sample_rate_hz, sample_rate);
    assert_eq!(coherence.frame_count, 4);
    assert_eq!(coherence.transform_len, frame_len);
    assert_eq!(
        coherence.frequencies_hz.len(),
        coherence.magnitude_squared_coherence.len()
    );
    assert!(
        coherence
            .magnitude_squared_coherence
            .iter()
            .all(|value| (0.0..=1.0).contains(value))
    );
    assert!(coherence.magnitude_squared_coherence[4] > 0.999_999);
    assert!(coherence.magnitude_squared_coherence[8] > 0.999_999);
    assert_eq!(coherence.magnitude_squared_coherence[1], 0.0);

    // Output frames carrying disjoint bins from the input yield zero coherence
    // at the input-only bin (no fabricated high-confidence number).
    let disjoint_outputs: Vec<Vec<f64>> = (0..4)
        .map(|frame| {
            let bin = 10.0 + 3.0 * frame as f64;
            (0..frame_len)
                .map(|index| (2.0 * PI * bin * index as f64 / frame_len as f64).sin())
                .collect()
        })
        .collect();
    let disjoint_refs: Vec<&[f64]> = disjoint_outputs.iter().map(Vec::as_slice).collect();
    let disjoint = estimate_coherence(&input_refs, &disjoint_refs, sample_rate, &coherence_config)
        .expect("disjoint coherence");
    assert_eq!(disjoint.magnitude_squared_coherence[4], 0.0);

    // Zero signals map zero denominators to 0.0 without NaN.
    let zeros = vec![0.0_f64; 16];
    let zero_refs = [zeros.as_slice(), zeros.as_slice()];
    let zero_coherence = estimate_coherence(
        &zero_refs,
        &zero_refs,
        sample_rate,
        &TransferConfig::default(),
    )
    .expect("zero coherence");
    assert!(
        zero_coherence
            .magnitude_squared_coherence
            .iter()
            .all(|value| *value == 0.0)
    );

    assert_eq!(
        estimate_coherence(
            &input_refs[..1],
            &output_refs[..1],
            sample_rate,
            &TransferConfig::default()
        ),
        Err(SignalError::InvalidFrameCount { count: 1, min: 2 })
    );
    assert_eq!(
        estimate_coherence(
            &input_refs,
            &output_refs[..3],
            sample_rate,
            &TransferConfig::default()
        ),
        Err(SignalError::LengthMismatch { left: 4, right: 3 })
    );
    let short = [1.0_f64, 2.0];
    let mismatched = [short.as_slice(), short.as_slice()];
    let ok_frames = [&frames[0][..], &frames[1][..]];
    assert_eq!(
        estimate_coherence(
            &ok_frames,
            &mismatched,
            sample_rate,
            &TransferConfig::default()
        ),
        Err(SignalError::FrameLengthMismatch {
            frame: 0,
            expected: frame_len,
            actual: 2
        })
    );
    let empty = [&[][..], &[][..]];
    assert_eq!(
        estimate_coherence(&empty, &empty, sample_rate, &TransferConfig::default()),
        Err(SignalError::EmptyInput)
    );
    let mut bad = frames[0].clone();
    bad[3] = f64::NAN;
    let bad_frames = [bad.as_slice(), frames[1].as_slice()];
    assert_eq!(
        estimate_coherence(
            &bad_frames,
            &bad_frames,
            sample_rate,
            &TransferConfig::default()
        ),
        Err(SignalError::NonFiniteInput {
            field: "input",
            index: 3
        })
    );
    assert_eq!(
        estimate_coherence(&ok_frames, &ok_frames, 0.0, &TransferConfig::default()),
        Err(SignalError::InvalidSampleRate {
            field: "sample_rate_hz"
        })
    );
    assert!(
        estimate_coherence(
            &ok_frames,
            &ok_frames,
            sample_rate,
            &TransferConfig::default()
        )
        .is_ok()
    );
}
