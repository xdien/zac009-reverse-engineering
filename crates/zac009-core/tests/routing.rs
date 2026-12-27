mod common;

use common::{diffs, from_hex, pattern_block, to_hex};
use zac009_core::CoreError;
use zac009_core::evidence::EvidenceClass;
use zac009_core::fields::routing::{
    LANES, LaneSideHypothesis, R33_OFFSET, decode_lane, decode_r33, decode_r33_block, extract_r33,
    lane_side_hypothesis, patch_r33, patch_r33_block, patch_r33_block_conservative,
    patch_r33_conservative, route_pattern_hypothesis, validate_lane_conservative,
    validate_r33_payload_conservative,
};

#[test]
fn decode_r33_full_on_row_and_hypothesis_labels() {
    let row = decode_r33(&from_hex("6464646464646464"), Some(7)).unwrap();
    assert_eq!(row.output, Some(7));
    assert_eq!(to_hex(&row.record), "6464646464646464");
    assert_eq!(row.lanes.len(), LANES);
    assert_eq!(row.active_lanes, vec![0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(row.off_lanes, Vec::<usize>::new());
    assert_eq!(row.outside_verified_values, Vec::<(usize, u8)>::new());
    for (index, lane) in row.lanes.iter().enumerate() {
        assert_eq!(lane.index, index);
        assert_eq!(lane.raw, 100);
        assert_eq!(lane.physical_percent_candidate, Some(100.0));
        assert!(lane.in_candidate_range);
        assert!(lane.in_conservative_verified_values);
        assert_eq!(lane.evidence.field, "routing.lanes");
        assert_eq!(lane.evidence.class, EvidenceClass::VerifiedRuntime);
        let scope = lane.evidence.scope.unwrap();
        assert_eq!(scope.channel, Some("H8"));
        assert_eq!(scope.tested_values, &[0, 100]);
        assert_eq!(lane.semantics_evidence.field, "routing.lane_semantics");
        assert_eq!(lane.semantics_evidence.class, EvidenceClass::Inferred);
        let expected = if index % 2 == 0 {
            LaneSideHypothesis::LeftHypothesis
        } else {
            LaneSideHypothesis::RightHypothesis
        };
        assert_eq!(lane.side_hypothesis, expected);
    }
}

#[test]
fn decode_r33_sparse_row_and_outside_values() {
    let row = decode_r33(&from_hex("0000000000640000"), None).unwrap();
    assert_eq!(row.active_lanes, vec![5]);
    assert_eq!(row.off_lanes, vec![0, 1, 2, 3, 4, 6, 7]);
    assert_eq!(row.lanes[5].raw, 100);
    assert_eq!(row.outside_verified_values, Vec::<(usize, u8)>::new());

    // 50 is inside candidate 0..100 but outside conservative {0x00, 0x64}.
    let mid = decode_r33(&from_hex("3264000000000000"), None).unwrap();
    assert_eq!(mid.lanes[0].raw, 50);
    assert_eq!(mid.lanes[0].physical_percent_candidate, Some(50.0));
    assert!(mid.lanes[0].in_candidate_range);
    assert!(!mid.lanes[0].in_conservative_verified_values);
    assert_eq!(mid.outside_verified_values, vec![(0, 50)]);
    assert_eq!(mid.active_lanes, vec![1]);

    // 101 is outside the 0..100 candidate range entirely.
    let high = decode_r33(&from_hex("6564000000000000"), None).unwrap();
    assert_eq!(high.lanes[0].raw, 101);
    assert_eq!(high.lanes[0].physical_percent_candidate, None);
    assert!(!high.lanes[0].in_candidate_range);
    assert!(!high.lanes[0].in_conservative_verified_values);
    assert_eq!(high.outside_verified_values, vec![(0, 101)]);
}

#[test]
fn decode_lane_grid_and_hypotheses() {
    let record = from_hex("0064000000000000");
    let lane0 = decode_lane(&record, 0).unwrap();
    assert_eq!(lane0.raw, 0);
    assert_eq!(lane0.physical_percent_candidate, Some(0.0));
    assert!(lane0.in_conservative_verified_values);
    let lane1 = decode_lane(&record, 1).unwrap();
    assert_eq!(lane1.raw, 100);
    assert_eq!(lane1.side_hypothesis, LaneSideHypothesis::RightHypothesis);

    for lane in [0_i64, 2, 4, 6] {
        assert_eq!(
            lane_side_hypothesis(lane).unwrap(),
            LaneSideHypothesis::LeftHypothesis
        );
    }
    for lane in [1_i64, 3, 5, 7] {
        assert_eq!(
            lane_side_hypothesis(lane).unwrap(),
            LaneSideHypothesis::RightHypothesis
        );
    }
    assert_eq!(
        LaneSideHypothesis::LeftHypothesis.as_str(),
        "left-hypothesis"
    );
    assert_eq!(
        LaneSideHypothesis::RightHypothesis.as_str(),
        "right-hypothesis"
    );
    for bad in [-1_i64, 8] {
        assert!(lane_side_hypothesis(bad).is_err());
        assert!(decode_lane(&record, bad).is_err());
    }
    assert!(matches!(
        decode_lane(&from_hex("00"), 0),
        Err(CoreError::InvalidLength { .. })
    ));
    assert!(decode_r33(&from_hex("0000000000000000"), Some(10)).is_err());
}

#[test]
fn route_pattern_hypothesis_golden() {
    assert_eq!(
        to_hex(&route_pattern_hypothesis("left").unwrap()),
        "6400640064006400"
    );
    assert_eq!(
        to_hex(&route_pattern_hypothesis("right").unwrap()),
        "0064006400640064"
    );
    assert_eq!(
        to_hex(&route_pattern_hypothesis("none").unwrap()),
        "0000000000000000"
    );
    assert!(route_pattern_hypothesis("both").is_err());
}

#[test]
fn patch_r33_exact_and_validation() {
    let old = from_hex("6464646464646464");
    assert_eq!(
        to_hex(&patch_r33(&old, 0, 0x32).unwrap()),
        "3264646464646464"
    );
    assert_eq!(to_hex(&patch_r33(&old, 7, 0).unwrap()), "6464646464646400");
    assert_eq!(patch_r33(&old, 0, 100).unwrap().as_slice(), old.as_slice());
    for (lane, value) in [(8_i64, 1_i64), (-1, 1), (0, 101), (0, -1)] {
        assert!(patch_r33(&old, lane, value).is_err());
    }
    assert!(matches!(
        patch_r33(&old[..7], 0, 0),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn conservative_policy_preserves_unrelated_bytes_and_rejects_unknown() {
    let all_on = from_hex("6464646464646464");
    assert_eq!(
        to_hex(&patch_r33_conservative(&all_on, 0, 0).unwrap()),
        "0064646464646464"
    );
    assert_eq!(
        to_hex(&patch_r33_conservative(&all_on, 7, 0).unwrap()),
        "6464646464646400"
    );
    assert_eq!(
        patch_r33_conservative(&all_on, 0, 100).unwrap().as_slice(),
        all_on.as_slice()
    );
    assert!(matches!(
        patch_r33_conservative(&all_on, 0, 50),
        Err(CoreError::PolicyViolation(_))
    ));
    assert!(patch_r33_conservative(&all_on, 0, 101).is_err());

    // A pre-existing non-conservative lane is rejected, not silently rewritten.
    let dirty = from_hex("3264646464646464");
    assert!(matches!(
        patch_r33_conservative(&dirty, 1, 0),
        Err(CoreError::PolicyViolation(_))
    ));
    assert!(validate_r33_payload_conservative(&all_on).is_ok());
    assert!(validate_r33_payload_conservative(&from_hex("0000000000000000")).is_ok());
    assert!(validate_r33_payload_conservative(&dirty).is_err());
    assert!(validate_r33_payload_conservative(&from_hex("6464646464646465")).is_err());
    assert!(validate_r33_payload_conservative(&from_hex("00")).is_err());
    assert_eq!(validate_lane_conservative(0).unwrap(), 0);
    assert_eq!(validate_lane_conservative(100).unwrap(), 100);
    assert!(validate_lane_conservative(50).is_err());
    assert!(validate_lane_conservative(-1).is_err());
    assert!(validate_lane_conservative(256).is_err());
}

#[test]
fn patch_r33_block_rmw_preserves_other_295_bytes() {
    let mut block = pattern_block(13);
    block[R33_OFFSET..R33_OFFSET + 8].copy_from_slice(&from_hex("6464646464646464"));
    let patched = patch_r33_block(&block, 0, 0).unwrap();
    assert_eq!(patched.len(), 296);
    assert_eq!(diffs(&block, &patched), vec![R33_OFFSET]);
    assert_eq!(
        to_hex(&patched[R33_OFFSET..R33_OFFSET + 8]),
        "0064646464646464"
    );
    assert_eq!(&patched[..R33_OFFSET], &block[..R33_OFFSET]);
    assert_eq!(&patched[R33_OFFSET + 8..], &block[R33_OFFSET + 8..]);
    assert_eq!(extract_r33(&block).unwrap(), [0x64; 8]);
    assert_eq!(
        decode_r33_block(&block, Some(7))
            .unwrap()
            .active_lanes
            .len(),
        8
    );

    let conservative = patch_r33_block_conservative(&block, 3, 0).unwrap();
    assert_eq!(diffs(&block, &conservative), vec![R33_OFFSET + 3]);
    assert_eq!(
        &conservative[R33_OFFSET..R33_OFFSET + 8],
        from_hex("6464640064646464").as_slice()
    );
    assert!(matches!(
        patch_r33_block_conservative(&block, 3, 50),
        Err(CoreError::PolicyViolation(_))
    ));
    assert!(patch_r33_block(&block[..295], 0, 0).is_err());
    assert!(extract_r33(&block[..295]).is_err());
}
