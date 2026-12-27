mod common;

use common::{from_hex, to_hex};
use zac009_core::CoreError;
use zac009_core::evidence::{EvidenceClass, LegacyConfidence};
use zac009_core::fields::globals::{
    G0Field, G1Field, GLOBAL_DEVICE_WRITES_SUPPORTED, decode_g0, decode_g1, decode_g2,
    decode_globals, patch_g0, patch_g0_named, patch_g1, patch_g1_named, patch_g2,
};

const G0: &str = "0400010000000000";
const G1: &str = "3c00190000320100";
const G2: &str = "060c0f1216170000";

#[test]
fn decode_g0_defaults_and_evidence_axes() {
    let state = decode_g0(&from_hex(G0)).unwrap();
    assert_eq!(to_hex(&state.raw), G0);
    assert_eq!(state.mode.raw, 4);
    assert_eq!(state.mode.label, "UNKNOWN");
    assert_eq!(state.mode.source_name, None);
    assert_eq!(
        state.mode.legacy_confidence,
        LegacyConfidence::VerifiedStatic
    );
    assert_eq!(state.mode.evidence.field, "source.g0_0");
    assert_eq!(state.mode.evidence.class, EvidenceClass::Unknown);

    assert_eq!(state.unknown1.raw, 0);
    assert_eq!(
        state.unknown1.legacy_confidence,
        LegacyConfidence::UnverifiedData
    );
    assert_eq!(state.unknown1.evidence.class, EvidenceClass::Unknown);

    assert_eq!(state.flags.raw, 1);
    assert!(state.flags.boot_ready_bit0);
    assert!(!state.flags.peer_status_bit1);
    assert_eq!(
        state.flags.legacy_confidence,
        LegacyConfidence::VerifiedStatic
    );
    assert_eq!(state.flags.evidence.field, "source.g0_flags");
    assert_eq!(state.flags.evidence.class, EvidenceClass::VerifiedStatic);

    assert_eq!(state.field3.raw, 0);
    assert_eq!(state.reserved4_7, [0, 0, 0, 0]);
    assert_eq!(state.reserved4_7_evidence.class, EvidenceClass::Unknown);

    let flags3 = decode_g0(&from_hex("0400030000000000")).unwrap();
    assert!(flags3.flags.boot_ready_bit0);
    assert!(flags3.flags.peer_status_bit1);
    let flags2 = decode_g0(&from_hex("0400020000000000")).unwrap();
    assert!(!flags2.flags.boot_ready_bit0);
    assert!(flags2.flags.peer_status_bit1);

    assert!(matches!(
        decode_g0(&from_hex("04000100")),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn decode_g1_defaults_master_volume_window_and_gate() {
    let state = decode_g1(&from_hex(G1)).unwrap();
    assert_eq!(to_hex(&state.raw), G1);
    assert_eq!(state.level.raw, 60);
    assert_eq!(state.level.panel_level, 60.0);
    assert_eq!(state.level.gain_db_approximation, -6);
    assert!(state.level.in_runtime_verified_window);
    assert_eq!(
        state.level.legacy_confidence,
        LegacyConfidence::UnverifiedPeer
    );
    assert_eq!(state.level.evidence.field, "master_volume");
    assert_eq!(state.level.evidence.class, EvidenceClass::VerifiedRuntime);
    let scope = state.level.evidence.scope.unwrap();
    assert_eq!(scope.channel, Some("H8"));
    assert_eq!(scope.tested_range.unwrap().min, 48);
    assert_eq!(scope.tested_range.unwrap().max, 66);

    assert_eq!(state.unknown2.raw, 25);
    assert_eq!(state.unknown2.evidence.class, EvidenceClass::Unknown);
    assert_eq!(state.unknown3_4, [0, 0]);
    assert_eq!(state.unknown3_4_evidence.class, EvidenceClass::Unknown);
    assert_eq!(state.unknown5.raw, 50);
    assert_eq!(state.unknown5.evidence.class, EvidenceClass::Unknown);
    assert_eq!(state.gate.raw, 1);
    assert!(state.gate.open);
    assert_eq!(
        state.gate.legacy_confidence,
        LegacyConfidence::VerifiedStatic
    );
    assert_eq!(state.gate.evidence.field, "globals.g1_gate");
    assert_eq!(state.gate.evidence.class, EvidenceClass::VerifiedStatic);
    assert_eq!(state.unknown7.raw, 0);
    assert_eq!(state.unknown7.evidence.class, EvidenceClass::Unknown);

    let raw66 = decode_g1(&from_hex("4200190000320100")).unwrap();
    assert_eq!(raw66.level.raw, 66);
    assert!(raw66.level.in_runtime_verified_window);
    assert_eq!(raw66.level.gain_db_approximation, 0);
    let raw48 = decode_g1(&from_hex("3000190000320100")).unwrap();
    assert_eq!(raw48.level.gain_db_approximation, -18);
    assert!(raw48.level.in_runtime_verified_window);
    let raw47 = decode_g1(&from_hex("2f00190000320100")).unwrap();
    assert!(!raw47.level.in_runtime_verified_window);
    let raw67 = decode_g1(&from_hex("4300190000320100")).unwrap();
    assert!(!raw67.level.in_runtime_verified_window);
    let gate_zero = decode_g1(&from_hex("3c00190000320000")).unwrap();
    assert!(!gate_zero.gate.open);

    assert!(decode_g1(&from_hex("3c00")).is_err());
}

#[test]
fn decode_g2_and_globals_blob() {
    let g2 = decode_g2(&from_hex(G2)).unwrap();
    assert_eq!(to_hex(&g2.raw), G2);
    assert_eq!(g2.evidence.field, "globals.g2");
    assert_eq!(g2.evidence.class, EvidenceClass::Unknown);

    let blob = format!("{G0}{G1}{G2}");
    let globals = decode_globals(&from_hex(&blob)).unwrap();
    assert_eq!(to_hex(&globals.raw), blob);
    assert_eq!(globals.g0, decode_g0(&from_hex(G0)).unwrap());
    assert_eq!(globals.g1, decode_g1(&from_hex(G1)).unwrap());
    assert_eq!(globals.g2, g2);

    assert!(decode_g2(&from_hex("060c")).is_err());
    assert!(matches!(
        decode_globals(&from_hex("0400")),
        Err(CoreError::InvalidLength { .. })
    ));
    assert!(matches!(
        decode_globals(&from_hex(&blob)[..23]),
        Err(CoreError::InvalidLength { .. })
    ));
    const {
        assert!(!GLOBAL_DEVICE_WRITES_SUPPORTED);
    }
}

#[test]
fn patch_g0_rmw_preserves_unknown_bytes_and_validates_ranges() {
    let g0 = from_hex(G0);
    assert_eq!(
        patch_g0(&g0, G0Field::Mode, 4).unwrap().as_slice(),
        g0.as_slice()
    );
    assert_eq!(
        to_hex(&patch_g0(&g0, G0Field::Mode, 2).unwrap()),
        "0200010000000000"
    );
    assert_eq!(
        to_hex(&patch_g0_named(&g0, "flags", 3).unwrap()),
        "0400030000000000"
    );
    assert_eq!(
        to_hex(&patch_g0_named(&g0, "field3", 7).unwrap()),
        "0400010700000000"
    );

    let dirty = from_hex("0400010011223344");
    assert_eq!(
        to_hex(&patch_g0(&dirty, G0Field::Flags, 3).unwrap()),
        "0400030011223344"
    );
    assert_eq!(
        to_hex(&patch_g0(&dirty, G0Field::Mode, 2).unwrap()),
        "0200010011223344"
    );
    assert_eq!(
        to_hex(&patch_g0(&dirty, G0Field::Field3, 7).unwrap()),
        "0400010711223344"
    );

    for (field, value) in [
        (G0Field::Mode, 6),
        (G0Field::Mode, -1),
        (G0Field::Flags, 256),
        (G0Field::Flags, -1),
        (G0Field::Field3, 256),
    ] {
        assert!(patch_g0(&g0, field, value).is_err());
    }
    for field in ["unknown1", "reserved4_7"] {
        assert!(matches!(
            patch_g0_named(&g0, field, 1),
            Err(CoreError::UnsupportedField(_))
        ));
    }
    assert!(matches!(
        patch_g0_named(&g0, "bogus", 1),
        Err(CoreError::UnknownField(_))
    ));
    assert!(matches!(
        patch_g0(&g0[..7], G0Field::Mode, 2),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn patch_g1_rmw_preserves_unknown_bytes_and_validates_ranges() {
    let g1 = from_hex(G1);
    assert_eq!(
        patch_g1(&g1, G1Field::Level, 60).unwrap().as_slice(),
        g1.as_slice()
    );
    assert_eq!(
        to_hex(&patch_g1(&g1, G1Field::Level, 66).unwrap()),
        "4200190000320100"
    );
    assert_eq!(
        to_hex(&patch_g1_named(&g1, "gate", 0).unwrap()),
        "3c00190000320000"
    );

    let dirty = from_hex("3c00112233440155");
    assert_eq!(
        to_hex(&patch_g1(&dirty, G1Field::Level, 66).unwrap()),
        "4200112233440155"
    );
    assert_eq!(
        to_hex(&patch_g1(&dirty, G1Field::Gate, 0).unwrap()),
        "3c00112233440055"
    );

    for (field, value) in [
        (G1Field::Level, 67),
        (G1Field::Level, -1),
        (G1Field::Gate, 2),
        (G1Field::Gate, -1),
    ] {
        assert!(patch_g1(&g1, field, value).is_err());
    }
    for field in ["unknown2", "unknown3_4", "unknown5", "unknown7"] {
        assert!(matches!(
            patch_g1_named(&g1, field, 1),
            Err(CoreError::UnsupportedField(_))
        ));
    }
    assert!(matches!(
        patch_g1_named(&g1, "bogus", 1),
        Err(CoreError::UnknownField(_))
    ));
    assert!(matches!(
        patch_g1(&g1[..7], G1Field::Gate, 0),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn patch_g2_replacement_and_validation() {
    let g2 = from_hex(G2);
    assert_eq!(patch_g2(&g2, &g2).unwrap(), g2.as_slice());
    let all_ff = vec![0xFF_u8; 8];
    assert_eq!(patch_g2(&g2, &all_ff).unwrap(), [0xFF; 8]);
    assert!(matches!(
        patch_g2(&g2, &from_hex("010203")),
        Err(CoreError::InvalidLength { .. })
    ));
    assert!(matches!(
        patch_g2(&g2[..7], &g2),
        Err(CoreError::InvalidLength { .. })
    ));
}
