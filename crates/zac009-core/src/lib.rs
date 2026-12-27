//! Pure domain field codecs, evidence metadata, session safety and RMW
//! helpers for ZAC-009.
//!
//! The crate contains no hardware, HID, USB, UART or filesystem access. The
//! session layer communicates only through the abstract bounded-message
//! `zac009_transport::Transport` trait, so it can be exercised offline with a
//! scripted in-memory transport. Decoders return raw values together with
//! conservative evidence metadata, and patchers perform read-modify-write over
//! caller-owned bytes while preserving unknown and unrelated bytes.
//!
//! Evidence classes follow ADR-0003. A field marked `UNKNOWN` is exposed only
//! as preserved raw bytes and is never presented as a writable control.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]

pub mod channel;
pub mod error;
pub mod evidence;
pub mod fields;
pub mod plan;
pub mod safety;
pub mod session;
mod sha256;
pub mod snapshot;
mod util;

pub use channel::{ChannelId, normalize_lanes};
pub use error::CoreError;
pub use plan::{
    ApplyConfirmation, ApplyError, ApplyFailureCause, ApplyOutcome, ApplyStage, ByteDiff,
    PlanError, PlanId, PlanKind, ReadbackDiff, VerificationFlags, WritePlan,
};
pub use safety::{
    LIMITER_CONTROLS_WRITABLE, MutationAssessment, MutationError, WriteRisk,
    validate_record_mutation,
};
pub use session::{
    BlockRead, EXPECTED_USB_PRODUCT_ID, EXPECTED_USB_VENDOR_ID, GlobalData, RecordRead,
    RestoreBlockStatus, Session, SessionConfig, SessionError, SessionId, SessionIdentity,
    WritePolicy, WriteRecoveryState,
};
pub use snapshot::{
    BLOCK_SNAPSHOT_MAGIC, BlockSnapshot, DEVICE_SNAPSHOT_MAGIC, DeviceSnapshot,
    SNAPSHOT_FORMAT_VERSION, SnapshotError,
};
