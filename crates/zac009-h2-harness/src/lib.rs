//! OFFLINE-ONLY harness for future H2 hardware-write validation.
//!
//! STATUS: **H2 `NOT_REQUESTED`. Real-device writes remain blocked.**
//!
//! This crate prepares — but does not execute — hardware write validation.
//! It runs exclusively against the in-memory
//! [`zac009_simulator::SimulatorTransport`] emulator:
//!
//! * The harness is parameterised over `SimulatorTransport` only. There is
//!   no generic-transport entry point and **no dependency on
//!   `zac009-usb`**; a real hidraw/USB transport cannot be substituted
//!   without adding a new, separately reviewed code path (which this crate
//!   deliberately does not provide). Nothing here opens `/dev/hidraw*`.
//! * Writes require an explicit, single-run, test-only arming token
//!   ([`HarnessArming`]). Without it the harness refuses to run
//!   (`BLOCKED`, zero `A1` frames). The token is a *test* arming concept
//!   only — it never implies owner authorization for real hardware.
//! * The shipped Qt bridge guard `E_H2_NOT_REQUESTED` in
//!   `zac009-qtbridge` is untouched; this crate only *asserts* it in tests.
//!
//! Per-parameter flow: baseline capture → single-field plan → explicit
//! arming → emulator apply (with `A1` frame accounting) → readback verify →
//! restore baseline → whole-block hash-identity verify → rollback on any
//! verification failure. Fault drills prove fail-closed behaviour with no
//! blind retry (core `Session` latches `WriteUnknownAfterTimeout` and the
//! harness recovers only via the explicit `recover_by_readback` path).
//!
//! ACK, RAM readback, measured audio effect and verified EEPROM
//! persistence are distinct states; only `ack_received` /
//! `ram_readback_matches` are ever recorded here, and
//! `dsp_effect_verified` / `persisted_verified` are always `false`.
//!
//! Runbook: `docs/architecture/q2-h2-write-validation-plan.md`.

#![forbid(unsafe_code)]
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

pub mod arming;
pub mod backup;
pub mod evidence;
pub mod matrix;
pub mod runner;

pub use arming::{ARM_TOKEN, HarnessArming};
pub use backup::{Backup, BackupBlock, BaselineBackup, capture_backup};
pub use evidence::{
    HarnessResult, ParameterEvidence, RunEvidence, TransportKindLabel, frame_counts,
};
pub use matrix::{EXCLUDED_PARAMETERS, ParameterCase, ParameterKind, VERIFIED_PARAMETER_MATRIX};
pub use runner::{
    FaultDrill, HarnessError, deterministic_device, run_offline_suite,
    run_offline_suite_with_arming, run_parameter_case,
};
