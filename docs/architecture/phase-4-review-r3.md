# ZAC Studio — Phase 4 Independent Re-Review r3 (P4-10)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r3` at `046ed0a`
  (`docs: complete r2 remediation and start Phase 4 re-review r3`); worktree
  clean at start and at report time apart from this report.
- **Review scope:** Phase 4 re-review r3 remediation window
  `ec83ce5..046ed0a` (`8ce8685` analysis fix, `c41488b` docs update,
  `046ed0a` task-board), reviewed independently against
  `docs/architecture/phase-4-review-r2.md` (`ec83ce5`). Prior remediation
  reports/task-board claims were not treated as evidence. The wider Phase 4
  scope `e401b2d..046ed0a` was rechecked for scope/security regression.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, or network installs were
  used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r3.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`;
  frontend commands run with `npm ci --offline`. Temporary `node_modules`,
  `dist/`, `src-tauri/gen/`, independent `/tmp` probe crate and logs were
  removed.
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found. The r2 remediation fixes the
reported two-tap `sep=1` matrix and closes R2–R5, and all reproduced gates pass
(186 FE tests, 96 Studio Rust, 285 workspace Rust, 308 Python skipped=7,
fixtures 73/6/26, axe 0 violations, diff clean). However **R1 (Medium,
blocking) remains open**: the new adjacent-shoulder detector only inspects a
single outward sample for its cliff test, so a second consecutive shoulder
sample (a 3-tap/2-arrival response such as `[1, 0.52, 0.15]` or
`[1, 0.52, 0.50]`) and noise near the cliff threshold still bypass the 6 dB
PSLR gate and reproduce the exact false-confidence symptoms from R1
(`PROPOSAL`, `conclusive=true`, reported PSLR ~317–319 dB, blended delay,
garbage second-peak lag). The fix is therefore test-shaped around the
two-tap matrix and needs strengthening before the Phase 4 offline gate.

- **R1 (Medium): STILL OPEN / blocking** — see finding below.
- **R2 (Low): CLOSED** — stale README bullet removed, counts updated and
  reproduced.
- **R3 (Low): CLOSED** — noiseless-floor outside-window threshold + label
  verified at exact boundary; JSON schema unchanged.
- **R4 (Low): CLOSED (documentation)** — resolution-limit/aliasing/
  measurement-block tradeoffs documented; residual wording note non-blocking.
- **R5 (Low): CLOSED (backend/diagnostics)** — reference drift no longer
  falsely bounded; UI raw-code/N-A presentation remains a disclosed
  frontend-only Low residual.
- **Prior M1/M2 and L1/L2/L4–L7 closure retained**; L3/L8 residuals unchanged.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | 150 packages added, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` | **18 files, 186 tests passed**, 0 failed (~20 s); includes axe-core accessibility suites (0 violations assertions) |
| Frontend build | `npm run build` | `tsc --noEmit` + Vite build OK; `dist` JS 579.60 kB (gzip 151.84 kB), >500 kB chunk warning accepted (offline local bundle) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed (1 lib + 13 `analysis_service` + 6 `boundary` + 28 `contracts` + 6 `ipc_commands` + 16 `presets_ops` + 13 `remediation` + 13 `service`) |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python **Ran 308 tests — OK (skipped=7)**; root Rust fmt/clippy/tests pass |
| Root Rust tests | included above | **285 passed**, 0 failed |
| Diff whitespace | `git diff --check ec83ce5..HEAD`, `git diff --check HEAD` | exit 0 |
| Independent acoustic probe harness | temporary `/tmp` crate against path dependency `crates/zac009-analysis` (removed) | R1 matrix simple cases fixed; 3-tap/noise bypass reproduced; R3/R4/R5 behavior verified (details below) |

## R1 (Medium, blocking) — adjacent multi-tap shoulder / noisy cliff bypasses PSLR gate with false confidence

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  plateau comparability floor and cliff test `:2329-2358`, shoulder detector
  `:2384-2417`, integer-lag/PSLR selection `:2419-2455`.
- **What the remediation did fix (independently reproduced):**
  For a single adjacent secondary arrival at `sep=1` (reference `delta[128]=1`;
  speaker `delta[123]=1`, `delta[123±1]=A`, default config, 48 kHz):
  - `A=0.40` and `A=0.50` → **PROPOSAL**, PSLR `7.959` / `6.021` dB (matches
    true `-20·log10(A)` to <0.002 dB), `second_peak_lag_samples` 4/6,
    `lag_samples = 5.0000` (integer primary lag, not blended),
    `conclusive=true`, with and without `1e-4` uniform noise on both traces.
  - `A=0.501` (`6.003` dB) / `0.5011` (`6.002` dB) → proposal with honest
    PSLR; `A=0.5012` and above (`0.5012, 0.5015, 0.502, 0.51, 0.52, 0.53,
    0.54`) → **REFUSED `AmbiguousPeak`** with reported ratio within ~0.001 dB
    of true (`6.000/5.995/5.986/5.849/5.680/5.514/5.352` dB), both sides and
    both noise conditions (one boundary noise seed measured `0.5012` at
    `6.001 dB`, i.e. 0.0002 dB boundary rounding inside noise).
  - Negative-polarity secondary: `A=0.40` proposal `7.959` dB; `A=0.51`
    refused `5.849` dB; `A=0.5012` refused; `A=0.52` refused `5.680` dB.
  - Shoulders on both sides: `0.40/0.45` proposal `6.936` dB (matches max);
    `0.51/0.51` and `0.52/0.30` refused with honest ratios.
  - Separations `2..5`: `A=0.51`/`0.54` refused with honest ratios; `A≤0.501`
    accepted with honest PSLR and meaningful second lag. (Boundary residual:
    `sep=2..4 A=0.502` accepted with reported `6.056/6.018/6.001` vs true
    `5.986` dB — ≤0.07 dB interpolation bias — and delays biased ≤0.067
    sample; `sep=5` refused. Non-blocking accuracy note.)
  - Sample rates `44.1/48/96/192 kHz`: identical ratio/delay behavior.
  - Clean sinc pulses bandwidth `0.25/0.125/0.0625` at offsets
    `0/0.25/0.5/0.75`: all accepted, accurate delay, PSLR
    `15.39–15.61` / `23.19–23.25` / `63.59–63.78` dB (no 300+ dB residual);
    existing equal-close `sep=1..6` regression tests still pass; clean delta
    and contract goldens unchanged; measurement-block wideband noise/chirp
    tests pass; short-trace and sequential-drift tests pass.
- **Remaining defect — exact repro (independent probe, default
  `AutoTaConfig`, 48 kHz):**
  - **Two consecutive shoulder taps:** reference `delta[128]=1.0`; speaker
    `delta[123]=1.0`, `delta[124]=0.52`, `delta[125]=0.15`. True maximum
    secondary/primary ratio is `0.52` = **5.68 dB**, below the 6 dB gate, so
    policy requires `AmbiguousPeak`.
    - Actual: **PROPOSAL**, `conclusive=true`, `lag_samples=4.814645`
      (blended, primary is integer 5.0), `peak_to_sidelobe_ratio_db=317.754`,
      `second_peak_correlation_abs=0.0` (FFT roundoff),
      `second_peak_lag_samples=13`, separation `8.185`.
    - Same single-tap case without the second shoulder (`delta[125]=0`)
      is correctly **REFUSED `AmbiguousPeak` 5.680 dB** — adding one smaller
      adjacent sample (`0.15`) removes the refusal and replaces 5.68 dB with
      317.75 dB.
  - Other variants all accepted with ~317–319 dB and blended delay:
    - `[1, 0.51, 0.11]` (true 5.85 dB) → PSLR `317.690`, delay `4.8116`;
    - `[1, 0.90, 0.19]` (true 0.92 dB) → PSLR `318.707`, delay `4.5804`;
    - `[1, 0.52, 0.50]` (true 5.68 dB) → PSLR `317.542`, delay `4.8895`;
    - `[1, 0.60, 0.50]` (true 4.44 dB) → PSLR `317.510`, delay `4.8476`;
    - even accepted `[1, 0.40, 0.20]` (true 7.96 dB) → PSLR `316.929`,
      second lag garbage, delay `4.8852` (dishonest diagnostics).
  - **Noise-sensitive cliff:** reference `delta[128]=1` + deterministic
    uniform noise amplitude `0.1` (seed 7); speaker `delta[123]=1`,
    `delta[124]=0.51` + independent noise amplitude `0.1` (seed 24).
    Trace estimated SNR `24.62 dB` (above 20 dB gate), peak correlation
    `0.527` (above 0.5 gate) → **PROPOSAL**, `conclusive=true`,
    `delay=4.8391`, `pslr=12.665 dB`, `second_abs=0.1227`,
    `second_lag=-37`, despite true secondary ratio 5.85 dB. At noise `0.05`
    (SNR `30.87 dB`), `A=0.51` was accepted at `6.821 dB` on seed 7 due to
    per-sample noise shifting the shoulder amplitude across the gate.
- **Root cause:** both new detections gate on the immediate outward neighbor
  only:
  - plateau path (`:2351-2358`) rejects unless every outward neighbor is
    `< 0.2 · run_min`; for `[1, 0.52, 0.15]` the outward sample `0.15` is
    `0.288 · 0.52`, so `all_sides_cliff` is false;
  - shoulder path (`:2390-2417`) similarly skips when
    `outward ≥ 0.2 · magnitude`; with the second shoulder at `0.15/0.50`
    (`≥ 0.2 · 0.52`) it skips;
  - the local-maximum scan sees neither (the adjacent shoulder is monotonic
    decreasing from the peak), so `ambiguity_second_abs` falls back to FFT
    roundoff (~1e-16) and the windowed-sinc refinement reports the blended
    fractional lag.
  At noise `0.1`, the single outward sample is noise-contaminated above
  `0.2 · 0.51 ≈ 0.102`, breaking the cliff test the same way.
- **Impact:** a policy-invalid (>6 dB ambiguity) multi-tap arrival yields a
  conclusive proposal with ~318 dB reported PSLR and a shifted/blended delay —
  the same false-confidence class as original M3(a)/R1. It also contradicts
  the README claim that adjacent shoulders are counted and
  `AmbiguousPeak` is enforced whenever the ratio is below 6 dB
  (`crates/zac009-analysis/README.md:393-403`).
- **Minimal fix (suggested):**
  1. Do not decide an adjacent shoulder/secondary from one outward sample.
     After locating the primary plateau/lobe around the integer peak, walk the
     contiguous monotonic non-primary run outward (bounded, above a
     noise/roundoff floor or to a true drop/local minimum) and use the maximum
     magnitude in that run as `ambiguity_second_abs`/lag when the shape is a
     discrete shoulder/plateau rather than a smooth symmetric main lobe. Keep
     a smooth-lobe guard (e.g., bilateral symmetry / gradual bilateral decay
     or width relative to the primary plateau) so clean sinc
     `0.25/0.125/0.0625` and single Gaussian pulses remain accepted.
  2. Make the cliff/floor test noise-aware (use trace noise floor/RMS from
     diagnostics or a multi-sample/shoulder-energy test) so one noisy outward
     sample cannot hide a comparable shoulder; set integer primary lag and
     skip contaminated fractional refinement whenever a discrete secondary
     candidate is found.
  3. Add regression tests beyond the two-tap matrix: `[1, A1, A2]` 3-tap
     impulse responses for `A1 ∈ {0.51, 0.52, 0.60, 0.90}`, `A2 ∈ {0.11,
     0.15, 0.19, 0.50}`, both sides, negative polarity, with/without noise
     including seeded amplitude `0.1` (SNR ~25 dB); require refusal with
     honest PSLR when max secondary > gate, and honest PSLR/lag + integer
     delay for accepted below-gate cases. Retain clean narrowband/Gaussian
     acceptance, equal-close `sep=1..6`, measurement-block, and clean-delta
     golden tests. Update the README claim after the fix (or bound it).

## R2–R5 closure verification

- **R2-Low (stale README): CLOSED.** The old "still includes the legacy
  absolute wording … left untouched" bullet is gone from
  `apps/studio/README.md`; the replacement scoped note (`:1049-1056`) matches
  `ANALYSIS_NO_DEVICE_NOTE` and the 12 contract goldens. No legacy "no
  filesystem" wording remains in `apps/studio/src-tauri/src/measurements.rs`
  or `apps/studio/contracts`. Counts match reproduced gates: FE 18/186,
  Studio 96, root 285, Python 308 skipped=7, fixtures 73/6/26.
- **R3-Low (SNR floor boundary): CLOSED.** Independent boundary probes:
  9/10/12/17-sample centered delta traces (8 or fewer outside-window samples)
  refused `SnrNotMeasurable`; 10-sample trace with declared SNR 60 dB still
  refused; a trace with exactly 9 outside-window samples (18-sample centered
  delta) accepted and carries `noiseless_floor_assumed = true` with
  `estimated_snr_db = None`/`effective_snr_db = None`; clean long delta
  carries the label; JSON export contains no `noiseless_floor_assumed` field
  (schema/goldens unchanged and tests pass). Rust docs/tests cover the rule.
  Minor wording note only: README says "9-, 10- or 12-sample peaks" where it
  means short traces; non-blocking.
- **R4-Low (resolution-limit doc): CLOSED (documentation).**
  `crates/zac009-analysis/README.md:401-431` and
  `apps/studio/README.md:181-191` document the peak-cross-correlation
  resolution limit, the `sigma=0.5` Gaussian two-sample aliasing refusal, and
  the measurement-block PSLR/threshold tradeoff, and state the UI has no
  acoustic configuration override (verified UI sends no override controls).
  Independent probes confirm: clean narrowband pulses accepted with honest
  PSLR; equal sinc bandwidth 0.125 separated 1/2/4/7 samples merged into
  conclusive midpoint proposals with PSLR 23.4–26.9 dB; Gaussian `sigma=0.5`
  half-sample offset refused `AmbiguousPeak` 0 dB; wideband noise/chirp
  measurement blocks accepted (test passes); bandlimited sinc measurement
  blocks documented as PSLR-threshold refusals. **Residual Low wording:**
  docs say "equal arrivals" examples; unequal overlapping arrivals
  (two Gaussian `A=0.51` sep 1–3, two sinc `A=0.51` sep 1–7) also merge with
  ~300+ dB roundoff PSLR, and fractional sub-sample shifts of a wideband
  delta pair merge as well (e.g., windowed-sinc `+0.5`-sample shifted
  `[1, 0.51]` pair → proposal delay `4.0` midpoint, PSLR `18.32 dB`; `+0.5`
  `A=0.40` → PSLR `112.5 dB` with `second_abs≈2e-6`; `-0.25 A=0.51` →
  delay `5.0`, PSLR `11.45 dB`). This is the same documented resolution-limit
  class, not a new blocker; consider broadening wording to unequal/comparable
  arrivals and fractional-offset wideband inputs in a follow-up.
- **R5-Low (reference drift): CLOSED (backend/diagnostics).** Repeated
  captures (2 and 3 repeats, sequential false/true): reference row
  `measured_repeat_spread_ms = 0.0` sentinel, `drift_within_bound = false`,
  warning `reference_drift_not_applicable` present in proposal and proposal
  JSON; speaker row `drift_within_bound = true`; single repeat keeps legacy
  `true` with no warning; single-repeat sequential still refused
  `SequentialDriftUnmeasurable`. JSON shape/contract goldens unchanged (96
  Studio + 186 FE contract tests pass). **Residual Low (frontend-only, as
  disclosed in README `:1057-1066`):** `KNOWN_WARNING_TEXT` in
  `analysisUtils.ts:22-62` has no entry for `reference_drift_not_applicable`
  so the warning renders as the raw code, and the reference drift card
  (`AutoTaPanel.tsx:2323-2328`) renders `driftWithinBound=false` as a danger
  badge rather than an N/A label. Original R5 severity was Low; non-blocking.

## Additional residual Low / observations (non-blocking)

- **Clean smooth-pulse PSLR roundoff:** single clean Gaussian pulses
  (`sigma 0.75–4`) report `~294–323 dB` PSLR with `second_abs≈0` and arbitrary
  `second_lag` (e.g. `-251/255`); same FFT-roundoff behavior as the clean
  delta golden (`313.071 dB`). No physical second arrival exists here; a
  future presentation improvement could report `None`/N/A below a numerical
  floor, but clean delta golden/contract compatibility is preserved.
- **Near-threshold interpolation boundary:** `sep=2..4`, `A=0.502`
  (true 5.986 dB) reports `6.001–6.056 dB` (≤0.07 dB above gate) and small
  delay bias (≤0.067 sample); `sep=5` refuses. Within the documented
  bandwidth/noise/tolerance limits; non-blocking.
- **Task-board traceability nit:** P4-09 row cites `5290c5e`/`cc73fc2` (the
  remediation-branch commits on `feat/zac-studio-p4-remediate-r2`); the
  integrated commits on `feat/zac-studio` are `8ce8685`/`c41488b`. Docs-only
  metadata nit; not modified by reviewer.
- **L3/L8 residuals unchanged:** no acoustic config overrides in UI;
  synchronous worst-case compute; Vite >500 kB chunk warning remains
  (579.60 kB / 151.84 kB gzip).

## Repo / scope / security verification

- **Remediation diff `ec83ce5..046ed0a`:** only 5 files:
  `apps/studio/README.md`, `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_acoustic.rs`,
  `docs/architecture/task-board.md`. No `apps/studio/src/**`, contracts,
  screenshots, `package.json`/lock, `Cargo.lock`, Tauri config/capabilities,
  `python-zac009/**` or `fixtures/**` changes. Wider Phase 4
  `e401b2d..046ed0a` still has zero Python/fixture diffs.
- **No dependency/config drift:** remediation changes no dependencies,
  plugins, Tauri config or capabilities; `capabilities/default.json` remains
  `core:default` only; no shell/fs/http/process/HID/audio plugins.
- **No hidden hardware/fs/network/audio paths:** static scan of
  `crates/zac009-analysis/src`, `src-tauri/src/analysis.rs`,
  `src-tauri/src/measurements.rs`, and `src/components/analysis` found no
  `std::fs`, `std::net`, `std::process`/`Command`, hidraw/hidapi/cpal/alsa,
  sockets, `File::open`, or `/dev/` device access; workspace `unsafe_code =
  "forbid"` unchanged; probe/CI used no device nodes or network.
- **Secrets/paths/whitespace:** remediation diff adds no host paths or
  secrets; `git diff --check ec83ce5..HEAD` and working tree clean; worktree
  clean after cleanup.
- **No hidden apply/write:** analysis proposals still carry
  `proposal_only=true`, `auto_apply=false`, `hardware_gate_required=true`,
  `measured_before_after=false`, `dsp_effect_verified=false`,
  `hardware_validated=false`; no apply/stage/save action added.
- **Screenshots/docs:** screenshots untouched in remediation; inventory
  verified 54 PNG / 54 README rows, dimensions all match, 16 current Analysis
  + 38 historical Phase 3; `screenshots/README.md` accurately labels the
  historical vs current sets; the 16 Analysis captures were pixel-identical
  regenerations at r2 and no UI/screenshot changed in this window (no Xvfb
  capture rerun needed). README counts and R2–R5 notes are current and
  truthful apart from the R1 overbroad claim noted above.
- **Packaging:** `tauri.conf.json`/capabilities unchanged; full `.deb` bundle
  rebuild and Windows/macOS packaging were not re-attempted (host disk-quota
  limitation, unchanged config); README packaging limitation note is honest.
  No package publication.

## Roadmap Phase 4 scope / exit and 4D

- **4A (analysis foundation):** delivered/verified, no regressions.
- **4B (Auto EQ):** M1/M2/L2/L6 closure retained; no regressions found.
- **4C (Auto Time Alignment):** R2–R5 addressed, simple R1 two-tap matrix
  fixed, but **R1 (Medium) remains** for multi-tap adjacent shoulders and
  noisy cliff thresholds; R3/R4/R5 verified with residual Low notes.
- **4D (hardware characterization):** **not performed and not authorized**
  (H1/H2/H3 NOT_REQUESTED). Before any real measurements/writes the owner must
  explicitly authorize the exact scope and the operator must provide a
  permissioned hardware gate/baseline, single-variable reversible A/B/A tests,
  explicit write/restore confirmation, operator measurements, and a separately
  approved/validated live audio capture adapter with calibrated mic/SPL chain
  and real latency/drift data; Windows/macOS packaging validation remains
  future work. No ACK, RAM readback, measured audio effect or verified EEPROM
  persistence equivalence is claimed anywhere.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1's multi-tap/noise
  bypass is fixed and regression-tested. No Blocker/High found; all other
  reproduced gates pass; M1/M2 and R2–R5 closure retained.

## Residual verification limitations

- Independent acoustic probes are synthetic (delta, sinc, Gaussian,
  rectangular, noise/chirp measurement blocks, deterministic noise, shifted
  traces) and are not hardware or real acoustic captures; 4D/live audio
  remains intentionally absent.
- axe-core tests assert zero WCAG 2 A/AA violations over jsdom visible states
  (including Analysis), but `color-contrast` is disabled in jsdom and no real
  WebView/browser E2E was rerun beyond the r2 Xvfb capture verification.
- Full `.deb` packaging smoke and Windows/macOS packaging were not verified in
  this re-review (host disk-quota constraint; config unchanged).
