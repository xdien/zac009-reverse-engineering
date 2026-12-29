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

## v2 fix — WebKitGTK/NVIDIA Wayland menu-navigation crash (2026-12-29)

### Diagnosis (Gentoo host evidence, owner-reported)

On the owner's Gentoo host (KDE Plasma Wayland, AMD Radeon VII + NVIDIA Quadro P600
proprietary driver 580.196.07, hybrid GPU; `/proc/driver/nvidia/version` present),
clicking a different left-menu item in the AppImage crashed the embedded
`WebKitWebProcess`: systemd coredumps showed SIGSEGV in thread `SkiaGPUWorker`
(`SEGV_MAPERR`), earlier SIGABRT/SIGTRAP watchdog terminations, and journal lines
`WebProcess didn't exit as expected`. This matches the known WebKitGTK
SkiaGPUWorker/NVIDIA EGL Wayland crash. The widely reported workaround (including
for Tauri/AppImage apps) is to set **both** `WEBKIT_DISABLE_DMABUF_RENDERER=1` and
`WEBKIT_DISABLE_COMPOSITING_MODE=1` before WebKitGTK starts. Root cause is the
GPU/Skia/NVIDIA Wayland path, not app state or business logic; no simulator,
capability, firmware-gate or hardware-safety semantics were changed.

### Code behaviour (`apps/studio/src-tauri/src/webkit_env.rs`)

Before `tauri::Builder`/GTK/WebKit initialises (`zac_studio_lib::run`), on Linux
the app probes: AppImage packaging (`APPIMAGE` or `APPDIR` present), Wayland
session (`WAYLAND_DISPLAY` non-empty or `XDG_SESSION_TYPE=wayland`), NVIDIA
proprietary driver (`/proc/driver/nvidia/version` readable), not already
re-exec'd (marker `ZAC_STUDIO_WEBKIT_SAFE_ENV_REEXEC`), and which WebKit toggles
the user already set. Only when **all** targeted conditions hold does it re-exec
`std::env::current_exe()` once with the original arguments, adding only missing
toggles as `1` (user-provided values are never overridden) plus the marker, then
exits with the child's status. Pure std safe Rust only — no `unsafe`, no
`set_var` (unsafe in edition 2024), no shell/network/hardware path; the child is
always this binary itself. If NVIDIA is absent, or the session is X11, or the
app is not an AppImage, nothing changes. If the re-exec fails, startup continues
normally (stderr log, no panic) — the workaround cannot brick startup. The
decision logic is a pure, unit-tested helper (`decide_webkit_env`); re-exec
recursion is prevented by the marker. Boundary note: the pre-existing static
boundary test forbade `Command::new`/`std::fs` in production sources; the fix
adds one audited exception pinned by a new boundary test
(`webkit_self_reexec_module_stays_narrow_and_safe`) — exactly one
`Command::new(&exe)` spawn of the current exe, no env mutation, no network,
no shell, no `/dev/` access. No capability, dependency or plugin changes.

Unit tests (11 new in `webkit_env`, +1 boundary test): Wayland+NVIDIA+AppImage
returns both defaults and the marker; `APPDIR`-only counts as AppImage;
`XDG_SESSION_TYPE=wayland` without a display counts as Wayland; X11, no-Wayland,
no-NVIDIA, non-AppImage and non-Linux return none; user-set values are respected
(missing toggle and marker still added); marker prevents recursion.

### New artifact

- File: `ZAC-Studio_0.1.0_amd64_webkitfix.AppImage`
- Size: **87,415,288 bytes (83.37 MiB)**
- SHA-256: **`7d7bf94e06957c9361df1ca0fe2993fa60d8abc73ebd5bb278d74600a02d937a`**
- Local deliverable copy: `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio_0.1.0_amd64_webkitfix.AppImage`
  and `.sha256`; the original `ZAC-Studio_0.1.0_amd64.AppImage`
  (`42095065…b0d2`, 87,403,000 bytes) is untouched. Not committed, not published,
  no tag, no signing.
- Built from `apps/studio/` after `npm ci --offline --ignore-scripts --no-audit --no-fund`:
  `CARGO_TARGET_DIR=/tmp/appimage-cargo CARGO_INCREMENTAL=0 ./node_modules/.bin/tauri build --bundles appimage --no-sign --ci`
  (Tauri CLI 2.13.1). Bundled binary strings contain
  `WEBKIT_DISABLE_DMABUF_RENDERER`, `WEBKIT_DISABLE_COMPOSITING_MODE`,
  `ZAC_STUDIO_WEBKIT_SAFE_ENV_REEXEC` and `/proc/driver/nvidia/version`.

### Local smoke (this host: Xvfb/X11, *no* NVIDIA, *no* Wayland compositor)

New AppImage launched directly (FUSE) under Xvfb with `WAYLAND_DISPLAY` unset
and software rendering: no re-exec expected and none occurred (single
`zac-studio` process; its environment contained only the AppImage-runtime
`APPIMAGE`/`APPDIR` plus the toggles inherited from the smoke shell). Window
rendered the simulator Connection screen (`OFFLINE DEMO · SIMULATOR`,
`DEVICE READS: READ-ONLY`, `0483:5750`, `MLPH-EV1.03`, `ZAC009-SIMULATOR`);
clicking **Overview** and **PEQ** in the left menu navigated correctly with no
crash and no app-log errors (screenshots:
`appimage-webkitfix-smoke-connection.png`, `appimage-webkitfix-smoke-overview.png`
in the local deliverable folder). Gates: root `cargo fmt --check` clean;
Studio `cargo fmt --check` reports only pre-existing formatting drift in files
this fix did not touch (verified identical on the untouched base commit with
this host's rustfmt — the new/changed files themselves are formatted; the drift
was deliberately not reformatted to keep the fix diff minimal);
`cargo clippy --workspace --all-targets --offline -- -D warnings` clean (Studio
and root), Studio tests **111 passed** (99 previously counted + 11 new unit +
1 new boundary test), workspace tests **354 passed** (full
`cargo test --workspace --offline` run; takes several minutes due to slow
pre-existing analysis test binaries), frontend `npm test` **198 passed**
(unchanged code), `git diff --check` clean.

**Not verified here:** the Gentoo Wayland + NVIDIA crash itself. This host has
no `/proc/driver/nvidia/version` and no Wayland compositor, so the re-exec path
is exercised only by unit tests and the Xvfb smoke above proves no-regression
off the targeted path. Owner retest on the Gentoo KDE Wayland host (launch the
`_webkitfix` AppImage, navigate every left-menu item) is still required before
claiming the crash is fixed; if it recurs, setting both WebKit toggles manually
in the environment remains the fallback workaround.
