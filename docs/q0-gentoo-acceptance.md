# Q0 — Gentoo startup, troubleshooting and owner acceptance checklist

Artifact: `ZAC-Studio-Qt-x86_64.AppImage` — SHA-256
`83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`, 33,761,784 bytes.
Built on Debian 12 bookworm / Qt 6.4.2; measured min bundled `GLIBC_2.35`. This package has only been
smoke-tested on the build host under Xvfb **software rendering**; Gentoo/GPU/Wayland/FUSE runtime
and all hardware checks are **PENDING_OWNER / NOT_RUN**.

## 1. Verify, launch and fallbacks

```bash
sha256sum -c ZAC-Studio-Qt-x86_64.AppImage.sha256
chmod +x ZAC-Studio-Qt-x86_64.AppImage
# safe software-render launch (recommended first run; AppRun handles --software):
./ZAC-Studio-Qt-x86_64.AppImage --software
# equivalent env form:
QT_QUICK_BACKEND=software ./ZAC-Studio-Qt-x86_64.AppImage
# normal renderer (only if desktop GL/EGL works; Q0 has no GPU crash fix verified on Gentoo):
./ZAC-Studio-Qt-x86_64.AppImage
```
AppRun sets `LD_LIBRARY_PATH`, `QT_PLUGIN_PATH`, `QML2_IMPORT_PATH` from the AppDir; it performs no
downloads/installs and does not require root. Default app state is disconnected — the simulator is
only connected when explicitly chosen in the UI.

### FUSE
The type-2 runtime needs a working FUSE mount. Gentoo:
```bash
modprobe fuse 2>/dev/null || true
ls -l /dev/fuse
command -v fusermount || command -v fusermount3   # install a package providing fusermount if absent
# FUSE-free fallback (works with bundled Qt; no mount needed):
./ZAC-Studio-Qt-x86_64.AppImage --appimage-extract-and-run --software
# or extract once:
./ZAC-Studio-Qt-x86_64.AppImage --appimage-extract
./squashfs-root/AppRun --software
```
OpenRC/systemd: no special init integration is required for the app; init only matters for udev
rules below. Do not run the GUI as root or make `/dev/fuse` world-writable to work around mount
errors; use the extract-and-run fallback.

### glibc/ABI and missing-library checks
Bundled Qt libs/binary require up to `GLIBC_2.35`; the host provides glibc/loader, X11/Wayland,
GL/EGL/XCB/graphics driver, D-Bus, fonts. If launch fails:
```bash
./ZAC-Studio-Qt-x86_64.AppImage --appimage-extract >/dev/null
readelf --version-info squashfs-root/usr/bin/ZAC-Studio-Qt | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1
ldd squashfs-root/usr/bin/ZAC-Studio-Qt | grep 'not found' || echo 'no unresolved libs'
# clean-env AppRun software smoke with verbose Qt plugin diagnostics if needed:
QT_DEBUG_PLUGINS=1 QT_QUICK_BACKEND=software ./squashfs-root/AppRun --software
```
If `not found`, install the Gentoo package providing that host SONAME (X11/Wayland/GL/EGL/XCB/
fontconfig/glibc); do not copy arbitrary host Qt libs into the AppDir. If glibc is older than 2.35,
that is a hard incompatibility for this build; report exact `ldd --version` and do not bypass it.

### Rendering/session troubleshooting
- First test under X11/Xvfb software path: `QT_QUICK_BACKEND=software`. If software works but normal
  launch paints blank/crashes on Wayland/Plasma, record `XDG_SESSION_TYPE`, `WAYLAND_DISPLAY`, GPU
  driver/CDI; try `QT_QPA_PLATFORM=xcb` or `QT_QUICK_BACKEND=software`. GPU/default path is NOT_RUN
  in Q0 and has no Gentoo claim.
- For headless capture: `xvfb-run -s '-screen 0 1440x900x24' env QT_QUICK_BACKEND=software ... --software`.
- Screenshot/blank window: use `QT_QUICK_BACKEND=software`; capture the window, not the root; wait a
  couple of seconds for first paint; check the simulator banner/read-only labels are visible.

## 2. Real USB HID discovery and udev (least privilege)

Q0 added a Linux `hidraw` backend (read-only session; exact firmware `MLPH-EV1.03` gate). It has
**not** been validated on physical hardware yet (H1 pending owner authorization). Do not open the
device with another vendor tool; do not run config writes. Real mode in the UI exposes only
discovery/connect/read-only snapshot; simulator must be explicitly chosen and is clearly labelled.

- First test discovery without opening anything: plug ZAC-009 in, run `lsusb -d 0483:5750`
  (optional `sys-apps/usbutils`) and `ls -l /sys/class/hidraw/ /dev/hidraw*`.
- Do **not** use broad `MODE="0666"` rules; check whether an existing STM32 rule (e.g.
  `99-platformio-udev.rules` matching all VID `0483`) already grants broad access — prefer a narrow
  rule for this device and tighten broad rules if feasible.
- Add `/etc/udev/rules.d/70-zac009.rules` (hidraw backend; group chosen by you, `plugdev` is common):
  ```udev
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5750", MODE="0660", GROUP="plugdev"
  # systemd-logind/elogind only alternative (active local seat ACL):
  # SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5750", TAG+="uaccess"
  ```
  ```bash
  getent group plugdev || groupadd -r plugdev
  usermod -aG plugdev "$USER"      # or gpasswd -a "$USER" plugdev; re-login required
  udevadm control --reload-rules
  udevadm trigger --action=add --subsystem-match=hidraw
  # OpenRC: rc-service udev reload (if supported) / systemd: systemctl reload systemd-udevd
  udevadm info -a -n /dev/hidrawX | grep -E 'idVendor|idProduct|bcdDevice|product|bInterfaceNumber'
  stat -c '%A %U:%G %n' /dev/hidrawX
  ```
  Expected identity: VID `0483`, PID `5750`, bcdDevice `0200`, product `Audio_Equipment`,
  interface `00`; Python/Rust selectors verify descriptors. No extra init-system daemon is installed.
- Q0 real mode uses the same hidraw permission model; without permission the UI must surface access
  denied (never fall back to simulator). Report exact error/log.

## 3. Owner acceptance checklist (GATE-Q0-OWNER)

Do this on the owner's Gentoo desktop; stop if anything unexpected:
1. [ ] `sha256sum -c` matches `83d25d65…da5f`; `chmod +x`.
2. [ ] Launch normal graphics mode (`./ZAC-Studio-Qt-x86_64.AppImage`), save terminal output; if it
   fails, record exact error and continue with software mode.
3. [ ] Launch safe software mode: `QT_QUICK_BACKEND=software ./ZAC-Studio-Qt-x86_64.AppImage`
   (or `--software`).
4. [ ] Confirm dark workstation window, layout at 1280×720, H1–H10 channel selection, simulator
   connection (explicit select), frequency response graph and read-only detail; resize; responsiveness.
5. [ ] Confirm simulator banner `SIMULATOR — FIXTURE DATA, NOT HARDWARE` and no write/apply controls.
6. [ ] With DSP powered stably, plug USB; run `lsusb -d 0483:5750` and check `/dev/hidraw*`/udev
   permissions. **No hardware write testing.**
7. [ ] Confirm simulator transport is selectable and visibly labelled; confirm real mode does not
   silently fall back to simulator. If hardware read-only gate H1 is not explicitly authorized by
   owner/project policy, **stop after discovery** and request authorization before sending any
   read-only query; Q0 does not claim H1 passed. Never send config writes.
8. [ ] If and only if H1 read-only authorization is explicit: select Real mode, connect, verify
   firmware `MLPH-EV1.03`, serial if available, read-only snapshot; observe no config changes;
   disconnect/reconnect test; save logs/screenshots. Unplug USB on any unexpected behavior.
9. [ ] Record PASS/FAIL for owner gate; H2 remains **NOT_REQUESTED** regardless. A successful UI
   launch does not itself close H1/H2.

## 4. Packaging notes
See `docs/architecture/q0-03-appimage-package.md` for artifact hash/size, pinned linuxdeploy tool
SHAs, bundled plugin/QML/lib inventory, license notices, and NOT_RUN list. No public release, tag,
signing, or project license decision was made.
