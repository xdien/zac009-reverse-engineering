use std::str::FromStr;

use zac009_core::{ChannelId, CoreError, normalize_lanes};

#[test]
fn channel_id_accepts_public_h1_h10_and_maps_to_blocks_0_9() {
    for number in 1..=10_u8 {
        let channel = ChannelId::new(number).expect("valid channel");
        assert_eq!(channel.number(), number);
        assert_eq!(channel.block_index(), number - 1);
        let expected_label = format!("H{number}");
        assert_eq!(channel.label(), expected_label);
        assert_eq!(channel.to_string(), expected_label);

        assert_eq!(
            ChannelId::parse(&number.to_string()).expect("numeric string"),
            channel
        );
        assert_eq!(
            ChannelId::parse(&format!("h{number}")).expect("lowercase H"),
            channel
        );
        assert_eq!(
            ChannelId::parse(&format!("  H{number}  ")).expect("whitespace"),
            channel
        );
        assert_eq!(
            ChannelId::from_str(&format!("H{number:02}")).expect("leading zero"),
            channel
        );
    }
    // Spot-check public/internal mapping.
    let h1 = ChannelId::parse("H1").expect("H1");
    assert_eq!(h1.block_index(), 0);
    let h3 = ChannelId::parse("h3").expect("H3");
    assert_eq!(h3.block_index(), 2);
    let h10 = ChannelId::parse("H10").expect("H10");
    assert_eq!(h10.block_index(), 9);
}

#[test]
fn channel_id_rejects_zero_out_of_range_and_bool_like_inputs() {
    for number in [0_u8, 11, 12, 255] {
        assert!(matches!(
            ChannelId::new(number),
            Err(CoreError::InvalidArgument(_))
        ));
        assert!(matches!(
            ChannelId::parse(&number.to_string()),
            Err(CoreError::InvalidArgument(_))
        ));
    }
    for text in [
        "", " ", "H", "H0", "H11", "H255", "0", "11", "255", "true", "false", "True", "False",
        "H-1", "-1", "+1", "1.0", "H 1", "H1x", "١", "１", "０", "H١",
    ] {
        assert!(
            matches!(ChannelId::parse(text), Err(CoreError::InvalidArgument(_))),
            "{text:?} must be rejected"
        );
    }
}

#[test]
fn routing_lane_normalization_sorts_rejects_duplicates_and_out_of_range() {
    assert_eq!(normalize_lanes(&[]).expect("empty"), Vec::<u8>::new());
    assert_eq!(normalize_lanes(&[7]).expect("single"), vec![7]);
    assert_eq!(
        normalize_lanes(&[7, 0, 2, 5]).expect("sorted"),
        vec![0, 2, 5, 7]
    );
    assert_eq!(
        normalize_lanes(&[0, 1, 2, 3, 4, 5, 6, 7]).expect("all lanes"),
        vec![0, 1, 2, 3, 4, 5, 6, 7]
    );

    for lane in [-1_i64, 8, 9, 100, i64::MIN, i64::MAX] {
        assert!(
            matches!(normalize_lanes(&[lane]), Err(CoreError::InvalidArgument(_))),
            "lane {lane} must be rejected"
        );
    }
    for lanes in [
        vec![0_i64, 0],
        vec![1, 3, 1],
        vec![0, 1, 2, 3, 4, 5, 6, 7, 0],
    ] {
        assert!(
            matches!(normalize_lanes(&lanes), Err(CoreError::InvalidArgument(_))),
            "duplicate lanes {lanes:?} must be rejected"
        );
    }
}
