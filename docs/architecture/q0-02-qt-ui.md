# Q0-02 — Qt6/QML native application, Qt tests, software-render screenshots

**Slice:** Q0-02 Qt UI on branch `feature/qt-qml-frontend` (base `cf1bf90`,
which includes `7ae05a1` hidraw backend and `72e8725` Rust↔Qt bridge).
Tauri app untouched. No hardware/USB/HID/device-node access was performed;
no writes, publication or signing. AppImage packaging is deferred to Q0-03.

## 1. What was built

`apps/studio-qt/` — a native Qt 6.10.2 app (`ZAC-Studio-Qt`) linking the
existing Rust staticlib `libzac009_qtbridge.a` from
`crates/zac009-qtbridge` (crate-types `staticlib`+`rlib`+`cdylib` already
configured; header `crates/zac009-qtbridge/zac_q0_bridge.h`). No protocol or
business logic was reimplemented in C++/QML (see §2). CMake/Ninja finds
`Qt6` components `Core Gui Qml Quick QuickControls2 Test`; QML is embedded
via `qml/resources.qrc`. No new third-party dependencies.

| File | Role |
|---|---|
| `CMakeLists.txt` | Qt6 app + test targets; imported `zac009_qtbridge` staticlib (`-DZAC_Q0_BRIDGE_LIB=…` override, else repo/`CARGO_TARGET_DIR`/`/tmp/q0-cargo` lookup) |
| `src/main.cpp` | `QGuiApplication`, Basic QuickControls style, `backend` context property, smoke-only env vars |
| `src/backend.{h,cpp}` | Thin `Backend` QObject (see §2) |
| `qml/Main.qml`, `qml/resources.qrc` | Dark graphite read-only workstation (see §3) |
| `tests/test_backend.cpp` | QtTest executable `zac009-qt-tests` (see §4) |
| `scripts/build.sh` | cargo build (qtbridge) → CMake configure → build |
| `scripts/screenshot-smoke.sh` | Xvfb + software-render captures (see §5) |
| `README.md` | exact build/run/test commands, gated real-mode semantics |
| `screenshots/*.png` | verified captures (§5) |

## 2. Bridge binding decision (thin C++/C ABI wrapper)

CXX-Qt remains undeployable here for the reasons recorded in
`q0-01-baseline-architecture.md` §2 (not installed, offline). Instead the
C++ side is a deliberately thin presentation/threading shim:

* `Backend` calls only `zac_q0_init/free/list_devices/connect_json/
  disconnect/snapshot/diagnostics`; returned strings are copied then freed
  with `zac_q0_free`; NULL or non-object JSON becomes a GUI-thread error
  string, never a crash.
* **Threading:** all blocking bridge calls run on one dedicated worker
  `QThread` (serial, matching the bridge mutex). The GUI thread only
  dispatches via queued invocation and applies results from a queued
  signal. A monotonically increasing generation is stamped on every
  request; results from older generations (after disconnect or transport
  switch) are dropped without touching display state. `busy` is cleared
  only by the current generation's result.
* **Clearing rule:** connect, disconnect and transport switch clear the
  displayed snapshot, diagnostics, selection, identity and log on the GUI
  thread *immediately*, before the worker call returns. The bridge itself
  also clears session data first (Q0-01 §4), so stale channel data cannot
  be shown for a new mode.
* **No write surface:** `Backend` exposes only `requestConnect`,
  `requestConnectJson` (test seam), `requestDisconnect`, `requestSnapshot`,
  `requestDiagnostics`, `requestListDevices`, `selectChannel`,
  `copyLogToClipboard`, plus read-only properties. The Qt test scans the
  meta-object and fails if any write/apply/send-like or otherwise
  unreviewed public method appears. QML contains no Slider/SpinBox/
  TextField/CheckBox/Switch/Dial (enforced by the QML test's source scan).

## 3. UI behaviour

* Default launch: **disconnected**, empty workstation, explicit mode
  selector (`Simulator (fixtures)` / `Real USB HID`). No auto-connect.
  Optional `ZAC_QT_SMOKE_AUTOCONNECT=simulator|real`,
  `ZAC_QT_SMOKE_VIEW=diagnostics`, `ZAC_QT_SMOKE_SIZE=WxH` exist only for
  the screenshot script; normal launches set none of them.
* Toolbar: mode selector (disabled while connected — switch via Disconnect
  semantics: changing the selector while connected disconnects), Connect/
  Disconnect, Refresh, List USB (real mode only), status, firmware,
  `READ-ONLY` badge, wall-clock timestamp of last applied snapshot.
* Banners: simulator always shows `SIMULATOR — FIXTURE DATA, NOT HARDWARE`;
  disconnected banner shows the distinct connection state/error; real mode
  shows source/transport from the bridge snapshot only.
* Persistent H1–H10 strip: labels from the bridge, per-channel gain/mute
  summary or `unknown`, H9 `Sub*` / H10 `Center*` with the owner-observed
  (not manufacturer-confirmed) note. Clicking selects; switching transport
  or disconnecting clears selection to none.
* Frequency-response panel: Canvas, log 20 Hz–20 kHz × −24…+24 dB, grid,
  legend, gold per-band gain markers. Curve = cascade of RBJ peaking-biquad
  magnitude approximations (nominal Fs 48 kHz) over the selected channel's
  decoded PEQ bands — labelled `CALCULATED FILTER RESPONSE (NOMINAL) — NOT
  ACOUSTIC MEASUREMENT`, plus `SIMULATOR FIXTURE — ILLUSTRATIVE, NOT
  MEASURED` in simulator mode. Assumptions are stated in the panel code:
  the device DSP transfer function is not claimed; adjacent 1/3-octave
  bands overlap so the sum can exceed any single band gain.
* Selected-channel detail (read-only): data status, gain, mute/enabled,
  polarity, delay, HPF/LPF, PEQ band count, unknown-records status, an
  evidence line separating RAM readback from ACK/DSP-effect/persistence,
  and a scrollable monospace PEQ list (`#i freq · gain · Q [status]`,
  formatted in C++). Null/unknown fields render as `unknown`, never 0.
* Diagnostics: connection state, mode, VID:PID, serial, transport, firmware,
  read-only flag, session state (`connected + queried (ready)` only when
  ready), source, timestamp, error, status; warnings/limitations from the
  snapshot; copyable sanitized log (read-only `TextArea` + Copy log button
  via `QClipboard`); read-only USB discovery summary.
* Nav: Workstation / Diagnostics. Future features are a static
  `Presets / Write / Limiter: Q1 — not implemented` label — no inert fake
  buttons claiming to work.

## 4. Verification

Qt tests (`QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software`,
`apps/studio-qt/build/zac009-qt-tests`): **10 passed, 0 failed**
(`initTestCase`, `noWriteSlotExposed`, `defaultDisconnected`,
`simulatorConnectSnapshot`, `switchModeClearsStale`, `invalidModeRejected`,
`realConnectNoHardwareStructured`, `diagnosticsAndListDevices`,
`qmlLoadsSimulatorBannerAndReadOnly`, `cleanupTestCase`).
`realConnectNoHardwareStructured` asserts a structured
`no_device`/`usb_detected`/`access_denied`/`error` state with no simulator
fallback on this host; on a host with a verified device it would assert the
read-only `ready` state instead. Unsupported firmware has no C++ seam and
remains covered by the Rust bridge tests. Rust gates unchanged:
`cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`,
`cargo test --workspace` (365), `git diff --check`, Tauri diff empty.

## 5. Screenshots (actual, software-rendered)

Captured with the committed `scripts/screenshot-smoke.sh` under Xvfb
1920×1200 with `QT_QUICK_BACKEND=software QT_QPA_PLATFORM=xcb`, window
geometry confirmed via `xdotool getwindowgeometry`, images inspected
visually (non-blank, text+graph rendered, simulator label visible):

| File | Geometry | Content |
|---|---|---|
| `01-disconnected-1280x720.png` | 1280×720 | default disconnected, all channels `unknown` |
| `02-simulator-workstation-1280x720.png` | 1280×720 | simulator connected, H1 selected, curve + detail + PEQ list |
| `03-diagnostics-1280x720.png` | 1280×720 | Diagnostics tab, `0483:5750` / `ZAC009-SIMULATOR`, sanitized log |
| `04-simulator-1440x900.png` | 1440×900 | simulator workstation enlarged |
| `05-resized-back-1280x720.png` | 1280×720 | same window resized back via `xdotool windowsize` |

Known cosmetic limitation: at 1280×720 the toolbar's right-most timestamp
is partially clipped by the window edge (status/firmware/READ-ONLY remain
visible). Tracked as a follow-up polish item, not a functional defect.

## 6. Limitations / deferred

Real hidraw behaviour remains unverified until hardware gate H1 (report-ID
byte, interface number, OS permissions) — the UI surfaces bridge states
honestly and adds no probing of its own. No AppImage yet (Q0-03). 1920×1080
was not separately captured; 1440×900 plus the resize-back capture cover
the layout-resize requirement, and the layout is fully anchor/layout-driven
with a 1024×600 minimum window size.
