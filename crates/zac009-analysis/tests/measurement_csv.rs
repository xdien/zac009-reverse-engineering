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

use std::fmt::Write as _;

use zac009_analysis::{
    MAX_CSV_BYTES, MAX_MEASUREMENT_ROWS, MagnitudeUnit, MeasurementError, MeasurementWarning,
    PhaseUnit, parse_measurement_csv, parse_measurement_csv_bytes,
};

const FIXTURE_CSV: &str = include_str!("fixtures/measurement_synthetic.csv");

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

#[test]
fn parses_synthetic_fixture_with_metadata_units_and_uncalibrated_warnings() {
    let measurement = parse_measurement_csv(FIXTURE_CSV).expect("fixture CSV");
    assert_eq!(
        measurement.metadata.source,
        "synthetic-analysis-p4-01-nominal-peq"
    );
    assert!(
        measurement
            .metadata
            .provenance
            .as_deref()
            .expect("provenance")
            .contains("SYNTHETIC")
    );
    assert_eq!(measurement.metadata.sample_rate_hz, Some(48_000.0));
    assert_eq!(
        measurement.metadata.microphone.as_deref(),
        Some("synthetic-uncalibrated")
    );
    assert_eq!(
        measurement.metadata.calibration.as_deref(),
        Some("none-validated")
    );
    assert!(!measurement.metadata.spl_calibrated);
    assert_eq!(
        measurement.warnings,
        vec![
            MeasurementWarning::UncalibratedLevel,
            MeasurementWarning::CalibrationMetadataNotValidated
        ]
    );
    assert_eq!(
        measurement.frequencies_hz,
        vec![500.0, 775.0, 1250.0, 2000.0]
    );
    assert_eq!(measurement.len(), 4);
    assert!(!measurement.is_empty());
    assert_eq!(measurement.magnitude_unit, MagnitudeUnit::Db);
    assert_eq!(measurement.phase_unit, Some(PhaseUnit::Radians));
    let expected_db = [
        -0.853_065_393_808_394,
        -2.490_416_566_047_96,
        -6.0,
        -2.527_885_682_468_56,
    ];
    for (actual, expected) in measurement.magnitude.iter().zip(expected_db) {
        assert_close(*actual, expected, 1e-12);
    }
    assert_eq!(measurement.magnitude_db(), measurement.magnitude);
    let phase = measurement.phase_radians().expect("phase");
    assert_close(phase[0], -0.236_601_338_245_5, 1e-12);
    assert_close(phase[2], 0.0, 1e-12);
    assert_close(phase[3], 0.334_499_337_175_347, 1e-12);
}

#[test]
fn parses_bytes_bom_crlf_flexible_columns_and_converts_units() {
    let csv = "\u{feff}# source: bytes-test\r\n# provenance: synthetic-linear\r\n\
               phase_deg , MAGNITUDE_LINEAR , Frequency_Hz\r\n\
               90, 0.5, 100\r\n\
               -90, 0, 200\r\n";
    let measurement = parse_measurement_csv_bytes(csv.as_bytes()).expect("bytes CSV");
    assert_eq!(measurement.metadata.source, "bytes-test");
    assert_eq!(
        measurement.metadata.provenance.as_deref(),
        Some("synthetic-linear")
    );
    assert_eq!(measurement.metadata.sample_rate_hz, None);
    assert_eq!(
        measurement.warnings,
        vec![
            MeasurementWarning::UncalibratedLevel,
            MeasurementWarning::SampleRateNotDeclared
        ]
    );
    assert_eq!(measurement.frequencies_hz, vec![100.0, 200.0]);
    assert_eq!(measurement.magnitude_unit, MagnitudeUnit::Linear);
    assert_eq!(measurement.phase_unit, Some(PhaseUnit::Degrees));
    assert_eq!(measurement.magnitude, vec![0.5, 0.0]);
    let magnitude_db = measurement.magnitude_db();
    assert_close(magnitude_db[0], 20.0 * 0.5_f64.log10(), 1e-12);
    assert_eq!(magnitude_db[1], f64::NEG_INFINITY);
    let phase = measurement.phase_radians().expect("phase");
    assert_close(phase[0], std::f64::consts::FRAC_PI_2, 1e-15);
    assert_close(phase[1], -std::f64::consts::FRAC_PI_2, 1e-15);
}

#[test]
fn defaults_metadata_and_handles_comment_lines_and_no_phase() {
    let csv = "# plain comment without a key\n# another\nfrequency_hz,magnitude_db\n100,-3\n";
    let measurement = parse_measurement_csv(csv).expect("minimal CSV");
    assert_eq!(measurement.metadata.source, "imported-csv");
    assert_eq!(measurement.metadata.provenance, None);
    assert_eq!(measurement.metadata.microphone, None);
    assert_eq!(measurement.metadata.calibration, None);
    assert_eq!(measurement.metadata.sample_rate_hz, None);
    assert!(!measurement.metadata.spl_calibrated);
    assert_eq!(
        measurement.warnings,
        vec![
            MeasurementWarning::UncalibratedLevel,
            MeasurementWarning::SampleRateNotDeclared
        ]
    );
    assert_eq!(measurement.magnitude_unit, MagnitudeUnit::Db);
    assert_eq!(measurement.phase, None);
    assert_eq!(measurement.phase_unit, None);
    assert_eq!(measurement.phase_radians(), None);
    assert_eq!(measurement.magnitude, vec![-3.0]);
}

#[test]
fn sample_rate_metadata_validates_nyquist_boundary() {
    let ok = "# sample_rate_hz: 1000\nfrequency_hz,magnitude_db\n500,0\n1000,0\n";
    // 1000 Hz exceeds Nyquist 500 Hz -> rejected.
    assert_eq!(
        parse_measurement_csv(ok),
        Err(MeasurementError::FrequencyAboveNyquist {
            line: 4,
            frequency_hz: 1000.0,
            nyquist_hz: 500.0
        })
    );
    let boundary = "# sample_rate_hz: 1000\nfrequency_hz,magnitude_db\n500,0\n";
    assert!(parse_measurement_csv(boundary).is_ok());
}

#[test]
fn rejects_header_metadata_and_unit_errors() {
    assert_eq!(
        parse_measurement_csv(""),
        Err(MeasurementError::MissingHeader)
    );
    assert_eq!(
        parse_measurement_csv("# source: x\n\n"),
        Err(MeasurementError::MissingHeader)
    );
    assert_eq!(
        parse_measurement_csv_bytes(&[0xff, 0xfe]),
        Err(MeasurementError::InvalidUtf8 { valid_up_to: 0 })
    );
    let too_large = vec![b' '; MAX_CSV_BYTES + 1];
    assert_eq!(
        parse_measurement_csv_bytes(&too_large),
        Err(MeasurementError::InputTooLarge {
            size: MAX_CSV_BYTES + 1,
            max: MAX_CSV_BYTES
        })
    );
    let too_large_str = " ".repeat(MAX_CSV_BYTES + 1);
    assert_eq!(
        parse_measurement_csv(&too_large_str),
        Err(MeasurementError::InputTooLarge {
            size: MAX_CSV_BYTES + 1,
            max: MAX_CSV_BYTES
        })
    );

    assert_eq!(
        parse_measurement_csv("# foo: bar\nfrequency_hz,magnitude_db\n100,0\n"),
        Err(MeasurementError::UnknownMetadata {
            line: 1,
            key: "foo".to_owned()
        })
    );
    assert_eq!(
        parse_measurement_csv("# source: a\n# source: b\nfrequency_hz,magnitude_db\n100,0\n"),
        Err(MeasurementError::DuplicateMetadata {
            line: 2,
            key: "source".to_owned()
        })
    );
    assert_eq!(
        parse_measurement_csv("# source:   \nfrequency_hz,magnitude_db\n100,0\n"),
        Err(MeasurementError::EmptyMetadataValue {
            line: 1,
            key: "source".to_owned()
        })
    );
    for bad_rate in ["abc", "0", "-1", "NaN", "inf"] {
        let csv = format!("# sample_rate_hz: {bad_rate}\nfrequency_hz,magnitude_db\n100,0\n");
        assert_eq!(
            parse_measurement_csv(&csv),
            Err(MeasurementError::InvalidMetadataSampleRate { line: 1 }),
            "rate {bad_rate}"
        );
    }
    assert_eq!(
        parse_measurement_csv("frequency_hz,,magnitude_db\n100,0,0\n"),
        Err(MeasurementError::EmptyHeaderColumn { line: 1 })
    );

    for (header, column) in [
        ("frequency_khz,magnitude_db", "frequency_khz"),
        ("frequency_hz,magnitude_spl_db", "magnitude_spl_db"),
        ("frequency_hz,magnitude_db,phase_turns", "phase_turns"),
    ] {
        let csv = format!("{header}\n100,0\n");
        assert_eq!(
            parse_measurement_csv(&csv),
            Err(MeasurementError::UnsupportedUnitColumn {
                line: 1,
                column: column.to_owned()
            })
        );
    }
    assert_eq!(
        parse_measurement_csv("frequency_hz,spl_db\n100,0\n"),
        Err(MeasurementError::UnknownHeaderColumn {
            line: 1,
            column: "spl_db".to_owned()
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,frequency_hz,magnitude_db\n100,100,0\n"),
        Err(MeasurementError::DuplicateColumn {
            line: 1,
            column: "frequency_hz".to_owned()
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db,magnitude_linear\n100,0,0\n"),
        Err(MeasurementError::DuplicateColumn {
            line: 1,
            column: "magnitude".to_owned()
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db,phase_deg,phase_rad\n100,0,0,0\n"),
        Err(MeasurementError::DuplicateColumn {
            line: 1,
            column: "phase".to_owned()
        })
    );
    assert_eq!(
        parse_measurement_csv("magnitude_db\n0\n"),
        Err(MeasurementError::MissingRequiredColumn {
            column: "frequency_hz"
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz\n100\n"),
        Err(MeasurementError::MissingRequiredColumn {
            column: "magnitude_db or magnitude_linear"
        })
    );
}

#[test]
fn rejects_row_shape_numeric_and_ordering_errors() {
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n"),
        Err(MeasurementError::NoDataRows)
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n100,0\n\n200,0\n"),
        Err(MeasurementError::EmptyRow { line: 3 })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n100,0\n# late\n"),
        Err(MeasurementError::UnexpectedComment { line: 3 })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n100,0,1\n"),
        Err(MeasurementError::WrongColumnCount {
            line: 2,
            expected: 2,
            actual: 3
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n100,\n"),
        Err(MeasurementError::EmptyField { line: 2, column: 2 })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n,0\n"),
        Err(MeasurementError::EmptyField { line: 2, column: 1 })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\nabc,0\n"),
        Err(MeasurementError::InvalidNumber {
            line: 2,
            column: 1,
            value: "abc".to_owned()
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n100,abc\n"),
        Err(MeasurementError::InvalidNumber {
            line: 2,
            column: 2,
            value: "abc".to_owned()
        })
    );
    for bad in ["NaN", "inf", "-inf"] {
        let csv = format!("frequency_hz,magnitude_db\n100,{bad}\n");
        assert_eq!(
            parse_measurement_csv(&csv),
            Err(MeasurementError::NonFinite { line: 2, column: 2 }),
            "value {bad}"
        );
    }
    for bad_freq in ["0", "-1", "NaN", "inf"] {
        let csv = format!("frequency_hz,magnitude_db\n{bad_freq},0\n");
        let error = parse_measurement_csv(&csv).expect_err("bad freq");
        if bad_freq == "0" {
            assert_eq!(
                error,
                MeasurementError::NonPositiveFrequency {
                    line: 2,
                    frequency_hz: 0.0
                }
            );
        } else if bad_freq == "-1" {
            assert_eq!(
                error,
                MeasurementError::NonPositiveFrequency {
                    line: 2,
                    frequency_hz: -1.0
                }
            );
        } else {
            assert_eq!(error, MeasurementError::NonFinite { line: 2, column: 1 });
        }
    }
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n100,0\n100,1\n"),
        Err(MeasurementError::DuplicateFrequency {
            line: 3,
            frequency_hz: 100.0
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_db\n200,0\n100,1\n"),
        Err(MeasurementError::NonMonotonicFrequency {
            line: 3,
            previous_hz: 200.0,
            current_hz: 100.0
        })
    );
    assert_eq!(
        parse_measurement_csv("frequency_hz,magnitude_linear\n100,-0.01\n"),
        Err(MeasurementError::NegativeMagnitude { line: 2, column: 2 })
    );
    let csv = "frequency_hz,magnitude_db\n100,0,abc\n";
    assert_eq!(
        parse_measurement_csv(csv),
        Err(MeasurementError::WrongColumnCount {
            line: 2,
            expected: 2,
            actual: 3
        })
    );
}

#[test]
fn bounded_row_limit_is_enforced() {
    let mut csv = String::from("frequency_hz,magnitude_db\n");
    csv.reserve((MAX_MEASUREMENT_ROWS + 2) * 8);
    for row in 1..=(MAX_MEASUREMENT_ROWS + 1) {
        writeln!(csv, "{row},0").expect("write row");
    }
    assert!(csv.len() < MAX_CSV_BYTES);
    assert_eq!(
        parse_measurement_csv(&csv),
        Err(MeasurementError::TooManyRows {
            rows: MAX_MEASUREMENT_ROWS + 1,
            max: MAX_MEASUREMENT_ROWS
        })
    );
}
