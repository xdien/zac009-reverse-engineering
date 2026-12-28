# ZAC Studio — Phase 4 Independent Review (P4-05)

- **Branch / HEAD:** `feat/zac-studio-p4-review` at `6343c0b`
  (`docs: record Studio Analysis UI integration and start Phase 4 review`);
  worktree clean at start and at report time apart from this report.
- **Review scope:** Phase 4 diff `e401b2d..6343c0b` (P3 gate closure is
  `e401b2d`; all P4 integration commits `a7a796f`…`6343c0b`, with `cdf0c29`
  being the P4-04b UI commit) — `crates/zac009-analysis/**`,
  `crates/zac009-simulator` shared PEQ re-export,
  `apps/studio/**` (Analysis bridge, contracts, UI, tests, screenshots,
  scripts, README), root workspace membership/lockfile, and task-board.
- **Out of scope / not performed:** hardware characterization 4D; H1/H2/H3
  hardware gates remain unauthorized/NOT_REQUESTED. No hardware, HID, USB,
  UART, `/dev/hidraw*`, audio capture/playback, or network access was used.
- **Reviewer:** independent QA/reviewer (fresh review; prior reports were not
  treated as evidence). Only `docs/architecture/phase-4-review.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`, rustc /
  cargo `1.100.1`; frontend and Rust commands run with
  `CARGO_TARGET_DIR=/tmp/zac-studio-target`. Temporary `node_modules`,
  `dist/`, `src-tauri/gen/` and reviewer scratch dirs were removed. Runtime
  capture verification ran under isolated `/tmp` HOME/XDG/preset directories
  against the built debug binary and simulator only.
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline gate not yet accepted

No **Blocker** or **High** defect was found: the analysis library is
`std`-only with `unsafe_code = "forbid"`, the shared PEQ model matches the
Python oracle, FFT/WAV/CSV/Auto EQ/Auto TA numeric paths behave as documented
on independent checks, all 8 new bridge commands are offline/path-free/zero
device writes and are bounded, existing Phase 3 commands and flows still pass
their tests, and no hidden auto-apply/write/persistence path was found.

Three **Medium** defects block the offline gate under the project's
truthfulness/evidence standards: (M1) the Analysis UI makes false/unscoped
absolute "no filesystem" / "zero device/simulator reads" claims alongside local
file inputs, browser downloads and the global `Device reads: read-only` badge;
(M2) the Auto EQ calibration controls are self-attested and can emit
`calibratedSpl: true` without any validation in the app, under a confusing
label; and (M3) the acoustic Auto TA ambiguity/SNR/drift gating can report
false confidence (`conclusive: true`, high PSLR, or `drift_within_bound: true`)
for ambiguous multi-arrival or single-repeat inputs. Low polish/residual items
are listed below; they do not individually block the gate.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | 150 packages added, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` | **18 files, 179 tests passed**, 0 failed (16.31 s) |
| Frontend build | `npm run build` | `tsc --noEmit` + Vite build OK; `dist` JS 569.21 kB (gzip 148.81 kB), >500 kB chunk warning (acceptable for an offline local desktop bundle; noted) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | clean (exit 0) |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | clean (exit 0) |
| Studio Rust tests | `cargo test --offline` | **94 passed**, 0 failed (1 lib + 12 `analysis_service` + 6 `boundary` + 27 `contracts` + 6 `ipc_commands` + 16 `presets_ops` + 13 `remediation` + 13 `service`) |
| Root Rust format | `cargo fmt --all -- --check` | clean (exit 0) |
| Root Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | clean (exit 0) |
| Root Rust tests | `cargo test --workspace --offline` | **271 passed**, 0 failed (37 test targets; +85 P4 tests: 44 + 17 + 24) |
| Offline CI script | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python **Ran 308 tests in 33.482s — OK (skipped=7)**; Rust fmt/clippy/test 271 pass |
| Diff whitespace | `git diff --check e401b2d..6343c0b` | clean (exit 0) |
| Analysis capture script | `ZAC_STUDIO_BIN=/tmp/zac-studio-target/debug/zac-studio apps/studio/scripts/capture-analysis-screenshots.sh /tmp/zac-analysis-capture-verify` | 16 PNGs captured with dimensions matching README and **all 16 pixel-identical** (Pillow diff 0 pixels) to committed screenshots; script exit status was **1** after success — see L4 |

Frontend test files (18): `App.test.tsx`, `accessibility.test.tsx`,
`analysisContract.test.ts`, `analysisMeasurements.test.tsx`,
`analysisShell.test.tsx`, `analysisUtils.test.ts`,
`autoEqWorkspace.test.tsx`, `autoTaWorkspace.test.tsx`, `contract.test.ts`,
`crossoverScreen.test.tsx`, `diagnosticsScreen.test.tsx`,
`mixerScreen.test.tsx`, `peqMath.test.ts`, `peqScreen.test.tsx`,
`presetStaging.test.ts`, `presetsScreen.test.tsx`, `timeAlignment.test.ts`,
`timeAlignmentScreen.test.tsx`.

## Blocking findings (Medium)

### M1 (Medium, blocking) — Analysis copy makes false/unscoped absolute offline claims

- **Evidence:**
  - `apps/studio/src/components/AnalysisScreen.tsx:95-101` says:
    "This area is completely offline: zero device/simulator reads or writes,
    zero A1/A2 frames, no filesystem, network, audio playback/capture or
    hardware access."
  - The same screen renders local file pickers
    (`apps/studio/src/components/analysis/MeasurementsPanel.tsx:439-448`
    CSV input and `:549-558` WAV input) read via `FileReader`
    (`analysisUtils.ts:82-124`), and Copy/Download controls
    (`AnalysisShared.tsx:110-125`) where Download creates a Blob/anchor
    browser download (`analysisUtils.ts:334-359`). `MeasurementsPanel.tsx:1043-1047`
    also says "no file system write" directly above Download buttons.
  - The global header keeps `Device reads: read-only`
    (`apps/studio/src/App.tsx:122-125`) next to `Offline analysis: no device
    writes` (`:131-135`) on the Analysis screen, while the lede claims zero
    device/simulator reads. The app also performs a read-only connection read
    on startup (`App.tsx:45-57`), so the absolute claim is not true of the
    running app/screen context. The backend limitation string repeats "no
    filesystem" (`apps/studio/src-tauri/src/measurements.rs:47`).
  - Visible in committed `desktop-analysis-measurements.png` and
    `mobile-analysis-measurements.png` (reproduced pixel-identically from the
    current build): the lede says "no filesystem" immediately above "Choose
    CSV file"/"Choose WAV file", and the header shows both badges.
- **Impact:** factual misstatement of the local-file/export behavior and
  ambiguous device-read status on a safety/evidence-oriented screen; contradicts
  the project's truthful-labeling requirements even though no device write or
  backend filesystem path exists.
- **Minimal fix:** scope the claims precisely in `AnalysisScreen`, the responses
  (`ANALYSIS_NO_DEVICE_NOTE`) and the README: "Analysis commands perform zero
  device/simulator reads or writes, zero A1/A2 frames, and no backend
  filesystem/network/audio/hardware access. Local CSV/WAV files are read in the
  renderer via FileReader; exports are copied/downloaded browser-side (no Tauri
  filesystem plugin)." Replace "no file system write" with "no backend file
  write; Download uses the browser download mechanism." On Analysis, either
  hide the global read badge or scope it (e.g. `Other screens: device reads
  read-only` alongside `Analysis: zero simulator/device reads or writes`), and
  align the navigation announcement and tests; regenerate affected contract
  goldens whose `limitations` text changes.

### M2 (Medium, blocking) — Calibration claim/validation controls self-attest and can output `calibratedSpl: true` without validation

- **Evidence:**
  - `apps/studio/src/components/analysis/AutoEqPanel.tsx:876-897` offers
    checkboxes `"Calibrated SPL claimed (unvalidated unless validated)"` and
    `"Calibration chain explicitly validated"`. Both default false (good), but
    the app has no calibration chain or verification path; checking both simply
    sends `calibratedSpl: true, calibrationValidated: true` to the backend.
  - Bridge copies the flags verbatim (`apps/studio/src-tauri/src/analysis.rs:1510-1523`);
    the library only checks `calibrated_spl && !calibration_validated`
    (`crates/zac009-analysis/src/auto_eq.rs:1292-1298`) and then sets
    `calibrated_spl = true` when both are true
    (`auto_eq.rs:2082-2084`). The proposal omits the
    `uncalibrated_relative_input` warning and the UI shows `calibratedSpl: true`
    (`AutoEqPanel.tsx:1173-1179`).
  - Independent repro (temp crate, default uncalibrated input vs same input
    with both flags true):
    `CAL_SELF_ATTEST calibrated_spl=true input_flag=true
    warnings=["nominal_model_unmeasured","no_measured_before_after","uncertainty_not_supplied"]`.
  - The UI copy (`AutoEqPanel.tsx:847-852`) simultaneously says "calibration is
    never auto-marked as validated"; the label is confusing and the
    "explicitly validated" checkbox is a user self-attestation the Studio app
    cannot substantiate.
- **Impact:** an unvalidated imported CSV can be labeled `calibratedSpl: true`
  in proposal/export artifacts from two clicks, conflating a caller assertion
  with validated calibration (roadmap 4A/B requirement to avoid conflating raw
  measurements with calibrated SPL).
- **Minimal fix:** either remove the calibration-claim/validation controls from
  the Analysis UI until a real calibration workflow exists, or force Studio
  bridge proposals to `calibrated_spl = false` / `calibration_validated =
  false` and state clearly that the app performs no calibration-chain
  validation. If external trusted callers keep the library flags, relabel the
  UI as "caller self-declaration (not validated by ZAC Studio)" and never
  display `calibratedSpl: true` as a validated state; add a test for the
  Studio-level restriction.

### M3 (Medium, blocking) — Acoustic Auto TA gating can emit false confidence

- **Evidence (a) close secondary peaks hidden by the exclusion radius:**
  - `crates/zac009-analysis/src/auto_ta/acoustic.rs:209-210` defaults
    `peak_exclusion_radius_samples = 4`, `min_peak_to_sidelobe_ratio_db = 6.0`.
    The second-peak scan skips every lag within `distance <= exclusion`
    (`:2116-2129`); if no peak remains, PSLR is `None` (`:2153-2163`) and the
    gate is skipped (`:2185-2194`), while `AmbiguityDiagnostics.conclusive` is
    unconditionally `true` for proposals (`:2612-2618`).
  - Independent repro (48 kHz, default config; reference delta at index 128,
    speaker two equal deltas at 123 and 123+sep):
    - `sep=5` / `sep=6`: refused `AmbiguousPeak` (PSLR ~0.032 / 0.017 dB).
    - `sep=1..4`: **proposal** with `conclusive=true`, PSLR ~316–320 dB, and
      delays `0.093750 / 0.106671 / 0.043664 / 0.019564 ms`. True lags are
      `(5, 5-sep)` samples: `sep=1` blends to ~4.5 samples between the two
      equal arrivals, while `sep=2..4` happen to land near one of the two
      lags (~5.12, ~2.10, ~0.94 samples) despite the equal alternative;
      `sep=2` yields raw 5 (policy-valid) for equal arrivals at lags 5 and 3.
  - The fractional windowed-sinc interpolation blends the two nearby peaks
    into an arbitrary intermediate peak while the diagnostics report
    conclusive/high-confidence.
- **Evidence (b) SNR gate silently skipped on short traces:**
  - `estimate_trace_snr` returns `None` when all samples fall inside the
    exclusion window (`count == 0`, `acoustic.rs:1318-1336`); `prepare_trace`
    only gates when `effective_snr_db` is `Some` (`:1819-1832`), and
    `min_samples_per_trace=8` with radius 4 can exclude all 8 samples for a
    central peak. Independent repro: 8-sample noisy traces with energy at
    samples 0/5, `effective_snr_db=None`, accepted proposal with peak ~0.936.
- **Evidence (c) sequential drift "within bound" with one repeat:**
  - With `sequential_capture=true` and one repeat per channel, `spread` is
    `max-min = 0` (`acoustic.rs:2480-2482`), the drift check compares `0 <=
    bound` (`:2506-2516`), and the row reports `drift_within_bound: true`
    (`:2586-2593`) even though no sequential drift was measurable. The UI
    defaults to one repeat per channel and does not expose repeat/drift
    reasoning beyond the flag.
- **Impact:** false-confidence gating in the core 4C promise (peak ambiguity,
  SNR/energy, sequential drift). Proposals are offline-only, but operators may
  trust `conclusive`/policy-valid outputs that are not supported by the input.
- **Minimal fix:** detect comparable local maxima inside the exclusion/main
  lobe (or require a unimodal correlation window) and refuse or mark
  inconclusive instead of hardcoding `conclusive: true`; treat an unmeasurable
  SNR (`None` with no declared SNR) conservatively, or reject too-short traces
  that leave no noise samples; refuse/flag sequential capture when no channel
  has ≥2 repeats (or record "drift not assessed" rather than true); add
  regression tests for these cases.

## Non-blocking findings / polish (Low)

### L1 (Low, polish) — Warning duplication, raw-code hierarchy, and repeated raw blocks

- **Evidence:** proposal responses copy `summary.warnings` into
  `response.warnings` (`apps/studio/src-tauri/src/analysis.rs:1303,1328` and
  equivalents at `:1611,1635`; acoustic `:1924-1950`); the UI renders the same
  warnings visibly (`AutoEqPanel.tsx:1388-1399`; `AutoTaPanel.tsx:918-929,
  2174-2185`) and again inside `ResponseLimitations`/`ResponseLimitationsBlock`
  (`AutoEqPanel.tsx:1436-1439`; `AutoTaPanel.tsx:958-961,2229-2232`). Warnings
  and labels are raw snake_case/camelCase identifiers (`proposalOnly`,
  `uncalibrated_relative_input`, `referenceValidated`, `Pslr gate`, etc.), and
  manual/acoustic rows repeat policy issues and selected raw mapping twice
  (`AutoTaPanel.tsx:891-912` and `RawMappingSummary`).
- **Fix:** one deduplicated warning list with human-readable text + severity
  hierarchy; keep raw codes in the export/advanced detail; avoid repeating the
  selected mapping/issue block.

### L2 (Low, polish) — Proposal JSON and Export JSON are identical duplicate items

- **Evidence:** backend sets `export_json` to the same string as
  `proposal_json` (`analysis.rs:1320-1322`, `1628-1630`, and acoustic
  `1942-1944`); UI presents both as separate copy/download choices
  (`AutoEqPanel.tsx:1403-1417`; `AutoTaPanel.tsx:933-947,2189-2203`).
  Screenshot `desktop-analysis-auto-eq-proposal.png` shows both at 5795 bytes.
- **Fix:** expose one JSON export item (or make `exportJson` a distinct
  machine-oriented schema); update contracts/types/README and tests.

### L3 (Low, polish/gating tradeoff) — Acoustic false-refusal/narrowband and UI config limits

- **Evidence:** default fixed 4-sample exclusion and 6 dB PSLR reject clean
  band-limited single-arrival pulses: independent probe with the test's
  `sinc_pulse` shape at bandwidth 0.125 and 0.0625 produced
  `AmbiguousPeak` (~4.77 / 1.67 dB) with no noise or second arrival. The
  default `min_snr_db=20` additionally treats out-of-window ringing as noise
  for some band-limited shapes, and `effective_snr_db = min(declared,
  estimated)` (`acoustic.rs:1821`) means a caller cannot override a
  biased-low estimate with a known declaration. The UI sends only
  `{ encodingModel }` as config (`AutoTaPanel.tsx:1226-1228`), so the acoustic
  thresholds/exclusion/declared overrides are not tunable in the desktop
  workspace. Separately, the UI permits up to 64 channel rows
  (`AutoTaPanel.tsx:1482-1487`) while library defaults cap `max_channels=32`
  and `max_repeats=16` (`acoustic.rs:212-213`); the store bounds total WAVs to
  32, but a 17–32-repeat channel can still hit a backend refusal not explained
  in the UI.
- **Fix:** expose config controls (or at least guidance) for exclusion
  radius/PSLR/SNR and/or sample-width assumptions; ensure UI row/repeat caps
  match the effective library config; document the false-refusal tradeoff.

### L4 (Low, polish) — `capture-analysis-screenshots.sh` exits 1 after successful capture

- **Evidence:** `apps/studio/scripts/capture-analysis-screenshots.sh:40-46`
  `cleanup()` ends with `[ -n "$WORK" ] && rm -rf "$WORK"`; `stop_app()`
  (`:77-83`) sets `WORK=""`, so the EXIT trap returns 1. Independent run
  captured all 16 expected screenshots (pixel-identical to committed files) and
  printed `Captured 16 Analysis screenshots...`, then the shell reported
  `CAPTURE_EXIT=1`.
- **Fix:** end `cleanup()` with `return 0` or `|| true` (and avoid relying on a
  failing final `[ ... ] &&` test).

### L5 (Low, UX) — Switching Analysis tabs discards form/result state

- **Evidence:** panels are conditionally mounted only for the active tab
  (`AnalysisScreen.tsx:145-169`); inside Auto TA, Manual and Acoustic sections
  likewise unmount on section switch (`AutoTaPanel.tsx:136-157`). Moving to
  Measurements to check/import data loses typed inputs, previews and computed
  proposal/refusal results; in-flight responses are intentionally dropped by
  race guards.
- **Fix:** keep panels mounted (hidden) or lift form/result state to the
  Analysis screen; at minimum warn or document the loss.

### L6 (Low, diagnostics/validation) — Residual reason taxonomy and target-frequency validation gaps

- **Evidence:** `ResidualReason::NarrowNotchBoostExcluded` and
  `MinSeparationConstraint` are never emitted (`auto_eq.rs:815-832`); the
  deep-dip branch `narrow || depth >= threshold` makes `NoImprovingCandidate`
  unreachable there and labels all deep residuals `DeepCancellationNotFilled`
  (`:3121-3132`); an excess with `max_cut_db <= 0` emits `BoostCapLimit`
  (`:3178-3182`, misnamed for a cut-capability block); `saw_narrow_boost_block`
  is computed then discarded (`:2668,2777`). `validate_target` checks control
  point frequencies for finite/positive/monotonic/range vs the grid but not
  `< Nyquist` (`:1542-1598`); a probe with control points `[20, 100000]` at
  48 kHz was accepted (no effect on grid evaluation).
- **Fix:** emit the specific variants or remove dead names; rename/use a
  cut-cap reason; validate control-point frequencies against Nyquist and add
  tests.

### L7 (Low, pre-existing/accessibility clarity) — Static "Active" tag on Connection can look like the current page

- **Evidence:** `apps/studio/src/navigation.ts:22` hardcodes Connection as
  `kind: "active"` while every other item, including Analysis, is `"ready"`;
  `App.tsx` renders the tag unchanged on every screen. In
  `mobile-analysis-*.png` the Connection row shows `ACTIVE` while Analysis is
  selected. The true current-page state is present via `aria-current="page"`
  and the teal border, so Analysis active state itself works on mobile
  (verified in screenshots and tests). Pre-existing from Phase 3, but more
  visible with the 9th nav item.
- **Fix:** derive the tag/current indicator from `activeView` or rename the
  static badge (`Ready`/remove), so only the selected page reads active.

### L8 (Low, residual performance) — Synchronous worst-case compute and bundle warning

- **Evidence:** temporary debug probes measured Auto EQ 2048-grid /
  128-iteration / max-filter limit at ~2.33 s for 6 accepted bands, and a
  single 262144-sample acoustic pair at ~0.87 s; multi-channel/multi-repeat
  requests are bounded by the 32 MiB store cap but can still run for many
  seconds synchronously on Tauri command dispatch. Vite warns the frontend
  chunk is 569.21 kB (>500 kB); acceptable for a local offline desktop bundle,
  but worth tracking.
- **Fix:** consider async/worker execution and progress/cancel for long
  analysis requests, and optionally lower grid caps or code-split; no gate
  blocker from the measured bounds.

## Repo / scope / security verification

- **Diff scope (`e401b2d..6343c0b`):** only expected areas changed:
  `crates/zac009-analysis/**` (new), `crates/zac009-simulator` PEQ re-export,
  `apps/studio/**` (Analysis bridge/UI/contracts/tests/screenshots/scripts/
  README), root `Cargo.toml` workspace member + `Cargo.lock` local package,
  `apps/studio/src-tauri/Cargo.toml` + `Cargo.lock` local path dependency, and
  `docs/architecture/task-board.md`. No changes to `python-zac009/**`,
  `fixtures/**`, original evidence, root `README.md`/license/release metadata,
  `apps/studio/package.json`/`package-lock.json`, Tauri capabilities or
  `tauri.conf.json`.
- **Git hygiene:** `git diff --check` clean; no secrets or personal absolute
  paths in tracked Phase 4 additions (only synthetic test placeholders such as
  `/home/someone` in assertions/negative tests); worktree clean before this
  report.
- **Dependencies/unsafe:** `zac009-analysis` has no external dependencies;
  `unsafe_code = "forbid"` at workspace/crate/studio levels; no new npm
  dependencies (axe-core was prior Phase 3); capabilities remain
  `core:default` only; no shell/fs/http/process/HID/audio plugins.
- **No hidden hardware/fs/network/audio paths:** new analysis/measurement code
  has no `std::fs`, `std::net`, process/command, hidapi, device-node or audio
  APIs; boundary tests scan production sources; analysis/measurement commands
  do not touch `StudioService.inner`, simulator logs, operation history, A1/A2
  frames, presets or drafts. Independent backend tests and static scans agree.
- **Bounds/privacy:** CSV 2 MiB bridge cap + library 4 MiB/100k rows; WAV
  base64 4 MiB bridge cap + strict decoder + WAV 16 MiB/8M frames/64 channels;
  32-measurement / 32 MiB estimated store cap; preview ≤256 points; grid ≤2048,
  target control points ≤512, Auto EQ total measurement points ≤200k; manual/
  acoustic channels ≤64, repeats ≤64/channel and ≤1024 total; exports ≤4 MiB;
  strict `[A-Za-z0-9_-]+` ids; sanitized basenames/control-free labels; no raw
  payload logging or CSV metadata echo; error details bounded/path-free.
- **No hidden apply/write:** none of the 8 new commands writes a device,
  simulator, preset or draft; no apply/stage/save button exists in Analysis;
  proposal/refusal flags remain `proposal_only=true`, `auto_apply=false`,
  `hardware_gate_required=true`, `measured_before_after=false`,
  `dsp_effect_verified=false`, `hardware_validated=false` (proposal paths).
  Existing 18 commands and Phase 3 flows retain their tests.

## Library correctness checks (independent)

- **4A PEQ:** independent Python RBJ reimplementation matched Rust complex
  responses for raw/octave/Q cases and 48/44.1/96 kHz to ~1e-16–1e-15;
  bandwidth raw/oct mapping/validation and labels checked; simulator public
  PEQ API re-exports identically (existing tests pass).
- **4A FFT/spectrum/transfer/WAV/CSV:** independent Python DFT matched
  `fft_radix2` to ~1e-15 and IFFT round-trip error ~1.6e-15; windowed/one-sided
  spectrum known-tone checks pass; transfer/coherence code review and tests
  show no zero-division/NaN traps; 2,000 random-byte `parse_wav` fuzz inputs
  produced zero panics and no success; WAV bounds/sign-extension/float-NaN/
  compressed rejection and CSV units/calibration/row-order tests pass;
  synthetic fixture provenance is explicitly SYNTHETIC.
- **4B Auto EQ:** deterministic objective/regularization/constraint checks,
  multi-position averaging, target override, refusals, deep-cancellation
  non-filling, export determinism and pathological inputs pass; independent
  probes exercised maximal grid/iteration/multi-band constraints with finite
  results and no NaN/overflow; no "flat"/measured/DSP-effect claims found. Dead
  reason variants/target Nyquist validation noted in L6.
- **4C Auto TA:** manual formula `c(T)=343*sqrt((273.15+T)/293.15)`, farthest
  tie-break, unit conversions, unrounded calculations, display rounding and
  `core48k`/`dcp680` raw mapping match existing core/TS reference behavior and
  `{0,5,10,20}` policy without clamping (the 9.95–10 ms DCP680 boundary matches
  core `encode_raw` behavior); acoustic sign/fractional interpolation tests
  pass, but gating finds M3/L3. Proposal flags and semantic separation notes
  are truthful; diagnostics are exported deterministically.

## Screenshots / docs / packaging

- **16 new Analysis screenshots:** 8 desktop (1280 px) and 8 mobile (390 px);
  every file matches the README inventory dimensions; all are real runtime
  captures from the built debug binary with clearly labeled SYNTHETIC/example
  inputs (no hardware/measured claims), and a fresh run of
  `capture-analysis-screenshots.sh` reproduced all 16 **pixel-identically**
  (Pillow difference 0) with matching dimensions. Vision/crop inspection
  confirmed proposal/refusal labels, policy badges, raw mappings, warnings,
  exports and mobile layout; no horizontal overflow bright pixels at the
  right edge. The copy issues M1/M2/M4 are visible in these screenshots.
- **38 older Phase 3 screenshots:** documented in
  `screenshots/README.md` as historical pre-Analysis captures (older nav /
  sidebar note). They are stale relative to the current build but explicitly
  labelled and retained as Phase 3 evidence; **acceptable as historical
  evidence**, though moving/annotating them further (e.g. filename/HISTORICAL
  banner) would reduce reader confusion. The 16 new captures are current.
- **Capture scripts:** `capture-analysis-screenshots.sh` is documented and
  reproducible modulo hard-coded coordinates and the exit-status bug L4;
  `capture-screenshots.sh` was only partially re-run (first desktop screens
  rendered under Xvfb) and is unchanged apart from its comment/feature flag;
  Phase 3 flows are covered by tests and prior capture evidence. Scratch
  artifacts were cleaned.
- **READMEs:** `apps/studio/README.md` documents commands/limits/flags and
  counts matching the reproduced gates (179 FE / 94 Studio / 271 root Rust /
  308 Python skipped=7 / 54 screenshots), with no hardware/auto-apply claims;
  it correctly says "no filesystem plugin" while UI copy needs M1's scoping;
  README should be updated alongside M1/M2. `zac009-analysis/README.md`
  documents algorithms/limits/labels accurately except where M3/L3/L6 refine
  gating/diagnostic wording.
- **Packaging:** `apps/studio/src-tauri/tauri.conf.json` and capabilities are
  unchanged from accepted Phase 3; debug binary from the current source built
  successfully and ran the Analysis/runtime captures. A full `.deb` bundle
  rebuild was attempted but the bundler copy step failed with `Disk quota
  exceeded (os error 122)` under the host `/tmp` quota (`/tmp` had ~3.2 GiB
  free and a 217 MB debug binary); this is an environment disk-quota
  limitation, not a code/config regression. Self-contained `.deb` smoke and
  Windows/macOS packaging remain unverified in this review.
- **Residual verification limitations:** axe-core tests are non-vacuous
  (jsdom DOM states with WCAG 2 A/AA rules; 0 violations) but disable
  `color-contrast` and do not include a real WebView/browser E2E or runtime
  fault injection; runtime capture gaps for operator-driven dynamic/error
  states remain documented in `screenshots/README.md`; real hardware/4D and
  live audio capture are intentionally not implemented.

## Roadmap Phase 4 scope / exit and 4D

- **4A (analysis foundation):** delivered (pure-std crate, nominal RBJ/FFT/
  window/transfer/coherence, WAV/CSV import, synthetic fixture, labels,
  validation); caveats L6/L3 and the UI copy fixes.
- **4B (Auto EQ):** delivered (deterministic constrained proposal-only
  optimizer, editable target, averaging, uncertainty, residual/rejection
  reporting, exports, refusals, UI); M2 calibration semantics and L1/L2/L6
  polish need remediation. No flat/measured/DSP/apply claims.
- **4C (Auto Time Alignment):** manual calculator delivered with policy/raw
  diagnostics; acoustic estimator delivered with gating/exports, but M3 must
  be fixed before the gating can be trusted as conclusive in the ambiguous
  cases above; L3 documents false-refusal/UI-config tradeoffs.
- **4D (hardware characterization):** **not performed and not authorized**
  (H2/H3 NOT_REQUESTED; no hardware interaction in this review). Before any
  real measurements/writes the owner must explicitly authorize the relevant
  H1/H2/H3 scope and the operator must provide: a permissioned hardware gate
  with exact baseline/SHA, single-variable reversible A/B/A tests, explicit
  write/restore confirmation and operator measurements (time-delay range
  beyond verified raw `{0,5,10,20}` only after static/safety review; additional
  PEQ bands/outputs/gain/bandwidth/spacing and cross-channel checks; routing/
  mute/enable safety; no limiter/unknown bypass); a validated live audio
  capture adapter selected/approved separately (e.g. cpal/platform validation)
  with calibrated mic/SPL chain and real latency/drift data; and Windows/macOS
  packaging validation. Until then, proposals remain offline nominal/INFERRED
  artifacts and no hardware write path exists.
- **Exit gate P4 offline:** functional offline analysis/optimization
  regression, reproducible synthetic examples, UI import/preview/proposal/
  export, and no unsupported auto-write are met; **gate remains CHANGES
  REQUIRED** until M1–M3 are addressed and Low items are triaged.
