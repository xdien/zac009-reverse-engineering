use zac009_simulator::{
    Bandwidth, DEFAULT_SAMPLE_RATE_HZ, PEQ_RESPONSE_ASSUMPTIONS, PEQ_RESPONSE_CLASSIFICATION,
    PEQ_RESPONSE_LABEL, PEQ_RESPONSE_MODEL, PeqResponseError, bandwidth_oct_to_q,
    bandwidth_raw_to_oct, nominal_peq_band_response_db, nominal_peq_response_db,
    nominal_peq_response_delta_db, peq_band_response_db, peq_band_response_delta_db,
    peq_response_db, peq_response_delta_db,
};

const FS: f64 = DEFAULT_SAMPLE_RATE_HZ;

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

#[test]
fn model_constants_are_explicitly_nominal_and_unmeasured() {
    assert_eq!(DEFAULT_SAMPLE_RATE_HZ, 48_000.0);
    assert_eq!(PEQ_RESPONSE_CLASSIFICATION, "INFERRED_NOMINAL_MODEL");
    assert_eq!(PEQ_RESPONSE_LABEL, "nominal-unmeasured");
    assert_eq!(
        PEQ_RESPONSE_MODEL,
        "RBJ peaking biquad with octave-bandwidth Q = sqrt(2**N)/(2**N - 1)"
    );
    assert_eq!(
        PEQ_RESPONSE_ASSUMPTIONS,
        "Nominal/inferred model, not calibrated hardware fact: standard RBJ peaking EQ, \
         octave-bandwidth Q = sqrt(2**N)/(2**N - 1), fs=48000 Hz assumed.  Tested PEQ \
         runtime evidence is limited to H3 Bank04 block2 r17 (TEST-010/012/013)."
    );
    assert!(PEQ_RESPONSE_ASSUMPTIONS.contains("not calibrated hardware fact"));
    assert!(PEQ_RESPONSE_ASSUMPTIONS.contains("fs=48000"));
    assert!(PEQ_RESPONSE_ASSUMPTIONS.contains("Nominal/inferred model"));
    assert!(PEQ_RESPONSE_ASSUMPTIONS.contains("TEST-010/012/013"));
}

#[test]
fn bandwidth_to_q_matches_python_goldens_and_boundaries() {
    assert_close(
        bandwidth_oct_to_q(1.17).expect("q"),
        1.199_918_908_414_326_2,
        1e-12,
    );
    assert_close(
        bandwidth_oct_to_q(2.29).expect("q"),
        0.568_417_059_564_921_6,
        1e-12,
    );
    assert_close(bandwidth_oct_to_q(1.0).expect("q"), 2.0_f64.sqrt(), 1e-12);
    assert_eq!(
        bandwidth_oct_to_q(64.0).expect("boundary 64 oct"),
        bandwidth_oct_to_q(64.0).expect("repeat")
    );
    for bad in [
        0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        64.000_001,
        100.0,
    ] {
        assert!(
            bandwidth_oct_to_q(bad).is_err(),
            "bandwidth_oct_to_q({bad}) must fail"
        );
    }
    assert_eq!(
        bandwidth_oct_to_q(0.0),
        Err(PeqResponseError::NotPositive {
            field: "bandwidth_oct"
        })
    );
    assert_eq!(
        bandwidth_oct_to_q(f64::NAN),
        Err(PeqResponseError::NonFinite {
            field: "bandwidth_oct"
        })
    );
    assert!(matches!(
        bandwidth_oct_to_q(100.0),
        Err(PeqResponseError::OutOfRange {
            field: "bandwidth_oct",
            ..
        })
    ));

    // Raw bandwidth candidate oct = round(raw*0.01 + 0.05, 4).
    for (raw, expected) in [
        (0_i64, 0.05),
        (1, 0.06),
        (5, 0.1),
        (112, 1.17),
        (224, 2.29),
        (1000, 10.05),
        (65535, 655.4),
    ] {
        assert_eq!(
            bandwidth_raw_to_oct(raw).expect("raw oct"),
            expected,
            "raw {raw}"
        );
    }
    for bad in [-1_i64, 65_536, 1_000_000] {
        assert!(
            bandwidth_raw_to_oct(bad).is_err(),
            "bandwidth_raw_to_oct({bad}) must fail"
        );
    }
}

#[test]
fn test013_frequency_shift_predictions_match_python_goldens() {
    let freqs = [500.0, 775.0, 1250.0, 2000.0];
    let bandwidth = Bandwidth::Raw(112);
    let delta = peq_response_delta_db(&freqs, 775.0, 1250.0, -6.0, bandwidth, FS).expect("delta");
    let expected_delta = [
        1.906_524_042_544_241,
        3.509_583_433_952_039_3,
        -3.509_583_433_952_01,
        -1.740_695_572_389_594_5,
    ];
    assert_eq!(delta.len(), 4);
    for (index, (got, want)) in delta.iter().zip(expected_delta).enumerate() {
        assert_close(*got, want, 1e-12);
        assert_close(*got, [1.907, 3.51, -3.51, -1.741][index], 0.002);
    }

    let a_curve = peq_response_db(&freqs, 775.0, -6.0, bandwidth, FS).expect("A");
    let b_curve = peq_response_db(&freqs, 1250.0, -6.0, bandwidth, FS).expect("B");
    let expected_a = [
        -2.759_589_436_352_634_5,
        -6.000_000_000_000_001,
        -2.490_416_566_047_993_6,
        -0.787_190_110_078_961_4,
    ];
    let expected_b = [
        -0.853_065_393_808_393_6,
        -2.490_416_566_047_961_6,
        -6.000_000_000_000_003_6,
        -2.527_885_682_468_556,
    ];
    for index in 0..4 {
        assert_close(a_curve[index], expected_a[index], 1e-12);
        assert_close(b_curve[index], expected_b[index], 1e-12);
        assert_close(delta[index], b_curve[index] - a_curve[index], 1e-12);
    }
    for (got_a, want_a) in a_curve.iter().zip([-2.76, -6.0, -2.49, -0.787]) {
        assert_close(*got_a, want_a, 0.002);
    }
    for (got_b, want_b) in b_curve.iter().zip([-0.853, -2.49, -6.0, -2.528]) {
        assert_close(*got_b, want_b, 0.002);
    }

    // Scalar delta 500 Hz matches the sequence element.
    let scalar = peq_band_response_delta_db(500.0, 775.0, 1250.0, -6.0, bandwidth, FS)
        .expect("scalar delta");
    assert_close(scalar, 1.906_524_042_544_241, 1e-12);
    assert_close(scalar, 1.907, 0.002);
}

#[test]
fn center_gain_raw_octave_q_equivalence_and_sample_rates() {
    for center in [775.0, 1250.0] {
        assert_close(
            peq_band_response_db(center, center, -6.0, Bandwidth::Raw(112), FS).expect("center"),
            -6.0,
            1e-9,
        );
        assert_close(
            peq_band_response_db(center, center, -6.0, Bandwidth::Octaves(1.17), FS)
                .expect("center oct"),
            -6.0,
            1e-9,
        );
    }
    let at500_raw224 =
        peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Raw(224), FS).expect("raw224");
    let q = bandwidth_oct_to_q(2.29).expect("q");
    let at500_q = peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Q(q), FS).expect("q");
    let at500_oct =
        peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Octaves(2.29), FS).expect("oct");
    assert_close(at500_raw224, -4.697_585_268_679_397, 1e-12);
    assert_close(at500_raw224, at500_q, 1e-12);
    assert_close(at500_raw224, at500_oct, 1e-12);

    // Nominal near-Nyquist boundary at 48 kHz (freq == Nyquist allowed).
    assert_close(
        peq_band_response_db(23_999.0, 1000.0, 6.0, Bandwidth::Raw(112), FS).expect("23999"),
        8.293_409_077_811_987e-11,
        1e-12,
    );
    assert_eq!(
        peq_band_response_db(24_000.0, 1000.0, 6.0, Bandwidth::Raw(112), FS)
            .expect("Nyquist freq allowed"),
        0.0
    );

    // Alternate sample rate 96 kHz: 24000/24001 Hz are below Nyquist 48000.
    assert_close(
        peq_band_response_db(24_000.0, 1000.0, 6.0, Bandwidth::Raw(112), 96_000.0)
            .expect("96k 24000"),
        0.004_835_568_977_202_186,
        1e-12,
    );
    assert_close(
        peq_band_response_db(24_001.0, 1000.0, 6.0, Bandwidth::Raw(112), 96_000.0)
            .expect("96k 24001"),
        0.004_834_935_276_061_001,
        1e-12,
    );
    assert_close(
        peq_band_response_db(1000.0, 1000.0, 6.0, Bandwidth::Octaves(1.0), FS).expect("boost"),
        5.999_999_999_999_998,
        1e-12,
    );
    assert_eq!(
        peq_band_response_db(500.0, 1000.0, 0.0, Bandwidth::Q(1.0), FS).expect("zero gain"),
        0.0
    );
}

#[test]
fn validation_cases_match_python_reference() {
    let valid = || (500.0, 775.0, -6.0, Bandwidth::Raw(112), FS);

    for (freq, err_kind) in [
        (0.0, "positive"),
        (-1.0, "positive"),
        (f64::NAN, "finite"),
        (f64::INFINITY, "finite"),
        (24_001.0, "nyquist"),
    ] {
        let error = peq_band_response_db(freq, 775.0, -6.0, Bandwidth::Raw(112), FS)
            .expect_err("freq must fail");
        match err_kind {
            "positive" => assert_eq!(error, PeqResponseError::NotPositive { field: "freq_hz" }),
            "finite" => assert_eq!(error, PeqResponseError::NonFinite { field: "freq_hz" }),
            _ => assert!(matches!(
                error,
                PeqResponseError::AtOrAboveNyquist {
                    field: "freq_hz",
                    ..
                }
            )),
        }
    }
    let center_at_nyquist = peq_band_response_db(500.0, 24_000.0, -6.0, Bandwidth::Raw(112), FS)
        .expect_err("center at Nyquist rejected");
    assert!(matches!(
        center_at_nyquist,
        PeqResponseError::AtOrAboveNyquist {
            field: "center_hz",
            ..
        }
    ));
    for gain in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            peq_band_response_db(500.0, 775.0, gain, Bandwidth::Raw(112), FS),
            Err(PeqResponseError::NonFinite { field: "gain_db" })
        );
    }
    for bandwidth in [
        Bandwidth::Octaves(0.0),
        Bandwidth::Octaves(-1.0),
        Bandwidth::Octaves(f64::NAN),
        Bandwidth::Octaves(100.0),
        Bandwidth::Raw(-1),
        Bandwidth::Raw(65_536),
        Bandwidth::Q(0.0),
        Bandwidth::Q(-1.0),
        Bandwidth::Q(f64::NAN),
        Bandwidth::Q(f64::INFINITY),
    ] {
        assert!(
            peq_band_response_db(500.0, 775.0, -6.0, bandwidth, FS).is_err(),
            "bandwidth {bandwidth:?} must fail"
        );
    }
    assert_eq!(
        peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Raw(112), 0.0),
        Err(PeqResponseError::NotPositive {
            field: "sample_rate_hz"
        })
    );
    assert_eq!(
        peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Raw(112), f64::NAN),
        Err(PeqResponseError::NonFinite {
            field: "sample_rate_hz"
        })
    );
    assert_eq!(
        peq_response_db(&[500.0], 775.0, -6.0, Bandwidth::Raw(112), -48_000.0),
        Err(PeqResponseError::NotPositive {
            field: "sample_rate_hz"
        })
    );
    assert_eq!(
        peq_response_delta_db(&[500.0], 775.0, 1250.0, -6.0, Bandwidth::Raw(112), 0.0),
        Err(PeqResponseError::NotPositive {
            field: "sample_rate_hz"
        })
    );
    // Empty frequency slice validates sample rate but returns an empty vector.
    assert_eq!(
        peq_response_db(&[], 775.0, -6.0, Bandwidth::Raw(112), FS),
        Ok(Vec::new())
    );
    assert_eq!(
        peq_response_delta_db(&[], 775.0, 1250.0, -6.0, Bandwidth::Raw(112), FS),
        Ok(Vec::new())
    );
    let (freq, center, gain, bandwidth, fs) = valid();
    assert!(peq_band_response_db(freq, center, gain, bandwidth, fs).is_ok());
}

#[test]
fn labeled_nominal_wrappers_are_explicitly_unmeasured() {
    let freqs = [500.0, 775.0, 1250.0, 2000.0];

    let band = nominal_peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Raw(112), FS)
        .expect("nominal band");
    assert_eq!(band.label, "nominal-unmeasured");
    assert_eq!(band.classification, "INFERRED_NOMINAL_MODEL");
    assert_eq!(band.model, PEQ_RESPONSE_MODEL);
    assert_eq!(band.assumptions, PEQ_RESPONSE_ASSUMPTIONS);
    assert!(!band.measured);
    assert!(!band.is_measured());
    assert_eq!(band.freq_hz, 500.0);
    assert_close(band.response_db, -2.759_589_436_352_634_5, 1e-12);

    let response = nominal_peq_response_db(&freqs, 775.0, -6.0, Bandwidth::Raw(112), FS)
        .expect("nominal response");
    assert_eq!(response.label, "nominal-unmeasured");
    assert_eq!(response.classification, "INFERRED_NOMINAL_MODEL");
    assert!(!response.measured);
    assert!(!response.is_measured());
    assert_eq!(response.freqs_hz, freqs);
    assert_eq!(response.response_db.len(), 4);

    let delta = nominal_peq_response_delta_db(&freqs, 775.0, 1250.0, -6.0, Bandwidth::Raw(112), FS)
        .expect("nominal delta");
    assert_eq!(delta.label, "nominal-unmeasured");
    assert_eq!(delta.classification, "INFERRED_NOMINAL_MODEL");
    assert_eq!(delta.model, PEQ_RESPONSE_MODEL);
    assert_eq!(delta.assumptions, PEQ_RESPONSE_ASSUMPTIONS);
    assert!(!delta.measured);
    assert_close(delta.response_db[0], 1.906_524_042_544_241, 1e-12);
}
