mod common;

use std::path::{Path, PathBuf};
use std::str::FromStr;

use common::{fixture_path, from_hex, to_hex};
use zac009_simulator::{
    BANK03_BLOCK_SIZE, BANK03_TOTAL_SIZE, BANK04_BLOCK_SIZE, BANK04_TOTAL_SIZE, DEFAULT_GLOBALS,
    FixtureKind, SimulatorDevice, SimulatorError, sha256_hex,
};

#[test]
fn tracked_fixtures_load_with_manifest_metadata_and_hashes() {
    let manifest_text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/manifest.json"),
    )
    .expect("read fixture manifest");
    for kind in FixtureKind::ALL {
        let path = fixture_path(kind);
        let fixture = kind.load_path(&path).expect("load tracked fixture");
        assert_eq!(fixture.kind(), kind);
        assert_eq!(fixture.bytes().len(), kind.expected_size());
        assert_eq!(fixture.sha256(), kind.expected_sha256());
        assert_eq!(sha256_hex(fixture.bytes()), kind.expected_sha256());
        assert_eq!(fixture.path(), Some(path.as_path()));
        let metadata = fixture.metadata();
        assert_eq!(metadata.kind, kind);
        assert_eq!(metadata.path.as_deref(), Some(path.as_path()));
        assert_eq!(metadata.size, kind.expected_size());
        assert_eq!(metadata.sha256, kind.expected_sha256());
        assert_eq!(metadata.expected_sha256, kind.expected_sha256());
        assert_eq!(metadata.evidence_class, "VERIFIED_RUNTIME");
        assert_eq!(metadata.firmware_version, "MLPH-EV1.03");
        assert_eq!(metadata.mode, kind.mode());
        assert_ne!(metadata.provenance, "");
        assert_ne!(metadata.limitations, "");
        assert!(
            manifest_text.contains(metadata.provenance),
            "provenance in manifest"
        );
        assert!(
            manifest_text.contains(metadata.limitations),
            "limitations in manifest"
        );
        assert!(
            manifest_text.contains(metadata.sha256.as_str()),
            "sha256 in manifest"
        );
        assert!(
            manifest_text.contains(kind.relative_path()),
            "path in manifest"
        );
        assert!(
            metadata.limitations.contains("persisted_verified=false")
                || metadata.limitations.contains("diagnostic-only")
        );

        // Explicit bytes loader produces identical fixture data without a path.
        let from_bytes = kind
            .from_bytes(fixture.bytes())
            .expect("load explicit bytes");
        assert_eq!(from_bytes.bytes(), fixture.bytes());
        assert_eq!(from_bytes.sha256(), fixture.sha256());
        assert!(from_bytes.path().is_none());

        // Device loader matches fixture bytes and keeps defaults for others.
        let (device, metadata) = SimulatorDevice::from_fixture_path(kind, &path).expect("device");
        assert_eq!(metadata.path.as_deref(), Some(path.as_path()));
        assert_eq!(device.version(), "MLPH-EV1.03");
        assert_eq!(device.read_globals_raw(), DEFAULT_GLOBALS);
        assert!(!device.pending_flush());
        assert_eq!(device.dirty_mask(), 0);
        if kind.is_bank04() {
            assert_eq!(
                device.read_bank4_block(7).expect("block 7"),
                fixture.bytes()[7 * 296..8 * 296]
            );
            assert_eq!(
                device.read_bank4_block(9).expect("block 9"),
                fixture.bytes()[9 * 296..10 * 296]
            );
            assert_eq!(device.read_bank3(), vec![0_u8; BANK03_TOTAL_SIZE]);
        } else {
            assert_eq!(device.read_bank3(), fixture.bytes());
            assert_eq!(device.read_bank4(), vec![0_u8; BANK04_TOTAL_SIZE]);
        }
    }
}

#[test]
fn fixture_device_matches_python_demo_block_hashes_and_combines_banks() {
    // Python test_mock_dsp demo expectation for preset-mode4 block 7.
    let preset_bytes =
        std::fs::read(fixture_path(FixtureKind::PresetMode4Bank04)).expect("read preset fixture");
    let (preset_device, preset_meta) =
        SimulatorDevice::from_fixture_bytes(FixtureKind::PresetMode4Bank04, &preset_bytes)
            .expect("preset device");
    assert_eq!(preset_meta.path, None);
    assert_eq!(
        preset_meta.sha256,
        FixtureKind::PresetMode4Bank04.expected_sha256()
    );
    let block7 = preset_device.read_bank4_block(7).expect("block 7");
    assert_eq!(block7.len(), BANK04_BLOCK_SIZE);
    assert_eq!(
        sha256_hex(&block7),
        "f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4"
    );
    assert_eq!(to_hex(&block7[33 * 8..33 * 8 + 8]), "6464646464646464");

    let bank3_fixture = FixtureKind::Export01Bank03
        .load_path(&fixture_path(FixtureKind::Export01Bank03))
        .expect("bank3 fixture");
    let bank4_fixture = FixtureKind::PresetMode4Bank04
        .load_path(&fixture_path(FixtureKind::PresetMode4Bank04))
        .expect("bank4 fixture");
    assert_eq!(bank3_fixture.bytes().len(), BANK03_TOTAL_SIZE);
    assert!(bank3_fixture.bytes().iter().all(|byte| *byte == 0));

    let (combined, metadatas) =
        SimulatorDevice::from_fixtures(&[bank3_fixture.clone(), bank4_fixture]).expect("combined");
    assert_eq!(metadatas.len(), 2);
    assert_eq!(metadatas[1].kind, FixtureKind::PresetMode4Bank04);
    assert_eq!(combined.read_bank3(), bank3_fixture.bytes());
    assert_eq!(
        combined.read_bank4_block(0).expect("block0"),
        preset_bytes[..296]
    );
    assert_eq!(
        combined.read_bank4_block(7).expect("block7"),
        block7.as_slice()
    );

    let duplicate_bank4 = SimulatorDevice::from_fixtures(&[
        FixtureKind::PresetMode4Bank04
            .load_path(&fixture_path(FixtureKind::PresetMode4Bank04))
            .expect("fixture"),
        FixtureKind::Export01Bank04
            .load_path(&fixture_path(FixtureKind::Export01Bank04))
            .expect("fixture"),
    ])
    .expect_err("duplicate Bank04 must fail");
    assert_eq!(
        duplicate_bank4,
        SimulatorError::DuplicateFixtureBank {
            detail: "Bank04 fixture supplied more than once",
        }
    );
    let duplicate_bank3 = SimulatorDevice::from_fixtures(&[bank3_fixture.clone(), bank3_fixture])
        .expect_err("duplicate Bank03 must fail");
    assert_eq!(
        duplicate_bank3,
        SimulatorError::DuplicateFixtureBank {
            detail: "Bank03 fixture supplied more than once",
        }
    );
}

#[test]
fn fixture_size_hash_mismatches_and_path_rejections() {
    let preset = std::fs::read(fixture_path(FixtureKind::PresetMode4Bank04)).expect("read");
    let mut mutated = preset.clone();
    mutated[0] ^= 0x01;
    let error = FixtureKind::PresetMode4Bank04
        .from_bytes(&mutated)
        .expect_err("mutated fixture must be rejected");
    match &error {
        SimulatorError::FixtureSha256Mismatch {
            kind,
            expected,
            actual,
        } => {
            assert_eq!(*kind, FixtureKind::PresetMode4Bank04);
            assert_eq!(*expected, FixtureKind::PresetMode4Bank04.expected_sha256());
            assert_eq!(actual, &sha256_hex(&mutated));
            assert_ne!(actual, expected);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert!(matches!(
        SimulatorDevice::from_fixture_bytes(FixtureKind::PresetMode4Bank04, &mutated),
        Err(SimulatorError::FixtureSha256Mismatch { .. })
    ));

    let error = FixtureKind::Export01Bank03
        .from_bytes(&preset)
        .expect_err("wrong size must be rejected");
    assert_eq!(
        error,
        SimulatorError::FixtureSizeMismatch {
            kind: FixtureKind::Export01Bank03,
            expected: 1440,
            actual: 2960,
        }
    );
    assert_eq!(
        FixtureKind::PresetMode4Bank04
            .from_bytes(&preset[..2959])
            .expect_err("short"),
        SimulatorError::FixtureSizeMismatch {
            kind: FixtureKind::PresetMode4Bank04,
            expected: 2960,
            actual: 2959,
        }
    );

    // Directory (non-regular file) is rejected.
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(matches!(
        FixtureKind::PresetMode4Bank04.load_path(manifest_dir),
        Err(SimulatorError::FixturePathRejected {
            reason: "fixture path must be a regular file (no symlink/directory)",
            ..
        })
    ));
    // Device-tree path is rejected before opening anything.
    assert!(matches!(
        FixtureKind::PresetMode4Bank04.load_path(Path::new("/dev/null")),
        Err(SimulatorError::FixturePathRejected {
            reason: "device/proc/sys paths are not allowed",
            ..
        })
    ));
    // Missing file reports I/O error.
    let missing = fixture_path(FixtureKind::PresetMode4Bank04).with_extension("missing");
    assert!(matches!(
        FixtureKind::PresetMode4Bank04.load_path(&missing),
        Err(SimulatorError::Io { .. })
    ));
}

#[cfg(unix)]
#[test]
fn fixture_symlink_is_rejected() {
    use std::os::unix::fs::symlink;

    let link_dir: PathBuf =
        std::env::temp_dir().join(format!("zac009-simulator-symlink-{}", std::process::id()));
    std::fs::create_dir_all(&link_dir).expect("temp dir");
    let link = link_dir.join("preset-bank-04.bin");
    let _ = std::fs::remove_file(&link);
    symlink(fixture_path(FixtureKind::PresetMode4Bank04), &link).expect("symlink");
    let result = FixtureKind::PresetMode4Bank04.load_path(&link);
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_dir(&link_dir);
    assert!(matches!(
        result,
        Err(SimulatorError::FixturePathRejected {
            reason: "fixture path must be a regular file (no symlink/directory)",
            ..
        })
    ));
}

#[test]
fn fixture_kind_parse_and_unknown_kind() {
    assert_eq!(
        FixtureKind::from_str("preset-mode4/bank-04.bin"),
        Ok(FixtureKind::PresetMode4Bank04)
    );
    assert_eq!(
        FixtureKind::from_str("export-01/bank-03.bin"),
        Ok(FixtureKind::Export01Bank03)
    );
    assert_eq!(
        FixtureKind::from_str("python-zac009/export-01/bank-04.bin"),
        Ok(FixtureKind::Export01Bank04)
    );
    assert_eq!(
        FixtureKind::from_str("unknown.bin"),
        Err(SimulatorError::UnknownFixtureKind {
            kind: "unknown.bin".to_owned()
        })
    );
    assert_eq!(
        FixtureKind::PresetMode4Bank04.relative_path(),
        "preset-mode4/bank-04.bin"
    );
    assert_eq!(FixtureKind::Export01Bank03.mode(), 2);
    assert_eq!(FixtureKind::PresetMode4Bank04.mode(), 4);
    assert_eq!(
        FixtureKind::Export01Bank04.expected_size(),
        BANK04_TOTAL_SIZE
    );
    assert_eq!(
        FixtureKind::Export01Bank03.expected_size(),
        BANK03_TOTAL_SIZE
    );
    assert_eq!(BANK03_BLOCK_SIZE, 288);
    // Unused helper sanity: from_hex round-trip.
    assert_eq!(to_hex(&from_hex("00ff")), "00ff");
}
