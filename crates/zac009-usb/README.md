# `zac009-usb`

USB HID adapter boundary for ZAC-009 control transports (Phase 2, task P2-03;
Linux native backend added in the Q0 slice). It connects the synchronous
`zac009_transport::Transport` report-level contract to an injectable
`HidBackend`/`HidIo` abstraction.

**Linux native backend (`linux_hidraw`, `#[cfg(target_os = "linux")]`).**
`LinuxHidrawBackend` enumerates `/sys/class/hidraw/hidraw*` read-only
(uevent `HID_ID=0003:00000483:00005750`, `HID_NAME`, interface from sysfs
`bInterfaceNumber`, serial from sysfs when exposed) and opens the selected
`/dev/hidrawN` with `O_RDWR|O_NONBLOCK|O_CLOEXEC|O_NOFOLLOW` — no ioctl, no
`unsafe`, no new dependencies. Enumeration never opens a device; open never
probes/writes/resets. Writes follow the Python reference convention
(`[0x00] + 64` payload bytes = one 65-byte write) through a deadline-bounded
scoped worker with no retries; reads require exactly 64 payload bytes. **The
report-ID byte, interface number and OS permission behaviour remain
UNVERIFIED until hardware gate H1**; nothing here authorizes real-device
access (explicit owner approval required).

The offline placeholder `NoNativeBackend` remains and returns a structured
`HidError::Unsupported`; the `hidapi` cargo feature still compiles a
dependency-free placeholder. Tests use in-memory mock backends and pure
parsers only — no test opens `/dev` nodes or reads real sysfs.

## What is implemented

- `ExpectedUsbConfig` — defaults `VID 0x0483`, `PID 0x5750`, interface `0`,
  report payload size `64` bytes, `ReportIdMode::None` (no report-ID byte,
  matching the Python reference and static evidence). Validation rejects
  non-64-byte configurations and explicit report ID `0`.
- `HidDeviceInfo` — `vendor_id`, `product_id`, `interface_number`, opaque
  `path`, `report_size`, optional `serial_number` and `usage_page`.
- `HidBackend` — `enumerate()` and explicit `open(info, config)`;
  `HidIo` — `info()`, `state()`, `write_report()`, `read_report()`, `close()`.
- `HidTransport<B>` — implements `zac009_transport::Transport` for one 64-byte
  report per `send`/`receive`. It has explicit `unopened`, `open_matching`,
  `open` and `open_selected` entry points; construction/enumeration/validation
  never opens, writes, resets, saves, selects a mode or probes.
- `enumerate_matching()` / `select_unique_device()` — filter by expected
  VID/PID/interface/report size; never open or pick arbitrarily among multiple
  matches.
- `HidError` — structured configuration, enumeration, open/access-denied,
  identity/interface/report-size, uniqueness, timeout, disconnect, closed,
  report-size and protocol errors mapped onto `TransportError`.
- `NoNativeBackend` / `UnsupportedBackend` — offline default returning
  `Unsupported` with OS/hidapi guidance.
- Explicit discriminator: `IS_SIMULATED == false`, `HidTransport::is_simulated()
  == false`, `TransportKind::UsbHid` (`"usb-hid"`). The simulator transport is a
  separate crate with its own `IS_SIMULATOR == true` marker.

## Safety and ownership rules

- Single I/O owner: all transport operations take `&mut self`; one handle is
  owned at a time; `close()` blocks all later I/O and is idempotent.
- No retries: one report per backend call; a failed/timed-out send latches a
  write-faulted state because delivery is unknown. Callers must close and
  reopen or perform explicit readback, never blindly retry.
- Wrong VID/PID, interface or report size is rejected **before** `open` is
  called; the handle's reported identity is also re-validated after open.
- `identity()` exposes `DeviceIdentity` with VID/PID/serial; `firmware` stays
  `None` at the transport boundary until a higher layer verifies `A2/09/04`
  (`record_firmware_version()` is an explicit metadata update; frames are not
  parsed here).
- No automatic write, reset, save, mode selection or probing exists anywhere.
- No `unsafe`; no third-party dependencies; offline build.

## Verification

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p zac009-usb --offline
cargo test -p zac009-usb --offline --features hidapi
cargo clippy --workspace --all-targets --offline -- -D warnings
```

## Report-size and report-ID caveat

The Python reference (`python-zac009/zac009/hidraw.py`,
`python-zac009/docs/protocol-reference.md`) and static evidence describe
64-byte report payloads with **no report-ID byte**. This crate defaults to that
convention, but it is **UNVERIFIED against a live device** in the offline
phase. hidapi and OS HID stacks have their own leading report-ID/zero-byte
conventions and report-size accounting on write/read; hardware gate H1 must
verify the exact convention on the target OS/backend before any real-device
access. `ExpectedUsbConfig::with_report_id(id)` is an explicit opt-in only
when evidence supports it; nothing retries alternative framing automatically.

## Real-device status

Hardware gates **H1 (read-only real-device comparison)** and **H2 (minimal
writes)** are **NOT_REQUESTED / unauthorized**. Before any real-device work an
operator needs explicit owner approval for the exact scope, the native backend
dependency must be reviewed and available offline, and the H1 checklist in
[`docs/architecture/phase-2-usb-adapter.md`](../../docs/architecture/phase-2-usb-adapter.md)
must be completed. This crate is not integrated into the CLI yet (CLI track
P2-02 is separate; see `docs/architecture/task-board.md`).

## References

- Roadmap §6 Phase 2: `docs/architecture/zac-studio-development-roadmap.md`
- ADR-0001/0002/0003 and ADR-0005: `docs/architecture/`
- USB adapter platform notes and H1 checklist:
  `docs/architecture/phase-2-usb-adapter.md`
- Protocol reference: `python-zac009/docs/protocol-reference.md`
- Python transport reference (not executed here):
  `python-zac009/zac009/hidraw.py`, `python-zac009/zac009_sdk/transport.py`
- Simulator transport: `crates/zac009-simulator` (`IS_SIMULATOR == true`)
