mod common;

use common::{diffs, from_hex, pattern_block, to_hex};
use zac009_core::CoreError;
use zac009_core::evidence::EvidenceClass;
use zac009_core::fields::crossover::{
    CROSSOVER_FILTER_CODES_PATCHABLE, CROSSOVER_TOGGLES_SUPPORTED, CrossoverField, R32_OFFSET,
    dcp_sanitize_candidate, dcp680_hpf_slope_label, dcp680_lpf_slope_label, dcp680_type_label,
    decode_r32, patch_r32, patch_r32_block, patch_r32_block_named, patch_r32_named,
};

const R32_BASELINE: &str = "3c000001803e0001";

#[test]
fn decode_r32_baseline_and_candidates() {
    let state = decode_r32(&from_hex(R32_BASELINE)).unwrap();
    assert_eq!(to_hex(&state.record), R32_BASELINE);
    assert_eq!((state.hpf_freq.raw, state.hpf_freq.hz), (60, 60));
    assert!(state.hpf_freq.runtime_verified_value);
    assert_eq!(state.hpf_freq.evidence.field, "crossover.hpf_freq");
    assert_eq!(
        state.hpf_freq.evidence.class,
        EvidenceClass::VerifiedRuntime
    );
    let scope = state.hpf_freq.evidence.scope.unwrap();
    assert_eq!(scope.channel, Some("H8"));
    assert_eq!(scope.tested_values, &[60, 1000]);

    assert_eq!(state.hpf_type.raw, 0);
    assert_eq!(state.hpf_type.dcp680_candidate_label, Some("Link_Ril"));
    assert_eq!(state.hpf_type.evidence.field, "crossover.hpf_type_code");
    assert_eq!(state.hpf_type.evidence.class, EvidenceClass::Unknown);

    assert_eq!(state.hpf_slope.raw, 1);
    assert_eq!(state.hpf_slope.dcp680_candidate_label, Some("12dB/Oct"));
    assert_eq!(state.hpf_slope.evidence.field, "crossover.hpf_filter_code");
    assert_eq!(state.hpf_slope.evidence.class, EvidenceClass::Inferred);

    assert_eq!((state.lpf_freq.raw, state.lpf_freq.hz), (16_000, 16_000));
    assert!(state.lpf_freq.runtime_verified_value);
    assert_eq!(state.lpf_freq.evidence.field, "crossover.lpf_freq");
    assert_eq!(
        state.lpf_freq.evidence.class,
        EvidenceClass::VerifiedRuntime
    );
    assert_eq!(
        state.lpf_freq.evidence.scope.unwrap().tested_values,
        &[100, 16_000]
    );

    assert_eq!(state.lpf_type.raw, 0);
    assert_eq!(state.lpf_type.dcp680_candidate_label, Some("Link_Ril"));
    assert_eq!(state.lpf_type.evidence.field, "crossover.lpf_type_code");
    assert_eq!(state.lpf_type.evidence.class, EvidenceClass::Unknown);

    // Mode field obj+0x840 is absent from r32: label is undetermined.
    assert_eq!(state.lpf_slope.raw, 1);
    assert_eq!(state.lpf_slope.dcp680_candidate_label, None);
    assert_eq!(state.lpf_slope.evidence.field, "crossover.lpf_filter_code");
    assert_eq!(state.lpf_slope.evidence.class, EvidenceClass::Unknown);
    assert!(state.lpf_slope.note.contains("mode field is absent"));

    assert!(!state.toggles_supported);
    const {
        assert!(!CROSSOVER_TOGGLES_SUPPORTED);
        assert!(!CROSSOVER_FILTER_CODES_PATCHABLE);
    }

    let block = {
        let mut b = pattern_block(1);
        b[R32_OFFSET..R32_OFFSET + 8].copy_from_slice(&from_hex(R32_BASELINE));
        b
    };
    assert_eq!(decode_r32(&block).unwrap(), state);
    assert!(matches!(
        decode_r32(&[0_u8; 7]),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn dcp680_candidate_labels_and_non_tested_values() {
    assert_eq!(dcp680_type_label(0), Some("Link_Ril"));
    assert_eq!(dcp680_type_label(1), Some("Bessel"));
    assert_eq!(dcp680_type_label(2), Some("Butter_W"));
    assert_eq!(dcp680_type_label(3), None);
    assert_eq!(dcp680_hpf_slope_label(0), Some("6dB/Oct"));
    assert_eq!(dcp680_hpf_slope_label(1), Some("12dB/Oct"));
    assert_eq!(dcp680_hpf_slope_label(2), None);
    assert_eq!(dcp680_lpf_slope_label(0, 0), Some("12dB/Oct"));
    assert_eq!(dcp680_lpf_slope_label(6, 0), Some("48dB/Oct"));
    assert_eq!(dcp680_lpf_slope_label(7, 0), Some("OFF"));
    assert_eq!(dcp680_lpf_slope_label(1, 1), Some("24dB/Oct"));
    assert_eq!(dcp680_lpf_slope_label(2, 1), None);
    assert_eq!(dcp680_lpf_slope_label(1, 2), None);

    let state = decode_r32(&from_hex("78000204401f0407")).unwrap();
    assert_eq!(state.hpf_freq.raw, 120);
    assert!(!state.hpf_freq.runtime_verified_value);
    assert_eq!(state.lpf_freq.raw, 8000);
    assert!(!state.lpf_freq.runtime_verified_value);
    assert_eq!(state.hpf_type.raw, 2);
    assert_eq!(state.hpf_type.dcp680_candidate_label, Some("Butter_W"));
    assert_eq!(state.hpf_type.evidence.class, EvidenceClass::Unknown);
    assert_eq!(state.hpf_slope.raw, 4);
    assert_eq!(state.hpf_slope.dcp680_candidate_label, None);
    assert_eq!(state.hpf_slope.evidence.class, EvidenceClass::Inferred);
    assert_eq!(state.lpf_type.raw, 4);
    assert_eq!(state.lpf_type.dcp680_candidate_label, None);
    assert_eq!(state.lpf_slope.raw, 7);
    assert_eq!(state.lpf_slope.dcp680_candidate_label, None);
}

#[test]
fn patch_r32_exact_and_validation() {
    let old = from_hex(R32_BASELINE);
    assert_eq!(
        to_hex(&patch_r32(&old, CrossoverField::HpfFreq, 120).unwrap()),
        "78000001803e0001"
    );
    assert_eq!(
        to_hex(&patch_r32(&old, CrossoverField::LpfFreq, 8000).unwrap()),
        "3c000001401f0001"
    );
    // Plain patch never auto-applies DCP sanitize/clamp: HPF 60 stays 60.
    assert_eq!(
        patch_r32(&old, CrossoverField::HpfFreq, 60)
            .unwrap()
            .as_slice(),
        old.as_slice()
    );
    assert_eq!(
        to_hex(&patch_r32_named(&old, "hpf_freq", 120).unwrap()),
        "78000001803e0001"
    );

    for field in [
        "hpf_type",
        "hpf_slope",
        "hpf_type_code",
        "hpf_filter_code",
        "lpf_type",
        "lpf_slope",
        "lpf_type_code",
        "lpf_filter_code",
        "hpf_oct",
        "lpf_oct",
    ] {
        assert!(
            matches!(
                patch_r32_named(&old, field, 1),
                Err(CoreError::UnsupportedField(_))
            ),
            "{field} must not be patchable"
        );
    }
    assert!(matches!(
        patch_r32_named(&old, "unknown", 1),
        Err(CoreError::UnknownField(_))
    ));

    for (field, bad) in [
        (CrossoverField::HpfFreq, 0),
        (CrossoverField::HpfFreq, 20_001),
        (CrossoverField::HpfFreq, -1),
        (CrossoverField::LpfFreq, 0),
        (CrossoverField::LpfFreq, 20_001),
        (CrossoverField::LpfFreq, 65_536),
    ] {
        assert!(
            patch_r32(&old, field, bad).is_err(),
            "{field:?} {bad} should be rejected"
        );
    }
    assert!(matches!(
        patch_r32(&old[..7], CrossoverField::HpfFreq, 120),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn patch_r32_preserves_unproven_bytes_and_block_rmw() {
    let old = from_hex("3c000205803e0407");
    assert_eq!(
        to_hex(&patch_r32(&old, CrossoverField::HpfFreq, 120).unwrap()),
        "78000205803e0407"
    );
    assert_eq!(
        to_hex(&patch_r32(&old, CrossoverField::LpfFreq, 8000).unwrap()),
        "3c000205401f0407"
    );

    let mut block = pattern_block(4);
    block[R32_OFFSET..R32_OFFSET + 8].copy_from_slice(&old);
    let patched = patch_r32_block(&block, CrossoverField::HpfFreq, 120).unwrap();
    assert_eq!(patched.len(), 296);
    assert_eq!(diffs(&block, &patched), vec![R32_OFFSET]);
    assert_eq!(
        &patched[R32_OFFSET..R32_OFFSET + 8],
        from_hex("78000205803e0407").as_slice()
    );
    assert_eq!(&patched[..R32_OFFSET], &block[..R32_OFFSET]);
    assert_eq!(&patched[R32_OFFSET + 8..], &block[R32_OFFSET + 8..]);

    let lpf_block = patch_r32_block_named(&block, "lpf_freq", 8000).unwrap();
    assert_eq!(
        diffs(&block, &lpf_block),
        vec![R32_OFFSET + 4, R32_OFFSET + 5]
    );
    assert_eq!(
        &lpf_block[R32_OFFSET..R32_OFFSET + 8],
        from_hex("3c000205401f0407").as_slice()
    );
    assert!(matches!(
        patch_r32_block(&block[..295], CrossoverField::HpfFreq, 120),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn dcp_sanitize_candidate_boundaries() {
    assert_eq!(
        to_hex(&dcp_sanitize_candidate(&from_hex("0000000000000000")).unwrap()),
        "e8030000204e0000"
    );
    let equal = from_hex("e8030000e8030000");
    assert_eq!(dcp_sanitize_candidate(&equal).unwrap(), equal);
    assert_eq!(
        to_hex(&dcp_sanitize_candidate(&from_hex("e8030000e7030000")).unwrap()),
        "e8030000204e0000"
    );
    assert_eq!(
        to_hex(&dcp_sanitize_candidate(&from_hex("3c000007803e0007")).unwrap()),
        "e8030006803e0007"
    );
    let no_type_clamp = from_hex("e8030500204e0507");
    assert_eq!(
        dcp_sanitize_candidate(&no_type_clamp).unwrap(),
        no_type_clamp
    );

    let mut block = pattern_block(8);
    block[R32_OFFSET..R32_OFFSET + 8].copy_from_slice(&from_hex("3c000007803e0007"));
    let out = dcp_sanitize_candidate(&block).unwrap();
    assert_eq!(out.len(), 296);
    assert_eq!(
        &out[R32_OFFSET..R32_OFFSET + 8],
        from_hex("e8030006803e0007").as_slice()
    );
    assert_eq!(&out[..R32_OFFSET], &block[..R32_OFFSET]);
    assert_eq!(&out[R32_OFFSET + 8..], &block[R32_OFFSET + 8..]);

    assert!(dcp_sanitize_candidate(&[1, 2, 3]).is_err());
}
