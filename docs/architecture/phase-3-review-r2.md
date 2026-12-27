# ZAC Studio — Phase 3 Independent Re-Review (P3-08, r2)

- **Branch / HEAD:** `feat/zac-studio-p3-review-r2` at `bff9afa`
  (`fix(studio): remediate Phase 3 frontend/UI review findings`); worktree clean
  at start.
- **Prior review:** `03eb05c` (`docs/architecture/phase-3-review.md`), verdict
  **CHANGES REQUIRED**, no Blocker/High, Medium M1–M7 + Low L1–L4.
- **Remediation under review:** `3038da0` (backend: M4 diagnostics
  trace/export, M5 persisted preset→snapshot load/cross-session restore, M6
  mock-IPC fault tests + missing restore branches, M7 embedded fixtures and
  `.deb` config/build/smoke, L2/L4) and `bff9afa` (frontend/QA: M1–M7 and
  L1–L4). Task-board/current status docs are at `26a826d` on `feat/zac-studio`
  (P3-07 DONE, P3-08 IN_PROGRESS); that commit is not on this review branch,
  so task-board status was evaluated via
  `git show 26a826d:docs/architecture/task-board.md`. This review branch itself
  only adds this report.
- **Scope:** `apps/studio/**` Phase 3 desktop application (Tauri 2 + React 19 /
  TypeScript / Vite, simulator-only) against
  `docs/architecture/zac-studio-development-roadmap.md` §2/§7, ADR-0001..0006
  and the Phase 3 review/remediation history.
- **Reviewer:** independent QA / reviewer (P3-08), read-only code review; no
  application code, tests, configs, contracts, README, screenshots,
  task-board, prior review, root crates, Python SDK, fixtures or scripts were
  modified.
- **Date:** 2026-12-28.
- **Environment:** offline Linux host; Node `v22.23.4`, npm `10.9.9`, rustc /
  cargo `1.100.1`, Tauri CLI `2.13.1`, Tauri crate `=2.13.0`. Backend commands
  used `CARGO_TARGET_DIR=/tmp/zac-studio-target`. Temporary `node_modules`
  was installed with `npm ci --offline` and removed before commit, along with
  generated `dist/` and `src-tauri/gen/`. No hardware, HID, USB, UART,
  `/dev/hidraw*`, device-node, real-device or network interaction was
  performed; hardware gates **H1/H2 remain unauthorized**. Runtime smoke and
  capture ran against the in-memory simulator only with isolated `/tmp`
  HOME/XDG directories.

## Verdict: **PASS** — Phase 3 offline exit gate accepted

No Blocker, High or Medium defect remains. All prior Medium findings M1–M7
and Low findings L1–L4 are closed by the remediation, and the gates below were
independently reproduced. The remaining items are non-blocking Low polish /
residual coverage or portability notes, listed explicitly below; none affects
the safety boundary, the simulator-only write architecture, truthfulness of
the main write/apply/restore accounting, or the offline exit gate.

## Prior findings closure

| Finding | Status | Independent evidence |
|---|---|---|
| **M1** Connection stale no-write copy + metadata | **Closed** | `ConnectionScreen.tsx` lede now states device reads read-only and describes Presets snapshot/save, dry-run plan, explicit confirm apply/verify and separate restore, with no hardware/HID write, reset, mode-change, EEPROM flush or persistence path. `index.html:7-8`, `package.json:5`, `src-tauri/Cargo.toml:3` updated; rebuilt `.deb` control `Description` matches. `App.test.tsx:808-834` asserts the new copy and rejects the old "scaffold exposes no write / no write, apply, restore, reset, mode or save command" phrasing. |
| **M2** Ambiguous global `Read-only` badge | **Closed** | `App.tsx:116-126` renders `Device reads: read-only` always and adds `Simulator writes: explicit confirm` only on Presets; no ambiguous banner `Read-only`. `App.test.tsx:836-869` checks Connection, Presets and Overview. Committed Presets desktop/mobile captures show both scoped badges; other captures show only `Device reads: read-only`. |
| **M3** Stale screenshots / visual-QA evidence | **Closed** | All 38 committed PNGs were added/regenerated in `bff9afa`; 5 stale files removed (`channel-read-runtime`, `desktop-connection-full`, `desktop-presets`, `diagnostics-runtime`, `mobile-presets`). Inventory in `screenshots/README.md` has exactly 38 rows and every dimension matches the file. Vision inspection confirmed current copy, scoped badges, full desktop/mobile Overview H1–H10, Diagnostics trace/export/channel read, editor local-draft banners (no old "no apply/write/save..." claim), Presets library/inspect/compare/load-snapshot/plan/confirm/apply/verify/restore/restart-plan/restart-result and real corrupt/missing/stale errors. `scripts/capture-screenshots.sh` completed exit 0 with all 16 main-screen captures (see below). Gaps (fault-injected partial/unknown/NACK/timeout not shown as runtime screenshots; operator-driven dynamic captures) are stated truthfully. |
| **M4** Diagnostics slice incomplete | **Closed** | Backend `studio_diagnostics_trace` / `studio_diagnostics_export` registered (`lib.rs:45-65`): bounded last 200 raw simulator log entries + last 200 operation-history entries, sanitized notes/summaries, deterministic path-free JSON bundle, SHA-256/byte length, no file write, zero A1/A2 frames and zero mutations. UI `DiagnosticsScreen` provides trace counts/truncation, raw log and operation history tables with empty/error/retry states, in-memory export with metadata/preview, copy (clipboard + fallback), Blob download and error/empty states; nav is `Ready`. Tests: `diagnosticsScreen.test.tsx` 8 tests; `remediation.rs:771-1063`; `ipc_commands.rs` flow; contract goldens. Independent Python audit of `contracts/diagnostics_export.json` confirmed content bytes/SHA equality, false proof/hardware/network/persistence flags, and zero absolute/personal path tokens. |
| **M5** Persisted presets not usable for restore after restart | **Closed** | `studio_preset_load_snapshot` (`presets.rs`) revalidates a persisted preset's JSON/strict schema/raw bytes/hashes and registers its content-addressed snapshot in the current session registry with zero simulator reads/writes/A1 frames; it never plans or restores automatically. `PresetStore` re-decodes typed fields from raw bytes and warns on identity/digest mismatch; restore planning makes metadata-mismatched plans unapproved. UI requires explicit "Load source snapshot for restore (zero writes)" then explicit "Select loaded snapshot", then separate restore dry-run plan and exact plan-id confirmation; prior-session source snapshots appear disabled/labeled until loaded (`RestoreFlow.tsx:191-225`, `PresetsScreen.tsx:159-177`). Tests: `remediation.rs:174` (cross-service restart, zero reads/writes, reuse), `352` (corruption/traversal/missing/strict fields), `464` (typed re-decode/metadata binding), `555` (metadata mismatch unapproved/rejected), `645` (Bank03/globals `restore_not_supported`); `ipc_commands.rs:549,646`; `presetsScreen.test.tsx:1545-1728`; screenshots `desktop-restart-restore-plan.png` / `desktop-restart-preset-restore-result.png`. |
| **M6** E2E/fault/a11y automation | **Closed; residual coverage note** | `tests/ipc_commands.rs` builds the real registered handler via `register_commands(mock_builder())` + managed `StudioService` + in-memory simulator and invokes real commands through `tauri::test::get_ipc_response`: full connection/read/diagnostics/snapshot/plan/apply/verify/restore flow, NACK and timeout (`unknown_after_write`, exactly one A1, no retry), partial apply + separate restore recovery, wrong-kind, replay, missing/mismatched confirmation, cross-session preset load→restore and corrupt/traversal/unknown-field request errors. Direct service branches: `remediation.rs:555` (metadata-mismatch unapproved + execution rejected), `645` (Bank03/globals `restore_not_supported`), `721` (8-thread atomic no-overwrite), `1075` (plan-kind warnings). FE `accessibility.test.tsx` runs `axe-core` WCAG 2 A/AA on the mounted DOM for all 8 screens plus loaded-preset and diagnostics trace/export/channel states: 0 violations (5.2 s). `App.test.tsx:871-930` tests skip link, sequential tab order, Enter/Space activation, focus move to `<main>` and `aria-live` announcements. `presetsScreen.test.tsx:1730-1905` tests plan-request race guards/disabled selectors; `1906-1963` failed_before_write UI. Residual gap: no real WebView/React-over-IPC E2E and no runtime fault injection (documented in README/screenshots README); stale/expired and Bank03/globals/metadata branches are covered at service level rather than over mock IPC (Low note below). Medium is adequately closed. |
| **M7** Packaging/demo artifact not integrated/self-contained | **Closed** | Embedded copies `src-tauri/fixtures/bank-03.bin` / `bank-04.bin` are byte-identical to `python-zac009/export-01/` originals (`sha256sum` + `boundary.rs` test); `service.rs:44-46` uses `include_bytes!` and validates hashes; no `CARGO_MANIFEST_DIR` runtime path. `tauri.conf.json` has `bundle.active=true`, target `deb`, icon `icons/icon.png`. Independently rebuilt debug `.deb` with documented remap flags: `40.82 MiB`, package `zac-studio 0.1.0 amd64`, updated Description/desktop entry/128×128 icon; extracted to `/tmp`, launched under Xvfb with isolated HOME/XDG and both fixture/preset env vars unset: renders embedded-fixture Connection identity (`0483:5750`, `MLPH-EV1.03`, `ZAC009-SIMULATOR`), empty app log. Binary strings audit found zero host home-directory, user-directory, local username or worktree-path strings (only remapped `/src/apps/studio/src-tauri` and generic Tauri `workspaces` symbol names). Windows/macOS untested documented in README. |
| **L1** Mobile bloat/typography/touch/focus | **Closed; residual polish** | `styles.css` raises secondary text minimum to `0.72rem` and chart axis labels to `12px`, sets nav/button/select/text-input/jump-link targets to ≥44 px, adds reduced-motion/focus-visible styles; Presets gets a section jump nav; view changes move focus to `<main>` and announce via `aria-live`; keyboard order tested. Residual: full mobile pages remain tall (overview 390×24100, diagnostics 390×8300, restore 390×12350) and `0.72rem` is ~10.1 px at the 14 px mobile base. |
| **L2** Restore warning said "Simulator apply mutates…" | **Closed** | `messages.rs:125-138` `execute_warnings(plan_kind)` uses apply/restore kind; `remediation.rs:1075` asserts exact wording; restart/restore screenshots show "Simulator restore mutates only in-memory live RAM; EEPROM persistence and DSP audio effect are not verified." |
| **L3** In-flight plan-request race | **Closed; residual polish** | `ApplyFlow.tsx:71-135` and `RestoreFlow.tsx:52-105` use request tokens, ignore stale promise responses, disable selectors while planning and have tests for stale responses (`presetsScreen.test.tsx:1730-1905`). Residual: selectors are disabled while planning, not while `executeState.status === "executing"`; changing selection mid-execute can hide the result panel (Low note below); backend confirmation binds the old plan id, so no wrong-target write. |
| **L4** Preset JSON hardening / hard_link | **Closed; residual hardening** | `PresetRecordDto` and nested snapshot/identity/provenance/block/globals DTOs use `deny_unknown_fields` (`dto_ops.rs`), tested for top-level and nested unknown fields. `PresetStore::parse_record` re-decodes typed channels from raw bytes and emits warnings, digest-binds identity/fixture/raw bytes with mismatch warning; metadata mismatch makes restore plans unapproved. `write_new` uses atomic `fs::hard_link` (no check-then-rename TOCTOU); 8-thread concurrency test (`remediation.rs:721`) gives exactly 1 success / 7 `already_exists`. Residual: semantic labels not in the digest and a few shared nested DTOs are not strict (Low note below). |

## Residual non-blocking findings (Low; no gate impact)

### L-R2-1 (Low, copy clarity) — Overview "Unsupported & read-only" sentence can still read as global

- **Evidence:** `apps/studio/src-tauri/src/messages.rs:85` (also
  `contracts/overview.json:1613`):
  "Overview is read-only summary data; no apply, restore, reset, mode-change,
  save or persistence action exists." Visible at the bottom of both
  `desktop-overview.png` and `mobile-overview.png`. In context it is scoped to
  the Overview summary (which offers no such actions), but "save" / "apply" /
  "restore" now exist on Presets for the simulator, so the sentence is
  ambiguous. `messages.rs:31` also still calls the transport "not implemented
  in this scaffold" (stale word only; the USB/HID-not-implemented claim is
  true).
- **Suggested polish:** reword to "This Overview screen is read-only summary
  data; apply/restore/plan actions live on Presets for the simulator only; no
  hardware path exists", and replace "scaffold" in `diagnostics_unsupported`.
- **Non-blocking:** the Connection screen, header badges, Presets banner and
  gate-relevant copy are already accurate; no safety or write claim is false.

### L-R2-2 (Low, local preset semantic-label hardening) — Some preset metadata is not hash-bound/validated

- **Evidence:** `PresetStore::parse_record` (`preset_store.rs:200-269`) and
  `snapshot_digest_hex` bind identity, fixture provenance and raw bytes, but
  not `record.source`, `snapshot.globals.source`, `globals.not_device_capture`,
  `warnings` or `limitations`. `decode_globals_snapshot`
  (`snapshots.rs:482-495`) validates only size/hex/SHA, not the
  `source`/`not_device_capture` labels. Thus a same-user-edited local preset
  JSON could change displayed provenance labels without an integrity warning
  (raw bytes/hashes remain verified; identity mismatch already warns and makes
  restore unapproved). Also `FixtureInfo` (`dto.rs:85-105`) and
  `ChannelSummaryDto` (`dto.rs:1032-1052`) are shared response DTOs without
  `deny_unknown_fields`, so unknown fields inside those nested entries are
  ignored while the record/snapshot DTOs reject them.
- **Impact:** local same-user file tampering only; no device/hardware write, no
  raw-byte bypass, no affect on restore approval (bytes and identity are still
  checked). Optional hardening: validate/normalize label fields and hash or
  reject non-canonical labels.

### L-R2-3 (Low, narrow UI execute/selection race) — Selectors stay enabled while execution is in flight

- **Evidence:** `ApplyFlow.tsx:233-241` disables channel radios only for
  `planState.status === "planning"`; `RestoreFlow.tsx:197` disables the
  snapshot select only while planning. During `executeState.status ===
  "executing"`, changing the radio/select calls `resetPlanState` /
  `resetRestorePlan`, and when the in-flight execute promise resolves the
  result panel is hidden because `planState.status` is no longer `"ready"`
  (the backend still executes the already-confirmed old plan id and the
  mutation/backup side effects occur). Simulator-only and a very narrow
  timing window; no wrong-target write because the request binds `planId` +
  `confirmPlanId`.
- **Suggested polish:** also disable selectors while `executeState.status ===
  "executing"` or keep the completed result visible; add a race test.

### L-R2-4 (Low, residual automation coverage) — Mock-IPC stale branches and true browser E2E

- **Evidence:** `tests/ipc_commands.rs` covers registered-command NACK, timeout,
  partial, wrong-kind, replay, confirmation errors and cross-session preset
  load over the Tauri mock runtime, but stale/expired plans are asserted only
  at the direct `StudioService` level (`presets_ops.rs:1283-1367`), and
  Bank03/globals + metadata-mismatch branches only in `remediation.rs`
  (`555`, `645`). The TypeScript client and React screens are still tested
  against mocked `StudioBackendClient`; no real WebView E2E or runtime fault
  injection exists (honestly documented as a next slice in README and
  `screenshots/README.md`). Touch targets are enforced in CSS/visual review,
  not by a layout test in jsdom. `snapshot_registry_conflict`
  (`presets.rs`) is a defense-in-depth branch with no direct test (a SHA-256
  collision / mutated existing snapshot is not reachable via the API).
- **Assessment:** adequate to close Medium M6 given the headless command-layer
  harness, direct branch tests, axe-core and keyboard/focus tests; these are
  optional hardening/coverage additions, not gate blockers.

### L-R2-5 (Low, mobile and capture-script polish)

- Mobile full-page heights remain large (390×24100 Overview, 390×8300
  Diagnostics, 390×12350 Restore result) and the smallest secondary text is
  `0.72rem` (~10.1 px at the 14 px mobile base; `styles.css:1385-1394` and
  many `0.72rem` rules). This is improved from the prior 0.54–0.58 rem tags
  and is not clipping/overflow.
- `scripts/capture-screenshots.sh` works but is slow on software-rendered
  Xvfb: the full run completed exit 0 with all 16 captures in roughly seven
  minutes (our first 240 s cap timed out after mobile-connection; a 900 s run
  completed cleanly). Its preflight checks Python `PIL` but not `numpy`, which
  the in-script height scan imports. Fresh captures differ from the committed
  operator-state captures only where documented: `desktop-presets-library.png`
  is 1280×2350 (empty library) vs committed 1280×2600 (saved preset + loaded
  snapshot), `mobile-diagnostics.png` is 390×5800 (base screen) vs committed
  390×8300 (expanded trace/export/channel results), and
  `mobile-presets-library.png` is 390×4050 (empty library) vs committed
  390×4350 (saved preset); the README documents the interactive steps for
  those states, so this is reproducible when those steps are followed.
- The extracted `.deb` smoke required waiting for WebKit first paint (~>5 s)
  before the window captured non-black content; not an application error (log
  empty, window rendered once painted).

### L-R2-6 (Low, docs hygiene / untested platforms)

- The pre-existing prior review `docs/architecture/phase-3-review.md`
  (commit `03eb05c`, untouched by this review) contains an example host
  checkout path with the local username; no new app/package/contract/README
  file in the remediation adds a personal path (the `remediation.rs:1022`
  input is a synthetic sanitizer test string, not a host path). This report
  avoids literal host/username paths.
- Windows/macOS builds and runtime behavior remain untested (documented); the
  `hard_link` no-overwrite commit depends on filesystem hard-link support and
  is verified on Linux only; `Download sanitized JSON` uses a Blob anchor
  (`DiagnosticsScreen.tsx`) and was verified in jsdom tests, not by observing
  a saved file from the desktop WebKitGTK download UI (the in-memory preview
  and Copy path are verified). A local preset claim to the contrary is not
  made: exporting does not write files itself.

## Repo / scope / security verification

- **Diff scope `03eb05c..bff9afa`:** 97 files changed, only
  `apps/studio/**` plus `docs/architecture/task-board.md`; no changes under
  `crates/`, `python-zac009/`, `fixtures/`, `scripts/`, root `Cargo.toml` /
  `Cargo.lock`, root `README.md` or `AGENTS.md` (verified empty
  `git diff --stat 03eb05c..bff9afa -- crates python-zac009 fixtures scripts
  Cargo.toml Cargo.lock README.md AGENTS.md`). No conflict markers.
- **Capabilities / dependencies:** `capabilities/default.json` still has only
  `permissions: ["core:default"]` for `main`; `Cargo.toml` has no
  `tauri-plugin-*`, HID/USB/network/serial dependencies, `unsafe_code =
  "forbid"` remains; only `tauri` `features = ["test"]` was added as a
  dev-dependency (not a runtime feature/plugin). `package.json` adds only
  exact-pinned devDependency `axe-core 4.14.1` and lockfile entry; no runtime
  dependency or plugin added. CSP remains self-only (`default-src 'self'`).
- **Secrets / personal paths / build artifacts:** no secrets, credentials or
  personal paths in the remediation diff or new app/contracts/README files;
  no committed `node_modules`, `dist`, `target`, `.deb`, logs or generated
  files. Temporary frontend install/build outputs were removed before commit.
- **Boundary tests:** `boundary.rs` scans all 14 production Rust sources for
  unsafe/shell/network/HID/`/dev/`/panicking/unwrap and filesystem access
  outside `preset_store.rs`; verifies registered commands, Cargo manifest/lock,
  Tauri config/capability minimalism, pinned package lock and embedded fixture
  bytes equal originals. All 6 boundary tests pass.

## Gate commands and exact results (independently run)

```bash
# Frontend (apps/studio; temporary node_modules from npm ci --offline, removed before commit)
npm ci --offline
npm test -- --run
npm run build

# Backend (apps/studio/src-tauri; CARGO_TARGET_DIR=/tmp/zac-studio-target)
cargo fmt --all -- --check
cargo clippy --all-targets --offline -- -D warnings
cargo test --offline

# Root offline CI (repo root)
PYTHON_BIN=python3 CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh
git diff --check
```

| Check | Result |
|---|---|
| `npm ci --offline` | exit 0; 150 packages added, 0 vulnerabilities; pinned `axe-core 4.14.1` resolved offline |
| `npm test -- --run` | **125 passed, 0 failed** across **12 files**: `App.test.tsx` 15, `accessibility.test.tsx` 1, `contract.test.ts` 25, `crossoverScreen.test.tsx` 3, `diagnosticsScreen.test.tsx` 8, `mixerScreen.test.tsx` 4, `peqMath.test.ts` 8, `peqScreen.test.tsx` 5, `presetStaging.test.ts` 10, `presetsScreen.test.tsx` 28, `timeAlignment.test.ts` 11, `timeAlignmentScreen.test.tsx` 7 (Vitest 5.1.2, ~11.9 s) |
| `npm run build` | exit 0; `tsc --noEmit` + Vite 7.3.8 production build (60 modules; JS 453.85 kB / gzip 123.27 kB; CSS 33.74 kB / gzip 7.07 kB) |
| Backend `cargo fmt --all -- --check` | exit 0 |
| Backend `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Backend `cargo test --offline` | **76 passed, 0 failed, 0 ignored**: lib 1, main 0, `boundary` 6, `contracts` 22, `ipc_commands` 5, `presets_ops` 16, `remediation` 13, `service` 13; doc-tests 0 |
| Root `PYTHON_BIN=python3 CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixture manifest `73 fixtures, 6 metadata, 26 protocol entries`; `172 limiter citation checks + 36 candidate rows + 10 pinned artifacts`; reference index and `7 generated outputs match`; Python `308 tests OK (skipped=7)`; Rust workspace **186 passed, 0 failed** across 33 result lines (including 0-test doc-tests) |
| `git diff --check` | exit 0 |

Environment note: the first root CI attempt failed with `Disk quota exceeded`
from the host `/tmp` tmpfs while compiling workspace test binaries (not an
application error). Removing 5.70 GB of pre-existing older scratch artifacts
under `/tmp/zac-studio-target/debug/build/zac-studio` (no source or repo
files) freed space; the rerun above passed cleanly with all counts.

## Packaging and runtime smoke (independent)

```bash
# apps/studio; ROOT = repo root
RUSTFLAGS="--remap-path-prefix=/tmp/zac-studio-target=/build-target --remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$ROOT=/src" \
CARGO_TARGET_DIR=/tmp/zac-studio-target CARGO_INCREMENTAL=0 \
npm run tauri -- build --debug --bundles deb
```

- **Build:** exit 0; artifact
  `/tmp/zac-studio-target/debug/bundle/deb/ZAC Studio_0.1.0_amd64.deb`
  (`40.82 MiB` / 42,799,740 bytes); embedded production frontend rebuilt from
  current `dist/`. Binary contains debug info, not stripped.
- **Package metadata/contents:** `dpkg-deb --info`: `Package: zac-studio`,
  `Version: 0.1.0`, `Architecture: amd64`, `Maintainer: zac009`, `Depends:
  libwebkit2gtk-4.1-0, libgtk-3-0`; `Description`: "ZAC Studio — offline-first
  simulator-only desktop tuning UI for ZAC-009 (Tauri 2; no hardware access)".
  Contents: `/usr/bin/zac-studio` (185,820,064 B),
  `/usr/share/applications/ZAC Studio.desktop` (`Icon=zac-studio`,
  `Name=ZAC Studio`, `Exec=zac-studio`),
  `/usr/share/icons/hicolor/128x128/apps/zac-studio.png` (128×128 RGBA),
  `/usr/lib/ZAC Studio/gstreamer-1.0/libgsttauriasset.so`.
- **Binary strings audit:** zero matches for host home-directory paths,
  user-directory paths, the local username, `p3-review-r2` or
  `zac-studio-worktrees` in both the built and extracted binaries; remapped
  `/src/apps/studio/src-tauri` is present; generic Tauri
  `set_visible_on_all_workspaces` symbol names naturally match "workspaces".
- **Extracted-package smoke:** `dpkg-deb -x` into a fresh `/tmp` directory,
  launched `/tmp/.../usr/bin/zac-studio` under `Xvfb :98` (`1440x1000x24`)
  with isolated `HOME`/`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME`,
  `WEBKIT_DISABLE_COMPOSITING_MODE=1`, `LIBGL_ALWAYS_SOFTWARE=1`, and both
  `ZAC_STUDIO_FIXTURE_DIR` and `ZAC_STUDIO_PRESET_DIR` unset. Window appeared
  and, after WebKit first paint, rendered the Connection screen showing
  `0483:5750`, `MLPH-EV1.03`, `ZAC009-SIMULATOR` from the embedded fixtures;
  `app.log` was empty; XDG data stayed under the isolated `com.zac009.studio`
  directory. No hardware/device-node/network path was used.

## Screenshot / visual-QA verification

- **Committed inventory:** 38 PNGs; `screenshots/README.md` has 38 inventory
  rows, all filenames present and all listed dimensions match actual image
  dimensions. Five old stale captures deleted. All 38 were touched in
  `bff9afa` (added or regenerated).
- **Vision inspection (sampled and crops of full pages):** Connection (updated
  lede, scoped header badge, no hardware write path); Overview top and bottom
  (H1–H10 cards, evidence labels, proof flags false, nav all Ready); Mixer,
  PEQ, Crossover, Time Alignment (new local-draft banner wording, read-only
  decode, local labels); Diagnostics (service/session summary, evidence,
  unsupported, warnings/limitations, bounded raw log, history, sanitized
  export metadata/preview, channel read); Presets library/inspect/compare,
  loaded persisted snapshot, plan review/confirm (typed plan id, no default),
  apply result, verify, restore confirm/result with plan-kind restore warning,
  second-launch persisted-preset plan/result, corrupt file, missing preset
  `preset_not_found`, and mobile expired-plan `stale_plan`; mobile Connection,
  Overview bottom (H10 + warnings), Diagnostics, Presets and restore confirm.
  No false write/persistence/audio claims observed; the only residual copy
  ambiguity is L-R2-1.
- **Capture script run:** `ZAC_STUDIO_BIN=/tmp/zac-studio-target/debug/zac-studio
  scripts/capture-screenshots.sh /tmp/zac-r2-capture-out2`. The full run
  completed **exit 0** producing all 16 captures. It reproduced the committed
  desktop dimensions (`desktop-connection` 1280×2550, `desktop-overview`
  1280×11100, `desktop-mixer` 1280×2900, `desktop-peq` 1280×3750,
  `desktop-crossover` 1280×2500, `desktop-time-alignment` 1280×3900,
  `desktop-diagnostics` 1280×5400; `desktop-presets-library` 1280×2350 for the
  fresh empty library vs committed 1280×2600 which includes the saved
  preset/loaded snapshot from documented operator steps). Mobile:
  `mobile-connection` 390×5050, `mobile-overview` 390×24100, `mobile-mixer`
  390×5050, `mobile-peq` 390×6400, `mobile-crossover` 390×4050,
  `mobile-time-alignment` 390×8200 all match committed dimensions;
  `mobile-diagnostics` 390×5800 vs committed 390×8300 and
  `mobile-presets-library` 390×4050 vs committed 390×4350 differ because the
  script only expands Diagnostics trace/export/channel results on desktop and
  starts with an empty library, while the committed versions include those
  operator-driven states as described in the README. The script cleaned its
  isolated work directory on exit; captured artifacts were written only under
  `/tmp` and are not committed.

## Roadmap §7 and exit-gate assessment

| §7 / exit-gate item | Status | Notes |
|---|---|---|
| 1 Connection identity/mode/read-only/simulated labels | **Met** | Updated truthful copy; scoped badges; embedded fixtures in package. |
| 2 Overview H1–H10, local labels/roles, gain/mute/polarity/delay, unknown/unsupported | **Met** | Full desktop/mobile captures include all channels; L-R2-1 wording polish only. |
| 3 Mixer routing matrix, current/proposed, no implicit changes | **Met** | Local drafts only; preserved RMW; tested. |
| 4 PEQ 31 slots/log chart/numeric/evidence/no measured claim | **Met** | Nominal curve clearly labeled; padding preserved; tests. |
| 5 Crossover known freq only/disabled type-slope/no undocumented curve | **Met** | Unsupported fields disabled; no fabricated curve. |
| 6 Time alignment distance/raw/time/farthest/ref temp/units/no clamp | **Met** | Two INFERRED models; policy refusal; tested. |
| 7 Presets save/load/compare/versioned atomic/portable + preview→explicit apply/verified restore | **Met** | Cross-session persisted preset load-snapshot path added and tested; separate restore confirmation; residual L-R2-2 low hardening. |
| 8 Diagnostics raw frames/ACK-readback/logs/error/evidence/sanitized export | **Met** | Trace/export/channel UI + backend; bounded, zero-write, path-free; tested. |
| 9 Offline demo interactions/no hardware/nominal filter response | **Met** | Simulator-only, embedded fixtures, no hardware path. |
| UX status/draft/apply/verified/unknown; safe disconnect/drafts | **Met (simulator scope)** | Explicit states, backup, no retry/auto-restore; no transport disconnect exists in simulator-only build (documented). |
| UX numeric/keyboard/touch/undo/preview/confirmation/completion | **Met with L-R2-5 polish** | Undo/reset, diffs, typed confirmation, result/verify; 44 px targets; tall mobile pages remain. |
| UX accessibility labels/contrast/focus | **Met with residual automation note** | Axe 0 violations in jsdom (contrast disabled; independently checked token contrast ratios ~8.4–17.8:1); keyboard/focus/aria-live tests; no real browser a11y/layout run. |
| UX narrow mobile/no Bluetooth | **Met with polish** | No horizontal overflow/clipping observed; wide tables scroll in labelled regions; Bluetooth absent. |
| UX package demo on available OS; document untested | **Met** | Linux `.deb` built/extracted/smoke-tested; Windows/macOS documented untested. |
| **Exit gate:** working demo app with each MVP screen | **Met** | All 8 screens render; Diagnostics `Ready`. |
| **Exit gate:** end-to-end simulator tests | **Met with residual coverage note** | Real mock-runtime Tauri IPC command-layer + StudioService/simulator tests, backend service tests, mocked FE screen flows; no real WebView E2E (documented, L-R2-4). |
| **Exit gate:** visual QA desktop/mobile, no clipping/overflow | **Met** | 38 fresh runtime captures + vision/sample review; capture script reproduced key captures. |
| **Exit gate:** safe apply path and failure UI tested | **Met** | Confirmation binding, no retry/auto-restore, truthful ACK/readback/partial/unknown; backend IPC fault tests + FE mocked failure UI; runtime fault injection not exposed (documented). |
| **Exit gate:** build artifacts/demo instructions | **Met** | README run/build/remap/smoke instructions; rebuilt `.deb` and extracted smoke verified. |
| **Exit gate:** independent review | **This report** | **PASS** (no Blocker/High/Medium; Low non-blocking residuals above). |

## Limitations of this review

- Linux-only, offline; **no hardware/HID/USB/UART/device-node access**; H1/H2
  remain unauthorized and untested. Windows/macOS packaging/runtime untested.
- No syscall tracer was used; absence of hardware/network/device-node access
  rests on source/config/dependency inspection, boundary tests, and observed
  simulator-only runtime behavior.
- No true browser/WebView end-to-end automation: frontend tests use mocked
  clients (with real contract goldens); backend mock-IPC tests exercise real
  registered Tauri commands over `StudioService` + simulator. Fault injection
  is test-only (`simulator_inject_fault`, not a Tauri command), so
  partial/unknown/NACK/timeout/readback-mismatch states are not runtime UI
  screenshots (documented).
- The desktop WebKitGTK Blob-download path for diagnostics was not observed
  saving a file; in-memory bundle preview/Copy and jsdom download test pass.
- Capture script full run completed independently (exit 0, 16 captures); its
  fresh-state outputs differ in height from operator-driven committed captures
  only as documented above (empty library / unexpanded mobile Diagnostics).
- `/tmp/zac-studio-target` is a shared scratch target dir; stale older scratch
  artifacts were removed only to resolve the tmpfs quota. Review scratch
  directories under `/tmp` were removed/cleaned; no repo artifacts were left
  tracked.
