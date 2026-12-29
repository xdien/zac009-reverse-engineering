# Hardware Gate H1 — manual read-only validation checklist (ZAC-009 on Gentoo)

**Status:** H1 has **not been executed** by this task; no hardware/USB/HID/device node was accessed.
This checklist is for an owner-approved manual read-only session on a Gentoo host with a physical
ZAC-009. **The AppImage is simulator-only and cannot perform H1** (no native USB HID backend is
packaged — see `docs/architecture/phase-6-appimage-rc.md`). Use the Python reference SDK's verified
hidraw `ReadOnlyClient` path for real-device reads; do not confuse its output with the AppImage's
`ZAC009-SIMULATOR` fixture identity.

**Hard stop rules:** read-only only. No write/apply/confirm/rollback/gain/mute/save/reset/firmware
update/mode switch/source switch/probing/EEPROM flush. Do not use `--apply` or `--confirm`; do not
run a vendor tool concurrently; do not guess among multiple devices; do not broaden udev to other
VID/PIDs or `chmod 777`; if anything differs from expected identity/firmware, stop and report.

## 0. Approval and preparation

- [ ] Record owner approval for H1 read-only scope, date/time, operator, Gentoo host/kernel
  (`uname -a`), and exact repo/Python revision used (this repo `dev` `c42d049` or later reviewed
  commit; record `git rev-parse HEAD`).
- [ ] Close vendor apps/tools and any other hidraw client; one process owns the device at a time.
- [ ] Confirm Gentoo udev permission for VID `0483` PID `5750` hidraw as in
  `docs/gentoo-troubleshooting.md` §4; do not run Python as root.
- [ ] `python3 --version` (Python 3; use the repo's `python-zac009` reference, no network needed).
- [ ] Confirm the AppImage SHA-256 if testing the UI separately:
  `sha256sum -c ZAC-Studio_0.1.0_amd64.AppImage.sha256`.

## 1. Physical detection (no writes)

```bash
lsusb -d 0483:5750 2>/dev/null || true       # optional usbutils; shows only bus/device id
ls -l /sys/class/hidraw/ /dev/hidraw*
# replace hidrawX with the node under the ZAC-009 USB tree:
udevadm info -a -n /dev/hidrawX | grep -E 'idVendor|idProduct|bcdDevice|product|bInterfaceNumber'
stat -c '%A %U:%G %n' /dev/hidrawX
```

- [ ] Match recorded: `idVendor=0483`, `idProduct=5750`, `bcdDevice=0200`,
  `product=Audio_Equipment`, interface `00`; expected node is `/dev/hidraw*`.
- [ ] Do **not** open/write `/dev/hidraw*` with another tool. Python's selector below is the
  authoritative exact identity/descriptor check; if multiple devices match, obtain the exact serial
  and pass `--serial <exact>` (never pick arbitrarily).

## 2. Read firmware version (first and only initial transaction)

```bash
cd /path/to/zac009-reverse-engineering/python-zac009
python3 -m zac009 version
```

- [ ] Output is exactly **`MLPH-EV1.03`**.
- [ ] If timeout, disconnect, descriptor/identity error, or different version: **stop**, record
  exact message, do not proceed to queries/writes.
- Verified query path: `A2/09/04`, expected reply payload `MLPH-EV1.03`; no other command is sent
  before version verification succeeds (`ReadOnlyClient.read_version`).

## 3. Read actual configuration (proven read-only queries only)

```bash
# export expects a NEW directory whose parent already exists
BASE="$HOME/zac009-h1-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$BASE"
OUT="$BASE/export"
python3 -m zac009 export "$OUT"
# expected output: path to "$OUT/manifest.json"; export stops at first failed query
sha256sum "$OUT/manifest.json"
python3 -m zac009 inspect "$OUT" --format json > "$BASE/inspect.json"
```

- [ ] `export` completes (`manifest.complete == true`; exit code 0). It reads and records the 15
  proven current slot-0 blocks, with no writes: group `0x03` indices `0–4` (5 × `0x120` bytes) and
  group `0x04` indices `0–9` (10 × `0x128` bytes), after `A2/09/04` version verify. Each block read
  uses selector `0x77`, slot `0` (`ReadOnlyClient.read_block`).
- [ ] If desired, exact verified global read-only queries are `A2/09/02` (G0), `A2/09/05` (G1),
  `A2/09/06` (G2), 8 bytes each (`ReadOnlyClient.read_global`), only after version verification; do
  not issue arbitrary A2 commands or any A1 command.
- [ ] `manifest.json` records `source: "Linux hidraw live read"` and device provenance
  (`vid 0483`, `pid 5750`, `bcdDevice 0200`, `product Audio_Equipment`, real serial, node at open,
  sysfs path, descriptor hex); verify all are present and match §1–§2.
- [ ] Record `export`/`manifest`/`inspect` output hashes and any `failed`/`not_attempted` entries;
  incomplete export is a stop/record condition, not a reason to retry blindly.
- [ ] Confirm the export directory is local evidence only; do not write to `/dev`, do not alter
  device state, do not run any channel/gain/backup/rollback apply commands.

## 4. Prove real device vs simulator clearly

| | Real hardware H1 (this checklist) | ZAC Studio AppImage simulator |
|---|---|---|
| Transport | Linux `/dev/hidraw*` via Python `zac009.hidraw` + `ReadOnlyClient` | In-memory `SimulatorTransport`; no device node |
| Identity | Real USB sysfs descriptors + real unit serial (from `/sys/...`); manifest provenance | Fixed `0483:5750`, firmware `MLPH-EV1.03`, serial `ZAC009-SIMULATOR` |
| UI labels | No AppImage hardware path; Python CLI only | `OFFLINE DEMO · SIMULATOR`, `TRANSPORT: SIMULATOR`, `SIMULATED ENDPOINT`, `DEVICE READS: READ-ONLY` |
| Data source | Live read of 15 slot-0 blocks → `manifest.source = Linux hidraw live read` | Compile-time embedded `export-01` fixtures |
| Writes | None; no write command in H1 scope | Simulator-only explicit confirmed plans; in-memory only; proves no hardware/EEPROM/audio effect |

- [ ] Never report AppImage `ZAC009-SIMULATOR` output as hardware detection. If no real device is
  found by Python, record `No matching`/`expected one exact ZAC009 hidraw match` and stop; do not
  claim H1 passed. Do not use the AppImage connection screen as H1 evidence.

## 5. Evidence record and acceptance

Record: date/time, host/kernel, repo commit, AppImage SHA-256 (UI smoke only), `lsusb`/udev/sysfs
identity lines, `python3 -m zac009 version` raw output (`MLPH-EV1.03`), export directory path +
`manifest.json` SHA-256 + `manifest.complete`, `inspect.json` summary, exact error/warning text if
any, operator sign-off. No secrets/serials in public reports unless owner approves.

- [ ] H1 PASS (read-only) only when: exact identity/descriptors matched; firmware read exactly
  `MLPH-EV1.03`; all 15 proven blocks exported completely; no write/A1/reset/mode/save/firmware
  command ran; no timeout/disconnect unresolved.
- [ ] Any mismatch/error: record and stop; report blocker to owner. H2 (writes) remains
  **NOT_REQUESTED / unauthorized** and is not part of this checklist.
- [ ] Note honestly: AppImage cannot satisfy the H1 goal until a native reviewed USB HID backend is
  implemented, integrated, and separately approved; this checklist uses the Python reference path.
