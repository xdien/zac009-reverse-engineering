# Q0-03 — ZAC Studio Qt6/QML AppImage package report

Baseline branch: `feature/qt-qml-frontend` from `dev` `492e9ac` (Phase 6 accepted).
Artifact: `ZAC-Studio-Qt-x86_64.AppImage` — **33,761,784 bytes (32.20 MiB)**, SHA-256
`83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`.
Delivered private test copy: `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-x86_64.AppImage`
and `.sha256`. Not committed, not published, no tag, no signing.

## Build baseline and ABI (important)
The final artifact was built in a **Debian 12 bookworm container** (`rust:1.88-bookworm` image,
glibc 2.36) with **Qt 6.4.2** packages and the rustup toolchain it installed (1.101.0), using CMake
3.25.1 and Ninja 1.11.1 (Debian packages). This deliberately minimizes host glibc demands compared with building on the
Ubuntu 26.04 host (glibc 2.43). Measured on the extracted artifact:
- Highest `GLIBC_*` symbol required by any bundled binary/library: **GLIBC_2.35**.
- No `ldd` missing system libraries on the build/smoke host.
- Host-provided (not bundled): glibc/loader, X11/Wayland session, GL/EGL/XCB/X11 libs, GPU drivers,
  D-Bus, fontconfig/system fonts, kernel FUSE. Qt6 libs, Qt plugins, QML modules, GLib, and Qt
  dependency libs are bundled under `usr/lib`.
- This is **not** a claim of universal Gentoo compatibility; owner must run the acceptance test on
  their Gentoo glibc/session. A musl host is not supported by this glibc AppImage.

Exact build recipe (reproducible; pinned tool SHAs checked by script):
```bash
docker run -d --name q0-bookworm \
  -v /home/xdien/workspaces/zac-studio-worktrees/qt-qml:/src \
  -v /home/xdien/.cache:/home/xdien/.cache -w /src rust:1.88-bookworm sleep infinity
docker exec q0-bookworm bash -lc 'apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
  qt6-base-dev qt6-declarative-dev qt6-declarative-dev-tools \
  qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts \
  qml6-module-qtquick-window qml6-module-qtquick-templates qml6-module-qtquick-shapes \
  qml6-module-qtqml-workerscript qml6-module-qtqml-models qt6-qpa-plugins libqt6svg6 \
  cmake ninja-build patchelf file libgl1-mesa-dev libxkbcommon-dev'
docker exec q0-bookworm bash -lc 'cd /src && CARGO_TARGET_DIR=/tmp/q0-cargo-bookworm /usr/local/cargo/bin/cargo fetch'
docker exec q0-bookworm bash -lc 'export HOME=/home/xdien CARGO=/usr/local/cargo/bin/cargo CARGO_TARGET_DIR=/tmp/q0-cargo-bookworm PATH=/usr/local/cargo/bin:$PATH; cd /src && bash apps/studio-qt/scripts/build-appimage.sh /src/apps/studio-qt/dist-bookworm'
```
The script links C++ to the Rust staticlib `libzac009_qtbridge.a` (read-only bridge), uses
`linuxdeploy` + `linuxdeploy-plugin-qt` + `linuxdeploy-plugin-appimage`:
- linuxdeploy `1-alpha` git `07333c6`, SHA-256 `36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62`
- linuxdeploy-plugin-qt `1-alpha` git `9b9fca1`, SHA-256 `cfc1055b2b9dbc08412b579f20990b7b41a17b61beaa5847dc9477c96c9e9617`
- linuxdeploy-plugin-appimage, SHA-256 `31e9f25d8f6169cd27cf443facf36232f95a47dd890b007adcda375cacc1b098`
The host-only script produces a Ubuntu-glibc build when run directly on the dev host; the delivered
artifact is the bookworm-container build above. No signing, no upload, no network at app launch.

## Bundle contents inspected (extracted AppImage)
- `AppRun` (supports normal launch and **`--software`**, setting `QT_QUICK_BACKEND=software` before
  Qt init; also `QT_QUICK_BACKEND=software ./...AppImage`); sets AppDir-relative `LD_LIBRARY_PATH`,
  `QT_PLUGIN_PATH`, `QML2_IMPORT_PATH`/`QML_IMPORT_PATH`; no downloads/installs.
- `usr/plugins/platforms`: `libqxcb.so`, `libqoffscreen.so`, `libqminimal.so`.
- `usr/qml`: `QtQuick/{Controls,Layouts,Window,Templates,Shapes,...}`, `QtQml/{Models,WorkerScript,...}`.
- `usr/lib`: bundled Qt 6.4.2 (`libQt6Quick`, `libQt6QuickControls2`, `libQt6Qml`, `libQt6Gui`,
  `libQt6Core`, ...), GLib/GStreamer/Qt dependency libs; Rust bridge linked into executable.
- `usr/share/zac-studio/qml/Main.qml` (inspectable QML source; binary loads embedded qrc resource).
- `usr/share/licenses/zac-studio-qt/`: `Qt-LGPL-3.0.txt`, `Qt-GPL-3.0.txt`, Qt package
  `*-copyright.txt`, and `NOTICE.txt`. This is a **private test artifact**; project licensing
  decision is not made here and owner legal review is pending. linuxdeploy tools are build-time
  only and not redistributed.
- No GPU driver binaries bundled; host GL/EGL/X11 intentionally excluded.

## Packaged-artifact smoke (actual AppImage, software rendering)
Run on dev host with Xvfb, isolated HOME/XDG, `env -i ... QT_QUICK_BACKEND=software QT_QPA_PLATFORM=xcb`:
1. `AppImage --software` disconnected: window 1280×720, simulator not connected; PASS.
2. `ZAC_QT_SMOKE_AUTOCONNECT=simulator AppImage --software` (smoke-only env; default app stays
   disconnected): ZAC Studio Q0 workstation rendered; simulator banner `SIMULATOR — FIXTURE DATA,
   NOT HARDWARE`, H1–H10 strip, PEQ curve graph, detail panel; PASS (screenshot inspected).
3. Same + diagnostics view: Diagnostics rendered; PASS.
4. `QT_QUICK_BACKEND=software AppImage --appimage-extract-and-run` simulator: rendered; PASS.
Screenshots from the packaged artifact are committed at:
`apps/studio-qt/screenshots/packaged/{A-disconnected,B-simulator,C-diagnostics,D-extract-run-simulator}.png`.
Notes: screenshots are real X11 software-rendered windows at 1280×720; default/normal GPU launch,
Wayland, Gentoo glibc/session, and physical HID were **NOT_RUN** here (no Gentoo/GPU device and no
hardware access authorized); no claim is made for those.
The smoke environment was `env -i` with minimal PATH and AppDir-first library paths; ldd output from
the extracted artifact resolved Qt6 to the bundled `usr/lib` paths (no host Qt).

## Safety / restrictions
- Bridge/UI are read-only: no A1/write path exists; simulator explicitly labelled; real mode uses
  `LinuxHidrawBackend` with exact `MLPH-EV1.03` firmware gate and is unverified on hardware (H1
  authorization required). No hardware/device-node access was performed for packaging or tests.
- Tauri frontend and Rust tests untouched; existing 365 Rust tests + 10 Qt tests pass on build.
- No public release, tag, signing, upload, or license decision.

## Known limitations / NOT_RUN
- **Normal GPU/default rendering** on Gentoo/Wayland: NOT_RUN (only Xvfb software path verified).
- **Gentoo runtime/glibc/FUSE/desktop idle**: NOT_RUN; glibc min measured 2.35; owner acceptance test
  required. Musl unsupported.
- Real USB discovery/hidraw read-only open: **NOT_RUN** (no physical access; requires owner approval
  and H1 gate; `lsusb` discovery only is in owner checklist). Firmware/interface/report-ID remain
  hardware-unverified until H1.
- `Q0` scope only: no Q1 edits/writes, no Auto EQ/TA UI, no presets/backup UI; those are marked
  not implemented.
- UI timestamp minor clipping at 1280×720 and nominal filter-response approximation documented in
  `q0-02-qt-ui.md`.
- AppImage file is unsigned; no SBOM/CHANGELOG in Q0; Q1 backlog in architecture notes.
