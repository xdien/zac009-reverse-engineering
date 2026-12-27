//! Tracked evidence-fixture loaders with manifest hash verification.
//!
//! Only the three tracked runtime fixtures in `fixtures/manifest.json` are
//! modeled here. Every loader verifies exact byte length and SHA-256 before
//! returning metadata or device state; mismatched bytes are rejected rather
//! than silently substituted. File loading accepts explicit paths only and
//! rejects non-regular files, symlinks and device/proc/sys trees.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use crate::device::{
    APP_VERSION_STR, BANK03_TOTAL_SIZE, BANK04_TOTAL_SIZE, DEFAULT_GLOBALS, GLOBALS_SIZE,
    SimulatorDevice,
};
use crate::error::SimulatorError;
use crate::sha256::sha256_hex;

/// Tracked fixture identifiers backed by `fixtures/manifest.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FixtureKind {
    /// `python-zac009/export-01/bank-03.bin` (1440 bytes, mode 2).
    Export01Bank03,
    /// `python-zac009/export-01/bank-04.bin` (2960 bytes, mode 2).
    Export01Bank04,
    /// `preset-mode4/bank-04.bin` (2960 bytes, mode 4).
    PresetMode4Bank04,
}

impl FixtureKind {
    /// All tracked fixtures.
    pub const ALL: [Self; 3] = [
        Self::Export01Bank03,
        Self::Export01Bank04,
        Self::PresetMode4Bank04,
    ];

    /// Manifest repository-relative path.
    #[must_use]
    pub const fn relative_path(self) -> &'static str {
        match self {
            Self::Export01Bank03 => "python-zac009/export-01/bank-03.bin",
            Self::Export01Bank04 => "python-zac009/export-01/bank-04.bin",
            Self::PresetMode4Bank04 => "preset-mode4/bank-04.bin",
        }
    }

    /// Expected byte length from the manifest.
    #[must_use]
    pub const fn expected_size(self) -> usize {
        match self {
            Self::Export01Bank03 => BANK03_TOTAL_SIZE,
            Self::Export01Bank04 | Self::PresetMode4Bank04 => BANK04_TOTAL_SIZE,
        }
    }

    /// Expected SHA-256 from the manifest.
    #[must_use]
    pub const fn expected_sha256(self) -> &'static str {
        match self {
            Self::Export01Bank03 => {
                "52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517"
            }
            Self::Export01Bank04 => {
                "f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72"
            }
            Self::PresetMode4Bank04 => {
                "7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e"
            }
        }
    }

    /// Manifest evidence class.
    #[must_use]
    pub const fn evidence_class(self) -> &'static str {
        "VERIFIED_RUNTIME"
    }

    /// Manifest mode label.
    #[must_use]
    pub const fn mode(self) -> u8 {
        match self {
            Self::Export01Bank03 | Self::Export01Bank04 => 2,
            Self::PresetMode4Bank04 => 4,
        }
    }

    /// Manifest firmware version.
    #[must_use]
    pub const fn firmware_version(self) -> &'static str {
        APP_VERSION_STR
    }

    /// Whether this fixture supplies Bank04 (otherwise diagnostic Bank03).
    #[must_use]
    pub const fn is_bank04(self) -> bool {
        matches!(self, Self::Export01Bank04 | Self::PresetMode4Bank04)
    }

    /// Manifest provenance text.
    #[must_use]
    pub const fn provenance(self) -> &'static str {
        match self {
            Self::Export01Bank03 => {
                "Documented runtime mode-02 Bank03 export (5 x 288 B, all zero in observed \
                 export); expected hash in bank03-analysis.md, \
                 dsp-side-firmware-feasibility-report.md, r34-r35-analysis.md, \
                 python-zac009/docs/polarity-phase-analysis.md."
            }
            Self::Export01Bank04 => {
                "Documented runtime mode-02 Bank04 export (10 x 296 B); expected hash in \
                 preset-analysis.md, r31/r32/r34-r35 analyses, \
                 dsp-side-firmware-feasibility-report.md, \
                 python-zac009/docs/polarity-phase-analysis.md; required by multiple tests and \
                 verifiers."
            }
            Self::PresetMode4Bank04 => {
                "Documented mode-04 Bank04 preset snapshot (10 x 296 B); expected hash in \
                 preset-analysis.md, r00-r30-eq-analysis.md, r31/r32/r34-r35 analyses, \
                 python-zac009/docs/polarity-phase-limiter-review.md; source noted as \
                 /tmp/preset-mode4 copy copied into workspace per r33-write-analysis.md."
            }
        }
    }

    /// Manifest limitations text.
    #[must_use]
    pub const fn limitations(self) -> &'static str {
        match self {
            Self::Export01Bank03 => {
                "Tracked evidence fixture; sha256 and size verified from the file in this \
                 repository. Bank03 is diagnostic-only; MCU semantics UNKNOWN."
            }
            Self::Export01Bank04 | Self::PresetMode4Bank04 => {
                "Tracked evidence fixture; sha256 and size verified from the file in this \
                 repository. Bank04 runtime export; ram readback does not prove EEPROM \
                 persistence (persisted_verified=false)."
            }
        }
    }

    /// Validate explicit fixture bytes and return validated fixture data plus
    /// manifest metadata.
    ///
    /// # Errors
    ///
    /// Returns size or SHA-256 mismatch errors; bytes are never substituted.
    pub fn from_bytes(self, bytes: &[u8]) -> Result<FixtureData, SimulatorError> {
        let expected_size = self.expected_size();
        if bytes.len() != expected_size {
            return Err(SimulatorError::FixtureSizeMismatch {
                kind: self,
                expected: expected_size,
                actual: bytes.len(),
            });
        }
        let actual_sha256 = sha256_hex(bytes);
        let expected_sha256 = self.expected_sha256();
        if actual_sha256 != expected_sha256 {
            return Err(SimulatorError::FixtureSha256Mismatch {
                kind: self,
                expected: expected_sha256,
                actual: actual_sha256,
            });
        }
        Ok(FixtureData {
            bytes: bytes.to_vec(),
            metadata: FixtureMetadata {
                kind: self,
                path: None,
                size: bytes.len(),
                sha256: actual_sha256,
                expected_sha256,
                evidence_class: self.evidence_class(),
                mode: self.mode(),
                firmware_version: self.firmware_version(),
                provenance: self.provenance(),
                limitations: self.limitations(),
            },
        })
    }

    /// Read and validate one explicit regular fixture file path.
    ///
    /// # Errors
    ///
    /// Rejects device-tree paths, symlinks/non-regular files, I/O errors, size
    /// mismatches and SHA-256 mismatches.
    pub fn load_path(self, path: &Path) -> Result<FixtureData, SimulatorError> {
        if path_looks_like_device(path) {
            return Err(SimulatorError::FixturePathRejected {
                path: path.to_path_buf(),
                reason: "device/proc/sys paths are not allowed",
            });
        }
        let metadata = fs::symlink_metadata(path).map_err(|error| SimulatorError::Io {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
        if !metadata.file_type().is_file() {
            return Err(SimulatorError::FixturePathRejected {
                path: path.to_path_buf(),
                reason: "fixture path must be a regular file (no symlink/directory)",
            });
        }
        let expected_size = self.expected_size();
        let actual_size = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
        if actual_size != expected_size {
            return Err(SimulatorError::FixtureSizeMismatch {
                kind: self,
                expected: expected_size,
                actual: actual_size,
            });
        }
        let bytes = fs::read(path).map_err(|error| SimulatorError::Io {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
        let mut fixture = self.from_bytes(&bytes)?;
        fixture.metadata.path = Some(path.to_path_buf());
        Ok(fixture)
    }
}

impl std::fmt::Display for FixtureKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.relative_path())
    }
}

impl FromStr for FixtureKind {
    type Err = SimulatorError;

    fn from_str(kind: &str) -> Result<Self, Self::Err> {
        match kind {
            "python-zac009/export-01/bank-03.bin" | "export-01/bank-03.bin" => {
                Ok(Self::Export01Bank03)
            }
            "python-zac009/export-01/bank-04.bin" | "export-01/bank-04.bin" => {
                Ok(Self::Export01Bank04)
            }
            "preset-mode4/bank-04.bin" => Ok(Self::PresetMode4Bank04),
            other => Err(SimulatorError::UnknownFixtureKind {
                kind: other.to_owned(),
            }),
        }
    }
}

/// Validated fixture bytes and provenance metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureMetadata {
    /// Fixture identifier.
    pub kind: FixtureKind,
    /// Explicit path when loaded from disk (`None` when loaded from bytes).
    pub path: Option<PathBuf>,
    /// Validated byte size.
    pub size: usize,
    /// Computed SHA-256 of the validated bytes.
    pub sha256: String,
    /// Manifest SHA-256 that was verified.
    pub expected_sha256: &'static str,
    /// Manifest evidence class.
    pub evidence_class: &'static str,
    /// Manifest mode label.
    pub mode: u8,
    /// Manifest firmware version.
    pub firmware_version: &'static str,
    /// Manifest provenance citation.
    pub provenance: &'static str,
    /// Manifest limitations.
    pub limitations: &'static str,
}

/// Validated fixture bytes (only constructible through hash-checking loaders).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureData {
    bytes: Vec<u8>,
    metadata: FixtureMetadata,
}

impl FixtureData {
    /// Exact validated fixture bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Provenance and hash metadata.
    #[must_use]
    pub fn metadata(&self) -> &FixtureMetadata {
        &self.metadata
    }

    /// Fixture kind.
    #[must_use]
    pub const fn kind(&self) -> FixtureKind {
        self.metadata.kind
    }

    /// Explicit source path when loaded from disk.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.metadata.path.as_deref()
    }

    /// Validated SHA-256 hex digest.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.metadata.sha256
    }

    /// Consume into bytes and metadata.
    #[must_use]
    pub fn into_parts(self) -> (Vec<u8>, FixtureMetadata) {
        (self.bytes, self.metadata)
    }
}

fn path_looks_like_device(path: &Path) -> bool {
    let mut components = path.components();
    if !matches!(components.next(), Some(Component::RootDir)) {
        return false;
    }
    matches!(
        components.next(),
        Some(Component::Normal(name))
            if name.to_str().is_some_and(|part| matches!(part, "dev" | "proc" | "sys"))
    )
}

impl SimulatorDevice {
    /// Load one tracked fixture from an explicit path into a fresh device.
    ///
    /// Other banks remain zero/default and globals use [`DEFAULT_GLOBALS`].
    ///
    /// # Errors
    ///
    /// Returns fixture path/size/SHA-256 errors.
    pub fn from_fixture_path(
        kind: FixtureKind,
        path: &Path,
    ) -> Result<(Self, FixtureMetadata), SimulatorError> {
        let fixture = kind.load_path(path)?;
        let metadata = fixture.metadata.clone();
        let (device, _) = Self::from_fixtures(&[fixture])?;
        Ok((device, metadata))
    }

    /// Load one tracked fixture from explicit bytes into a fresh device.
    ///
    /// # Errors
    ///
    /// Returns size or SHA-256 mismatch errors.
    pub fn from_fixture_bytes(
        kind: FixtureKind,
        bytes: &[u8],
    ) -> Result<(Self, FixtureMetadata), SimulatorError> {
        let fixture = kind.from_bytes(bytes)?;
        let metadata = fixture.metadata.clone();
        let (device, _) = Self::from_fixtures(&[fixture])?;
        Ok((device, metadata))
    }

    /// Combine validated tracked fixtures into a fresh device.
    ///
    /// Duplicate Bank04 or Bank03 fixtures are rejected; globals remain
    /// [`DEFAULT_GLOBALS`].
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError::DuplicateFixtureBank`] when two fixtures
    /// target the same bank.
    pub fn from_fixtures(
        fixtures: &[FixtureData],
    ) -> Result<(Self, Vec<FixtureMetadata>), SimulatorError> {
        let mut bank04 = vec![0_u8; BANK04_TOTAL_SIZE];
        let mut bank03 = vec![0_u8; BANK03_TOTAL_SIZE];
        let mut metadatas = Vec::with_capacity(fixtures.len());
        let mut have_bank04 = false;
        let mut have_bank03 = false;
        for fixture in fixtures {
            let kind = fixture.kind();
            metadatas.push(fixture.metadata.clone());
            if kind.is_bank04() {
                if have_bank04 {
                    return Err(SimulatorError::DuplicateFixtureBank {
                        detail: "Bank04 fixture supplied more than once",
                    });
                }
                bank04.copy_from_slice(fixture.bytes());
                have_bank04 = true;
            } else {
                if have_bank03 {
                    return Err(SimulatorError::DuplicateFixtureBank {
                        detail: "Bank03 fixture supplied more than once",
                    });
                }
                bank03.copy_from_slice(fixture.bytes());
                have_bank03 = true;
            }
        }
        let mut globals = [0_u8; GLOBALS_SIZE];
        globals.copy_from_slice(&DEFAULT_GLOBALS);
        Ok((
            Self::from_validated_parts(bank04, bank03, globals),
            metadatas,
        ))
    }
}
