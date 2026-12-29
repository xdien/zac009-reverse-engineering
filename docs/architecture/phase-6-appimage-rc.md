# ZAC Studio v0.1.0 — Linux amd64 AppImage RC build/smoke report

Date: 2026-12-29 (UTC+07). Source baseline: `dev` `c42d049` (Phase 6 offline gate accepted).
Scope: build an unsigned local AppImage release candidate from the accepted Phase 6 source using the
Tauri 2 AppImage bundler; no source/config change, no publish, no tag, no signing, no hardware access.

## Artifact

- File: `ZAC-Studio_0.1.0_amd64.AppImage`
- Size: **87,403,000 bytes (83.35 MiB)**
- SHA-256: **`42095065c8e9249c9068fa86fa02a8dff113191d19469ff45505fb070e56b0d2`**
- Local deliverable copy: `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio_0.1.0_amd64.AppImage`
  and `.sha256`; smoke screenshot: `appimage-smoke-xvfb.png`
- Not committed to git; not published; no tag; no signing; no store upload.

Build command (run from `apps/studio/`, Node deps restored from the offline npm cache):
```bash
export PATH="$HOME/.cargo/bin:$PATH"
CARGO_TARGET_DIR=/tmp/appimage-cargo CARGO_INCREMENTAL=0 \
  ./node_modules/.bin/tauri build --bundles appimage --no-sign --ci
```
Tauri CLI `2.13.1`, Tauri `=2.13.0`, Tauri AppImage bundler: it downloaded the Tauri AppRun
(`apprun-old/AppRun-x86_64`), `linuxdeploy-07333c6`, and `linuxdeploy-plugin-appimage` continuous,
then produced `/tmp/appimage-cargo/release/bundle/appimage/ZAC Studio_0.1.0_amd64.AppImage`.
`tauri.conf.json` was not modified (its default bundle target remains `deb`); the CLI override above
selected the AppImage bundler for this build.

## Smoke tests (offline, isolated HOME/XDG/preset dirs)

1. `./AppImage --appimage-version` → AppImage type-2 runtime (`fedfad5`).
2. `./AppImage --appimage-extract` → `squashfs-root`; `ldd squashfs-root/usr/bin/zac-studio` reports
   **all dependencies resolved**; bundled libs include `libwebkit2gtk-4.1.so.0`, `libgtk-3.so.0`,
   `libjavascriptcoregtk-4.1.so.0`, GStreamer/GLib/etc.
3. Direct FUSE launch under Xvfb (no network, no device nodes): window appeared; 1280×840 window
   capture inspected — header **`OFFLINE DEMO · SIMULATOR`**, **`DEVICE READS: READ-ONLY`**;
   Connection screen says “Offline Demo runs an in-memory simulator over tracked export-01
   fixtures. It never opens USB, HID, UART or a device node.”; identity card: `0483:5750`,
   `MLPH-EV1.03`, serial `ZAC009-SIMULATOR`, `TRANSPORT: SIMULATOR`, `SIMULATED ENDPOINT`,
   `ACCESS: READ-ONLY`.
4. `./AppImage --appimage-extract-and-run` (FUSE-free fallback) also launched and rendered the same
   Connection screen under Xvfb. Both smoke runs logged no app errors and made no network/device
   access. The capture is a Linux X11 window capture, **not a phone/other-OS capture**.

## Hardware safety / firmware gates

Source is unchanged from accepted `c42d049`; capability remains `core:default` only; app has no
shell/fs/http/HID plugins; no new dependencies, no unsafe; firmware identity hard gate remains
`MLPH-EV1.03` + `0483:5750`; app copy states “no hardware transport path exists”, “USB/HID transport:
not implemented in this scaffold; no OS HID or device-node access exists”, “Hardware gates H1/H2 remain
unauthorized”. No automatic DSP write, reset, mode switch, EEPROM flush or hardware write path exists.
No hardware/USB/HID access was performed to build or smoke-test this AppImage.

## USB HID transport confirmation — **NOT satisfied (blocking finding for the H1-via-AppImage goal)**

The requirement “hardware transport USB HID được đóng gói đầy đủ” could **not** be confirmed; the
evidence shows it is **not implemented or packaged**:

- `apps/studio/src-tauri/Cargo.toml` depends on `zac009-protocol`, `zac009-transport`,
  `zac009-core`, `zac009-simulator`, `zac009-analysis`; it does **not** depend on `zac009-usb` or
  `hidapi` (also no match in `Cargo.lock`).
- `apps/studio/src-tauri/src/service.rs` hardcodes `Session<SimulatorTransport>`; every transport
  field reports `"simulator"`; `messages.rs` says no hardware transport path exists.
- `crates/zac009-usb` has only `NoNativeBackend` + a dependency-free `hidapi` placeholder; its README
  says no native OS backend exists; the CLI `--transport usb` exits 5 without OS/HID access.
- Extracted AppImage binary/DTO strings include “no hardware transport path exists” and
  “USB/HID transport: not implemented…”; no hidraw/USB backend is linked.

Therefore: this AppImage can honestly demo the **offline simulator** only; it cannot enumerate, open,
or read a physical ZAC-009, and the goal “load AppImage on Gentoo, plug USB into ZAC-009, check real
hardware connection” is **not achievable with this artifact**. Do not present the simulator identity
screen (`ZAC009-SIMULATOR`) as real hardware detection. H1 read-only hardware validation must use
the Python reference SDK/Hidraw path documented in `h1-hardware-validation-checklist.md` (manual,
read-only, owner-approved) until a native reviewed HID backend is implemented and separately accepted;
that backend is out of scope for this packaging task and was not added.

## Deliverable checklist

- [x] AppImage amd64 built with Tauri 2 AppImage bundler; offline Xvfb smoke (FUSE + extract-and-run)
- [x] SHA-256 recorded/delivered
- [x] Build + smoke report (this file)
- [x] Gentoo troubleshooting guide (`docs/gentoo-troubleshooting.md`)
- [x] H1 manual read-only validation checklist (`docs/h1-hardware-validation-checklist.md`)
- [ ] **Hardware transport USB HID packaged/functionally confirmed — NO; native backend absent**
- [x] No auto DSP write, no publish, no tag, no signing; source/gates unchanged
