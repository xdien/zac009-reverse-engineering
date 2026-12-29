# ZAC Studio screenshots (Phase 3 historical + current remediated Analysis)

- **Captured:** two capture sets. The 38 original Phase 3 captures were taken
  2026-12-27–28 local (2026-12-27 UTC, matching plan timestamps in the UI) from
  branch **`feat/zac-studio-p3-remediate-ui`** (base `3038da0` plus the
  remediation changes in the working tree) and are retained as **historical
  Phase 3 evidence** — they pre-date the P4-04b `Analysis` nav item/sidebar-note
  update, the scoped Analysis/header copy and the Connection tag change to
  `DEFAULT`. The 16 `*-analysis-*.png` captures were re-taken 2026-12-28 local
  from branch **`feat/zac-studio-p4-remediate-ui`** (base `e9067b8` plus the
  Phase 4 review remediation changes) with the current analysis bridge and
  remediated Analysis UI embedded; they are the current Analysis captures.
- **Binary:** Linux debug desktop binary built from this branch with
  `CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol`
  (in `apps/studio`), i.e. the embedded production frontend (`dist/`) inside the
  Tauri debug shell. (The `tauri/custom-protocol` feature is required for a
  debug build to use embedded `dist/` instead of `devUrl`.) Not a browser
  preview and not mocked IPC.
- **Environment:** Linux/Xvfb (`-screen 0 1400x30000x24` for tall pages;
  earlier Phase 3 captures used a 500 px-wide mobile screen), isolated
  `HOME`/`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME` and
  `ZAC_STUDIO_PRESET_DIR` under `/tmp`, `WEBKIT_DISABLE_COMPOSITING_MODE=1`,
  `LIBGL_ALWAYS_SOFTWARE=1`. No hardware, HID, USB, UART, device node, audio
  device or network path was accessed; H1/H2 remain unauthorized.
- **Method:** `xdotool` drives the real WebKitGTK window; ImageMagick `import`
  captures the window. Desktop width is **1280 px**; mobile width is **390 px**.
  Full-page captures resize the window to the page height (content bottom +
  margin); they are not stitched. The window starts at 1280×840 and is resized
  per capture; mobile relies on the 390 px CSS breakpoints.
  `scripts/capture-analysis-screenshots.sh` reproduces all 16 Analysis captures
  in fresh isolated sessions (desktop then mobile), cleans up its scratch
  directory, and exits **0** on success (the earlier cleanup trap exit-1 bug is
  fixed); a non-zero failure status is preserved.
- **Real vs preview:** **all 54 committed captures are real Tauri runtime
  states** (no mocked-IPC preview images are committed). Failure/stale states
  captured from real runtime: malformed/missing local preset files
  (`desktop-presets-corrupt-file.png`, `desktop-preset-load-error.png`) and a
  naturally expired restore plan (`mobile-restore-stale-error.png`).
  Partial / `unknown_after_write` / `failed_before_write` / NACK / timeout /
  readback-mismatch / confirmation-mismatch states require simulator fault
  injection that the desktop UI/commands do not expose; they are verified by
  the mocked frontend tests (`src/test/presetsScreen.test.tsx`) and backend IPC
  fault tests (`src-tauri/tests/ipc_commands.rs`, `remediation.rs`). They are
  **not** shown as runtime screenshots here.
  The 16 Analysis captures use only the UI's clearly labelled **SYNTHETIC** demo
  inputs (nominal CSV response and synthetic 48 kHz mono 16-bit impulse pair)
  or synthetic example distances; they are **not** hardware captures, measured
  data, calibrated SPL or playback/recording. The Auto EQ refusal is a real
  backend refusal from declaring the clipping flag; the acoustic refusal is a
  real backend refusal from default unvalidated calibration/timebase gates.
  Accepted proposals are nominal/uncalibrated (Auto EQ, `INFERRED_NOMINAL_MODEL`)
  or relative-arrival hypotheses (`INFERRED` raw mapping, H3 verified policy set
  `{0, 5, 10, 20}`); nothing was applied, staged, saved to a preset or written
  to any device/simulator. The captures show the remediated copy: scoped header
  badges (`Analysis commands: zero device/simulator I/O`, `Other screens: device
  reads read-only`), no self-attested calibration controls (fixed uncalibrated
  notice instead), canonical `proposalJson`/`refusalJson` + CSV/diagnostics
  exports once each, deduplicated human-readable warnings with raw codes in a
  collapsed technical-details area, single selected raw-mapping candidate, and
  library-aligned acoustic limits (32 channels / 16 repeats per channel).

**P5-02 refresh (2026-12-29):** decoder-level note — the 16 main-screen captures below (8 desktop + 8 mobile, `connection/overview/mixer/peq/crossover/time-alignment/diagnostics/presets-library`) were re-taken on branch `feat/zac-studio-p5-02` from a debug binary built with `CARGO_TARGET_DIR=/tmp/p5-02-cargo npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol` via the unmodified `scripts/capture-screenshots.sh`. They are **narrow-desktop-window (390 CSS px) evidence, not phone captures**: they prove layout at 390 CSS px only, not WebView/safe-area/touch behavior. Overview mobile height drops 24100→6700 px via the new collapsed-by-default channel disclosure; Diagnostics mobile 8300→5950 px. The remaining interaction/Analysis captures are retained historical evidence from their original dates (not re-taken). **No Android/iOS native build exists or is claimed** (toolchain absent per the P5-01 audit §2); the tested targets are the offline responsive web/simulator frontend and the Linux desktop Tauri build.

## Inventory

All images are lossless PNG captures from the debug binary. `desktop-*` are
1280 px wide; `mobile-*` are 390 px wide.

| File | State / screen | Dimensions |
|---|---|---|
| `desktop-connection.png` | Connection (full; updated truthful copy, scoped header badge) | 1280×2550 |
| `desktop-overview.png` | Overview — full page including all channel cards H1–H10 (expanded at ≥861 px) | 1280×11000 |
| `desktop-mixer.png` | Mixer routing matrix + local draft editor | 1280×2900 |
| `desktop-peq.png` | PEQ slots, chart, band detail + local draft | 1280×3750 |
| `desktop-crossover.png` | Crossover current/draft/disabled fields/predicted response | 1280×2500 |
| `desktop-time-alignment.png` | Time Alignment decode, draft, calculator | 1280×3900 |
| `desktop-diagnostics.png` | Diagnostics with trace counts/raw log/history, generated sanitized export metadata + preview, channel read H1 | 1280×5400 |
| `desktop-presets-library.png` | Presets page with saved local preset and jump nav | 1280×2300 |
| `desktop-preset-inspect.png` | Read-only preset detail panel | 1280×3350 |
| `desktop-preset-compare.png` | Read-only compare result (current vs saved preset) | 1280×3450 |
| `desktop-preset-load-snapshot.png` | Persisted preset loaded for restore (zero-write load result/metadata/warnings) | 1280×3300 |
| `desktop-plan-review.png` | Dry-run apply plan review, confirmation disabled | 1280×3550 |
| `desktop-plan-confirm.png` | Exact apply plan id typed (confirmation enabled) | 1280×3550 |
| `desktop-apply-result.png` | Applied result accounting, backup snapshot path, verify panel | 1280×4350 |
| `desktop-verify.png` | Fresh read-only readback verification (matched) | 1280×5000 |
| `desktop-restore-confirm.png` | Separate restore dry-run plan with typed restore confirmation | 1280×6150 |
| `desktop-restore-result.png` | Separate restore result (restored) with pre-restore backup | 1280×7050 |
| `desktop-restart-restore-plan.png` | **Second app launch:** persisted preset loaded → approved restore plan | 1280×4500 |
| `desktop-restart-preset-restore-result.png` | **Second app launch:** executed restore from persisted preset snapshot | 1280×5450 |
| `desktop-presets-corrupt-file.png` | Real runtime corrupt local preset file diagnostics in library list | 1280×2650 |
| `desktop-preset-load-error.png` | Real runtime `preset_not_found` error on explicit snapshot load | 1280×2850 |
| `mobile-connection.png` | Mobile Connection | 390×5100 |
| `mobile-overview.png` | Mobile Overview — collapsed H1–H10 channel detail (P5-02 disclosure; Show/Hide per channel) | 390×6700 |
| `mobile-mixer.png` | Mobile Mixer | 390×5150 |
| `mobile-peq.png` | Mobile PEQ | 390×6550 |
| `mobile-crossover.png` | Mobile Crossover | 390×4100 |
| `mobile-time-alignment.png` | Mobile Time Alignment | 390×8250 |
| `mobile-diagnostics.png` | Mobile Diagnostics with trace/export/channel read | 390×5950 |
| `mobile-presets-library.png` | Mobile Presets library + jump nav | 390×4200 |
| `mobile-preset-inspect.png` | Mobile preset detail | 390×5750 |
| `mobile-preset-compare.png` | Mobile compare result | 390×6750 |
| `mobile-plan-review.png` | Mobile dry-run apply plan review | 390×6150 |
| `mobile-plan-confirm.png` | Mobile typed apply confirmation | 390×6150 |
| `mobile-apply-result.png` | Mobile applied result + verify panel | 390×7700 |
| `mobile-verify.png` | Mobile verify result | 390×8800 |
| `mobile-restore-confirm.png` | Mobile restore plan + typed restore confirmation | 390×10700 |
| `mobile-restore-result.png` | Mobile restored result | 390×12350 |
| `mobile-restore-stale-error.png` | Real runtime expired-plan (`stale_plan`) restore error | 390×10500 |
| `desktop-analysis-measurements.png` | Analysis → Measurements: scoped offline copy, synthetic CSV (m1) + synthetic impulse pair (m2 REF, m3 SPK) imported; session-only/uncalibrated list | 1280×2850 |
| `desktop-analysis-measurements-csv-preview.png` | Analysis → Measurements: CSV response preview (log-frequency magnitude SVG, uncalibrated/nominal disclaimer, browser-side metadata export) | 1280×3650 |
| `desktop-analysis-measurements-wav-preview.png` | Analysis → Measurements: WAV impulse waveform preview (channel 0 amplitude vs time) | 1280×3600 |
| `desktop-analysis-auto-eq-proposal.png` | Analysis → Auto EQ: fixed uncalibrated notice (no calibration-claim controls), proposal bands, metrics, per-region residuals, deduped warnings + technical details, canonical JSON/CSV/diagnostics exports once each | 1280×3900 |
| `desktop-analysis-auto-eq-refusal.png` | Analysis → Auto EQ: real backend refusal (`measurement flags report clipping`), no fabricated bands, canonical Refusal JSON + technical details | 1280×2550 |
| `desktop-analysis-auto-ta-manual.png` | Analysis → Auto TA manual: synthetic 300/100 cm geometry proposal; H2 out-of-policy raw candidates flagged/never clamped once per candidate; JSON/CSV exports; deduped warnings | 1280×3600 |
| `desktop-analysis-auto-ta-acoustic-refusal.png` | Analysis → Auto TA acoustic: library-aligned limits note, default unvalidated calibration/timebase refusal (3 reasons), no delays guessed | 1280×3350 |
| `desktop-analysis-auto-ta-acoustic-proposal.png` | Analysis → Auto TA acoustic: gated proposal (referenceValidated, commonClockSession, latencyUncertaintyMs 0.1 ms) with confidence/ambiguity/drift diagnostics, repeat CSV and canonical JSON/CSV exports | 1280×5450 |
| `mobile-analysis-measurements.png` | Mobile Analysis → Measurements: scoped header/copy, synthetic impulse pair (m1 REF, m2 SPK) + synthetic CSV (m3) imported; session-only list | 390×5350 |
| `mobile-analysis-measurements-wav-preview.png` | Mobile Analysis → Measurements: WAV waveform preview (m1) | 390×6100 |
| `mobile-analysis-measurements-csv-preview.png` | Mobile Analysis → Measurements: CSV frequency-response preview (m3) | 390×6100 |
| `mobile-analysis-auto-eq-proposal.png` | Mobile Analysis → Auto EQ: synthetic CSV selected, fixed uncalibrated notice, nominal proposal outcome | 390×6700 |
| `mobile-analysis-auto-eq-refusal.png` | Mobile Analysis → Auto EQ: clipping-flag refusal with Refusal JSON export | 390×4200 |
| `mobile-analysis-auto-ta-manual.png` | Mobile Analysis → Auto TA manual: out-of-policy H2 candidate proposal with deduped warnings | 390×6900 |
| `mobile-analysis-auto-ta-acoustic-refusal.png` | Mobile Analysis → Auto TA acoustic: default unvalidated refusal | 390×5850 |
| `mobile-analysis-auto-ta-acoustic-proposal.png` | Mobile Analysis → Auto TA acoustic: gated relative-arrival proposal with diagnostics/exports | 390×9750 |

## Runtime smoke evidence (isolated `/tmp` dirs)

- **Diagnostics/export:** generated the sanitized bundle in runtime and
  exercised channel read; export metadata showed `application/json`,
  `zac-studio-diagnostics.json`, byte length and SHA-256, path-free JSON preview;
  trace counts showed bounded 200-entry raw log truncation with totals.
- **Persisted preset across launches:** launch 1 applied a staged H1 PEQ change
  (frequency 20→100 Hz), saved local preset `QA Mutated Preset` version 1 in
  `XDG_DATA_HOME/com.zac009.studio/presets/`, then exited. Launch 2 (fresh
  simulator at fixture baseline) listed the persisted preset, loaded its source
  snapshot with zero writes, selected it, prepared an approved dry-run restore
  plan, typed the exact restore plan id, executed restore
  (`result: restored`, `writesAttempted: 1`, `a1Frames: 1`, backup snapshot
  captured), and verified `persistedVerified: false`,
  `dspAudioEffectVerified: false`, `hardwareValidated: false`
  (`desktop-restart-restore-plan.png`, `desktop-restart-preset-restore-result.png`).
- **Offline Analysis runtime smoke (P4 remediation, synthetic inputs only):**
  desktop session imported the SYNTHETIC demo CSV (`m1`) and SYNTHETIC impulse
  pair (`m2` REF, `m3` SPK; 128 frames, 48 kHz mono 16-bit PCM, impulses at
  frames 64/59 — not hardware captures); listed uncalibrated flags/warnings and
  session-only messaging; previewed CSV log-frequency magnitude chart and WAV
  channel-0 waveform; ran Auto EQ against the global flat target (proposal:
  band slot 0 at 800.00 Hz, gain −3.288 dB, bandwidth 3.000 oct, Q 0.4041,
  cut; baseline/proposed weighted RMS 1.762/0.182 dB; `targetOverridesGlobal:
  false`, uncalibrated relative, no calibration-claim controls) and a real
  refusal after declaring clipping (`measurement flags report clipping`, no
  bands); ran Auto TA manual with the labelled synthetic 300 cm / 100 cm default
  rows (H1 reference 0 ms; H2 proposed 5.8309 ms, `core48k` raw candidate 280
  transport-valid but outside `{0,5,10,20}`, flagged `applyPolicyValid: false`
  and never clamped); ran Auto TA acoustic with default unvalidated calibration
  (refused: reference not validated, common clock/session not asserted, latency
  uncertainty not supplied) and then with `referenceValidated` +
  `commonClockSession` + latency uncertainty 0.1 ms (proposal: REF 0 ms, SPK
  relative delay 0.1042 ms, selected `core48k` raw 5 in policy set,
  confidence/ambiguity/drift diagnostics + repeat CSV). Mobile session repeated
  the same states at 390 px with the impulse pair imported before the CSV (`m1`
  REF, `m2` SPK, `m3` CSV); all 16 captures are real runtime states with no
  horizontal overflow/clipping observed and the capture script exited 0.
  No proposal was applied/staged/saved; all exports are browser-side
  Copy/Download of returned strings (no backend file write).
- No hardware/HID/USB/UART/device-node/network/audio-capture/playback path was
  invoked; simulator writes were simulator-only through the existing explicit
  confirmed commands, and Analysis commands performed zero device/simulator
  reads or writes.

## Reproducing the main screen captures

Two helper scripts are committed. `scripts/capture-screenshots.sh` starts an
isolated Xvfb/display and app instance, captures the 8 existing main screens at
desktop and mobile widths plus desktop Diagnostics with trace/export and
channel read, and cleans up `/tmp` state afterward.
`scripts/capture-analysis-screenshots.sh` launches fresh isolated app sessions
(desktop then mobile) and reproduces all 16 offline Analysis captures using
only the labelled SYNTHETIC demo CSV/impulse pair and example distances.

```bash
cd apps/studio
# build the debug binary first (if not already built; custom-protocol embeds dist/):
CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol
scripts/capture-screenshots.sh /tmp/zac-studio-capture-out
scripts/capture-analysis-screenshots.sh /tmp/zac-studio-analysis-capture-out
```

The interactive Presets/apply/verify/restore and persisted-preset restart
captures require typing dynamic plan ids read from the screen, so they are
operator-driven (no fault injection):

1. Launch the debug binary under Xvfb with isolated `HOME`/`XDG_*`/preset dirs.
2. Open **Diagnostics**, click **Read channel (read-only)** and **Generate
   sanitized export (in-memory)**; capture.
3. On **PEQ**, edit H1 band r00 frequency to `100` Hz (local draft only).
4. Open **Presets**, select channel `H1`, click **Review plan (dry run — no
   writes)**, capture review, type the displayed plan id, capture confirm,
   click **Apply to simulator (ephemeral)**, capture result, click **Verify
   state (read-only readback)**, capture verify.
5. Pick the apply backup snapshot in **Restore**, prepare the separate restore
   plan, capture, type the displayed restore plan id, capture confirm, execute
   restore, capture result.
6. Save a local preset of the mutated state (`Save simulator snapshot as local
   preset`), refresh/remount the Presets screen, capture library, inspect and
   compare.
7. Quit, relaunch with the same isolated `XDG_DATA_HOME`/preset dir (fresh
   simulator), open **Presets**, click **Load source snapshot for restore (zero
   writes)**, capture load result, select the loaded snapshot, prepare the
   restore plan, type its plan id, execute, capture restart result.
8. Error states: place a malformed JSON file in the isolated preset directory
   and refresh the library; remove a referenced preset file after listing and
   click **Load source snapshot for restore** to capture the structured
   `preset_not_found` error. An expired plan naturally shows `stale_plan`.
9. Offline Analysis states are reproducible without operator input via
   `scripts/capture-analysis-screenshots.sh` (synthetic CSV + impulse-pair
   imports, previews, Auto EQ proposal/refusal, Auto TA manual out-of-policy,
   acoustic default refusal and gated proposal at 1280 px and 390 px).

## Notes / remaining capture gaps

- jsdom axe-core checks (WCAG 2 A/AA; `color-contrast` disabled because jsdom
  has no layout/paint engine) report 0 violations across the 8 existing screens
  plus preset-load and diagnostics export/channel states and the Analysis
  Measurements list/preview, Auto EQ form/proposal/refusal, Auto TA manual
  proposal and acoustic form/refusal/proposal states; dark-theme token contrast
  is reviewed manually. Hidden retained Analysis panels are excluded from the
  accessibility tree via `hidden` and unique ids. Automated checks live in
  `src/test/accessibility.test.tsx`.
- All captures are 1280 px or 390 px wide; no horizontal page overflow or
  clipped controls were observed in the captures (wide technical tables scroll
  inside their own labelled `.table-scroll` regions). Touch targets are ≥44 px
  for nav/buttons/inputs (`src/styles.css`).
- Partial/unknown/fault-injected and mocked-IPC preview states are intentionally
  not committed as screenshots; see the real-vs-preview note above. The 38
  Phase 3 captures pre-date the Analysis nav item/sidebar-note, header-badge
  scoping and Connection `DEFAULT` tag changes and are kept as historical
  evidence; the 16 Analysis captures are from the current remediated branch
  (`feat/zac-studio-p4-remediate-ui`).
