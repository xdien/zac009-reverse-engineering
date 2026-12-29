# Q0-01/Q0-02 — Baseline architecture + Linux hidraw / Rust↔Qt bridge

**Slice:** Q0 backend/architecture (Q0-01 baseline + Rust/Qt backend part of
Q0-02) of the Qt/QML migration, on branch `feature/qt-qml-frontend`.
Tauri app untouched. No hardware/USB/HID access was performed in this slice;
no device node was opened and no sysfs was read by tests.

## 1. Verified baseline (measured, not assumed)

| Item | Value |
|---|---|
| Baseline commit | `492e9ac` (`fix(ui): re-exec AppImage with WebKit safe env on Wayland+NVIDIA`) |
| Branch | `feature/qt-qml-frontend` (worktree) |
| Rust | `rustc 1.100.1`, `cargo 1.100.1` (via `~/.cargo/bin`, per `rust-toolchain.toml` + AGENTS.md guidance) |
| C++ | `g++ 15.2.0` (Ubuntu) |
| CMake | `4.2.3` |
| Qt | **6.10.2** dev/QML modules installed system-wide under `/usr` (Qt6Core/Quick/Qml CMake packages present, `qmake6` reports Qt 6.10.2). *Recorded only — the Qt UI is the next slice; this slice builds no Qt code.* |
| Offline crates available | `serde 1.0.230`, `serde_json 1.0.157`, `serde_derive`, `itoa`, `sha2`, … (exact pins already used by the Tauri app) |
| Baseline tests | Root workspace **354 passed** (matches `phase-6-review.md`); after this slice **365 passed, 0 failed** (+5 hidraw parser tests, +6 bridge tests) |
| Gates run | `cargo fmt --all -- --check` ✓, `cargo clippy --workspace --all-targets --offline -- -D warnings` ✓, `cargo test --workspace --offline` ✓ (365), `git diff --check` ✓; Tauri (`apps/studio/**`) diff empty |

Existing gates/capabilities carried forward unchanged: Phase-6 offline exit
gate PASS (`.deb` RC, manuals in `docs/`); Python reference preserved;
fixtures manifest-verified; `zac009-core` session is version-gated to exact
`MLPH-EV1.03` and read-only by default. Known owner decisions still open:
license (D1), publication/tags/signing, hardware gates H1/H2.

## 2. Why a thin C++/C-ABI JSON bridge (not CXX-Qt)

CXX-Qt was rejected for this slice on evidence, not preference bytes:

* CXX-Qt (the `cxx-qt`/`cxx-qt-gen` crates) is **not installed**, not present
  in the offline cargo cache, and the network is offline — it cannot be
  fetched or generated here.
* The bridge surface needed by a read-only viewer is small and stable:
  list devices, connect (simulator|real), disconnect, snapshot,
  diagnostics. A documented C ABI exchanging complete JSON documents covers
  it with zero code generation and zero build-system coupling to Qt.
* `unsafe` is confined to the FFI pointer boundary in
  `crates/zac009-qtbridge/src/lib.rs` (string hand-off in/out, `catch_unwind`
  at every entry). All logic is safe Rust; the crate documents the narrow
  allowance in its `Cargo.toml` (workspace-wide `forbid(unsafe_code)` is
  overridden only for this crate, with `# Safety` notes per function).
* Revisit CXX-Qt later only if typed QML models over per-field calls become
  necessary and the dependency is vendored/reviewed; the JSON contract below
  is designed to remain stable underneath either binding.

## 3. C ABI contract (`crates/zac009-qtbridge/zac_q0_bridge.h`)

Header: `crates/zac009-qtbridge/zac_q0_bridge.h` (identical copy in
`crates/zac009-qtbridge/src/`). Library: `zac009_qtbridge` (`cdylib` +
`staticlib` + `rlib`).

| Function | Returns |
|---|---|
| `zac_q0_init()` | `1` (optional; state is lazy) |
| `zac_q0_free(char*)` | frees any returned string; `NULL` no-op |
| `zac_q0_list_devices()` | JSON `{ok, mode:"real", devices:[{vid_pid,vendor_id,product_id,interface,node,report_size,serial,match}], error, note}` — read-only enumeration, opens nothing |
| `zac_q0_connect_json(const char*)` | JSON request `{"mode":"simulator"}` / `{"mode":"real"}`; returns post-connect snapshot. Bad/missing mode → structured JSON error snapshot (never crash) |
| `zac_q0_disconnect()` | snapshot JSON after clearing session+data |
| `zac_q0_snapshot()` | snapshot JSON (see sample) |
| `zac_q0_diagnostics()` | `{schema_version, mode, simulated, connection_state, vid_pid, serial, transport, firmware, read_only, error, events, log_text, snapshot}` |

Error model: ordinary failures are in-band JSON (`connection.state` +
`connection.error`); `NULL` is returned only on allocation failure or a
caught panic. Connection states are deliberately distinct:
`disconnected`, `no_device`, `usb_detected`, `access_denied`,
`connected_unverified`, `ready`, `error` — plus a fixed
`unsupported_firmware` message for wrong/missing version replies. The UI must
never collapse these into a generic "connected".

Snapshot JSON (`schema_version: 1`): `mode` (`simulator`|`real`|`none`),
`simulated` bool, `source`, `fixture_source` + `fixtures[]` (kind, size,
sha256, expected_sha256, evidence, mode, limitations),
`connection{state,error,vid_pid,serial,transport,firmware,read_only}`,
top-level `vid_pid`/`serial`/`transport`/`firmware`, `read_only:true`,
`write_policy:"read_only"`, `evidence{ack_verified:false,
ram_readback_verified:<ready>, dsp_effect_verified:false,
persisted_verified:false}`, `limitations[]`, `warnings[]`,
`events[]` (`unix_ms`, level, sanitized message — no host paths/usernames;
device nodes shown as bare `hidrawN`), copyable `log_text`, and
`channels[10]` (H1..H10: key/label/channel_number/block_index, `owner_note`
for H9=`Sub…` / H10=`Center…` explicitly *owner-observed, not
manufacturer-confirmed*, `gain_db`/`gain`, `mute`/`enabled`,
`polarity`/`inverted`, `delay`/`delay_ms`/`delay_us`, `hpf`/`lpf` +
freqs, `crossover`, `peq[31]{freq_hz,gain_db,q,bandwidth_octaves,evidence,
status}`, `unknown_records_status`). Unknown/unsupported fields are JSON
`null` with `status:"unknown"|"unsupported"` — never dummy zeros. Channels
carry data only while connected+ready; otherwise `data_status:"unknown"`.

Trimmed real sample (generated via the built `.so`, simulator mode):

```json
{
  "mode": "simulator", "simulated": true, "schema_version": 1,
  "source": "embedded export-01 (tracked fixtures, byte-identical copies of apps/studio/src-tauri/fixtures)",
  "connection": {"state": "ready", "error": null, "vid_pid": "0483:5750",
                 "serial": "ZAC009-SIMULATOR", "transport": "simulator",
                 "firmware": "MLPH-EV1.03", "read_only": true},
  "evidence": {"ack_verified": false, "ram_readback_verified": true,
               "dsp_effect_verified": false, "persisted_verified": false},
  "warnings": ["SIMULATOR: values come from tracked export-01 fixture bytes, not from a connected device; do not treat as measured readings"],
  "channels": [
    {"key": "H1", "label": "H1", "channel_number": 1, "block_index": 0,
     "owner_note": null, "data_status": "decoded",
     "gain_db": 0.0, "enabled": false,
     "crossover": {"hpf_freq_hz": 20, "lpf_freq_hz": 16000, "status": "decoded"},
     "peq": [{"index": 0, "freq_hz": 20, "gain_db": 0.0, "bandwidth_octaves": 1.17, "q": 1.1999, "evidence": "VERIFIED_RUNTIME", "status": "decoded"}, "…31 bands…"],
     "unknown_records_status": "unsupported"}
  ]
}
```

(Full simulator snapshot ≈151 KB JSON; the QML layer should consume fields,
not embed whole documents.)

## 4. Ownership, lifecycle, read-only proof

* **Source of truth:** the Rust bridge owns sessions, decoders and evidence
  labels. QML/C++ holds *display state only* (selected channel/tab, scroll,
  dialog open/closed) and must re-render from each new snapshot; it never
  invents values and never caches channel data across connections.
* **Lifecycle:** connect (either mode), disconnect, switch, and every failure
  path **clear all previous channel/fixture data first**. Snapshot while
  disconnected yields explicit unknown channels. Reconnect is supported and
  tested. Simulator vs real is always explicit (`mode` + `simulated` +
  warnings); there is no auto-detection or silent fallback.
* **Read-only proof:** sessions are created with
  `WritePolicy::ReadOnly`; the bridge calls only
  `read_version`/`read_global`-class reads (`read_block` for channels) —
  i.e. A2 frames. There is no A1/write/plan/apply API in the crate at all.
  Offline tests wrap the simulator in a recording transport and assert every
  reassembled outgoing frame in connect/snapshot/reconnect/disconnect/error
  paths has kind `0xA2` (zero `0xA1`). Unsupported firmware via a mock
  (wrong version reply) yields `unsupported_firmware`, closes the session,
  and clears data. Real-mode zero/multiple/access-denied outcomes map to
  `no_device`/`error`/`access_denied` without guessing a device.
* **Firmware gate (real):** after enumeration+open, the version read must
  equal `MLPH-EV1.03` exactly; otherwise the session is closed and the state
  is `error` with an `unsupported_firmware` message. Nothing proceeds.
* **HID discovery semantics:** enumeration is sysfs/uevent inspection only
  (see §5); `list_devices` opens nothing. Open never probes, resets or
  writes.

## 5. Linux hidraw backend (`crates/zac009-usb/src/linux_hidraw.rs`)

Safe `std` Rust, `#![forbid(unsafe_code)]`, no new dependencies, no ioctl.

* **Enumerate (read-only):** scan `/sys/class/hidraw/hidraw*`, parse
  `device/uevent` (`HID_ID=0003:00000483:00005750`, `HID_NAME`), read
  interface from sysfs `bInterfaceNumber`, vendor/product fallback from
  `idVendor`/`idProduct`, serial from sysfs `serial` when exposed (else
  `HID_UNIQ`). Builds `HidDeviceInfo{0483:5750, iface, /dev/hidrawN, 64}`.
  Pure parsers (`parse_uevent`, `parse_interface_number`, `parse_hex_u16`,
  `device_info_from_uevent`) are unit-tested with sample uevent text; tests
  never touch `/dev`/sysfs.
* **Open:** `OpenOptionsExt::custom_flags(O_RDWR|O_NONBLOCK|O_CLOEXEC|
  O_NOFOLLOW)` (stable Linux UAPI bit values; no `unsafe`). `PermissionDenied`
  → `HidError::AccessDenied`; missing → `OpenFailed`. Config validation stays
  in `HidTransport` before open. No ioctl/probe/reset/write on open.
* **Write:** exactly one 64-byte payload as one 65-byte hidraw write
  (`0x00 || payload`, matching the Python reference; **unverified until
  H1**). Runs on a scoped worker over a duplicated fd with a deadline wait;
  `thread::scope` joins the worker so no detached writer survives. A
  timeout/failure latches the handle faulted (`HidTransport` then latches
  write-faulted; delivery unknown, never retried, no resync).
* **Read:** nonblocking deadline loop requesting 65 bytes; exactly 64 payload
  bytes required — oversized/short reports are typed `ReportSize` errors,
  never truncated or resynced. Timeout/disconnect typed; `close` idempotent.
* `NoNativeBackend` and all existing behavior/tests preserved; stale
  "no native backend" wording updated only where it referred to the
  placeholder. The `hidapi` feature placeholder is unchanged.

Honest limitations: report-ID byte, interface number, descriptors and OS
permission behaviour on real hardware are **unverified until H1** (explicit
owner approval + physical unit). This slice ran zero hardware operations.

## 6. Simulator fixtures in the bridge

Embedded byte-identical copies of `apps/studio/src-tauri/fixtures/bank-03.bin`
(sha256 `52dbd436…`) and `bank-04.bin` (`f11f8713…`) live in
`crates/zac009-qtbridge/src/export01-*.bin` and are validated with
`FixtureKind::from_bytes` exactly like the Tauri adapter (size + SHA-256);
mismatch fails connect instead of substituting bytes. (Alternative considered
was a path dependency on the Tauri fixtures dir; copies keep the crate
self-contained for packaging. Provenance is labelled in every snapshot.)

## 7. Q0 UI plan (next slice — not started here) and Q1 backlog

Q0 UI (next slice): Qt 6.10.2 QML app (`apps/studio-qt/`, header from
`crates/zac009-qtbridge/zac_q0_bridge.h`), CMake build linking the Rust
`staticlib`, thin C++ wrapper object holding display state, explicit
Connect-Disconnect/Disconnect buttons per mode, snapshot-driven channel
views, diagnostics pane with copyable `log_text`, software rendering. No UI
code or AppImage work was done in this slice.

Q1 backlog (explicitly deferred): any write path (requires its own safety
review + hardware gates), CXX-Qt evaluation if vendored, Bluetooth,
Windows/macOS backends, parameter editing controls, preset persistence in the
Qt UI, signing/publishing.

## 8. AppImage baseline plan (for the UI slice)

Qt6 + `linuxdeploy` (or `linuxdeployqt`-equivalent) AppImage bundling the QML
runtime plugins (`QtQuick`, `QtQuick.Controls`, platform plugin `xcb`/
`wayland`, image formats), the Rust staticlib linked into the binary, and
forced software rendering (`QT_QUICK_BACKEND=software`,
`QSG_RPATH`/plugin env as needed) so it runs on headless/Wayland+NVIDIA
machines like the current WebKit AppImage fixes. Build/smoke evidence must
follow the Phase-6 AppImage RC pattern (extract-only smoke, no host install).
No AppImage was built in this slice.

## 9. Verification (this slice)

```
cargo fmt --all -- --check                                   ✓
cargo clippy --workspace --all-targets --offline -- -D warnings ✓
cargo test  --workspace --offline                            ✓ 365 passed (354 baseline + 11 new)
git diff --check                                             ✓
apps/studio/** (Tauri) diff                                  empty
```

New tests: hidraw pure parsers (5) in `linux_hidraw.rs`; bridge offline
suite (6) in `crates/zac009-qtbridge/tests/bridge_offline.rs` — recording-
transport zero-A1 proof, simulator labelling, H1..H10 + owner notes,
unknown-field nulls, disconnect/switch stale-clearing, reconnect,
unsupported-firmware mock, sanitizer, C ABI smoke (init/connect/snapshot/
diagnostics/disconnect/free, invalid mode, NULL input). No hardware tests
exist or were run.
