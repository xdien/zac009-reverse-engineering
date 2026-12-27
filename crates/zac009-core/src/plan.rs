//! Dry-run write plans, non-forgeable confirmations, apply outcomes and
//! structured apply errors.
//!
//! A [`WritePlan`] is pure data: constructing, inspecting or confirming a plan
//! never writes to the device. Plans capture the exact predecessor block, the
//! proposed 8-byte record, the byte diff, the expected readback block, the
//! evidence/scope/risk assessment and a deterministic SHA-256 plan ID.
//!
//! Applying a plan requires an explicit [`ApplyConfirmation`] created only by
//! [`crate::session::Session::confirm_plan`] for that exact plan and session.

use std::fmt;

use zac009_protocol::{
    Ack, BANK4_COUNT, BANK4_SIZE, BankGroup, ProtocolError, RECORD_INDEX_MAX, RECORD_SIZE,
    RequestError,
};
use zac009_transport::{ConnectionState, DeviceIdentity, TransportError};

use crate::evidence::EvidenceClass;
use crate::safety::{MutationAssessment, MutationError, WriteRisk};
use crate::session::{SessionError, SessionId, SessionIdentity};
use crate::sha256::{hex_encode, sha256};

/// Kind of a dry-run plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanKind {
    /// Ordinary single-record update from a freshly read block.
    RecordUpdate,
    /// Explicit restore of one record from a prior snapshot; never implicit.
    Restore,
}

impl PlanKind {
    /// Stable label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RecordUpdate => "record-update",
            Self::Restore => "restore",
        }
    }
}

impl fmt::Display for PlanKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Immutable SHA-256 plan identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlanId {
    digest: [u8; 32],
}

impl PlanId {
    const fn from_digest(digest: [u8; 32]) -> Self {
        Self { digest }
    }

    /// Raw 32-byte SHA-256 digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.digest
    }

    /// Lowercase hexadecimal digest.
    #[must_use]
    pub fn to_hex(&self) -> String {
        hex_encode(&self.digest)
    }
}

impl fmt::Display for PlanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// One changed byte inside the target 8-byte record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteDiff {
    /// Byte offset `0..=7` inside the target record.
    pub record_offset: usize,
    /// Byte offset inside the 296-byte Bank04 block.
    pub block_offset: usize,
    /// Exact predecessor byte.
    pub predecessor: u8,
    /// Proposed byte.
    pub proposed: u8,
}

/// One mismatching byte from a post-write block readback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadbackDiff {
    /// Byte offset inside the 296-byte Bank04 block.
    pub offset: usize,
    /// Byte expected by the plan.
    pub expected: u8,
    /// Byte actually read back.
    pub actual: u8,
}

/// Why a plan could not be constructed or confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// The session write policy is `ReadOnly` (the default).
    WritePolicyDenied,
    /// The session has not verified `MLPH-EV1.03`.
    SessionNotVerified,
    /// A prior I/O failure faulted the session; reopen/recover first.
    SessionFaulted,
    /// The session was closed.
    SessionClosed,
    /// The transport does not report [`ConnectionState::Ready`].
    TransportNotReady {
        /// Current transport connection/capability state.
        state: ConnectionState,
    },
    /// Device vendor/product identity was not verified against the expected
    /// policy (`0483:5750` by default); the session is forced read-only.
    DeviceIdentityUnverified,
    /// Transport-reported identity changed after the session was opened.
    DeviceIdentityChanged,
    /// A prior write left state unknown; explicit readback recovery is required.
    WriteStateUnknown {
        /// Target block from the ambiguous write.
        block: u8,
        /// Target record from the ambiguous write.
        record: u8,
    },
    /// The plan belongs to a different session/device identity.
    SessionMismatch,
    /// A snapshot belongs to a different session/device identity or version.
    SnapshotMismatch {
        /// Human-readable mismatch detail.
        detail: &'static str,
    },
    /// Target is not a writable Bank04 block/record geometry.
    UnsupportedTarget {
        /// Human-readable rejection detail.
        detail: &'static str,
    },
    /// Record index exceeds the protocol maximum `0x24`.
    InvalidRecord {
        /// Rejected record index.
        record: u8,
    },
    /// Block byte length does not match Bank04 geometry.
    InvalidPayloadLength {
        /// Expected byte length.
        expected: usize,
        /// Actual byte length.
        actual: usize,
    },
    /// The proposed record is byte-identical to its predecessor.
    NoChange,
    /// The mutation policy refused an unknown/unsupported change.
    UnsupportedMutation(MutationError),
    /// Snapshot metadata/encoding was invalid.
    Snapshot(crate::snapshot::SnapshotError),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WritePolicyDenied => f.write_str("session write policy is read-only"),
            Self::SessionNotVerified => f.write_str("session firmware version is not verified"),
            Self::SessionFaulted => {
                f.write_str("session is faulted; no blind retry or new plan is allowed")
            }
            Self::SessionClosed => f.write_str("session is closed"),
            Self::TransportNotReady { state } => {
                write!(
                    f,
                    "write planning requires a Ready transport, got {state:?}"
                )
            }
            Self::DeviceIdentityUnverified => {
                f.write_str("device vendor/product identity is unverified or wrong; writes refused")
            }
            Self::DeviceIdentityChanged => {
                f.write_str("transport device identity changed after session open; writes refused")
            }
            Self::WriteStateUnknown { block, record } => write!(
                f,
                "previous write to block {block} record 0x{record:02X} has unknown state; \
                 explicit readback recovery is required"
            ),
            Self::SessionMismatch => {
                f.write_str("plan belongs to a different session or device identity")
            }
            Self::SnapshotMismatch { detail } => write!(f, "snapshot mismatch: {detail}"),
            Self::UnsupportedTarget { detail } => write!(f, "unsupported write target: {detail}"),
            Self::InvalidRecord { record } => {
                write!(f, "record 0x{record:02X} is outside 0x00..=0x24")
            }
            Self::InvalidPayloadLength { expected, actual } => {
                write!(f, "block must be {expected} bytes, got {actual}")
            }
            Self::NoChange => f.write_str("proposed record is identical to predecessor"),
            Self::UnsupportedMutation(error) => write!(f, "unsupported mutation: {error}"),
            Self::Snapshot(error) => write!(f, "snapshot error: {error}"),
        }
    }
}

impl std::error::Error for PlanError {}

impl From<MutationError> for PlanError {
    fn from(value: MutationError) -> Self {
        Self::UnsupportedMutation(value)
    }
}

/// Immutable, dry-run single-record write plan.
///
/// Constructed only by [`crate::session::Session`] plan builders. Fields are
/// private so a caller cannot alter the target, proposed bytes or plan ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritePlan {
    kind: PlanKind,
    id: PlanId,
    identity: SessionIdentity,
    group: BankGroup,
    block: u8,
    record: u8,
    predecessor_block: Vec<u8>,
    predecessor_record: [u8; RECORD_SIZE],
    proposed_record: [u8; RECORD_SIZE],
    expected_block: Vec<u8>,
    byte_diff: Vec<ByteDiff>,
    assessment: MutationAssessment,
    predecessor_block_sha256: [u8; 32],
    expected_block_sha256: [u8; 32],
}

fn push_u32(out: &mut Vec<u8>, length: usize) {
    let value = u32::try_from(length).unwrap_or(u32::MAX);
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_str(out: &mut Vec<u8>, value: &str) {
    push_u32(out, value.len());
    out.extend_from_slice(value.as_bytes());
}

fn push_optional_str(out: &mut Vec<u8>, value: Option<&str>) {
    match value {
        Some(text) => {
            out.push(1);
            push_str(out, text);
        }
        None => out.push(0),
    }
}

fn push_identity(out: &mut Vec<u8>, identity: &SessionIdentity) {
    out.extend_from_slice(&identity.session_id.raw().to_le_bytes());
    out.push(identity.address);
    push_str(out, &identity.firmware_version);
    push_identity_device(out, &identity.device);
}

fn push_identity_device(out: &mut Vec<u8>, device: &DeviceIdentity) {
    for value in [device.vendor_id, device.product_id] {
        match value {
            Some(raw) => {
                out.push(1);
                out.extend_from_slice(&raw.to_le_bytes());
            }
            None => out.push(0),
        }
    }
    push_optional_str(out, device.serial.as_deref());
    push_optional_str(out, device.firmware.as_deref());
}

#[allow(clippy::too_many_arguments)]
fn compute_plan_id(
    kind: PlanKind,
    identity: &SessionIdentity,
    group: BankGroup,
    block: u8,
    record: u8,
    predecessor_block: &[u8],
    proposed_record: [u8; RECORD_SIZE],
    expected_block: &[u8],
    assessment: &MutationAssessment,
) -> PlanId {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"zac009-write-plan-v1");
    bytes.push(match kind {
        PlanKind::RecordUpdate => 1,
        PlanKind::Restore => 2,
    });
    push_identity(&mut bytes, identity);
    bytes.push(group.wire_byte());
    bytes.push(block);
    bytes.push(record);
    push_u32(&mut bytes, predecessor_block.len());
    bytes.extend_from_slice(predecessor_block);
    bytes.extend_from_slice(&proposed_record);
    push_u32(&mut bytes, expected_block.len());
    bytes.extend_from_slice(expected_block);
    push_str(&mut bytes, assessment.evidence_class.as_str());
    push_str(&mut bytes, assessment.evidence_scope);
    push_str(&mut bytes, assessment.risk.as_str());
    PlanId::from_digest(sha256(&bytes))
}

impl WritePlan {
    pub(crate) fn new(
        kind: PlanKind,
        identity: SessionIdentity,
        group: BankGroup,
        block: u8,
        record: u8,
        predecessor_block: Vec<u8>,
        proposed_record: [u8; RECORD_SIZE],
        assessment: MutationAssessment,
    ) -> Result<Self, PlanError> {
        if group != BankGroup::Bank4 {
            return Err(PlanError::UnsupportedTarget {
                detail: "only Bank04 (group 0x04) supports record writes",
            });
        }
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
        if end > predecessor_block.len() {
            return Err(PlanError::InvalidRecord { record });
        }
        let mut predecessor_record = [0_u8; RECORD_SIZE];
        predecessor_record.copy_from_slice(&predecessor_block[start..end]);
        let mut expected_block = predecessor_block.clone();
        expected_block[start..end].copy_from_slice(&proposed_record);
        let byte_diff = (0..RECORD_SIZE)
            .filter_map(|offset| {
                let predecessor = predecessor_record[offset];
                let proposed = proposed_record[offset];
                (predecessor != proposed).then_some(ByteDiff {
                    record_offset: offset,
                    block_offset: start + offset,
                    predecessor,
                    proposed,
                })
            })
            .collect();
        let predecessor_block_sha256 = sha256(&predecessor_block);
        let expected_block_sha256 = sha256(&expected_block);
        let id = compute_plan_id(
            kind,
            &identity,
            group,
            block,
            record,
            &predecessor_block,
            proposed_record,
            &expected_block,
            &assessment,
        );
        Ok(Self {
            kind,
            id,
            identity,
            group,
            block,
            record,
            predecessor_block,
            predecessor_record,
            proposed_record,
            expected_block,
            byte_diff,
            assessment,
            predecessor_block_sha256,
            expected_block_sha256,
        })
    }

    /// Plan kind (`record-update` or explicit `restore`).
    #[must_use]
    pub const fn kind(&self) -> PlanKind {
        self.kind
    }

    /// Whether this is an explicit restore plan.
    #[must_use]
    pub const fn is_restore(&self) -> bool {
        matches!(self.kind, PlanKind::Restore)
    }

    /// Immutable deterministic plan identifier.
    #[must_use]
    pub const fn id(&self) -> PlanId {
        self.id
    }

    /// Bound session identity.
    #[must_use]
    pub const fn identity(&self) -> &SessionIdentity {
        &self.identity
    }

    /// Bound session identifier.
    #[must_use]
    pub const fn session_id(&self) -> SessionId {
        self.identity.session_id
    }

    /// Logical device address byte.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.identity.address
    }

    /// Target bank group (always Bank04).
    #[must_use]
    pub const fn group(&self) -> BankGroup {
        self.group
    }

    /// Target Bank04 block index.
    #[must_use]
    pub const fn block(&self) -> u8 {
        self.block
    }

    /// Target record index.
    #[must_use]
    pub const fn record(&self) -> u8 {
        self.record
    }

    /// Exact predecessor block bytes captured when the plan was built.
    #[must_use]
    pub fn predecessor_block(&self) -> &[u8] {
        &self.predecessor_block
    }

    /// SHA-256 of the predecessor block.
    #[must_use]
    pub const fn predecessor_block_sha256(&self) -> [u8; 32] {
        self.predecessor_block_sha256
    }

    /// Exact predecessor 8-byte record.
    #[must_use]
    pub const fn predecessor_record(&self) -> &[u8; RECORD_SIZE] {
        &self.predecessor_record
    }

    /// Proposed 8-byte record payload to send on the wire.
    #[must_use]
    pub const fn proposed_record(&self) -> &[u8; RECORD_SIZE] {
        &self.proposed_record
    }

    /// Byte diff between predecessor and proposed record.
    #[must_use]
    pub fn byte_diff(&self) -> &[ByteDiff] {
        &self.byte_diff
    }

    /// Full block bytes expected after applying the record write.
    #[must_use]
    pub fn expected_block(&self) -> &[u8] {
        &self.expected_block
    }

    /// Alias for [`Self::expected_block`]; the full-block readback target.
    #[must_use]
    pub fn expected_readback(&self) -> &[u8] {
        &self.expected_block
    }

    /// SHA-256 of the expected readback block.
    #[must_use]
    pub const fn expected_block_sha256(&self) -> [u8; 32] {
        self.expected_block_sha256
    }

    /// Evidence/scope/risk assessment.
    #[must_use]
    pub const fn assessment(&self) -> &MutationAssessment {
        &self.assessment
    }

    /// Conservative evidence class of the mutation.
    #[must_use]
    pub const fn evidence_class(&self) -> EvidenceClass {
        self.assessment.evidence_class
    }

    /// Narrow evidence scope text.
    #[must_use]
    pub const fn evidence_scope(&self) -> &'static str {
        self.assessment.evidence_scope
    }

    /// Risk classification.
    #[must_use]
    pub const fn risk(&self) -> WriteRisk {
        self.assessment.risk
    }
}

/// Explicit confirmation token bound to one session, one plan ID and that
/// plan's predecessor bytes.
///
/// Cannot be constructed by callers: only [`crate::session::Session::confirm_plan`]
/// binds it. It is not `Default`, `Clone` or `Copy`, and dropping it performs
/// no I/O.
#[derive(Debug)]
pub struct ApplyConfirmation {
    plan_id: PlanId,
    session_id: SessionId,
    predecessor_block_sha256: [u8; 32],
}

impl ApplyConfirmation {
    pub(crate) fn bind(plan: &WritePlan) -> Self {
        Self {
            plan_id: plan.id,
            session_id: plan.identity.session_id,
            predecessor_block_sha256: plan.predecessor_block_sha256,
        }
    }

    /// Bound plan ID.
    #[must_use]
    pub const fn plan_id(&self) -> PlanId {
        self.plan_id
    }

    /// Bound session ID.
    #[must_use]
    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    /// Bound predecessor block SHA-256.
    #[must_use]
    pub const fn predecessor_block_sha256(&self) -> [u8; 32] {
        self.predecessor_block_sha256
    }
}

/// Independent verification flags reported after a write attempt.
///
/// `ack_received` is only the local transport/MCU ACK. `dsp_effect_verified`
/// and `persisted_verified` are always `false` in Phase 1: RAM readback does
/// not prove audio effect or EEPROM persistence.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VerificationFlags {
    /// A validated `0x51` ACK was received for this exact request key.
    pub ack_received: bool,
    /// The full block readback matched the expected block bytes exactly.
    pub readback_matches: bool,
    /// DSP audio effect verified (always false; never claimed from ACK/RAM).
    pub dsp_effect_verified: bool,
    /// EEPROM persistence verified (always false; asynchronous flush).
    pub persisted_verified: bool,
}

/// Successful write/restore outcome with distinct verification flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyOutcome {
    /// Plan identifier.
    pub plan_id: PlanId,
    /// Plan kind that was applied.
    pub kind: PlanKind,
    /// Target Bank04 block.
    pub block: u8,
    /// Target record.
    pub record: u8,
    /// Validated MCU/transport ACK (never DSP/persistence proof).
    pub ack: Ack,
    /// Independent verification flags (`dsp_effect_verified` and
    /// `persisted_verified` are always false).
    pub flags: VerificationFlags,
    /// Full block bytes read back after the write.
    pub readback_block: Vec<u8>,
    /// SHA-256 of the predecessor block.
    pub block_sha256_before: [u8; 32],
    /// SHA-256 of the readback block.
    pub block_sha256_after: [u8; 32],
}

/// Stage at which an apply failed after the write send attempt began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyStage {
    /// Transport `send` failed or timed out.
    Send,
    /// No valid ACK report arrived before the deadline.
    AckReceive,
}

impl ApplyStage {
    /// Stable label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::AckReceive => "ack-receive",
        }
    }
}

/// Root cause of a post-send transport/protocol failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyFailureCause {
    /// Transport-level error (timeout, disconnect, I/O).
    Transport(TransportError),
    /// Protocol-level validation failure.
    Protocol(ProtocolError),
}

impl fmt::Display for ApplyFailureCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "{error}"),
            Self::Protocol(error) => write!(f, "{error}"),
        }
    }
}

/// Structured apply failure. No variant represents success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    /// No confirmation token was supplied.
    ConfirmationMissing,
    /// Confirmation token did not match this session/plan/predecessor binding.
    ConfirmationMismatch {
        /// Binding field that failed (`session`, `plan`, `predecessor`).
        detail: &'static str,
    },
    /// Session write policy is `ReadOnly` (the default).
    WritePolicyDenied,
    /// Session firmware version is not verified.
    SessionNotVerified,
    /// Session is closed.
    SessionClosed,
    /// Session is faulted; reopen or recover before further I/O.
    SessionFaulted,
    /// Transport reports disconnected.
    TransportDisconnected,
    /// Transport is not [`ConnectionState::Ready`] (for example `ReadOnly`).
    TransportNotReady {
        /// Current transport connection/capability state.
        state: ConnectionState,
    },
    /// Device vendor/product identity was not verified against the expected
    /// policy (`0483:5750` by default); the session is forced read-only.
    DeviceIdentityUnverified,
    /// Transport-reported identity changed after the session was opened.
    DeviceIdentityChanged,
    /// A previous write left state unknown; explicit readback recovery needed.
    WriteStateUnknown {
        /// Block of the ambiguous write.
        block: u8,
        /// Record of the ambiguous write.
        record: u8,
    },
    /// Plan belongs to a different session or device identity.
    SessionMismatch {
        /// Human-readable mismatch detail.
        detail: &'static str,
    },
    /// Wrong plan kind for this explicit apply path.
    WrongPlanKind {
        /// Expected kind for the called path.
        expected: PlanKind,
        /// Actual plan kind.
        actual: PlanKind,
    },
    /// Mutation policy revalidation refused the plan (defensive).
    UnsupportedMutation(MutationError),
    /// Request construction/encoding failed (defensive; target is validated).
    Request(RequestError),
    /// Frame encoding failed (defensive).
    Protocol(ProtocolError),
    /// Precondition re-read failed or timed out before any write was sent.
    PreconditionReadFailed {
        /// Underlying session/transport/protocol error.
        source: SessionError,
    },
    /// Live predecessor block differs from the plan's captured predecessor.
    StalePlan {
        /// Target block.
        block: u8,
        /// Target record.
        record: u8,
        /// Predecessor block captured by the plan.
        expected_block: Vec<u8>,
        /// Live predecessor block just read from the device.
        actual_block: Vec<u8>,
    },
    /// The write was attempted but no valid ACK was received (timeout or
    /// ambiguous transport failure). Write state is UNKNOWN until explicit
    /// readback; no retry or rollback is performed.
    WriteUnknownAfterTimeout {
        /// Failure stage after the send attempt began.
        stage: ApplyStage,
        /// Verification flags (`ack_received` is false here).
        flags: VerificationFlags,
        /// Underlying transport or protocol cause.
        cause: ApplyFailureCause,
    },
    /// The device replied with a rejected/mismatched/malformed ACK. Write state
    /// is treated as unknown until explicit readback.
    AckRejected {
        /// Verification flags (`ack_received` is false).
        flags: VerificationFlags,
        /// Structured protocol rejection.
        protocol: ProtocolError,
    },
    /// ACK was valid but the required full-block readback failed. State is
    /// unknown; never reported as success.
    ReadbackFailed {
        /// Verification flags (`ack_received` is true, `readback_matches`
        /// false).
        flags: VerificationFlags,
        /// Underlying readback error.
        source: SessionError,
    },
    /// ACK was valid but the full-block readback differed from expected bytes.
    ReadbackMismatch {
        /// Verification flags (`ack_received` true, `readback_matches` false).
        flags: VerificationFlags,
        /// Target block.
        block: u8,
        /// Target record.
        record: u8,
        /// Full block expected by the plan.
        expected_block: Vec<u8>,
        /// Full block actually read back.
        actual_block: Vec<u8>,
        /// Exact byte differences.
        diff: Vec<ReadbackDiff>,
    },
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfirmationMissing => f.write_str("explicit apply confirmation is required"),
            Self::ConfirmationMismatch { detail } => {
                write!(f, "apply confirmation binding mismatch: {detail}")
            }
            Self::WritePolicyDenied => f.write_str("session write policy is read-only"),
            Self::SessionNotVerified => f.write_str("session firmware version is not verified"),
            Self::SessionClosed => f.write_str("session is closed"),
            Self::SessionFaulted => {
                f.write_str("session is faulted; explicit readback recovery or reopen required")
            }
            Self::TransportDisconnected => f.write_str("transport is disconnected"),
            Self::TransportNotReady { state } => {
                write!(f, "write apply requires a Ready transport, got {state:?}")
            }
            Self::DeviceIdentityUnverified => {
                f.write_str("device vendor/product identity is unverified or wrong; writes refused")
            }
            Self::DeviceIdentityChanged => {
                f.write_str("transport device identity changed after session open; writes refused")
            }
            Self::WriteStateUnknown { block, record } => write!(
                f,
                "write state for block {block} record 0x{record:02X} is unknown; explicit \
                 readback recovery required before further writes"
            ),
            Self::SessionMismatch { detail } => write!(f, "plan/session mismatch: {detail}"),
            Self::WrongPlanKind { expected, actual } => {
                write!(f, "wrong plan kind: {expected} plan required, got {actual}")
            }
            Self::UnsupportedMutation(error) => write!(f, "unsupported mutation: {error}"),
            Self::Request(error) => write!(f, "request construction failed: {error}"),
            Self::Protocol(error) => write!(f, "protocol encoding failed: {error}"),
            Self::PreconditionReadFailed { source } => {
                write!(f, "precondition re-read failed before send: {source}")
            }
            Self::StalePlan {
                block,
                record,
                expected_block,
                actual_block,
            } => write!(
                f,
                "stale plan: block {block} record 0x{record:02X} predecessor changed \
                 (expected {expected_block_len} bytes, live {actual_block_len} bytes)",
                expected_block_len = expected_block.len(),
                actual_block_len = actual_block.len(),
            ),
            Self::WriteUnknownAfterTimeout {
                stage,
                flags,
                cause,
            } => write!(
                f,
                "write unknown after timeout/ambiguous {} failure (ack={}, readback={}): {cause}",
                stage.as_str(),
                flags.ack_received,
                flags.readback_matches
            ),
            Self::AckRejected { flags, protocol } => write!(
                f,
                "ACK rejected (ack={}, readback={}): {protocol}",
                flags.ack_received, flags.readback_matches
            ),
            Self::ReadbackFailed { flags, source } => write!(
                f,
                "write ACK received but readback failed (ack={}, readback={}): {source}",
                flags.ack_received, flags.readback_matches
            ),
            Self::ReadbackMismatch {
                flags,
                block,
                record,
                diff,
                ..
            } => write!(
                f,
                "readback mismatch for block {block} record 0x{record:02X} \
                 (ack={}, readback={}, {} byte diffs)",
                flags.ack_received,
                flags.readback_matches,
                diff.len()
            ),
        }
    }
}

impl std::error::Error for ApplyError {}
