//! Pure-Rust in-memory ZAC-009 protocol/state simulator and nominal PEQ model.
//!
//! This crate ports the observable semantics of
//! `python-zac009/zac009_sdk/mock_dsp.py` and
//! `python-zac009/zac009_sdk/peq_response.py` for offline development,
//! `zac009-core` session integration tests and a future headless CLI. It
//! performs **no** hardware, HID, USB, UART, network or device-file access.
//!
//! # Device state semantics
//!
//! [`SimulatorDevice`] models live and committed EEPROM copies of Bank04
//! (`10 x 296` bytes) and globals G0/G1/G2 (`3 x 8` bytes), diagnostic-only
//! Bank03 (`5 x 288` bytes), a Bank04 dirty mask and globals dirty flag,
//! fixture loading with manifest SHA-256 verification, a fault queue and a
//! deterministic protocol log.
//!
//! * Writes mutate live RAM only; committed EEPROM changes only through an
//!   explicit [`SimulatorDevice::flush_eeprom`] call.
//! * [`SimulatorDevice::reload_from_eeprom`] models a power cycle: unflushed
//!   live changes are discarded and live bytes reload committed EEPROM.
//! * An ACK, RAM readback, DSP audio effect and EEPROM persistence are
//!   distinct states. The simulator never claims DSP effect or verified
//!   persistence; `persisted_verified`/`dsp_effect_verified` remain false in
//!   `zac009-core`.
//! * Global writes model the observed G1 gate-byte serialization rule
//!   (`gate == 0` forces byte 0 to 0). This is modeled serialization from
//!   static analysis, not a DSP behavior proof.
//! * Invalid targets (wrong slot/selector/group/block/record, non-8-byte
//!   payloads, unsupported kinds) return a `0x52` error reply; firmware bugs
//!   are not reproduced. The raw protocol write dispatcher accepts Bank04
//!   records `0..=36` like the Python reference; this crate exposes no typed
//!   limiter/unknown-record controls. `zac009-core` write plans still enforce
//!   the conservative policy (r34..r36/limiter records are never writable
//!   through Core).
//!
//! # Transport boundary and faults
//!
//! [`SimulatorTransport`] implements [`zac009_transport::Transport`] with
//! identity `0483:5750`, firmware `MLPH-EV1.03`, serial marker
//! `ZAC009-SIMULATOR`, initial state [`zac009_transport::ConnectionState::Ready`]
//! and one 64-byte report per transport message. The Python reference is
//! report-level; here faults are applied honestly at the Rust frame/message
//! boundary:
//!
//! | Fault | Rust behavior |
//! |---|---|
//! | `nack` | Log fault, queue a `0x52` error reply without dispatching. |
//! | `timeout` | Log fault, no dispatch and no reply (pre-dispatch, like Python). |
//! | `disconnect` | Log fault, switch state to `Disconnected`, return [`zac009_transport::TransportError::Disconnected`]. |
//! | `bad_checksum` | Dispatch, then flip the checksum byte of the first reply report (Python `_flip_xor`). |
//! | `bad_echo` | Dispatch, then flip report header byte 8 (Python `_flip_echo`). |
//! | `malformed_length` | Dispatch, then rewrite first-report payload length to `0x00FF`. |
//! | `corrupt_read` | On query frames, XOR one reply payload byte (`offset` default 0, `xor` default `0xFF`) and re-encode. |
//! | `drop_report` | Dispatch, then drop the last reply report (a single-report reply becomes a timeout). |
//!
//! Parameters `target` (`read`/`write`), `after_write` and `skip` follow
//! Python `_pop_fault_for` ordering. For `A1` writes, `bad_checksum`,
//! `bad_echo`, `malformed_length` and `drop_report` dispatch first (live state
//! mutates) and then corrupt/drop the ACK; `corrupt_read` with `after_write`
//! and read target corrupts a post-write readback. These exercise
//! `WriteUnknownAfterTimeout`, `AckRejected` and `ReadbackMismatch` without
//! blind retries.
//!
//! Honest differences from the Python reference:
//! * A non-64-byte or undecodable host report makes [`Transport::send`] return
//!   [`zac009_transport::TransportError::Protocol`] after logging `wire_tx`
//!   (and `error` for decode failure); Python `MockTransport` silently drops
//!   such a report and the caller later times out.
//! * Log entries omit the wall-clock `ts` field so JSONL output is
//!   deterministic.
//! * The Rust crate exposes [`SimulatorDevice`]/[`SimulatorTransport`] for
//!   `zac009-core` `Session`; it does not duplicate the Python high-level
//!   `Client`/`DspTransport` facade or the Unicorn MCU harness.
//!
//! # Nominal PEQ response
//!
//! [`peq_response`] ports the RBJ peaking-biquad nominal prediction model with
//! explicit `nominal-unmeasured`/`INFERRED_NOMINAL_MODEL` labels. It is not a
//! calibrated hardware measurement.

#![forbid(unsafe_code)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::similar_names,
    clippy::must_use_candidate,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]

pub mod device;
pub mod error;
pub mod fault;
pub mod fixture;
pub mod log;
pub mod peq_response;
pub mod sha256;
pub mod transport;

pub use device::{
    APP_VERSION_BYTES, APP_VERSION_STR, BANK03_BLOCK_SIZE, BANK03_BLOCKS, BANK03_TOTAL_SIZE,
    BANK04_BLOCK_SIZE, BANK04_BLOCKS, BANK04_TOTAL_SIZE, DEFAULT_GLOBALS, FlushReport, GLOBAL_SIZE,
    GLOBALS_SIZE, RECORD_SIZE, RECORDS_PER_BLOCK, SimulatorDevice, frame_hex,
};
pub use error::SimulatorError;
pub use fault::{Fault, FaultKind, FaultParams, FaultTarget};
pub use fixture::{FixtureData, FixtureKind, FixtureMetadata};
pub use log::{LogDirection, LogEntry, hex_lower};
pub use peq_response::{
    Bandwidth, DEFAULT_SAMPLE_RATE_HZ, NominalPeqBandResponse, NominalPeqResponse,
    PEQ_RESPONSE_ASSUMPTIONS, PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_LABEL, PEQ_RESPONSE_MODEL,
    PeqResponseError, bandwidth_oct_to_q, bandwidth_raw_to_oct, nominal_peq_band_response_db,
    nominal_peq_response_db, nominal_peq_response_delta_db, peq_band_response_db,
    peq_band_response_delta_db, peq_response_db, peq_response_delta_db,
};
pub use sha256::{sha256, sha256_hex};
pub use transport::{
    IS_SIMULATOR, SIMULATOR_FIRMWARE, SIMULATOR_PRODUCT_ID, SIMULATOR_SERIAL, SIMULATOR_VENDOR_ID,
    SimulatorTransport, SimulatorTransportConfig,
};
