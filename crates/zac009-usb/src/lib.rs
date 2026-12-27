//! Offline USB HID adapter boundary for ZAC-009 control transports.
//!
//! This crate defines the report-level boundary between `zac009-core`'s
//! synchronous [`zac009_transport::Transport`] contract and a future desktop
//! USB HID backend (hidapi candidate). It performs **no** hardware, HID, USB,
//! UART, `/dev`, sysfs or OS device-api access in this offline phase. Tests
//! inject an in-memory mock backend; the only production backend shipped here
//! is [`NoNativeBackend`], which returns a structured
//! [`HidError::Unsupported`] with an actionable note.
//!
//! # Contract
//!
//! * One [`zac009_transport::Transport::send`] call writes exactly one
//!   64-byte HID report payload; one `receive` call returns exactly one
//!   64-byte report. `zac009-core` owns frame encoding/reassembly.
//! * Default expected identity is VID `0x0483`, PID `0x5750`, interface `0`,
//!   64-byte report payloads and **no report-ID byte**, matching the Python
//!   reference (`python-zac009/zac009/hidraw.py`) and static evidence.
//! * The report-ID convention and OS-level report-size/report-descriptor
//!   details are **UNVERIFIED against a live device** in this phase. Hardware
//!   gate H1 (separate owner approval) must verify them before any real-device
//!   access; see `docs/architecture/phase-2-usb-adapter.md`.
//! * Construction, enumeration and validation never open, write, reset, save,
//!   select a mode or probe a device.
//! * Single I/O owner: all operations take `&mut self`; transport close rejects
//!   further I/O; no retry loop exists; a failed send latches a write-faulted
//!   state because delivery is unknown.
//! * `IS_SIMULATED` is `false` and [`HidTransport::is_simulated`] is always
//!   `false`: this adapter never claims to be simulated, and mock backends are
//!   test-only.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::struct_excessive_bools
)]

mod backend;
mod config;
mod error;
mod transport;

#[cfg(feature = "hidapi")]
pub mod hidapi_placeholder;

pub use backend::{
    HidBackend, HidIo, NATIVE_BACKEND_NOTE, NoNativeBackend, UnsupportedBackend, UnsupportedHidIo,
};
pub use config::{
    DEFAULT_INTERFACE_NUMBER, DEFAULT_PRODUCT_ID, DEFAULT_REPORT_SIZE, DEFAULT_VENDOR_ID,
    ExpectedUsbConfig, HidDeviceInfo, ReportIdMode,
};
pub use error::HidError;
pub use transport::{
    HidTransport, IS_SIMULATED, TRANSPORT_KIND, TransportKind, enumerate_matching,
    select_unique_device,
};
