//! Headless formal H1 real-device capture (owner-authorized, read-only).
//!
//! This module is the reusable core behind the `zac_h1_real_capture`
//! binary and the `--real` mode of `zac_h1_export`. It:
//!
//! * enumerates Linux hidraw and requires exactly one `0483:5750`
//!   device before opening anything (no fallback, no guessing);
//! * opens the device through the same verified
//!   [`zac009_usb::HidTransport`] + `MLPH-EV1.03` firmware gate the Q0/Q1
//!   bridge uses, under [`WritePolicy::ReadOnly`];
//! * wraps the transport in [`AuditedTransport`] so every outgoing frame
//!   is classified before forwarding and any non-`A2` (write-kind `A1`)
//!   frame is refused and fails the capture closed;
//! * exports the exact verified 15 blocks (group `0x03` x5, group `0x04`
//!   x10, slot 0) through the unchanged `zac009-h1-export-v1` schema.
//!
//! Nothing here is invoked by the GUI bridge or by default CLI runs:
//! real capture happens only when the operator explicitly selects it.
//! Offline tests inject mock transports/enumeration through
//! [`run_capture_with`] and [`enumerate_unique_with`]; no test opens
//! `/dev/hidraw*`.

use serde_json::{Value, json};
use zac009_core::session::{Session, SessionConfig, WritePolicy};
use zac009_protocol::BankGroup;
use zac009_transport::Transport;
use zac009_usb::{ExpectedUsbConfig, HidDeviceInfo, HidError, HidTransport};

#[cfg(target_os = "linux")]
use zac009_usb::LinuxHidrawBackend;

use crate::EXPECTED_FIRMWARE;
use crate::export01;
use crate::h1_audit::{AuditedTransport, OutboundAudit};

/// Source label recorded in real-mode export documents (matches the
/// bridge's real-connect label for cross-tool comparability).
pub const REAL_SOURCE_LABEL: &str = "linux hidraw (real device, unverified until H1)";
/// Mode label recorded in real-mode export documents.
pub const REAL_MODE_LABEL: &str = "real";

fn bare_node(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// Outcome of one formal H1 capture run.
#[derive(Debug, Clone)]
pub struct CaptureOutcome {
    /// H1 export document (`zac009-h1-export-v1` schema, unchanged).
    pub export: Value,
    /// Companion outbound-frame audit document.
    pub audit: Value,
    /// Number of forwarded `A2` query frames.
    pub frames_query_a2: u64,
    /// Number of `A1` write frames attempted (must be 0 for success).
    pub frames_write_a1: u64,
    /// Number of reports refused by the audit layer.
    pub reports_refused: u64,
}

impl CaptureOutcome {
    /// Clean success: export complete, audit passed, zero `A1`.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.frames_write_a1 == 0 && self.reports_refused == 0
    }
}

/// Enumerate exactly one matching `0483:5750` device or fail clearly.
///
/// Generic over the backend so offline tests inject an in-memory mock;
/// the production path uses [`LinuxHidrawBackend`] (sysfs enumeration
/// only — nothing is opened here).
///
/// # Errors
///
/// Returns a [`HidError`] for enumeration failure, no matching device, or
/// multiple matching devices (no automatic choice is ever made).
pub fn enumerate_unique_with<B>(
    backend: &mut B,
    config: &ExpectedUsbConfig,
) -> Result<HidDeviceInfo, HidError>
where
    B: zac009_usb::HidBackend + ?Sized,
{
    let matched = zac009_usb::enumerate_matching(backend, config)?;
    zac009_usb::select_unique_device(matched)
}

/// Enumerate the unique real device on Linux (production path).
///
/// # Errors
///
/// Same failures as [`enumerate_unique_with`]; also returns
/// [`HidError::Unsupported`] off Linux.
#[cfg(target_os = "linux")]
pub fn enumerate_unique_real() -> Result<HidDeviceInfo, HidError> {
    enumerate_unique_with(
        &mut LinuxHidrawBackend::new(),
        &ExpectedUsbConfig::default(),
    )
}

/// Enumerate the unique real device on non-Linux platforms.
///
/// # Errors
///
/// Always [`HidError::Unsupported`]: the real path has no native backend.
#[cfg(not(target_os = "linux"))]
pub fn enumerate_unique_real() -> Result<HidDeviceInfo, HidError> {
    Err(HidError::Unsupported(
        "real H1 capture requires the Linux hidraw backend".to_owned(),
    ))
}

/// Run one formal H1 capture over a caller-supplied transport factory.
///
/// `make_transport` receives the uniquely enumerated device info and
/// returns the transport to capture through (production:
/// [`HidTransport`] over Linux hidraw; tests: recording/failing mocks).
/// The transport is wrapped in [`AuditedTransport`] before any session
/// I/O; the session runs under [`WritePolicy::ReadOnly`] and must verify
/// firmware `MLPH-EV1.03` before blocks are read.
///
/// A refused non-`A2` frame fails the session read path; the export then
/// carries the explicit `failed`/`partial` rows, the audit summary shows
/// the refusal, and [`CaptureOutcome::passed`] is `false` — fail closed.
///
/// # Errors
///
/// Returns a fatal error string when enumeration, open, or the firmware
/// gate fails before a coherent export can be attempted. Partial block
/// failures are **not** fatal here: they are rows in the export document
/// (matching `read_verified_export` semantics) and the caller decides the
/// exit code from `complete`/`passed`.
pub fn run_capture_with<F, T>(
    info: &HidDeviceInfo,
    make_transport: F,
    audit: OutboundAudit,
) -> Result<CaptureOutcome, String>
where
    F: FnOnce(HidDeviceInfo) -> Result<T, HidError>,
    T: Transport + Send + 'static,
{
    let transport = make_transport(info.clone()).map_err(|e| {
        format!(
            "real H1 capture: failed to open {}: {e}",
            bare_node(&info.path)
        )
    })?;
    let audited = AuditedTransport::with_audit(transport, audit.clone());

    let session_config = SessionConfig::default()
        .with_write_policy(WritePolicy::ReadOnly)
        .read_only();
    let mut session = Session::open(audited, session_config)
        .map_err(|e| format!("real H1 capture: session/firmware gate failed: {e}"))?;

    // Re-verify explicitly (same double-check the bridge performs): the
    // version reply must be exactly MLPH-EV1.03 before any block read.
    match session.read_version() {
        Ok(bytes) => {
            let version = String::from_utf8_lossy(&bytes).into_owned();
            if version != EXPECTED_FIRMWARE || !session.is_verified() {
                let _ = session.close();
                return Err(format!(
                    "real H1 capture: unsupported firmware: expected {EXPECTED_FIRMWARE}, got {version}"
                ));
            }
        }
        Err(error) => {
            let _ = session.close();
            return Err(format!(
                "real H1 capture: firmware verification failed: {error}"
            ));
        }
    }

    let started = crate::now_unix_ms();
    let (blocks, channels, complete, version_status, version_ascii) =
        export01::read_verified_export(
            &mut session,
            EXPECTED_FIRMWARE,
            REAL_MODE_LABEL,
            REAL_SOURCE_LABEL,
            1,
            started,
            &|channel, bytes| crate::decode_channel(channel, bytes).json,
        );
    let export = export01::export_document(
        REAL_MODE_LABEL,
        false,
        REAL_SOURCE_LABEL,
        Some(EXPECTED_FIRMWARE),
        1,
        started,
        crate::now_unix_ms(),
        blocks,
        channels,
        complete,
        version_status,
        &version_ascii,
    );
    let _ = session.close();

    let node = bare_node(&info.path);
    let source = format!(
        "{REAL_SOURCE_LABEL}; device 0483:5750 interface {} node {node}",
        info.interface_number
    );
    let audit_doc = audit.to_json(REAL_MODE_LABEL, &source, Some(EXPECTED_FIRMWARE));
    let frames_query_a2 = audit_doc["counts"]["frames_query_a2"].as_u64().unwrap_or(0);
    let frames_write_a1 = audit_doc["counts"]["frames_write_a1"].as_u64().unwrap_or(0);
    let reports_refused = audit_doc["counts"]["reports_refused"].as_u64().unwrap_or(0);
    Ok(CaptureOutcome {
        export,
        audit: audit_doc,
        frames_query_a2,
        frames_write_a1,
        reports_refused,
    })
}

/// Run the production formal H1 capture: enumerate unique `0483:5750`,
/// open Linux hidraw, verify firmware, export the verified 15 blocks
/// under the outbound audit.
///
/// # Errors
///
/// Clear fatal error (nonzero CLI exit) when no unique device exists,
/// the open is denied, or the firmware gate fails. Never falls back to
/// the simulator.
#[cfg(target_os = "linux")]
pub fn run_capture_real() -> Result<CaptureOutcome, String> {
    let info = enumerate_unique_real()
        .map_err(|e| format!("real H1 capture: device enumeration/selection failed: {e}"))?;
    let config = ExpectedUsbConfig::default();
    run_capture_with(
        &info,
        move |device: HidDeviceInfo| HidTransport::open(LinuxHidrawBackend::new(), device, config),
        OutboundAudit::new(),
    )
}

/// Non-Linux builds have no hidraw backend: fail closed, never simulate.
///
/// # Errors
///
/// Always an error string on non-Linux targets.
#[cfg(not(target_os = "linux"))]
pub fn run_capture_real() -> Result<CaptureOutcome, String> {
    Err(
        "real H1 capture: unsupported platform: requires the Linux hidraw backend \
         (refusing to fall back to simulator)"
            .to_owned(),
    )
}

/// Human-readable device summary for CLI diagnostics (bare node name only).
#[must_use]
pub fn device_summary(info: &HidDeviceInfo) -> Value {
    json!({
        "vid_pid": format!("{:04x}:{:04x}", info.vendor_id, info.product_id),
        "interface": info.interface_number,
        "node": bare_node(&info.path),
        "report_size": info.report_size,
        "serial": info.serial_number,
    })
}

/// Bank group wire byte for a spec group (helper for runbook/tests).
#[must_use]
pub const fn group_wire_byte(group: BankGroup) -> u8 {
    group.wire_byte()
}
