//! Pure domain field codecs, evidence metadata and RMW helpers for ZAC-009.
//!
//! This crate contains no I/O, no transport, no filesystem access and no
//! hardware commands. Decoders return raw values together with conservative
//! evidence metadata, and patchers perform read-modify-write over caller-owned
//! bytes while preserving unknown and unrelated bytes.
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

pub mod error;
pub mod evidence;
pub mod fields;
mod util;

pub use error::CoreError;
