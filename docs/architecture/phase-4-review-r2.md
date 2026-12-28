# ZAC Studio — Phase 4 Independent Re-Review (P4-08)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r2` at `dc108b7`
  (`docs: complete remediation and start Phase 4 re-review`); worktree clean at
  start and at report time apart from this report.
- **Review scope:** Phase 4 diff `e401b2d..dc108b7` (P3 closure `e401b2d`), with
  the remediation window `a8c9f77..dc108b7` (`a8be10a`, `9e37b1e`, `e9067b8`,
  `d7b6f80`, `6d864c8`, `c3eae7f`, `dc108b7`) reviewed independently against
  `docs/architecture/phase-4-review.md` (P4-05, `a8c9f77`). Prior remediation
  reports/task-board claims were not treated as evidence.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, or network installs were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r2.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`; frontend
  commands run with `npm ci --offline`; isolated `/tmp` HOME/XDG/preset dirs
  for the runtime capture rerun under Xvfb. Temporary `node_modules`, `dist/`,
  `src-tauri/gen/`, probe crates and capture scratch were removed.
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline gate not yet accepted

No **Blocker** or **High** defect was found. **M1 and M2 are closed. M3 is only
partially closed**: one reproducible Medium-class acoustic ambiguity-gate
bypass remains (finding **R1** below), plus Low polish/residual items. All
reproduced gates pass (186 FE tests, 96 Studio Rust, 281 workspace Rust, 308
Python skipped=7, axe 0, 16/16 screenshots pixel-identical, capture script
exit 0), and the scope/security boundary is unchanged.

- **Prior M1 (unscoped offline/no-filesystem claims): CLOSED.**
- **Prior M2 (self-attested calibration): CLOSED.**
- **Prior M3 (acoustic false confidence): PARTIALLY CLOSED — R1 (Medium)
  remains open.**
- **Prior L1/L2/L4/L5/L6/L7: CLOSED.** **L3/L8: partially addressed /
  residual Low** (non-blocking); new Low residuals R2–R5 listed below.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | 150 packages added, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` | **18 files, 186 tests passed**, 0 failed |
| Frontend build | `npm run build` | `tsc --noEmit` + Vite build OK; `dist` JS 579.60 kB (gzip 151.84 kB), >500 kB chunk warning accepted (offline local bundle) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed (1 lib + 13 `analysis_service` + 6 `boundary` + 28 `contracts` + 6 `ipc_commands` + 16 `presets_ops` + 13 `remediation` + 13 `service`) |
| Root Rust format | `cargo fmt --all -- --check` | exit 0 |
| Root Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | exit 0 |
| Root Rust tests | `cargo test --workspace --offline` | **281 passed**, 0 failed |
| Offline CI script | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python **Ran 308 tests — OK (skipped=7)**; Rust fmt/clippy/test pass |
| Debug binary (embedded frontend) | `cd apps/studio && CARGO_TARGET_DIR=/tmp/zac-studio-target CARGO_NET_OFFLINE=true npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol` | exit 0, built `/tmp/zac-studio-target/debug/zac-studio` |
| Analysis capture script | `ZAC_CAPTURE_DISPLAY=:97 ZAC_STUDIO_BIN=/tmp/zac-studio-target/debug/zac-studio apps/studio/scripts/capture-analysis-screenshots.sh /tmp/p4r2-capture-out` | **exit 0**, `Captured 16 Analysis screenshots`; all 16 **0 difference pixels** vs committed PNGs |
| Diff whitespace | `git diff --check e401b2d..dc108b7` | clean (exit 0) |

## Prior findings closure (independent verification)

### M1 — Analysis offline/filesystem copy claims: **CLOSED**

- `AnalysisScreen.tsx:100-137` now scopes the eyebrow/lede/badges to
  "Analysis commands perform zero device/simulator reads or writes… no backend
  filesystem, network… access. Imported CSV/WAV files are read locally in the
  browser renderer (FileReader/file picker) and exports use browser
  Copy/Download only (the browser may save a downloaded file where you
  choose)." No "no filesystem"/"no file system write" copy remains in the
  Analysis UI (asserted in `analysisMeasurements.test.tsx:90-91,543`).
- `App.tsx:123-143` replaces the global `Device reads: read-only` badge on
  Analysis with `Analysis commands: zero device/simulator I/O` +
  `Other screens: device reads read-only`; README `:66-70` explicitly
  acknowledges the app's read-only startup connection read and the Presets
  simulator-write badge. Navigation announcement (`App.tsx:63`) is scoped to
  analysis commands.
- `measurements.rs:47` `ANALYSIS_NO_DEVICE_NOTE` is now the scoped sentence
  (backend/commands boundary + renderer FileReader + browser downloads); all
  **12** analysis contract goldens carry the new text and no legacy
  "Offline analysis only … no filesystem" wording remains in
  `apps/studio/contracts`.
- Search found remaining "no filesystem" phrases only where truthful: crate
  scope in `crates/zac009-analysis/{README.md,src/lib.rs,measurement.rs,wav.rs,export.rs}`
  ("no filesystem I/O is performed" by the pure library), `lib.rs:17`
  ("no filesystem plugin is installed"), `DiagnosticsScreen.tsx:708` ("no file
  is written by the app and no filesystem plugin is used"; browser download
  scoped), and the stale README bullet noted as **R2-Low**.
- Committed screenshots (desktop/mobile Measurements, Auto EQ, Auto TA) show
  the scoped lede and header badges; regenerated captures are pixel-identical.

### M2 — Calibration self-attestation: **CLOSED**

- UI: `AutoEqPanel.tsx:848-891` keeps only non-calibration flags (clipping,
  low SNR/noise floor, phone mic); calibration-contract/validation checkboxes
  are absent (asserted in `autoEqWorkspace.test.tsx:97-108`). `buildRequest`
  always sends `calibratedSpl: false`, `calibrationValidated: false`
  (`AutoEqPanel.tsx:456-462`); the fixed notice explains SPL calibration
  validation is not implemented (`:850-857`, `AnalysisScreen.tsx:130-137`);
  stale `calibration_validation_unsupported` errors render safely
  (`AutoEqPanel.tsx:1022-1030`, tested at `autoEqWorkspace.test.tsx:724-757`).
- Bridge: `analysis.rs:1387-1391` rejects any request with either flag true
  with path-free `calibration_validation_unsupported`
  (`error.rs:376-390`; details `reason`/`unsupported`, no payload echo);
  `analysis.rs:1512-1518` forces `MeasurementFlags` calibration fields false
  for every accepted request. Service tests cover `(true,false)`, `(false,true)`,
  `(true,true)` rejection and uncalibrated output
  (`analysis_service.rs:1102-1177`); contract test
  `auto_eq_calibration_claim_contract_rejects_without_payload_echo`; passed in
  our run.
- Library: `MeasurementFlags` docs relabeled caller self-declarations;
  `calibration_claim_self_declared_unvalidated` warning and
  `SelfDeclaredCalibrationUnvalidated` refusal reason added; independent probe:
  `(true,true)` → proposal `calibrated_spl=true` with
  `calibration_claim_self_declared_unvalidated` warning (caller self-declared
  only, documented); `(true,false)` → refused with
  `UnvalidatedCalibrationClaim` + `SelfDeclaredCalibrationUnvalidated`;
  `(false,false)` → uncalibrated proposal with `uncalibrated_relative_input`;
  `(false,true)` → uncalibrated proposal + both warnings. README documents the
  split and Studio rejection (`crates/zac009-analysis/README.md:154-173`).

### M3 — Acoustic ambiguity/SNR/drift gating: **PARTIALLY CLOSED — R1 remains**

Fixed and independently reproduced:

- **Equal close delta peaks sep 1..12 refused:** reference delta at 128,
  speaker equal deltas at 123 and 123+sep → all `REFUSED AmbiguousPeak`
  (2.08 dB at sep=1 down to ~0.0004 dB at sep=12); no proposal. Equal/unequal
  deltas with secondary amplitude ≥ 0.54 (true PSLR ≤ 5.35 dB) also refused.
- **Clean narrowband pulses accepted:** bandwidth 0.25 / 0.125 / 0.0625
  windowed-sinc pulses at integer and 0.25/0.5-sample offsets → proposal with
  correct delay (exact to 1e-6 ms in probes), conclusive `true`, PSLR 15.4 /
  23.2 / 63.6 dB. Bandwidth 0.03125 refused `LowSnr` 18.5 dB < 20 (SNR gate,
  not ambiguity).
- **Short traces / unmeasurable SNR:** 8- and 9-sample central-peak traces
  refused `SnrNotMeasurable` (all samples inside the 4-sample exclusion
  window); 8-sample trace with energy at 0/5 refused (`LowSnr` 7.96 dB or
  `SnrNotMeasurable` depending on peak index); declared SNR does not bypass
  the unmeasurable-floor refusal (test `short_traces_without_noise_samples_have_unmeasurable_snr_refused`).
- **Single-repeat sequential capture refused:**
  `SequentialDriftUnmeasurable { repeat_count: 1, min_repeats: 2 }`; 2 repeats
  accepted with spread checked against the bound (0/1/2-sample spread within
  0.25 ms accepted, `drift_within_bound: true`).
- `AmbiguityDiagnostics.conclusive` is now derived from peak-correlation and
  PSLR gates rather than hardcoded (`acoustic.rs:2794-2795`).

**Remaining Medium defect — R1 (see below):** an adjacent-sample
secondary arrival with amplitude ≈ 0.501–0.539 of the primary (true
PSLR ≈ 5.35–6.00 dB, i.e. below the configured 6 dB gate for 0.501–0.539) is
still accepted as a conclusive policy-valid proposal with reported PSLR
~315–318 dB and an interpolated blended delay. The new plateau detector
computes its comparability floor from the interpolated peak
(`peak_correlation_abs`, `acoustic.rs:2285-2294`), which overshoots on a
discontinuous adjacent shoulder, so the shoulder sample falls below the floor,
is also not a discrete local maximum (`:2221-2248`), and is never counted.
The reported PSLR is then computed from a near-zero FFT residual
(`:2336-2346`) instead of the true secondary sample.

### Low items L1–L8

| Item | Status | Verification / residual |
|---|---|---|
| L1 warning duplication/jargon | **Closed** | `AnalysisNotes` dedupes via `Set` and shows human-readable text with raw codes + limitations in one collapsed `TechnicalDetails`; refusal reasons get concise summaries + raw reason; single selected raw mapping marked once (`AutoTaPanel.tsx:945-990,2128-2173`); tests assert single occurrence (`autoEqWorkspace.test.tsx:236-247`, `autoTaWorkspace.test.tsx:218-228,611-617`). Residual polish: controls/technical details still show raw identifiers (intended technical detail); no severity hierarchy beyond human text. |
| L2 duplicate export JSON | **Closed** | `exportJson` removed from DTOs, TS types, contracts, tests; `grep exportJson` finds no contracts/type uses; statements show `proposalJson`/`refusalJson` + CSV/diagnostics once each; tests assert no `Export JSON` button. |
| L3 acoustic config/limits tradeoff | **Partially addressed / residual Low** | UI caps now aligned to library defaults (`MAX_ACOUSTIC_CHANNELS=32`, `MAX_ACOUSTIC_REPEATS_PER_CHANNEL=16`; defensive validation + visible limits note; manual 64 matches bridge); crate README documents false-refusal tradeoff. Residual: UI still sends only `{ encodingModel }` (no exclusion/PSLR/SNR/declared-override controls), and `effective_snr_db = min(declared, estimated)` still cannot override a biased-low estimate with a better caller declaration. |
| L4 capture script exit status | **Closed** | `capture-analysis-screenshots.sh` cleanup preserves status and `stop_app` clears only after cleanup; independent rerun exited **0** and reproduced all 16 PNGs pixel-identically. |
| L5 tab state retention | **Closed** | `AnalysisScreen` lazily mounts tabs and keeps them mounted hidden; `AutoTaPanel` does the same for Manual/Acoustic; in-flight responses resolve into hidden panels; tests cover both levels (`autoEqWorkspace.test.tsx:686-722`, `autoTaWorkspace.test.tsx:349-388,844-883`); `hidden` excludes hidden panels from a11y tree (asserted in `analysisShell.test.tsx:103-106`), unique ids. |
| L6 taxonomy/target Nyquist | **Closed** | `CutCapLimit` added and emitted for zero-cut excess (probe: `["CutCapLimit"]`); `NarrowNotchBoostExcluded`, `MinSeparationConstraint`, `BoostCapLimit` tests pass; target control point > Nyquist refused (`FrequencyAboveNyquist { field: "target control point frequency_hz", frequency_hz: 100000.0, nyquist_hz: 24000.0 }`; exact Nyquist accepted) — independently probed. |
| L7 nav Active tag | **Closed** | `navigation.ts:22,34` uses non-state `start`/`Default`; active state only via `aria-current="page"` + border; tests (`analysisShell.test.tsx:25-36`) and screenshots show `DEFAULT` on Connection. |
| L8 performance/bundle | **Residual Low (non-blocking)** | Synchronous worst-case compute unchanged; Vite chunk warning remains (579.60 kB / 151.84 kB gzip, +10 kB from remediation); acceptable for local offline bundle, tracked. |

## New findings

### R1 (Medium, blocking) — M3 residual: adjacent-sample secondary arrival bypasses the PSLR gate and is reported with false confidence

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs:2202-2346`
  (`correlate_and_estimate`: primary tie grouping, full-range local-max scan,
  `comparable_floor` plateau detector, ratio computation).
- **Evidence (independent probe, default `AutoTaConfig`, 48 kHz):** reference
  `delta[128]=1.0`; speaker `delta[123]=1.0` plus an adjacent second arrival
  `delta[124]=A`. True secondary-to-primary ratio is `-20·log10(A)`; the
  configured gate is `min_peak_to_sidelobe_ratio_db = 6.0 dB`, so any
  `A > 0.5012` must be refused `AmbiguousPeak`.
  - `A=0.51` (true PSLR **5.85 dB**): **PROPOSAL** `conclusive=true`,
    `delay=4.7890` samples (0.099770 ms, blended between lags 5 and 4),
    `peak_correlation_abs=0.938749`, reported `pslr=318.48 dB`,
    `second_peak_correlation_abs=0.000000`.
  - `A=0.52` (5.68 dB) / `A=0.53` (5.51 dB): **PROPOSAL**, reported PSLR
    317.58 / 317.67 dB, delay 4.7835 / 4.7780 samples, `conclusive=true`.
  - `A=0.51` with `1e-4` uniform noise on both traces: **PROPOSAL**,
    `pslr=73.83 dB`, `second_abs=0.000191`, `conclusive=true`.
  - Symmetric case (speaker at 123 and 122): `A=0.51` → PROPOSAL, PSLR
    317.94 dB.
  - `A=0.54` and above (true PSLR ≤ 5.35 dB) are refused (`AmbiguousPeak`
    5.87 dB at 0.54); so the gate is effectively moved from ~0.501 to ~0.54.
  - Diagnostic dishonesty also affects policy-accepted margins: `A=0.50`
    (true 6.02 dB) reports 316.04 dB; `A=0.40` (true 7.96 dB) reports
    317.59 dB, with `second_peak_correlation_abs ≈ 0` and a meaningless
    `second_peak_lag_samples`.
- **Root cause:** `comparable_floor = peak_correlation_abs * 10^(-6/20)`
  (`:2285-2286`) uses the windowed-sinc-interpolated peak, which overshoots
  the integer peak (~5% here, 0.9387 vs integer ~0.891); the adjacent
  shoulder sample (~0.4545) then falls below the floor (~0.4705), and because
  it is adjacent to the taller peak it also fails the discrete local-maximum
  check (`magnitude < right`, `:2241-2243`). The plateau run is therefore a
  single sample and the ratio is derived from a ~1e-16 FFT residual
  (`:2336-2346`).
- **Impact:** a clear discrete secondary arrival within the 6 dB PSLR policy
  gate produces a policy-valid `conclusive=true` proposal with a massively
  overstated PSLR and a shifted fractional delay. This is the same
  false-confidence class as M3(a) and directly contradicts the crate README
  claim that "close comparable peaks/plateaus are refused as `AmbiguousPeak`"
  (`crates/zac009-analysis/README.md:388-396`). Existing regression test
  `equal_close_peaks_inside_exclusion_radius_are_refused_as_ambiguous` only
  covers equal amplitudes (`1.0/1.0`), so this unequal near-threshold case is
  untested.
- **Minimal fix:**
  1. Derive the plateau/shoulder comparability floor from the **integer**
     peak magnitude (`peak_abs_integer`, or otherwise prevent interpolation
     overshoot from raising the floor), and count adjacent non-local-maximum
     shoulder samples inside the primary lobe's contiguous above-floor run
     toward the secondary-peak magnitude (the existing cliff test still keeps
     smooth narrowband main lobes accepted).
  2. Compute/report the PSLR against a non-overshooting peak reference
     (e.g., `peak_abs_integer` when the interpolated peak exceeds it) so a
     `-5.85 dB` secondary is reported near `5.85 dB`, not `318 dB`.
  3. Add regression tests for `sep=1` unequal secondary amplitudes around the
     gate (`0.40/0.50/0.51/0.52/0.53/0.54` both sides, with/without noise):
     `< 6 dB` must refuse `AmbiguousPeak`, `> 6 dB` may propose with honest
     PSLR, and clean narrowband pulses (`0.125/0.0625`) must remain accepted.
     Update the README wording if any resolution limitation remains.

## Additional Low / residual notes (non-blocking)

- **R2-Low — Stale README remediation bullet contradicts current backend:**
  `apps/studio/README.md:1040-1044` still says `ANALYSIS_NO_DEVICE_NOTE`
  "still includes the legacy absolute wording 'no filesystem' in response
  `limitations` and contract goldens" and was "left untouched". Commit
  `e2fa308` changed both the constant and all 12 goldens to the scoped note;
  this bullet should be removed/updated. No functional misstatement remains
  in the app/contracts; the README top sections (`:24-32`, `:131-152`) are
  current and scoped.
- **R3-Low — SNR gate boundary on traces just beyond the peak window:**
  `prepare_trace` only refuses the zero-noise-floor case when
  `len <= 2*radius+1 = 9` (`acoustic.rs:1881-1905`). A 10-sample (or longer)
  trace whose peak leaves only all-zero samples outside the exclusion window
  still has `effective_snr_db = None` and can propose with `conclusive=true`
  (probe: 10-sample delta at index 5 accepted with `snr_eff=None`; 12-sample
  peak + in-window 0.35 shoulder accepted with PSLR 10.12 dB). This is the
  boundary of the M3(b) fix; consider requiring a minimum count of measurable
  outside-window samples or declaring the noiseless-floor assumption in the
  result. Clean synthetic impulse tests (delta over long traces) must keep
  working.
- **R4-Low — Overlapping band-limited equal arrivals remain merged and
  conclusive:** equal band-limited sinc pulses (bw 0.125) separated by 1–7
  samples (and Gaussian pulses ≤ 3 samples) produce a single merged
  correlation main lobe with no discrete local max; the estimator returns a
  conclusive proposal at the midpoint delay with high PSLR (e.g., sinc sep 7
  → delay 1.5 samples, PSLR 26.9 dB). This is the known resolution limit of
  peak cross-correlation when arrivals are closer than the correlation main
  lobe, not a new regression; document it in the library README/UI limits note
  (or add a main-lobe width/deconvolution check if the gate must reject it).
  Note also that a clean very-wideband half-sample Gaussian (`sigma=0.5`)
  aliases into two equal adjacent samples and is conservatively refused
  `AmbiguousPeak`.
- **R5-Low — Reference-channel drift diagnostics show 0/within-bound by
  construction:** with `sequential_capture=true` and ≥ 2 repeats, the
  reference row still reports `measured_repeat_spread_ms: 0.0` and
  `drift_within_bound: true` (`acoustic.rs:2579-2585`) without assessing
  reference-repeat spread (each repeat is aligned to its own reference); the
  UI shows Repeat drift for the reference card. Consider labeling reference
  drift N/A (similar to confidence/ambiguity). Single-repeat sequential
  capture is already correctly refused.
- **Measurement-block tradeoff (observation):** delta and wideband
  chirp/noise-block inputs with a 5-sample shift were accepted (delays within
  ~0.08–0.1 sample, PSLR 16.5–26.2 dB); band-limited sinc test inputs
  deconvolve to band-limited impulse responses whose autocorrelation
  sidelobes trip `AmbiguousPeak` (4.3–5.75 dB). This is the documented
  PSLR/threshold tradeoff rather than a new defect, but the UI can only show
  the refusal + raw reasons.
- **L3/L8 residuals** as listed in the table above (no acoustic config
  overrides; synchronous compute; bundle warning).

## Repo / scope / security verification

- **Diff scope (`a8c9f77..dc108b7`):** only expected remediation areas:
  `crates/zac009-analysis/{README.md,src/auto_eq.rs,src/auto_ta/acoustic.rs,tests/*}`,
  `apps/studio/{contracts,screenshots,scripts,src,src-tauri,README.md}`, and
  `docs/architecture/task-board.md`. The only non-analysis/bridge tracked
  remediation change is `apps/studio/vite.config.ts:20` adding
  `testTimeout: 20000` to Vitest (benign, no product runtime effect). Full
  Phase 4 scope `e401b2d..dc108b7` remains the previously accepted P4-04 areas
  plus this remediation.
- **No dependency/config drift in remediation:** no diff in
  `apps/studio/package.json`, `package-lock.json`, `src-tauri/Cargo.toml`,
  `Cargo.lock`, `tauri.conf.json`, or `capabilities/default.json` across
  `a8c9f77..dc108b7`; capabilities remain `core:default` only; no shell/fs/
  http/process/HID/audio plugins.
- **Python/fixtures:** zero changes under `python-zac009/**` or `fixtures/**`
  across `e401b2d..dc108b7`; CI fixtures 73/6/26 and Python 308 OK (skipped=7)
  reproduced.
- **No hidden hardware/fs/network/audio paths:** static scan of
  `crates/zac009-analysis/src`, `src-tauri/src/analysis.rs`,
  `src-tauri/src/measurements.rs`, and
  `apps/studio/src/components/analysis` found no `std::fs`, `std::net`,
  `std::process`/`Command`, hidraw/hidapi/cpal/alsa, sockets, file opens, or
  device-node access; existing boundary tests pass. `unsafe_code = "forbid"`
  unchanged.
- **Secrets/paths/whitespace:** remediation diff added no host paths/secrets
  (only a negative assertion `assert!(!rendered.contains("/home/"))`);
  `git diff --check e401b2d..dc108b7` clean; worktree clean after cleanup.
- **No hidden apply/write:** analysis proposals still carry
  `proposal_only=true`, `auto_apply=false`, `hardware_gate_required=true`,
  `measured_before_after=false`, `dsp_effect_verified=false`,
  `hardware_validated=false`; no apply/stage/save action added.

## Screenshots / docs / packaging

- **Inventory:** 54 PNG files, 54 README rows; all README dimensions match
  actual PNG dimensions (8 verified mismatch count 0); 16 `*-analysis-*.png`
  and 38 unchanged Phase 3 PNGs (only `screenshots/README.md` + 16 Analysis
  PNGs changed in `e401b2d..dc108b7`).
- **Regenerated Analysis captures:** the script ran with the current debug
  binary built from `dc108b7` (embedded `dist/`, `tauri/custom-protocol`),
  exited 0, and all 16 captures were **pixel-identical** (diff pixels 0,
  max channel diff 0) to the committed files.
- **Visual inspection:** desktop/mobile Measurements, CSV/WAV previews, Auto
  EQ proposal/refusal, Auto TA manual, and acoustic refusal/proposal show:
  scoped header badges (`Analysis commands: zero device/simulator I/O`,
  `Other screens: device reads read-only`), scoped lede, no calibration-claim
  checkboxes (fixed uncalibrated notice), canonical exports once each,
  deduplicated human-readable warnings + collapsed raw technical details,
  single `SELECTED FOR PROPOSAL` raw candidate per channel, synthetic
  labels/nominal/uncalibrated disclaimers, library-aligned acoustic limits
  note, and no visible horizontal overflow/clipping. The acoustic proposal
  screenshot still displays a very high nominal PSLR (~313 dB) for the clean
  synthetic delta input (FFT-roundoff residual), consistent with the
  diagnostics-honesty point in R1; not a copy/truthfulness blocker for the
  screenshot itself.
- **Docs:** `apps/studio/README.md` counts match reproduced gates (186 FE /
  96 Studio / 281 root / 308 Python skipped=7 / 54 screenshots), scoped
  claims and M2/M3 documentation are present; stale residual-wording bullet
  **R2-Low** noted above. `screenshots/README.md` accurately describes the
  38 Phase 3 captures as historical (pre-Analysis nav, scoped header copy,
  Connection `DEFAULT` tag) and the 16 Analysis captures as current,
  synthetic-only. `crates/zac009-analysis/README.md` documents self-declared
  calibration, SNR/drift gating, Nyquist validation and taxonomy, but its
  "close comparable peaks/plateaus are refused" claim needs R1's fix or
  qualifying text.
- **Packaging:** `tauri.conf.json` and capabilities unchanged; debug binary
  with embedded frontend built and ran all Analysis captures successfully. A
  full `.deb` bundle rebuild was **not re-attempted** in this re-review due to
  the previously reported host `/tmp`/disk-quota limitation; `.deb` smoke and
  Windows/macOS packaging remain unverified (environment limitation, not a
  code/config regression).

## Roadmap Phase 4 scope / exit and 4D

- **4A (analysis foundation):** delivered/re-verified (pure std crate, PEQ/
  FFT/transfer/WAV/CSV, labels, bounds; no regressions found).
- **4B (Auto EQ):** delivered/re-verified; M2 closed (Studio rejects/forces
  uncalibrated; library self-declaration warning); L2/L6 closed; residual
  L3/L8 polish.
- **4C (Auto Time Alignment):** manual calculator and gating paths verified;
  M3 equal-delta, clean-narrowband, SNR-unmeasurable and single-repeat-drift
  probes fixed, **but R1 (Medium) remains** for adjacent-sample unequal
  secondary arrivals just inside the 6 dB gate; L3/L8/R3–R5 residuals.
- **4D (hardware characterization):** **not performed and not authorized**
  (H1/H2/H3 NOT_REQUESTED). Before any real measurements/writes the owner must
  explicitly authorize the relevant gate and the operator must provide the
  permissioned hardware gate/baseline, single-variable reversible A/B/A
  tests, explicit write/restore confirmation, operator measurements and a
  separately approved/validated live audio capture adapter with calibrated
  mic/SPL chain and real latency/drift data; Windows/macOS packaging
  validation also remains future work.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 is fixed (and R2–R5
  triaged as non-blocking polish). M1/M2 are closed; no Blocker/High found;
  all gates otherwise pass.

## Residual verification limitations

- axe-core tests are non-vacuous WCAG 2 A/AA checks over visible jsdom DOM
  states (including Analysis states) with 0 violations, but `color-contrast`
  is disabled (no jsdom layout/paint) and there is no real WebView/browser E2E
  or runtime fault-injection coverage beyond jsdom tests and Xvfb captures.
- The independent acoustic probes exercised synthetic delta, sinc, Gaussian,
  noise-burst, short-trace, sequential-repeat and measurement-block inputs;
  they are not hardware or real acoustic captures, and 4D/live audio remains
  intentionally absent.
- Full `.deb` packaging smoke and Windows/macOS packaging were not verified
  in this re-review (host disk-quota constraint; config unchanged from
  accepted Phase 3).
