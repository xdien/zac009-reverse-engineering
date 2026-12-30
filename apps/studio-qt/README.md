# ZAC Studio — Qt/QML (Q1 workstation; Q0 read-only base preserved)

Native Qt 6.10.2 / QML tuning workstation for ZAC-009 (`MLPH-EV1.03`),
built on the Rust C ABI JSON bridge in `crates/zac009-qtbridge`
(`zac_q0_bridge.h`, incl. the Q1-02 generic service
`zac_q1_command_json`/`zac_q1_state_json`). The Tauri app
(`apps/studio/`) is untouched. **There is still no hardware write
path**: edits are draft-only (Rust `set_*` commands), and every
physical-commit command is refused in Rust with `E_H2_NOT_REQUESTED`
(H2 NOT_REQUESTED). The Q1 UI contract is
`docs/architecture/q1-03-ui.md`; backend contracts are
`q1-02-backend-api.md` / `q1-01-audit-response.md`.

Workspaces: **Tuning** (nominal-response graph with snapshot-vs-draft
overlay, draggable PEQ handles + 31-band table, crossover cutoffs,
levels/delay-raw, revert/copy/undo), **Routing** (H1–H10 × 8 lanes,
0x00/0x64 draft toggles), **Time Alignment** (vehicle schematic,
manual distances → Rust TA preview, DEMO acoustic Auto TA),
**Presets/Backup** (Qt store save/load/rename/delete/export/import/
compare, H1 JSON backup export), **Measurement/Auto EQ/Auto TA**
(CSV/WAV import + DEMO fixture, proposal-only Auto EQ; live capture
NOT_IMPLEMENTED), **Diagnostics** (sanitized log, capabilities/policy,
H1 export entry point).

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
**Connect** (explicit; never automatic, never a silent fallback). A Q1
snapshot (which creates the draft) is taken right after connect.
Simulator mode uses the embedded tracked export-01 fixtures and is
always labelled `SIMULATOR — FIXTURE DATA, NOT HARDWARE`. Real mode
enumerates Linux hidraw read-only and requires an exact `MLPH-EV1.03`
reply; discovered / access-denied / connected-unverified / ready /
error states are shown distinctly (Diagnostics view). In REAL mode the
snapshot is visible and edits go to the draft only — APPLY/restore are
blocked in Rust (`E_H2_NOT_REQUESTED`). No hardware write, reset, probe
or flashing exists in this build.

### Smoke-only environment variables (not for normal use)

| Variable | Values | Effect |
|---|---|---|
| `ZAC_QT_SMOKE_AUTOCONNECT` | `simulator` \| `real` | Auto-connect after 300 ms (screenshot automation only; default: never) |
| `ZAC_QT_SMOKE_VIEW` | `tuning` \| `routing` \| `ta` \| `presets` \| `measurement` \| `diagnostics` | Open on that workspace tab |
| `ZAC_QT_SMOKE_SIZE` | e.g. `1440x900` | Initial window size |
| `ZAC_QT_SMOKE_DEMO_LABEL` | `1` → `REAL MODE — FIXTURE DEMO, NOT HARDWARE` | Smoke-only labelled fixture state for offline REAL-mode captures; never default, never hardware |
| `ZAC_QT_SMOKE_SCENARIO` | `ta` \| `presets` \| `measurement` \| `tuning-h6` | Run a real sequenced DEMO workflow before capture (screenshot harness only) |
| `ZAC_QT_SMOKE_CHANNEL` | `0`–`9` | Select channel before capture (screenshot harness only) |

## Tests

```bash
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  ./apps/studio-qt/build/zac009-qt-tests -v1
# or via CTest:
cd apps/studio-qt/build && ctest --output-on-failure
```

`tests/test_backend.cpp` (QtTest, `QTEST_MAIN`, 26 cases) drives the actual
static bridge through `Backend`: Q0 (simulator connect → snapshot,
disconnect clearing, transport-switch stale clearing, invalid mode,
real-connect structured error with no fallback, channel/response/generation
coherence, diagnostics/list-devices, meta-object no-write contract, QML
load) plus Q1-03 (async bridge request ids + generation guards, draft
edit → draft response → undo, distinct H9/H10 draft series, routing →
TA → preset → H1 flows over the real service, forbidden APPLY refused in
Rust, no stale overload after reconnect, workspace navigation, resize at
1280×720/1920×1080, accessibility names) plus Q1-03b (clock/toolbar fit at
both sizes, LPF full digits + no wheel change, 31-band PEQ ListView
reachability + graph sync, routing H10/toggles, TA H10 + delay-ms column +
row highlight, DEMO measurement/Auto-EQ workflow + disabled Live capture,
populated preset rows/actions). Unsupported firmware is covered
by the Rust bridge test seam (`crates/zac009-qtbridge/tests/bridge_offline.rs`);
there is no C++ seam for it. Offline Rust tests additionally prove zero
A1/write frames.

## Screenshots (software-render smoke)

Q1-03b (all workspaces at 1280×720 and 1920×1080 with populated DEMO
workflows under an isolated HOME — TA distances + Rust preview, two saved
presets, DEMO measurement + Auto EQ proposal/overlay — plus tuning-H6
distinct-channel proof, disconnected, and the labelled
`REAL MODE — FIXTURE DEMO, NOT HARDWARE` state):

```bash
bash apps/studio-qt/scripts/screenshot-smoke-q1.sh
# -> screenshots/q1/
```

Q0 (preserved):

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
  READ-ONLY badge, timestamp), simulator/real banners, six workspaces (Tuning, Routing, Time Alignment, Presets / Backup,
  Measurement / Auto EQ / Auto TA, Diagnostics), H1–H10
  strip (H9 Sub / H10 Center owner-observed note), Canvas response graph,
  draft channel editor (PEQ/crossover/levels), diagnostics grid with
  copyable sanitized log. Unknown values render as `unknown`, never zeros.
  Q1-07: stale-generation edits are refused (`E_STALE_GENERATION` /
  `E_MISSING_GENERATION`), the Q1 snapshot is frozen against Q0 refresh,
  absent HPF/LPF traces are not drawn, and a dirty draft asks before
  disconnect/switch/close.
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

## Q1 release candidate (Q1-05, remediated Q1-07)

The Q1 artifact is `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` (fresh build;
exact byte size + SHA-256 in `docs/architecture/q1-05-release-report.md`
and `docs/architecture/q1-07-remediation.md`). Build (bookworm/Qt 6.4.2
container, `dist-q1` output):

```bash
docker exec q0-bookworm bash -lc 'export HOME=/home/xdien CARGO=/usr/local/cargo/bin/cargo CARGO_TARGET_DIR=/tmp/q1-cargo-bookworm PATH=/usr/local/cargo/bin:$PATH; cd /src && bash apps/studio-qt/scripts/build-appimage.sh /src/apps/studio-qt/dist-q1'
```

Six workspaces: Tuning (Rust nominal-model graph + draft editor), Routing,
Time Alignment, Presets/Backup (+ H1 export), Measurement/Auto EQ (+ live
capture `NOT_IMPLEMENTED`), Diagnostics. Q1 docs: `docs/q1-user-manual.md`,
`docs/q1-handoff-report.md`, `docs/q1-gentoo-acceptance.md`,
`docs/q1-h1-export-guide.md`, `docs/architecture/q1-0{1,2,3,4,5}-*.md`.
The Q0 artifact above remains the rollback copy and must not be overwritten.
Platform plugins bundled: xcb/offscreen/minimal (no Wayland plugin —
Wayland hosts run via XWayland; see `packaging/AppRun`).
