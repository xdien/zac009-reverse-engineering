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

use zac009_analysis::{
    Bandwidth, CascadeError, Complex, DEFAULT_SAMPLE_RATE_HZ, PEQ_RESPONSE_ASSUMPTIONS,
    PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_LABEL, PEQ_RESPONSE_MODEL, PeqBandSpec,
    PeqResponseError, bandwidth_oct_to_q, bandwidth_raw_to_oct, nominal_peq_band_complex_response,
    nominal_peq_band_response_db, nominal_peq_cascade_response, nominal_peq_response_db,
    peq_band_response_complex, peq_band_response_db, peq_cascade_complex_response,
    peq_cascade_db_sum, peq_cascade_response_db, peq_response_complex, peq_response_db,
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
fn model_metadata_matches_python_reference_and_is_nominal_unmeasured() {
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

    let band = nominal_peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Raw(112), FS)
        .expect("nominal band");
    assert_eq!(band.label, PEQ_RESPONSE_LABEL);
    assert_eq!(band.classification, PEQ_RESPONSE_CLASSIFICATION);
    assert_eq!(band.model, PEQ_RESPONSE_MODEL);
    assert_eq!(band.assumptions, PEQ_RESPONSE_ASSUMPTIONS);
    assert!(!band.measured);
    assert!(!band.is_measured());

    let response = nominal_peq_response_db(&[500.0, 775.0], 775.0, -6.0, Bandwidth::Raw(112), FS)
        .expect("nominal response");
    assert_eq!(response.label, "nominal-unmeasured");
    assert_eq!(response.classification, "INFERRED_NOMINAL_MODEL");
    assert_eq!(response.freqs_hz, vec![500.0, 775.0]);
    assert!(!response.measured);

    let complex = nominal_peq_band_complex_response(500.0, 775.0, -6.0, Bandwidth::Raw(112), FS)
        .expect("nominal complex");
    assert_eq!(complex.label, "nominal-unmeasured");
    assert_eq!(complex.classification, "INFERRED_NOMINAL_MODEL");
    assert_eq!(complex.model, PEQ_RESPONSE_MODEL);
    assert_eq!(complex.assumptions, PEQ_RESPONSE_ASSUMPTIONS);
    assert!(!complex.measured);
    assert!(!complex.is_measured());
}

#[test]
fn bandwidth_mapping_matches_python_reference_values() {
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

    for (raw, expected) in [
        (0_i64, 0.05),
        (1, 0.06),
        (5, 0.1),
        (112, 1.17),
        (224, 2.29),
        (1000, 10.05),
        (65535, 655.4),
    ] {
        assert_eq!(bandwidth_raw_to_oct(raw).expect("raw oct"), expected);
    }
    for bad in [-1_i64, 65_536, 1_000_000] {
        assert!(matches!(
            bandwidth_raw_to_oct(bad),
            Err(PeqResponseError::OutOfRange {
                field: "bandwidth_raw",
                ..
            })
        ));
    }
    for bad in [
        0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        64.000_001,
        100.0,
    ] {
        assert!(bandwidth_oct_to_q(bad).is_err(), "{bad} must be rejected");
    }
}

#[test]
fn db_goldens_match_python_test013_vectors() {
    // Expected values from python-zac009/tests/test_sdk_peq_response.py and the
    // existing simulator parity suite (TEST-013: A=775 Hz, B=1250 Hz, gain
    // -6 dB, raw bandwidth 112, fs=48 kHz).
    let freqs = [500.0, 775.0, 1250.0, 2000.0];
    let bandwidth = Bandwidth::Raw(112);
    let a = peq_response_db(&freqs, 775.0, -6.0, bandwidth, FS).expect("A");
    let b = peq_response_db(&freqs, 1250.0, -6.0, bandwidth, FS).expect("B");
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
    let expected_delta = [
        1.906_524_042_544_241,
        3.509_583_433_952_039_3,
        -3.509_583_433_952_01,
        -1.740_695_572_389_594_5,
    ];
    for index in 0..4 {
        assert_close(a[index], expected_a[index], 1e-12);
        assert_close(b[index], expected_b[index], 1e-12);
        assert_close(
            peq_band_response_db(freqs[index], 775.0, -6.0, bandwidth, FS).expect("band A"),
            expected_a[index],
            1e-12,
        );
        let delta = peq_band_response_complex(freqs[index], 1250.0, -6.0, bandwidth, FS)
            .expect("B complex")
            .magnitude_db()
            - peq_band_response_db(freqs[index], 775.0, -6.0, bandwidth, FS).expect("A db");
        assert_close(delta, expected_delta[index], 1e-12);
    }
}

#[test]
fn complex_response_goldens_match_independent_python_formula() {
    // Provenance: values computed with a read-only Python script applying the
    // exact RBJ formula from python-zac009/zac009_sdk/peq_response.py
    // (including alpha/v0/b/a terms and direct complex division) at the listed
    // frequencies. Not measured hardware data; nominal model only.
    struct Case {
        freq: f64,
        center: f64,
        gain: f64,
        bandwidth: Bandwidth,
        fs: f64,
        re: f64,
        im: f64,
        magnitude: f64,
        magnitude_db: f64,
        phase_rad: f64,
    }
    let cases = [
        Case {
            freq: 500.0,
            center: 775.0,
            gain: -6.0,
            bandwidth: Bandwidth::Raw(112),
            fs: 48_000.0,
            re: 6.867_236_337_589_861_5e-1,
            im: -2.410_895_461_000_094_3e-1,
            magnitude: 7.278_142_059_632_078e-1,
            magnitude_db: -2.759_589_436_352_634_5,
            phase_rad: -3.376_296_492_537_135e-1,
        },
        Case {
            freq: 500.0,
            center: 1250.0,
            gain: -6.0,
            bandwidth: Bandwidth::Raw(112),
            fs: 48_000.0,
            re: 8.812_023_528_517_64e-1,
            im: -2.124_732_972_507_909_5e-1,
            magnitude: 9.064_560_048_430_964e-1,
            magnitude_db: -8.530_653_938_083_936e-1,
            phase_rad: -2.366_013_382_454_998e-1,
        },
        Case {
            freq: 1000.0,
            center: 1000.0,
            gain: 6.0,
            bandwidth: Bandwidth::Raw(112),
            fs: 48_000.0,
            re: 1.995_262_314_968_883_1,
            im: 1.655_412_976_649_075_4e-14,
            magnitude: 1.995_262_314_968_883,
            magnitude_db: 6.000_000_000_000_014,
            phase_rad: 8.296_718_502_774_369e-15,
        },
        Case {
            freq: 23_999.0,
            center: 1000.0,
            gain: 6.0,
            bandwidth: Bandwidth::Raw(112),
            fs: 48_000.0,
            re: 1.000_000_000_006_375_6,
            im: -2.518_973_980_010_917_4e-6,
            magnitude: 1.000_000_000_009_548_2,
            magnitude_db: 8.293_409_077_811_987e-11,
            phase_rad: -2.518_973_979_989_53e-6,
        },
        Case {
            freq: 24_000.0,
            center: 1000.0,
            gain: 6.0,
            bandwidth: Bandwidth::Raw(112),
            fs: 48_000.0,
            re: 1.0,
            im: -2.356_654_416_383_276_5e-18,
            magnitude: 1.0,
            magnitude_db: 0.0,
            phase_rad: -2.356_654_416_383_276_5e-18,
        },
        Case {
            freq: 24_000.0,
            center: 1000.0,
            gain: 6.0,
            bandwidth: Bandwidth::Raw(112),
            fs: 96_000.0,
            re: 1.000_371_937_707_442,
            im: -1.923_635_220_292_116_8e-2,
            magnitude: 1.000_556_870_446_961_2,
            magnitude_db: 4.835_568_977_202_186e-3,
            phase_rad: -1.922_683_058_726_76e-2,
        },
        Case {
            freq: 500.0,
            center: 775.0,
            gain: -6.0,
            bandwidth: Bandwidth::Raw(224),
            fs: 48_000.0,
            re: 5.597_035_632_170_115e-1,
            im: -1.605_133_371_778_849_9e-1,
            magnitude: 5.822_650_685_811_408e-1,
            magnitude_db: -4.697_585_268_679_397,
            phase_rad: -2.792_872_221_642_634_4e-1,
        },
        Case {
            freq: 500.0,
            center: 1000.0,
            gain: 6.0,
            bandwidth: Bandwidth::Octaves(1.0),
            fs: 48_000.0,
            re: 1.099_418_749_390_380_7,
            im: 2.984_353_312_516_018e-1,
            magnitude: 1.139_203_771_697_742_4,
            magnitude_db: 1.132_028_283_313_581_1,
            phase_rad: 2.650_612_183_246_165_4e-1,
        },
        Case {
            freq: 2000.0,
            center: 1000.0,
            gain: 3.0,
            bandwidth: Bandwidth::Q(2.0),
            fs: 48_000.0,
            re: 1.029_687_144_302_495_8,
            im: -1.066_102_015_783_447_8e-1,
            magnitude: 1.035_191_455_829_502_1,
            magnitude_db: 3.004_135_759_706_120_3e-1,
            phase_rad: -1.031_688_963_527_870_1e-1,
        },
    ];
    for case in cases {
        let complex =
            peq_band_response_complex(case.freq, case.center, case.gain, case.bandwidth, case.fs)
                .expect("complex response");
        assert_close(complex.re, case.re, 1e-12);
        assert_close(complex.im, case.im, 1e-12);
        assert_close(complex.abs(), case.magnitude, 1e-12);
        assert_close(complex.magnitude_db(), case.magnitude_db, 1e-12);
        assert_close(complex.arg(), case.phase_rad, 1e-12);
        let db = peq_band_response_db(case.freq, case.center, case.gain, case.bandwidth, case.fs)
            .expect("db");
        assert_close(db, case.magnitude_db, 1e-12);
        let sequence = peq_response_complex(
            &[case.freq],
            case.center,
            case.gain,
            case.bandwidth,
            case.fs,
        )
        .expect("complex sequence");
        assert_eq!(sequence.len(), 1);
        assert!((sequence[0] - complex).abs() < 1e-14);
    }
}

#[test]
fn validation_rejects_invalid_and_out_of_range_inputs_without_clamping() {
    let band = || (500.0, 775.0, -6.0, Bandwidth::Raw(112), FS);
    for (field, error) in [
        (
            0.0,
            PeqResponseError::NotPositive {
                field: "sample_rate_hz",
            },
        ),
        (
            -1.0,
            PeqResponseError::NotPositive {
                field: "sample_rate_hz",
            },
        ),
        (
            f64::NAN,
            PeqResponseError::NonFinite {
                field: "sample_rate_hz",
            },
        ),
        (
            f64::INFINITY,
            PeqResponseError::NonFinite {
                field: "sample_rate_hz",
            },
        ),
    ] {
        assert_eq!(
            peq_band_response_db(500.0, 775.0, -6.0, Bandwidth::Raw(112), field),
            Err(error)
        );
    }
    assert_eq!(
        peq_band_response_db(0.0, 775.0, -6.0, Bandwidth::Raw(112), FS),
        Err(PeqResponseError::NotPositive { field: "freq_hz" })
    );
    assert_eq!(
        peq_band_response_db(-1.0, 775.0, -6.0, Bandwidth::Raw(112), FS),
        Err(PeqResponseError::NotPositive { field: "freq_hz" })
    );
    assert_eq!(
        peq_band_response_db(f64::NAN, 775.0, -6.0, Bandwidth::Raw(112), FS),
        Err(PeqResponseError::NonFinite { field: "freq_hz" })
    );
    assert!(matches!(
        peq_band_response_db(24_001.0, 775.0, -6.0, Bandwidth::Raw(112), FS),
        Err(PeqResponseError::AtOrAboveNyquist {
            field: "freq_hz",
            ..
        })
    ));
    assert_close(
        peq_band_response_db(24_000.0, 775.0, -6.0, Bandwidth::Raw(112), FS)
            .expect("Nyquist query"),
        0.0,
        1e-12,
    );
    assert!(matches!(
        peq_band_response_db(500.0, 24_000.0, -6.0, Bandwidth::Raw(112), FS),
        Err(PeqResponseError::AtOrAboveNyquist {
            field: "center_hz",
            ..
        })
    ));
    for gain in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            peq_band_response_db(500.0, 775.0, gain, Bandwidth::Raw(112), FS),
            Err(PeqResponseError::NonFinite { field: "gain_db" })
        );
    }
    // Extreme finite gains overflow 10^(gain/40): explicit model error, not NaN.
    assert_eq!(
        peq_band_response_db(500.0, 775.0, 1.0e6, Bandwidth::Raw(112), FS),
        Err(PeqResponseError::ModelOverflow { field: "gain_db" })
    );
    assert_eq!(
        peq_band_response_db(500.0, 775.0, -1.0e6, Bandwidth::Raw(112), FS),
        Err(PeqResponseError::ModelOverflow { field: "gain_db" })
    );
    assert!(peq_band_response_complex(500.0, 775.0, 1.0e6, Bandwidth::Raw(112), FS).is_err());

    for bandwidth in [
        Bandwidth::Octaves(0.0),
        Bandwidth::Octaves(-1.0),
        Bandwidth::Octaves(64.000_001),
        Bandwidth::Octaves(f64::NAN),
        Bandwidth::Octaves(f64::INFINITY),
        Bandwidth::Raw(-1),
        Bandwidth::Raw(65_536),
        Bandwidth::Q(0.0),
        Bandwidth::Q(-2.0),
        Bandwidth::Q(f64::NAN),
        Bandwidth::Q(f64::INFINITY),
    ] {
        assert!(peq_band_response_db(500.0, 775.0, -6.0, bandwidth, FS).is_err());
    }

    // Empty frequency slices still validate sample rate and return empty.
    assert_eq!(
        peq_response_db(&[], 775.0, -6.0, Bandwidth::Raw(112), FS),
        Ok(Vec::new())
    );
    assert_eq!(
        peq_response_db(&[], 775.0, -6.0, Bandwidth::Raw(112), 0.0),
        Err(PeqResponseError::NotPositive {
            field: "sample_rate_hz"
        })
    );
    assert_eq!(
        peq_response_complex(&[], 775.0, -6.0, Bandwidth::Raw(112), FS),
        Ok(Vec::new())
    );
    let (freq, center, gain, bandwidth, fs) = band();
    assert!(peq_band_response_db(freq, center, gain, bandwidth, fs).is_ok());
}

#[test]
fn cascade_matches_complex_product_and_db_sum() {
    let bands = [
        PeqBandSpec::new(775.0, -6.0, Bandwidth::Raw(112)),
        PeqBandSpec::new(1250.0, 3.0, Bandwidth::Octaves(1.0)),
    ];
    let freqs = [100.0, 500.0, 775.0, 1250.0, 2000.0, 10_000.0, 24_000.0];

    let complex = peq_cascade_complex_response(&freqs, &bands, FS).expect("cascade complex");
    let db = peq_cascade_response_db(&freqs, &bands, FS).expect("cascade db");
    let db_sum = peq_cascade_db_sum(&freqs, &bands, FS).expect("cascade sum");
    assert_eq!(complex.len(), freqs.len());
    assert_eq!(db.len(), freqs.len());
    assert_eq!(db_sum.len(), freqs.len());

    for index in 0..freqs.len() {
        let first = peq_band_response_complex(
            freqs[index],
            bands[0].center_hz,
            bands[0].gain_db,
            bands[0].bandwidth,
            FS,
        )
        .expect("band 0");
        let second = peq_band_response_complex(
            freqs[index],
            bands[1].center_hz,
            bands[1].gain_db,
            bands[1].bandwidth,
            FS,
        )
        .expect("band 1");
        let product = first * second;
        assert!((complex[index] - product).abs() < 1e-12);
        assert_close(db[index], product.magnitude_db(), 1e-12);
        let expected_sum = first.magnitude_db() + second.magnitude_db();
        assert_close(db_sum[index], expected_sum, 1e-12);
        assert_close(db[index], db_sum[index], 1e-9);
    }

    let empty = peq_cascade_complex_response(&freqs, &[], FS).expect("empty bands");
    assert!(empty.iter().all(|value| *value == Complex::one()));
    let empty_db = peq_cascade_response_db(&freqs, &[], FS).expect("empty bands db");
    assert!(empty_db.iter().all(|value| *value == 0.0));
    let empty_sum = peq_cascade_db_sum(&freqs, &[], FS).expect("empty bands sum");
    assert!(empty_sum.iter().all(|value| *value == 0.0));
    assert_eq!(
        peq_cascade_complex_response(&[], &bands, FS).expect("empty grid"),
        Vec::new()
    );

    // Invalid band is rejected even when the frequency grid is empty.
    let invalid = [bands[0], PeqBandSpec::new(24_000.0, 0.0, Bandwidth::Q(1.0))];
    assert_eq!(
        peq_cascade_complex_response(&[], &invalid, FS),
        Err(CascadeError::Band {
            index: 1,
            source: PeqResponseError::AtOrAboveNyquist {
                field: "center_hz",
                value: "24000".to_owned(),
                nyquist: "24000".to_owned(),
            },
        })
    );
    assert!(matches!(
        peq_cascade_complex_response(&[500.0], &bands, 0.0),
        Err(CascadeError::Response(PeqResponseError::NotPositive {
            field: "sample_rate_hz"
        }))
    ));

    let nominal = nominal_peq_cascade_response(&freqs, &bands, FS).expect("nominal cascade");
    assert_eq!(nominal.label, "nominal-unmeasured");
    assert_eq!(nominal.classification, "INFERRED_NOMINAL_MODEL");
    assert!(!nominal.measured);
    assert!(!nominal.is_measured());
    assert_eq!(nominal.freqs_hz, freqs);
    assert_eq!(nominal.bands.len(), 2);
    assert_eq!(nominal.magnitude_db, db);
    assert_eq!(nominal.summed_band_db, db_sum);
    for index in 0..freqs.len() {
        let (magnitude, phase) = nominal.complex_response[index].to_polar();
        assert_close(nominal.magnitude_db[index], 20.0 * magnitude.log10(), 1e-12);
        assert_eq!(nominal.phase_rad[index], phase);
    }
}
