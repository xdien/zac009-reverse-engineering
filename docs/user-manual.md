# ZAC Studio — User Manual (local release candidate, Linux)

- **Version:** 0.1.0 · **Device/firmware identity:** ZULEX ALFINE / CARDA
  ZAC-009, `MLPH-EV1.03` · **Release report:**
  [`release-report.md`](release-report.md) (artefact hashes, build/smoke
  evidence) · **Maintainer detail:** [`apps/studio/README.md`](../apps/studio/README.md)
- **Status of this build:** reproducible **local** release candidate for
  Linux amd64, built and smoked 2026-12-29. **Not published, not signed,
  no tag, no store listing.** Licence decision is still pending (owner
  decision D1 in
  [`architecture/phase-6-release-readiness.md`](architecture/phase-6-release-readiness.md) §2) —
  there is no `LICENSE` file yet, so do not redistribute this build publicly
  until the owner decides.

> **Safety rule that governs everything below:**
> **ACK ≠ RAM readback ≠ measured audio effect ≠ verified EEPROM
> persistence.** This app's simulator writes prove only that the in-memory
> simulator accepted a frame and read back matching RAM. They never prove
> anything about real hardware, EEPROM, or sound. Hardware gates H1/H2
> remain `NOT_REQUESTED`; this build contains **no hardware path at all**.

---

## 1. What this app is (and is not)

ZAC Studio is an offline desktop tuning UI for the ZAC-009 profile. In this
build it talks **only to an in-memory simulator** seeded with tracked
export-01 fixture bytes (`0483:5750`, `MLPH-EV1.03`, serial
`ZAC009-SIMULATOR`). It never opens USB, HID, UART, a device node, the
network, or Bluetooth.

| You can do here | You cannot do here |
|---|---|
| Browse Connection / Overview / Diagnostics (read-only) | Connect to a real ZAC-009 (no USB/HID transport exists) |
| Edit **local drafts** (PEQ, Mixer, Crossover, Time Alignment) — session memory only | Write drafts directly to any device |
| Stage a draft → zero-write **dry-run plan** → exact typed confirmation → **simulator-only apply** → separate **verify** | Persist anything to EEPROM, change device mode, reset the device |
| Save/inspect/compare **local preset files**; separate explicit restore flow (simulator only) | Use limiter/unknown records (r34..r36) — opaque, read-only, never writable |
| Analysis: import CSV/WAV locally, get nominal Auto EQ / Auto TA **proposals** | Apply a proposal, claim calibrated SPL, or measure audio |

Unsupported/untested platforms (honest list): **Windows, macOS, Android,
iOS are untested and unsupported** — no builds exist for them. Android/iOS
native builds are blocked (no SDK/NDK/Xcode on the test host); the tested
mobile-adjacent target is only the offline responsive web frontend in a
narrow window. Bluetooth control is **evidence-blocked** (no BLE GATT/SPP/
vendor control protocol found; see Phase 5 discovery) — there is no
Bluetooth adapter. There is **no telemetry** (no analytics SDK, no network
surface; CSP allows only `ipc:`), **no updater**, and **no store
publication**.

## 2. Install / extract / launch (Linux amd64)

The candidate artefact is a Debian package:
`ZAC Studio_0.1.0_amd64.deb` — note the **space** in the filename; quote the
path in shell commands. Size and SHA-256 are recorded in the release
report; verify before use:

```bash
sha256sum "ZAC Studio_0.1.0_amd64.deb"
dpkg-deb --info "ZAC Studio_0.1.0_amd64.deb"     # Package/Version/Arch/Depends
dpkg-deb --contents "ZAC Studio_0.1.0_amd64.deb"
```

Dependencies (from package metadata): `libwebkit2gtk-4.1-0`,
`libgtk-3-0`. The package is **unsigned**; your package manager may warn
about that — that warning is expected for this local candidate.

**Option A — system install (only on a machine where you accept it):**

```bash
sudo dpkg -i "ZAC Studio_0.1.0_amd64.deb"
zac-studio   # or launch "ZAC Studio" from your desktop menu
```

**Option B — extract and run without installing (what P6-02 smoked):**

```bash
mkdir -p /tmp/zac-studio-run && dpkg-deb -x "ZAC Studio_0.1.0_amd64.deb" /tmp/zac-studio-run
/tmp/zac-studio-run/usr/bin/zac-studio
```

Option B installs nothing system-wide and is the recommended smoke path.
Removing it is `rm -rf /tmp/zac-studio-run`.

**Headless smoke (no physical display), exact P6-02 method:**

```bash
mkdir -p /tmp/zac-smoke/{home,data,config,cache}
HOME=/tmp/zac-smoke/home XDG_DATA_HOME=/tmp/zac-smoke/data \
XDG_CONFIG_HOME=/tmp/zac-smoke/config XDG_CACHE_HOME=/tmp/zac-smoke/cache \
WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 \
  xvfb-run -a -s "-screen 0 1440x1000x24" /tmp/zac-studio-run/usr/bin/zac-studio
# Expect: Connection screen, IDENTITY 0483:5750, FIRMWARE MLPH-EV1.03,
# SERIAL ZAC009-SIMULATOR, APP V0.1.0, badges SIMULATED DEVICE / READ-ONLY.
```

If the first paint looks black under Xvfb, resize the window once or wait a
few seconds and re-screenshot — WebKitGTK compositing under software GL can
take a moment (observed in P6-02; content renders correctly after settle).

### Linux permissions / serial / USB note

This build needs **no** serial device, USB permission, udev rule, group
membership, or `sudo` to run — it opens no device. Do not add udev rules
or device permissions for this simulator build. Any future real-hardware
transport requires a separate owner-approved gate (H1 read-only before H2
write) and is not present here; instructions to plug in hardware do not
apply to this candidate.

## 3. Simulator demo walkthrough

1. **Connection (Default):** confirms simulator identity, firmware
   `MLPH-EV1.03`, fixture provenance, and that device/preset mode is
   `unknown (null)`. Fixture metadata "export mode 2" is capture metadata,
   not a device mode.
2. **Overview / Mixer / PEQ / Crossover / Time Alignment:** all read-only
   screens with **local drafts only**. Editing a draft shows *"Local draft
   — not written to device; validation only"*. Drafts live in session
   memory, are lost on quit, and never go to `localStorage`/disk. Undo/Reset
   affect only the draft. Out-of-range values are flagged, never clamped.
   Channel labels/roles you type on Overview are local browser labels
   (`localStorage` key `zac-studio.channel-labels.v1`), never device data.
3. **Presets — the only place writes can happen (simulator only):**
   - *Save:* name a snapshot → **Save simulator snapshot as local preset**
     creates a new immutable local file (see §4). Optional read-only
     snapshot capture first.
   - *Stage:* pick one channel with a valid draft → **Review plan (dry
     run — no writes)**. Planning sends zero A1 frames, mutates nothing,
     and shows exact per-record hex diffs, digests, expiry, and
     `approvedToApply`.
   - *Apply:* type the exact `planId` (never prefilled) → **Apply to
     simulator (ephemeral)**. One-time, single attempt, no auto-retry and
     no auto-rollback. A backup snapshot is captured before the first
     write.
   - *Verify (separate):* **Verify state (read-only readback)** compares
     fresh simulator RAM against the target. Matching readback still does
     **not** prove EEPROM persistence or audio effect (both always
     `false`).
   - *Restore (separate flow, own plan + confirmation):* prepare a dry-run
     restore plan from a snapshot → type its distinct plan id → execute.
     Apply never auto-restores. Prior-session presets need the explicit
     zero-write **Load source snapshot for restore** step first.
   - *Compare:* read-only diff of presets/current state; unknown records
     shown raw, never editable.
4. **Diagnostics:** bounded simulator trace + operation history, sanitized
   in-memory export (browser Copy/Download only — the app itself writes no
   files), read-only channel inspector.
5. **Analysis (Measurements / Auto EQ / Auto TA):** zero device/simulator
   I/O. Import CSV (≤2 MiB) or WAV (≤4 MiB encoded) — files are read
   locally by the renderer; imports live in session memory only (lost on
   exit). Every proposal carries *Proposal only · No device writes ·
   Hardware gate required · Not measured before/after · Not DSP-verified*.
   Measurements are uncalibrated/relative (`calibratedSpl: false` always);
   "SYNTHETIC demo" buttons are nominal examples, not captures. There is
   no apply/stage/save path from Analysis.

## 4. Presets: location, backup and restore

Presets are plain immutable JSON files — backing them up means copying
files. Nothing is cloud-synced and nothing is written to any device EEPROM.

- **Location (Linux desktop):**
  `$XDG_DATA_HOME/com.zac009.studio/presets/` (default
  `~/.local/share/com.zac009.studio/presets/`), one `<presetId>.json` file
  per version. Record: `recordKind: "zac009.preset.v1"`,
  `schemaVersion: 1`, `protocolVersion: 1`, raw Bank03/Bank04/globals hex +
  SHA-256 digests, typed decoded summaries, fixture provenance. Saves never
  overwrite: reusing a name creates the next `version` in the same series
  with a new file. Files over 1 MiB, symlinks, and corrupt records fail
  closed (`preset_corrupted` / `unsupported_schema_version`).
- **Backup:**

  ```bash
  cp -a ~/.local/share/com.zac009.studio/presets ~/zac-studio-presets-backup-$(date +%F)
  # isolated/XDG installs: cp -a "$XDG_DATA_HOME/com.zac009.studio/presets" <backup>
  ```

- **Restore:** quit the app, copy the `.json` files back into the
  `presets/` directory above, relaunch, and confirm they appear in
  **Presets → Local preset library** (then Inspect / Load snapshot as
  needed). Do not edit preset JSON by hand — integrity digests are
  verified on load and edits will be reported as corrupt.
- **Update:** replace the binary/package; presets live in app-data, not
  inside the package, so they survive. P6-02 verified this dynamically:
  a preset saved by the release-profile build was listed and inspected
  unchanged (byte-identical file) by a second, independently built binary
  over the same data directory. Caveat: both builds were version 0.1.0 /
  schema v1 — a future schema v2 would need a migrator or old presets
  would fail closed as `unsupported_schema_version` (decision D5).
- **Delete:** use the in-app **Delete preset** with its inline
  confirmation (deletes one version file; other versions stay).

Environment overrides (tests/smoke only):
`ZAC_STUDIO_PRESET_DIR` selects the preset directory;
`ZAC_STUDIO_FIXTURE_DIR` selects fixture files for dev/test. The desktop
app normally uses Tauri `app_data_dir()/presets` (honouring
`XDG_DATA_HOME`); leave both unset for normal use.

## 5. Troubleshooting

| Symptom | Likely cause / action |
|---|---|
| Black/blank window under Xvfb | Software-GL paint delay. Wait, resize once, keep `WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1`. Proven rendering in P6-02 after settle. |
| `error while loading shared libraries: libwebkit2gtk…` | Runtime dependency missing. Install `libwebkit2gtk-4.1-0` + `libgtk-3-0` (see `dpkg-deb --info`). |
| Connection screen missing / fixture error | Fixtures are embedded; ensure env overrides are unset. `ZAC_STUDIO_FIXTURE_DIR` pointing at a bad dir causes `fixture_load_failed` — unset it. |
| Preset not listed after restart | Wrong data dir: check `XDG_DATA_HOME` matches where you saved; library reports corrupt files in `errors[]` (path-free). Listed-vs-saved was verified in P6-02. |
| Plan rejected (`stale_plan`, `confirmation_*`, `plan_already_used`) | Expected fail-closed behaviour: plans expire (10 min), bind to session/state, and are single-use. Re-plan; never reuse a plan id. Zero writes occurred. |
| Analysis refuses a proposal | Normal: uncalibrated/SNR/ambiguity gates refuse with reasons and fabricate nothing. See the on-screen limits note. |
| App seems to "write" but nothing persists | Correct by design: simulator writes are ephemeral RAM. Restart resets state; only preset *files* persist. |

For diagnostics, use **Diagnostics → sanitized export** (in-memory JSON;
review before sharing — it describes only the simulator session).

## 6. Glossary / evidence limitations

- **ACK / A1 / A2:** simulator protocol frames. ACK ≠ readback ≠ persistence
  ≠ audio effect (always labelled separately; `persistedVerified`,
  `dspAudioEffectVerified`, `hardwareValidated` are always `false`).
- **Evidence classes:** `VERIFIED_STATIC`, `VERIFIED_RUNTIME`,
  `OFFLINE_EMULATED`, `INFERRED`, `UNKNOWN` (+ `SYNTHETIC` demo marker).
  Only H3 block 2 r17 PEQ values are runtime-verified in scope; most
  numeric encodings are `INFERRED`/nominal. Unknown records r34..r36
  (limiter-associated candidates) are opaque `UNKNOWN`, read-only.
- **Dry-run plan:** zero-write preview with exact diffs/digests; nothing
  changes until exact typed confirmation executes it once.
- **Local preset:** immutable JSON snapshot in app-data; not EEPROM, not a
  device write, not cloud-synced.
- **Limitations:** simulator-only; no hardware/Bluetooth/SPL calibration;
  Analysis proposals are nominal and unmeasured; crossover type/slope
  semantics and time-alignment encoding are partially `UNKNOWN`/`INFERRED`
  (see app README for per-field detail).

## 7. Rebuilding from source

```bash
cd apps/studio
npm ci --offline --ignore-scripts --no-audit --no-fund
ROOT=$(cd ../.. && pwd)
RUSTFLAGS="--remap-path-prefix=/tmp/p6-02-cargo=/build-target --remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$ROOT=/src" \
CARGO_TARGET_DIR=/tmp/p6-02-cargo CARGO_INCREMENTAL=0 \
npm run tauri -- build --bundles deb        # release profile (P6-02 candidate)
# proven fallback: add --debug for the older ~43 MiB debug package
```

Full verification gates and exact P6-02 results: see the release report.

---

## 8. Q1 Qt/QML workstation (separate app — additions only)

The Q0/Q1 native Qt app is documented in its own manual:
[`q1-user-manual.md`](q1-user-manual.md), with acceptance on Gentoo in
[`q1-gentoo-acceptance.md`](q1-gentoo-acceptance.md), packaging evidence in
[`architecture/q1-05-release-report.md`](architecture/q1-05-release-report.md),
parity vs this Tauri app in
[`architecture/q1-04-parity.md`](architecture/q1-04-parity.md), and the
read-only H1 export in [`q1-h1-export-guide.md`](q1-h1-export-guide.md).
Everything above (the Tauri simulator-only build) is unchanged; the Qt app
adds a real-device *read-only* path and a draft-only tuning workstation.
Hardware writes (H2) remain `NOT_REQUESTED` in both apps, and ACK ≠ RAM
readback ≠ measured effect ≠ verified persistence still applies.
