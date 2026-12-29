//! USB HID adapter boundary for ZAC-009 control transports.
//!
//! This crate defines the report-level boundary between `zac009-core`'s
//! synchronous [`zac009_transport::Transport`] contract and platform HID
//! backends. On Linux the production backend is
//! [`LinuxHidrawBackend`](linux_hidraw::LinuxHidrawBackend): read-only
//! sysfs/uevent enumeration of `/sys/class/hidraw/hidraw*` plus explicit
//! `O_RDWR|O_NONBLOCK|O_CLOEXEC|O_NOFOLLOW` opens of `/dev/hidrawN`, safe
//! `std` Rust only (no `unsafe`, no ioctl, no new dependencies). The offline
//! placeholder backend [`NoNativeBackend`] remains available and returns a
//! structured [`HidError::Unsupported`]. Tests inject in-memory mock backends
//! and pure parsers; no test in this crate opens a device node or reads real
//! sysfs.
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
#[cfg(target_os = "linux")]
pub mod linux_hidraw;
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
#[cfg(target_os = "linux")]
pub use linux_hidraw::{
    DEV_DIR, HIDRAW_SYS_CLASS, HIDRAW_WRITE_LEAD, HidrawUevent, LinuxHidrawBackend, LinuxHidrawIo,
    device_info_from_uevent, enumerate_hidraw_sysfs, parse_hex_u16, parse_interface_number,
    parse_uevent,
};
pub use transport::{
    HidTransport, IS_SIMULATED, TRANSPORT_KIND, TransportKind, enumerate_matching,
    select_unique_device,
};
