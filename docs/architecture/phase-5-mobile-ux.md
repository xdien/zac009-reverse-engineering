# ZAC Studio — Phase 5A mobile offline UX/demo (P5-02) evidence note

- **Branch / base:** `feat/zac-studio-p5-02` on `679fc2d`
  (`docs: start P5-02 mobile UX and P5-03 Bluetooth discovery gate`).
- **Date:** 2026-12-29 (host local).
- **Scope executed:** offline responsive web/simulator + Linux desktop only.
  No Android/iOS native build, no Bluetooth wiring, no hardware/HID/USB/UART,
  no device nodes, no network access. Capability boundary unchanged
  (`core:default` only); no new Tauri plugins/deps.
- **Authority:** [phase-5-mobile-readiness.md](phase-5-mobile-readiness.md)
  §3–§5.1. Hardware gates H1/H2/H3 remain NOT_REQUESTED / unauthorized.

## What was implemented

### 1. Lifecycle suspension/disconnect safety (highest priority)

- **Rust:** `StudioService.lifecycle_invalidate` (new typed command
  `studio_lifecycle_invalidate`, 27th command) bumps a monotonic
  `lifecycle_generation` in `ReadyState`. `StoredPlan` now records the
  generation at planning time; `execute_plan_common` rejects plans from an
  older generation with `stale_plan` reason `lifecycle_invalidated` and
  zero writes before any session/digest checks. Invalidation itself
  performs zero simulator reads/writes (no A1/A2 frames) and records a
  sanitized `lifecycle_invalidate` history entry. Command-layer reason
  validation (`hidden|pagehide|blur|disconnect`) returns structured
  `invalid_request` for unknown values/fields (`deny_unknown_fields`).
- **Frontend:** `src/lifecycle.ts` (`useLifecycleInvalidation`) +
  `App.tsx` wiring: `visibilitychange`→hidden / `pagehide` / blur-while-
  hidden invalidate the backend and show a notice; visible/`focus` after
  an invalidation reloads connection (read-only only, nothing replayed).
  `ApplyFlow`/`RestoreFlow` add their own listeners, clear typed
  confirmations, and now token-guard **execute** responses as well as
  plan responses (`executeRequestRef`), so an in-flight execute resolving
  after hidden cannot paint a result, clear drafts, or surface a backup.

### 2. Mobile safe-area/viewport/styling

- `index.html`: `viewport-fit=cover`.
- `styles.css`: `env(safe-area-inset-*)` padding (via `max()`) on
  `.app-header`, `.main`, `.sidebar` (≤560px); `100dvh` after `100vh`
  fallback on `body`/`.app-shell`; `max-width: 100%` guards on
  html/body/#root/.app-shell/.main/.page at ≤560px; `.checkbox-label`,
  `.stage-channel-label`, `.disabled-field-grid .field-label` rows are
  `min-height: 44px` (glyphs unchanged); routing-matrix row header is
  `position: sticky; left: 0` with a `.table-scroll-hint` line; PEQ/
  analysis chart figures pan (`overflow-x:auto`, SVG `min-width: 520px`)
  at ≤560px instead of shrinking labels; sticky `.section-jump` bar
  (≤560px only) on Presets/Diagnostics/Analysis; `prefers-reduced-motion`
  rule preserved.
- `OverviewScreen`: per-channel disclosure (`aria-expanded`/`aria-controls`,
  keyboard-operable button, ≥44px). Expanded by default at ≥861px
  (desktop listing unchanged); collapsed below 861px.
- `MixerScreen`/Diagnostics trace tables: scroll-hint text + sticky first
  column (routing matrix row header). Trace/history regions keep their
  accessible names.

## Verification (actually run)

| Gate | Command | Result |
|---|---|---|
| Frontend tests | `npm ci --offline … && npm test -- --run` | **198 passed / 21 files** (186 pre-existing + 12 new: 5 lifecycle, 2 app-lifecycle, 5 responsive) |
| Frontend build | `npm run build` | pass (pre-existing >500 kB chunk warning only) |
| Studio Rust | `cargo test --manifest-path apps/studio/src-tauri/Cargo.toml` | **99 passed** (96 pre-existing + 3 new lifecycle: service ×2, IPC ×1) |
| Workspace Rust | `cargo test --workspace` | **354 passed, 0 failed** |
| Rust fmt/clippy | `cargo fmt --all -- --check`; `cargo clippy … -D warnings` | clean |
| Diff whitespace | `git diff --check` | clean |
| Axe | existing `accessibility.test.tsx` (in the 198) | 0 violations (unchanged suite) |

New test files: `src/test/lifecycleInvalidation.test.tsx` (5 cases),
`src/test/lifecycleApp.test.tsx` (2 cases: hidden→notice+backend call,
resume reloads connection; disconnect/rejecting backend still clears
locally), `src/test/responsiveLayout.test.tsx` (5 cases: disclosure
collapsed at 390/expanded at 1280 + keyboard toggle, section-jump
anchors, CSS safe-area/dvh/44px/reduced-motion assertions, viewport-fit).

## Screenshots (honest labelling)

Re-captured 2026-12-29 with the unmodified
`scripts/capture-screenshots.sh` from a debug binary
(`CARGO_TARGET_DIR=/tmp/p5-02-cargo npm run tauri -- build --debug
--no-bundle --features tauri/custom-protocol`), Xvfb/xdotool/ImageMagick,
isolated `/tmp` dirs, zero hardware/network access. These are
**narrow-desktop-window (390 CSS px) captures, not phone captures**; they
prove layout at 390px only, not WebView/safe-area/touch behavior. The 16
main-screen captures (8 desktop + 8 mobile) were refreshed; interaction
and Analysis captures are retained historical evidence (see
`apps/studio/screenshots/README.md`). Notable: mobile Overview
390×24100 → **390×6700** (collapsed disclosure), mobile Diagnostics
390×8300 → **390×5950** (jump bar + hints). 320/360px visual captures were
**not** taken (the harness hardcodes 390px; 320px is covered by jsdom
structural/CSS assertions instead) — reported as a follow-up, not claimed.

## Limitations / follow-ups

- No Android/iOS build or capability is claimed (toolchain absent,
  readiness audit §2). `internalWidth`-based disclosure default and
  safe-area CSS are untested in a real mobile WebView.
- Frontend `lifecycleInvalidate` is optional on the client interface so
  older mocks stay valid; when absent, local clearing/token-guarding
  still applies but the backend generation is not bumped.
- 320/360px Xvfb captures and a real-device WebView check remain future
  work for an operator-authorized environment with the mobile toolchain.
- No Bluetooth code was added (P5-03 gate only).
