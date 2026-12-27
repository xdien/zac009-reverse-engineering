mod common;

use common::{diffs, from_hex, pattern_block, to_hex};
use zac009_core::CoreError;
use zac009_core::evidence::{EvidenceClass, LegacyConfidence};
use zac009_core::fields::output::{
    OutputField, R31_OFFSET, decode_enable, decode_output, decode_polarity, encode_enable,
    encode_polarity, output_gain_db_to_raw_verified, output_gain_raw_to_db,
    output_level_db_to_raw_candidate, patch_r31, patch_r31_block, patch_r31_block_named,
    patch_r31_gain_db_verified, patch_r31_named,
};

const R31_BASELINE: &str = "0100580200000006";

#[test]
fn decode_r31_baseline_golden() {
    let state = decode_output(&from_hex(R31_BASELINE)).unwrap();
    assert_eq!(to_hex(&state.record), R31_BASELINE);

    assert_eq!(state.enable.raw, 1);
    assert_eq!(state.enable.enabled, Some(true));
    assert_eq!(state.enable.legacy_display, "On");
    assert!(state.enable.within_verified_values);
    assert_eq!(state.enable.evidence.field, "output.enable");
    assert_eq!(state.enable.evidence.class, EvidenceClass::VerifiedRuntime);
    let scope = state.enable.evidence.scope.unwrap();
    assert_eq!(scope.channel, Some("H8"));
    assert_eq!(scope.block, Some(7));
    assert_eq!(scope.record, Some(31));
    assert_eq!(scope.tested_values, &[0, 1]);

    assert_eq!(state.polarity.raw, 0);
    assert_eq!(state.polarity.inverted, Some(false));
    assert_eq!(state.polarity.label, "Normal");
    assert_eq!(state.polarity.legacy_sdk_label, Some("Pol+"));
    assert!(state.polarity.within_verified_values);
    assert_eq!(state.polarity.evidence.field, "output.polarity");
    assert_eq!(
        state.polarity.evidence.class,
        EvidenceClass::VerifiedRuntime
    );
    let scope = state.polarity.evidence.scope.unwrap();
    assert_eq!(scope.channel, Some("H3"));
    assert_eq!(scope.block, Some(2));
    assert_eq!(scope.record, Some(31));
    assert_eq!(scope.tested_values, &[0, 1]);

    assert_eq!(state.gain.raw, 600);
    assert_eq!(state.gain.gain_db, 0.0);
    assert_eq!(state.gain.panel_level, 60.0);
    assert!(state.gain.in_verified_window);
    assert_eq!(state.gain.evidence.field, "output.gain");
    assert_eq!(state.gain.evidence.class, EvidenceClass::VerifiedRuntime);
    let scope = state.gain.evidence.scope.unwrap();
    assert_eq!(scope.channel, Some("H8"));
    assert_eq!(scope.tested_range.unwrap().min, 480);
    assert_eq!(scope.tested_range.unwrap().max, 600);

    assert_eq!(state.time.raw, 0);
    assert_eq!(state.time.dcp680.delay_ms, 0.0);
    assert_eq!(state.time.dcp680.display, "0.0 ms");
    assert_eq!(
        state.time.dcp680.legacy_confidence,
        LegacyConfidence::UnverifiedPeer
    );
    assert_eq!(state.time.dcp680.evidence.class, EvidenceClass::Inferred);
    assert!(state.time.dcp680.hypothesis.contains("DCP680"));
    assert_eq!(state.time.dcp680_hypothesis_ms, 0.0);
    assert_eq!(state.time.inferred_delay_seconds, 0.0);
    assert_eq!(state.time.inferred_delay_ms, 0.0);
    assert!(state.time.runtime_verified_value);
    assert_eq!(
        state.time.functional_evidence.class,
        EvidenceClass::VerifiedRuntime
    );
    assert_eq!(
        state.time.functional_evidence.scope.unwrap().tested_values,
        &[0, 5, 10, 20]
    );
    assert_eq!(state.time.encoding_evidence.class, EvidenceClass::Inferred);
    assert_eq!(state.time.max_delay_evidence.class, EvidenceClass::Unknown);
    assert_eq!(
        state.time.persistence_evidence.class,
        EvidenceClass::Unknown
    );

    assert_eq!(state.eq_on_raw, 0);
    assert_eq!(state.eq_preset_raw, 6);
    assert_eq!(state.unknown_bytes(), [0, 6]);
    assert_eq!(state.eq_on_evidence.class, EvidenceClass::Unknown);
    assert_eq!(state.eq_preset_evidence.class, EvidenceClass::Unknown);
}

#[test]
fn decode_r31_from_296_byte_block_matches_record() {
    let state = decode_output(&from_hex(R31_BASELINE)).unwrap();
    let mut block = pattern_block(3);
    block[R31_OFFSET..R31_OFFSET + 8].copy_from_slice(&from_hex(R31_BASELINE));
    let from_block = decode_output(&block).unwrap();
    assert_eq!(from_block, state);
    assert!(matches!(
        decode_output(&[0_u8; 7]),
        Err(CoreError::InvalidLength { .. })
    ));
    assert!(matches!(
        decode_output(&[0_u8; 100]),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn decode_r31_task5_layout_and_unknown_values() {
    let dcp = decode_output(&from_hex("0101580200000100")).unwrap();
    assert_eq!((dcp.polarity.raw, dcp.polarity.label), (1, "Reverse"));
    assert_eq!(dcp.polarity.inverted, Some(true));
    assert_eq!(dcp.polarity.legacy_sdk_label, Some("Pol-"));
    assert_eq!(dcp.eq_on_raw, 1);
    assert_eq!(dcp.eq_preset_raw, 0);
    assert_eq!(dcp.unknown_bytes(), [1, 0]);
    assert_eq!(dcp.eq_on_evidence.class, EvidenceClass::Unknown);
    assert_eq!(dcp.eq_preset_evidence.class, EvidenceClass::Unknown);

    let state = decode_output(&from_hex("0101580200000006")).unwrap();
    assert_eq!(state.polarity.legacy_sdk_label, Some("Pol-"));
    assert_eq!(state.eq_on_raw, 0);
    assert_eq!(state.eq_preset_raw, 6);

    // Unknown/non-tested raw values are flagged, never promoted.
    let unknown = decode_output(&from_hex("0202580200000006")).unwrap();
    assert_eq!(unknown.enable.raw, 2);
    assert_eq!(unknown.enable.enabled, None);
    assert_eq!(unknown.enable.legacy_display, "unknown");
    assert!(!unknown.enable.within_verified_values);
    assert_eq!(unknown.polarity.raw, 2);
    assert_eq!(unknown.polarity.inverted, None);
    assert_eq!(unknown.polarity.label, "UNKNOWN");
    assert_eq!(unknown.polarity.legacy_sdk_label, None);
    assert!(!unknown.polarity.within_verified_values);

    let outside = decode_output(&from_hex("0100590200000006")).unwrap();
    assert_eq!(outside.gain.raw, 601);
    assert_eq!(outside.gain.gain_db, 0.1);
    assert!(!outside.gain.in_verified_window);

    // raw 420 -> DCP 330.0 ms, inferred 420/48000 s, not H3-tested safe.
    let time = decode_output(&from_hex("01005802a4010006")).unwrap();
    assert_eq!(time.time.raw, 420);
    assert_eq!(time.time.dcp680_hypothesis_ms, 330.0);
    assert_eq!(time.time.dcp680.display, "330.0 ms");
    assert_eq!(time.time.inferred_delay_seconds, 420.0 / 48_000.0);
    assert!(!time.time.runtime_verified_value);
}

#[test]
fn patch_r31_exact_known_frames() {
    let old = from_hex(R31_BASELINE);
    let cases: &[(i64, &str)] = &[
        (570, "01003a0200000006"),
        (540, "01001c0200000006"),
        (480, "0100e00100000006"),
        (600, R31_BASELINE),
        (0, "0100000000000006"),
        (601, "0100590200000006"),
    ];
    for (raw, expected) in cases {
        assert_eq!(
            to_hex(&patch_r31(&old, OutputField::Level, *raw).unwrap()),
            *expected
        );
        assert_eq!(
            to_hex(&patch_r31_named(&old, "level", *raw).unwrap()),
            *expected
        );
    }
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Enable, 0).unwrap()),
        "0000580200000006"
    );
    assert_eq!(
        patch_r31(&old, OutputField::Enable, 1).unwrap(),
        old.as_slice()
    );
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Polarity, 1).unwrap()),
        "0101580200000006"
    );
    assert_eq!(
        patch_r31(&old, OutputField::Polarity, 0).unwrap(),
        old.as_slice()
    );
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Time, 10).unwrap()),
        "010058020a000006"
    );
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Time, 20).unwrap()),
        "0100580214000006"
    );
}

#[test]
fn patch_r31_preserves_unknown_bytes_and_rejects_bad_input() {
    let old = from_hex("010158020a005aa5");
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Level, 480).unwrap()),
        "0101e0010a005aa5"
    );
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Time, 20).unwrap()),
        "0101580214005aa5"
    );
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Enable, 0).unwrap()),
        "000158020a005aa5"
    );
    assert_eq!(
        to_hex(&patch_r31(&old, OutputField::Polarity, 0).unwrap()),
        "010058020a005aa5"
    );
    assert_eq!(old[6..], [0x5A, 0xA5]);

    for (field, value) in [
        (OutputField::Enable, 2),
        (OutputField::Enable, -1),
        (OutputField::Polarity, 2),
        (OutputField::Polarity, -1),
        (OutputField::Level, 70_000),
        (OutputField::Level, -1),
        (OutputField::Time, 65_536),
        (OutputField::Time, -1),
    ] {
        assert!(
            patch_r31(&old, field, value).is_err(),
            "{field:?} {value} should be rejected"
        );
    }
    assert!(matches!(
        patch_r31(&old[..7], OutputField::Level, 600),
        Err(CoreError::InvalidLength { .. })
    ));
    assert!(matches!(
        patch_r31_named(&old, "bogus", 1),
        Err(CoreError::UnknownField(_))
    ));
    for field in ["eq_on", "eq_preset", "flag6", "ver7"] {
        assert!(
            matches!(
                OutputField::parse(field),
                Err(CoreError::UnsupportedField(_))
            ),
            "{field} must stay UNKNOWN/unsupported"
        );
    }
}

#[test]
fn patch_r31_block_rmw_preserves_other_bytes() {
    let mut block = pattern_block(9);
    block[R31_OFFSET..R31_OFFSET + 8].copy_from_slice(&from_hex("010158020a005aa5"));
    let patched = patch_r31_block(&block, OutputField::Level, 480).unwrap();
    assert_eq!(patched.len(), 296);
    assert_eq!(
        diffs(&block, &patched),
        vec![R31_OFFSET + 2, R31_OFFSET + 3]
    );
    assert_eq!(
        to_hex(&patched[R31_OFFSET..R31_OFFSET + 8]),
        "0101e0010a005aa5"
    );
    assert_eq!(&patched[..R31_OFFSET], &block[..R31_OFFSET]);
    assert_eq!(&patched[R31_OFFSET + 8..], &block[R31_OFFSET + 8..]);

    let time_patched = patch_r31_block_named(&block, "time", 20).unwrap();
    assert_eq!(diffs(&block, &time_patched), vec![R31_OFFSET + 4]);
    assert_eq!(&time_patched[R31_OFFSET + 6..R31_OFFSET + 8], &[0x5A, 0xA5]);

    assert!(matches!(
        patch_r31_block(&block[..295], OutputField::Level, 480),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn output_enable_and_polarity_encoding_maps() {
    assert_eq!(encode_enable(true), 1);
    assert_eq!(encode_enable(false), 0);
    assert_eq!(decode_enable(0), Some(false));
    assert_eq!(decode_enable(1), Some(true));
    assert_eq!(decode_enable(2), None);
    assert_eq!(decode_enable(0xFF), None);
    assert_eq!(encode_polarity(false), 0);
    assert_eq!(encode_polarity(true), 1);
    assert_eq!(decode_polarity(0), Some(false));
    assert_eq!(decode_polarity(1), Some(true));
    assert_eq!(decode_polarity(2), None);
}

#[test]
fn output_gain_conversion_golden_and_rounding() {
    let raw_to_db: &[(i64, f64)] = &[
        (0, -60.0),
        (1, -59.9),
        (479, -12.1),
        (480, -12.0),
        (593, -0.7),
        (600, 0.0),
        (601, 0.1),
        (1200, 60.0),
        (65_535, 6493.5),
    ];
    for (raw, expected) in raw_to_db {
        assert_eq!(output_gain_raw_to_db(*raw).unwrap(), *expected);
    }
    for bad in [-1, 65_536] {
        assert!(output_gain_raw_to_db(bad).is_err());
    }

    // Python `int(round(600 + gain_db * 10.0))` rounding with ties to even.
    let db_to_raw: &[(f64, u16)] = &[
        (-12.0, 480),
        (-12.05, 480),
        (-11.95, 480),
        (-6.0, 540),
        (-5.95, 540),
        (-0.7, 593),
        (-0.65, 594),
        (-0.05, 600),
        (0.0, 600),
        (0.05, 600),
    ];
    for (db, expected) in db_to_raw {
        assert_eq!(output_gain_db_to_raw_verified(*db).unwrap(), *expected);
    }
    assert!(output_gain_db_to_raw_verified(0.1).is_err());
    assert!(output_gain_db_to_raw_verified(-12.1).is_err());
    assert!(output_gain_db_to_raw_verified(f64::NAN).is_err());
    assert!(output_gain_db_to_raw_verified(f64::INFINITY).is_err());
    assert!(output_gain_db_to_raw_verified(f64::NEG_INFINITY).is_err());

    // Candidate helper mirrors output.py `(db + 60.0) * 10.0` over u16.
    let candidate: &[(f64, u16)] = &[
        (-12.1, 479),
        (-0.65, 594),
        (-0.05, 600),
        (0.05, 600),
        (0.1, 601),
        (100.0, 1600),
        (6450.0, 65_100),
    ];
    for (db, expected) in candidate {
        assert_eq!(output_level_db_to_raw_candidate(*db).unwrap(), *expected);
    }
    assert!(output_level_db_to_raw_candidate(7000.0).is_err());
    assert!(output_level_db_to_raw_candidate(f64::NAN).is_err());
    assert!(output_level_db_to_raw_candidate(f64::INFINITY).is_err());
}

#[test]
fn patch_r31_gain_db_policy_rejects_instead_of_clamping() {
    let old = from_hex(R31_BASELINE);
    assert_eq!(
        to_hex(&patch_r31_gain_db_verified(&old, -12.0).unwrap()),
        "0100e00100000006"
    );
    assert_eq!(
        to_hex(&patch_r31_gain_db_verified(&old, -6.0).unwrap()),
        "01001c0200000006"
    );
    assert_eq!(
        to_hex(&patch_r31_gain_db_verified(&old, -0.7).unwrap()),
        "0100510200000006"
    );
    assert_eq!(
        patch_r31_gain_db_verified(&old, 0.0).unwrap(),
        old.as_slice()
    );
    assert!(patch_r31_gain_db_verified(&old, 0.1).is_err());
    assert!(patch_r31_gain_db_verified(&old, -12.1).is_err());
    assert!(patch_r31_gain_db_verified(&old, f64::NAN).is_err());
    assert!(patch_r31_gain_db_verified(&old, f64::INFINITY).is_err());
}
