//! Offline file helpers: hex encoding, regular-file snapshot loading, atomic
//! writes and simulator JSONL log export. No hardware/device paths are opened.

use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use zac009_core::{BlockSnapshot, DeviceSnapshot, SnapshotError};
use zac009_simulator::{LogDirection, SimulatorDevice, sha256_hex};

use crate::error::CliError;
use crate::json::{Json, obj};

/// Lowercase hexadecimal encoding of `bytes`.
#[must_use]
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Decoded snapshot file contents with file hash.
#[derive(Debug, Clone)]
pub struct LoadedSnapshot {
    pub bytes: Vec<u8>,
    pub sha256: String,
    pub kind: SnapshotKind,
}

/// Decoded snapshot payload variant.
#[derive(Debug, Clone)]
pub enum SnapshotKind {
    Device(DeviceSnapshot),
    Block(BlockSnapshot),
}

impl SnapshotKind {
    /// Stable JSON type label.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Device(_) => "device-snapshot",
            Self::Block(_) => "block-snapshot",
        }
    }

    /// Stable binary magic label.
    #[must_use]
    pub const fn format(&self) -> &'static str {
        match self {
            Self::Device(_) => "ZACDEV01",
            Self::Block(_) => "ZACBLK01",
        }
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

/// Read one regular file offline, rejecting device-tree paths, symlinks and
/// non-regular files.
///
/// # Errors
///
/// Returns an exit-3 I/O error with a structured code.
pub fn read_regular_file(path: &Path, code: &str, label: &str) -> Result<Vec<u8>, CliError> {
    if path_looks_like_device(path) {
        return Err(CliError::protocol(
            code,
            format!(
                "{label} path {} is rejected: device/proc/sys paths are not allowed",
                path.display()
            ),
        ));
    }
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        CliError::protocol(
            code,
            format!("cannot inspect {label} {}: {error}", path.display()),
        )
    })?;
    if !metadata.file_type().is_file() {
        return Err(CliError::protocol(
            code,
            format!(
                "{label} path {} must be a regular file (no symlink/directory)",
                path.display()
            ),
        ));
    }
    fs::read(path).map_err(|error| {
        CliError::protocol(
            code,
            format!("cannot read {label} {}: {error}", path.display()),
        )
    })
}

/// Decode a `ZACDEV01` or `ZACBLK01` snapshot from an explicit file path.
///
/// # Errors
///
/// Returns exit-3 I/O or snapshot decode errors for missing, unreadable,
/// malformed or checksum-invalid files.
pub fn load_snapshot(path: &Path) -> Result<LoadedSnapshot, CliError> {
    let bytes = read_regular_file(path, "snapshot_decode_error", "snapshot")?;
    let sha256 = sha256_hex(&bytes);
    let kind = if bytes.starts_with(b"ZACDEV01") {
        SnapshotKind::Device(
            DeviceSnapshot::decode(&bytes).map_err(|error| decode_error(path, &error))?,
        )
    } else if bytes.starts_with(b"ZACBLK01") {
        SnapshotKind::Block(
            BlockSnapshot::decode(&bytes).map_err(|error| decode_error(path, &error))?,
        )
    } else {
        return Err(CliError::protocol(
            "snapshot_decode_error",
            format!(
                "snapshot file {} has unrecognized magic; expected ZACDEV01 or ZACBLK01",
                path.display()
            ),
        ));
    };
    Ok(LoadedSnapshot {
        bytes,
        sha256,
        kind,
    })
}

fn decode_error(path: &Path, error: &SnapshotError) -> CliError {
    CliError::protocol(
        "snapshot_decode_error",
        format!("failed to decode snapshot {}: {error}", path.display()),
    )
}

/// Write `bytes` atomically via a sibling temporary file and rename.
///
/// Missing parent directories for the output path are created explicitly.
///
/// # Errors
///
/// Returns an exit-3 I/O error if the path is a directory, a parent cannot be
/// created, writing fails or the rename fails. Temporary files are cleaned up.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    if path.is_dir() {
        return Err(CliError::protocol(
            "io_error",
            format!("output path {} is a directory", path.display()),
        ));
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    if let Some(parent) = parent {
        fs::create_dir_all(parent).map_err(|error| {
            CliError::protocol(
                "io_error",
                format!(
                    "cannot create output directory {}: {error}",
                    parent.display()
                ),
            )
        })?;
    }
    let file_name = path.file_name().ok_or_else(|| {
        CliError::protocol(
            "io_error",
            format!("output path {} has no file name", path.display()),
        )
    })?;
    let temp_name = format!(
        ".{}.tmp-{}",
        file_name.to_string_lossy(),
        std::process::id()
    );
    let temp_path: PathBuf = match parent {
        Some(parent) => parent.join(temp_name),
        None => PathBuf::from(temp_name),
    };
    if let Err(error) = fs::write(&temp_path, bytes) {
        let _ = fs::remove_file(&temp_path);
        return Err(CliError::protocol(
            "io_error",
            format!(
                "cannot write temporary output {}: {error}",
                temp_path.display()
            ),
        ));
    }
    let rename_result = fs::rename(&temp_path, path).or_else(|error| {
        if path.exists() {
            // Best-effort replacement on platforms where rename does not
            // overwrite an existing target (for example Windows).
            fs::remove_file(path)?;
            fs::rename(&temp_path, path)
        } else {
            Err(error)
        }
    });
    if let Err(error) = rename_result {
        let _ = fs::remove_file(&temp_path);
        return Err(CliError::protocol(
            "io_error",
            format!("cannot finalize output path {}: {error}", path.display()),
        ));
    }
    Ok(())
}

/// Export the deterministic simulator protocol log as JSONL to `path`.
///
/// # Errors
///
/// Returns an exit-3 I/O error if the log cannot be written.
pub fn export_log(path: &Path, device: &SimulatorDevice) -> Result<Json, CliError> {
    let entries = device.log();
    let rendered = device.log_jsonl();
    write_atomic(path, rendered.as_bytes())?;
    Ok(obj([
        ("path", path.to_string_lossy().into_owned().into()),
        ("entries", entries.len().into()),
        ("bytes", rendered.len().into()),
        ("sha256", sha256_hex(rendered.as_bytes()).into()),
    ]))
}

/// Count simulator protocol log entries whose decoded request frame kind
/// matches `kind` (for example `0xA1` writes or `0xA2` reads).
#[must_use]
pub fn count_request_kind(device: &SimulatorDevice, kind: u8) -> usize {
    device
        .log()
        .iter()
        .filter(|entry| entry.direction == LogDirection::Request && entry.kind == Some(kind))
        .count()
}

/// Count all wire/request/reply entries in the simulator log.
#[must_use]
pub fn log_entry_count(device: &SimulatorDevice) -> usize {
    device.log_len()
}
