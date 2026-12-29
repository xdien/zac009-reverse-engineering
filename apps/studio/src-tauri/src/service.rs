//! Simulator service owned by the Tauri managed state.
//!
//! Each app start builds a fresh in-memory `SimulatorDevice` from the tracked
//! export-01 fixtures. Two `Session<SimulatorTransport>` instances share that
//! device: a permanent **read-only** session used by all read commands,
//! snapshots and compare, and a separate write-enabled simulator session used
//! only by explicit confirmed apply/restore execution after all validation.
//!
//! The service also owns the local immutable preset library root (app-data
//! `presets/` in the desktop app; an injected temp directory in tests) and
//! in-memory snapshot/plan registries. No hardware, HID, USB, UART or network
//! path exists.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use zac009_core::fields::GLOBALS_SIZE;
use zac009_core::{ChannelId, Session, SessionConfig};
use zac009_protocol::{BankGroup, DEFAULT_ADDRESS, GlobalIndex};
use zac009_simulator::{FixtureData, FixtureKind, SimulatorDevice, SimulatorTransport};

use crate::diagnostics::{
    DiagnosticsExportResponse, DiagnosticsTraceResponse, OperationHistoryDto, build_export,
    build_trace,
};
use crate::dto::{
    ChannelReadResponse, ConnectionResponse, DiagnosticsResponse, FixtureInfo, OverviewResponse,
    STUDIO_APP_VERSION, STUDIO_CONTRACT_VERSION, VerificationFlags,
};
use crate::error::StudioError;
use crate::mapping::{
    build_channel_response, build_connection, build_overview, device_info, evidence_summary,
    fixture_info, globals_info, session_info,
};
use crate::measurements::MeasurementStore;
use crate::messages::{connection_warnings, diagnostics_unsupported, standard_limitations};
use crate::operations::StoredPlan;
use crate::preset_store::PresetStore;
use crate::snapshots::CapturedSnapshot;

/// Compile-time embedded copy of the tracked export-01 Bank03 fixture.
const EMBEDDED_EXPORT01_BANK03: &[u8] = include_bytes!("../fixtures/bank-03.bin");
/// Compile-time embedded copy of the tracked export-01 Bank04 fixture.
const EMBEDDED_EXPORT01_BANK04: &[u8] = include_bytes!("../fixtures/bank-04.bin");

/// Optional environment override for the fixture directory (dev/test use).
pub const FIXTURE_DIR_ENV: &str = "ZAC_STUDIO_FIXTURE_DIR";
/// Optional environment override for the local preset library directory.
pub const PRESET_DIR_ENV: &str = "ZAC_STUDIO_PRESET_DIR";
/// Label for the tracked export-01 fixture bundle.
pub const FIXTURE_SOURCE: &str = "default-export-01";
/// Per-transaction timeout for the in-memory simulator sessions.
pub const SIMULATOR_TIMEOUT_MS: u64 = 500;
/// Default dry-run plan lifetime (seconds).
pub const DEFAULT_PLAN_TTL_SECS: u64 = 600;
/// Tauri app identifier used for fallback app-data path resolution.
const APP_IDENTIFIER: &str = "com.zac009.studio";

/// Application state managed by Tauri and wrapped in a mutex.
pub struct StudioService {
    pub(crate) inner: Mutex<Inner>,
    pub(crate) preset_dir: PathBuf,
    pub(crate) plan_ttl: Duration,
    pub(crate) measurements: Mutex<MeasurementStore>,
    next_id: AtomicU64,
}

pub(crate) enum Inner {
    Ready(Box<ReadyState>),
    Failed(FailedState),
}

pub(crate) struct ReadyState {
    /// Read-only session used by connection/diagnostics/channel/overview/
    /// snapshot/compare/verify reads.
    pub(crate) session: Session<SimulatorTransport>,
    /// Separate write-enabled simulator session used only by explicit
    /// confirmed apply/restore execution.
    pub(crate) write_session: Session<SimulatorTransport>,
    /// Shared simulator device handle (same in-memory live/EEPROM state).
    pub(crate) device: SimulatorDevice,
    pub(crate) fixtures: Vec<FixtureInfo>,
    pub(crate) fixture_source: String,
    pub(crate) read_calls: u64,
    pub(crate) snapshots: HashMap<String, CapturedSnapshot>,
    pub(crate) plans: HashMap<String, StoredPlan>,
    /// Monotonic lifecycle generation (P5-02). Bumped on suspend / hidden /
    /// disconnect; every pending plan from an older generation becomes
    /// stale (`stale_plan` reason `lifecycle_invalidated`) and can never
    /// execute. Plans created after the bump bind to the new generation.
    pub(crate) lifecycle_generation: u64,
    pub(crate) history: VecDeque<OperationHistoryDto>,
    pub(crate) history_next_seq: u64,
    pub(crate) history_total: u64,
}

pub(crate) struct FailedState {
    pub(crate) failure: StudioError,
    pub(crate) fixtures: Vec<FixtureInfo>,
    pub(crate) fixture_source: String,
}

impl StudioService {
    /// Build the service from compile-time embedded copies of the tracked
    /// export-01 fixtures (or an explicit `ZAC_STUDIO_FIXTURE_DIR` override
    /// when set) and the default local preset directory.
    ///
    /// The embedded bytes are still validated against the tracked manifest
    /// SHA-256 values by `FixtureKind::from_bytes`. A fixture or session
    /// failure is stored (never panics); subsequent `connection()` calls return
    /// the structured error and `diagnostics()` reports `serviceReady: false`
    /// with the safe failure details.
    #[must_use]
    pub fn new() -> Self {
        Self::build(default_fixture_bundle(), default_preset_dir())
    }

    /// Build the service from an explicit fixture directory and default preset
    /// directory (tests/dev).
    #[must_use]
    pub fn with_fixture_dir(dir: &Path) -> Self {
        Self::build(load_fixture_bundle(dir), default_preset_dir())
    }

    /// Build the service from the default embedded fixtures and an explicit
    /// preset library root (desktop app setup and tests).
    #[must_use]
    pub fn with_preset_dir(dir: &Path) -> Self {
        Self::build(default_fixture_bundle(), dir.to_path_buf())
    }

    /// Build the service from explicit fixture and preset library directories.
    #[must_use]
    pub fn with_fixture_dir_and_preset_dir(fixture_dir: &Path, preset_dir: &Path) -> Self {
        Self::build(load_fixture_bundle(fixture_dir), preset_dir.to_path_buf())
    }

    fn build(fixture_bundle: Result<Vec<FixtureData>, StudioError>, preset_dir: PathBuf) -> Self {
        let inner = match fixture_bundle {
            Err(failure) => Inner::Failed(FailedState {
                failure,
                fixtures: Vec::new(),
                fixture_source: FIXTURE_SOURCE.to_owned(),
            }),
            Ok(fixtures_data) => {
                let fixtures: Vec<FixtureInfo> = fixtures_data
                    .iter()
                    .map(|fixture| fixture_info(fixture.metadata()))
                    .collect();
                match SimulatorDevice::from_fixtures(&fixtures_data) {
                    Err(error) => Inner::Failed(FailedState {
                        failure: StudioError::fixture_bundle_failed("export-01 bundle", &error),
                        fixtures,
                        fixture_source: FIXTURE_SOURCE.to_owned(),
                    }),
                    Ok((device, _metadata)) => {
                        let config = SessionConfig::new(
                            DEFAULT_ADDRESS,
                            Duration::from_millis(SIMULATOR_TIMEOUT_MS),
                        )
                        .read_only();
                        match Session::open(SimulatorTransport::new(device.clone()), config) {
                            Ok(session) => {
                                let write_config = SessionConfig::new(
                                    DEFAULT_ADDRESS,
                                    Duration::from_millis(SIMULATOR_TIMEOUT_MS),
                                )
                                .allow_writes();
                                match Session::open(
                                    SimulatorTransport::new(device.clone()),
                                    write_config,
                                ) {
                                    Ok(write_session) => Inner::Ready(Box::new(ReadyState {
                                        session,
                                        write_session,
                                        device,
                                        fixtures,
                                        fixture_source: FIXTURE_SOURCE.to_owned(),
                                        read_calls: 0,
                                        snapshots: HashMap::new(),
                                        plans: HashMap::new(),
                                        lifecycle_generation: 0,
                                        history: VecDeque::new(),
                                        history_next_seq: 0,
                                        history_total: 0,
                                    })),
                                    Err(error) => Inner::Failed(FailedState {
                                        failure: StudioError::session_error(
                                            "session_init_failed",
                                            &error,
                                        ),
                                        fixtures,
                                        fixture_source: FIXTURE_SOURCE.to_owned(),
                                    }),
                                }
                            }
                            Err(error) => Inner::Failed(FailedState {
                                failure: StudioError::session_error("session_init_failed", &error),
                                fixtures,
                                fixture_source: FIXTURE_SOURCE.to_owned(),
                            }),
                        }
                    }
                }
            }
        };
        Self {
            inner: Mutex::new(inner),
            preset_dir,
            plan_ttl: Duration::from_secs(DEFAULT_PLAN_TTL_SECS),
            measurements: Mutex::new(MeasurementStore::new()),
            next_id: AtomicU64::new(1),
        }
    }

    /// Override the dry-run plan lifetime (tests/dev).
    #[must_use]
    pub fn with_plan_ttl(mut self, ttl: Duration) -> Self {
        self.plan_ttl = ttl;
        self
    }

    pub(crate) fn lock_inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn allocate_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    pub(crate) fn preset_store(&self) -> PresetStore {
        PresetStore::new(self.preset_dir.clone())
    }

    pub(crate) fn plan_ttl(&self) -> Duration {
        self.plan_ttl
    }

    /// Return the read-only simulator connection summary.
    ///
    /// # Errors
    ///
    /// Returns the stored structured fixture/session error when the service is
    /// not ready. Messages never contain absolute host paths.
    pub fn connection(&self) -> Result<ConnectionResponse, StudioError> {
        let mut inner = self.lock_inner();
        match &mut *inner {
            Inner::Ready(state) => {
                let response =
                    build_connection(&state.session, &state.fixtures, &state.fixture_source);
                let mut entry = OperationHistoryDto::new(
                    "connection",
                    "read-only simulator connection summary",
                );
                entry.result = Some("ok".to_owned());
                state.record_history(entry);
                Ok(response)
            }
            Inner::Failed(state) => Err(state.failure.clone()),
        }
    }

    /// Return a safe diagnostics summary (never includes absolute host paths).
    ///
    /// Pure read: does not mutate simulator state or operation history.
    #[must_use]
    pub fn diagnostics(&self) -> DiagnosticsResponse {
        let inner = self.lock_inner();
        diagnostics_for(&inner)
    }

    /// Return bounded, sanitized raw-frame log and operation history.
    ///
    /// Pure read: sends zero A1 frames, performs zero simulator mutations and
    /// does not modify operation history.
    #[must_use]
    pub fn diagnostics_trace(&self) -> DiagnosticsTraceResponse {
        let inner = self.lock_inner();
        build_trace(&inner)
    }

    /// Return a sanitized, path-free diagnostic bundle as an in-memory JSON
    /// string (no file write, no host paths, no hardware/network access).
    #[must_use]
    pub fn diagnostics_export(&self) -> DiagnosticsExportResponse {
        let inner = self.lock_inner();
        let diagnostics = diagnostics_for(&inner);
        let connection = match &*inner {
            Inner::Ready(state) => Some(build_connection(
                &state.session,
                &state.fixtures,
                &state.fixture_source,
            )),
            Inner::Failed(_) => None,
        };
        build_export(&inner, diagnostics, connection)
    }

    /// Read one Bank04 channel block read-only and decode typed fields.
    ///
    /// # Errors
    ///
    /// Returns `invalid_channel` for anything other than `H1..H10`, the stored
    /// service failure if the simulator is not ready, or a structured session/
    /// decode error if the read fails. Never panics on input or fixture errors.
    pub fn read_channel(&self, channel: &str) -> Result<ChannelReadResponse, StudioError> {
        let channel_id =
            ChannelId::parse(channel).map_err(|_error| StudioError::invalid_channel(channel))?;
        let mut inner = self.lock_inner();
        match &mut *inner {
            Inner::Ready(state) => {
                let (a1_before, a2_before) = crate::diagnostics::frame_counts(&state.device);
                let read = state
                    .session
                    .read_block(BankGroup::Bank4, channel_id.block_index());
                let (a1_after, a2_after) = crate::diagnostics::frame_counts(&state.device);
                match read {
                    Ok(block) => {
                        state.read_calls = state.read_calls.saturating_add(1);
                        let response = build_channel_response(channel_id, &block.bytes);
                        let mut entry = OperationHistoryDto::new(
                            "read_channel",
                            format!(
                                "read {} block {}",
                                channel_id.label(),
                                channel_id.block_index()
                            ),
                        );
                        entry.channel = Some(channel_id.label().to_owned());
                        entry.result = Some("ok".to_owned());
                        entry.a1_frames = crate::diagnostics::delta_u32(a1_after, a1_before);
                        entry.a2_frames = crate::diagnostics::delta_u32(a2_after, a2_before);
                        entry.readback_performed = Some(true);
                        entry.readback_matches = Some(true);
                        state.record_history(entry);
                        response
                    }
                    Err(error) => {
                        let studio = StudioError::session_error("channel_read_failed", &error);
                        let mut entry = OperationHistoryDto::new(
                            "read_channel",
                            format!(
                                "read {} block {} failed",
                                channel_id.label(),
                                channel_id.block_index()
                            ),
                        );
                        entry.channel = Some(channel_id.label().to_owned());
                        entry.result = Some("error".to_owned());
                        entry.error_code = Some(studio.code.clone());
                        entry.a1_frames = crate::diagnostics::delta_u32(a1_after, a1_before);
                        entry.a2_frames = crate::diagnostics::delta_u32(a2_after, a2_before);
                        state.record_history(entry);
                        Err(studio)
                    }
                }
            }
            Inner::Failed(state) => Err(state.failure.clone()),
        }
    }

    /// Read simulator globals G0/G1/G2 and all ten Bank04 channel blocks
    /// read-only and return the concise overview summary.
    ///
    /// # Errors
    ///
    /// Returns the stored structured fixture/session failure when the service
    /// is not ready, or a structured `overview_read_failed` / `decode_failed`
    /// error. Messages never contain absolute host paths and never panic.
    pub fn overview(&self) -> Result<OverviewResponse, StudioError> {
        let mut inner = self.lock_inner();
        match &mut *inner {
            Inner::Ready(state) => {
                let (a1_before, a2_before) = crate::diagnostics::frame_counts(&state.device);
                let mut globals_raw = [0_u8; GLOBALS_SIZE];
                for (index, global_index) in [GlobalIndex::G0, GlobalIndex::G1, GlobalIndex::G2]
                    .into_iter()
                    .enumerate()
                {
                    let global = state.session.read_global(global_index).map_err(|error| {
                        StudioError::session_error("overview_read_failed", &error)
                    })?;
                    let start = index.saturating_mul(8);
                    let end = start.saturating_add(8);
                    if end > globals_raw.len() {
                        return Err(StudioError::new(
                            "decode_failed",
                            "Overview globals buffer exceeded expected 24-byte size.",
                        )
                        .with_details(serde_json::json!({
                            "scope": "globals",
                            "reason": "unexpected_globals_length",
                        })));
                    }
                    globals_raw[start..end].copy_from_slice(&global.bytes);
                    state.read_calls = state.read_calls.saturating_add(1);
                }
                let mut channel_blocks = Vec::with_capacity(10);
                for number in 1..=10_u8 {
                    let channel = ChannelId::new(number).map_err(|_error| {
                        StudioError::new(
                            "decode_failed",
                            format!("Overview channel index {number} is outside H1..H10."),
                        )
                    })?;
                    let block = state
                        .session
                        .read_block(BankGroup::Bank4, channel.block_index())
                        .map_err(|error| {
                            StudioError::session_error("overview_read_failed", &error)
                        })?;
                    state.read_calls = state.read_calls.saturating_add(1);
                    channel_blocks.push((channel, block.bytes));
                }
                let response = build_overview(&globals_raw, &channel_blocks, &state.fixture_source);
                let (a1_after, a2_after) = crate::diagnostics::frame_counts(&state.device);
                match response {
                    Ok(response) => {
                        let mut entry = OperationHistoryDto::new(
                            "overview",
                            format!("read overview for {} channels", channel_blocks.len()),
                        );
                        entry.result = Some("ok".to_owned());
                        entry.a1_frames = crate::diagnostics::delta_u32(a1_after, a1_before);
                        entry.a2_frames = crate::diagnostics::delta_u32(a2_after, a2_before);
                        entry.readback_performed = Some(true);
                        entry.readback_matches = Some(true);
                        state.record_history(entry);
                        Ok(response)
                    }
                    Err(error) => {
                        let mut entry =
                            OperationHistoryDto::new("overview", "read overview failed");
                        entry.result = Some("error".to_owned());
                        entry.error_code = Some(error.code.clone());
                        entry.a1_frames = crate::diagnostics::delta_u32(a1_after, a1_before);
                        entry.a2_frames = crate::diagnostics::delta_u32(a2_after, a2_before);
                        state.record_history(entry);
                        Err(error)
                    }
                }
            }
            Inner::Failed(state) => Err(state.failure.clone()),
        }
    }
}

fn diagnostics_for(inner: &Inner) -> DiagnosticsResponse {
    let (service_ready, failure, device, session, fixtures, fixture_source, globals) = match inner {
        Inner::Ready(state) => (
            true,
            None,
            Some(device_info(&state.session)),
            Some(session_info(&state.session, state.read_calls)),
            state.fixtures.clone(),
            state.fixture_source.clone(),
            Some(globals_info()),
        ),
        Inner::Failed(state) => (
            false,
            Some(state.failure.clone()),
            None,
            None,
            state.fixtures.clone(),
            state.fixture_source.clone(),
            None,
        ),
    };
    DiagnosticsResponse {
        ok: true,
        simulated: true,
        transport: "simulator".to_owned(),
        read_only: true,
        app_version: STUDIO_APP_VERSION.to_owned(),
        contract_version: STUDIO_CONTRACT_VERSION,
        service_ready,
        failure,
        device,
        session,
        fixtures,
        fixture_source,
        globals,
        evidence: evidence_summary(),
        unsupported: diagnostics_unsupported(),
        warnings: connection_warnings(),
        limitations: standard_limitations(),
        verification: VerificationFlags::none(),
        hardware_access: false,
        network_access: false,
        persistence_enabled: false,
    }
}

impl Default for StudioService {
    fn default() -> Self {
        Self::new()
    }
}

/// Load the default fixture bundle: explicit `ZAC_STUDIO_FIXTURE_DIR` override
/// when set, otherwise the compile-time embedded copies of the tracked
/// export-01 fixtures (still validated against the manifest SHA-256 values).
fn default_fixture_bundle() -> Result<Vec<FixtureData>, StudioError> {
    if let Some(value) = std::env::var_os(FIXTURE_DIR_ENV)
        && !value.is_empty()
    {
        return load_fixture_bundle(Path::new(&value));
    }
    let bank03 = FixtureKind::Export01Bank03
        .from_bytes(EMBEDDED_EXPORT01_BANK03)
        .map_err(|error| StudioError::fixture_load_failed(FixtureKind::Export01Bank03, &error))?;
    let bank04 = FixtureKind::Export01Bank04
        .from_bytes(EMBEDDED_EXPORT01_BANK04)
        .map_err(|error| StudioError::fixture_load_failed(FixtureKind::Export01Bank04, &error))?;
    Ok(vec![bank03, bank04])
}

/// Resolve the explicit fixture override directory when configured.
///
/// Default services no longer depend on a compile-time checkout path; the
/// export-01 bytes are embedded into the binary and hash-verified in memory.
#[must_use]
pub fn fixture_dir_override() -> Option<PathBuf> {
    std::env::var_os(FIXTURE_DIR_ENV)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Resolve the default local preset directory (`.../presets`).
///
/// The desktop app overrides this with Tauri `app_data_dir()/presets`; this
/// fallback keeps library/tests deterministic without exposing any path in
/// DTOs or errors.
#[must_use]
pub fn default_preset_dir() -> PathBuf {
    if let Some(value) = std::env::var_os(PRESET_DIR_ENV)
        && !value.is_empty()
    {
        return PathBuf::from(value);
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })
        .unwrap_or_else(|| std::env::temp_dir().join("zac-studio-data"));
    base.join(APP_IDENTIFIER).join("presets")
}

fn fixture_file_name(relative_path: &str) -> &str {
    relative_path.rsplit('/').next().unwrap_or(relative_path)
}

fn load_fixture(kind: FixtureKind, dir: &Path) -> Result<FixtureData, StudioError> {
    let path = dir.join(fixture_file_name(kind.relative_path()));
    kind.load_path(&path)
        .map_err(|error| StudioError::fixture_load_failed(kind, &error))
}

fn load_fixture_bundle(dir: &Path) -> Result<Vec<FixtureData>, StudioError> {
    let bank03 = load_fixture(FixtureKind::Export01Bank03, dir)?;
    let bank04 = load_fixture(FixtureKind::Export01Bank04, dir)?;
    Ok(vec![bank03, bank04])
}
