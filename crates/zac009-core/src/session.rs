//! Serialized, version-gated synchronous session over an abstract [`Transport`].
//!
//! The verified MLPH-EV1.03 path is report-oriented: each transport message is
//! one 64-byte report and the session reassembles long frames with the
//! protocol [`ReadResponseReader`]. A physical USB/Bluetooth adapter owns its
//! report-ID/fragmentation normalization and presents report messages here.
//!
//! Default policy is [`WritePolicy::ReadOnly`]. Opening performs only one
//! version read (`A2/09/04`) and requires exact `MLPH-EV1.03`; there is no
//! automatic global/block write, reset, save or mode selection.
//!
//! ACK acceptance, RAM readback, DSP audio effect and EEPROM persistence are
//! tracked as distinct states. `dsp_effect_verified` and `persisted_verified`
//! are always `false`; an ACK is only the local transport/MCU acknowledgement.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use zac009_protocol::{
    ALLOWED_SLOT, APP_VERSION_LEN, BANK4_COUNT, BANK4_GROUP, BANK4_SIZE, BankGroup,
    BlockRead as ProtocolBlockRead, GlobalIndex, GlobalRead as ProtocolGlobalRead, HID_OVERHEAD,
    HID_REPORT_SIZE, ProtocolError, RECORD_INDEX_MAX, RECORD_SIZE, ReadPayload, ReadRequest,
    ReadResponse, ReadResponseReader, RecordWrite, RequestError, VersionRead,
};
use zac009_transport::{
    ConnectionState, DeviceIdentity, MAX_MESSAGE_BYTES, Transport, TransportError,
};

use crate::plan::{
    ApplyConfirmation, ApplyError, ApplyFailureCause, ApplyOutcome, ApplyStage, PlanError,
    PlanKind, ReadbackDiff, VerificationFlags, WritePlan,
};
use crate::safety::validate_record_mutation;
use crate::sha256::sha256;
use crate::snapshot::{BlockSnapshot, DeviceSnapshot, SnapshotError};

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

/// Expected USB vendor ID for the verified ZAC-009 control path.
pub const EXPECTED_USB_VENDOR_ID: u16 = 0x0483;
/// Expected USB product ID for the verified ZAC-009 control path.
pub const EXPECTED_USB_PRODUCT_ID: u16 = 0x5750;

/// Opaque unique identifier assigned to each opened session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(u64);

impl SessionId {
    /// Raw numeric identifier (unique within this process lifetime).
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

fn allocate_session_id() -> SessionId {
    SessionId(NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed))
}

/// Stable identity of an opened session used to bind plans/confirmations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionIdentity {
    /// Process-unique session identifier.
    pub session_id: SessionId,
    /// Logical protocol address byte.
    pub address: u8,
    /// Transport-reported device identity at open time.
    pub device: DeviceIdentity,
    /// Verified firmware version string (`MLPH-EV1.03`).
    pub firmware_version: String,
}

/// Session write policy. Read-only is the safe default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WritePolicy {
    /// Reads only; plan construction, confirmation and apply are rejected.
    #[default]
    ReadOnly,
    /// Explicit opt-in allowing dry-run plans and confirmed applies.
    AllowWrites,
}

impl WritePolicy {
    /// Whether this policy permits plan/apply state transitions.
    #[must_use]
    pub const fn allows_writes(self) -> bool {
        matches!(self, Self::AllowWrites)
    }
}

/// Session configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionConfig {
    /// Logical protocol device address byte (no probing is performed).
    pub address: u8,
    /// Per-transaction deadline budget.
    pub timeout: Duration,
    /// Write policy; defaults to [`WritePolicy::ReadOnly`].
    pub write_policy: WritePolicy,
    /// Expected USB vendor ID for the verified control path.
    pub expected_vendor_id: u16,
    /// Expected USB product ID for the verified control path.
    pub expected_product_id: u16,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            address: zac009_protocol::DEFAULT_ADDRESS,
            timeout: Duration::from_secs(1),
            write_policy: WritePolicy::ReadOnly,
            expected_vendor_id: EXPECTED_USB_VENDOR_ID,
            expected_product_id: EXPECTED_USB_PRODUCT_ID,
        }
    }
}

impl SessionConfig {
    /// Construct a read-only configuration for an address byte and timeout.
    #[must_use]
    pub const fn new(address: u8, timeout: Duration) -> Self {
        Self {
            address,
            timeout,
            write_policy: WritePolicy::ReadOnly,
            expected_vendor_id: EXPECTED_USB_VENDOR_ID,
            expected_product_id: EXPECTED_USB_PRODUCT_ID,
        }
    }

    /// Override the expected USB vendor/product IDs (for mock/test transports).
    #[must_use]
    pub const fn with_expected_usb_identity(mut self, vendor_id: u16, product_id: u16) -> Self {
        self.expected_vendor_id = vendor_id;
        self.expected_product_id = product_id;
        self
    }

    /// Set an explicit write policy.
    #[must_use]
    pub const fn with_write_policy(mut self, write_policy: WritePolicy) -> Self {
        self.write_policy = write_policy;
        self
    }

    /// Explicitly opt in to plan/apply operations on this configuration.
    #[must_use]
    pub const fn allow_writes(self) -> Self {
        self.with_write_policy(WritePolicy::AllowWrites)
    }

    /// Force read-only policy on this configuration.
    #[must_use]
    pub const fn read_only(self) -> Self {
        self.with_write_policy(WritePolicy::ReadOnly)
    }
}

/// Recovery state of the write path after failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WriteRecoveryState {
    /// No ambiguous write is pending.
    #[default]
    Clear,
    /// A write was attempted and its outcome is unknown; no blind retry or
    /// rollback is permitted. Explicit readback recovery is required.
    WriteUnknownAfterTimeout {
        /// Target block of the ambiguous write.
        block: u8,
        /// Target record of the ambiguous write.
        record: u8,
    },
}

/// Structured session read/transport/lifecycle error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    /// Session was closed.
    Closed,
    /// A prior transaction failed; reopen or explicit readback recovery needed.
    Faulted,
    /// A prior write state is unknown; explicit readback recovery needed.
    WriteStateUnknown {
        /// Target block of the ambiguous write.
        block: u8,
        /// Target record of the ambiguous write.
        record: u8,
    },
    /// Firmware version has not been verified.
    NotVerified,
    /// Version reply payload was not the required `MLPH-EV1.03`.
    UnsupportedVersion {
        /// Raw replied payload bytes.
        payload: Vec<u8>,
    },
    /// Transport reports disconnected.
    Disconnected,
    /// Recovery readback requested a different block than the ambiguous write.
    RecoveryBlockMismatch {
        /// Requested readback block.
        requested: u8,
        /// Block of the ambiguous write (`WriteUnknownAfterTimeout`).
        expected: u8,
    },
    /// Record index outside `0x00..=0x24`.
    InvalidRecord {
        /// Rejected record index.
        record: u8,
    },
    /// Recovery readback was requested while the session was healthy.
    RecoveryNotRequired,
    /// Structured write-plan failure from a session helper.
    Plan(PlanError),
    /// Validated response payload had an unexpected internal variant.
    UnexpectedPayload {
        /// Expected payload kind description.
        expected: &'static str,
    },
    /// Request builder rejected a parameter.
    Request(RequestError),
    /// Transport-level failure.
    Transport(TransportError),
    /// Protocol-level validation failure (including stale/mismatched replies).
    Protocol(ProtocolError),
    /// Snapshot metadata/encoding failure.
    Snapshot(SnapshotError),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("session is closed"),
            Self::Faulted => {
                f.write_str("session is faulted; reopen or explicit readback recovery")
            }
            Self::WriteStateUnknown { block, record } => write!(
                f,
                "write state for block {block} record 0x{record:02X} is unknown; explicit \
                 readback recovery required"
            ),
            Self::NotVerified => f.write_str("firmware version has not been verified"),
            Self::UnsupportedVersion { payload } => {
                write!(f, "unsupported firmware version payload: ")?;
                for byte in payload {
                    write!(f, "{byte:02X}")?;
                }
                Ok(())
            }
            Self::Disconnected => f.write_str("transport is disconnected"),
            Self::RecoveryBlockMismatch {
                requested,
                expected,
            } => write!(
                f,
                "recovery readback block {requested} does not match ambiguous write block \
                 {expected}; write state remains unknown"
            ),
            Self::InvalidRecord { record } => {
                write!(f, "record 0x{record:02X} is outside 0x00..=0x24")
            }
            Self::RecoveryNotRequired => {
                f.write_str("session is healthy; explicit recovery readback is not required")
            }
            Self::Plan(error) => write!(f, "write plan error: {error}"),
            Self::UnexpectedPayload { expected } => {
                write!(
                    f,
                    "unexpected response payload variant; expected {expected}"
                )
            }
            Self::Request(error) => write!(f, "request construction failed: {error}"),
            Self::Transport(error) => write!(f, "transport error: {error}"),
            Self::Protocol(error) => write!(f, "protocol error: {error}"),
            Self::Snapshot(error) => write!(f, "snapshot error: {error}"),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<TransportError> for SessionError {
    fn from(value: TransportError) -> Self {
        Self::Transport(value)
    }
}

impl From<ProtocolError> for SessionError {
    fn from(value: ProtocolError) -> Self {
        Self::Protocol(value)
    }
}

impl From<RequestError> for SessionError {
    fn from(value: RequestError) -> Self {
        Self::Request(value)
    }
}

impl From<SnapshotError> for SessionError {
    fn from(value: SnapshotError) -> Self {
        Self::Snapshot(value)
    }
}

impl From<PlanError> for SessionError {
    fn from(value: PlanError) -> Self {
        Self::Plan(value)
    }
}

/// Per-record progress report for a preview restore of one Bank04 block.
///
/// Lists records already matching the snapshot and records still pending.
/// No atomicity is implied: each pending record requires its own confirmed
/// apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreBlockStatus {
    /// Bank04 block index.
    pub block: u8,
    /// Record indices already byte-identical to the snapshot.
    pub matching_records: Vec<u8>,
    /// Record indices still differing from the snapshot (pending restore).
    pub pending_records: Vec<u8>,
}

impl RestoreBlockStatus {
    /// True when no pending records remain.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.pending_records.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdentityIssue {
    Unverified,
    Changed,
}

fn identity_matches_expected(device: &DeviceIdentity, vendor_id: u16, product_id: u16) -> bool {
    device.vendor_id == Some(vendor_id) && device.product_id == Some(product_id)
}

/// Validated global read result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalData {
    /// Requested global index.
    pub index: GlobalIndex,
    /// Exact eight-byte payload.
    pub bytes: [u8; 8],
}

/// Validated block read result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRead {
    /// Bank group read.
    pub group: BankGroup,
    /// Block index read.
    pub block: u8,
    /// Exact block payload bytes (296 for Bank04, 288 for Bank03).
    pub bytes: Vec<u8>,
}

/// Typed record read helper result (full block + extracted record).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordRead {
    /// Bank04 block index.
    pub block: u8,
    /// Record index.
    pub record: u8,
    /// Exact eight-byte record payload.
    pub record_bytes: [u8; RECORD_SIZE],
    /// Full block bytes read to obtain the record.
    pub block_data: BlockRead,
}

fn remaining_timeout(started: Instant, timeout: Duration) -> Result<Duration, TransportError> {
    let elapsed = started.elapsed();
    if elapsed >= timeout {
        return Err(TransportError::Timeout);
    }
    timeout.checked_sub(elapsed).ok_or(TransportError::Timeout)
}

/// One serialized session owning a transport.
///
/// All transactions take `&mut self`, so request/response exchanges are
/// strictly serialized. Any failed transaction latches the session as faulted
/// until reopened or recovered by an explicit safe block readback.
#[allow(clippy::struct_excessive_bools)]
pub struct Session<T: Transport> {
    transport: T,
    id: SessionId,
    address: u8,
    timeout: Duration,
    write_policy: WritePolicy,
    device: DeviceIdentity,
    identity_verified: bool,
    expected_vendor_id: u16,
    expected_product_id: u16,
    firmware_version: String,
    version: Option<[u8; APP_VERSION_LEN]>,
    verified: bool,
    faulted: bool,
    closed: bool,
    write_recovery: WriteRecoveryState,
}

impl<T: Transport> Session<T> {
    /// Open a session by performing only a version read.
    ///
    /// The session becomes verified only if the device replies with the exact
    /// version `MLPH-EV1.03`. The transport's USB vendor/product identity must
    /// match the expected policy (`0483:5750` by default); an unknown or
    /// mismatched identity forces [`WritePolicy::ReadOnly`] while read-only
    /// reads remain available. No global/block read, write, reset, save or mode
    /// selection occurs here. On any error or version mismatch no session is
    /// returned (the transport is dropped closed), so a failed open can never
    /// upgrade to write capability.
    ///
    /// # Errors
    ///
    /// Returns a structured [`SessionError`] for transport/protocol failures
    /// or an unsupported version payload.
    pub fn open(transport: T, config: SessionConfig) -> Result<Self, SessionError> {
        let session_id = allocate_session_id();
        let device = transport.identity().clone();
        let identity_verified = identity_matches_expected(
            &device,
            config.expected_vendor_id,
            config.expected_product_id,
        );
        // Unknown or mismatched device identity is never writable: downgrade
        // the requested policy to ReadOnly (reads remain available).
        let write_policy = if identity_verified {
            config.write_policy
        } else {
            WritePolicy::ReadOnly
        };
        let mut session = Self {
            transport,
            id: session_id,
            address: config.address,
            timeout: config.timeout,
            write_policy,
            device,
            identity_verified,
            expected_vendor_id: config.expected_vendor_id,
            expected_product_id: config.expected_product_id,
            firmware_version: String::new(),
            version: None,
            verified: false,
            faulted: false,
            closed: false,
            write_recovery: WriteRecoveryState::Clear,
        };
        let version = session.read_version_raw(true)?;
        session.version = Some(version);
        session.firmware_version = String::from_utf8_lossy(&version).into_owned();
        session.verified = true;
        Ok(session)
    }

    /// Whether the transport's vendor/product identity matched the expected
    /// policy (`0483:5750` by default).
    #[must_use]
    pub const fn is_device_identity_verified(&self) -> bool {
        self.identity_verified
    }

    fn identity_issue(&self) -> Option<IdentityIssue> {
        if !self.identity_verified
            || !identity_matches_expected(
                &self.device,
                self.expected_vendor_id,
                self.expected_product_id,
            )
        {
            return Some(IdentityIssue::Unverified);
        }
        let live = self.transport.identity();
        if live != &self.device {
            return Some(IdentityIssue::Changed);
        }
        if !identity_matches_expected(live, self.expected_vendor_id, self.expected_product_id) {
            return Some(IdentityIssue::Unverified);
        }
        None
    }

    /// Process-unique session identifier.
    #[must_use]
    pub const fn session_id(&self) -> SessionId {
        self.id
    }

    /// Logical protocol address byte.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Configured per-transaction timeout.
    #[must_use]
    pub const fn timeout(&self) -> Duration {
        self.timeout
    }

    /// Active write policy.
    #[must_use]
    pub const fn write_policy(&self) -> WritePolicy {
        self.write_policy
    }

    /// Transport-reported device identity captured at open.
    #[must_use]
    pub const fn device_identity(&self) -> &DeviceIdentity {
        &self.device
    }

    /// Verified firmware version string when open succeeded.
    #[must_use]
    pub fn firmware_version(&self) -> Option<&str> {
        self.verified.then_some(self.firmware_version.as_str())
    }

    /// Exact verified version bytes once open.
    #[must_use]
    pub const fn version_bytes(&self) -> Option<[u8; APP_VERSION_LEN]> {
        self.version
    }

    /// Stable session identity used to bind plans and confirmations.
    #[must_use]
    pub fn identity(&self) -> SessionIdentity {
        SessionIdentity {
            session_id: self.id,
            address: self.address,
            device: self.device.clone(),
            firmware_version: self.firmware_version.clone(),
        }
    }

    /// Whether exact `MLPH-EV1.03` was verified.
    #[must_use]
    pub const fn is_verified(&self) -> bool {
        self.verified
    }

    /// Whether a prior transaction failure latched the session faulted.
    #[must_use]
    pub const fn is_faulted(&self) -> bool {
        self.faulted
    }

    /// Whether the session was closed.
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    /// Current write recovery state.
    #[must_use]
    pub const fn write_recovery_state(&self) -> WriteRecoveryState {
        self.write_recovery
    }

    /// DSP audio effect is never verified from ACK or RAM readback.
    #[must_use]
    pub const fn dsp_effect_verified(&self) -> bool {
        false
    }

    /// EEPROM persistence is never verified by this session.
    #[must_use]
    pub const fn persisted_verified(&self) -> bool {
        false
    }

    /// Close the transport. No pending write is replayed and no write occurs
    /// on drop.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::Transport`] if the transport close fails.
    pub fn close(&mut self) -> Result<(), SessionError> {
        self.closed = true;
        self.transport.close().map_err(SessionError::Transport)
    }

    fn ensure_readable(&self, allow_unverified: bool) -> Result<(), SessionError> {
        if self.closed {
            return Err(SessionError::Closed);
        }
        if let WriteRecoveryState::WriteUnknownAfterTimeout { block, record } = self.write_recovery
        {
            return Err(SessionError::WriteStateUnknown { block, record });
        }
        if self.faulted {
            return Err(SessionError::Faulted);
        }
        if !allow_unverified && !self.verified {
            return Err(SessionError::NotVerified);
        }
        if self.transport.state() == ConnectionState::Disconnected {
            return Err(SessionError::Disconnected);
        }
        Ok(())
    }

    fn read_fixed(
        &mut self,
        request: &ReadRequest,
        allow_unverified: bool,
    ) -> Result<ReadResponse, SessionError> {
        self.ensure_readable(allow_unverified)?;
        let result = self.execute_read(request);
        if result.is_err() {
            self.faulted = true;
        }
        result
    }

    fn execute_read(&mut self, request: &ReadRequest) -> Result<ReadResponse, SessionError> {
        let started = Instant::now();
        let reports = request
            .frame()
            .encode_reports()
            .map_err(SessionError::Protocol)?;
        for report in &reports {
            if report.len() > MAX_MESSAGE_BYTES {
                return Err(SessionError::Transport(TransportError::MessageTooLarge {
                    length: report.len(),
                    limit: MAX_MESSAGE_BYTES,
                }));
            }
            let remaining =
                remaining_timeout(started, self.timeout).map_err(SessionError::Transport)?;
            self.transport
                .send(report, remaining)
                .map_err(SessionError::Transport)?;
        }
        let mut reader = ReadResponseReader::new(request).map_err(SessionError::Protocol)?;
        let expected_reports =
            (request.expected_payload_len() + HID_OVERHEAD).div_ceil(HID_REPORT_SIZE);
        for _ in 0..expected_reports {
            let remaining =
                remaining_timeout(started, self.timeout).map_err(SessionError::Transport)?;
            let report = self
                .transport
                .receive(remaining)
                .map_err(SessionError::Transport)?;
            if let Some(response) = reader.feed(&report).map_err(SessionError::Protocol)? {
                return Ok(response);
            }
        }
        Err(SessionError::Protocol(
            ProtocolError::IncompleteResponseReports,
        ))
    }

    fn read_version_raw(
        &mut self,
        allow_unverified: bool,
    ) -> Result<[u8; APP_VERSION_LEN], SessionError> {
        let request = VersionRead::new(u16::from(self.address)).map_err(SessionError::Request)?;
        let read_request = ReadRequest::from(request);
        match self.read_fixed(&read_request, allow_unverified) {
            Ok(response) => {
                if let ReadPayload::Version(version) = response.payload {
                    Ok(version)
                } else {
                    self.faulted = true;
                    Err(SessionError::UnexpectedPayload {
                        expected: "version",
                    })
                }
            }
            Err(SessionError::Protocol(ProtocolError::UnsupportedAppVersion { payload })) => {
                Err(SessionError::UnsupportedVersion { payload })
            }
            Err(error) => Err(error),
        }
    }

    /// Re-read and verify the firmware version.
    ///
    /// # Errors
    ///
    /// Returns a structured error for transport/protocol failure or a version
    /// payload other than `MLPH-EV1.03`.
    pub fn read_version(&mut self) -> Result<[u8; APP_VERSION_LEN], SessionError> {
        let version = self.read_version_raw(false)?;
        self.version = Some(version);
        self.firmware_version = String::from_utf8_lossy(&version).into_owned();
        Ok(version)
    }

    /// Read one global (`G0`/`G1`/`G2`, 8 bytes) after version verification.
    ///
    /// # Errors
    ///
    /// Returns a structured error for transport/protocol failure, stale or
    /// mismatched responses, or an unavailable/faulted session.
    pub fn read_global(&mut self, index: GlobalIndex) -> Result<GlobalData, SessionError> {
        let request = ProtocolGlobalRead::new(u16::from(self.address), index.wire_byte())
            .map_err(SessionError::Request)?;
        let response = self.read_fixed(&ReadRequest::from(request), false)?;
        match response.payload {
            ReadPayload::Global {
                index: actual,
                bytes,
            } if actual == index => Ok(GlobalData { index, bytes }),
            _ => {
                self.faulted = true;
                Err(SessionError::UnexpectedPayload { expected: "global" })
            }
        }
    }

    /// Read one bank block after version verification.
    ///
    /// # Errors
    ///
    /// Returns a structured error for an invalid group/block, transport or
    /// protocol failure, stale/mismatched reply, or unavailable session.
    pub fn read_block(&mut self, group: BankGroup, block: u8) -> Result<BlockRead, SessionError> {
        let request = ProtocolBlockRead::new(
            u16::from(self.address),
            ALLOWED_SLOT,
            group.wire_byte(),
            block,
        )
        .map_err(SessionError::Request)?;
        let response = self.read_fixed(&ReadRequest::from(request), false)?;
        match response.payload {
            ReadPayload::Block {
                group: actual_group,
                block: actual_block,
                bytes,
            } if actual_group == group && actual_block == block => Ok(BlockRead {
                group,
                block,
                bytes,
            }),
            _ => {
                self.faulted = true;
                Err(SessionError::UnexpectedPayload { expected: "block" })
            }
        }
    }

    /// Typed helper: read a Bank04 block and extract one 8-byte record.
    ///
    /// # Errors
    ///
    /// Returns a structured error for an invalid record/block or any session
    /// read failure.
    pub fn read_record(&mut self, block: u8, record: u8) -> Result<RecordRead, SessionError> {
        if record > RECORD_INDEX_MAX {
            return Err(SessionError::InvalidRecord { record });
        }
        let block_data = self.read_block(BankGroup::Bank4, block)?;
        let start = usize::from(record) * RECORD_SIZE;
        let end = start + RECORD_SIZE;
        if end > block_data.bytes.len() {
            return Err(SessionError::InvalidRecord { record });
        }
        let mut record_bytes = [0_u8; RECORD_SIZE];
        record_bytes.copy_from_slice(&block_data.bytes[start..end]);
        Ok(RecordRead {
            block,
            record,
            record_bytes,
            block_data,
        })
    }

    /// Explicit safe recovery: perform a fresh Bank04 block readback.
    ///
    /// Only permitted while the session is faulted or in
    /// [`WriteRecoveryState::WriteUnknownAfterTimeout`]. When a write outcome is
    /// unknown for a specific block, only a readback of that same block is
    /// accepted; any other block returns [`SessionError::RecoveryBlockMismatch`]
    /// and retains the unknown state. A valid full-block response of the
    /// expected block clears the fault and unknown-write state; a failure leaves
    /// the recovery state unchanged. The returned bytes let the caller inspect
    /// or restore state before any new write plan.
    ///
    /// # Errors
    ///
    /// Returns a structured error for an invalid block, closed/unverified/
    /// disconnected session, normal healthy state, block mismatch, or readback
    /// failure.
    pub fn recover_by_readback(&mut self, block: u8) -> Result<BlockRead, SessionError> {
        if self.closed {
            return Err(SessionError::Closed);
        }
        if !self.verified {
            return Err(SessionError::NotVerified);
        }
        if !self.faulted && self.write_recovery == WriteRecoveryState::Clear {
            return Err(SessionError::RecoveryNotRequired);
        }
        if self.transport.state() == ConnectionState::Disconnected {
            return Err(SessionError::Disconnected);
        }
        if let WriteRecoveryState::WriteUnknownAfterTimeout {
            block: expected, ..
        } = self.write_recovery
        {
            if block != expected {
                return Err(SessionError::RecoveryBlockMismatch {
                    requested: block,
                    expected,
                });
            }
        }
        let request =
            ProtocolBlockRead::new(u16::from(self.address), ALLOWED_SLOT, BANK4_GROUP, block)
                .map_err(SessionError::Request)?;
        let read_request = ReadRequest::from(request);
        match self.execute_read(&read_request) {
            Ok(response) => match response.payload {
                ReadPayload::Block {
                    group: BankGroup::Bank4,
                    block: actual_block,
                    bytes,
                } if actual_block == block => {
                    self.faulted = false;
                    self.write_recovery = WriteRecoveryState::Clear;
                    Ok(BlockRead {
                        group: BankGroup::Bank4,
                        block,
                        bytes,
                    })
                }
                _ => {
                    self.faulted = true;
                    Err(SessionError::UnexpectedPayload {
                        expected: "recovery block readback",
                    })
                }
            },
            Err(error) => {
                self.faulted = true;
                Err(error)
            }
        }
    }

    /// Capture an immutable snapshot of one Bank04 block.
    ///
    /// Mode metadata is left `None` because no verified mode mapping exists.
    ///
    /// # Errors
    ///
    /// Returns a structured session or snapshot error.
    pub fn snapshot_block(&mut self, block: u8) -> Result<BlockSnapshot, SessionError> {
        if !self.verified {
            return Err(SessionError::NotVerified);
        }
        let data = self.read_block(BankGroup::Bank4, block)?;
        Ok(BlockSnapshot::new(
            self.address,
            self.device.clone(),
            self.firmware_version.clone(),
            BankGroup::Bank4,
            block,
            data.bytes,
            None,
        )?)
    }

    /// Capture an immutable device snapshot of selected Bank04 blocks and
    /// optionally raw G0/G1/G2 globals.
    ///
    /// Mode metadata is always `None` (unknown/not invented).
    ///
    /// # Errors
    ///
    /// Returns a structured session or snapshot error.
    pub fn snapshot_device(
        &mut self,
        blocks: &[u8],
        include_globals: bool,
    ) -> Result<DeviceSnapshot, SessionError> {
        if !self.verified {
            return Err(SessionError::NotVerified);
        }
        let mut snapshots = Vec::with_capacity(blocks.len());
        for &block in blocks {
            snapshots.push(self.snapshot_block(block)?);
        }
        let globals = if include_globals {
            let g0 = self.read_global(GlobalIndex::G0)?;
            let g1 = self.read_global(GlobalIndex::G1)?;
            let g2 = self.read_global(GlobalIndex::G2)?;
            let mut raw = [0_u8; 24];
            raw[0..8].copy_from_slice(&g0.bytes);
            raw[8..16].copy_from_slice(&g1.bytes);
            raw[16..24].copy_from_slice(&g2.bytes);
            Some(raw)
        } else {
            None
        };
        Ok(DeviceSnapshot::new(
            self.address,
            self.device.clone(),
            self.firmware_version.clone(),
            None,
            globals,
            snapshots,
        )?)
    }

    fn assert_can_plan(&self) -> Result<(), PlanError> {
        if self.closed {
            return Err(PlanError::SessionClosed);
        }
        if !self.verified {
            return Err(PlanError::SessionNotVerified);
        }
        match self.identity_issue() {
            Some(IdentityIssue::Unverified) => return Err(PlanError::DeviceIdentityUnverified),
            Some(IdentityIssue::Changed) => return Err(PlanError::DeviceIdentityChanged),
            None => {}
        }
        if !self.write_policy.allows_writes() {
            return Err(PlanError::WritePolicyDenied);
        }
        if let WriteRecoveryState::WriteUnknownAfterTimeout { block, record } = self.write_recovery
        {
            return Err(PlanError::WriteStateUnknown { block, record });
        }
        if self.faulted {
            return Err(PlanError::SessionFaulted);
        }
        let state = self.transport.state();
        if state != ConnectionState::Ready {
            return Err(PlanError::TransportNotReady { state });
        }
        Ok(())
    }

    fn validate_snapshot_for_plan(&self, snapshot: &BlockSnapshot) -> Result<(), PlanError> {
        if snapshot.address() != self.address {
            return Err(PlanError::SnapshotMismatch {
                detail: "logical address differs",
            });
        }
        if snapshot.device() != &self.device {
            return Err(PlanError::SnapshotMismatch {
                detail: "device identity differs",
            });
        }
        if snapshot.firmware_version() != self.firmware_version {
            return Err(PlanError::SnapshotMismatch {
                detail: "firmware version differs",
            });
        }
        if snapshot.group() != BankGroup::Bank4 {
            return Err(PlanError::UnsupportedTarget {
                detail: "snapshot is not a Bank04 block",
            });
        }
        Ok(())
    }

    fn build_record_plan(
        &self,
        kind: PlanKind,
        block: u8,
        record: u8,
        predecessor_block: Vec<u8>,
        proposed_record: [u8; RECORD_SIZE],
    ) -> Result<WritePlan, PlanError> {
        if block >= BANK4_COUNT {
            return Err(PlanError::UnsupportedTarget {
                detail: "block index outside Bank04 0..=9",
            });
        }
        if predecessor_block.len() != BANK4_SIZE {
            return Err(PlanError::InvalidPayloadLength {
                expected: BANK4_SIZE,
                actual: predecessor_block.len(),
            });
        }
        if record > RECORD_INDEX_MAX {
            return Err(PlanError::InvalidRecord { record });
        }
        let start = usize::from(record) * RECORD_SIZE;
        let end = start + RECORD_SIZE;
        let mut predecessor_record = [0_u8; RECORD_SIZE];
        predecessor_record.copy_from_slice(&predecessor_block[start..end]);
        let assessment = validate_record_mutation(record, &predecessor_record, &proposed_record)?;
        if predecessor_record == proposed_record {
            return Err(PlanError::NoChange);
        }
        WritePlan::new(
            kind,
            self.identity(),
            BankGroup::Bank4,
            block,
            record,
            predecessor_block,
            proposed_record,
            assessment,
        )
    }

    /// Build a dry-run plan to replace one 8-byte Bank04 record.
    ///
    /// No I/O occurs; the plan captures `current_block` as its exact
    /// predecessor and validates the mutation against the safety policy.
    ///
    /// # Errors
    ///
    /// Returns [`PlanError::WritePolicyDenied`] on a read-only session or a
    /// structured error for an invalid target, no-op, or unsupported mutation.
    pub fn plan_record_write(
        &self,
        current_block: &BlockRead,
        record: u8,
        proposed_record: [u8; RECORD_SIZE],
    ) -> Result<WritePlan, PlanError> {
        self.assert_can_plan()?;
        if current_block.group != BankGroup::Bank4 {
            return Err(PlanError::UnsupportedTarget {
                detail: "only Bank04 (group 0x04) supports record writes",
            });
        }
        self.build_record_plan(
            PlanKind::RecordUpdate,
            current_block.block,
            record,
            current_block.bytes.clone(),
            proposed_record,
        )
    }

    /// Build a dry-run plan using a previously captured snapshot as the exact
    /// predecessor block. Snapshot identity/version must match this session.
    ///
    /// No I/O occurs.
    ///
    /// # Errors
    ///
    /// Returns a structured error for policy, snapshot mismatch or unsupported
    /// mutation.
    pub fn plan_record_write_from_snapshot(
        &self,
        snapshot: &BlockSnapshot,
        record: u8,
        proposed_record: [u8; RECORD_SIZE],
    ) -> Result<WritePlan, PlanError> {
        self.assert_can_plan()?;
        self.validate_snapshot_for_plan(snapshot)?;
        self.build_record_plan(
            PlanKind::RecordUpdate,
            snapshot.block(),
            record,
            snapshot.bytes().to_vec(),
            proposed_record,
        )
    }

    /// Build an explicit restore plan for one record from a prior snapshot.
    ///
    /// The current block is supplied as the exact predecessor; the proposed
    /// record is the snapshot's record. The same mutation policy gates apply
    /// (unknown records/bytes cannot be restored through this path).
    ///
    /// No I/O occurs.
    ///
    /// # Errors
    ///
    /// Returns a structured error for policy, snapshot/current mismatch,
    /// no-op or unsupported mutation.
    pub fn plan_restore_record(
        &self,
        snapshot: &BlockSnapshot,
        current_block: &BlockRead,
        record: u8,
    ) -> Result<WritePlan, PlanError> {
        self.assert_can_plan()?;
        self.validate_snapshot_for_plan(snapshot)?;
        if current_block.group != BankGroup::Bank4 {
            return Err(PlanError::UnsupportedTarget {
                detail: "current block must be Bank04",
            });
        }
        if current_block.block != snapshot.block() {
            return Err(PlanError::SnapshotMismatch {
                detail: "snapshot and current block index differ",
            });
        }
        if record > RECORD_INDEX_MAX {
            return Err(PlanError::InvalidRecord { record });
        }
        let target = snapshot.record(record).map_err(PlanError::Snapshot)?;
        self.build_record_plan(
            PlanKind::Restore,
            current_block.block,
            record,
            current_block.bytes.clone(),
            target,
        )
    }

    /// Preview-only listing of explicit restore plans for one block.
    ///
    /// **Every returned plan captures the same `current_block` predecessor.**
    /// Applying any one plan changes the live block and makes every other plan
    /// from the same call stale, so the returned vector cannot be applied
    /// sequentially. Treat it as a preview/diff list only. For an executable
    /// multi-record restore use [`Self::plan_next_restore_block`], which
    /// re-reads the live block and plans one record at a time, together with
    /// [`Self::restore_block_status`] for per-record completed/pending
    /// reporting. No atomic multi-record claim is made. Returns an empty vector
    /// when the block already matches the snapshot.
    ///
    /// No I/O occurs.
    ///
    /// # Errors
    ///
    /// Returns a structured error if any differing record is unsupported by
    /// the mutation policy or if snapshot/current metadata mismatch.
    pub fn plan_restore_block(
        &self,
        snapshot: &BlockSnapshot,
        current_block: &BlockRead,
    ) -> Result<Vec<WritePlan>, PlanError> {
        self.assert_can_plan()?;
        self.validate_snapshot_for_plan(snapshot)?;
        if current_block.group != BankGroup::Bank4 {
            return Err(PlanError::UnsupportedTarget {
                detail: "current block must be Bank04",
            });
        }
        if current_block.block != snapshot.block() {
            return Err(PlanError::SnapshotMismatch {
                detail: "snapshot and current block index differ",
            });
        }
        if current_block.bytes.len() != BANK4_SIZE {
            return Err(PlanError::InvalidPayloadLength {
                expected: BANK4_SIZE,
                actual: current_block.bytes.len(),
            });
        }
        let mut plans = Vec::new();
        for record in 0..=RECORD_INDEX_MAX {
            let target = snapshot.record(record).map_err(PlanError::Snapshot)?;
            let start = usize::from(record) * RECORD_SIZE;
            let end = start + RECORD_SIZE;
            let mut current = [0_u8; RECORD_SIZE];
            current.copy_from_slice(&current_block.bytes[start..end]);
            if current == target {
                continue;
            }
            plans.push(self.build_record_plan(
                PlanKind::Restore,
                current_block.block,
                record,
                current_block.bytes.clone(),
                target,
            )?);
        }
        Ok(plans)
    }

    /// Report which records of a block already match a snapshot and which
    /// remain pending for restore.
    ///
    /// Pure per-record progress view; no I/O and no atomicity claim. Records
    /// `r34..r36` still count as pending if they differ (they cannot be planned
    /// for write and will be rejected by the mutation policy).
    ///
    /// # Errors
    ///
    /// Returns a structured error when snapshot/current metadata or geometry
    /// mismatch.
    pub fn restore_block_status(
        &self,
        snapshot: &BlockSnapshot,
        current_block: &BlockRead,
    ) -> Result<RestoreBlockStatus, PlanError> {
        self.validate_snapshot_for_plan(snapshot)?;
        if current_block.group != BankGroup::Bank4 {
            return Err(PlanError::UnsupportedTarget {
                detail: "current block must be Bank04",
            });
        }
        if current_block.block != snapshot.block() {
            return Err(PlanError::SnapshotMismatch {
                detail: "snapshot and current block index differ",
            });
        }
        if current_block.bytes.len() != BANK4_SIZE {
            return Err(PlanError::InvalidPayloadLength {
                expected: BANK4_SIZE,
                actual: current_block.bytes.len(),
            });
        }
        let mut matching_records = Vec::new();
        let mut pending_records = Vec::new();
        for record in 0..=RECORD_INDEX_MAX {
            let target = snapshot.record(record).map_err(PlanError::Snapshot)?;
            let start = usize::from(record) * RECORD_SIZE;
            let end = start + RECORD_SIZE;
            let mut current = [0_u8; RECORD_SIZE];
            current.copy_from_slice(&current_block.bytes[start..end]);
            if current == target {
                matching_records.push(record);
            } else {
                pending_records.push(record);
            }
        }
        Ok(RestoreBlockStatus {
            block: snapshot.block(),
            matching_records,
            pending_records,
        })
    }

    /// Stepwise multi-record restore: read the live block and plan only the
    /// next differing record against the current predecessor.
    ///
    /// The caller confirms and applies the returned plan (with
    /// [`Self::apply_restore`]) and repeats until `Ok(None)`. Each call
    /// re-reads the live block, so no plan is silently stale across steps and
    /// no atomic multi-record claim is made. Partial failures leave the
    /// remaining records pending (inspect with [`Self::restore_block_status`]);
    /// a failed/ambiguous apply latches `WriteUnknownAfterTimeout` as usual.
    ///
    /// # Errors
    ///
    /// Returns a structured error when write planning is not allowed, the
    /// snapshot metadata/geometry mismatches, the live block read fails, or
    /// the next differing record is refused by the mutation policy. No write
    /// frame is sent by this method.
    pub fn plan_next_restore_block(
        &mut self,
        snapshot: &BlockSnapshot,
    ) -> Result<Option<WritePlan>, SessionError> {
        self.assert_can_plan()?;
        self.validate_snapshot_for_plan(snapshot)?;
        if snapshot.block() >= BANK4_COUNT {
            return Err(PlanError::UnsupportedTarget {
                detail: "block index outside Bank04 0..=9",
            }
            .into());
        }
        let live = self.read_block(BankGroup::Bank4, snapshot.block())?;
        if live.bytes.len() != BANK4_SIZE {
            return Err(PlanError::InvalidPayloadLength {
                expected: BANK4_SIZE,
                actual: live.bytes.len(),
            }
            .into());
        }
        for record in 0..=RECORD_INDEX_MAX {
            let target = snapshot.record(record).map_err(PlanError::Snapshot)?;
            let start = usize::from(record) * RECORD_SIZE;
            let end = start + RECORD_SIZE;
            let mut current = [0_u8; RECORD_SIZE];
            current.copy_from_slice(&live.bytes[start..end]);
            if current == target {
                continue;
            }
            return Ok(Some(self.build_record_plan(
                PlanKind::Restore,
                snapshot.block(),
                record,
                live.bytes.clone(),
                target,
            )?));
        }
        Ok(None)
    }

    /// Explicitly confirm a dry-run plan for this session.
    ///
    /// The returned non-forgeable [`ApplyConfirmation`] is bound to this
    /// session identity, the plan ID/contents and the plan's predecessor block.
    /// No I/O occurs.
    ///
    /// # Errors
    ///
    /// Returns a structured error on a read-only/faulted session or if the plan
    /// belongs to a different session/device identity.
    pub fn confirm_plan(&self, plan: &WritePlan) -> Result<ApplyConfirmation, PlanError> {
        self.assert_can_plan()?;
        if plan.session_id() != self.id {
            return Err(PlanError::SessionMismatch);
        }
        if plan.address() != self.address {
            return Err(PlanError::SessionMismatch);
        }
        if plan.identity().device != self.device {
            return Err(PlanError::SessionMismatch);
        }
        if plan.identity().firmware_version != self.firmware_version {
            return Err(PlanError::SessionMismatch);
        }
        if plan.group() != BankGroup::Bank4 {
            return Err(PlanError::UnsupportedTarget {
                detail: "plan group is not Bank04",
            });
        }
        Ok(ApplyConfirmation::bind(plan))
    }

    /// Apply a confirmed single-record update plan.
    ///
    /// Steps: policy/state/binding checks, immediate predecessor re-read,
    /// stale rejection (no send), exact 8-byte record write frame, ACK
    /// validation, full-block readback comparison. No blind retry or rollback
    /// occurs on any failure. `dsp_effect_verified` and `persisted_verified`
    /// remain `false` even on success.
    ///
    /// # Errors
    ///
    /// Returns a structured [`ApplyError`]; see variants for stale plans,
    /// missing/mismatched confirmation and unknown-after-timeout states.
    #[allow(clippy::needless_pass_by_value)]
    pub fn apply(
        &mut self,
        plan: WritePlan,
        confirmation: Option<ApplyConfirmation>,
    ) -> Result<ApplyOutcome, ApplyError> {
        self.apply_inner(plan, confirmation, PlanKind::RecordUpdate)
    }

    /// Explicit restore apply path; requires a plan built by
    /// [`Self::plan_restore_record`], [`Self::plan_restore_block`] (preview
    /// only) or [`Self::plan_next_restore_block`] (stepwise restore).
    ///
    /// Applies exactly the same safety gates, predecessor re-read, ACK and
    /// full-block readback checks as [`Self::apply`]. No implicit restore is
    /// ever triggered by a failed update or mismatch.
    ///
    /// # Errors
    ///
    /// Returns a structured [`ApplyError`].
    #[allow(clippy::needless_pass_by_value)]
    pub fn apply_restore(
        &mut self,
        plan: WritePlan,
        confirmation: Option<ApplyConfirmation>,
    ) -> Result<ApplyOutcome, ApplyError> {
        self.apply_inner(plan, confirmation, PlanKind::Restore)
    }

    fn mark_write_unknown(&mut self, block: u8, record: u8) {
        self.faulted = true;
        self.write_recovery = WriteRecoveryState::WriteUnknownAfterTimeout { block, record };
    }

    #[allow(clippy::needless_pass_by_value)]
    fn apply_inner(
        &mut self,
        plan: WritePlan,
        confirmation: Option<ApplyConfirmation>,
        required_kind: PlanKind,
    ) -> Result<ApplyOutcome, ApplyError> {
        if plan.kind() != required_kind {
            return Err(ApplyError::WrongPlanKind {
                expected: required_kind,
                actual: plan.kind(),
            });
        }
        if self.closed {
            return Err(ApplyError::SessionClosed);
        }
        if !self.verified {
            return Err(ApplyError::SessionNotVerified);
        }
        match self.identity_issue() {
            Some(IdentityIssue::Unverified) => return Err(ApplyError::DeviceIdentityUnverified),
            Some(IdentityIssue::Changed) => return Err(ApplyError::DeviceIdentityChanged),
            None => {}
        }
        if !self.write_policy.allows_writes() {
            return Err(ApplyError::WritePolicyDenied);
        }
        if let WriteRecoveryState::WriteUnknownAfterTimeout { block, record } = self.write_recovery
        {
            return Err(ApplyError::WriteStateUnknown { block, record });
        }
        if self.faulted {
            return Err(ApplyError::SessionFaulted);
        }
        match self.transport.state() {
            ConnectionState::Ready => {}
            ConnectionState::Disconnected => return Err(ApplyError::TransportDisconnected),
            ConnectionState::ReadOnly => {
                return Err(ApplyError::TransportNotReady {
                    state: ConnectionState::ReadOnly,
                });
            }
        }
        if plan.session_id() != self.id {
            return Err(ApplyError::SessionMismatch {
                detail: "session ID differs",
            });
        }
        if plan.address() != self.address {
            return Err(ApplyError::SessionMismatch {
                detail: "device address differs",
            });
        }
        if plan.identity().device != self.device {
            return Err(ApplyError::SessionMismatch {
                detail: "device identity differs",
            });
        }
        if plan.identity().firmware_version != self.firmware_version {
            return Err(ApplyError::SessionMismatch {
                detail: "firmware version differs",
            });
        }
        let Some(confirmation) = confirmation else {
            return Err(ApplyError::ConfirmationMissing);
        };
        if confirmation.session_id() != self.id {
            return Err(ApplyError::ConfirmationMismatch { detail: "session" });
        }
        if confirmation.plan_id() != plan.id() {
            return Err(ApplyError::ConfirmationMismatch { detail: "plan" });
        }
        if confirmation.predecessor_block_sha256() != plan.predecessor_block_sha256() {
            return Err(ApplyError::ConfirmationMismatch {
                detail: "predecessor",
            });
        }
        // Defensive revalidation: plan fields are private, but re-check policy.
        validate_record_mutation(
            plan.record(),
            plan.predecessor_record(),
            plan.proposed_record(),
        )
        .map_err(ApplyError::UnsupportedMutation)?;
        if plan.predecessor_block().len() != BANK4_SIZE || plan.block() >= BANK4_COUNT {
            return Err(ApplyError::UnsupportedMutation(
                crate::safety::MutationError::InvalidRecord {
                    record: plan.record(),
                },
            ));
        }

        // Step 1: immediate predecessor re-read (no write sent yet).
        let live_block = match self.read_block(BankGroup::Bank4, plan.block()) {
            Ok(block_data) => block_data,
            Err(error) => return Err(ApplyError::PreconditionReadFailed { source: error }),
        };
        if live_block.bytes != plan.predecessor_block() {
            return Err(ApplyError::StalePlan {
                block: plan.block(),
                record: plan.record(),
                expected_block: plan.predecessor_block().to_vec(),
                actual_block: live_block.bytes,
            });
        }

        // Step 2: build and send the exact 8-byte record write frame.
        let write = RecordWrite::new(
            u16::from(self.address),
            ALLOWED_SLOT,
            BANK4_GROUP,
            plan.block(),
            plan.record(),
            plan.proposed_record(),
        )
        .map_err(ApplyError::Request)?;
        let reports = write
            .frame()
            .encode_reports()
            .map_err(ApplyError::Protocol)?;
        // Re-check mutability and identity immediately before any A1 frame.
        // A failure here happens before sending, so no write-unknown state is
        // latched and no write frame is emitted.
        match self.transport.state() {
            ConnectionState::Ready => {}
            ConnectionState::Disconnected => return Err(ApplyError::TransportDisconnected),
            ConnectionState::ReadOnly => {
                return Err(ApplyError::TransportNotReady {
                    state: ConnectionState::ReadOnly,
                });
            }
        }
        match self.identity_issue() {
            Some(IdentityIssue::Unverified) => return Err(ApplyError::DeviceIdentityUnverified),
            Some(IdentityIssue::Changed) => return Err(ApplyError::DeviceIdentityChanged),
            None => {}
        }
        let no_flags = VerificationFlags::default();
        let started = Instant::now();
        for report in &reports {
            let remaining = match remaining_timeout(started, self.timeout) {
                Ok(remaining) => remaining,
                Err(error) => {
                    self.mark_write_unknown(plan.block(), plan.record());
                    return Err(ApplyError::WriteUnknownAfterTimeout {
                        stage: ApplyStage::Send,
                        flags: no_flags,
                        cause: ApplyFailureCause::Transport(error),
                    });
                }
            };
            if let Err(error) = self.transport.send(report, remaining) {
                self.mark_write_unknown(plan.block(), plan.record());
                return Err(ApplyError::WriteUnknownAfterTimeout {
                    stage: ApplyStage::Send,
                    flags: no_flags,
                    cause: ApplyFailureCause::Transport(error),
                });
            }
        }

        // Step 3: receive and strictly validate the MCU ACK for this key.
        let remaining = match remaining_timeout(started, self.timeout) {
            Ok(remaining) => remaining,
            Err(error) => {
                self.mark_write_unknown(plan.block(), plan.record());
                return Err(ApplyError::WriteUnknownAfterTimeout {
                    stage: ApplyStage::AckReceive,
                    flags: no_flags,
                    cause: ApplyFailureCause::Transport(error),
                });
            }
        };
        let report = match self.transport.receive(remaining) {
            Ok(report) => report,
            Err(error) => {
                self.mark_write_unknown(plan.block(), plan.record());
                return Err(ApplyError::WriteUnknownAfterTimeout {
                    stage: ApplyStage::AckReceive,
                    flags: no_flags,
                    cause: ApplyFailureCause::Transport(error),
                });
            }
        };
        let ack = match write.validate_ack(&report) {
            Ok(ack) => ack,
            Err(protocol) => {
                self.mark_write_unknown(plan.block(), plan.record());
                return Err(ApplyError::AckRejected {
                    flags: no_flags,
                    protocol,
                });
            }
        };
        let ack_only_flags = VerificationFlags {
            ack_received: true,
            readback_matches: false,
            dsp_effect_verified: false,
            persisted_verified: false,
        };

        // Step 4: full-block readback verification (never inferred from ACK).
        let readback = match self.read_block(BankGroup::Bank4, plan.block()) {
            Ok(block_data) => block_data,
            Err(source) => {
                self.mark_write_unknown(plan.block(), plan.record());
                return Err(ApplyError::ReadbackFailed {
                    flags: ack_only_flags,
                    source,
                });
            }
        };
        if readback.bytes != plan.expected_block() {
            let diff = readback_diff(plan.expected_block(), &readback.bytes);
            self.mark_write_unknown(plan.block(), plan.record());
            return Err(ApplyError::ReadbackMismatch {
                flags: ack_only_flags,
                block: plan.block(),
                record: plan.record(),
                expected_block: plan.expected_block().to_vec(),
                actual_block: readback.bytes,
                diff,
            });
        }
        let flags = VerificationFlags {
            ack_received: true,
            readback_matches: true,
            dsp_effect_verified: false,
            persisted_verified: false,
        };
        Ok(ApplyOutcome {
            plan_id: plan.id(),
            kind: plan.kind(),
            block: plan.block(),
            record: plan.record(),
            ack,
            flags,
            block_sha256_before: plan.predecessor_block_sha256(),
            block_sha256_after: sha256(&readback.bytes),
            readback_block: readback.bytes,
        })
    }
}

fn readback_diff(expected: &[u8], actual: &[u8]) -> Vec<ReadbackDiff> {
    expected
        .iter()
        .zip(actual.iter())
        .enumerate()
        .filter_map(|(offset, (expected, actual))| {
            (expected != actual).then_some(ReadbackDiff {
                offset,
                expected: *expected,
                actual: *actual,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    use crate::evidence::EvidenceClass;
    use crate::plan::PlanKind;
    use crate::safety::{MutationAssessment, WriteRisk};
    use zac009_protocol::{APP_VERSION, Frame};

    struct CountingTransport {
        identity: DeviceIdentity,
        state: ConnectionState,
        sent: Rc<RefCell<Vec<Vec<u8>>>>,
        incoming: VecDeque<Vec<u8>>,
    }

    impl Transport for CountingTransport {
        fn identity(&self) -> &DeviceIdentity {
            &self.identity
        }

        fn state(&self) -> ConnectionState {
            self.state
        }

        fn send(&mut self, message: &[u8], _timeout: Duration) -> Result<(), TransportError> {
            self.sent.borrow_mut().push(message.to_vec());
            Ok(())
        }

        fn receive(&mut self, _timeout: Duration) -> Result<Vec<u8>, TransportError> {
            self.incoming.pop_front().ok_or(TransportError::Timeout)
        }
    }

    #[test]
    fn apply_revalidates_mutation_policy_before_any_io() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let version =
            Frame::new(0x53, 1, 0, 9, 4, 0, [0, 0], APP_VERSION.to_vec()).expect("version frame");
        let mut incoming = VecDeque::new();
        for report in version.encode_reports().expect("version reports") {
            incoming.push_back(report.to_vec());
        }
        let transport = CountingTransport {
            identity: DeviceIdentity {
                vendor_id: Some(EXPECTED_USB_VENDOR_ID),
                product_id: Some(EXPECTED_USB_PRODUCT_ID),
                serial: Some("UNIT-TEST".to_owned()),
                firmware: Some("MLPH-EV1.03".to_owned()),
            },
            state: ConnectionState::Ready,
            sent: Rc::clone(&sent),
            incoming,
        };
        let mut session = Session::open(
            transport,
            SessionConfig::new(1, Duration::from_secs(1)).allow_writes(),
        )
        .expect("open");
        sent.borrow_mut().clear();

        let assessment = MutationAssessment {
            evidence_class: EvidenceClass::Inferred,
            evidence_scope: "unit-test",
            risk: WriteRisk::ExperimentalUnverified,
        };
        let predecessor_block = vec![0_u8; BANK4_SIZE];
        let bad_records: [(u8, [u8; RECORD_SIZE]); 13] = [
            (17, [0, 0, 0x51, 0x02, 0x70, 0, 0, 0]),
            (17, [0x21, 0x4E, 0x51, 0x02, 0x70, 0, 0, 0]),
            (17, [0x07, 0x03, 0xFF, 0xFF, 0x70, 0, 0, 0]),
            (17, [0x07, 0x03, 0x51, 0x02, 0xFF, 0xFF, 0, 0]),
            (17, [0x07, 0x03, 0x51, 0x02, 0x70, 0, 1, 0]),
            (17, [0x07, 0x03, 0x51, 0x02, 0x70, 0, 0, 1]),
            (31, [2, 0, 0x58, 0x02, 0, 0, 0, 0]),
            (31, [1, 2, 0x58, 0x02, 0, 0, 0, 0]),
            (31, [1, 0, 0xFF, 0xFF, 0, 0, 0, 0]),
            (31, [1, 0, 0xDF, 0x01, 0, 0, 0, 0]),
            (31, [1, 0, 0x58, 0x02, 1, 0, 0, 0]),
            (31, [1, 0, 0xD0, 0x07, 0, 0, 0, 0]),
            (31, [1, 0, 0x58, 0x02, 0, 0, 1, 0]),
        ];
        for (record, proposed) in bad_records {
            let plan = WritePlan::new(
                PlanKind::RecordUpdate,
                session.identity(),
                BankGroup::Bank4,
                2,
                record,
                predecessor_block.clone(),
                proposed,
                assessment,
            )
            .expect("raw plan");
            let confirmation = ApplyConfirmation::bind(&plan);
            assert!(matches!(
                session.apply(plan, Some(confirmation)),
                Err(ApplyError::UnsupportedMutation(_))
            ));
            assert!(!session.is_faulted());
        }
        assert!(sent.borrow().is_empty());
    }
}
