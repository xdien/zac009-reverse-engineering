# ZAC Studio Q0 — Final handoff report (Qt6/QML migration)

Branch: `feature/qt-qml-frontend` (not merged into `dev`/`main`; Tauri app preserved untouched).
Offline gate: **PASS** (`docs/architecture/q0-review.md`, independent reviewer, no Blocker/High/Medium;
8 non-blocking Lows). Owner gate: **PENDING_OWNER** (Gentoo workstation acceptance required).
Hardware: **H1 not supported by evidence yet** (hidraw backend implemented/tested only against mock
and simulator; no physical open); **H2 NOT_REQUESTED** (no write path exists).

## Artifact (private test copy; not committed/published/tagged/signed)
- Path: `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-x86_64.AppImage`
- Size: **33,761,784 bytes (32.20 MiB)**
- SHA-256: **`83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`**
  (sidecar `.sha256` in the same directory)
- Source baseline: `dev` `492e9ac` (Phase 6 accepted); Q0 commits on `feature/qt-qml-frontend`:
  `7ae05a1` hidraw backend, `72e8725` C ABI bridge, `cf1bf90` architecture notes, `3dac153` Qt/QML
  workstation, `5db7420` Qt tests, `17b1c3c` UI screenshots, `e44eb71` packaging/docs, `dce3976`
  independent review.
- Build baseline/toolchain: Debian 12 bookworm container (glibc 2.36), **Qt 6.4.2**, rustc/cargo
  1.101.0 (installed by rust image), CMake 3.25.1, Ninja, pinned linuxdeploy `07333c6` +
  linuxdeploy-plugin-qt `9b9fca1` + linuxdeploy-plugin-appimage (SHAs in
  `docs/architecture/q0-03-appimage-package.md`). Measured bundled min ABI: max `GLIBC_2.35`.
  Exact reproduction command/recipe is in that report.

## What was built (Q0 only)
- `crates/zac009-usb/src/linux_hidraw.rs`: safe-std Linux hidraw backend (read-only sysfs/uevent
  enumeration; O_RDWR|NONBLOCK|CLOEXEC|NOFOLLOW open; 65-byte `[0x00]+64` report writes; 64-byte
  reads; bounded scoped workers; no unsafe/ioctl/retries; PermissionDenied → AccessDenied).
- `crates/zac009-qtbridge` (+ `zac_q0_bridge.h`): C ABI JSON bridge; read-only sessions only;
  explicit simulator fixtures vs real USB HID (`0483:5750`, exact `MLPH-EV1.03` gate);
  `zac_q0_init/free/list_devices/connect_json/disconnect/snapshot/diagnostics`; snapshot H1–H10
  decoded values/status/evidence, unknown=null+status, H9 Sub/H10 Center owner-observed, sanitized
  logs.
- `apps/studio-qt/`: CMake Qt6 app (`Backend` QObject on worker QThread with generation guard) +
  QML dark graphite workstation (toolbar mode/device/connect/status/firmware/READ-ONLY; simulator
  banner; H1–H10 strip; log-frequency Canvas response graph calculated/not measured; read-only
  detail + PEQ list; Diagnostics copyable log; Q1 features explicitly not implemented; no write
  controls). `AppRun` supports normal and `--software`; FUSE-free `--appimage-extract-and-run`.

## Verification summary (independent reviewer re-ran)
- Rust: `cargo fmt --check` clean; clippy `-D warnings` pass; workspace tests **365 passed / 0
  failed**; Python **308 OK (skipped=7)**; `git diff --check` clean; Tauri diff vs `492e9ac` empty.
- Qt tests rebuilt/run: **10 passed / 0 failed** (`QT_QPA_PLATFORM=offscreen
  QT_QUICK_BACKEND=software`), including real `Main.qml` load + no-write-slot meta-object/source scan.
- Safety: recording-transport bridge tests assert every outgoing frame across connect/snapshot/
  reconnect/disconnect/transport-switch/error is A2 query, **never A1/write**; bridge/C++ expose no
  write/apply/send API. Simulator explicitly selected/labelled, never auto-connected or fallback;
  real failure returns structured error; unknown fields null+status.
- AppImage: hash/size recomputed; `--appimage-extract`, `ldd`/`readelf`, bundle inventory
  (libqxcb/offscreen/minimal, QML Controls/Layouts/Window/Templates/Shapes/QtQml, Qt6.4.2 libs,
  licenses); clean-env software smoke from actual AppImage (disconnected, simulator, diagnostics,
  `--software`, extract-run) rendered real UI; screenshots committed under
  `apps/studio-qt/screenshots/packaged/` and UI captures under `apps/studio-qt/screenshots/`.
- NOT_RUN / not claimed: Gentoo runtime/glibc/FUSE/session; normal GPU/default renderer and Wayland;
  physical USB/HID discovery/connect/read (no device, no H1 authorization); reviewer bookworm
  rebuild (delivered artifact verified, host Qt 6.10 build re-run).
- Non-blocking Lows L1–L8 documented in `docs/architecture/q0-review.md` (e.g. in-artifact
  NOTICE.txt Qt version label says 6.10.2 though bundle is 6.4.2; simulator combo preselected while
  disconnected; no task-board rows at review time — records updated here; screenshot script
  ImageMagick 7 note).
- Safety/source restrictions: no hardware/USB/HID/device-node access during build/test; no publish,
  tag, signing, store upload, CI credential changes, project license decision, or Tauri edits.

## Documentation map
- Architecture/baseline/bridge contract/backlog: `docs/architecture/q0-01-baseline-architecture.md`,
  `docs/architecture/q0-02-qt-ui.md`
- Package/ABI/bundle/tool pins/smoke: `docs/architecture/q0-03-appimage-package.md`
- Independent review + Lows: `docs/architecture/q0-review.md`
- Gentoo run/FUSE/udev/GPU troubleshooting + owner checklist: `docs/q0-gentoo-acceptance.md`
- App build/run/tests: `apps/studio-qt/README.md`

## Owner next steps (GATE-Q0-OWNER)
1. Power on Gentoo; follow `docs/q0-gentoo-acceptance.md` §3.
2. Verify SHA-256, launch `--software` (and normal mode, recording terminal output), confirm
   workstation/simulator graph/channel selection/resize/diagnostics.
3. Plug DSP (no write testing), verify discovery `0483:5750` and hidraw permissions; choose Real mode
   only if H1 read-only authorization is explicit; otherwise stop after discovery and request
   authorization before any query. H2 remains NOT_REQUESTED.
4. Save logs/screenshots; owner chooses PASS/FAIL for Q0. Do not start Q1/full migration until owner
   acceptance and separate authorization.

## Pre-owner Gentoo runtime check (post-handoff, headless only)
The artifact was copied to `xdien@100.113.212.132:~/Downloads/zac-studio-0.1.0/` over NetBird;
`sha256sum -c` passed on Gentoo (glibc 2.44). A headless Xvfb software-rendering smoke from the
actual AppImage on Gentoo (`--software`, `ZAC_QT_SMOKE_AUTOCONNECT=simulator`, isolated HOME/XDG)
rendered the simulator workstation correctly (screenshot
`apps/studio-qt/screenshots/packaged/G-gentoo-xvfb-software.png`). No desktop/GPU/Wayland or
hardware/USB/HID access was performed; **owner acceptance remains PENDING_OWNER**.

**GATE-Q0-OWNER:** **PASS (owner-reported, 2026-12-30)** — owner confirmed on Gentoo that the app
ran and connected successfully to the real amplifier, displaying the correct firmware `MLPH-EV1.03`
(`docs/q0-owner-acceptance.md`). This is owner-reported, not independently instrumented; full §3
checklist lines not separately enumerated. **H1:** discovery/connection + firmware read-only
identification owner-confirmed; full export checklist not separately recorded. **H2: NOT_REQUESTED.**

Final status: **Q0 offline PASS / Gentoo owner acceptance PASS (owner-reported) / H1 connection+firmware owner-confirmed (full export not separately recorded) / H2 NOT_REQUESTED**.
