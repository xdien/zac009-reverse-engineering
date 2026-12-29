//! Report-level USB HID transport implementing [`zac009_transport::Transport`].
//!
//! One transport message is exactly one 64-byte HID report payload (no
//! report-ID byte by default; see [`crate::ReportIdMode`], **unverified**
//! until hardware gate H1). The adapter is report-level like the Python
//! reference `ReadOnlyClient` boundary and the pure-Rust simulator transport:
//! `zac009-core` owns frame encoding/reassembly, while this crate owns report
//! sizing, device identity validation, structured errors and single-owner
//! lifecycle.
//!
//! Safety properties:
//!
//! * Construction, enumeration-only helpers and configuration perform no
//!   device open, write, reset, save, mode selection or probing.
//! * [`HidTransport::open`] validates the expected VID/PID/interface/report
//!   size *before* calling [`HidBackend::open`].
//! * All I/O takes `&mut self`; there is one owning handle and no retry loop.
//! * A failed/timed-out send latches the handle as write-faulted because
//!   delivery state is unknown; callers must close and reopen, never retry
//!   blindly.
//! * Close rejects all further I/O.
//! * `is_simulated()` is always `false` and the transport kind is explicitly
//!   [`TransportKind::UsbHid`]; mock backends live only in tests and the
//!   simulator crate is a distinct transport.

use std::time::Duration;

use zac009_protocol::HID_REPORT_SIZE;
use zac009_transport::{ConnectionState, DeviceIdentity, Transport, TransportError};

use crate::backend::{HidBackend, HidIo};
use crate::config::{ExpectedUsbConfig, HidDeviceInfo, ReportIdMode};
use crate::error::HidError;

/// Explicit discriminator: this adapter never represents a simulated device.
pub const IS_SIMULATED: bool = false;
/// Stable transport kind marker for diagnostics/UI discrimination.
pub const TRANSPORT_KIND: TransportKind = TransportKind::UsbHid;

/// Concrete transport kind marker (distinct from the simulator transport).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    /// Real USB HID control path via an injected backend.
    UsbHid,
}

impl TransportKind {
    /// Whether this transport kind is simulated (always `false`).
    #[must_use]
    pub const fn is_simulated(self) -> bool {
        false
    }

    /// Stable lower-case label for logs/diagnostics.
    #[must_use]
    pub const fn label(self) -> &'static str {
        "usb-hid"
    }
}

/// Filter enumerated devices to the expected control path without opening
/// anything.
///
/// The backend is called exactly once; no open/write/read/close occurs.
///
/// # Errors
///
/// Returns [`HidError::InvalidConfiguration`] before touching the backend when
/// the expected configuration is invalid, or any error from
/// [`HidBackend::enumerate`].
pub fn enumerate_matching<B: HidBackend + ?Sized>(
    backend: &mut B,
    config: &ExpectedUsbConfig,
) -> Result<Vec<HidDeviceInfo>, HidError> {
    config.validate()?;
    let devices = backend.enumerate()?;
    Ok(devices
        .into_iter()
        .filter(|info| config.matches(info))
        .collect())
}

/// Require exactly one device from a list of matching devices.
///
/// # Errors
///
/// Returns [`HidError::NoMatchingDevice`] for an empty list or
/// [`HidError::MultipleMatchingDevices`] when the operator must disambiguate
/// explicitly.
pub fn select_unique_device(matched: Vec<HidDeviceInfo>) -> Result<HidDeviceInfo, HidError> {
    match matched.len() {
        0 => Err(HidError::NoMatchingDevice),
        1 => matched.into_iter().next().ok_or(HidError::NoMatchingDevice),
        count => Err(HidError::MultipleMatchingDevices { count }),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lifecycle {
    /// Constructed, no device opened, zero I/O performed.
    Unopened,
    /// Device handle open and usable.
    Open,
    /// A send failed after it may have reached the device; no further I/O.
    WriteFaulted,
    /// Backend reported disconnect/unavailability.
    Disconnected,
    /// Closed explicitly; no further I/O.
    Closed,
}

/// Single-owner report-level USB HID transport.
///
/// Generic over an injectable [`HidBackend`] so offline tests can use an
/// in-memory mock. On Linux the production backend is
/// [`crate::linux_hidraw::LinuxHidrawBackend`]; [`crate::NoNativeBackend`]
/// remains the fail-closed offline placeholder.
#[derive(Debug)]
pub struct HidTransport<B: HidBackend> {
    backend: B,
    config: ExpectedUsbConfig,
    io: Option<B::Io>,
    info: Option<HidDeviceInfo>,
    identity: DeviceIdentity,
    lifecycle: Lifecycle,
}

impl<B: HidBackend> HidTransport<B> {
    /// Construct an unopened adapter. Performs zero backend calls and zero I/O.
    #[must_use]
    pub fn unopened(backend: B, config: ExpectedUsbConfig) -> Self {
        Self {
            backend,
            config,
            io: None,
            info: None,
            identity: DeviceIdentity::unknown(),
            lifecycle: Lifecycle::Unopened,
        }
    }

    /// Explicitly open a specific device after validating expected identity,
    /// interface and report size.
    ///
    /// Validation happens before [`HidBackend::open`]; a mismatch returns a
    /// structured error without calling the backend. No enumeration, write,
    /// reset, mode selection, save or probe occurs.
    ///
    /// # Errors
    ///
    /// Returns a structured [`HidError`] for invalid configuration, identity/
    /// interface/report-size mismatches, or a backend open failure.
    pub fn open(
        backend: B,
        info: HidDeviceInfo,
        config: ExpectedUsbConfig,
    ) -> Result<Self, HidError> {
        let mut transport = Self::unopened(backend, config);
        transport.open_selected(&info)?;
        transport.info = Some(info);
        Ok(transport)
    }

    /// Explicitly open a device on an already-constructed unopened adapter.
    ///
    /// # Errors
    ///
    /// Returns [`HidError::Closed`] after close, [`HidError::InvalidConfiguration`]
    /// if a handle is already open, or the validation/backend errors described
    /// for [`Self::open`].
    pub fn open_selected(&mut self, info: &HidDeviceInfo) -> Result<(), HidError> {
        if self.lifecycle == Lifecycle::Closed {
            return Err(HidError::Closed);
        }
        if self.io.is_some() {
            return Err(HidError::InvalidConfiguration(
                "HID transport is already open; single-owner adapter cannot open a second handle"
                    .to_owned(),
            ));
        }
        self.config.validate()?;
        self.config.validate_device(info)?;

        let mut io = self.backend.open(info, &self.config)?;
        if let Err(error) = self.config.validate_device(io.info()) {
            let _ = io.close();
            return Err(error);
        }

        self.identity = DeviceIdentity {
            vendor_id: Some(info.vendor_id),
            product_id: Some(info.product_id),
            serial: info.serial_number.clone(),
            // Firmware is unknown until higher-layer version read (A2/09/04).
            firmware: None,
        };
        self.info = Some(info.clone());
        self.io = Some(io);
        self.lifecycle = Lifecycle::Open;
        Ok(())
    }

    /// Enumerate matching devices and open the unique one.
    ///
    /// Enumeration is explicit, called exactly once. No device is chosen when
    /// zero or multiple devices match.
    ///
    /// # Errors
    ///
    /// Returns structured enumeration, uniqueness, validation or open errors.
    pub fn open_matching(mut backend: B, config: ExpectedUsbConfig) -> Result<Self, HidError> {
        config.validate()?;
        let matched = enumerate_matching(&mut backend, &config)?;
        let info = select_unique_device(matched)?;
        Self::open(backend, info, config)
    }

    /// Enumerate matching devices without opening (delegates to
    /// [`enumerate_matching`]).
    ///
    /// # Errors
    ///
    /// Returns invalid-configuration or backend enumeration errors.
    pub fn enumerate_matching(
        backend: &mut B,
        config: &ExpectedUsbConfig,
    ) -> Result<Vec<HidDeviceInfo>, HidError> {
        enumerate_matching(backend, config)
    }

    /// Expected control-path configuration.
    #[must_use]
    pub const fn config(&self) -> &ExpectedUsbConfig {
        &self.config
    }

    /// Metadata for the selected device, if opened/selected.
    #[must_use]
    pub const fn device_info(&self) -> Option<&HidDeviceInfo> {
        self.info.as_ref()
    }

    /// Whether [`Transport::close`] has been called.
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        matches!(self.lifecycle, Lifecycle::Closed)
    }

    /// Whether a send failed after delivery state became unknown.
    #[must_use]
    pub const fn is_write_faulted(&self) -> bool {
        matches!(self.lifecycle, Lifecycle::WriteFaulted)
    }

    /// Explicit discriminator: always `false` for this real-device adapter.
    #[must_use]
    pub const fn is_simulated(&self) -> bool {
        IS_SIMULATED
    }

    /// Stable transport kind marker.
    #[must_use]
    pub const fn transport_kind(&self) -> TransportKind {
        TRANSPORT_KIND
    }

    /// Record firmware metadata after a higher layer verifies the version
    /// reply (`A2/09/04`).
    ///
    /// This adapter never parses protocol frames and never fills firmware
    /// automatically; `identity().firmware` stays `None` until this explicit
    /// call (or stays `None` at the transport boundary, with the verified
    /// version tracked by `zac009-core`'s `Session`). Callers must not change
    /// identity after opening a `Session`, which compares live identity.
    pub fn record_firmware_version(&mut self, firmware: impl Into<String>) {
        self.identity.firmware = Some(firmware.into());
    }

    fn ensure_usable(&self) -> Result<(), HidError> {
        match self.lifecycle {
            Lifecycle::Unopened | Lifecycle::Disconnected => Err(HidError::Disconnected),
            Lifecycle::Open => {
                let io = self.io.as_ref().ok_or(HidError::Disconnected)?;
                if io.state() == ConnectionState::Disconnected {
                    Err(HidError::Disconnected)
                } else {
                    Ok(())
                }
            }
            Lifecycle::WriteFaulted => Err(HidError::Io(
                "transport write state is unknown after a failed send; close and reopen instead of retrying"
                    .to_owned(),
            )),
            Lifecycle::Closed => Err(HidError::Closed),
        }
    }

    fn report_id_label(&self) -> &'static str {
        match self.config.report_id {
            ReportIdMode::None => "none",
            ReportIdMode::Explicit(_) => "explicit",
        }
    }
}

impl<B: HidBackend> Transport for HidTransport<B> {
    fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    fn state(&self) -> ConnectionState {
        match self.lifecycle {
            Lifecycle::Open => self
                .io
                .as_ref()
                .map_or(ConnectionState::Disconnected, HidIo::state),
            Lifecycle::Unopened
            | Lifecycle::WriteFaulted
            | Lifecycle::Disconnected
            | Lifecycle::Closed => ConnectionState::Disconnected,
        }
    }

    fn send(&mut self, message: &[u8], timeout: Duration) -> Result<(), TransportError> {
        self.ensure_usable()
            .map_err(|error| error.to_transport_error())?;
        let expected = HID_REPORT_SIZE;
        if message.len() != expected {
            return Err(TransportError::Protocol(format!(
                "HID transport expects one {expected}-byte report (report-ID mode: {}), got {} bytes",
                self.report_id_label(),
                message.len()
            )));
        }
        let result = {
            let io = self.io.as_mut().ok_or(TransportError::Disconnected)?;
            io.write_report(message, timeout)
        };
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                match error {
                    HidError::Disconnected | HidError::Closed => {
                        self.lifecycle = Lifecycle::Disconnected;
                    }
                    HidError::Timeout | HidError::Io(_) => {
                        // Delivery state is unknown; never retry. Latch until
                        // the single owner closes the transport.
                        self.lifecycle = Lifecycle::WriteFaulted;
                    }
                    HidError::ReportSize { .. }
                    | HidError::Protocol(_)
                    | HidError::Unsupported(_)
                    | HidError::InvalidConfiguration(_)
                    | HidError::EnumerateFailed(_)
                    | HidError::OpenFailed { .. }
                    | HidError::AccessDenied { .. }
                    | HidError::UnexpectedVendorId { .. }
                    | HidError::UnexpectedProductId { .. }
                    | HidError::UnexpectedInterface { .. }
                    | HidError::UnexpectedReportSize { .. }
                    | HidError::NoMatchingDevice
                    | HidError::MultipleMatchingDevices { .. } => {}
                }
                Err(error.to_transport_error())
            }
        }
    }

    fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        self.ensure_usable()
            .map_err(|error| error.to_transport_error())?;
        let expected = HID_REPORT_SIZE;
        let result = {
            let io = self.io.as_mut().ok_or(TransportError::Disconnected)?;
            io.read_report(timeout)
        };
        match result {
            Ok(report) => {
                if report.len() != expected {
                    return Err(HidError::ReportSize {
                        expected,
                        actual: report.len(),
                    }
                    .to_transport_error());
                }
                Ok(report)
            }
            Err(error) => {
                match error {
                    HidError::Disconnected | HidError::Closed => {
                        self.lifecycle = Lifecycle::Disconnected;
                    }
                    HidError::Timeout
                    | HidError::ReportSize { .. }
                    | HidError::Protocol(_)
                    | HidError::Unsupported(_)
                    | HidError::InvalidConfiguration(_)
                    | HidError::EnumerateFailed(_)
                    | HidError::OpenFailed { .. }
                    | HidError::AccessDenied { .. }
                    | HidError::UnexpectedVendorId { .. }
                    | HidError::UnexpectedProductId { .. }
                    | HidError::UnexpectedInterface { .. }
                    | HidError::UnexpectedReportSize { .. }
                    | HidError::NoMatchingDevice
                    | HidError::MultipleMatchingDevices { .. }
                    | HidError::Io(_) => {}
                }
                Err(error.to_transport_error())
            }
        }
    }

    fn close(&mut self) -> Result<(), TransportError> {
        if self.lifecycle == Lifecycle::Closed {
            return Ok(());
        }
        self.lifecycle = Lifecycle::Closed;
        let result = match self.io.as_mut() {
            Some(io) => io.close(),
            None => Ok(()),
        };
        self.io = None;
        self.info = None;
        result.map_err(|error| error.to_transport_error())
    }
}
