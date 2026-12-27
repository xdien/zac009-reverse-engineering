# Phase 2 — USB HID transport adapter boundary and OS integration notes

- Status: P2-03 offline boundary implemented; native OS backend **not
  implemented** in this phase.
- Scope: `crates/zac009-usb` (offline adapter boundary, mock-backend tests,
  `NoNativeBackend`), this document and the crate README.
- Hardware gates: **H1 = NOT_REQUESTED / unauthorized**, **H2 = NOT_REQUESTED /
  unauthorized**. No hardware, HID, USB, UART, `/dev`, sysfs or OS device API
  was touched by this task. No device behavior is asserted beyond the existing
  reference documents.

## 1. What the boundary does

`zac009-usb` sits between `zac009-core`'s synchronous `Transport` contract and
a future desktop HID backend (hidapi candidate). The `Transport` contract is
report-level: one `send` writes exactly one 64-byte report payload; one
`receive` returns exactly one 64-byte report payload. Frame splitting and
reassembly remain in `zac009-protocol`/`zac009-core`; report sizing, identity
validation, structured errors and single-owner lifecycle belong here.

Key API:

| Item | Role |
|---|---|
| `ExpectedUsbConfig` | Default VID `0x0483`, PID `0x5750`, interface `Some(0)`, report size `64`, `ReportIdMode::None`. `validate()` rejects report size other than 64 and explicit report ID `0`. |
| `HidDeviceInfo` | `vendor_id`, `product_id`, `interface_number` (`-1` if unknown), opaque `path`, `report_size`, optional `serial_number`, `usage_page`. |
| `HidBackend` | `enumerate()` and explicit `open(info, config)`; injectable mock in tests. |
| `HidIo` | `info()`, `state()`, `write_report()`, `read_report()`, `close()` for one opened handle. |
| `HidTransport<B>` | `Transport` implementation with `unopened`, `open_matching`, `open`, `open_selected`; no retries; close rejects further I/O; failed send latches write-faulted state. |
| `enumerate_matching` / `select_unique_device` | Filter by expected VID/PID/interface/report size; require exactly one device before opening. |
| `HidError` | Structured HID boundary errors mapped onto `TransportError`. `Closed` maps to `TransportError::Disconnected`; report-size and identity mismatches map to `Protocol`; unsupported maps to `Unsupported`. |
| `NoNativeBackend` / `UnsupportedBackend` | Production offline placeholder returning `HidError::Unsupported` with actionable note. |
| `hidapi` cargo feature | Dependency-free `hidapi_placeholder::HidApiBackend` stub returning `Unsupported`; adds no dependency and never touches devices. |

Discriminator fields: `IS_SIMULATED = false`, `HidTransport::is_simulated() ==
false`, `transport_kind() == TransportKind::UsbHid` (`"usb-hid"`). The
pure-Rust simulator in `crates/zac009-simulator` remains a separate transport
with `IS_SIMULATOR == true` and its own serial marker.

## 2. Report size and report-ID convention caveat

The Python reference (`python-zac009/zac009/hidraw.py` and
`python-zac009/docs/protocol-reference.md` §1) and static evidence describe:

- 64-byte report payloads per interrupt IN/OUT report, zero-padded to the
  report boundary.
- **No report-ID byte on the wire** in the verified path (`ReadOnlyClient`
  passes exactly 64 bytes; Linux hidraw reads 64 payload bytes and prepends a
  leading `0x00` only for the `os.write` syscall convention).
- Observed descriptors in the Python reference: device VID/PID `0483:5750`,
  `bcdDevice 0200`, product string `Audio_Equipment`, interface `00`, interrupt
  OUT `0x01`/IN `0x82`, and a 33-byte report descriptor.

**This convention is UNVERIFIED against a live device in this offline phase
and against a desktop HID library.** hidapi and OS HID stacks have their own
leading report-ID/zero-byte conventions for `write` and `read`, and some report
a 64-byte payload while others account for a 65-byte buffer including a report
ID. The adapter therefore:

- defaults to `ReportIdMode::None` (64-byte report payload, no report ID) per
  the reference, and passes exactly 64 bytes to `HidIo`/receives 64 bytes;
- makes `ReportIdMode::Explicit(u8)` an explicit opt-in only if H1 evidence
  requires it (zero is rejected);
- delegates wire-level report-ID/zero-byte translation to the future backend
  using the `config` passed to `HidBackend::open`, so the boundary never guesses
  or retries alternative framing;
- must not be assumed correct for a real device until the H1 checklist below
  is completed.

Nothing in this task confirms OS-level report-size reporting, usage page,
interface filtering behavior of hidapi, endpoint behavior, or timeout/
disconnect behavior on any platform.

## 3. Safety and ownership rules

- **Single I/O owner:** `HidTransport` owns the backend and at most one
  `HidIo` handle. All `Transport` methods take `&mut self`. `close()` is
  idempotent at the adapter, calls the backend close once, drops the handle and
  rejects all later `send`/`receive`/`open_selected` calls.
- **No automatic device activity:** configuration, construction
  (`unopened`), enumeration and validation call no open/write/reset/save/mode
  selection/probe. Enumeration opens nothing. `open` validates VID/PID,
  interface and report size before calling `HidBackend::open`; the handle's
  reported info is validated again after open.
- **No retries:** one backend call per `send`/`receive`. A send timeout or I/O
  failure may have reached the device, so the adapter latches a write-faulted
  state (reported via `state() == Disconnected` and `is_write_faulted()`) and
  refuses further I/O until `close()`; callers must close/reopen or read back
  explicitly. A receive timeout is returned once as `TransportError::Timeout`
  without internal retry; the session layer is responsible for latched fault
  state.
- **No writes/reset/save/mode/probing:** the adapter has no such operations;
  it only writes caller-supplied 64-byte reports. Core session policy remains
  read-only by default and hardware mutation requires separate H2 approval.
- **Explicit discrimination:** this transport never claims to be simulated;
  mock backends are test-only; the `NoNativeBackend` fails closed.

## 4. Native backend status and dependency constraints

The native OS backend is **not implemented** in this offline phase:

- The current environment lacks `pkg-config`/`hidapi`; adding a third-party
  dependency now would risk breaking offline builds and requires license/
  supply-chain review under ADR-0001/ADR-0005.
- `NoNativeBackend` lets the boundary be wired into future CLI/UI code without
  hardware access; the optional `hidapi` feature only compiles a stub.
- A future backend should be a reviewed desktop HID library (hidapi candidate)
  or OS-native HID wrapper, pinned in `Cargo.lock`, vendored/available for
  offline builds, and enabled only for an owner-approved H1 task. The backend
  must translate `ReportIdMode`, report payload sizing, timeouts and error
  codes into the `HidBackend`/`HidIo` contract without hidden retries or
  automatic writes.
- CLI integration is **not** part of P2-03. The headless CLI is track P2-02
  (separate worktree; see `docs/architecture/task-board.md`); this crate
  exposes no binary. Until integrated, offline use is via crate tests or the
  existing `zac009-simulator` transport for CLI/simulator development.

## 5. Platform build/run and permission guidance (future backend)

These are operator instructions for a future reviewed native backend, **not
steps performed or validated by this task**. Build/run the current offline
crate on any platform with stable Rust (MSRV 1.85):

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p zac009-usb --offline
cargo clippy --workspace --all-targets --offline -- -D warnings
```

A future hidapi-dependent build additionally needs the platform C toolchain
and the chosen hidapi crate's native prerequisites verified against its
official documentation for the pinned version (for example, on Linux a
hidraw-native build may need libudev/pkg-config depending on crate version and
features). Do not add or enable that dependency in offline tasks.

### Linux

- Prefer the hidraw-based backend over a libusb backend that may detach the
  kernel driver or claim the interface; verify which backend the pinned hidapi
  version uses by default. The Python reference observes `/dev/hidraw*` and
  uses interrupt IN/OUT reports with no `GET_REPORT`/`SET_REPORT`.
- Grant least-privilege access to the specific device rather than world
  permissions or root. With systemd-logind, a narrowly scoped udev rule can
  grant the locally active seat via `uaccess`; a group rule is an alternative
  if the operator has a dedicated device group. Operator review is required
  and this repository installs no rules:

  ```udev
  # Example only; review before installing. Not installed by this repo.
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5750", TAG+="uaccess"
  ```

- Avoid `chmod 777`, `chown` to a shared account, or running the application as
  root. Reconnect the device or re-login so rules take effect. Close vendor
  tools and all other clients: only one I/O owner may have the device open.
- Verify the device is not claimed by another driver/tool and that unplug
  produces a structured disconnect rather than a hang in the chosen backend.

### macOS

- hidapi uses IOKit HID Manager. Normally the logged-in user can open
  vendor-defined HID devices without root; do not run as root. Depending on
  OS version, device class and distribution/sandboxing, TCC/Input Monitoring or
  entitlements may apply; verify on the target macOS version during H1.
- If a packaged app is later sandboxed, declare only the required HID device
  access; no such packaging is part of this phase. Build the Rust toolchain/C
  toolchain normally (Xcode command line tools) once a reviewed dependency is
  added.
- Verify hidapi's read/write report-ID/zero-byte convention and report length
  accounting on macOS specifically; do not assume Linux behavior carries over.

### Windows

- hidapi uses the native Windows HID API (SetupAPI/HidD). Standard HID devices
  are usually accessible to a normal user without administrator rights; do not
  run elevated unless the OS explicitly requires it for a reviewed use case.
- Install the normal system HID driver for the device; avoid Zadig/libusb
  driver replacement or other driver swaps for this control path unless an
  owner-approved H1 plan explicitly requires and reviews it.
- Verify hidapi's `hid_write`/`hid_read` leading report-ID and buffer-size
  conventions and interface-number reporting on Windows during H1; some
  platforms report interface metadata differently.
- Close vendor software and any other HID clients; single I/O owner applies.

## 6. Operator actions required before any real-device access

1. **Explicit owner approval** for the exact H1 scope (read-only comparison
   only; no parameter mutation, reset, save, mode selection or probing).
2. **Native backend implementation review** and dependency gate: choose and
   pin a desktop HID library candidate (hidapi or OS-native), review license,
   offline availability, and features; ensure the backend honors the
   `HidBackend`/`HidIo` contract and has no hidden retries/writes.
3. **Permission setup with least privilege** per OS guidance above; no broad
   `chmod`, world-writable nodes or root session.
4. **Single-owner operation:** close vendor tools and other clients; no two
   agents/sessions share a handle; pending work is not replayed on reconnect.
5. **H1 checklist** (below) completed and recorded as evidence; stop and
   update configuration/docs on any mismatch.
6. **H2 remains separate:** any write/restore requires a distinct per-operation
   owner approval with known snapshots, predecessor check, independent
   readback, restore plan and operator observation. Never automatic.

## 7. H1 verification checklist (read-only, before real-device work)

All items must be verified on the physical unit with owner-approved tooling;
none were performed in this task. Do not run `lsusb`/hidraw/device commands
from offline tests.

- [ ] Approval scope recorded; H1 explicitly allowed; write/reset/save/mode/
      probing excluded; operator observation arranged.
- [ ] USB identity matches reference: VID `0x0483`, PID `0x5750`, `bcdDevice
      `0x0200`, product string `Audio_Equipment`, exact serial string when
      multiple devices could match.
- [ ] Interface and endpoints match reference: interface `00`, interrupt OUT
      `0x01`, IN `0x82`, interval 1; verify the chosen library's enumerated
      `interface_number` (including `-1`/unknown cases) and filtering.
- [ ] Report descriptor matches the 33-byte reference descriptor byte-for-byte
      or document any legitimate difference; verify usage page (reference
      descriptor begins `05 8C`), report size and count.
- [ ] Report-size accounting verified for the chosen backend: whether
      `report_size`/read/write lengths exclude or include a report-ID byte;
      transport-facing payload must be exactly 64 bytes.
- [ ] Report-ID convention verified: confirm no report-ID byte on the wire and
      document how the backend applies any leading `0x00`/report-ID byte for
      `write` and returns data for `read`; only then decide whether
      `ReportIdMode::None` remains correct or explicit configuration is
      justified.
- [ ] First transaction is a single read-only version request `A2/09/04`;
      reply is type `53` with exact `MLPH-EV1.03`; no other command is sent
      before version verification succeeds.
- [ ] Timeout behavior and deadline handling verified for send/receive on the
      target OS/backend; document cancellation/blocking limits (ADR-0002) and
      confirm a timed-out send is never auto-retried.
- [ ] Disconnect/unplug behavior verified (structured disconnect, no hang or
      automatic reconnect/replay); close/release and handle reuse rejection
      verified.
- [ ] Least-privilege permissions verified per OS; no vendor tool or second
      client open; no broad `chmod`/root workaround.
- [ ] Comparison results (Rust boundary vs Python reference reads) recorded
      with differences and limitations; ACK, active RAM readback, measured
      audio effect and EEPROM persistence remain distinct states.

## 8. Test coverage summary

`crates/zac009-usb/tests/usb_adapter.rs` (18 tests default; 19 with
`--features hidapi`) uses only an in-memory mock backend (`tests/common/mod.rs`)
and performs no OS activity. Coverage includes:

- default configuration and report-ID opt-in/validation;
- enumeration filtering and zero open/write on enumeration;
- zero I/O on construction/unopened transport;
- wrong VID/PID/interface/report size rejected before `open`;
- unique-match selection and structured no-match/multiple-match errors;
- structured backend open/enumeration/access-denied propagation;
- post-open handle identity validation;
- identity mapping (serial present/absent, firmware initially unknown);
- `send` writes exactly one 64-byte report once; wrong sizes rejected;
- write timeout/I/O failure latches write-fault without retry;
- disconnect/closed mapping and latching;
- `receive` report return, structured timeout without internal retry,
  disconnect/closed/report-size/protocol/I/O mappings;
- close idempotence, close-error handling, further-I/O rejection and
  single-owner reopen rejection;
- explicit non-simulated discriminator fields;
- `NoNativeBackend`/`UnsupportedBackend` and feature-gated placeholder return
  structured `Unsupported`.
