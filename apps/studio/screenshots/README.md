# ZAC Studio screenshots (Phase 3 remediation)

- **Captured:** 2026-12-27–28 local (2026-12-27 UTC, matching plan timestamps in
  the UI) from branch **`feat/zac-studio-p3-remediate-ui`** (base `3038da0` plus
  the remediation changes in the working tree).
- **Binary:** Linux debug desktop binary built from this branch with
  `CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle`
  (in `apps/studio`), i.e. the embedded production frontend (`dist/`) inside the
  Tauri debug shell. Not a browser preview and not mocked IPC.
- **Environment:** Linux/Xvfb (`-screen 0 500x30000x24` for tall mobile pages),
  isolated `HOME`/`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME` and
  `ZAC_STUDIO_PRESET_DIR` under `/tmp`, `WEBKIT_DISABLE_COMPOSITING_MODE=1`,
  `LIBGL_ALWAYS_SOFTWARE=1`. No hardware, HID, USB, UART, device node or network
  path was accessed; H1/H2 remain unauthorized.
- **Method:** `xdotool` drives the real WebKitGTK window; ImageMagick `import`
  captures the window. Desktop width is **1280 px**; mobile width is **390 px**.
  Full-page captures resize the window to the page height (content bottom +
  margin); they are not stitched. The window starts at 1280×840 and is resized
  per capture; mobile relies on the 390 px CSS breakpoints.
- **Real vs preview:** **all committed captures are real Tauri runtime states**
  (no mocked-IPC preview images are committed). Failure/stale states captured
  from real runtime: malformed/missing local preset files
  (`desktop-presets-corrupt-file.png`, `desktop-preset-load-error.png`) and a
  naturally expired restore plan (`mobile-restore-stale-error.png`).
  Partial / `unknown_after_write` / `failed_before_write` / NACK / timeout /
  readback-mismatch / confirmation-mismatch states require simulator fault
  injection that the desktop UI/commands do not expose; they are verified by
  the mocked frontend tests (`src/test/presetsScreen.test.tsx`) and backend IPC
  fault tests (`src-tauri/tests/ipc_commands.rs`, `remediation.rs`). They are
  **not** shown as runtime screenshots here.

## Inventory

All images are lossless PNG captures from the debug binary. `desktop-*` are
1280 px wide; `mobile-*` are 390 px wide.

| File | State / screen | Dimensions |
|---|---|---|
| `desktop-connection.png` | Connection (full; updated truthful copy, scoped header badge) | 1280×2550 |
| `desktop-overview.png` | Overview — full page including all channel cards H1–H10 | 1280×11100 |
| `desktop-mixer.png` | Mixer routing matrix + local draft editor | 1280×2900 |
| `desktop-peq.png` | PEQ slots, chart, band detail + local draft | 1280×3750 |
| `desktop-crossover.png` | Crossover current/draft/disabled fields/predicted response | 1280×2500 |
| `desktop-time-alignment.png` | Time Alignment decode, draft, calculator | 1280×3900 |
| `desktop-diagnostics.png` | Diagnostics with trace counts/raw log/history, generated sanitized export metadata + preview, channel read H1 | 1280×5400 |
| `desktop-presets-library.png` | Presets page with saved local preset and jump nav | 1280×2600 |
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
| `mobile-connection.png` | Mobile Connection | 390×5050 |
| `mobile-overview.png` | Mobile Overview — full H1–H10 channel cards | 390×24100 |
| `mobile-mixer.png` | Mobile Mixer | 390×5050 |
| `mobile-peq.png` | Mobile PEQ | 390×6400 |
| `mobile-crossover.png` | Mobile Crossover | 390×4050 |
| `mobile-time-alignment.png` | Mobile Time Alignment | 390×8200 |
| `mobile-diagnostics.png` | Mobile Diagnostics with trace/export/channel read | 390×8300 |
| `mobile-presets-library.png` | Mobile Presets library + jump nav | 390×4350 |
| `mobile-preset-inspect.png` | Mobile preset detail | 390×5750 |
| `mobile-preset-compare.png` | Mobile compare result | 390×6750 |
| `mobile-plan-review.png` | Mobile dry-run apply plan review | 390×6150 |
| `mobile-plan-confirm.png` | Mobile typed apply confirmation | 390×6150 |
| `mobile-apply-result.png` | Mobile applied result + verify panel | 390×7700 |
| `mobile-verify.png` | Mobile verify result | 390×8800 |
| `mobile-restore-confirm.png` | Mobile restore plan + typed restore confirmation | 390×10700 |
| `mobile-restore-result.png` | Mobile restored result | 390×12350 |
| `mobile-restore-stale-error.png` | Real runtime expired-plan (`stale_plan`) restore error | 390×10500 |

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
- No hardware/HID/USB/UART/device-node/network path was invoked; all writes were
  simulator-only through the existing explicit confirmed commands.

## Reproducing the main screen captures

A helper script is committed at `scripts/capture-screenshots.sh`; it starts an
isolated Xvfb/display and app instance, captures the 8 screens at desktop and
mobile widths plus desktop Diagnostics with trace/export and channel read, and
cleans up `/tmp` state afterward.

```bash
cd apps/studio
# build the debug binary first (if not already built):
CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle
scripts/capture-screenshots.sh /tmp/zac-studio-capture-out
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

## Notes / remaining capture gaps

- jsdom axe-core checks (WCAG 2 A/AA; `color-contrast` disabled because jsdom
  has no layout/paint engine) report 0 violations across all 8 screens plus
  preset-load and diagnostics export/channel states; dark-theme token contrast
  is reviewed manually. Automated checks live in
  `src/test/accessibility.test.tsx`.
- All captures are 1280 px or 390 px wide; no horizontal page overflow or
  clipped controls were observed in the captures (wide technical tables scroll
  inside their own labelled `.table-scroll` regions). Touch targets are ≥44 px
  for nav/buttons/inputs (`src/styles.css`).
- Partial/unknown/fault-injected and mocked-IPC preview states are intentionally
  not committed as screenshots; see the real-vs-preview note above.
