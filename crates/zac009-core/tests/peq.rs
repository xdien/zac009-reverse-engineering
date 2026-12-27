mod common;

use common::{diffs, from_hex, pattern_block, to_hex};
use zac009_core::CoreError;
use zac009_core::evidence::EvidenceClass;
use zac009_core::fields::peq::{
    PeqBandUpdate, PeqField, PeqSettings, bandwidth_oct_to_raw, bandwidth_raw_to_oct, decode_band,
    decode_block, freq_hz_to_raw, freq_hz_to_raw_candidate, freq_raw_to_hz, gain_db_to_raw,
    gain_db_to_raw_candidate, gain_raw_to_db, patch_block, patch_block_named, patch_record,
    patch_record_named,
};

const BAND18: &str = "e204580200000000";
const BAND17_CRAFTED: &str = "07031c0270005aa5";

#[test]
fn decode_band_golden_preserves_pad_and_exposes_evidence() {
    let band = decode_band(&from_hex(BAND17_CRAFTED), Some(17)).unwrap();
    assert_eq!(to_hex(&band.record), BAND17_CRAFTED);
    assert_eq!(band.index, Some(17));
    assert_eq!(band.pad, [0x5A, 0xA5]);
    assert_eq!(band.reserved(), [0x5A, 0xA5]);
    assert_eq!(band.pad_evidence.field, "eq.unknown_pad");
    assert_eq!(band.pad_evidence.class, EvidenceClass::Unknown);

    assert_eq!((band.freq.raw, band.freq.hz), (775, 775));
    assert!(band.freq.runtime_verified_value);
    assert!(band.freq.in_static_candidate_range);
    assert_eq!(band.freq.evidence.field, "eq.freq");
    assert_eq!(band.freq.evidence.class, EvidenceClass::VerifiedRuntime);
    assert_eq!(band.freq.encoding_evidence.class, EvidenceClass::Inferred);
    assert_eq!(band.freq.transport_range.min, 0);
    assert_eq!(band.freq.transport_range.max, 65_535);
    assert_eq!(band.freq.static_candidate_range.min, 20);
    assert_eq!(band.freq.static_candidate_range.max, 20_000);

    assert_eq!((band.gain.raw, band.gain.db), (540, -6.0));
    assert!(band.gain.runtime_verified_value);
    assert!(band.gain.in_software_range);
    assert_eq!(band.gain.evidence.class, EvidenceClass::VerifiedRuntime);
    assert_eq!(band.gain.encoding_evidence.class, EvidenceClass::Inferred);
    assert_eq!(band.gain.software_range.min, 0);
    assert_eq!(band.gain.software_range.max, 1200);

    assert_eq!((band.bandwidth.raw, band.bandwidth.octaves), (112, 1.17));
    assert_eq!(
        band.bandwidth.encoding_status,
        "HYPOTHESIS_STRONGLY_SUPPORTED"
    );
    assert!(band.bandwidth.runtime_verified_value);
    assert!(band.bandwidth.in_software_range);
    assert_eq!(
        band.bandwidth.evidence.class,
        EvidenceClass::VerifiedRuntime
    );
    assert_eq!(
        band.bandwidth.encoding_evidence.class,
        EvidenceClass::Inferred
    );
    assert_eq!(band.q(), &band.bandwidth);
    assert_eq!(band.bandwidth.software_range.max, 1000);

    assert!(band.runtime_verified_scope(2));
    assert!(!band.runtime_verified_scope(7));
}

#[test]
fn decode_band_real_mode4_golden_values() {
    let band18 = decode_band(&from_hex(BAND18), Some(18)).unwrap();
    assert_eq!(band18.freq.raw, 1250);
    assert_eq!(band18.gain.raw, 600);
    assert_eq!(band18.gain.db, 0.0);
    assert_eq!(band18.bandwidth.raw, 0);
    assert_eq!(band18.bandwidth.octaves, 0.05);
    assert_eq!(band18.pad, [0, 0]);
    // Tested frequency value does not make band 18 part of the verified scope,
    // and untested gain/bandwidth values are not flagged runtime-tested.
    assert!(band18.freq.runtime_verified_value);
    assert!(!band18.gain.runtime_verified_value);
    assert!(!band18.bandwidth.runtime_verified_value);
    assert!(!band18.runtime_verified_scope(2));

    let band20 = decode_band(&from_hex("d007580270000000"), Some(20)).unwrap();
    assert_eq!(band20.freq.raw, 2000);
    assert_eq!(band20.gain.raw, 600);
    assert_eq!(band20.bandwidth.raw, 112);
    assert!(band20.bandwidth.runtime_verified_value);

    assert!(matches!(
        decode_band(&[0_u8; 7], None),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn decode_block_rmw_geometry_and_scope() {
    let mut block = pattern_block(5);
    let start = 17 * 8;
    block[start..start + 8].copy_from_slice(&from_hex(BAND17_CRAFTED));
    let decoded = decode_block(&block, Some(2)).unwrap();
    assert_eq!(decoded.bands.len(), 31);
    assert!(decoded.runtime_verified_scope());
    for (index, band) in decoded.bands.iter().enumerate() {
        assert_eq!(band.index, Some(u8::try_from(index).unwrap()));
        assert_eq!(&band.record, &block[index * 8..index * 8 + 8]);
    }
    assert_eq!(decoded.bands[17].pad, [0x5A, 0xA5]);
    assert!(decoded.bands[17].runtime_verified_scope(2));
    assert!(!decoded.bands[17].runtime_verified_scope(1));
    assert_eq!(&decoded.tail, &block[248..296]);

    let other_block = decode_block(&block, Some(7)).unwrap();
    assert!(!other_block.runtime_verified_scope());
    let no_index = decode_block(&block, None).unwrap();
    assert!(!no_index.runtime_verified_scope());

    assert!(matches!(
        decode_block(&block[..295], None),
        Err(CoreError::InvalidLength { .. })
    ));
    assert!(decode_block(&block, Some(10)).is_err());
}

#[test]
fn peq_gain_conversion_golden_and_rounding() {
    let raw_to_db: &[(i64, f64)] = &[
        (0, -60.0),
        (480, -12.0),
        (540, -6.0),
        (570, -3.0),
        (593, -0.7),
        (600, 0.0),
        (1200, 60.0),
        (65_535, 6493.5),
    ];
    for (raw, expected) in raw_to_db {
        assert_eq!(gain_raw_to_db(*raw).unwrap(), *expected);
    }
    for bad in [-1, 65_536] {
        assert!(gain_raw_to_db(bad).is_err());
    }

    let db_to_raw: &[(f64, u16)] = &[
        (-60.0, 0),
        (-60.05, 0),
        (-6.0, 540),
        (-0.7, 593),
        (-0.65, 594),
        (-0.05, 600),
        (0.0, 600),
        (60.0, 1200),
        (60.05, 1200),
    ];
    for (db, expected) in db_to_raw {
        assert_eq!(gain_db_to_raw(*db).unwrap(), *expected);
    }
    for raw in [0_i64, 480, 540, 570, 593, 600, 1200] {
        let db = gain_raw_to_db(raw).unwrap();
        assert_eq!(i64::from(gain_db_to_raw(db).unwrap()), raw);
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -61.0, 100_000.0] {
        assert!(gain_db_to_raw(bad).is_err(), "{bad} should be rejected");
    }

    // Software candidate range 0..=1200 is stricter than u16 transport.
    assert_eq!(gain_db_to_raw_candidate(-6.0).unwrap(), 540);
    assert_eq!(gain_db_to_raw_candidate(60.0).unwrap(), 1200);
    assert_eq!(gain_db_to_raw(61.0).unwrap(), 1210);
    assert!(gain_db_to_raw_candidate(61.0).is_err());
    assert!(gain_db_to_raw_candidate(-61.0).is_err());
}

#[test]
fn peq_frequency_codec_and_range_separation() {
    for raw in [0_i64, 20, 775, 1250, 20_000, 65_535] {
        assert_eq!(i64::from(freq_raw_to_hz(raw).unwrap()), raw);
        assert_eq!(i64::from(freq_hz_to_raw(raw).unwrap()), raw);
    }
    for bad in [-1, 65_536] {
        assert!(freq_raw_to_hz(bad).is_err());
        assert!(freq_hz_to_raw(bad).is_err());
    }
    assert_eq!(freq_hz_to_raw_candidate(20).unwrap(), 20);
    assert_eq!(freq_hz_to_raw_candidate(20_000).unwrap(), 20_000);
    assert_eq!(freq_hz_to_raw_candidate(775).unwrap(), 775);
    for bad in [-1, 0, 19, 20_001, 65_535] {
        assert!(freq_hz_to_raw_candidate(bad).is_err());
    }
}

#[test]
fn peq_bandwidth_conversion_golden_and_rounding() {
    let raw_to_oct: &[(i64, f64)] = &[
        (0, 0.05),
        (33, 0.38),
        (107, 1.12),
        (112, 1.17),
        (224, 2.29),
        (1000, 10.05),
        (65_535, 655.4),
    ];
    for (raw, expected) in raw_to_oct {
        assert_eq!(bandwidth_raw_to_oct(*raw).unwrap(), *expected);
    }
    for bad in [-1, 65_536] {
        assert!(bandwidth_raw_to_oct(bad).is_err());
    }

    let oct_to_raw: &[(f64, u16)] = &[
        (0.05, 0),
        (0.055, 0),
        (1.12, 107),
        (1.17, 112),
        (1.175, 112),
        (2.29, 224),
        (10.05, 1000),
        (10.055, 1000),
    ];
    for (octaves, expected) in oct_to_raw {
        assert_eq!(bandwidth_oct_to_raw(*octaves).unwrap(), *expected);
    }
    for raw in [0_i64, 33, 107, 112, 224, 1000] {
        let octaves = bandwidth_raw_to_oct(raw).unwrap();
        assert_eq!(i64::from(bandwidth_oct_to_raw(octaves).unwrap()), raw);
    }
    // Direct old Q=raw/100 scaling must not roundtrip as octaves.
    assert_ne!(bandwidth_oct_to_raw(1.12).unwrap(), 112);
    assert_eq!(bandwidth_oct_to_raw(1.12).unwrap(), 107);
    for bad in [
        0.04,
        0.045,
        10.06,
        50.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(
            bandwidth_oct_to_raw(bad).is_err(),
            "{bad} should be rejected"
        );
    }
}

#[test]
fn patch_record_golden_and_validation() {
    let old = from_hex(BAND18);
    for (field, same) in [
        (PeqField::Freq, 1250),
        (PeqField::Gain, 600),
        (PeqField::Q, 0),
    ] {
        assert_eq!(patch_record(&old, field, same).unwrap(), old.as_slice());
    }
    assert_eq!(
        to_hex(&patch_record(&old, PeqField::Freq, 1000).unwrap()),
        "e803580200000000"
    );
    assert_eq!(
        to_hex(&patch_record(&old, PeqField::Gain, 480).unwrap()),
        "e204e00100000000"
    );
    assert_eq!(
        to_hex(&patch_record(&old, PeqField::Q, 52).unwrap()),
        "e204580234000000"
    );
    assert_eq!(
        to_hex(&patch_record_named(&old, "bandwidth", 52).unwrap()),
        "e204580234000000"
    );

    let padded = from_hex("e20458020000a5ff");
    assert_eq!(
        to_hex(&patch_record(&padded, PeqField::Freq, 1000).unwrap()),
        "e80358020000a5ff"
    );

    assert!(matches!(
        patch_record(&old[..7], PeqField::Freq, 1000),
        Err(CoreError::InvalidLength { .. })
    ));
    assert!(matches!(
        patch_record_named(&old, "unknown", 1),
        Err(CoreError::UnknownField(_))
    ));
    for (field, value) in [
        (PeqField::Freq, 0),
        (PeqField::Freq, 20_001),
        (PeqField::Freq, 65_535),
        (PeqField::Freq, -1),
        (PeqField::Gain, -1),
        (PeqField::Gain, 1201),
        (PeqField::Q, -1),
        (PeqField::Q, 1001),
        (PeqField::Q, 65_536),
    ] {
        assert!(
            patch_record(&old, field, value).is_err(),
            "{field:?} {value} should be rejected"
        );
    }
}

#[test]
fn patch_block_rmw_preserves_full_296_byte_layout() {
    let mut block = pattern_block(11);
    let start = 17 * 8;
    block[start..start + 8].copy_from_slice(&from_hex("e204580200000000"));
    let patched = patch_block(&block, 17, PeqField::Freq, 1000).unwrap();
    assert_eq!(patched.len(), 296);
    assert_eq!(diffs(&block, &patched), vec![start, start + 1]);
    assert_eq!(to_hex(&patched[start..start + 8]), "e803580200000000");
    assert_eq!(&patched[..start], &block[..start]);
    assert_eq!(&patched[start + 8..], &block[start + 8..]);
    assert_eq!(&patched[248..], &block[248..]);

    let padded_block = {
        let mut b = block.clone();
        b[start + 6] = 0x5A;
        b[start + 7] = 0xA5;
        b
    };
    let patched_pad = patch_block_named(&padded_block, 17, "gain", 480).unwrap();
    assert_eq!(to_hex(&patched_pad[start..start + 8]), "e204e00100005aa5");
    assert_eq!(&patched_pad[248..], &padded_block[248..]);

    for bad_index in [-1_i64, 31, 100] {
        assert!(patch_block(&block, bad_index, PeqField::Freq, 1000).is_err());
    }
    assert!(matches!(
        patch_block(&block[..295], 0, PeqField::Freq, 1000),
        Err(CoreError::InvalidLength { .. })
    ));
}

#[test]
fn typed_settings_and_update_parity() {
    let band = decode_band(&from_hex(BAND17_CRAFTED), Some(17)).unwrap();
    let settings = PeqSettings::from_band(&band).unwrap();
    assert_eq!(
        settings.to_patches().unwrap(),
        vec![
            (PeqField::Freq, 775),
            (PeqField::Gain, 540),
            (PeqField::Q, 112)
        ]
    );
    assert_eq!(settings.apply_to_record(&band.record).unwrap(), band.record);

    let full = PeqSettings::new(1250, -6.0, 1.17).unwrap();
    assert_eq!(
        full.to_patches().unwrap(),
        vec![
            (PeqField::Freq, 1250),
            (PeqField::Gain, 540),
            (PeqField::Q, 112)
        ]
    );

    let update = PeqBandUpdate::new(None, Some(-0.7), None).unwrap();
    assert_eq!(update.to_patches().unwrap(), vec![(PeqField::Gain, 593)]);
    let update2 = PeqBandUpdate::new(Some(775), None, Some(2.29)).unwrap();
    assert_eq!(
        update2.to_patches().unwrap(),
        vec![(PeqField::Freq, 775), (PeqField::Q, 224)]
    );
    let old = from_hex("4006580270005aa5");
    let applied = PeqSettings::new(775, -6.0, 1.17)
        .unwrap()
        .apply_to_record(&old)
        .unwrap();
    assert_eq!(to_hex(&applied), "07031c0270005aa5");

    assert!(PeqBandUpdate::new(None, None, None).is_err());
    assert!(PeqSettings::new(19, 0.0, 1.17).is_err());
    assert!(PeqSettings::new(20_001, 0.0, 1.17).is_err());
    assert!(PeqSettings::new(775, 100.0, 1.17).is_err());
    assert!(PeqSettings::new(775, 0.0, 50.0).is_err());
    assert!(PeqSettings::new(775, f64::NAN, 1.17).is_err());
    assert!(PeqSettings::new(0, 0.0, 1.17).is_err());
    assert!(PeqBandUpdate::new(Some(0), None, None).is_err());
    assert!(PeqBandUpdate::new(None, Some(f64::NAN), None).is_err());
    assert!(PeqBandUpdate::new(None, None, Some(0.0)).is_err());

    // Decode accepts transport-range values; typed settings reject them.
    let out_of_candidate = decode_band(&from_hex("0000580200000000"), None).unwrap();
    assert!(PeqSettings::from_band(&out_of_candidate).is_err());
}
