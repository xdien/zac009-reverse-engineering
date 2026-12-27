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
    GridError, UnitError, db_to_linear, dedupe_frequency_grid, hz_to_radians_per_sample,
    interpolate_db_curve, linear_to_db, log_spaced_frequencies,
    log_spaced_frequencies_within_nyquist, phase_degrees_to_radians, phase_radians_to_degrees,
    validate_frequency_grid, validate_frequency_grid_with_sample_rate,
};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}, diff {}",
        (actual - expected).abs()
    );
}

#[test]
fn log_spaced_grid_is_deterministic_monotonic_and_inclusive() {
    let grid = log_spaced_frequencies(20.0, 20_000.0, 11).expect("grid");
    assert_eq!(grid.len(), 11);
    assert_eq!(grid[0], 20.0);
    assert_eq!(grid[10], 20_000.0);
    for index in 1..grid.len() {
        assert!(grid[index] > grid[index - 1]);
        assert_close(
            grid[index].log10() - grid[index - 1].log10(),
            (20_000.0_f64.log10() - 20.0_f64.log10()) / 10.0,
            1e-12,
        );
    }
    validate_frequency_grid(&grid).expect("valid grid");
    validate_frequency_grid_with_sample_rate(&grid, 48_000.0).expect("<= nyquist");

    let bounded = log_spaced_frequencies_within_nyquist(20.0, 24_000.0, 32, 48_000.0)
        .expect("bounded nyquist");
    assert_eq!(bounded.len(), 32);
    assert_eq!(bounded[0], 20.0);
    assert_eq!(bounded[31], 24_000.0);
}

#[test]
fn log_grid_rejects_invalid_boundaries_points_and_nan() {
    assert_eq!(
        log_spaced_frequencies(20.0, 20_000.0, 1),
        Err(GridError::TooFewPoints { points: 1, min: 2 })
    );
    assert_eq!(
        log_spaced_frequencies(20.0, 20_000.0, 0),
        Err(GridError::TooFewPoints { points: 0, min: 2 })
    );
    assert_eq!(
        log_spaced_frequencies(100.0, 100.0, 2),
        Err(GridError::InvalidRange {
            start_hz: 100.0,
            end_hz: 100.0
        })
    );
    assert_eq!(
        log_spaced_frequencies(1000.0, 100.0, 2),
        Err(GridError::InvalidRange {
            start_hz: 1000.0,
            end_hz: 100.0
        })
    );
    assert!(matches!(
        log_spaced_frequencies(0.0, 100.0, 2),
        Err(GridError::NotPositive {
            field: "start_hz",
            index: None
        })
    ));
    assert!(matches!(
        log_spaced_frequencies(-1.0, 100.0, 2),
        Err(GridError::NotPositive {
            field: "start_hz",
            index: None
        })
    ));
    assert_eq!(
        log_spaced_frequencies(f64::NAN, 100.0, 2),
        Err(GridError::NonFinite {
            field: "start_hz",
            index: None
        })
    );
    assert_eq!(
        log_spaced_frequencies(20.0, f64::INFINITY, 2),
        Err(GridError::NonFinite {
            field: "end_hz",
            index: None
        })
    );
    assert!(matches!(
        log_spaced_frequencies_within_nyquist(20.0, 24_001.0, 4, 48_000.0),
        Err(GridError::FrequencyAboveNyquist { index: 3, .. })
    ));
    assert!(matches!(
        log_spaced_frequencies_within_nyquist(20.0, 20_000.0, 4, 0.0),
        Err(GridError::NotPositive {
            field: "sample_rate_hz",
            index: None
        })
    ));
}

#[test]
fn grid_validation_duplicates_monotonicity_and_dedupe() {
    validate_frequency_grid(&[]).expect("empty grid valid");
    assert_eq!(
        validate_frequency_grid(&[100.0, 100.0, 200.0]),
        Err(GridError::DuplicateFrequency {
            index: 1,
            value: 100.0
        })
    );
    assert_eq!(
        validate_frequency_grid(&[100.0, 200.0, 150.0]),
        Err(GridError::NotMonotonic {
            index: 2,
            previous: 200.0,
            current: 150.0
        })
    );
    assert_eq!(
        validate_frequency_grid(&[0.0]),
        Err(GridError::NotPositive {
            field: "freq_hz",
            index: Some(0)
        })
    );
    assert_eq!(
        validate_frequency_grid(&[100.0, f64::NAN]),
        Err(GridError::NonFinite {
            field: "freq_hz",
            index: Some(1)
        })
    );
    assert_eq!(
        validate_frequency_grid_with_sample_rate(&[100.0, 24_001.0], 48_000.0),
        Err(GridError::FrequencyAboveNyquist {
            index: 1,
            freq_hz: 24_001.0,
            nyquist_hz: 24_000.0
        })
    );

    let deduped = dedupe_frequency_grid(&[1000.0, 100.0, 500.0, 100.0, 1000.0]).expect("dedupe");
    assert_eq!(deduped, vec![100.0, 500.0, 1000.0]);
    assert!(dedupe_frequency_grid(&[100.0, -1.0]).is_err());
    assert!(dedupe_frequency_grid(&[100.0, f64::NAN]).is_err());
    assert_eq!(
        dedupe_frequency_grid(&[]).expect("empty"),
        Vec::<f64>::new()
    );
}

#[test]
fn interpolation_requires_in_range_finite_targets() {
    let measured_freqs = [100.0, 1000.0, 10_000.0];
    let measured_db = [-6.0, 0.0, -12.0];
    let interpolated = interpolate_db_curve(
        &measured_freqs,
        &measured_db,
        &[100.0, 316.227_766_016_837_9, 1000.0, 10_000.0],
    )
    .expect("interpolate");
    assert_close(interpolated[0], -6.0, 1e-12);
    // Geomean of 100 and 1000 => halfway in log frequency => -3 dB.
    assert_close(interpolated[1], -3.0, 1e-9);
    assert_close(interpolated[2], 0.0, 1e-12);
    assert_close(interpolated[3], -12.0, 1e-12);

    assert!(matches!(
        interpolate_db_curve(&measured_freqs, &measured_db, &[50.0]),
        Err(GridError::OutOfMeasuredRange {
            target_hz: 50.0,
            ..
        })
    ));
    assert!(matches!(
        interpolate_db_curve(&measured_freqs, &[-6.0], &[100.0]),
        Err(GridError::LengthMismatch { .. })
    ));
    assert!(interpolate_db_curve(&measured_freqs, &[-6.0, f64::NAN, -12.0], &[100.0]).is_err());
}

#[test]
fn unit_conversions_round_trip_and_reject_invalid_values() {
    assert_close(linear_to_db(1.0).expect("0 dB"), 0.0, 1e-15);
    assert_close(linear_to_db(10.0).expect("20 dB"), 20.0, 1e-12);
    assert_close(
        db_to_linear(6.0).expect("linear"),
        10.0_f64.powf(0.3),
        1e-15,
    );
    assert_close(
        db_to_linear(linear_to_db(0.25).expect("db")).expect("linear"),
        0.25,
        1e-15,
    );
    assert_eq!(linear_to_db(0.0).expect("zero"), f64::NEG_INFINITY);
    assert_eq!(
        linear_to_db(-0.1),
        Err(UnitError::Negative { field: "linear" })
    );
    assert_eq!(
        linear_to_db(f64::NAN),
        Err(UnitError::NonFinite { field: "linear" })
    );
    assert_eq!(
        db_to_linear(f64::INFINITY),
        Err(UnitError::NonFinite { field: "db" })
    );
    assert_eq!(
        db_to_linear(1.0e6),
        Err(UnitError::Overflow { field: "db" })
    );
    assert_close(
        phase_degrees_to_radians(180.0).expect("rad"),
        std::f64::consts::PI,
        1e-15,
    );
    assert_close(
        phase_radians_to_degrees(std::f64::consts::FRAC_PI_2).expect("deg"),
        90.0,
        1e-12,
    );
    assert!(phase_degrees_to_radians(f64::NAN).is_err());
    assert_close(
        hz_to_radians_per_sample(12_000.0, 48_000.0).expect("rad/sample"),
        std::f64::consts::FRAC_PI_2,
        1e-15,
    );
    assert_close(
        hz_to_radians_per_sample(0.0, 48_000.0).expect("DC"),
        0.0,
        1e-15,
    );
    assert_eq!(
        hz_to_radians_per_sample(24_001.0, 48_000.0),
        Err(UnitError::Overflow { field: "freq_hz" })
    );
    assert_eq!(
        hz_to_radians_per_sample(-1.0, 48_000.0),
        Err(UnitError::Negative { field: "freq_hz" })
    );
    assert_eq!(
        hz_to_radians_per_sample(100.0, 0.0),
        Err(UnitError::NotPositive {
            field: "sample_rate_hz"
        })
    );
}
