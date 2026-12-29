# ZAC Studio AppImage — Gentoo run and troubleshooting guide

Applies to `ZAC-Studio_0.1.0_amd64.AppImage` (SHA-256
`42095065c8e9249c9068fa86fa02a8dff113191d19469ff45505fb070e56b0d2`, 87,403,000 bytes).
Tested on Linux x86_64 (Ubuntu host, Xvfb; FUSE and `--appimage-extract-and-run`). **Gentoo itself
was not available for testing**; commands below are the supported Gentoo paths and honest
troubleshooting, not a claim of a Gentoo run. The AppImage is a **simulator-only** build: it bundles
WebKitGTK/GTK libs and does not open USB/HID; see `docs/architecture/phase-6-appimage-rc.md`.

## 1. Verify and run

```bash
sha256sum -c ZAC-Studio_0.1.0_amd64.AppImage.sha256
chmod +x ZAC-Studio_0.1.0_amd64.AppImage
./ZAC-Studio_0.1.0_amd64.AppImage
```

The connection screen must show `OFFLINE DEMO · SIMULATOR`, `DEVICE READS: READ-ONLY`,
serial `ZAC009-SIMULATOR`. That is the in-memory simulator over tracked fixtures — **not** a live
ZAC-009. If you expect real-hardware reads, this AppImage cannot do them (no native HID backend);
use the Python reference H1 checklist instead.

## 2. FUSE requirement and fallback

The AppImage type-2 runtime needs a working FUSE mount on Linux. It invokes a `fusermount` binary
found on `PATH` (the check on the build host found `/usr/bin/fusermount` → `fusermount3`).
On Gentoo:

```bash
# Kernel: CONFIG_FUSE_FS must be enabled; load it if built as a module
modprobe fuse 2>/dev/null || true
ls -l /dev/fuse                       # needs access for your user
command -v fusermount || command -v fusermount3
# Install a FUSE package providing fusermount if absent; package names/versions vary by profile:
#   emerge --ask sys-fs/fuse          (verify it provides /usr/bin/fusermount; fuse3 may provide fusermount3)
```

If your user cannot use `/dev/fuse` or FUSE is unavailable, run without FUSE (no mount needed):

```bash
./ZAC-Studio_0.1.0_amd64.AppImage --appimage-extract-and-run
# or extract once and run squashfs-root/AppRun
```

Both paths rendered the app on the tested host under Xvfb. Do not work around mount failures by
running a GUI app as root or world-writable `/dev/fuse`; use the extract-and-run fallback instead.

## 3. Gentoo runtime libraries

The AppImage bundles WebKitGTK 4.1, GTK 3, GStreamer, Soup, GLib and related shared libraries
(`squashfs-root/usr/lib`; `ldd squashfs-root/usr/bin/zac-studio` resolved all imports on the build
host). Expect normal base-system requirements: a working X11/Wayland desktop session, glibc, graphics
drivers, D-Bus, and a GTK/WebKit-capable environment. If launch fails:

```bash
# inspect missing system libraries against the extracted binary
./ZAC-Studio_0.1.0_amd64.AppImage --appimage-extract >/dev/null
readelf -d squashfs-root/usr/bin/zac-studio | grep NEEDED
ldd squashfs-root/usr/bin/zac-studio | grep 'not found' || echo 'no unresolved libs'
# headless/VM rendering troubleshooting
WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 ./ZAC-Studio_0.1.0_amd64.AppImage
```

If `ldd` reports a missing library, install the Gentoo package providing that SONAME (use
`emerge --search`/`equery belongs`/`pkgfile` on your system; do not add unrelated plugins or broad
`chmod` workarounds). For headless smoke-only runs, `xvfb-run` + the env vars above work.

## 4. udev permission for real ZAC-009 hardware (`VID:PID 0483:5750`, hidraw backend)

**This is only for the real-hardware path (Python reference `zac009.hidraw` / future reviewed HID
backend), not for the AppImage UI.** The Python hidraw transport opens `/dev/hidraw*` with
`O_RDWR` and `flock`; it requires read/write permission on the hidraw node plus read access to the
sysfs identity. It does **not** use libusb and must not detach the kernel driver. Prefer a narrow
udev rule over `chmod 666` or running as root.

Create `/etc/udev/rules.d/70-zac009.rules`:

```udev
# ZAC-009 / STM32 control path: VID 0483, PID 5750, interface 00, hidraw backend
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5750", MODE="0660", GROUP="plugdev"
# systemd-logind/elogind only: uncomment to grant the active local seat dynamic ACL access
# SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5750", TAG+="uaccess"
```

Choose the group intentionally; `plugdev` is common but create it if your Gentoo profile lacks it and
add your user (log out/in or re-login for group changes to apply):

```bash
getent group plugdev || groupadd -r plugdev
usermod -aG plugdev "$USER"
# or: gpasswd -a "$USER" plugdev
# then re-login and check: id
```

Reload rules and re-trigger the hidraw subsystem (works for udev/eudev; on OpenRC use the udev
service's reload if present, otherwise the `udevadm` commands):

```bash
udevadm control --reload-rules
udevadm trigger --action=add --subsystem-match=hidraw
# OpenRC, if your init script supports reload: rc-service udev reload
# systemd: systemctl reload systemd-udevd  (or just the udevadm commands above)
```

Check detection and permissions:

```bash
lsusb -d 0483:5750 2>/dev/null || true      # sys-apps/usbutils optional
ls -l /sys/class/hidraw/ /dev/hidraw*
# For the matching hidraw node (replace hidrawX):
udevadm info -a -n /dev/hidrawX | grep -E 'idVendor|idProduct|bInterfaceNumber|bcdDevice'
stat -c '%A %U:%G %n' /dev/hidrawX
getfacl /dev/hidrawX 2>/dev/null || true
```

Expected physical identity (Python selector is stricter than the udev rule): `idVendor=0483`,
`idProduct=5750`, `bcdDevice=0200`, `product=Audio_Equipment`, interface `00`, and exact USB/report
descriptors in `python-zac009/zac009/hidraw.py`. If multiple matching devices exist, supply the exact
serial with `--serial`; never guess or broaden the rule to a different VID/PID. Close any vendor tool
or second client before attaching.

## 5. Init-system notes

- **OpenRC:** udev/eudev is normally started at boot. After adding the rule, `udevadm control
  --reload-rules` + `udevadm trigger --subsystem-match=hidraw` is sufficient; `rc-service udev reload`
  if your service script supports it. Group membership changes require a new login session.
- **systemd:** same `udevadm` reload/trigger, or `systemctl reload systemd-udevd`; `TAG+="uaccess"`
  works only with systemd-logind/elogind; otherwise use `MODE/GROUP` + re-login.
- No init-system-specific daemon is installed or needed by the AppImage.

## 6. Quick troubleshooting table

| Symptom | Check / action |
|---|---|
| `AppImage` does not start, FUSE/mount error | `modprobe fuse`, `/dev/fuse` access, install package providing `fusermount`; or `--appimage-extract-and-run` |
| Black/blank window under Xvfb/VM | Use `WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1`; wait for first paint; capture window, not root |
| Missing shared library | `ldd squashfs-root/usr/bin/zac-studio`; install the Gentoo package providing the SONAME; report exact missing file |
| Python H1 says expected one exact ZAC009 hidraw match | Check `lsusb -d 0483:5750`, descriptors/identity, `bcdDevice=0200`, `product=Audio_Equipment`; close vendor tool; specify `--serial` if multiple |
| Permission denied on `/dev/hidrawX` | Verify udev rule matched (`udevadm info -a -n /dev/hidrawX`), group membership and re-login; never run vendor tools/writes as a workaround |
| App shows `ZAC009-SIMULATOR` after plugging USB | Expected: AppImage is simulator-only and does not open hardware; use Python H1 checklist for real-device read-only validation |
| Timeout/disconnect during H1 | Stop; close/reopen `Hidraw`; do not retry writes (none allowed); record exact error and stop |

No automatic DSP writes, no firmware flash, no reset, no mode/source switch, no publish/signing.
