# ZAC Studio — Qt/QML (Q0)

Native Qt 6.10.2 / QML read-only workstation for ZAC-009 (`MLPH-EV1.03`),
built on the Rust C ABI JSON bridge in `crates/zac009-qtbridge`
(`zac_q0_bridge.h`). The Tauri app (`apps/studio/`) is untouched by this
slice. There is **no write path**: the bridge exposes only list / connect /
disconnect / snapshot / diagnostics, sessions are `WritePolicy::ReadOnly`,
and the UI contains no editable parameter controls.

Default state on launch is **disconnected**. Nothing auto-connects, and a
failed real connection never silently falls back to the simulator. Switching
transport disconnects and clears all displayed snapshot/selection state.

## Prerequisites

- Qt 6.10.2 (Core, Gui, Qml, Quick, QuickControls2, Test) under `/usr`
  (`find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Test)`)
- CMake ≥ 3.16 + Ninja, g++
- Rust toolchain (`~/.cargo/bin/cargo`) for the bridge staticlib
  `libzac009_qtbridge.a` (crate-types `staticlib`+`rlib`+`cdylib` already
  configured in `crates/zac009-qtbridge/Cargo.toml`)

## Build

```bash
# from repo root — builds the Rust bridge (CARGO_TARGET_DIR=/tmp/q0-cargo
# by default via the script) and the Qt app + tests:
bash apps/studio-qt/scripts/build.sh
# artifact: apps/studio-qt/build/ZAC-Studio-Qt
```

Equivalent manual steps:

```bash
CARGO_TARGET_DIR=/tmp/q0-cargo ~/.cargo/bin/cargo build -p zac009-qtbridge
cmake -S apps/studio-qt -B apps/studio-qt/build -G Ninja \
  -DZAC_Q0_BRIDGE_LIB=/tmp/q0-cargo/debug/libzac009_qtbridge.a
cmake --build apps/studio-qt/build --parallel
```

## Run

```bash
# normal launch (disconnected by default):
./apps/studio-qt/build/ZAC-Studio-Qt

# software rendering (headless / Wayland+NVIDIA safe):
QT_QUICK_BACKEND=software ./apps/studio-qt/build/ZAC-Studio-Qt
QT_QUICK_BACKEND=software QT_QPA_PLATFORM=xcb ./apps/studio-qt/build/ZAC-Studio-Qt
```

Pick **Simulator (fixtures)** or **Real USB HID** in the toolbar, then
**Connect**. Simulator mode uses the embedded tracked export-01 fixtures and
is always labelled `SIMULATOR — FIXTURE DATA, NOT HARDWARE`. Real mode
enumerates Linux hidraw read-only and requires an exact `MLPH-EV1.03` reply;
discovered / access-denied / connected-unverified / ready / error states are
shown distinctly (Diagnostics view). No hardware write, reset, probe or
flashing exists in this build.

### Smoke-only environment variables (not for normal use)

| Variable | Values | Effect |
|---|---|---|
| `ZAC_QT_SMOKE_AUTOCONNECT` | `simulator` \| `real` | Auto-connect after 300 ms (screenshot automation only; default: never) |
| `ZAC_QT_SMOKE_VIEW` | `diagnostics` | Open on the Diagnostics tab |
| `ZAC_QT_SMOKE_SIZE` | e.g. `1440x900` | Initial window size |

## Tests

```bash
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  ./apps/studio-qt/build/zac009-qt-tests -v1
# or via CTest:
cd apps/studio-qt/build && ctest --output-on-failure
```

`tests/test_backend.cpp` (QtTest, `QTEST_MAIN`) drives the actual static
bridge through `Backend`: simulator connect → snapshot (`simulated=true`,
H1..H10, `read_only=true`), disconnect clearing, transport-switch stale
clearing, invalid mode, real-connect-with-no-hardware structured error (no
crash, no simulator fallback), diagnostics/list-devices JSON, a meta-object
scan proving no write/apply/send slot exists, and loading the real
`Main.qml` to verify the simulator banner, READ-ONLY badge, channel strip /
graph / detail objects, and the absence of editable controls. Unsupported
firmware is covered by the Rust bridge test seam
(`crates/zac009-qtbridge/tests/bridge_offline.rs`); there is no C++ seam for
it. Offline Rust tests additionally prove zero A1/write frames.

## Screenshots (software-render smoke)

```bash
bash apps/studio-qt/scripts/screenshot-smoke.sh
```

Runs the real binary under Xvfb with `QT_QUICK_BACKEND=software`
`QT_QPA_PLATFORM=xcb` and captures window screenshots into `screenshots/`:

| File | Capture |
|---|---|
| `01-disconnected-1280x720.png` | default launch, nothing connected |
| `02-simulator-workstation-1280x720.png` | simulator connected, H1 selected, curve + detail |
| `03-diagnostics-1280x720.png` | simulator Diagnostics tab (VID:PID, serial, log) |
| `04-simulator-1440x900.png` | simulator at 1440×900 |
| `05-resized-back-1280x720.png` | same window resized back to 1280×720 |

The frequency-response panel is a **calculated** nominal response:
a cascade of RBJ peaking-biquad magnitude approximations (Fs = 48 kHz) over
the decoded PEQ bands of the selected channel, drawn on a log 20 Hz–20 kHz,
−24…+24 dB axes with gold per-band gain markers. It is labelled
`CALCULATED FILTER RESPONSE (NOMINAL) — NOT ACOUSTIC MEASUREMENT` (plus
`SIMULATOR FIXTURE — ILLUSTRATIVE, NOT MEASURED` in simulator mode) and is
never presented as a measurement. Adjacent 1/3-octave bands overlap, so the
summed curve can exceed any single band's gain.

## Layout

- `src/main.cpp` — `QGuiApplication` + `QQmlApplicationEngine`, Basic
  QuickControls style, `backend` context property; smoke env vars above.
- `src/backend.{h,cpp}` — thin `QObject`: every blocking bridge call runs on
  a dedicated worker `QThread`, results/errors are marshalled to the GUI
  thread, generation counters drop stale responses after
  disconnect/switch, returned strings are freed with `zac_q0_free`, and
  NULL/invalid JSON is handled without crashing. No protocol or business
  logic lives here, and no write/apply/send method exists.
- `qml/Main.qml` + `qml/resources.qrc` — dark graphite workstation: toolbar
  (mode selector, Connect/Disconnect, Refresh, List USB, status, firmware,
  READ-ONLY badge, timestamp), simulator/real banners, Workstation /
  Diagnostics nav (future features labelled `Q1 — not implemented`), H1–H10
  strip (H9 Sub / H10 Center owner-observed note), Canvas response graph,
  read-only channel detail + scrollable PEQ list, diagnostics grid with
  copyable sanitized log. Unknown values render as `unknown`, never zeros.
- `tests/test_backend.cpp` — see Tests above.
- `scripts/build.sh`, `scripts/screenshot-smoke.sh` — build / Xvfb captures.

## AppImage packaging (Q0-03)

The packaged artifact is `ZAC-Studio-Qt-x86_64.AppImage` (SHA-256
`83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`, 33,761,784 bytes), built on
Debian 12 bookworm / Qt 6.4.2 (min bundled `GLIBC_2.35`) with the pinned linuxdeploy + Qt plugin
toolchain. Artifact copy for private owner testing:
`/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-x86_64.AppImage` (+ `.sha256`).

```bash
./ZAC-Studio-Qt-x86_64.AppImage --software          # safe software renderer
QT_QUICK_BACKEND=software ./ZAC-Studio-Qt-x86_64.AppImage
./ZAC-Studio-Qt-x86_64.AppImage                     # normal launch (GPU path NOT_RUN)
./ZAC-Studio-Qt-x86_64.AppImage --appimage-extract-and-run --software   # FUSE-free
```
Packaging recipe, bundle inventory, ABI and smoke results:
`docs/architecture/q0-03-appimage-package.md`. Owner Gentoo acceptance/FUSE/udev/GPU checklist:
`docs/q0-gentoo-acceptance.md`. Packaged software-render screenshots:
`screenshots/packaged/`. No publish/tag/signing; artifact not committed.
See `docs/architecture/q0-02-qt-ui.md` for the UI architecture note.
