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
    Complex, FftLengthPolicy, MAX_FFT_LENGTH, SignalError, Window, WindowKind, apply_window,
    fft_complex, fft_radix2, fft_real, ifft_radix2, one_sided_spectrum, plan_transform_length,
};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

#[test]
fn fft_impulse_and_known_bin_phase() {
    let n = 8usize;
    let mut impulse = vec![Complex::zero(); n];
    impulse[0] = Complex::one();
    let spectrum = fft_radix2(&impulse).expect("impulse FFT");
    assert!(spectrum.iter().all(|value| *value == Complex::one()));

    let mut delayed = vec![Complex::zero(); n];
    delayed[2] = Complex::one();
    let delayed_spectrum = fft_radix2(&delayed).expect("delayed impulse FFT");
    for (bin, value) in delayed_spectrum.iter().enumerate() {
        let expected = Complex::from_polar(1.0, -2.0 * PI * (bin as f64) * 2.0 / (n as f64));
        assert_close(value.re, expected.re, 1e-12);
        assert_close(value.im, expected.im, 1e-12);
    }

    let single = fft_radix2(&[Complex::new(2.0, -3.0)]).expect("length 1 FFT");
    assert_eq!(single, vec![Complex::new(2.0, -3.0)]);
    let single_roundtrip = ifft_radix2(&single).expect("length 1 IFFT");
    assert_eq!(single_roundtrip, vec![Complex::new(2.0, -3.0)]);
}

#[test]
fn parseval_and_roundtrip_for_radix2() {
    let n = 64usize;
    let input: Vec<Complex> = (0..n)
        .map(|index| {
            let x = index as f64;
            Complex::new(
                (0.1 * x).sin() + 0.03 * x,
                0.4 * (0.23 * x).cos() - 0.01 * x,
            )
        })
        .collect();
    let spectrum = fft_radix2(&input).expect("FFT");
    let time_energy: f64 = input.iter().map(|value| value.norm_sqr()).sum();
    let freq_energy: f64 = spectrum.iter().map(|value| value.norm_sqr()).sum();
    assert_close(freq_energy / (n as f64), time_energy, 1e-9);

    let recovered = ifft_radix2(&spectrum).expect("IFFT");
    for (actual, expected) in recovered.iter().zip(&input) {
        assert_close(actual.re, expected.re, 1e-12);
        assert_close(actual.im, expected.im, 1e-12);
    }
}

#[test]
fn length_policy_pads_or_truncates_explicitly() {
    let samples = [1.0, 2.0, 3.0, 4.0, 5.0];
    let padded = fft_real(&samples, FftLengthPolicy::ZeroPad).expect("zero pad");
    assert_eq!(padded.input_len, 5);
    assert_eq!(padded.transform_len, 8);
    assert_eq!(padded.zero_padded_samples, 3);
    assert_eq!(padded.truncated_samples, 0);
    let mut explicit = [1.0, 2.0, 3.0, 4.0, 5.0, 0.0, 0.0, 0.0]
        .iter()
        .map(|value| Complex::new(*value, 0.0))
        .collect::<Vec<_>>();
    let expected = fft_radix2(&explicit).expect("explicit padded FFT");
    assert_eq!(padded.values, expected);
    assert_close(padded.values[0].re, 15.0, 1e-12);
    explicit.clear();

    let truncated = fft_real(&samples, FftLengthPolicy::Truncate).expect("truncate");
    assert_eq!(truncated.input_len, 5);
    assert_eq!(truncated.transform_len, 4);
    assert_eq!(truncated.zero_padded_samples, 0);
    assert_eq!(truncated.truncated_samples, 1);
    let first_four = fft_real(&samples[..4], FftLengthPolicy::ZeroPad).expect("first four");
    assert_eq!(truncated.values, first_four.values);
    assert_close(truncated.values[0].re, 10.0, 1e-12);

    let one = fft_real(&[7.0], FftLengthPolicy::ZeroPad).expect("single");
    assert_eq!(one.transform_len, 1);
    assert_eq!(one.values, vec![Complex::new(7.0, 0.0)]);
    assert_eq!(
        plan_transform_length(1, FftLengthPolicy::ZeroPad).expect("plan 1"),
        1
    );
    assert_eq!(
        plan_transform_length(5, FftLengthPolicy::ZeroPad).expect("plan 5 pad"),
        8
    );
    assert_eq!(
        plan_transform_length(5, FftLengthPolicy::Truncate).expect("plan 5 truncate"),
        4
    );
    assert_eq!(
        plan_transform_length(MAX_FFT_LENGTH + 1, FftLengthPolicy::ZeroPad),
        Err(SignalError::BufferTooLarge {
            field: "transform_len",
            len: MAX_FFT_LENGTH + 1,
            max: MAX_FFT_LENGTH
        })
    );
}

#[test]
fn fft_rejects_empty_non_power_of_two_and_non_finite_inputs() {
    assert_eq!(fft_radix2(&[]), Err(SignalError::EmptyInput));
    assert_eq!(
        fft_radix2(&[Complex::one(); 3]),
        Err(SignalError::NotPowerOfTwo {
            field: "fft_radix2",
            len: 3
        })
    );
    assert_eq!(
        fft_radix2(&[Complex::new(f64::NAN, 0.0)]),
        Err(SignalError::NonFiniteInput {
            field: "fft_input",
            index: 0
        })
    );
    assert!(ifft_radix2(&[]).is_err());
    assert_eq!(
        ifft_radix2(&[Complex::one(), Complex::new(0.0, f64::INFINITY)]),
        Err(SignalError::NonFiniteInput {
            field: "ifft_input",
            index: 1
        })
    );
    assert_eq!(
        fft_real(&[], FftLengthPolicy::ZeroPad),
        Err(SignalError::EmptyInput)
    );
    assert_eq!(
        fft_real(&[1.0, f64::NAN, 3.0, 4.0, 5.0], FftLengthPolicy::Truncate),
        Err(SignalError::NonFiniteInput {
            field: "fft_real",
            index: 1
        })
    );
    assert_eq!(
        fft_complex(
            &[Complex::one(), Complex::new(f64::NAN, 0.0)],
            FftLengthPolicy::ZeroPad
        ),
        Err(SignalError::NonFiniteInput {
            field: "fft_input",
            index: 1
        })
    );
}

#[test]
fn windows_have_expected_coherent_gain_and_enbw() {
    let rect = Window::new(WindowKind::Rectangular, 16).expect("rect");
    assert!(rect.samples.iter().all(|value| *value == 1.0));
    assert_close(rect.coherent_gain, 1.0, 1e-15);
    assert_close(rect.enbw_bins, 1.0, 1e-15);

    let n = 64usize;
    let hann = Window::new(WindowKind::Hann, n).expect("hann");
    assert_close(hann.coherent_gain, 0.5, 1e-12);
    assert_close(hann.enbw_bins, 1.5, 1e-12);
    assert_close(hann.samples[0], 0.0, 1e-15);
    assert_close(hann.samples[n / 2], 1.0, 1e-15);
    assert_close(hann.enbw_hz(48_000.0), 1.5 * 48_000.0 / 64.0, 1e-9);

    let hamming = Window::new(WindowKind::Hamming, n).expect("hamming");
    assert_close(hamming.coherent_gain, 0.54, 1e-12);
    assert!(hamming.enbw_bins > 1.3 && hamming.enbw_bins < 1.4);

    let bh = Window::new(WindowKind::BlackmanHarris, n).expect("blackman-harris");
    assert_close(bh.coherent_gain, 0.35875, 1e-12);
    assert!(bh.enbw_bins > 1.9 && bh.enbw_bins < 2.1);
    assert_close(bh.samples[0], 0.00006, 1e-12);
    assert_close(bh.samples[n / 2], 1.0, 1e-12);

    let single = Window::new(WindowKind::Hann, 1).expect("single");
    assert_eq!(single.samples, vec![1.0]);
    assert_eq!(single.coherent_gain, 1.0);
    assert_eq!(single.enbw_bins, 1.0);
    assert_eq!(
        Window::new(WindowKind::Hann, 0),
        Err(SignalError::EmptyInput)
    );
    assert!(matches!(
        Window::new(WindowKind::Hann, MAX_FFT_LENGTH + 1),
        Err(SignalError::BufferTooLarge { .. })
    ));

    let applied = apply_window(&[1.0; 4], WindowKind::Hann).expect("apply");
    let expected = Window::new(WindowKind::Hann, 4).expect("window 4");
    assert_eq!(applied, expected.samples);
    assert_eq!(
        apply_window(&[], WindowKind::Rectangular),
        Err(SignalError::EmptyInput)
    );
    assert_eq!(
        hann.apply(&[1.0; 3]),
        Err(SignalError::LengthMismatch { left: 3, right: n })
    );
    assert_eq!(
        Window::new(WindowKind::Hann, 4)
            .expect("w4")
            .apply(&[1.0, f64::NAN, 1.0, 1.0]),
        Err(SignalError::NonFiniteInput {
            field: "samples",
            index: 1
        })
    );
}

#[test]
fn spectrum_recovers_known_tone_dc_and_silence() {
    let n = 64usize;
    let fs = 6_400.0;
    let bin = 8usize;
    let amplitude = 0.25;
    let samples: Vec<f64> = (0..n)
        .map(|index| amplitude * (2.0 * PI * (bin as f64) * (index as f64) / (n as f64)).sin())
        .collect();

    for kind in [
        WindowKind::Rectangular,
        WindowKind::Hann,
        WindowKind::Hamming,
        WindowKind::BlackmanHarris,
    ] {
        let spectrum =
            one_sided_spectrum(&samples, fs, kind, FftLengthPolicy::ZeroPad).expect("spectrum");
        assert_eq!(spectrum.sample_count, n);
        assert_eq!(spectrum.transform_len, n);
        assert_eq!(spectrum.frequencies_hz.len(), n / 2 + 1);
        assert_eq!(spectrum.window, kind);
        assert_close(
            spectrum.frequencies_hz[bin],
            fs * bin as f64 / n as f64,
            1e-12,
        );
        assert_close(spectrum.magnitudes[bin], amplitude, 2e-3);
        assert_close(spectrum.magnitude_db[bin], 20.0 * amplitude.log10(), 0.05);
    }

    let dc = one_sided_spectrum(
        &vec![0.5; n],
        fs,
        WindowKind::Rectangular,
        FftLengthPolicy::ZeroPad,
    )
    .expect("dc spectrum");
    assert_close(dc.magnitudes[0], 0.5, 1e-12);
    assert_close(dc.magnitude_db[0], 20.0 * 0.5_f64.log10(), 1e-12);
    assert!(dc.magnitudes[1..].iter().all(|value| *value < 1e-12));

    let silence = one_sided_spectrum(
        &vec![0.0; 32],
        fs,
        WindowKind::Hann,
        FftLengthPolicy::ZeroPad,
    )
    .expect("silence spectrum");
    assert!(silence.magnitudes.iter().all(|value| *value == 0.0));
    assert!(
        silence
            .magnitude_db
            .iter()
            .all(|value| *value == f64::NEG_INFINITY)
    );
    assert_close(silence.window_coherent_gain, 0.5, 1e-12);
    assert_close(silence.window_enbw_bins, 1.5, 1e-12);

    let padded = one_sided_spectrum(
        &[1.0, 2.0, 3.0, 4.0, 5.0],
        48.0,
        WindowKind::Rectangular,
        FftLengthPolicy::ZeroPad,
    )
    .expect("padded spectrum");
    assert_eq!(padded.sample_count, 5);
    assert_eq!(padded.transform_len, 8);
    assert_eq!(padded.zero_padded_samples, 3);
    assert_eq!(padded.truncated_samples, 0);
    assert_eq!(padded.frequencies_hz.len(), 5);
    assert_eq!(padded.frequencies_hz[1], 6.0);

    let truncated = one_sided_spectrum(
        &[1.0, 2.0, 3.0, 4.0, 5.0],
        48.0,
        WindowKind::Rectangular,
        FftLengthPolicy::Truncate,
    )
    .expect("truncated spectrum");
    assert_eq!(truncated.transform_len, 4);
    assert_eq!(truncated.truncated_samples, 1);
    assert_eq!(truncated.zero_padded_samples, 0);

    let single = one_sided_spectrum(&[2.0], 48.0, WindowKind::Hann, FftLengthPolicy::ZeroPad)
        .expect("single spectrum");
    assert_eq!(single.transform_len, 1);
    assert_eq!(single.frequencies_hz, vec![0.0]);
    assert_close(single.magnitudes[0], 2.0, 1e-15);
}

#[test]
fn spectrum_validates_inputs() {
    assert_eq!(
        one_sided_spectrum(&[], 48_000.0, WindowKind::Hann, FftLengthPolicy::ZeroPad),
        Err(SignalError::EmptyInput)
    );
    for invalid_fs in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            one_sided_spectrum(
                &[1.0; 8],
                invalid_fs,
                WindowKind::Hann,
                FftLengthPolicy::ZeroPad
            ),
            Err(SignalError::InvalidSampleRate {
                field: "sample_rate_hz"
            })
        );
    }
    let mut samples = vec![1.0; 8];
    samples[3] = f64::NAN;
    assert_eq!(
        one_sided_spectrum(
            &samples,
            48_000.0,
            WindowKind::Hann,
            FftLengthPolicy::ZeroPad
        ),
        Err(SignalError::NonFiniteInput {
            field: "samples",
            index: 3
        })
    );
}
