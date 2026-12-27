//! Placeholder feature-gated future `hidapi` backend.
//!
//! Enabling the `hidapi` cargo feature compiles this module **without adding
//! any dependency** and without touching USB/HID/OS APIs. It only exists so
//! callers can wire an explicit backend type name while the real backend is
//! blocked on dependency availability, offline build constraints and hardware
//! gate H1 approval. Every operation returns [`crate::HidError::Unsupported`].

use crate::backend::{HidBackend, NATIVE_BACKEND_NOTE, UnsupportedHidIo};
use crate::config::{ExpectedUsbConfig, HidDeviceInfo};
use crate::error::HidError;

/// Placeholder for a future reviewed `hidapi`-based backend.
///
/// This type never opens devices, loads modules or calls OS APIs.
#[derive(Debug, Clone, Copy, Default)]
pub struct HidApiBackend;

impl HidApiBackend {
    /// Construct the placeholder backend.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Actionable note returned in every `Unsupported` error.
    #[must_use]
    pub const fn note() -> &'static str {
        NATIVE_BACKEND_NOTE
    }

    fn unsupported() -> HidError {
        HidError::Unsupported(format!("hidapi placeholder: {NATIVE_BACKEND_NOTE}"))
    }
}

impl HidBackend for HidApiBackend {
    type Io = UnsupportedHidIo;

    fn enumerate(&mut self) -> Result<Vec<HidDeviceInfo>, HidError> {
        Err(Self::unsupported())
    }

    fn open(
        &mut self,
        _info: &HidDeviceInfo,
        _config: &ExpectedUsbConfig,
    ) -> Result<Self::Io, HidError> {
        Err(Self::unsupported())
    }
}
