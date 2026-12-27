mod common;

use common::{from_hex, to_hex};
use zac009_core::CoreError;
use zac009_core::evidence::{EvidenceClass, LegacyConfidence};
use zac009_core::fields::time_alignment::{
    CM_PER_MS, DCP680_EVIDENCE, HYPOTHESIS, MAX_UI_MS, SPEED_OF_SOUND_M_S_20C,
    TIME_ALIGNMENT_VERIFIED_RAW_VALUES, TIME_ALIGNMENT_VERIFIED_RECORD, UI_MAX_RAW,
    clamp_ui_raw_candidate, cm_to_ms, decode_ms, decode_time, encode_raw, encode_time,
    inferred_delay_ms, inferred_delay_seconds, ms_to_cm, patch_r31_time, patch_r31_time_checked,
    raw_from_delay_ms, raw_from_delay_seconds, raw_is_verified_safe,
};

const R31_BASELINE: &str = "0100580200000006";

#[test]
fn dcp680_decode_boundaries_golden() {
    let cases: &[(i64, f64)] = &[
        (0, 0.0),
        (10, 1.0),
        (20, 2.0),
        (98, 9.8),
        (99, 9.9),
        (100, 10.0),
        (101, 11.0),
        (190, 100.0),
        (420, 330.0),
        (960, 870.0),
        (65_535, 65_445.0),
    ];
    for (raw, ms) in cases {
        assert_eq!(decode_ms(*raw).unwrap(), *ms, "raw={raw}");
    }
    assert_eq!(UI_MAX_RAW, 960);
    assert_eq!(MAX_UI_MS, 870.0);
    assert_eq!(SPEED_OF_SOUND_M_S_20C, 343.0);
    assert_eq!(CM_PER_MS, 34.3);
    assert_eq!(clamp_ui_raw_candidate(0), 0);
    assert_eq!(clamp_ui_raw_candidate(960), 960);
    assert_eq!(clamp_ui_raw_candidate(961), 960);
    assert_eq!(clamp_ui_raw_candidate(420), 420);
    assert_eq!(clamp_ui_raw_candidate(-1), 0);
    assert_eq!(clamp_ui_raw_candidate(100_000), 960);

    assert!(decode_ms(-1).is_err());
    assert!(decode_ms(65_536).is_err());
}

#[test]
fn dcp680_encode_inverse_rounding_and_overflow_policy() {
    let cases: &[(f64, u16)] = &[
        (0.0, 0),
        (0.05, 0),
        (0.15, 2),
        (0.25, 2),
        (0.35, 4),
        (0.45, 4),
        (0.55, 6),
        (0.65, 6),
        (0.75, 8),
        (0.85, 8),
        (0.95, 10),
        (1.0, 10),
        (1.05, 10),
        (1.15, 12),
        (2.0, 20),
        (9.9, 99),
        (9.94, 99),
        (10.0, 100),
        (100.0, 190),
        (330.0, 420),
        (870.0, 960),
        (65_445.0, 65_535),
        (65_445.4, 65_535),
    ];
    for (ms, raw) in cases {
        assert_eq!(encode_raw(*ms).unwrap(), *raw, "ms={ms}");
    }
    // Reject (never clamp) overflow at both ends of the piecewise mapping.
    for bad in [
        9.95,
        9.96,
        65_445.5,
        65_446.0,
        -0.1,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(encode_raw(bad).is_err(), "ms={bad} should be rejected");
    }

    let value = decode_time(10).unwrap();
    assert_eq!(value.raw, 10);
    assert_eq!(value.delay_ms, 1.0);
    assert_eq!(value.display, "1.0 ms");
    assert_eq!(value.legacy_confidence, LegacyConfidence::UnverifiedPeer);
    assert_eq!(value.evidence, DCP680_EVIDENCE);
    assert_eq!(value.evidence.class, EvidenceClass::Inferred);
    assert_eq!(value.hypothesis, HYPOTHESIS);
    assert!(value.hypothesis.contains("not live-verified for ZAC-009"));
    assert_eq!(encode_time(1.0).unwrap().raw, 10);
    assert_eq!(encode_time(1.0).unwrap().delay_ms, 1.0);
}

#[test]
fn distance_conversion_hypothesis() {
    assert_eq!(ms_to_cm(1.0).unwrap(), 34.3);
    assert_eq!(ms_to_cm(0.0).unwrap(), 0.0);
    assert_eq!(ms_to_cm(0.1).unwrap(), 3.43);
    assert_eq!(ms_to_cm(0.5).unwrap(), 17.15);
    assert_eq!(ms_to_cm(2.0).unwrap(), 68.6);
    assert_eq!(ms_to_cm(10.0).unwrap(), 343.0);
    assert_eq!(cm_to_ms(34.3).unwrap(), 1.0);
    assert_eq!(cm_to_ms(0.0).unwrap(), 0.0);
    assert_eq!(cm_to_ms(1.0).unwrap(), 0.0292);
    assert_eq!(cm_to_ms(100.0).unwrap(), 2.9155);
    assert_eq!(cm_to_ms(ms_to_cm(2.0).unwrap()).unwrap(), 2.0);

    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(ms_to_cm(bad).is_err());
        assert!(cm_to_ms(bad).is_err());
    }
}

#[test]
fn patch_r31_time_preserves_other_bytes_and_does_not_clamp() {
    let old = from_hex(R31_BASELINE);
    assert_eq!(&patch_r31_time(&old, 0).unwrap()[..], old.as_slice());
    assert_eq!(
        to_hex(&patch_r31_time(&old, 10).unwrap()),
        "010058020a000006"
    );
    assert_eq!(
        to_hex(&patch_r31_time(&old, 20).unwrap()),
        "0100580214000006"
    );
    assert_eq!(
        to_hex(&patch_r31_time(&old, 960).unwrap()),
        "01005802c0030006"
    );
    assert_eq!(
        to_hex(&patch_r31_time(&old, 1000).unwrap()),
        "01005802e8030006"
    );
    assert_eq!(
        to_hex(&patch_r31_time(&old, 65_535).unwrap()),
        "01005802ffff0006"
    );

    let padded = from_hex("0100580200005aa5");
    assert_eq!(
        to_hex(&patch_r31_time(&padded, 10).unwrap()),
        "010058020a005aa5"
    );

    assert!(patch_r31_time(&old, -1).is_err());
    assert!(patch_r31_time(&old, 65_536).is_err());
    assert!(matches!(
        patch_r31_time(&old[..7], 10),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn time_alignment_policy_checks_and_core_48khz_fit() {
    let old = from_hex(R31_BASELINE);
    for raw in [0_i64, 5, 10, 20] {
        assert!(raw_is_verified_safe(raw).unwrap());
        assert!(patch_r31_time_checked(&old, raw, false).is_ok());
    }
    for raw in [1_i64, 4, 21, 420, 65_535] {
        assert!(!raw_is_verified_safe(raw).unwrap());
        assert!(matches!(
            patch_r31_time_checked(&old, raw, false),
            Err(CoreError::PolicyViolation(_))
        ));
        assert!(patch_r31_time_checked(&old, raw, true).is_ok());
    }
    assert!(raw_is_verified_safe(-1).is_err());
    assert!(raw_is_verified_safe(65_536).is_err());
    assert!(patch_r31_time_checked(&old, 1, false).is_err());
    assert_eq!(TIME_ALIGNMENT_VERIFIED_RAW_VALUES, [0, 5, 10, 20]);
    assert_eq!(TIME_ALIGNMENT_VERIFIED_RECORD, 31);

    let exact: &[(i64, f64, f64)] = &[
        (0, 0.0, 0.0),
        (5, 5.0 / 48_000.0, 5.0 / 48.0),
        (10, 10.0 / 48_000.0, 10.0 / 48.0),
        (20, 20.0 / 48_000.0, 20.0 / 48.0),
        (420, 0.00875, 8.75),
        (65_535, 65_535.0 / 48_000.0, 65_535.0 / 48.0),
    ];
    for (raw, seconds, ms) in exact {
        assert_eq!(inferred_delay_seconds(*raw).unwrap(), *seconds);
        assert_eq!(inferred_delay_ms(*raw).unwrap(), *ms);
    }
    assert_eq!(
        inferred_delay_ms(20).unwrap() * 1000.0,
        20.0 / 48_000.0 * 1000.0 * 1000.0
    );
    assert!(inferred_delay_seconds(-1).is_err());
    assert!(inferred_delay_seconds(65_536).is_err());

    let seconds_cases: &[(f64, u16)] = &[
        (0.0, 0),
        (0.5 / 48_000.0, 0),
        (1.5 / 48_000.0, 2),
        (2.5 / 48_000.0, 2),
        (5.0 / 48_000.0, 5),
        (10.0 / 48_000.0, 10),
        (20.0 / 48_000.0, 20),
        (65_535.0 / 48_000.0, 65_535),
    ];
    for (seconds, raw) in seconds_cases {
        assert_eq!(raw_from_delay_seconds(*seconds).unwrap(), *raw);
    }
    assert_eq!(raw_from_delay_ms(0.5).unwrap(), 24);
    assert_eq!(raw_from_delay_ms(0.0).unwrap(), 0);
    assert!(raw_from_delay_seconds(65_535.5 / 48_000.0).is_err());
    assert!(raw_from_delay_seconds(2.0).is_err());
    assert!(raw_from_delay_seconds(-0.1).is_err());
    assert!(raw_from_delay_seconds(f64::NAN).is_err());
    assert!(raw_from_delay_seconds(f64::INFINITY).is_err());
    assert!(raw_from_delay_ms(-0.1).is_err());
    assert!(raw_from_delay_ms(2000.0).is_err());
}
