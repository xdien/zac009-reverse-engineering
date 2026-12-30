# Q1 — Gentoo launch, troubleshooting and owner acceptance checklist

Artifact: `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` — SHA-256
`f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4`,
34,748,920 bytes. Built on Debian 12 bookworm / Qt 6.4.2; measured min
bundled `GLIBC_2.35`. Q0 rollback artifact preserved alongside:
`ZAC-Studio-Qt-x86_64.AppImage` (33,761,784 B,
`83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`) plus the
rollback-named copy `ZAC-Studio-Qt-Q0.1.0-x86_64.AppImage`.

Independent Q1-15 final re-review recorded **GATE-Q1-OFFLINE PASS**
(`docs/architecture/q1-review-r5.md`, offline gate only). Owner-reported
PASS recorded 2026-12-30: app launched, connected to real device, read
parameters, no write — see `docs/q1-owner-acceptance.md` (checklist lines
below not individually enumerated). This build has so far been smoke-tested
only on the build host under Xvfb **software rendering**. Gentoo/GPU/Wayland/FUSE runtime and all real
hardware checks are **PENDING_OWNER / NOT_RUN** — nothing below is claimed
verified on Gentoo. The Q0 notes this builds on:
[`q0-gentoo-acceptance.md`](q0-gentoo-acceptance.md) (Q0 owner-reported
PASS, unchanged).

## 1. Verify, launch (non-root) and fallbacks

```bash
sha256sum -c ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage.sha256
chmod +x ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage            # normal renderer
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage --software # software renderer (recommended first run)
QT_QUICK_BACKEND=software ./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage   # equivalent
```

Run as your normal user — never root, never `sudo`. AppRun sets
`LD_LIBRARY_PATH`, `QT_PLUGIN_PATH`, `QML2_IMPORT_PATH` from the AppDir;
no downloads/installs; default state disconnected (simulator only when
explicitly chosen).

### FUSE fallback

```bash
ls -l /dev/fuse; command -v fusermount || command -v fusermount3
modprobe fuse 2>/dev/null || true
# FUSE-free fallback (verified path):
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage --appimage-extract-and-run --software
# or extract once and run AppRun directly:
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage --appimage-extract
./squashfs-root/AppRun --software
```

Do not make `/dev/fuse` world-writable or run the GUI as root to work
around mount errors; use extract-and-run.

### glibc/ABI checks

Bundled libs require up to `GLIBC_2.35`; host provides
glibc/loader, X11/Wayland, GL/EGL/XCB, D-Bus, fonts.

```bash
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage --appimage-extract >/dev/null
readelf --version-info squashfs-root/usr/bin/ZAC-Studio-Qt | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1
ldd squashfs-root/usr/bin/ZAC-Studio-Qt | grep 'not found' || echo 'no unresolved libs'
QT_DEBUG_PLUGINS=1 QT_QUICK_BACKEND=software ./squashfs-root/AppRun --software
```

glibc < 2.35 is a hard incompatibility; record `ldd --version`. Musl
hosts are unsupported by this glibc build.

### Rendering/session

- Software path first: `--software` / `QT_QUICK_BACKEND=software`.
- If normal mode is blank/crashes on Wayland/Plasma, record
  `XDG_SESSION_TYPE`, `WAYLAND_DISPLAY`, GPU/driver; try
  `QT_QPA_PLATFORM=xcb` or software mode. Normal-GPU rendering is NOT_RUN
  from the build host — this checklist is how it gets verified.
- Headless: `xvfb-run -s '-screen 0 1920x1200x24' env QT_QUICK_BACKEND=software … --software`.
  Capture the window (not the root), wait for first paint.

## 2. Real USB HID (least-privilege udev, `0483:5750`)

Q1 REAL mode uses the same read-only hidraw backend as Q0 (exact firmware
`MLPH-EV1.03` gate, no simulator fallback). It has **not** been validated
by this offline packaging work; real-device evidence is gate H1
(`PENDING_OWNER`, see [`q1-h1-export-guide.md`](q1-h1-export-guide.md)).

```bash
lsusb -d 0483:5750   # discovery only; opens nothing
ls -l /sys/class/hidraw/ /dev/hidraw*
```

Narrow rule (avoid broad `MODE="0666"`; tighten any pre-existing all-STM32
`0483` rule if present). `/etc/udev/rules.d/70-zac009.rules`:

```udev
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5750", MODE="0660", GROUP="plugdev"
# elogind alternative (active local seat only):
# SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5750", TAG+="uaccess"
```

```bash
getent group plugdev || groupadd -r plugdev
usermod -aG plugdev "$USER"      # re-login required
udevadm control --reload-rules
udevadm trigger --action=add --subsystem-match=hidraw
udevadm info -a -n /dev/hidrawX | grep -E 'idVendor|idProduct|bcdDevice|product|bInterfaceNumber'
stat -c '%A %U:%G %n' /dev/hidrawX
```

Expected identity: VID `0483`, PID `5750`, bcdDevice `0200`, product
`Audio_Equipment`, interface `00`. Without permission the UI must surface
access-denied — never fall back to simulator. **No hardware writes, ever,
in Q1** (H2 `NOT_REQUESTED`).

## 3. Owner acceptance checklist (GATE-Q1-OWNER) — PENDING_OWNER

Do this on the Gentoo desktop; stop on anything unexpected. Record
PASS/FAIL per line; H2 remains `NOT_REQUESTED` regardless.

1. [ ] `sha256sum -c` matches `f72109cb…1bf4`; `chmod +x`.
   Result: ______ (expected bytes 34,748,920)
2. [ ] Normal launch `./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage`; save terminal
   output; note responsiveness vs `--software` at your real screen size
   (1280×720 and/or 1920×1080). Result: ______
3. [ ] Software launch `--software` (and FUSE fallback
   `--appimage-extract-and-run --software` if FUSE is unavailable).
   Result: ______
4. [ ] Simulator workflow: connect (explicit), Tuning H1/H6 show distinct
   curves; edit EQ/crossover/levels/routing/TA in draft; undo/redo; watch
   nominal-model captions. Result: ______
5. [ ] Presets: save a preset, restart app, reload it; import/export a
   preset file; confirm no hardware write occurs. Result: ______
6. [ ] Measurement: load DEMO measurement, run Auto EQ propose + preview
   into draft, undo; confirm “predicted ≠ re-measured” labelling.
   Result: ______
7. [ ] With stable DSP power, plug USB; `lsusb -d 0483:5750`; apply/check
   the udev rule above. Result: ______
8. [ ] REAL mode: confirm `0483:5750`, firmware `MLPH-EV1.03`, **no
   simulator fallback** on failure. (Only if you explicitly authorize the
   read-only H1 interrogation: export H1 and compare per-channel raw vs
   GUI — see the H1 guide. Otherwise stop after discovery.)
   Result: ______
9. [ ] Confirm REAL draft edits change only the preview (APPLY blocked),
   unplug/replug error handling is sane, and Q0 AppImage still works.
   Result: ______
10. [ ] Owner decision: Q1 PASS / FAIL: ______
    H1 status: ______ · H2: NOT_REQUESTED (unchanged)

## 4. Packaging notes

See [`architecture/q1-05-release-report.md`](architecture/q1-05-release-report.md)
for artifact hash/size, pinned tool SHAs, bundle inventory, ABI, smoke
evidence and known limitations. No public release, tag, signing, or
project license decision was made (owner legal review pending).
