//! Expected control-path configuration and enumerated HID device metadata.

use zac009_protocol::HID_REPORT_SIZE;

use crate::error::HidError;

/// Default verified vendor ID (`0483` STMicroelectronics).
pub const DEFAULT_VENDOR_ID: u16 = 0x0483;
/// Default verified product ID (`5750` ZAC-009 control path).
pub const DEFAULT_PRODUCT_ID: u16 = 0x5750;
/// Default report payload size (`64` bytes, no report-ID byte on the wire).
pub const DEFAULT_REPORT_SIZE: usize = HID_REPORT_SIZE;
/// Default HID interface number observed in the Python reference (`00`).
pub const DEFAULT_INTERFACE_NUMBER: i32 = 0;

/// Report-ID convention expected on the USB HID wire.
///
/// **UNVERIFIED against a live device in this offline phase.** The Python
/// reference `zac009/hidraw.py` and the static evidence describe 64-byte
/// report payloads with **no report-ID byte**. Hardware gate H1 must confirm
/// this on the physical unit and across the chosen desktop HID backend (hidapi
/// has its own leading report-ID/zero-byte convention on write/read) before
/// any real-device access. Do not enable [`Self::Explicit`] without evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReportIdMode {
    /// No report ID byte on the wire; each report carries 64 payload bytes.
    ///
    /// This is the default matching the Python reference and static evidence,
    /// subject to H1 confirmation.
    #[default]
    None,
    /// An explicit single-byte report ID precedes the payload on the wire.
    ///
    /// Only for use when hardware evidence requires it; zero is rejected
    /// because HID report ID `0` means "unnumbered".
    Explicit(u8),
}

impl ReportIdMode {
    /// Whether no report-ID byte is expected.
    #[must_use]
    pub const fn is_none(self) -> bool {
        matches!(self, Self::None)
    }

    /// Explicit report ID when configured.
    #[must_use]
    pub const fn id(self) -> Option<u8> {
        match self {
            Self::None => None,
            Self::Explicit(id) => Some(id),
        }
    }

    /// Short label for diagnostics, explicitly marked as unverified.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "none (unverified; default per Python reference)",
            Self::Explicit(_) => "explicit report ID (requires H1 evidence)",
        }
    }
}

/// Expected USB control-path configuration used to filter and open devices.
///
/// Defaults match the documented ZAC-009 control path: VID `0483`, PID `5750`,
/// interface `0`, 64-byte reports and no report-ID byte. Construction performs
/// no I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedUsbConfig {
    /// Expected USB vendor ID.
    pub vendor_id: u16,
    /// Expected USB product ID.
    pub product_id: u16,
    /// Expected HID interface number; `None` disables interface filtering.
    pub interface_number: Option<i32>,
    /// Expected report payload size in bytes (must equal 64).
    pub report_size: usize,
    /// Expected wire report-ID convention (unverified; defaults to none).
    pub report_id: ReportIdMode,
}

impl Default for ExpectedUsbConfig {
    fn default() -> Self {
        Self {
            vendor_id: DEFAULT_VENDOR_ID,
            product_id: DEFAULT_PRODUCT_ID,
            interface_number: Some(DEFAULT_INTERFACE_NUMBER),
            report_size: DEFAULT_REPORT_SIZE,
            report_id: ReportIdMode::None,
        }
    }
}

impl ExpectedUsbConfig {
    /// Default ZAC-009 control-path configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Override the expected vendor/product IDs.
    #[must_use]
    pub const fn with_vendor_product(mut self, vendor_id: u16, product_id: u16) -> Self {
        self.vendor_id = vendor_id;
        self.product_id = product_id;
        self
    }

    /// Require a specific HID interface number.
    #[must_use]
    pub const fn with_interface_number(mut self, interface_number: i32) -> Self {
        self.interface_number = Some(interface_number);
        self
    }

    /// Disable interface filtering (not recommended; H1 must verify the
    /// interface on the real device).
    #[must_use]
    pub const fn without_interface_filter(mut self) -> Self {
        self.interface_number = None;
        self
    }

    /// Override the expected report payload size.
    ///
    /// Only 64-byte reports are accepted by [`Self::validate`] and the
    /// transport; this builder exists so callers/tests can express and reject
    /// a wrong value explicitly.
    #[must_use]
    pub const fn with_report_size(mut self, report_size: usize) -> Self {
        self.report_size = report_size;
        self
    }

    /// Explicitly opt in to a non-zero report-ID byte (requires H1 evidence).
    #[must_use]
    pub const fn with_report_id(mut self, report_id: u8) -> Self {
        self.report_id = ReportIdMode::Explicit(report_id);
        self
    }

    /// Explicitly select the default no-report-ID convention.
    #[must_use]
    pub const fn without_report_id(mut self) -> Self {
        self.report_id = ReportIdMode::None;
        self
    }

    /// Validate this configuration before any enumeration or open.
    ///
    /// # Errors
    ///
    /// Returns [`HidError::InvalidConfiguration`] when the report size is not
    /// the verified 64 bytes or an explicit report ID is zero.
    pub fn validate(&self) -> Result<(), HidError> {
        if self.report_size != HID_REPORT_SIZE {
            return Err(HidError::InvalidConfiguration(format!(
                "report_size must be {HID_REPORT_SIZE} bytes for the verified MLPH-EV1.03 control path, got {}",
                self.report_size
            )));
        }
        if self.report_id == ReportIdMode::Explicit(0) {
            return Err(HidError::InvalidConfiguration(
                "explicit report ID 0 is invalid; use ReportIdMode::None for the unverified no-report-ID convention"
                    .to_owned(),
            ));
        }
        Ok(())
    }

    /// Whether `info` matches all configured filters (no I/O).
    #[must_use]
    pub fn matches(&self, info: &HidDeviceInfo) -> bool {
        info.vendor_id == self.vendor_id
            && info.product_id == self.product_id
            && info.report_size == self.report_size
            && self
                .interface_number
                .is_none_or(|expected| info.interface_number == expected)
    }

    /// Validate an enumerated/opened device against this configuration with a
    /// structured error identifying the first mismatch.
    ///
    /// # Errors
    ///
    /// Returns the specific identity, interface or report-size mismatch, or an
    /// invalid-configuration error.
    pub fn validate_device(&self, info: &HidDeviceInfo) -> Result<(), HidError> {
        self.validate()?;
        if info.vendor_id != self.vendor_id {
            return Err(HidError::UnexpectedVendorId {
                expected: self.vendor_id,
                actual: info.vendor_id,
            });
        }
        if info.product_id != self.product_id {
            return Err(HidError::UnexpectedProductId {
                expected: self.product_id,
                actual: info.product_id,
            });
        }
        if let Some(expected) = self.interface_number {
            if info.interface_number != expected {
                return Err(HidError::UnexpectedInterface {
                    expected,
                    actual: info.interface_number,
                });
            }
        }
        if info.report_size != self.report_size {
            return Err(HidError::UnexpectedReportSize {
                expected: self.report_size,
                actual: info.report_size,
            });
        }
        Ok(())
    }
}

/// Metadata for one enumerated USB HID device.
///
/// `path` is an opaque backend string (hidapi-style path/name); the USB HID
/// adapter never interprets it as a filesystem path and never opens it
/// implicitly. `serial_number` and `usage_page` are optional because not all
/// platforms/backends expose them; H1 must verify which values are available
/// and stable on each target OS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidDeviceInfo {
    /// USB vendor ID.
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// HID interface number (`-1` when the backend cannot report it).
    pub interface_number: i32,
    /// Opaque backend path/name used only for explicit selection/diagnostics.
    pub path: String,
    /// HID report payload size in bytes (excluding any report-ID byte).
    pub report_size: usize,
    /// Optional USB serial string reported by the OS/backend.
    pub serial_number: Option<String>,
    /// Optional HID usage page reported by the OS/backend.
    pub usage_page: Option<u16>,
}

impl HidDeviceInfo {
    /// Construct device metadata with no optional serial or usage page.
    #[must_use]
    pub fn new(
        vendor_id: u16,
        product_id: u16,
        interface_number: i32,
        path: impl Into<String>,
        report_size: usize,
    ) -> Self {
        Self {
            vendor_id,
            product_id,
            interface_number,
            path: path.into(),
            report_size,
            serial_number: None,
            usage_page: None,
        }
    }

    /// Attach an optional serial string.
    #[must_use]
    pub fn with_serial(mut self, serial_number: impl Into<String>) -> Self {
        self.serial_number = Some(serial_number.into());
        self
    }

    /// Attach an optional usage page.
    #[must_use]
    pub const fn with_usage_page(mut self, usage_page: u16) -> Self {
        self.usage_page = Some(usage_page);
        self
    }

    /// Whether this device matches the expected control-path configuration.
    #[must_use]
    pub fn matches_expected(&self, config: &ExpectedUsbConfig) -> bool {
        config.matches(self)
    }
}
