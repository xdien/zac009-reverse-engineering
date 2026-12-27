//! Read-only simulator service owned by the Tauri managed state.
//!
//! Each app start builds a fresh in-memory `SimulatorDevice` from the tracked
//! export-01 fixtures and opens one `Session<SimulatorTransport>` under the
//! `ReadOnly` write policy. No persistence, auto-write, reset, mode selection,
//! USB/HID access or device-node access exists here.
//!
//! A future real USB transport must use a dedicated I/O worker thread per
//! ADR-0002; this scaffold's in-memory simulator operations are nonblocking
//! and guarded by a `Mutex`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use zac009_core::fields::GLOBALS_SIZE;
use zac009_core::{ChannelId, Session, SessionConfig};
use zac009_protocol::{BankGroup, DEFAULT_ADDRESS, GlobalIndex};
use zac009_simulator::{FixtureData, FixtureKind, SimulatorDevice, SimulatorTransport};

use crate::dto::{
    ChannelReadResponse, ConnectionResponse, DiagnosticsResponse, FixtureInfo, OverviewResponse,
    STUDIO_APP_VERSION, STUDIO_CONTRACT_VERSION, VerificationFlags,
};
use crate::error::StudioError;
use crate::mapping::{
    build_channel_response, build_connection, build_overview, device_info, evidence_summary,
    fixture_info, globals_info, session_info,
};
use crate::messages::{connection_warnings, diagnostics_unsupported, standard_limitations};

/// Optional environment override for the fixture directory (scaffold/dev use).
pub const FIXTURE_DIR_ENV: &str = "ZAC_STUDIO_FIXTURE_DIR";
/// Label for the tracked export-01 fixture bundle.
pub const FIXTURE_SOURCE: &str = "default-export-01";
/// Per-transaction timeout for the in-memory simulator session.
pub const SIMULATOR_TIMEOUT_MS: u64 = 500;

/// Application state managed by Tauri and wrapped in a mutex.
pub struct StudioService {
    inner: Mutex<Inner>,
}

enum Inner {
    Ready(Box<ReadyState>),
    Failed(FailedState),
}

struct ReadyState {
    session: Session<SimulatorTransport>,
    fixtures: Vec<FixtureInfo>,
    fixture_source: String,
    read_calls: u64,
}

struct FailedState {
    failure: StudioError,
    fixtures: Vec<FixtureInfo>,
    fixture_source: String,
}

impl StudioService {
    /// Build the service from the default tracked export-01 fixture directory.
    ///
    /// A fixture or session failure is stored (never panics); subsequent
    /// `connection()` calls return the structured error and `diagnostics()`
    /// reports `serviceReady: false` with the safe failure details.
    #[must_use]
    pub fn new() -> Self {
        Self::with_fixture_dir(&default_fixture_dir())
    }

    /// Build the service from an explicit fixture directory (tests/dev).
    #[must_use]
    pub fn with_fixture_dir(dir: &Path) -> Self {
        let inner = match load_fixture_bundle(dir) {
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
                        match Session::open(SimulatorTransport::new(device), config) {
                            Ok(session) => Inner::Ready(Box::new(ReadyState {
                                session,
                                fixtures,
                                fixture_source: FIXTURE_SOURCE.to_owned(),
                                read_calls: 0,
                            })),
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
        }
    }

    fn lock_inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Return the read-only simulator connection summary.
    ///
    /// # Errors
    ///
    /// Returns the stored structured fixture/session error when the service is
    /// not ready. Messages never contain absolute host paths.
    pub fn connection(&self) -> Result<ConnectionResponse, StudioError> {
        let inner = self.lock_inner();
        match &*inner {
            Inner::Ready(state) => Ok(build_connection(
                &state.session,
                &state.fixtures,
                &state.fixture_source,
            )),
            Inner::Failed(state) => Err(state.failure.clone()),
        }
    }

    /// Return a safe diagnostics summary (never includes absolute host paths).
    #[must_use]
    pub fn diagnostics(&self) -> DiagnosticsResponse {
        let inner = self.lock_inner();
        let (service_ready, failure, device, session, fixtures, fixture_source, globals) =
            match &*inner {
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
                let block = state
                    .session
                    .read_block(BankGroup::Bank4, channel_id.block_index())
                    .map_err(|error| StudioError::session_error("channel_read_failed", &error))?;
                state.read_calls = state.read_calls.saturating_add(1);
                build_channel_response(channel_id, &block.bytes)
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
                build_overview(&globals_raw, &channel_blocks, &state.fixture_source)
            }
            Inner::Failed(state) => Err(state.failure.clone()),
        }
    }
}

impl Default for StudioService {
    fn default() -> Self {
        Self::new()
    }
}

/// Resolve the fixture directory: explicit env override, else the tracked
/// export-01 directory relative to the compile-time crate location.
#[must_use]
pub fn default_fixture_dir() -> PathBuf {
    if let Some(value) = std::env::var_os(FIXTURE_DIR_ENV)
        && !value.is_empty()
    {
        return PathBuf::from(value);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("python-zac009")
        .join("export-01")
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
