//! Local, immutable, atomically-written preset file store.
//!
//! This is the only production module allowed to touch the filesystem. It
//! stores one JSON record per generated preset id under the injected preset
//! root (the Tauri app-data `presets/` directory in the desktop app; a temp
//! directory in tests). No absolute host path is ever included in a returned
//! error, detail or DTO; identifiers are validated against `[A-Za-z0-9_-]+`
//! and symlinks are rejected.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::dto_ops::{
    MAX_PRESET_FILE_BYTES, PRESET_RECORD_KIND, PRESET_RECORD_SCHEMA_VERSION,
    PRESET_TYPED_FIELDS_NOTE, PresetFileErrorDto, PresetRecordDto, SNAPSHOT_PROTOCOL_VERSION,
};
use crate::error::StudioError;
use crate::presets::build_typed_channels;
use crate::snapshots::{
    BANK03_BLOCK_SIZE, BANK03_BLOCKS, BANK04_BLOCK_SIZE, BANK04_BLOCKS, decode_bank_snapshot,
    decode_globals_snapshot, is_safe_id, snapshot_digest_hex,
};

/// Maximum preset identifier length.
pub const MAX_PRESET_ID_LEN: usize = 128;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Filesystem-backed immutable preset store rooted at one directory.
#[derive(Debug, Clone)]
pub struct PresetStore {
    root: PathBuf,
}

/// A validated preset record plus non-fatal integrity warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPreset {
    /// Validated record with typed fields re-decoded from raw snapshot bytes.
    pub record: PresetRecordDto,
    /// Non-fatal integrity warnings (raw bytes/hashes remain authoritative).
    pub integrity_warnings: Vec<String>,
}

enum RootState {
    Missing,
    Present,
}

fn io_kind_label(error: &std::io::Error) -> &'static str {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::NotFound => "not_found",
        ErrorKind::PermissionDenied => "permission_denied",
        ErrorKind::AlreadyExists => "already_exists",
        ErrorKind::InvalidInput => "invalid_input",
        ErrorKind::InvalidData => "invalid_data",
        ErrorKind::WriteZero => "write_zero",
        ErrorKind::StorageFull => "storage_full",
        ErrorKind::ReadOnlyFilesystem => "read_only_filesystem",
        ErrorKind::Interrupted => "interrupted",
        ErrorKind::Unsupported => "unsupported",
        _ => "io_error",
    }
}

fn store_error(reason: &'static str, message: &'static str) -> StudioError {
    StudioError::new("preset_store_error", message)
        .with_details(serde_json::json!({ "reason": reason }))
}

fn corrupted_error(preset_id: &str, reason: &'static str) -> StudioError {
    StudioError::new(
        "preset_corrupted",
        format!("Preset {preset_id} is corrupted or invalid and was not loaded."),
    )
    .with_details(serde_json::json!({
        "presetId": preset_id,
        "reason": reason,
    }))
}

fn file_error(file: &str, reason: &str, message: &'static str) -> PresetFileErrorDto {
    PresetFileErrorDto {
        file: file.to_owned(),
        reason: reason.to_owned(),
        message: message.to_owned(),
    }
}

fn validate_preset_id(id: &str) -> Result<(), StudioError> {
    if is_safe_id(id, MAX_PRESET_ID_LEN) {
        Ok(())
    } else {
        Err(StudioError::invalid_preset_id())
    }
}

impl PresetStore {
    /// Create a store rooted at `root` (directory need not exist yet).
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn inspect_root(&self, create: bool) -> Result<RootState, StudioError> {
        match fs::symlink_metadata(&self.root) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(store_error(
                        "symlink_rejected",
                        "Preset storage root must be a real directory; symlinks are rejected.",
                    ));
                }
                if !metadata.file_type().is_dir() {
                    return Err(store_error(
                        "not_a_directory",
                        "Preset storage root exists but is not a directory.",
                    ));
                }
                Ok(RootState::Present)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !create {
                    return Ok(RootState::Missing);
                }
                fs::create_dir_all(&self.root).map_err(|error| {
                    store_error(
                        io_kind_label(&error),
                        "Preset storage directory could not be created.",
                    )
                })?;
                let metadata = fs::symlink_metadata(&self.root).map_err(|error| {
                    store_error(
                        io_kind_label(&error),
                        "Preset storage directory could not be inspected.",
                    )
                })?;
                if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
                    return Err(store_error(
                        "symlink_rejected",
                        "Preset storage root must be a real directory; symlinks are rejected.",
                    ));
                }
                Ok(RootState::Present)
            }
            Err(error) => Err(store_error(
                io_kind_label(&error),
                "Preset storage root could not be inspected.",
            )),
        }
    }

    fn preset_path(&self, id: &str) -> PathBuf {
        self.root.join(format!("{id}.json"))
    }

    /// Whether a file or directory entry exists for `id` (never follows
    /// symlinks; used to avoid id collisions).
    #[must_use]
    pub fn contains_id(&self, id: &str) -> bool {
        if validate_preset_id(id).is_err() {
            return true;
        }
        fs::symlink_metadata(self.preset_path(id)).is_ok()
    }

    fn read_file_bytes(&self, id: &str) -> Result<Vec<u8>, StudioError> {
        let path = self.preset_path(id);
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                StudioError::preset_not_found()
            } else {
                store_error(
                    io_kind_label(&error),
                    "Preset file metadata could not be read.",
                )
            }
        })?;
        if metadata.file_type().is_symlink() {
            return Err(store_error(
                "symlink_rejected",
                "Preset file is a symlink and was rejected.",
            ));
        }
        if !metadata.file_type().is_file() {
            return Err(store_error(
                "not_regular_file",
                "Preset entry is not a regular file.",
            ));
        }
        if metadata.len() > u64::try_from(MAX_PRESET_FILE_BYTES).unwrap_or(u64::MAX) {
            return Err(corrupted_error(id, "file_too_large"));
        }
        fs::read(&path)
            .map_err(|error| store_error(io_kind_label(&error), "Preset file could not be read."))
    }

    fn parse_record(id: &str, bytes: &[u8]) -> Result<LoadedPreset, &'static str> {
        let mut record: PresetRecordDto =
            serde_json::from_slice(bytes).map_err(|_| "invalid_json")?;
        if record.schema_version != PRESET_RECORD_SCHEMA_VERSION {
            return Err("unsupported_schema_version");
        }
        if record.protocol_version != SNAPSHOT_PROTOCOL_VERSION {
            return Err("unsupported_protocol_version");
        }
        if record.record_kind != PRESET_RECORD_KIND {
            return Err("invalid_record_kind");
        }
        if record.preset_id != id || !is_safe_id(&record.preset_id, MAX_PRESET_ID_LEN) {
            return Err("preset_id_mismatch");
        }
        let bank03 = decode_bank_snapshot(
            &record.snapshot.bank03,
            zac009_protocol::BankGroup::Bank3.wire_byte(),
            BANK03_BLOCKS,
            BANK03_BLOCK_SIZE,
        )?;
        let bank04 = decode_bank_snapshot(
            &record.snapshot.bank04,
            zac009_protocol::BankGroup::Bank4.wire_byte(),
            BANK04_BLOCKS,
            BANK04_BLOCK_SIZE,
        )?;
        let globals = decode_globals_snapshot(&record.snapshot.globals)?;

        let mut integrity_warnings = Vec::new();
        // Never trust stored typedFields: re-decode them from verified raw bytes
        // and flag stale/tampered summaries instead of displaying them.
        let decoded_channels =
            build_typed_channels(&bank04).map_err(|_| "typed_fields_decode_failed")?;
        if record.typed_fields.channels != decoded_channels {
            record.typed_fields.channels = decoded_channels;
            integrity_warnings.push(
                "Preset typed fields were inconsistent with raw snapshot bytes and were re-decoded from the raw Bank04 data."
                    .to_owned(),
            );
        }
        if record.typed_fields.note != PRESET_TYPED_FIELDS_NOTE {
            record.typed_fields.note = PRESET_TYPED_FIELDS_NOTE.to_owned();
            integrity_warnings.push(
                "Preset typed-fields note was non-canonical and was normalized on load.".to_owned(),
            );
        }
        // Bind identity/provenance metadata to the content digest recorded as
        // the source snapshot id. Mismatch is non-fatal (raw bytes are still
        // validated) but is surfaced as an integrity warning.
        let digest = snapshot_digest_hex(
            &record.identity,
            &record.provenance.fixture_source,
            &record.provenance.fixtures,
            &bank03,
            &bank04,
            &globals,
        );
        let expected_source_snapshot_id = format!("snap_{digest}");
        if record.source_snapshot_id != expected_source_snapshot_id {
            integrity_warnings.push(
                "Preset sourceSnapshotId does not match its identity/fixture/raw-byte digest; identity metadata may have been edited or is not hash-bound."
                    .to_owned(),
            );
        }
        Ok(LoadedPreset {
            record,
            integrity_warnings,
        })
    }

    /// Read, validate and integrity-check one preset by id.
    ///
    /// Returns the record plus non-fatal integrity warnings (stale typed
    /// fields re-decoded, identity/digest binding mismatch).
    ///
    /// # Errors
    ///
    /// Returns `invalid_preset_id`, `preset_not_found`, `preset_store_error`
    /// or `preset_corrupted` with path-free details.
    pub fn read_with_integrity(&self, id: &str) -> Result<LoadedPreset, StudioError> {
        validate_preset_id(id)?;
        match self.inspect_root(false)? {
            RootState::Missing => return Err(StudioError::preset_not_found()),
            RootState::Present => {}
        }
        let bytes = self.read_file_bytes(id)?;
        Self::parse_record(id, &bytes).map_err(|reason| corrupted_error(id, reason))
    }

    /// Read and validate one preset by id (integrity warnings discarded).
    ///
    /// # Errors
    ///
    /// Returns `invalid_preset_id`, `preset_not_found`, `preset_store_error`
    /// or `preset_corrupted` with path-free details.
    pub fn read(&self, id: &str) -> Result<PresetRecordDto, StudioError> {
        self.read_with_integrity(id).map(|loaded| loaded.record)
    }

    /// Write a new immutable record. Never overwrites an existing id/file.
    ///
    /// # Errors
    ///
    /// Returns validation/store errors with path-free details.
    pub fn write_new(&self, record: &PresetRecordDto) -> Result<(), StudioError> {
        validate_preset_id(&record.preset_id)?;
        if record.schema_version != PRESET_RECORD_SCHEMA_VERSION
            || record.record_kind != PRESET_RECORD_KIND
        {
            return Err(corrupted_error(&record.preset_id, "invalid_record_kind"));
        }
        let _ = decode_bank_snapshot(
            &record.snapshot.bank03,
            zac009_protocol::BankGroup::Bank3.wire_byte(),
            BANK03_BLOCKS,
            BANK03_BLOCK_SIZE,
        )
        .map_err(|reason| corrupted_error(&record.preset_id, reason))?;
        let _ = decode_bank_snapshot(
            &record.snapshot.bank04,
            zac009_protocol::BankGroup::Bank4.wire_byte(),
            BANK04_BLOCKS,
            BANK04_BLOCK_SIZE,
        )
        .map_err(|reason| corrupted_error(&record.preset_id, reason))?;
        let _ = decode_globals_snapshot(&record.snapshot.globals)
            .map_err(|reason| corrupted_error(&record.preset_id, reason))?;

        self.inspect_root(true)?;
        let target = self.preset_path(&record.preset_id);
        match fs::symlink_metadata(&target) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(store_error(
                        "symlink_rejected",
                        "Preset target is a symlink and was rejected.",
                    ));
                }
                return Err(StudioError::new(
                    "preset_store_error",
                    "Preset already exists; immutable records are never overwritten.",
                )
                .with_details(serde_json::json!({
                    "reason": "already_exists",
                    "presetId": record.preset_id,
                })));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(store_error(
                    io_kind_label(&error),
                    "Preset target could not be inspected.",
                ));
            }
        }

        let encoded = serde_json::to_vec_pretty(record).map_err(|_| {
            store_error("serialize_failed", "Preset record could not be serialized.")
        })?;
        if encoded.len() > MAX_PRESET_FILE_BYTES {
            return Err(store_error(
                "file_too_large",
                "Serialized preset record exceeds the size limit.",
            ));
        }
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_path = self.root.join(format!(
            ".{}.tmp.{}.{counter}",
            record.preset_id,
            std::process::id()
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|error| {
                store_error(
                    io_kind_label(&error),
                    "Temporary preset file could not be created.",
                )
            })?;
        if let Err(error) = file.write_all(&encoded).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&temp_path);
            return Err(store_error(
                io_kind_label(&error),
                "Preset file could not be written atomically.",
            ));
        }
        drop(file);
        // `hard_link` fails atomically with `AlreadyExists` when the target
        // exists, so the immutable target file is never overwritten even by a
        // concurrent local writer (no check-then-rename TOCTOU window).
        match fs::hard_link(&temp_path, &target) {
            Ok(()) => {
                let _ = fs::remove_file(&temp_path);
                Ok(())
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let _ = fs::remove_file(&temp_path);
                if let Ok(metadata) = fs::symlink_metadata(&target)
                    && metadata.file_type().is_symlink()
                {
                    return Err(store_error(
                        "symlink_rejected",
                        "Preset target is a symlink and was rejected.",
                    ));
                }
                Err(store_error(
                    "already_exists",
                    "Preset already exists; immutable records are never overwritten.",
                ))
            }
            Err(error) => {
                let _ = fs::remove_file(&temp_path);
                Err(store_error(
                    io_kind_label(&error),
                    "Preset file could not be atomically committed.",
                ))
            }
        }
    }

    /// Delete one preset file by id.
    ///
    /// # Errors
    ///
    /// Returns validation/not-found/symlink/IO structured errors.
    pub fn delete(&self, id: &str) -> Result<(), StudioError> {
        validate_preset_id(id)?;
        match self.inspect_root(false)? {
            RootState::Missing => return Err(StudioError::preset_not_found()),
            RootState::Present => {}
        }
        let target = self.preset_path(id);
        let metadata = fs::symlink_metadata(&target).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                StudioError::preset_not_found()
            } else {
                store_error(
                    io_kind_label(&error),
                    "Preset file metadata could not be read.",
                )
            }
        })?;
        if metadata.file_type().is_symlink() {
            return Err(store_error(
                "symlink_rejected",
                "Preset file is a symlink and was rejected.",
            ));
        }
        if !metadata.file_type().is_file() {
            return Err(store_error(
                "not_regular_file",
                "Preset entry is not a regular file.",
            ));
        }
        fs::remove_file(&target).map_err(|error| {
            store_error(io_kind_label(&error), "Preset file could not be deleted.")
        })
    }

    /// List readable presets and report corrupt/invalid files without failing.
    ///
    /// # Errors
    ///
    /// Returns a structured error only when the preset root itself is invalid
    /// (symlink, non-directory or unreadable).
    pub fn list(&self) -> Result<(Vec<PresetRecordDto>, Vec<PresetFileErrorDto>), StudioError> {
        match self.inspect_root(false)? {
            RootState::Missing => return Ok((Vec::new(), Vec::new())),
            RootState::Present => {}
        }
        let entries = fs::read_dir(&self.root).map_err(|error| {
            store_error(
                io_kind_label(&error),
                "Preset storage directory could not be listed.",
            )
        })?;
        let mut records = Vec::new();
        let mut errors = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    errors.push(file_error(
                        "unreadable-entry",
                        io_kind_label(&error),
                        "A preset directory entry could not be read.",
                    ));
                    continue;
                }
            };
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                errors.push(file_error(
                    "non-utf8-name",
                    "invalid_filename",
                    "A preset file name is not valid UTF-8.",
                ));
                continue;
            };
            if name.starts_with('.') {
                // Atomic temp files are dot-prefixed and never listed.
                continue;
            }
            let Some(id) = name.strip_suffix(".json") else {
                errors.push(file_error(
                    name,
                    "invalid_filename",
                    "Preset files must be named <presetId>.json.",
                ));
                continue;
            };
            if !is_safe_id(id, MAX_PRESET_ID_LEN) {
                errors.push(file_error(
                    name,
                    "invalid_filename",
                    "Preset file name is not a valid preset id.",
                ));
                continue;
            }
            match fs::symlink_metadata(entry.path()) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    errors.push(file_error(
                        name,
                        "symlink_rejected",
                        "Preset file is a symlink and was skipped.",
                    ));
                    continue;
                }
                Ok(metadata) if !metadata.file_type().is_file() => {
                    errors.push(file_error(
                        name,
                        "not_regular_file",
                        "Preset entry is not a regular file.",
                    ));
                    continue;
                }
                Ok(_) => {}
                Err(error) => {
                    errors.push(file_error(
                        name,
                        io_kind_label(&error),
                        "Preset file metadata could not be read.",
                    ));
                    continue;
                }
            }
            match self.read(id) {
                Ok(record) => records.push(record),
                Err(error) => {
                    let reason = error
                        .details
                        .as_ref()
                        .and_then(|details| details.get("reason"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| "preset_corrupted".to_owned());
                    errors.push(file_error(
                        name,
                        &reason,
                        "Preset file could not be loaded and was skipped.",
                    ));
                }
            }
        }
        records.sort_by(|left, right| {
            left.series_id
                .cmp(&right.series_id)
                .then(left.version.cmp(&right.version))
                .then(left.preset_id.cmp(&right.preset_id))
        });
        errors.sort_by(|left, right| left.file.cmp(&right.file));
        Ok((records, errors))
    }
}
