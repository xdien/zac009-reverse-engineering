//! Local immutable versioned preset library and read-only compare.
//!
//! Preset save/get/list/delete are local library operations only; they never
//! send A1 frames or mutate the simulator/device state. Compare captures
//! current simulator state through the read-only session when requested and
//! reports exact raw/decoded differences using core codecs.

use zac009_core::fields::crossover::decode_r32;
use zac009_core::fields::output::decode_output;
use zac009_core::fields::peq::decode_band;
use zac009_core::fields::routing::decode_r33;
use zac009_core::{ChannelId, CoreError};
use zac009_protocol::BankGroup;
use zac009_simulator::sha256_hex;

use crate::diagnostics::{OperationHistoryDto, delta_u32, frame_counts};
use crate::dto::ChannelSummaryDto;
use crate::dto_ops::{
    CompareByteDiffDto, CompareChannelDto, CompareRecordDto, CompareReferenceDto, CompareRequest,
    CompareResponse, CompareSourceRequest, DecodedFieldDiffDto, GlobalsSnapshotDto,
    MAX_PRESET_DESCRIPTION_CHARS, MAX_PRESET_NAME_CHARS, PRESET_RECORD_KIND,
    PRESET_RECORD_SCHEMA_VERSION, PRESET_TYPED_FIELDS_NOTE, PresetDeleteResponse, PresetIdRequest,
    PresetListResponse, PresetLoadSnapshotResponse, PresetLoadedMetadataDto, PresetProvenanceDto,
    PresetRecordDto, PresetResponse, PresetSaveRequest, PresetSnapshotDto, PresetSummaryDto,
    PresetTypedFieldsDto, SNAPSHOT_PROTOCOL_VERSION, SNAPSHOT_SCHEMA_VERSION, SafetyFlagsDto,
    SnapshotDigestsDto, SnapshotDto, SnapshotIdentityDto,
};
use crate::error::StudioError;
use crate::mapping::{build_channel_summary, hex, record_kind};
use crate::messages::{
    compare_limitations, compare_warnings, connection_warnings, preset_library_limitations,
    preset_library_warnings, preset_load_snapshot_limitations, preset_load_snapshot_warnings,
    snapshot_limitations,
};
use crate::preset_store::PresetStore;
use crate::service::{Inner, ReadyState, StudioService};
use crate::snapshots::{
    BANK03_BLOCK_SIZE, BANK03_BLOCKS, BANK04_BLOCK_SIZE, BANK04_BLOCKS, CAPTURE_READ_CALLS,
    CapturedSnapshot, capture_snapshot, decode_bank_snapshot, decode_globals_snapshot, is_safe_id,
    now_ms, snapshot_digest_hex,
};

const MAX_PRESET_ID_LEN: usize = 128;
const MAX_SNAPSHOT_ID_LEN: usize = 128;
const RECORD_SIZE: usize = 8;
const RECORDS_PER_BLOCK: usize = 37;

fn ready_state(inner: &mut Inner) -> Result<&mut ReadyState, StudioError> {
    match inner {
        Inner::Ready(state) => Ok(state),
        Inner::Failed(state) => Err(state.failure.clone()),
    }
}

fn validate_name(raw: &str) -> Result<String, StudioError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(StudioError::invalid_preset_metadata(
            "empty_name",
            "Preset name must not be empty.",
        ));
    }
    if name.chars().count() > MAX_PRESET_NAME_CHARS {
        return Err(StudioError::invalid_preset_metadata(
            "name_too_long",
            "Preset name exceeds the maximum length.",
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(StudioError::invalid_preset_metadata(
            "name_control_chars",
            "Preset name must not contain control characters.",
        ));
    }
    Ok(name.to_owned())
}

fn validate_description(raw: Option<&str>) -> Result<Option<String>, StudioError> {
    let Some(description) = raw else {
        return Ok(None);
    };
    if description.chars().count() > MAX_PRESET_DESCRIPTION_CHARS {
        return Err(StudioError::invalid_preset_metadata(
            "description_too_long",
            "Preset description exceeds the maximum length.",
        ));
    }
    if description
        .chars()
        .any(|ch| ch.is_control() && ch != '\n' && ch != '\r' && ch != '\t')
    {
        return Err(StudioError::invalid_preset_metadata(
            "description_control_chars",
            "Preset description contains unsupported control characters.",
        ));
    }
    Ok(Some(description.to_owned()))
}

/// Decode typed per-channel summaries from verified raw Bank04 bytes.
///
/// # Errors
///
/// Returns a structured decode/geometry error; never panics.
pub(crate) fn build_typed_channels(bank04: &[u8]) -> Result<Vec<ChannelSummaryDto>, StudioError> {
    let mut channels = Vec::with_capacity(BANK04_BLOCKS);
    for number in 1..=10_u8 {
        let channel = ChannelId::new(number).map_err(|_error| {
            StudioError::new(
                "preset_decode_failed",
                "Channel index is outside H1..H10 while decoding typed preset fields.",
            )
            .with_details(serde_json::json!({ "reason": "invalid_channel_index" }))
        })?;
        let start = usize::from(channel.block_index()) * BANK04_BLOCK_SIZE;
        let end = start + BANK04_BLOCK_SIZE;
        let Some(block) = bank04.get(start..end) else {
            return Err(StudioError::new(
                "preset_decode_failed",
                "Preset Bank04 geometry is invalid while decoding typed fields.",
            )
            .with_details(serde_json::json!({ "reason": "unexpected_block_size" })));
        };
        channels.push(build_channel_summary(channel, block)?);
    }
    Ok(channels)
}

fn summary_from_record(record: &PresetRecordDto) -> PresetSummaryDto {
    PresetSummaryDto {
        preset_id: record.preset_id.clone(),
        series_id: record.series_id.clone(),
        version: record.version,
        name: record.name.clone(),
        description: record.description.clone(),
        created_at: record.created_at,
        schema_version: record.schema_version,
        record_kind: record.record_kind.clone(),
        source: record.source.clone(),
        device_identity: record.identity.identity.clone(),
        firmware: record.identity.firmware.clone(),
        mode: record.identity.mode,
        mode_status: record.identity.mode_status.clone(),
        source_snapshot_id: record.source_snapshot_id.clone(),
        bank03_sha256: record.snapshot.bank03.sha256.clone(),
        bank04_sha256: record.snapshot.bank04.sha256.clone(),
        globals_sha256: record.snapshot.globals.sha256.clone(),
    }
}

fn preset_wrapper(record: PresetRecordDto) -> PresetResponse {
    PresetResponse {
        ok: true,
        simulated: true,
        transport: "simulator".to_owned(),
        local_library_operation: true,
        device_write: false,
        preset: record,
        warnings: preset_library_warnings(),
        limitations: preset_library_limitations(),
        verification: SafetyFlagsDto::none(),
    }
}

impl StudioService {
    /// List local preset records, tolerating corrupted files with a report.
    ///
    /// # Errors
    ///
    /// Returns a structured store error only when the preset root itself is
    /// unusable (symlink, non-directory or unreadable).
    pub fn presets_list(&self) -> Result<PresetListResponse, StudioError> {
        let (records, errors) = self.preset_store().list()?;
        let summary = format!(
            "listed {} preset(s) with {} skipped file error(s)",
            records.len(),
            errors.len()
        );
        let presets = records.iter().map(summary_from_record).collect();
        self.record_local_history("presets_list", summary, "ok", None);
        Ok(PresetListResponse {
            ok: true,
            simulated: true,
            transport: "simulator".to_owned(),
            local_library_operation: true,
            device_write: false,
            presets,
            errors,
            warnings: preset_library_warnings(),
            limitations: preset_library_limitations(),
            verification: SafetyFlagsDto::none(),
        })
    }

    /// Read one local preset by id.
    ///
    /// # Errors
    ///
    /// Returns `invalid_preset_id`, `preset_not_found`, `preset_corrupted` or
    /// a structured store error, never panicking and never leaking paths.
    pub fn preset_get(&self, request: PresetIdRequest) -> Result<PresetResponse, StudioError> {
        let loaded = self
            .preset_store()
            .read_with_integrity(&request.preset_id)?;
        let mut response = preset_wrapper(loaded.record);
        response.warnings.extend(loaded.integrity_warnings);
        self.record_local_history(
            "preset_get",
            "read local preset record".to_owned(),
            "ok",
            None,
        );
        Ok(response)
    }

    fn record_local_history(
        &self,
        action: &str,
        summary: String,
        result: &str,
        error_code: Option<&str>,
    ) {
        let mut inner = self.lock_inner();
        if let Inner::Ready(state) = &mut *inner {
            let mut entry = OperationHistoryDto::new(action, summary);
            entry.result = Some(result.to_owned());
            entry.error_code = error_code.map(str::to_owned);
            state.record_history(entry);
        }
    }

    /// Delete one local preset by id.
    ///
    /// # Errors
    ///
    /// Returns `invalid_preset_id`, `preset_not_found` or a structured store
    /// error.
    pub fn preset_delete(
        &self,
        request: PresetIdRequest,
    ) -> Result<PresetDeleteResponse, StudioError> {
        self.preset_store().delete(&request.preset_id)?;
        self.record_local_history(
            "preset_delete",
            "deleted local preset record".to_owned(),
            "ok",
            None,
        );
        Ok(PresetDeleteResponse {
            ok: true,
            simulated: true,
            transport: "simulator".to_owned(),
            local_library_operation: true,
            device_write: false,
            deleted_preset_id: request.preset_id,
            warnings: preset_library_warnings(),
            limitations: preset_library_limitations(),
            verification: SafetyFlagsDto::none(),
        })
    }

    /// Save current simulator snapshot (or a referenced snapshot) as a new
    /// immutable versioned preset record.
    ///
    /// # Errors
    ///
    /// Returns structured validation/snapshot/store errors; never overwrites
    /// an existing record and never writes to the simulator/device.
    pub fn preset_save(&self, request: PresetSaveRequest) -> Result<PresetResponse, StudioError> {
        let name = validate_name(&request.name)?;
        let description = validate_description(request.description.as_deref())?;
        if let Some(snapshot_id) = &request.snapshot_id
            && !is_safe_id(snapshot_id, MAX_SNAPSHOT_ID_LEN)
        {
            return Err(StudioError::invalid_snapshot_id());
        }
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let captured = match &request.snapshot_id {
            Some(snapshot_id) => state
                .snapshots
                .get(snapshot_id)
                .cloned()
                .ok_or_else(StudioError::snapshot_not_found)?,
            None => {
                let captured =
                    capture_snapshot(&mut state.session, &state.fixtures, &state.fixture_source)?;
                state.read_calls = state.read_calls.saturating_add(CAPTURE_READ_CALLS);
                state
                    .snapshots
                    .insert(captured.dto.snapshot_id.clone(), captured.clone());
                captured
            }
        };
        let channels = build_typed_channels(&captured.bank04)?;
        let store = self.preset_store();
        let (existing, _list_errors) = store.list()?;
        let matching = existing
            .iter()
            .filter(|record| record.name == name)
            .collect::<Vec<_>>();
        let (series_id, version) = match matching.iter().max_by_key(|record| record.version) {
            Some(latest) => (
                latest.series_id.clone(),
                latest.version.saturating_add(1).max(1),
            ),
            None => (format!("series_{:x}_{:x}", now_ms(), self.allocate_id()), 1),
        };
        let mut preset_id = format!("preset_{:x}_{:x}", now_ms(), self.allocate_id());
        while store.contains_id(&preset_id) {
            preset_id = format!("preset_{:x}_{:x}", now_ms(), self.allocate_id());
        }
        let record = PresetRecordDto {
            schema_version: PRESET_RECORD_SCHEMA_VERSION,
            record_kind: PRESET_RECORD_KIND.to_owned(),
            protocol_version: SNAPSHOT_PROTOCOL_VERSION,
            preset_id,
            series_id,
            version,
            name,
            description,
            created_at: now_ms(),
            source: "simulator".to_owned(),
            identity: captured.dto.identity.clone(),
            provenance: PresetProvenanceDto {
                fixture_source: captured.dto.fixture_source.clone(),
                fixtures: captured.dto.fixtures.clone(),
            },
            source_snapshot_id: captured.dto.snapshot_id.clone(),
            source_captured_at: captured.dto.captured_at,
            snapshot: PresetSnapshotDto {
                bank03: captured.dto.bank03.clone(),
                bank04: captured.dto.bank04.clone(),
                globals: captured.dto.globals.clone(),
            },
            typed_fields: PresetTypedFieldsDto {
                channels,
                note: PRESET_TYPED_FIELDS_NOTE.to_owned(),
            },
            warnings: captured.dto.warnings.clone(),
            limitations: captured.dto.limitations.clone(),
        };
        store.write_new(&record)?;
        let mut entry = OperationHistoryDto::new(
            "preset_save",
            format!("saved local immutable preset {}", record.preset_id),
        );
        entry.result = Some("ok".to_owned());
        state.record_history(entry);
        Ok(preset_wrapper(record))
    }

    /// Load a saved local preset's source snapshot into the current session's
    /// in-memory snapshot registry with full integrity revalidation.
    ///
    /// Zero writes, zero simulator reads, no device access. The registered
    /// snapshot id is usable by `studio_plan_restore` only; nothing is planned,
    /// applied or restored automatically.
    ///
    /// # Errors
    ///
    /// Returns structured invalid-id/not-found/corrupted/store errors; the
    /// stored service failure when the simulator service is not ready; or a
    /// `snapshot_registry_conflict` error if a different in-memory snapshot
    /// already occupies the recomputed content-addressed id.
    pub fn preset_load_snapshot(
        &self,
        request: PresetIdRequest,
    ) -> Result<PresetLoadSnapshotResponse, StudioError> {
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let loaded = self
            .preset_store()
            .read_with_integrity(&request.preset_id)?;
        let record = loaded.record;
        let bank03 = decode_bank_snapshot(
            &record.snapshot.bank03,
            BankGroup::Bank3.wire_byte(),
            BANK03_BLOCKS,
            BANK03_BLOCK_SIZE,
        )
        .map_err(|reason| preset_decode_error(&record.preset_id, reason))?;
        let bank04 = decode_bank_snapshot(
            &record.snapshot.bank04,
            BankGroup::Bank4.wire_byte(),
            BANK04_BLOCKS,
            BANK04_BLOCK_SIZE,
        )
        .map_err(|reason| preset_decode_error(&record.preset_id, reason))?;
        let globals = decode_globals_snapshot(&record.snapshot.globals)
            .map_err(|reason| preset_decode_error(&record.preset_id, reason))?;
        let snapshot_digest = snapshot_digest_hex(
            &record.identity,
            &record.provenance.fixture_source,
            &record.provenance.fixtures,
            &bank03,
            &bank04,
            &globals,
        );
        let snapshot_id = format!("snap_{snapshot_digest}");
        let mut warnings = preset_load_snapshot_warnings();
        warnings.extend(loaded.integrity_warnings);
        if record.source_snapshot_id != snapshot_id {
            warnings.push(
                "Registered snapshot id was recomputed from verified preset content/identity and differs from the preset's recorded sourceSnapshotId; restore planning uses the recomputed id."
                    .to_owned(),
            );
        }
        let existing = state.snapshots.get(&snapshot_id).cloned();
        if let Some(existing) = existing {
            let same = existing.bank03 == bank03
                && existing.bank04 == bank04
                && existing.globals == globals
                && existing.dto.identity == record.identity
                && existing.dto.fixture_source == record.provenance.fixture_source
                && existing.dto.fixtures == record.provenance.fixtures;
            if !same {
                return Err(StudioError::new(
                    "snapshot_registry_conflict",
                    "A different in-memory snapshot already uses the recomputed snapshot id.",
                )
                .with_details(serde_json::json!({
                    "snapshotId": snapshot_id,
                    "reason": "snapshot_id_conflict",
                })));
            }
            warnings.push(
                "An identical snapshot was already present in this session's in-memory registry; the content-addressed entry was reused deterministically."
                    .to_owned(),
            );
        } else {
            let captured_at = now_ms();
            let dto = SnapshotDto {
                ok: true,
                simulated: true,
                transport: "simulator".to_owned(),
                snapshot_id: snapshot_id.clone(),
                captured_at,
                source: format!("preset:{}", record.preset_id),
                schema_version: SNAPSHOT_SCHEMA_VERSION,
                protocol_version: record.protocol_version,
                fixture_source: record.provenance.fixture_source.clone(),
                identity: record.identity.clone(),
                fixtures: record.provenance.fixtures.clone(),
                bank03: record.snapshot.bank03.clone(),
                bank04: record.snapshot.bank04.clone(),
                globals: GlobalsSnapshotDto {
                    source: record.snapshot.globals.source.clone(),
                    not_device_capture: record.snapshot.globals.not_device_capture,
                    raw_hex: record.snapshot.globals.raw_hex.clone(),
                    size: record.snapshot.globals.size,
                    sha256: record.snapshot.globals.sha256.clone(),
                },
                digests: SnapshotDigestsDto {
                    bank03_sha256: record.snapshot.bank03.sha256.clone(),
                    bank04_sha256: record.snapshot.bank04.sha256.clone(),
                    globals_sha256: record.snapshot.globals.sha256.clone(),
                    snapshot_digest: snapshot_digest.clone(),
                },
                warnings: {
                    let mut snapshot_warnings = connection_warnings();
                    snapshot_warnings.push(format!(
                        "Snapshot was loaded from local preset {} rather than captured from a live device.",
                        record.preset_id
                    ));
                    snapshot_warnings
                },
                limitations: snapshot_limitations(),
                verification: SafetyFlagsDto::none(),
            };
            state.snapshots.insert(
                snapshot_id.clone(),
                CapturedSnapshot {
                    dto,
                    bank03: bank03.clone(),
                    bank04: bank04.clone(),
                    globals: globals.clone(),
                    source_preset_id: Some(record.preset_id.clone()),
                },
            );
        }
        let mut entry = OperationHistoryDto::new(
            "preset_load_snapshot",
            "loaded snapshot from local preset (zero device writes)".to_owned(),
        );
        entry.result = Some("ok".to_owned());
        entry.writes_attempted = 0;
        entry.writes_performed = false;
        entry.a1_frames = 0;
        entry.a2_frames = 0;
        entry.ack_received = Some(false);
        entry.readback_performed = Some(false);
        entry.readback_matches = Some(false);
        state.record_history(entry);
        Ok(PresetLoadSnapshotResponse {
            ok: true,
            simulated: true,
            transport: "simulator".to_owned(),
            local_library_operation: true,
            device_write: false,
            loaded_from_preset: true,
            preset_id: record.preset_id.clone(),
            snapshot_id: snapshot_id.clone(),
            metadata: PresetLoadedMetadataDto {
                preset_id: record.preset_id.clone(),
                series_id: record.series_id.clone(),
                version: record.version,
                name: record.name.clone(),
                created_at: record.created_at,
                source: record.source.clone(),
                identity: record.identity.clone(),
                fixture_source: record.provenance.fixture_source.clone(),
                source_snapshot_id: record.source_snapshot_id.clone(),
                source_captured_at: record.source_captured_at,
                schema_version: record.schema_version,
                protocol_version: record.protocol_version,
                bank03_sha256: record.snapshot.bank03.sha256.clone(),
                bank04_sha256: record.snapshot.bank04.sha256.clone(),
                globals_sha256: record.snapshot.globals.sha256.clone(),
                snapshot_digest,
            },
            warnings,
            limitations: preset_load_snapshot_limitations(),
            verification: SafetyFlagsDto::none(),
        })
    }

    /// Read-only compare of base vs target local preset/snapshot/current state.
    ///
    /// # Errors
    ///
    /// Returns structured validation/not-found/decode/store errors; performs
    /// zero writes and sends zero A1 frames.
    pub fn compare(&self, request: CompareRequest) -> Result<CompareResponse, StudioError> {
        let base_selection = validate_compare_source(&request.base)?;
        let target_selection = validate_compare_source(&request.target)?;
        let mut inner = self.lock_inner();
        let state = ready_state(&mut inner)?;
        let store = self.preset_store();
        let (a1_before, a2_before) = frame_counts(&state.device);
        let base = resolve_compare_side(&store, state, &base_selection)?;
        let target = resolve_compare_side(&store, state, &target_selection)?;
        let mut metadata_warnings = vec![
            "Device/preset mode is unknown (mode: null) for both references; mode equality cannot be assessed."
                .to_owned(),
        ];
        metadata_warnings.extend(base.integrity_warnings.iter().cloned());
        metadata_warnings.extend(target.integrity_warnings.iter().cloned());
        if base.reference.device_identity != target.reference.device_identity {
            metadata_warnings.push(
                "Device identity metadata differs between base and target references.".to_owned(),
            );
        }
        if base.reference.firmware != target.reference.firmware {
            metadata_warnings
                .push("Firmware metadata differs between base and target references.".to_owned());
        }
        if base.reference.serial != target.reference.serial {
            metadata_warnings.push(
                "Serial marker metadata differs between base and target references.".to_owned(),
            );
        }
        if base.reference.vendor_id != target.reference.vendor_id
            || base.reference.product_id != target.reference.product_id
        {
            metadata_warnings.push(
                "USB vendor/product metadata differs between base and target references."
                    .to_owned(),
            );
        }
        let bank03_equal = base.bank03 == target.bank03;
        let globals_equal = base.globals == target.globals;
        if !bank03_equal {
            metadata_warnings.push(
                "Bank03 diagnostic bytes differ (read-only; not writable through Bank04 record plans)."
                    .to_owned(),
            );
        }
        if !globals_equal {
            metadata_warnings.push(
                "Globals bytes differ (not writable through the narrow record change set)."
                    .to_owned(),
            );
        }
        let mut channels = Vec::with_capacity(BANK04_BLOCKS);
        let mut total_unchanged: u32 = 0;
        let mut total_changed: u32 = 0;
        for number in 1..=10_u8 {
            let channel = ChannelId::new(number).map_err(|_error| {
                StudioError::new(
                    "compare_failed",
                    "Channel index is outside H1..H10 while comparing.",
                )
                .with_details(serde_json::json!({ "reason": "invalid_channel_index" }))
            })?;
            let block = channel.block_index();
            let start = usize::from(block) * BANK04_BLOCK_SIZE;
            let end = start + BANK04_BLOCK_SIZE;
            let Some(base_block) = base.bank04.get(start..end) else {
                return Err(compare_geometry_error());
            };
            let Some(target_block) = target.bank04.get(start..end) else {
                return Err(compare_geometry_error());
            };
            let mut unchanged: u32 = 0;
            let mut changed_records = Vec::new();
            for record in 0_u8..u8::try_from(RECORDS_PER_BLOCK).unwrap_or(u8::MAX) {
                let Some(base_record) = record_slice(base_block, record) else {
                    return Err(compare_geometry_error());
                };
                let Some(target_record) = record_slice(target_block, record) else {
                    return Err(compare_geometry_error());
                };
                if base_record == target_record {
                    unchanged = unchanged.saturating_add(1);
                    continue;
                }
                let mut byte_diffs = Vec::new();
                for offset in 0..RECORD_SIZE {
                    if base_record[offset] == target_record[offset] {
                        continue;
                    }
                    byte_diffs.push(CompareByteDiffDto {
                        record_offset: u8::try_from(offset).unwrap_or(u8::MAX),
                        block_offset: usize::from(record) * RECORD_SIZE + offset,
                        base: base_record[offset],
                        target: target_record[offset],
                    });
                }
                changed_records.push(CompareRecordDto {
                    record,
                    kind: record_kind(usize::from(record)).to_owned(),
                    base_raw_hex: hex(&base_record),
                    target_raw_hex: hex(&target_record),
                    byte_diffs,
                    decoded_diff: decode_record_diff(record, &base_record, &target_record),
                });
            }
            let changed = u32::try_from(changed_records.len()).unwrap_or(u32::MAX);
            total_unchanged = total_unchanged.saturating_add(unchanged);
            total_changed = total_changed.saturating_add(changed);
            channels.push(CompareChannelDto {
                channel: channel.label().to_owned(),
                channel_number: channel.number(),
                block_index: block,
                block_sha256_base: sha256_hex(base_block),
                block_sha256_target: sha256_hex(target_block),
                unchanged_record_count: unchanged,
                changed_record_count: changed,
                changed_records,
            });
        }
        let total_records = u32::try_from(BANK04_BLOCKS * RECORDS_PER_BLOCK).unwrap_or(u32::MAX);
        let mut warnings = compare_warnings();
        warnings.extend(metadata_warnings.iter().cloned());
        let (a1_after, a2_after) = frame_counts(&state.device);
        let mut entry = OperationHistoryDto::new(
            "compare",
            format!(
                "compared references: {} changed / {} unchanged record(s)",
                total_changed, total_unchanged
            ),
        );
        entry.result = Some("ok".to_owned());
        entry.a1_frames = delta_u32(a1_after, a1_before);
        entry.a2_frames = delta_u32(a2_after, a2_before);
        entry.writes_attempted = 0;
        entry.writes_performed = false;
        entry.readback_performed = Some(true);
        entry.readback_matches = Some(total_changed == 0);
        state.record_history(entry);
        Ok(CompareResponse {
            ok: true,
            simulated: true,
            transport: "simulator".to_owned(),
            read_only_operation: true,
            base: base.reference,
            target: target.reference,
            metadata_warnings,
            bank03_equal,
            globals_equal,
            total_records,
            unchanged_records: total_unchanged,
            changed_records: total_changed,
            channels,
            warnings,
            limitations: compare_limitations(),
            verification: SafetyFlagsDto::none(),
        })
    }
}

fn compare_geometry_error() -> StudioError {
    StudioError::new(
        "compare_failed",
        "Snapshot Bank04 geometry is invalid while comparing references.",
    )
    .with_details(serde_json::json!({ "reason": "unexpected_block_size" }))
}

fn record_slice(block: &[u8], record: u8) -> Option<[u8; RECORD_SIZE]> {
    let start = usize::from(record) * RECORD_SIZE;
    let end = start + RECORD_SIZE;
    let slice = block.get(start..end)?;
    let mut out = [0_u8; RECORD_SIZE];
    out.copy_from_slice(slice);
    Some(out)
}

enum CompareSelection {
    Preset(String),
    Snapshot(String),
    Current,
}

fn validate_compare_source(source: &CompareSourceRequest) -> Result<CompareSelection, StudioError> {
    let mut selected = 0_u8;
    if source.preset_id.is_some() {
        selected = selected.saturating_add(1);
    }
    if source.snapshot_id.is_some() {
        selected = selected.saturating_add(1);
    }
    if source.current == Some(true) {
        selected = selected.saturating_add(1);
    } else if source.current == Some(false)
        && source.preset_id.is_none()
        && source.snapshot_id.is_none()
    {
        return Err(StudioError::invalid_request("studio_compare"));
    }
    if selected != 1 {
        return Err(StudioError::invalid_request("studio_compare"));
    }
    if let Some(id) = &source.preset_id {
        if !is_safe_id(id, MAX_PRESET_ID_LEN) {
            return Err(StudioError::invalid_preset_id());
        }
        return Ok(CompareSelection::Preset(id.clone()));
    }
    if let Some(id) = &source.snapshot_id {
        if !is_safe_id(id, MAX_SNAPSHOT_ID_LEN) {
            return Err(StudioError::invalid_snapshot_id());
        }
        return Ok(CompareSelection::Snapshot(id.clone()));
    }
    Ok(CompareSelection::Current)
}

struct ResolvedCompareSide {
    reference: CompareReferenceDto,
    bank03: Vec<u8>,
    bank04: Vec<u8>,
    globals: Vec<u8>,
    integrity_warnings: Vec<String>,
}

struct ReferenceMeta<'a> {
    kind: &'a str,
    id: Option<String>,
    name: Option<String>,
    captured_at: Option<u64>,
    source: &'a str,
    identity: &'a SnapshotIdentityDto,
    fixture_source: &'a str,
}

fn identity_reference(
    meta: ReferenceMeta<'_>,
    bank03: &[u8],
    bank04: &[u8],
    globals: &[u8],
) -> CompareReferenceDto {
    CompareReferenceDto {
        kind: meta.kind.to_owned(),
        id: meta.id,
        name: meta.name,
        captured_at: meta.captured_at,
        source: meta.source.to_owned(),
        device_identity: meta.identity.identity.clone(),
        vendor_id: meta.identity.vendor_id,
        product_id: meta.identity.product_id,
        firmware: meta.identity.firmware.clone(),
        serial: meta.identity.serial.clone(),
        mode: meta.identity.mode,
        mode_status: meta.identity.mode_status.clone(),
        fixture_source: meta.fixture_source.to_owned(),
        bank03_sha256: sha256_hex(bank03),
        bank04_sha256: sha256_hex(bank04),
        globals_sha256: sha256_hex(globals),
    }
}

fn resolve_compare_side(
    store: &PresetStore,
    state: &mut ReadyState,
    selection: &CompareSelection,
) -> Result<ResolvedCompareSide, StudioError> {
    match selection {
        CompareSelection::Preset(id) => {
            let loaded = store.read_with_integrity(id)?;
            let integrity_warnings = loaded.integrity_warnings;
            let record = loaded.record;
            let bank03 = decode_bank_snapshot(
                &record.snapshot.bank03,
                BankGroup::Bank3.wire_byte(),
                BANK03_BLOCKS,
                BANK03_BLOCK_SIZE,
            )
            .map_err(|reason| preset_decode_error(&record.preset_id, reason))?;
            let bank04 = decode_bank_snapshot(
                &record.snapshot.bank04,
                BankGroup::Bank4.wire_byte(),
                BANK04_BLOCKS,
                BANK04_BLOCK_SIZE,
            )
            .map_err(|reason| preset_decode_error(&record.preset_id, reason))?;
            let globals = decode_globals_snapshot(&record.snapshot.globals)
                .map_err(|reason| preset_decode_error(&record.preset_id, reason))?;
            let reference = identity_reference(
                ReferenceMeta {
                    kind: "preset",
                    id: Some(record.preset_id.clone()),
                    name: Some(record.name.clone()),
                    captured_at: Some(record.created_at),
                    source: &record.source,
                    identity: &record.identity,
                    fixture_source: &record.provenance.fixture_source,
                },
                &bank03,
                &bank04,
                &globals,
            );
            Ok(ResolvedCompareSide {
                reference,
                bank03,
                bank04,
                globals,
                integrity_warnings,
            })
        }
        CompareSelection::Snapshot(id) => {
            let snapshot = state
                .snapshots
                .get(id)
                .cloned()
                .ok_or_else(StudioError::snapshot_not_found)?;
            let reference = identity_reference(
                ReferenceMeta {
                    kind: "snapshot",
                    id: Some(id.clone()),
                    name: None,
                    captured_at: Some(snapshot.dto.captured_at),
                    source: &snapshot.dto.source,
                    identity: &snapshot.dto.identity,
                    fixture_source: &snapshot.dto.fixture_source,
                },
                &snapshot.bank03,
                &snapshot.bank04,
                &snapshot.globals,
            );
            Ok(ResolvedCompareSide {
                reference,
                bank03: snapshot.bank03,
                bank04: snapshot.bank04,
                globals: snapshot.globals,
                integrity_warnings: Vec::new(),
            })
        }
        CompareSelection::Current => {
            let captured =
                capture_snapshot(&mut state.session, &state.fixtures, &state.fixture_source)?;
            state.read_calls = state.read_calls.saturating_add(CAPTURE_READ_CALLS);
            let reference = identity_reference(
                ReferenceMeta {
                    kind: "current",
                    id: Some(captured.dto.snapshot_id.clone()),
                    name: None,
                    captured_at: Some(captured.dto.captured_at),
                    source: &captured.dto.source,
                    identity: &captured.dto.identity,
                    fixture_source: &captured.dto.fixture_source,
                },
                &captured.bank03,
                &captured.bank04,
                &captured.globals,
            );
            Ok(ResolvedCompareSide {
                reference,
                bank03: captured.bank03,
                bank04: captured.bank04,
                globals: captured.globals,
                integrity_warnings: Vec::new(),
            })
        }
    }
}

fn preset_decode_error(preset_id: &str, reason: &'static str) -> StudioError {
    StudioError::new(
        "preset_corrupted",
        format!("Preset {preset_id} snapshot data is corrupted."),
    )
    .with_details(serde_json::json!({
        "presetId": preset_id,
        "reason": reason,
    }))
}

fn emit_decoded(
    out: &mut Vec<DecodedFieldDiffDto>,
    field: &str,
    evidence_class: &str,
    base: String,
    target: String,
) {
    if base != target {
        out.push(DecodedFieldDiffDto {
            field: field.to_owned(),
            evidence_class: evidence_class.to_owned(),
            base,
            target,
        });
    }
}

fn fallback_decoded(
    base: &[u8; RECORD_SIZE],
    target: &[u8; RECORD_SIZE],
) -> Vec<DecodedFieldDiffDto> {
    vec![DecodedFieldDiffDto {
        field: "record.raw (decode_failed)".to_owned(),
        evidence_class: "UNKNOWN".to_owned(),
        base: hex(base),
        target: hex(target),
    }]
}

fn decode_known_status<T>(result: Result<T, CoreError>) -> Result<T, ()> {
    result.map_err(|_| ())
}

fn decode_record_diff(
    record: u8,
    base: &[u8; RECORD_SIZE],
    target: &[u8; RECORD_SIZE],
) -> Vec<DecodedFieldDiffDto> {
    let mut out = Vec::new();
    if record <= 30 {
        let (Ok(base_band), Ok(target_band)) = (
            decode_known_status(decode_band(base, Some(record))),
            decode_known_status(decode_band(target, Some(record))),
        ) else {
            return fallback_decoded(base, target);
        };
        emit_decoded(
            &mut out,
            "eq.freq.hz",
            base_band.freq.encoding_evidence.class.as_str(),
            base_band.freq.hz.to_string(),
            target_band.freq.hz.to_string(),
        );
        emit_decoded(
            &mut out,
            "eq.freq.raw",
            base_band.freq.encoding_evidence.class.as_str(),
            base_band.freq.raw.to_string(),
            target_band.freq.raw.to_string(),
        );
        emit_decoded(
            &mut out,
            "eq.gain.db",
            base_band.gain.encoding_evidence.class.as_str(),
            format!("{:.4}", base_band.gain.db),
            format!("{:.4}", target_band.gain.db),
        );
        emit_decoded(
            &mut out,
            "eq.gain.raw",
            base_band.gain.encoding_evidence.class.as_str(),
            base_band.gain.raw.to_string(),
            target_band.gain.raw.to_string(),
        );
        emit_decoded(
            &mut out,
            "eq.bandwidth.oct",
            base_band.bandwidth.encoding_evidence.class.as_str(),
            format!("{:.4}", base_band.bandwidth.octaves),
            format!("{:.4}", target_band.bandwidth.octaves),
        );
        emit_decoded(
            &mut out,
            "eq.bandwidth.raw",
            base_band.bandwidth.encoding_evidence.class.as_str(),
            base_band.bandwidth.raw.to_string(),
            target_band.bandwidth.raw.to_string(),
        );
        emit_decoded(
            &mut out,
            "eq.unknown_pad.hex",
            base_band.pad_evidence.class.as_str(),
            hex(&base_band.pad),
            hex(&target_band.pad),
        );
        return out;
    }
    match record {
        31 => {
            let (Ok(base_out), Ok(target_out)) = (
                decode_known_status(decode_output(base)),
                decode_known_status(decode_output(target)),
            ) else {
                return fallback_decoded(base, target);
            };
            emit_decoded(
                &mut out,
                "output.enable.raw",
                base_out.enable.evidence.class.as_str(),
                base_out.enable.raw.to_string(),
                target_out.enable.raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "output.polarity.raw",
                base_out.polarity.evidence.class.as_str(),
                base_out.polarity.raw.to_string(),
                target_out.polarity.raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "output.gain.raw",
                base_out.gain.evidence.class.as_str(),
                base_out.gain.raw.to_string(),
                target_out.gain.raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "output.gain.db",
                base_out.gain.evidence.class.as_str(),
                format!("{:.4}", base_out.gain.gain_db),
                format!("{:.4}", target_out.gain.gain_db),
            );
            emit_decoded(
                &mut out,
                "output.time.raw",
                base_out.time.encoding_evidence.class.as_str(),
                base_out.time.raw.to_string(),
                target_out.time.raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "output.eq_on.raw",
                base_out.eq_on_evidence.class.as_str(),
                base_out.eq_on_raw.to_string(),
                target_out.eq_on_raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "output.eq_preset.raw",
                base_out.eq_preset_evidence.class.as_str(),
                base_out.eq_preset_raw.to_string(),
                target_out.eq_preset_raw.to_string(),
            );
        }
        32 => {
            let (Ok(base_x), Ok(target_x)) = (
                decode_known_status(decode_r32(base)),
                decode_known_status(decode_r32(target)),
            ) else {
                return fallback_decoded(base, target);
            };
            emit_decoded(
                &mut out,
                "crossover.hpf_freq.hz",
                base_x.hpf_freq.evidence.class.as_str(),
                base_x.hpf_freq.hz.to_string(),
                target_x.hpf_freq.hz.to_string(),
            );
            emit_decoded(
                &mut out,
                "crossover.hpf_type.raw",
                base_x.hpf_type.evidence.class.as_str(),
                base_x.hpf_type.raw.to_string(),
                target_x.hpf_type.raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "crossover.hpf_slope.raw",
                base_x.hpf_slope.evidence.class.as_str(),
                base_x.hpf_slope.raw.to_string(),
                target_x.hpf_slope.raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "crossover.lpf_freq.hz",
                base_x.lpf_freq.evidence.class.as_str(),
                base_x.lpf_freq.hz.to_string(),
                target_x.lpf_freq.hz.to_string(),
            );
            emit_decoded(
                &mut out,
                "crossover.lpf_type.raw",
                base_x.lpf_type.evidence.class.as_str(),
                base_x.lpf_type.raw.to_string(),
                target_x.lpf_type.raw.to_string(),
            );
            emit_decoded(
                &mut out,
                "crossover.lpf_slope.raw",
                base_x.lpf_slope.evidence.class.as_str(),
                base_x.lpf_slope.raw.to_string(),
                target_x.lpf_slope.raw.to_string(),
            );
        }
        33 => {
            let (Ok(base_r), Ok(target_r)) = (
                decode_known_status(decode_r33(base, None)),
                decode_known_status(decode_r33(target, None)),
            ) else {
                return fallback_decoded(base, target);
            };
            for (lane, (base_lane, target_lane)) in
                base_r.lanes.iter().zip(target_r.lanes.iter()).enumerate()
            {
                emit_decoded(
                    &mut out,
                    &format!("routing.lane{lane}.raw"),
                    base_lane.evidence.class.as_str(),
                    base_lane.raw.to_string(),
                    target_lane.raw.to_string(),
                );
            }
        }
        _ => {
            out.push(DecodedFieldDiffDto {
                field: "unknown.record.raw".to_owned(),
                evidence_class: "UNKNOWN".to_owned(),
                base: hex(base),
                target: hex(target),
            });
        }
    }
    out
}
