//! Fixture selection/loading with provenance metadata and simulator defaults.
//!
//! Default fixtures are the tracked export-01 pair (`bank-03.bin` +
//! `bank-04.bin`). Explicit fixture selections never silently mix with default
//! fixtures: `--fixture-dir` loads both named files from one directory and
//! `--fixture-bank03`/`--fixture-bank04` load only what is explicitly given.
//! All counts/sizes/hashes are validated by `zac009-simulator` before use.

use std::path::{Path, PathBuf};

use zac009_core::evidence::{EvidenceClass, evidence_of};
use zac009_core::fields::globals::decode_globals;
use zac009_simulator::{
    DEFAULT_GLOBALS, FixtureData, FixtureKind, FixtureMetadata, GLOBALS_SIZE, SimulatorDevice,
    SimulatorError, sha256_hex,
};

use crate::args::GlobalOptions;
use crate::error::CliError;
use crate::io::hex_encode;
use crate::json::{Json, arr, obj};

const DEFAULT_EXPORT01_DIR: &str = "python-zac009/export-01";

/// Loaded, hash-validated fixture bundle and its output label.
#[derive(Debug, Clone)]
pub struct FixtureBundle {
    pub fixtures: Vec<FixtureData>,
    pub metadatas: Vec<FixtureMetadata>,
    pub source: &'static str,
    pub note: Option<String>,
}

impl FixtureBundle {
    /// Construct a fresh simulator device with the validated fixture bytes,
    /// simulator default globals and zeroed banks that were not supplied.
    ///
    /// # Errors
    ///
    /// Returns an exit-3 simulator error if device construction fails.
    pub fn new_device(&self) -> Result<SimulatorDevice, CliError> {
        let (device, _) = SimulatorDevice::from_fixtures(&self.fixtures)
            .map_err(|error| CliError::protocol("fixture_error", error.to_string()))?;
        Ok(device)
    }

    /// Fixture metadata array for JSON output (never includes absolute paths).
    #[must_use]
    pub fn metadata_json(&self) -> Json {
        arr(self
            .metadatas
            .iter()
            .map(|metadata| fixture_metadata_json(metadata, self.source))
            .collect())
    }
}

fn default_export01_dir() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidate = manifest_dir
        .join("..")
        .join("..")
        .join(DEFAULT_EXPORT01_DIR);
    if candidate.join("bank-04.bin").is_file() {
        return candidate;
    }
    PathBuf::from(DEFAULT_EXPORT01_DIR)
}

fn fixture_load_error(error: SimulatorError) -> CliError {
    CliError::protocol("fixture_error", error.to_string())
}

fn load_fixture(kind: FixtureKind, path: &Path) -> Result<FixtureData, CliError> {
    kind.load_path(path).map_err(fixture_load_error)
}

fn load_bank04_path(path: &Path) -> Result<FixtureData, CliError> {
    match FixtureKind::Export01Bank04.load_path(path) {
        Ok(data) => Ok(data),
        Err(SimulatorError::FixtureSha256Mismatch {
            kind,
            expected,
            actual,
        }) => {
            // Retry once as the tracked mode-4 preset fixture; if that also
            // fails, preserve a deterministic SHA mismatch error.
            match FixtureKind::PresetMode4Bank04.load_path(path) {
                Ok(data) => Ok(data),
                Err(_) => Err(CliError::protocol(
                    "fixture_error",
                    format!(
                        "fixture {} SHA-256 mismatch: expected {expected} (or mode-4 preset hash \
                         {}), got {actual}",
                        kind.relative_path(),
                        FixtureKind::PresetMode4Bank04.expected_sha256()
                    ),
                )),
            }
        }
        Err(error) => Err(fixture_load_error(error)),
    }
}

/// Resolve and load fixtures according to global options.
///
/// # Errors
///
/// Returns a usage error for conflicting selection flags or an exit-3 error
/// for missing/unreadable/invalid fixture files (size/SHA-256 checked).
pub fn load_fixtures(options: &GlobalOptions) -> Result<FixtureBundle, CliError> {
    if options.fixture_dir.is_some()
        && (options.fixture_bank03.is_some() || options.fixture_bank04.is_some())
    {
        return Err(CliError::usage(
            "conflicting_options",
            "--fixture-dir cannot be combined with --fixture-bank03 or --fixture-bank04",
        ));
    }
    if let Some(dir) = &options.fixture_dir {
        let bank03_path = dir.join("bank-03.bin");
        let bank04_path = dir.join("bank-04.bin");
        let bank03 = load_fixture(FixtureKind::Export01Bank03, &bank03_path)?;
        let bank04 = load_fixture(FixtureKind::Export01Bank04, &bank04_path)?;
        return Ok(bundle(vec![bank03, bank04], "fixture-dir", None));
    }
    if options.fixture_bank03.is_some() || options.fixture_bank04.is_some() {
        let mut fixtures = Vec::new();
        let mut missing = Vec::new();
        if let Some(path) = &options.fixture_bank03 {
            fixtures.push(load_fixture(FixtureKind::Export01Bank03, path)?);
        } else {
            missing.push("bank-03");
        }
        if let Some(path) = &options.fixture_bank04 {
            fixtures.push(load_bank04_path(path)?);
        } else {
            missing.push("bank-04");
        }
        let note = if missing.is_empty() {
            None
        } else {
            Some(format!(
                "explicit fixture selection left {} unloaded; that bank stays zero/absent \
                 (no default fixture was mixed in)",
                missing.join(", ")
            ))
        };
        return Ok(bundle(fixtures, "explicit-paths", note));
    }
    let dir = default_export01_dir();
    let bank03 = load_fixture(FixtureKind::Export01Bank03, &dir.join("bank-03.bin"))?;
    let bank04 = load_fixture(FixtureKind::Export01Bank04, &dir.join("bank-04.bin"))?;
    Ok(bundle(vec![bank03, bank04], "default-export-01", None))
}

fn bundle(fixtures: Vec<FixtureData>, source: &'static str, note: Option<String>) -> FixtureBundle {
    // Device construction validates duplicate banks; callers invoke
    // `new_device` which maps errors to structured fixture errors.
    let metadatas = fixtures
        .iter()
        .map(|fixture| fixture.metadata().clone())
        .collect();
    FixtureBundle {
        fixtures,
        metadatas,
        source,
        note,
    }
}

fn optional_file_name(metadata: &FixtureMetadata) -> Option<String> {
    metadata
        .path
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
}

/// Serialize one fixture metadata record without absolute filesystem paths.
#[must_use]
pub fn fixture_metadata_json(metadata: &FixtureMetadata, source: &str) -> Json {
    let mut entries = vec![
        ("kind".to_owned(), Json::from(metadata.kind.relative_path())),
        (
            "relative_path".to_owned(),
            Json::from(metadata.kind.relative_path()),
        ),
    ];
    if let Some(file_name) = optional_file_name(metadata) {
        entries.push(("file_name".to_owned(), Json::from(file_name)));
    }
    entries.extend([
        ("loaded_from".to_owned(), Json::from(source)),
        ("size".to_owned(), Json::from(metadata.size)),
        ("sha256".to_owned(), Json::from(metadata.sha256.as_str())),
        (
            "expected_sha256".to_owned(),
            Json::from(metadata.expected_sha256),
        ),
        (
            "evidence_class".to_owned(),
            Json::from(metadata.evidence_class),
        ),
        // Fixture manifest mode label; the runtime device/preset mode remains
        // unknown (`mode: null` at the top level).
        ("mode".to_owned(), Json::from(metadata.mode)),
        (
            "firmware_version".to_owned(),
            Json::from(metadata.firmware_version),
        ),
        ("provenance".to_owned(), Json::from(metadata.provenance)),
        ("limitations".to_owned(), Json::from(metadata.limitations)),
    ]);
    Json::Object(entries)
}

/// Provenance and default-value metadata for simulator globals G0/G1/G2.
#[must_use]
pub fn globals_metadata_json(globals: &[u8; GLOBALS_SIZE]) -> Json {
    let raw = globals.as_slice();
    let decoded = decode_globals(raw).ok();
    let decoded_json = decoded.as_ref().map_or(Json::Null, |state| {
        let mode_evidence = evidence_of("source.g0_0").map_or("UNKNOWN", |ev| ev.class.as_str());
        let flags_evidence =
            evidence_of("source.g0_flags").map_or("UNKNOWN", |ev| ev.class.as_str());
        let level_evidence = evidence_of("master_volume").map_or("UNKNOWN", |ev| ev.class.as_str());
        let gate_evidence =
            evidence_of("globals.g1_gate").map_or("UNKNOWN", |ev| ev.class.as_str());
        let unknown_globals = evidence_of("globals.g0_unknown")
            .map_or(EvidenceClass::Unknown, |ev| ev.class)
            .as_str();
        let g2_evidence = evidence_of("globals.g2").map_or("UNKNOWN", |ev| ev.class.as_str());
        obj([
            (
                "g0",
                obj([
                    ("raw_hex", hex_encode(&state.g0.raw).into()),
                    ("mode_raw", state.g0.mode.raw.into()),
                    ("mode_label", state.g0.mode.label.into()),
                    ("mode_evidence_class", mode_evidence.into()),
                    (
                        "flags",
                        obj([
                            ("raw", state.g0.flags.raw.into()),
                            ("boot_ready_bit0", state.g0.flags.boot_ready_bit0.into()),
                            ("peer_status_bit1", state.g0.flags.peer_status_bit1.into()),
                            ("evidence_class", flags_evidence.into()),
                        ]),
                    ),
                    ("unknown_bytes_evidence_class", unknown_globals.into()),
                ]),
            ),
            (
                "g1",
                obj([
                    ("raw_hex", hex_encode(&state.g1.raw).into()),
                    (
                        "master_volume",
                        obj([
                            ("raw", state.g1.level.raw.into()),
                            ("panel_level", state.g1.level.panel_level.into()),
                            (
                                "gain_db_approximation",
                                state.g1.level.gain_db_approximation.into(),
                            ),
                            (
                                "in_runtime_verified_window",
                                state.g1.level.in_runtime_verified_window.into(),
                            ),
                            ("evidence_class", level_evidence.into()),
                        ]),
                    ),
                    (
                        "gate",
                        obj([
                            ("raw", state.g1.gate.raw.into()),
                            ("open", state.g1.gate.open.into()),
                            ("evidence_class", gate_evidence.into()),
                        ]),
                    ),
                    ("unknown_bytes_evidence_class", unknown_globals.into()),
                ]),
            ),
            (
                "g2",
                obj([
                    ("raw_hex", hex_encode(&state.g2.raw).into()),
                    ("evidence_class", g2_evidence.into()),
                    ("note", "opaque unknown global block; RMW preserve".into()),
                ]),
            ),
        ])
    });
    obj([
        ("source", "simulator-default".into()),
        (
            "provenance",
            "SimulatorDevice DEFAULT_GLOBALS matching Python mock_dsp.MockDsp defaults; not a \
             captured device global read"
                .into(),
        ),
        ("not_device_capture", true.into()),
        ("raw_hex", hex_encode(raw).into()),
        ("size", raw.len().into()),
        ("sha256", sha256_hex(raw).into()),
        ("mode", Json::Null),
        ("mode_status", "unknown".into()),
        ("decoded", decoded_json),
    ])
}

/// Default simulator globals bytes.
#[must_use]
pub const fn default_globals() -> [u8; GLOBALS_SIZE] {
    DEFAULT_GLOBALS
}
