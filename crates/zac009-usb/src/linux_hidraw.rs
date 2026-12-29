//! Linux-native `hidraw` backend (safe `std` Rust, no `unsafe`, no ioctl).
//!
//! Enumeration is read-only: it scans `/sys/class/hidraw/hidraw*`, parses each
//! entry's `device/uevent`, and reads the USB interface/device sysfs strings
//! (`bInterfaceNumber`, `idVendor`, `idProduct`, `serial`). It never opens,
//! writes, resets or probes a device.
//!
//! The wire convention mirrors the hardware-gated Python reference
//! (`python-zac009/zac009/hidraw.py`): a report payload of 64 bytes is written
//! as one 65-byte hidraw write `0x00 || payload` and read back by requesting
//! 65 bytes and requiring exactly 64 payload bytes. That convention is
//! **UNVERIFIED against a live device until hardware gate H1**; this backend
//! makes no claim that the USB interface number, report-ID byte or OS
//! permissions behave that way on real hardware.
//!
//! Bounded blocking: Linux hidraw writes can block in-kernel despite
//! `O_NONBLOCK`, so a write runs on a scoped worker thread over a duplicated
//! file descriptor and the caller waits with a deadline. A timeout or failure
//! latches the handle faulted (`HidTransport` maps a failed send to its
//! write-faulted state; delivery is then unknown and nothing is retried).

#![forbid(unsafe_code)]

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use zac009_transport::ConnectionState;

use crate::backend::{HidBackend, HidIo};
use crate::config::{DEFAULT_REPORT_SIZE, ExpectedUsbConfig, HidDeviceInfo};
use crate::error::HidError;

/// Sysfs class directory scanned for hidraw nodes (read-only).
pub const HIDRAW_SYS_CLASS: &str = "/sys/class/hidraw";
/// Device node directory for the hidraw character devices.
pub const DEV_DIR: &str = "/dev";
/// hidraw write lead byte: Linux hidraw accepts `report_id || payload`; the
/// Python reference sends `0x00` (unnumbered) followed by the 64-byte payload.
pub const HIDRAW_WRITE_LEAD: u8 = 0x00;
/// Poll/sleep quantum for the nonblocking read deadline loop.
const READ_POLL_STEP: Duration = Duration::from_millis(2);

/// Parsed `device/uevent` content for one hidraw entry.
///
/// Pure data: produced by [`parse_uevent`] from uevent text and consumed by
/// [`device_info_from_uevent`]; parsing never touches the filesystem.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HidrawUevent {
    /// `HID_ID=0003:VVVVVVVV:PPPPPPPP` vendor/product words, when parseable.
    pub vendor_id: Option<u16>,
    /// Product word from `HID_ID` (see [`Self::vendor_id`]).
    pub product_id: Option<u16>,
    /// Kernel bus word from `HID_ID` (`0003` = USB).
    pub bus: Option<u16>,
    /// `HID_NAME` text (may be empty when absent).
    pub name: String,
    /// `HID_PHYS` path text (may be empty when absent).
    pub phys: String,
    /// `HID_UNIQ` serial-ish unique id text (may be empty when absent).
    pub uniq: String,
    /// Normalized raw `key=value` lines for diagnostics/tests.
    pub raw: Vec<(String, String)>,
}

/// Parse uevent text (`KEY=value` lines) into a [`HidrawUevent`].
///
/// Malformed lines without `=` are ignored; `HID_ID` is parsed as
/// `bus:vendor:product` hex words only when all three parse as `u16`. This is
/// a pure function over the supplied text.
#[must_use]
pub fn parse_uevent(text: &str) -> HidrawUevent {
    let mut parsed = HidrawUevent::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        parsed.raw.push((key.to_owned(), value.to_owned()));
        match key {
            "HID_ID" => {
                let mut parts = value.split(':');
                let bus = parts.next().and_then(|p| u16::from_str_radix(p, 16).ok());
                let vendor = parts.next().and_then(|p| u16::from_str_radix(p, 16).ok());
                let product = parts.next().and_then(|p| u16::from_str_radix(p, 16).ok());
                if parts.next().is_none() {
                    parsed.bus = bus;
                    parsed.vendor_id = vendor;
                    parsed.product_id = product;
                }
            }
            "HID_NAME" => value.clone_into(&mut parsed.name),
            "HID_PHYS" => value.clone_into(&mut parsed.phys),
            "HID_UNIQ" => value.clone_into(&mut parsed.uniq),
            _ => {}
        }
    }
    parsed
}

/// Parse a `bInterfaceNumber` sysfs value (`"00"`, `"01"`, ...) to `i32`.
///
/// Returns `-1` (the crate's unknown sentinel) for blank/non-numeric text.
#[must_use]
pub fn parse_interface_number(text: &str) -> i32 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return -1;
    }
    i32::from_str_radix(trimmed, 16).unwrap_or(-1)
}

/// Parse a `0x`-prefixed or bare hex sysfs word (`idVendor`/`idProduct`).
#[must_use]
pub fn parse_hex_u16(text: &str) -> Option<u16> {
    let trimmed = text.trim().strip_prefix("0x").unwrap_or(text.trim());
    u16::from_str_radix(trimmed, 16).ok()
}

/// Build [`HidDeviceInfo`] from a parsed uevent plus sysfs-derived fields.
///
/// `node_name` is the hidraw entry name (`hidrawN`); `interface_number` comes
/// from the USB interface sysfs entry (`-1` when unknown); `serial` is the USB
/// device serial when exposed, otherwise the uevent `HID_UNIQ` when non-empty.
/// Report size is the verified 64-byte payload (report-ID/double-check is H1).
#[must_use]
pub fn device_info_from_uevent(
    node_name: &str,
    uevent: &HidrawUevent,
    interface_number: i32,
    serial: Option<&str>,
) -> Option<HidDeviceInfo> {
    let vendor_id = uevent.vendor_id?;
    let product_id = uevent.product_id?;
    let chosen_serial = serial
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            let uniq = uevent.uniq.trim();
            (!uniq.is_empty()).then(|| uniq.to_owned())
        });
    let mut info = HidDeviceInfo::new(
        vendor_id,
        product_id,
        interface_number,
        format!("{DEV_DIR}/{node_name}"),
        DEFAULT_REPORT_SIZE,
    );
    if let Some(serial) = chosen_serial {
        info = info.with_serial(serial);
    }
    Some(info)
}

fn read_trimmed(path: &Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
}

fn is_hidraw_entry_name(name: &str) -> bool {
    name.strip_prefix("hidraw")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// Enumerate `/sys/class/hidraw/hidraw*` entries read-only via sysfs/uevent.
///
/// For each entry the USB parent chain is `device/../` (interface) and
/// `device/../../` (USB device), matching the Python reference topology:
/// `bInterfaceNumber` on the interface, `idVendor`/`idProduct`/`serial` on the
/// USB device. Vendor/product prefer `HID_ID` from uevent and fall back to the
/// sysfs `idVendor`/`idProduct` words. No device node is opened.
///
/// # Errors
///
/// Returns [`HidError::EnumerateFailed`] when the sysfs class directory cannot
/// be read; individual unreadable entries are skipped.
pub fn enumerate_hidraw_sysfs(sys_class: &Path) -> Result<Vec<HidDeviceInfo>, HidError> {
    let entries = std::fs::read_dir(sys_class).map_err(|e| {
        HidError::EnumerateFailed(format!(
            "cannot read hidraw sysfs class {}: {e}",
            sys_class.display()
        ))
    })?;
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            is_hidraw_entry_name(&name).then_some(name)
        })
        .collect();
    names.sort();
    let mut devices = Vec::new();
    for name in names {
        let device_dir = sys_class.join(&name).join("device");
        let uevent_text = read_trimmed(&device_dir.join("uevent")).unwrap_or_default();
        let mut uevent = parse_uevent(&uevent_text);
        let interface_dir = device_dir.join("..");
        let usb_dir = device_dir.join("../..");
        let interface_number = read_trimmed(&interface_dir.join("bInterfaceNumber"))
            .map_or(-1, |text| parse_interface_number(&text));
        if uevent.vendor_id.is_none() {
            uevent.vendor_id =
                read_trimmed(&usb_dir.join("idVendor")).and_then(|t| parse_hex_u16(&t));
        }
        if uevent.product_id.is_none() {
            uevent.product_id =
                read_trimmed(&usb_dir.join("idProduct")).and_then(|t| parse_hex_u16(&t));
        }
        let serial = read_trimmed(&usb_dir.join("serial"));
        if let Some(info) =
            device_info_from_uevent(&name, &uevent, interface_number, serial.as_deref())
        {
            devices.push(info);
        }
    }
    Ok(devices)
}

fn open_error(path: &str, error: &std::io::Error) -> HidError {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::PermissionDenied => HidError::AccessDenied {
            path: path.to_owned(),
        },
        ErrorKind::NotFound => HidError::OpenFailed {
            path: path.to_owned(),
            detail: format!("hidraw node not found ({error}); disconnected or never enumerated"),
        },
        _ => HidError::OpenFailed {
            path: path.to_owned(),
            detail: error.to_string(),
        },
    }
}

/// Linux hidraw backend: read-only sysfs/uevent enumeration plus explicit
/// `O_RDWR|O_NONBLOCK|O_CLOEXEC|O_NOFOLLOW` opens. Opening performs no ioctl,
/// probing, reset or report write.
///
/// Paths come from [`HidDeviceInfo::path`] (`/dev/hidrawN` as built by
/// enumeration). The backend trusts the caller's explicit selection after
/// `HidTransport` validation; it never opens implicitly.
#[derive(Debug, Clone, Copy, Default)]
pub struct LinuxHidrawBackend {
    sys_class: &'static str,
}

impl LinuxHidrawBackend {
    /// Backend scanning the standard `/sys/class/hidraw` tree.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            sys_class: HIDRAW_SYS_CLASS,
        }
    }

    /// Backend scanning an alternate sysfs class path (tests/tools only;
    /// production callers use [`Self::new`]).
    #[must_use]
    pub const fn with_sys_class(sys_class: &'static str) -> Self {
        Self { sys_class }
    }

    fn open_file(info: &HidDeviceInfo) -> Result<File, HidError> {
        let path = PathBuf::from(&info.path);
        OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc_nonblock_cloexec_nofollow())
            .open(&path)
            .map_err(|e| open_error(&info.path, &e))
    }
}

/// `O_NONBLOCK | O_CLOEXEC | O_NOFOLLOW` flag bits on Linux.
///
/// `std` exposes these only through `OpenOptionsExt::custom_flags`, which
/// takes raw `i32` flag bits. The numeric values are the stable Linux UAPI
/// values (`asm-generic/fcntl.h`); using them avoids any `unsafe`/libc call.
const fn libc_nonblock_cloexec_nofollow() -> i32 {
    // O_NONBLOCK 0o4000, O_CLOEXEC 0o2000000, O_NOFOLLOW 0o400000 (Linux).
    0o004_000 | 0o20_00000 | 0o400_000
}

impl HidBackend for LinuxHidrawBackend {
    type Io = LinuxHidrawIo;

    fn enumerate(&mut self) -> Result<Vec<HidDeviceInfo>, HidError> {
        enumerate_hidraw_sysfs(Path::new(self.sys_class))
    }

    fn open(
        &mut self,
        info: &HidDeviceInfo,
        config: &ExpectedUsbConfig,
    ) -> Result<Self::Io, HidError> {
        config.validate()?;
        let file = Self::open_file(info)?;
        Ok(LinuxHidrawIo {
            file: Some(file),
            info: info.clone(),
            report_size: config.report_size,
            faulted: false,
        })
    }
}

/// Opened hidraw handle. Single-owner, `&mut self` I/O, idempotent close.
#[derive(Debug)]
pub struct LinuxHidrawIo {
    file: Option<File>,
    info: HidDeviceInfo,
    report_size: usize,
    faulted: bool,
}

impl LinuxHidrawIo {
    fn active_file(&mut self) -> Result<&mut File, HidError> {
        if self.faulted {
            return Err(HidError::Io(
                "hidraw handle is faulted after a failed write; close and reopen instead of retrying"
                    .to_owned(),
            ));
        }
        self.file.as_mut().ok_or(HidError::Closed)
    }
}

impl HidIo for LinuxHidrawIo {
    fn info(&self) -> &HidDeviceInfo {
        &self.info
    }

    fn state(&self) -> ConnectionState {
        if self.file.is_some() && !self.faulted {
            ConnectionState::ReadOnly
        } else {
            ConnectionState::Disconnected
        }
    }

    fn write_report(&mut self, report: &[u8], timeout: Duration) -> Result<(), HidError> {
        if report.len() != self.report_size {
            return Err(HidError::ReportSize {
                expected: self.report_size,
                actual: report.len(),
            });
        }
        let started = Instant::now();
        let file = self.active_file()?;
        // Bound the caller wait: a hidraw write can block in-kernel despite
        // O_NONBLOCK, so run it on a scoped worker over a duplicated fd and
        // wait with the deadline. On timeout the handle latches faulted
        // (HidTransport then marks the transport write-faulted); the scoped
        // worker is joined before returning, so no detached writer survives.
        let mut wire = Vec::with_capacity(report.len() + 1);
        wire.push(HIDRAW_WRITE_LEAD);
        wire.extend_from_slice(report);
        let worker_file = file.try_clone().map_err(|e| {
            self.faulted = true;
            HidError::Io(format!("cannot duplicate hidraw fd for bounded write: {e}"))
        })?;
        let wire_len = wire.len();
        let deadline = started
            .checked_add(timeout)
            .unwrap_or_else(|| Instant::now() + Duration::from_secs(3600));
        // `thread::scope` joins the worker before returning, so no detached
        // writer can outlive this call. If the kernel-blocked write outlasts
        // the deadline the caller still gets `Timeout` here, but scope exit
        // waits for that single in-flight syscall to finish (it never loops
        // or retries); the handle latches faulted below either way.
        let result = std::thread::scope(|scope| {
            let (tx, rx) = mpsc::channel::<std::io::Result<usize>>();
            scope.spawn(move || {
                let mut worker = worker_file;
                let outcome = worker.write_all(&wire).map(|()| wire_len);
                let _ = tx.send(outcome);
            });
            let remaining = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(remaining) {
                Ok(Ok(written)) if written == wire_len => Ok(()),
                Ok(Ok(written)) => Err(HidError::Io(format!(
                    "short hidraw write: {written} of {wire_len} bytes; no retry"
                ))),
                Ok(Err(e)) => Err(map_io_write_error(&e)),
                Err(mpsc::RecvTimeoutError::Timeout) => Err(HidError::Timeout),
                Err(mpsc::RecvTimeoutError::Disconnected) => Err(HidError::Io(
                    "hidraw write worker exited without reporting".to_owned(),
                )),
            }
        });
        if result.is_err() {
            self.faulted = true;
        }
        result
    }

    fn read_report(&mut self, timeout: Duration) -> Result<Vec<u8>, HidError> {
        let started = Instant::now();
        // Request one spare byte so an oversized report is detected instead
        // of silently truncated (mirrors the Python reference read).
        let mut buffer = vec![0_u8; self.report_size + 1];
        loop {
            let remaining = timeout
                .checked_sub(started.elapsed())
                .filter(|d| *d > Duration::ZERO)
                .ok_or(HidError::Timeout)?;
            let file = self.active_file()?;
            match file.read(&mut buffer) {
                Ok(n) if n == self.report_size + 1 => {
                    return Err(HidError::ReportSize {
                        expected: self.report_size,
                        actual: self.report_size + 1,
                    });
                }
                Ok(n) if n == self.report_size => {
                    buffer.truncate(self.report_size);
                    return Ok(buffer);
                }
                Ok(0) => {
                    self.faulted = true;
                    return Err(HidError::Disconnected);
                }
                Ok(n) => {
                    return Err(HidError::ReportSize {
                        expected: self.report_size,
                        actual: n,
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    let step = remaining.min(READ_POLL_STEP);
                    std::thread::sleep(step);
                }
                Err(e) => {
                    return Err(map_io_read_error(&e));
                }
            }
        }
    }

    fn close(&mut self) -> Result<(), HidError> {
        // Dropping the `File` closes the fd; closing twice is a no-op here.
        self.file = None;
        Ok(())
    }
}

fn map_io_write_error(error: &std::io::Error) -> HidError {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::PermissionDenied => HidError::AccessDenied {
            path: "hidraw write".to_owned(),
        },
        ErrorKind::BrokenPipe | ErrorKind::NotFound => HidError::Disconnected,
        ErrorKind::WouldBlock => HidError::Timeout,
        _ => HidError::Io(error.to_string()),
    }
}

fn map_io_read_error(error: &std::io::Error) -> HidError {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::PermissionDenied => HidError::AccessDenied {
            path: "hidraw read".to_owned(),
        },
        ErrorKind::BrokenPipe | ErrorKind::NotFound => HidError::Disconnected,
        ErrorKind::WouldBlock => HidError::Timeout,
        _ => HidError::Io(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_UEVENT: &str = "MAJOR=243\nMINOR=0\nDEVNAME=hidraw0\nDEVTYPE=hidraw\n\
        HID_ID=0003:00000483:00005750\nHID_NAME=Audio_Equipment\n\
        HID_PHYS=usb-0000:00:14.0-1/input0\nHID_UNIQ=\nMODALIAS=hid:b0003g0001v00000483p00005750\n";

    #[test]
    fn parses_hid_id_and_fields() {
        let parsed = parse_uevent(SAMPLE_UEVENT);
        assert_eq!(parsed.bus, Some(0x0003));
        assert_eq!(parsed.vendor_id, Some(0x0483));
        assert_eq!(parsed.product_id, Some(0x5750));
        assert_eq!(parsed.name, "Audio_Equipment");
        assert_eq!(parsed.uniq, "");
    }

    #[test]
    fn malformed_lines_are_ignored() {
        let parsed = parse_uevent("garbage\nNO_EQUALS\nHID_ID=bad:zz:yy\nHID_NAME=X\n");
        assert_eq!(parsed.vendor_id, None);
        assert_eq!(parsed.product_id, None);
        assert_eq!(parsed.name, "X");
    }

    #[test]
    fn interface_and_hex_parsers() {
        assert_eq!(parse_interface_number("00"), 0);
        assert_eq!(parse_interface_number("01"), 1);
        assert_eq!(parse_interface_number(" 0a "), 10);
        assert_eq!(parse_interface_number(""), -1);
        assert_eq!(parse_interface_number("nope"), -1);
        assert_eq!(parse_hex_u16("0483"), Some(0x0483));
        assert_eq!(parse_hex_u16("5750"), Some(0x5750));
        assert_eq!(parse_hex_u16("zz"), None);
    }

    #[test]
    fn builds_device_info_with_serial_priority() {
        let uevent = parse_uevent(SAMPLE_UEVENT);
        let info =
            device_info_from_uevent("hidraw3", &uevent, 0, Some("SER42")).expect("info builds");
        assert_eq!(info.vendor_id, 0x0483);
        assert_eq!(info.product_id, 0x5750);
        assert_eq!(info.interface_number, 0);
        assert_eq!(info.path, "/dev/hidraw3");
        assert_eq!(info.report_size, 64);
        assert_eq!(info.serial_number.as_deref(), Some("SER42"));

        let fallback = device_info_from_uevent("hidraw3", &uevent, 0, None)
            .expect("info builds without serial");
        assert_eq!(fallback.serial_number, None);

        let missing = HidrawUevent::default();
        assert!(device_info_from_uevent("hidraw3", &missing, 0, None).is_none());
    }

    #[test]
    fn hidraw_entry_name_matching() {
        assert!(is_hidraw_entry_name("hidraw0"));
        assert!(is_hidraw_entry_name("hidraw12"));
        assert!(!is_hidraw_entry_name("hidraw"));
        assert!(!is_hidraw_entry_name("hidrawX"));
        assert!(!is_hidraw_entry_name("event0"));
    }
}
