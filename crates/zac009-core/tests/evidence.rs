use zac009_core::CoreError;
use zac009_core::evidence::{
    AuxiliaryEvidenceMarker, EVIDENCE_LEVELS, EvidenceClass, FIELD_EVIDENCE, LIMITER_SUPPORTED,
    LegacyConfidence, PARAMETER_METAS, ParameterDefault, ParameterType, UNKNOWN_RECORD_IDS,
    WriteSupport, canonical_parameter_id, evidence_of, field_evidence, normalize_legacy_confidence,
    parameter_meta, unsupported_control,
};
use zac009_core::fields::globals::{G0Field, G1Field, GLOBAL_DEVICE_WRITES_SUPPORTED};
use zac009_core::fields::output::OutputField;
use zac009_core::fields::peq::{
    PEQ_BANDWIDTH_ENCODING_STATUS, PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES,
    PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ, PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES,
    PEQ_R31_6_CLASSIFICATION, PEQ_R31_6_NOTE, PEQ_RUNTIME_VERIFIED_BANDS,
    PEQ_RUNTIME_VERIFIED_SCOPE, PEQ_VERIFIED_BLOCK, PEQ_VERIFIED_CHANNEL, PEQ_VERIFIED_RECORD,
    band_scope_evidence_class, decode_band,
};

#[test]
fn evidence_vocabulary_matches_adr_0003() {
    assert_eq!(
        EVIDENCE_LEVELS.map(EvidenceClass::as_str),
        [
            "VERIFIED_STATIC",
            "VERIFIED_RUNTIME",
            "OFFLINE_EMULATED",
            "INFERRED",
            "UNKNOWN",
        ]
    );
    assert_eq!(EvidenceClass::VerifiedStatic.to_string(), "VERIFIED_STATIC");
    assert_eq!(AuxiliaryEvidenceMarker::Synthetic.as_str(), "SYNTHETIC");
    assert_eq!(AuxiliaryEvidenceMarker::Synthetic.to_string(), "SYNTHETIC");
    // SYNTHETIC is an auxiliary marker outside the evidence class vocabulary.
    assert!(
        !EVIDENCE_LEVELS
            .iter()
            .any(|level| level.as_str() == "SYNTHETIC")
    );
}

#[test]
fn legacy_confidence_normalization_and_conservative_mapping() {
    assert_eq!(
        normalize_legacy_confidence(Some("verified-static (layout)")),
        LegacyConfidence::VerifiedStatic
    );
    assert_eq!(
        normalize_legacy_confidence(Some("verified")),
        LegacyConfidence::VerifiedStatic
    );
    assert_eq!(
        normalize_legacy_confidence(Some("unverified-data")),
        LegacyConfidence::UnverifiedData
    );
    assert_eq!(
        normalize_legacy_confidence(Some("unverified-peer (unit)")),
        LegacyConfidence::UnverifiedPeer
    );
    assert_eq!(
        normalize_legacy_confidence(Some("unverified-peer verified-static")),
        LegacyConfidence::UnverifiedPeer
    );
    assert_eq!(
        normalize_legacy_confidence(Some("verified-dynamic-offline")),
        LegacyConfidence::VerifiedDynamicOffline
    );
    assert_eq!(
        normalize_legacy_confidence(Some("something unknown")),
        LegacyConfidence::UnverifiedData
    );
    assert_eq!(
        normalize_legacy_confidence(None),
        LegacyConfidence::UnverifiedData
    );

    assert_eq!(
        LegacyConfidence::VerifiedStatic.conservative_core_class(),
        EvidenceClass::VerifiedStatic
    );
    for legacy in [
        LegacyConfidence::VerifiedDynamicOffline,
        LegacyConfidence::UnverifiedData,
        LegacyConfidence::UnverifiedPeer,
    ] {
        assert_eq!(
            legacy.conservative_core_class(),
            EvidenceClass::Unknown,
            "{legacy:?} must never be promoted"
        );
    }
    assert_eq!(LegacyConfidence::UnverifiedPeer.as_str(), "unverified-peer");
}

#[test]
fn field_evidence_matrix_classes_and_bases() {
    let expected: &[(&str, EvidenceClass)] = &[
        ("output.enable", EvidenceClass::VerifiedRuntime),
        ("output.gain", EvidenceClass::VerifiedRuntime),
        ("output.polarity", EvidenceClass::VerifiedRuntime),
        ("output.time_alignment", EvidenceClass::VerifiedRuntime),
        ("output.time_alignment.encoding", EvidenceClass::Inferred),
        ("output.time_alignment.max_delay", EvidenceClass::Unknown),
        ("output.time_alignment.persistence", EvidenceClass::Unknown),
        ("output.eq_on", EvidenceClass::Unknown),
        ("output.eq_preset", EvidenceClass::Unknown),
        ("master_volume", EvidenceClass::VerifiedRuntime),
        ("crossover.hpf_freq", EvidenceClass::VerifiedRuntime),
        ("crossover.lpf_freq", EvidenceClass::VerifiedRuntime),
        ("crossover.hpf_filter_code", EvidenceClass::Inferred),
        ("crossover.hpf_type_code", EvidenceClass::Unknown),
        ("crossover.lpf_type_code", EvidenceClass::Unknown),
        ("crossover.lpf_filter_code", EvidenceClass::Unknown),
        ("routing.lanes", EvidenceClass::VerifiedRuntime),
        ("routing.lane_semantics", EvidenceClass::Inferred),
        ("eq.freq", EvidenceClass::VerifiedRuntime),
        ("eq.freq.encoding", EvidenceClass::Inferred),
        (
            "eq.freq.hardware_operating_range",
            EvidenceClass::VerifiedRuntime,
        ),
        ("eq.gain", EvidenceClass::VerifiedRuntime),
        ("eq.gain.encoding", EvidenceClass::Inferred),
        ("eq.bandwidth", EvidenceClass::VerifiedRuntime),
        ("eq.bandwidth.encoding", EvidenceClass::Inferred),
        ("eq.q", EvidenceClass::VerifiedRuntime),
        ("eq.unknown_pad", EvidenceClass::Unknown),
        ("r34", EvidenceClass::Unknown),
        ("r35", EvidenceClass::Unknown),
        ("r36", EvidenceClass::Unknown),
        ("source.g0_0", EvidenceClass::Unknown),
        ("source.g0_flags", EvidenceClass::VerifiedStatic),
        ("globals.g0_unknown", EvidenceClass::Unknown),
        ("globals.g1_unknown", EvidenceClass::Unknown),
        ("globals.g1_gate", EvidenceClass::VerifiedStatic),
        ("globals.g2", EvidenceClass::Unknown),
        ("limiter", EvidenceClass::Unknown),
        ("limiter.enable", EvidenceClass::Unknown),
    ];
    for (field, class) in expected {
        let entry = evidence_of(field).unwrap();
        assert_eq!(entry.field, *field);
        assert_eq!(entry.class, *class, "{field}");
        assert!(!entry.basis.is_empty(), "{field}");
        assert_eq!(field_evidence(field), Some(entry));
    }
    assert!(matches!(
        evidence_of("does.not.exist"),
        Err(CoreError::UnknownField(_))
    ));
    assert_eq!(FIELD_EVIDENCE.len(), expected.len());
}

#[test]
fn peq_evidence_separates_transport_candidate_software_and_runtime_scope() {
    assert_eq!(PEQ_VERIFIED_CHANNEL, "H3");
    assert_eq!(PEQ_VERIFIED_BLOCK, 2);
    assert_eq!(PEQ_VERIFIED_RECORD, 17);
    assert_eq!(PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ, [775, 1250]);
    assert_eq!(PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES, [540, 593]);
    assert_eq!(PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES, [112, 224]);
    assert_eq!(
        PEQ_BANDWIDTH_ENCODING_STATUS,
        "HYPOTHESIS_STRONGLY_SUPPORTED"
    );
    assert!(PEQ_RUNTIME_VERIFIED_SCOPE.contains("H3 Bank04 block2 record r17 only"));
    assert!(PEQ_RUNTIME_VERIFIED_SCOPE.contains("all 310"));
    assert!(PEQ_RUNTIME_VERIFIED_SCOPE.contains("NOT independently verified"));
    assert!(PEQ_RUNTIME_VERIFIED_SCOPE.contains("persisted_verified=false"));

    let freq = evidence_of("eq.freq").unwrap();
    assert_eq!(freq.class, EvidenceClass::VerifiedRuntime);
    assert_eq!(freq.encoding, Some(EvidenceClass::Inferred));
    let scope = freq.scope.unwrap();
    assert_eq!(scope.channel, Some("H3"));
    assert_eq!(scope.block, Some(2));
    assert_eq!(scope.record, Some(17));
    assert_eq!(scope.tested_values, &[775, 1250]);
    assert_eq!(freq.transport_range.unwrap().min, 0);
    assert_eq!(freq.transport_range.unwrap().max, 65_535);
    assert_eq!(freq.candidate_range.unwrap().min, 20);
    assert_eq!(freq.candidate_range.unwrap().max, 20_000);
    assert_eq!(freq.all_bands_verified, Some(false));
    assert_eq!(freq.persistence_verified, Some(false));
    assert!(
        freq.basis
            .contains("all 310 bands/channels NOT independently verified")
    );

    let gain = evidence_of("eq.gain").unwrap();
    assert_eq!(gain.class, EvidenceClass::VerifiedRuntime);
    assert_eq!(gain.encoding, Some(EvidenceClass::Inferred));
    assert_eq!(gain.scope.unwrap().tested_values, &[540, 593]);
    assert_eq!(gain.transport_range.unwrap().max, 65_535);
    assert_eq!(gain.software_range.unwrap().min, 0);
    assert_eq!(gain.software_range.unwrap().max, 1200);
    assert_eq!(gain.all_bands_verified, Some(false));

    let bandwidth = evidence_of("eq.bandwidth").unwrap();
    assert_eq!(bandwidth.class, EvidenceClass::VerifiedRuntime);
    assert_eq!(bandwidth.encoding, Some(EvidenceClass::Inferred));
    assert_eq!(
        bandwidth.encoding_status,
        Some("HYPOTHESIS_STRONGLY_SUPPORTED")
    );
    assert_eq!(bandwidth.scope.unwrap().tested_values, &[112, 224]);
    assert_eq!(bandwidth.software_range.unwrap().max, 1000);
    assert!(bandwidth.basis.contains("direct Q=raw/100 contradicted"));

    assert_eq!(PEQ_R31_6_CLASSIFICATION, EvidenceClass::Unknown);
    assert!(PEQ_R31_6_NOTE.contains("NOT an EQ bypass/enable"));
    assert!(PEQ_R31_6_NOTE.contains("TEST-011"));
    assert_eq!(
        evidence_of("output.eq_on").unwrap().class,
        EvidenceClass::Unknown
    );

    // Non-tested bands/channels are not marked runtime-verified.
    let band = decode_band(&[0x07, 0x03, 0x1c, 0x02, 0x70, 0x00, 0x5a, 0xa5], Some(17)).unwrap();
    assert!(band.runtime_verified_scope(2));
    assert!(!band.runtime_verified_scope(7));
    let other_band =
        decode_band(&[0x07, 0x03, 0x1c, 0x02, 0x70, 0x00, 0x00, 0x00], Some(18)).unwrap();
    assert!(!other_band.runtime_verified_scope(2));
    assert_eq!(PEQ_RUNTIME_VERIFIED_BANDS, [17]);
    assert_eq!(
        band_scope_evidence_class(2, 17),
        EvidenceClass::VerifiedRuntime
    );
    assert_eq!(band_scope_evidence_class(2, 18), EvidenceClass::Unknown);
    assert_eq!(band_scope_evidence_class(7, 17), EvidenceClass::Unknown);
    assert_eq!(band_scope_evidence_class(0, 0), EvidenceClass::Unknown);
}

#[allow(clippy::too_many_lines)]
#[test]
fn parameter_metadata_preserves_legacy_confidence_and_defaults() {
    assert_eq!(PARAMETER_METAS.len(), 39);
    let ids = [
        "eq.freq",
        "eq.gain",
        "eq.q",
        "r31.enable",
        "r31.polarity",
        "r31.level",
        "r31.time",
        "r31.eq_on",
        "r31.eq_preset",
        "r32.hpf_freq",
        "r32.hpf_type",
        "r32.hpf_slope",
        "r32.lpf_freq",
        "r32.lpf_type",
        "r32.lpf_slope",
        "r33.lane",
        "r34.id",
        "r34.c56",
        "r34.c500",
        "r34.flag",
        "r34.pad",
        "r35.c420",
        "r35.c56",
        "r35.c500",
        "r35.flag",
        "r35.dd",
        "r36.name",
        "G0.mode",
        "G0.unknown1",
        "G0.flags",
        "G0.field3",
        "G0.reserved4_7",
        "G1.level",
        "G1.unknown2",
        "G1.unknown3_4",
        "G1.unknown5",
        "G1.gate",
        "G1.unknown7",
        "G2.raw",
    ];
    for id in ids {
        let meta = parameter_meta(id).unwrap_or_else(|| panic!("missing {id}"));
        assert_eq!(meta.id, id);
        assert!(meta.default_read_only, "{id}");
        assert!(meta.experimental_required, "{id}");
        assert_eq!(
            meta.risk_ack_required,
            meta.legacy_confidence != LegacyConfidence::VerifiedStatic,
            "{id}"
        );
        assert!(!meta.hypothesis.is_empty(), "{id}");
    }

    let confidence: &[(&str, LegacyConfidence)] = &[
        ("eq.freq", LegacyConfidence::UnverifiedPeer),
        ("eq.gain", LegacyConfidence::UnverifiedPeer),
        ("eq.q", LegacyConfidence::UnverifiedData),
        ("r31.enable", LegacyConfidence::UnverifiedPeer),
        ("r31.polarity", LegacyConfidence::UnverifiedPeer),
        ("r31.level", LegacyConfidence::UnverifiedPeer),
        ("r31.time", LegacyConfidence::UnverifiedPeer),
        ("r31.eq_on", LegacyConfidence::UnverifiedPeer),
        ("r31.eq_preset", LegacyConfidence::UnverifiedPeer),
        ("r32.hpf_freq", LegacyConfidence::UnverifiedPeer),
        ("r32.hpf_type", LegacyConfidence::UnverifiedPeer),
        ("r32.hpf_slope", LegacyConfidence::UnverifiedPeer),
        ("r32.lpf_freq", LegacyConfidence::UnverifiedPeer),
        ("r32.lpf_type", LegacyConfidence::UnverifiedPeer),
        ("r32.lpf_slope", LegacyConfidence::UnverifiedPeer),
        ("r33.lane", LegacyConfidence::UnverifiedData),
        ("r34.id", LegacyConfidence::UnverifiedData),
        ("r35.c420", LegacyConfidence::UnverifiedData),
        ("r36.name", LegacyConfidence::UnverifiedData),
        ("G0.mode", LegacyConfidence::VerifiedStatic),
        ("G0.unknown1", LegacyConfidence::UnverifiedData),
        ("G0.flags", LegacyConfidence::VerifiedStatic),
        ("G0.field3", LegacyConfidence::UnverifiedData),
        ("G0.reserved4_7", LegacyConfidence::UnverifiedData),
        ("G1.level", LegacyConfidence::UnverifiedPeer),
        ("G1.unknown2", LegacyConfidence::UnverifiedData),
        ("G1.unknown3_4", LegacyConfidence::UnverifiedData),
        ("G1.unknown5", LegacyConfidence::UnverifiedData),
        ("G1.gate", LegacyConfidence::VerifiedStatic),
        ("G1.unknown7", LegacyConfidence::UnverifiedData),
        ("G2.raw", LegacyConfidence::UnverifiedData),
    ];
    for (id, expected) in confidence {
        assert_eq!(
            parameter_meta(id).unwrap().legacy_confidence,
            *expected,
            "{id}"
        );
    }

    assert_eq!(parameter_meta("eq.freq").unwrap().range, Some((20, 20_000)));
    assert_eq!(parameter_meta("eq.gain").unwrap().range, Some((0, 1200)));
    assert_eq!(parameter_meta("eq.q").unwrap().range, Some((0, 1000)));
    assert_eq!(parameter_meta("r31.enable").unwrap().range, Some((0, 1)));
    assert_eq!(parameter_meta("r31.polarity").unwrap().range, Some((0, 1)));
    assert_eq!(
        parameter_meta("r31.level").unwrap().range,
        Some((0, 65_535))
    );
    assert_eq!(parameter_meta("r31.time").unwrap().range, Some((0, 65_535)));
    assert_eq!(
        parameter_meta("r32.hpf_freq").unwrap().range,
        Some((1, 20_000))
    );
    assert_eq!(
        parameter_meta("r32.lpf_freq").unwrap().range,
        Some((1, 20_000))
    );
    assert_eq!(parameter_meta("r33.lane").unwrap().range, Some((0, 100)));
    assert_eq!(parameter_meta("G0.mode").unwrap().range, Some((0, 5)));
    assert_eq!(parameter_meta("G1.level").unwrap().range, Some((0, 66)));
    assert_eq!(parameter_meta("G1.gate").unwrap().range, Some((0, 1)));

    assert_eq!(parameter_meta("eq.q").unwrap().offset, 4);
    assert_eq!(parameter_meta("eq.q").unwrap().size, 2);
    assert_eq!(
        parameter_meta("eq.q").unwrap().param_type,
        ParameterType::U16
    );
    assert_eq!(
        parameter_meta("G2.raw").unwrap().default_raw,
        ParameterDefault::Bytes(&[0x06, 0x0C, 0x0F, 0x12, 0x16, 0x17, 0x00, 0x00])
    );
    assert_eq!(
        parameter_meta("r34.flag").unwrap().param_type,
        ParameterType::U8
    );
    assert_eq!(
        parameter_meta("r36.name").unwrap().param_type,
        ParameterType::Bytes(8)
    );

    // Legacy aliases resolve to the corrected canonical fields.
    assert_eq!(canonical_parameter_id("r31.pad1"), "r31.polarity");
    assert_eq!(canonical_parameter_id("r31.flag6"), "r31.eq_on");
    assert_eq!(canonical_parameter_id("r31.ver7"), "r31.eq_preset");
    assert_eq!(canonical_parameter_id("eq.bandwidth"), "eq.q");
    assert_eq!(parameter_meta("r31.pad1").unwrap().id, "r31.polarity");
    assert_eq!(parameter_meta("r31.flag6").unwrap().id, "r31.eq_on");
    assert_eq!(parameter_meta("r31.ver7").unwrap().id, "r31.eq_preset");
    assert_eq!(parameter_meta("eq.bandwidth").unwrap().id, "eq.q");
    assert!(parameter_meta("does.not.exist").is_none());

    // Unknown/unsupported write support classification.
    assert_eq!(
        parameter_meta("r31.eq_on").unwrap().write_support,
        WriteSupport::DecodeOnly
    );
    assert_eq!(
        parameter_meta("r31.eq_preset").unwrap().write_support,
        WriteSupport::DecodeOnly
    );
    for id in [
        "r34.id", "r34.c56", "r34.c500", "r34.flag", "r34.pad", "r35.c420", "r35.c56", "r35.c500",
        "r35.flag", "r35.dd", "r36.name",
    ] {
        assert_eq!(
            parameter_meta(id).unwrap().write_support,
            WriteSupport::Unsupported,
            "{id}"
        );
    }
    for id in [
        "r32.hpf_type",
        "r32.hpf_slope",
        "r32.lpf_type",
        "r32.lpf_slope",
    ] {
        assert_eq!(
            parameter_meta(id).unwrap().write_support,
            WriteSupport::DecodeOnly,
            "{id}"
        );
    }
    for id in [
        "G0.unknown1",
        "G0.reserved4_7",
        "G1.unknown2",
        "G1.unknown3_4",
        "G1.unknown5",
        "G1.unknown7",
    ] {
        assert_eq!(
            parameter_meta(id).unwrap().write_support,
            WriteSupport::DecodeOnly,
            "{id}"
        );
    }
    assert_eq!(
        parameter_meta("r32.hpf_freq").unwrap().write_support,
        WriteSupport::GatedCodec
    );
    assert_eq!(
        parameter_meta("r33.lane").unwrap().write_support,
        WriteSupport::GatedCodec
    );
}

#[test]
fn unknown_records_and_limiter_remain_unsupported() {
    assert_eq!(UNKNOWN_RECORD_IDS, [34, 35, 36]);
    for id in [
        "r31.eq_on",
        "r31.eq_preset",
        "r34",
        "r35",
        "r36",
        "limiter",
        "limiter.enable",
        "eq.unknown_pad",
    ] {
        let control = unsupported_control(id).unwrap_or_else(|| panic!("missing {id}"));
        assert_eq!(control.evidence.class, EvidenceClass::Unknown, "{id}");
        assert!(!control.reason.is_empty(), "{id}");
        assert!(!control.location.is_empty(), "{id}");
    }
    assert_eq!(
        unsupported_control("r31.eq_on").unwrap().evidence.basis,
        "output.eq_on"
    );
    assert!(
        unsupported_control("limiter.enable")
            .unwrap()
            .reason
            .contains("enable")
    );
    const {
        assert!(!LIMITER_SUPPORTED);
        assert!(!GLOBAL_DEVICE_WRITES_SUPPORTED);
    }

    assert!(matches!(
        OutputField::parse("eq_on"),
        Err(CoreError::UnsupportedField(_))
    ));
    assert!(matches!(
        G0Field::parse("unknown1"),
        Err(CoreError::UnsupportedField(_))
    ));
    assert!(matches!(
        G1Field::parse("unknown5"),
        Err(CoreError::UnsupportedField(_))
    ));
}
