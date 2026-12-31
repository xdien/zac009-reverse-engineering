# ZAC Studio Q1 — User Manual (Qt/QML tuning workstation, RC)

- **App:** ZAC Studio Q1 (Qt 6 / QML, Rust bridge) · **Device profile:**
  ZULEX ALFINE / CARDA ZAC-009, firmware `MLPH-EV1.03` (`0483:5750`)
- **Artifact:** `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` — see
  [`architecture/q1-05-release-report.md`](architecture/q1-05-release-report.md)
  for size/SHA-256/build proof. Q0 rollback artifact is preserved next to
  it (`ZAC-Studio-Qt-x86_64.AppImage`, SHA-256 `83d25d65…da5f`).
- **Status:** private release candidate, **unsigned, not published**.
  Project licensing is pending owner legal review — do not redistribute
  publicly until the owner decides.

> **Safety rule:** ACK ≠ RAM readback ≠ measured audio effect ≠ verified
> EEPROM persistence. Q1 is **read-only toward hardware** (gate H2:
> `NOT_REQUESTED`). Nothing in this app writes to the DSP — not sliders,
> not presets, not Auto EQ/TA, not closing the app. “APPLY blocked — H2
> policy” is shown permanently; that is by design, enforced in the Rust
> backend, not just greyed-out buttons.

## 1. Verify and launch

```bash
sha256sum -c ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage.sha256
chmod +x ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage            # normal renderer
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage --software # software renderer (safe fallback)
QT_QUICK_BACKEND=software ./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage   # equivalent
./ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage --appimage-extract-and-run --software  # no FUSE needed
```

- The app **starts disconnected** and never auto-connects. The simulator
  is only used when you explicitly choose it.
- **Normal vs `--software`:** `--software` forces Qt Quick’s CPU renderer.
  Slower, but works everywhere (VMs, RDP, broken GPU drivers, headless).
  Use normal mode for everyday tuning on a real desktop; use `--software`
  whenever the window is blank, flickers, or the machine has no usable GL.
  All Q1 workflows are fully usable under software rendering.
- Requirements: 64-bit Linux with glibc ≥ 2.35, X11 or Wayland session,
  FUSE (or use `--appimage-extract-and-run`). No root, no downloads at
  launch, no telemetry. See [`q1-gentoo-acceptance.md`](q1-gentoo-acceptance.md)
  for Gentoo/udev specifics.

## 2. Source modes (top connection bar)

| Mode | Meaning |
|---|---|
| **Disconnected** | Default at launch. Nothing is read; workspaces prompt you to connect. |
| **Simulator (fixtures)** | In-memory tracked capture data. Banner: `SIMULATOR — FIXTURE DATA, NOT HARDWARE`. Fully editable as an offline draft playground. |
| **Real device** | Read-only hidraw session to `0483:5750`; requires exact firmware `MLPH-EV1.03`. If discovery/connect fails you get an explicit error — the app **never falls back to simulator data**. REAL data is labelled with its source/firmware/generation. |

The bar always shows source, firmware, snapshot state (clean/dirty) and
the H2 APPLY-blocked badge. **Snapshot** = the immutable read from the
source. **Draft** = your editable copy on top of it. Edits never touch the
snapshot; undo/redo and per-channel reset operate on the draft only.

## 3. Workspaces

### Tuning (default)
H1–H10 strip on top (select a channel; H9 “Sub” and H10 “Center” are
owner-observed labels, not manufacturer-confirmed). The large log-frequency
graph plots the **Rust nominal model** traces (combined / PEQ / HPF / LPF /
snapshot / draft — toggleable), with HPF/LPF cutoff markers and a caption
naming what is assumed or excluded (e.g. `Fs 48 kHz ASSUMED (not verified)`,
`family/slope: unsupported`). This is a *calculated nominal* curve, never a
measured acoustic response. Move the pointer over the graph for a read-only
cursor readout; Zoom +/− and Reset view included.

The draft editor provides: 31 PEQ bands per channel (frequency, gain dB,
bandwidth shown as octaves with derived Q; band bypass is unsupported and
shown disabled), crossover cutoff editors (Hz only; family/slope unknown →
disabled with reason), channel gain/enable/polarity. Ranges come from the
verified capability registry — out-of-range input is rejected, never
clamped silently. Scrolling the band table does not accidentally edit
values; use the −/+ steppers or type a number and confirm.

### Routing
Matrix of verified vs inferred input lanes → H1–H10 outputs. Draft routing
edits are limited to the evidence-backed conservative values; mode/source
switching is blocked (semantics unknown) and says so. Colour coding matches
the channel strip and graphs.

### Time Alignment
Original vehicle schematic with clickable speaker positions and a listening
position. Enter **physical distances** (cm/m/inch) per speaker, pick a
reference (auto-farthest or a channel), and the Rust preview shows computed
delays. Three different things are kept apart and labelled: physical
measured distance, computed electronic delay (ms), and the raw firmware
value (encoding is INFERRED/provisional). Negatives are reported, never
clamped. Preview-into-draft is explicit and undoable; nothing is applied
to hardware.

### Presets / Backup
Local preset files (save / list / load into draft / rename / delete /
export / import) with schema + firmware validation and friendly errors for
corrupt, duplicate, wrong-version or tampered files. Unknown bytes are
preserved. **Loading a preset never writes to hardware.** Store location:
`$ZAC_QT_PRESET_DIR`, else `$XDG_DATA_HOME/zac-studio-qt/presets`, else
`~/.local/share/zac-studio-qt/presets` (separate from the Tauri app’s
store; no silent migration). The same tab saves the read-only **H1 export**
(see §5).

### Measurement / Auto EQ / Auto TA
- **Import** a measurement CSV (frequency response) or WAV; metadata
  (sample rate, calibration, points, SPL-calibrated or not) is shown.
  Measured traces (solid, labelled “MEASURED (import)”) are never mixed up
  with modelled traces (dashed, “estimated”).
- **Load DEMO measurement** loads clearly-labelled synthetic demo data —
  useful to learn the workflow; it is not a microphone capture.
- **Auto EQ** proposes per-band corrections under your constraints (target,
  max boost/cut, frequency range, headroom). The “estimated after” curve is
  a *prediction*, never a re-measurement. Deep nulls are not filled with
  excessive gain. `Preview into draft` copies the proposal into the draft
  (undoable); it does not apply anything anywhere else.
- **Auto TA** (acoustic) fails closed: without valid impulse data +
  calibration/confidence it refuses with a reason instead of guessing.
- **Live capture/playback: NOT_IMPLEMENTED** (button disabled with reason).
  There is no safe capture adapter yet, and the app will never play test
  tones through your speakers on its own.

### Diagnostics
Connection/session state, snapshot generations, sanitized diagnostics and
the H1 export entry points. No arbitrary command console, no telemetry.

## 4. Safety model in one page

- Read-only toward hardware; H2 writes are refused in Rust
  (`E_H2_NOT_REQUESTED`) with **zero write frames** — verified by tests on
  every command path, including simulated “malicious UI” attempts.
- Simulator, offline preset and real-device data are always labelled and
  never blended; late/stale replies are discarded by generation.
- Limiter/unknown records and globals are preserved raw, never exposed as
  writable controls.
- Disconnecting, closing, or switching source never writes anything.
  When the draft is dirty, a **"Discard dirty draft?"** confirmation
  dialog appears first (Disconnect / source switch / window close);
  cancelling keeps the session and draft untouched, confirming discards
  the draft only — nothing is written to the device either way.

## 5. H1 read-only export

The verified 15-block read-only export (Bank03 ×5 + Bank04 ×10) can be
saved from **Presets/Backup** or **Diagnostics**, or via the CLI helper
`zac_h1_export` (see [`q1-h1-export-guide.md`](q1-h1-export-guide.md)).
An export records raw hex + per-block SHA-256, decoded channels, firmware,
timestamps and per-block status; partial/invalid exports say so explicitly
and never synthesise missing blocks. Running it against a real device
requires explicit owner authorization (gate H1) — status:
**PENDING_OWNER**.

## 6. Errors and limitations

- `E_STALE_GENERATION` — you edited against an older snapshot (e.g. after
  reconnect); re-check the values shown and edit again.
- Access denied in REAL mode — udev permission problem; see the Gentoo
  guide. The app will not silently use simulator data instead.
- Crossover family/slope, routing mode, band bypass, limiter controls:
  evidence-blocked (shown disabled with the reason).
- Response curves are nominal-model estimates (assumed 48 kHz, inferred
  bandwidth→octaves mapping). Treat them as “what the decoded settings
  imply”, not as acoustic truth.
- Normal GPU/Wayland behaviour on your machine is yours to confirm at
  first launch; software mode is the guaranteed path.

## 7. Accessibility & software renderer notes

Keyboard: tab order follows the visual layout; graph cursor is a read-only
keyboard aid (arrows move it when the graph is focused). Stepper buttons
and numeric fields are the primary editing method (no drag-only controls).
Under `--software`, expect a somewhat less fluid graph during drags but
identical functionality. Fonts scale with the desktop; the layout is
designed for 1280×720 and up (verified at 1280×720 and 1920×1080).

## 8. FAQ

**Does Q1 write my tuning to the amplifier?** No. H2 is NOT_REQUESTED; the
backend refuses every physical commit. Drafts and local presets are files
on this computer only.

**Simulator vs real — which am I looking at?** The banner and the top bar
always say. Simulator data is labelled fixture data; there is no silent
fallback either way.

**Can I use my Tauri presets?** The Qt store is separate and
Tauri-compatible in shape, but files are not auto-migrated. Use
Export/Import explicitly and check firmware/schema validation messages.

**Why is APPLY always blocked?** Because no hardware write has been
authorized or verified (H2). ACK, readback, audible effect and EEPROM
persistence would each need separate evidence — see the release report.

**The graph looks flat/similar between channels.** On the tracked fixture
several channels genuinely are near-identical (Q1-01 audit). On a real
device, compare the H1 export’s raw blocks per channel.

**Something’s blank/flickery.** Relaunch with `--software`. If it still
fails, capture the terminal output and see the Gentoo troubleshooting
guide.
