# ZAC Studio — Phase 3 Independent Review (P3-06)

- **Branch / HEAD:** `feat/zac-studio-p3-qa` at `89e22ae`
  (`feat(studio): add Presets library, staged drafts and explicit apply/verify/restore UI`).
- **Integration base:** `89e22ae`; worktree clean at start
  (`git diff --stat 89e22ae..HEAD` empty). Task-board/current status docs are at
  `a424cdb` on `feat/zac-studio` (child of `89e22ae`: P3-05 DONE, P3-06
  IN_PROGRESS); that commit is not on this review branch, so task-board status
  was evaluated from `git show a424cdb:docs/architecture/task-board.md`. The
  review branch itself was not modified except this report.
- **Scope:** `apps/studio/**` Phase 3 desktop application (Tauri 2 + React 19 /
  TypeScript / Vite, simulator-only) against
  `docs/architecture/zac-studio-development-roadmap.md` §2.3/§7, ADR-0001..0006,
  and the Phase 0/1/2 review history.
- **Reviewer:** independent QA / reviewer (P3-06), read-only code review; no
  application code, tests, configs, contracts, fixtures, root crates, Python SDK,
  task-board or prior docs were modified.
- **Date:** 2026-12-27.
- **Environment:** offline Linux host. Cargo/rustc `1.100.1`, Node `v22.23.4`,
  npm `10.9.9`, Tauri CLI `2.13.1`, Tauri crate `=2.13.0`, WebKitGTK 4.1.
  Backend Cargo commands used `CARGO_TARGET_DIR=/tmp/zac-studio-target`; the
  frontend `node_modules` was a temporary symlink from the sibling
  `p3-editors` worktree (removed before commit, never tracked). No hardware,
  HID, USB, UART, `/dev/hidraw*`, device node, network install or real-device
  interaction was performed. Hardware gates **H1/H2 remain unauthorized**.
  Runtime smoke and development `.deb` bundling were performed only against the
  in-memory simulator with isolated `/tmp` data dirs.

## Verdict: **CHANGES REQUIRED** — Phase 3 offline exit gate not yet accepted

**No Blocker or High safety defect was found.** The simulator-only write
architecture, typed DTO boundary, dry-run/confirmation/restore state machine,
truthful ACK/readback/state accounting, policy validation, preset store
hardening and gate results are strong and independently reproducible.

The gate is **not accepted yet** because of Medium, non-architectural findings
that affect truthfulness of user-facing copy, visual-QA evidence against the
current build, roadmap §7 slice completeness, automated end-to-end/fault testing
and packaging integration. All are fixable or can be closed by explicit owner
scope acceptance where noted (M4/M5/M7); a short re-review after remediation is
expected to reach PASS.

## Findings (ranked)

### Medium

#### M1 — Connection screen states that no write/apply/restore/save command exists (contradicts shipped features)

- **Evidence:** `apps/studio/src/components/ConnectionScreen.tsx:20-23`:
  "…this scaffold exposes no write, apply, restore, reset, mode or save
  command." This is false in the current build: `studio_preset_save`,
  `studio_plan_apply`, `studio_execute_plan`, `studio_plan_restore` and
  `studio_execute_restore` are registered (`apps/studio/src-tauri/src/lib.rs:48-64`)
  and the Presets screen offers them. The same screen's boundary card was
  updated in `89e22ae` to "Read-only source · simulator-only explicit writes"
  (`ConnectionScreen.tsx:292-310`), so the page contradicts itself.
- **Reproduced:** current built binary under Xvfb (`Connection` screen) shows
  the stale lede while the `Presets` screen shows simulator-only writes. The
  committed `desktop-connection-full.png` is older still and shows the previous
  "Read-only scaffold / No write, apply, restore, reset, mode-change, save or
  persistence command exists" card.
- **Related stale metadata:** `apps/studio/index.html:7-8` ("…scaffold
  (simulator only, read-only)"), `apps/studio/package.json:5` ("scaffold"),
  `apps/studio/src-tauri/Cargo.toml:3` ("read-only simulator command
  boundary (Phase 3 scaffold)" — also becomes the `.deb` description),
  `apps/studio/src/api/types.ts:10-12` ("scaffold's no-hardware/no-write/…").
- **Required fix:** update the Connection lede and package/app descriptions to
  the actual boundary (device reads read-only; simulator-only snapshot/preset
  save, dry-run plan, explicit confirmation apply/verify and separate restore
  on Presets; no hardware, reset, mode-change, EEPROM flush or persistence
  path). Add a frontend test asserting the Connection screen does not claim
  those commands are absent.

#### M2 — Global `Read-only` header badge is ambiguous on write-capable screens

- **Evidence:** `apps/studio/src/App.tsx:89-94` always renders
  `Offline Demo · Simulator` + `Read-only` whenever connection is ready,
  regardless of active view. On the Presets screen, which states "Simulator-only
  writes" and exposes apply/restore (`PresetsScreen.tsx:199-213`), the global
  header still says `Read-only`; the same is true for the separate apply/restore
  confirmation boxes. Confirmed in current runtime capture and
  `screenshots/desktop-presets.png` / `mobile-presets.png`.
- **Why this matters:** the badge is technically true of the permanent
  read-only session/device-read source, but unqualified it reads as "this app
  cannot write" right next to explicit write controls.
- **Required fix:** scope the badge (e.g. `Device reads: read-only` /
  `Simulator writes: explicit confirm`) or make it view-aware; keep the
  hardware/no-write boundary wording in the Presets banner. Add a test for the
  header label on Presets vs read-only screens.

#### M3 — Committed screenshots are stale for 6 of 8 screens; visual-QA evidence does not match the current build

- **Evidence (git add-commit provenance):**
  - `desktop-connection-full.png`, `mobile-connection.png`,
    `diagnostics-runtime.png` — added in `f523235` (scaffold). They show old
    nav statuses (`PLANNED` for 03–07) and the superseded "Read-only scaffold /
    no write, apply, restore…" boundary.
  - `desktop-overview.png`, `mobile-overview.png` — added in `7033c0d`
    (nav `PLANNED` for Mixer/PEQ/Crossover/Time Alignment/Presets; current
    `navigation.ts:22-28` says `Ready`). `desktop-overview.png` is 1280×1400
    and ends at the "Channel summary H1–H10" heading, so it does not show any
    H1–H10 cards; `mobile-overview.png` is only the 390×844 top viewport.
  - `desktop-{peq,mixer,crossover,time-alignment}.png` and their `mobile-*`
    counterparts — added in `89ab945`. They show the old editor banner text
    "No apply, write, save, restore, reset or persistence command exists in
    this build"; current `EditorShared.tsx:246-252` instead says the drafts
    have no write command and points to explicit simulator staging/apply on
    Presets. The screenshots therefore contain a false statement for the
    current build.
  - Fresh `89e22ae` screenshots cover only `desktop-presets`, `mobile-presets`
    (default page only), `plan-review`, `plan-confirm`, `apply-result`,
    `verify`, `restore-confirm`, `restore-result`.
  - No committed mobile capture exists for Diagnostics, and no mobile
    plan/confirm/partial/error/restore state is captured (README notes mocked
    Playwright measurements only, harness not committed).
- **Required fix:** regenerate all screen captures from the current debug
  binary at 1280px and 390px, including full Overview H1–H10, Diagnostics, all
  editors and the Presets plan/confirm/result/error/restore states; either
  retain old files as explicitly labelled historical captures or remove them.
  Add a short reproducible capture script/instructions to README.

#### M4 — Roadmap §7 slice 8 (Diagnostics) is incomplete

- **Evidence:** roadmap `docs/architecture/zac-studio-development-roadmap.md:218`
  requires "raw frames, ACK/readback distinction, logs, error details, evidence
  status, export sanitized diagnostic bundle". `DiagnosticsScreen.tsx` provides
  service/session summary, proof flags, evidence classes, unsupported list,
  warnings/limitations and a read-only channel record/hex inspector, but no
  raw-frame/log view, no frame-level ACK/readback log, and no sanitized
  diagnostic export command/UI. `navigation.ts:28` honestly marks Diagnostics
  `Scaffold`. README states "no … logging export … exists"
  (`apps/studio/README.md:885-888`) and lists "Sanitized diagnostic export" as
  a next slice (`README.md:944-946`).
- **Required fix:** implement the missing raw-frame/log view and path-free
  sanitized diagnostic bundle export (and tests), or obtain explicit owner
  approval to reduce Phase 3 scope and record that decision in the roadmap and
  task board before calling the gate complete.

#### M5 — Persisted local presets cannot be applied or restored across app sessions (roadmap slice 7 gap, documented)

- **Evidence:** roadmap slice 7 (`roadmap:217`): "Presets: local save/load/
  compare … Opening preset is preview; explicit Apply and verified restore."
  `studio_plan_restore` resolves only in-memory `state.snapshots`
  (`operations.rs:817-825`), and snapshots are per-session (`service.rs:77,157`)
  with no preset→snapshot import. Saved presets are inspect/compare-only
  (`presets.rs:220+`, `PresetsLibrary.tsx:550-563`). The UI offers
  `Select source snapshot for restore flow` even for a preset saved in an
  earlier session; it is annotated "requires in-memory registry"
  (`PresetsScreen.tsx:164-175`) and planning then fails safely with
  `snapshot_not_found`. This limitation is documented honestly
  (`README.md:892-895,950-953`), and no false claim is made.
- **Why Medium:** the core apply/restore flows work and are well-tested, but a
  persisted preset is not usable as an apply/restore payload after restart,
  which leaves the roadmap "load/preview → explicit apply/verified restore"
  workflow incomplete and forces operators to re-create a snapshot in-process.
- **Required fix (or owner scope decision):** add an explicit, confirmed
  preset→snapshot-registry load path (with integrity re-validation and the same
  dry-run plan + separate confirmation boundaries), or have the owner formally
  accept the in-memory-only restore limitation and update roadmap/task board;
  in either case disable/label unavailable prior-session restore options
  before selection rather than only at plan time.

#### M6 — Automated end-to-end/fault UI tests and accessibility automation are missing; several backend branches are untested

- **Evidence:**
  - Frontend tests mock the entire `StudioWriteClient`
    (`apps/studio/src/test/writeClientFixtures.ts`, `presetsScreen.test.tsx`);
    backend fault tests call `StudioService` directly
    (`src-tauri/tests/presets_ops.rs`). No automated test drives the real Tauri
    IPC/browser UI against the real simulator, and fault/stale/partial states
    are not injected into the desktop runtime (README states this:
    `README.md:902-906,940-943`). Exit gate requires "end-to-end simulator
    tests" and "failure UI tested".
  - No accessibility automation (`axe`/`jest-axe`/Playwright accessibility) is
    in `apps/studio/package.json`; no keyboard/focus-management tests exist.
  - Backend branches with no direct test observed by grep:
    `restore_not_supported` (`bank03_not_writable` / `globals_not_writable`,
    `operations.rs:829-842`) and the metadata-mismatch
    `approvedToApply: false` restore-plan path (`operations.rs:843-878`);
    frontend tests cover an unapproved restore plan only with mocked fixtures.
- **Required fix:** add an automated harness that exercises the real frontend
  client/Tauri commands (or a headless equivalent) through real
  `StudioService`+simulator, including injected write faults/stale/partial/
  confirm errors; add accessibility checks and keyboard focus tests; add
  backend tests for the Bank03/globals rejection and metadata-mismatch restore
  branches.

#### M7 — Packaging/demo artifact is feasible but not integrated, documented or self-contained

- **Evidence / packaging results (see full status below):**
  - Repo config has `bundle.active = false` (`tauri.conf.json:30-33`) and
    README states no bundle/installer is produced and lists a packaging spike
    as a next slice (`README.md:124-125,883-884,954-955`).
  - A debug `.deb` **was built successfully in review** via a non-mutating CLI
    override, producing
    `/tmp/zac-studio-target/debug/bundle/deb/ZAC Studio_0.1.0_amd64.deb`
    (51,868,996 bytes). However this command/config is not documented or
    committed, and the package control description is stale
    (`Cargo.toml:3`); only a 128×128 icon exists.
  - The binary resolves fixtures via compile-time `env!("CARGO_MANIFEST_DIR")`
    (`service.rs:368-383`), embedding the host checkout path
    `/home/xdien/workspaces/.../apps/studio/src-tauri`; a relocated/installed
    `.deb` fails to start unless `ZAC_STUDIO_FIXTURE_DIR` is set. README
    documents the relocation caveat, but the packaged demo is not
    self-contained.
  - The `.deb` was inspected with `dpkg-deb --info/--contents` only; it was not
    installed or launched from the package.
- **Required fix:** either add a documented packaging slice (config or
  documented CLI override, updated descriptions/icon set, fixtures bundled or
  resolved from installed resources, installed-package smoke on Linux,
  Windows/macOS untested documented) or obtain owner acceptance of the
  no-bundle debug-binary demo policy for this gate.

### Low

#### L1 — Mobile vertical bloat, very small secondary text, hover-independent touch targets and focus management

- **Evidence:** committed mobile full-page captures are 390×4600 (Presets),
  390×5600 (Mixer), 390×6700 (PEQ), 390×8900 (Time Alignment); Apply/Restore
  sit below long library/compare sections. Secondary tags use `0.54rem`
  (`styles.css:1780-1787`), `0.56rem` (`:1743-1748`), `0.58rem`
  (`:1567-1572,1736-1741`), which are ~7.6–8.3px at the mobile 14px base; chart
  axis labels are 10px (`:1628-1632`). Buttons are `min-height: 38px`
  (`:899-905`) and mobile nav `40px` (`:1357-1363`), below the 44px touch
  recommendation. Nav activation only calls `setActiveView` (`App.tsx:108-121`);
  focus stays on the nav button and is not moved/announced at `<main
  tabIndex={-1}>` (`App.tsx:134`), though a skip link exists and
  `:focus-visible` styling is present (`styles.css:128-133`).
- **No horizontal overflow observed** in the 390px captures or README layout
  measurements; this is polish/readability, not a clipping failure.
- **Suggested fix:** move the work area higher or add section anchors on
  Presets, raise minimum secondary font sizes, review touch target heights,
  and move focus / announce view changes on navigation.

#### L2 — Restore execution warnings say "Simulator apply mutates…"

- **Evidence:** restore result uses `execute_warnings()` which begins
  "Simulator apply mutates only in-memory live RAM…" (`messages.rs:125-131`);
  visible in `screenshots/desktop-restore-result.png`.
- **Suggested fix:** use plan-kind-specific wording ("apply/restore") or a
  neutral "Simulator execution mutates only in-memory live RAM…".

#### L3 — In-flight plan request race can show a plan for the previous selection

- **Evidence:** `ApplyFlow.tsx:83-101` resets state on channel change but does
  not cancel/ignore a pending `planApply` promise; `RestoreFlow.tsx:60-77` has
  the same pattern for `planRestore` when the snapshot select changes.
- **Impact:** low — `PlanReview` displays the actual plan's channel/snapshot
  and the confirmation binds to the displayed plan id, so execution cannot hit
  the wrong target, but the select and plan header can disagree transiently.
- **Suggested fix:** guard async responses with a request token/cancellation or
  disable selectors while planning, and add a test.

#### L4 — Remaining stale descriptions/comments and preset JSON hardening

- Stale app metadata: `index.html:7-8`, `package.json:5`, `Cargo.toml:3`,
  `api/types.ts:10-12` (also M1).
- Preset files: `PresetRecordDto` does not use `deny_unknown_fields`
  (`dto_ops.rs:242-244`), and `PresetStore::parse_record`
  (`preset_store.rs:189-215`) validates schema/kind/id and raw bank hashes but
  not `typedFields` consistency against the raw snapshot (identity metadata is
  also not hash-bound; tests intentionally edit it and compare reports a
  warning). Same-user local tamper only; the UI displays stale/tampered typed
  summaries on inspect. Low hardening: ignore/reject unknown fields (versioned
  schema), and either re-decode typed fields on read/display or validate them.
- `PresetStore::write_new` re-checks target absence then calls `fs::rename`
  (`preset_store.rs:324-352`); this is not an atomic no-replace primitive
  against a concurrent local writer (TOCTOU), though ids are generated and the
  service mutex serializes in-process writers. Low.

## Gate and repository verification (independently run)

### Baseline / repository integrity

- Branch `feat/zac-studio-p3-qa`, HEAD `89e22ae`; clean worktree at start; no
  conflict markers found in app source/contracts.
- `git diff --stat 0234930..HEAD` (Phase 2 gate close → Phase 3 HEAD): only
  `apps/studio/**` (118 tracked files) and `docs/architecture/task-board.md`.
  `git diff --stat 0234930..HEAD -- crates python-zac009 fixtures scripts
  Cargo.toml Cargo.lock README.md AGENTS.md` is **empty** — root crates, Python
  SDK, fixtures, scripts and root workspace are unchanged. (`6aacf30` predates
  the Phase 2 close; its diff includes the expected Phase 2 simulator/USB/CLI
  additions, not Phase 3 changes.)
- Capabilities: `apps/studio/src-tauri/capabilities/default.json` has only
  `permissions: ["core:default"]`, `windows: ["main"]`; no shell/fs/http/process
  plugin permissions, no `tauri-plugin-*` crates in `Cargo.toml`/lock, no
  `hidapi`/`zac009-usb`/serial/network dependency in the active graph
  (`cargo tree -i reqwest` prints nothing; `tokio` is Tauri's runtime).
  `Cargo.toml` forbids `unsafe_code`; all production backend source has no
  `unsafe`, `.unwrap()`/`.expect(`, `Command::new`, `std::net`, `/dev/`, HID or
  fs access outside `preset_store.rs` (boundary tests scan the sources).
- Frontend storage/network scan: only local `localStorage` for UI channel
  labels; no `fetch`/WebSocket/navigator HID/USB/serial. CSP is `default-src
  'self'`, no remote origins.
- No credentials or personal absolute paths found in tracked `apps/studio/**`,
  contracts or current architecture docs (grep for `/home/xdien`, `/Users/`,
  `C:\Users`). Contract goldens and tests assert path-free payloads.
- `.gitignore` covers `node_modules/`, `dist/`, `.vite/`, `coverage/`,
  `src-tauri/target/`, `src-tauri/gen/`, `**/target/`, `.scratch/`; no tracked
  build artifacts/logs/temp files.
- DTO drift: 19 contract goldens in `apps/studio/contracts/*.json`; Rust
  `tests/contracts.rs` pins exact serialized JSON and formatting; TS
  `src/test/contract.test.ts` validates key sets/safety invariants against the
  same goldens; request DTOs use `#[serde(deny_unknown_fields)]` and
  `commands::parse_request` maps malformed bodies to `invalid_request`.

### Gate commands and exact results

```bash
# Frontend (apps/studio; node_modules temporarily symlinked, removed before commit)
npm test -- --run
npm run build

# Backend (apps/studio/src-tauri; CARGO_TARGET_DIR=/tmp/zac-studio-target)
cargo fmt --all -- --check
cargo clippy --all-targets --offline -- -D warnings
cargo test --offline

# Root workspace / offline CI (repo root)
PYTHON_BIN=python3 ./scripts/ci.sh
git diff --check
```

| Check | Result |
|---|---|
| `npm test -- --run` | **103 passed, 0 failed** across 10 test files (Vitest 5.1.2, ~10.7 s) |
| `npm run build` | exit 0; `tsc --noEmit` + Vite 7.3.8 production build (60 modules; JS 432.51 kB / gzip 118.30 kB; CSS 31.66 kB) |
| Backend `cargo fmt --all -- --check` | exit 0 |
| Backend `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Backend `cargo test --offline` | **53 passed, 0 failed, 0 ignored** (lib 1, main 0, `boundary` 5, `contracts` 18, `presets_ops` 16, `service` 13; doc-tests 0) |
| Root `PYTHON_BIN=python3 ./scripts/ci.sh` | exit 0; fixture manifest `73 fixtures, 6 metadata, 26 protocol entries`; reference checks `172 limiter citation checks + 36 candidate rows + 10 pinned artifacts`, reference index, `7 generated outputs match`; Python **308 tests OK (skipped=7)**; Rust workspace **186 passed, 0 failed** (33 result lines incl. 0-test doc-tests) |
| `git diff --check` | exit 0 |

Environment note: the first backend `cargo test` run hit `Disk quota exceeded`
writing the Tauri staticlib because the shared `/tmp` tmpfs (16 GB, user quota)
already held ~13 GB in `/tmp/zac-studio-target`, including five stale duplicate
`zac-studio` build-output directories. Those stale scratch outputs were removed
(no repo or source files); the rerun above passed cleanly. No application
failure was involved.

### Safety / logic review (code + tests)

| Area | Result | Key evidence |
|---|---|---|
| Zero-write dry-run / compare / verify / plan / rejection paths | **Pass** | A1 frame delta measured from simulator log; `plan_apply`/`plan_restore`/`verify_state`/`compare` tests assert zero A1 and unchanged Bank04; no write transport on read-only session. |
| Explicit confirmation binding, wrong kind, stale, expired, consumed/replay | **Pass** | `execute_plan_common` (`operations.rs`) checks safe id, missing/mismatched `confirmPlanId`, plan kind, `approved`, `consumed`, expiry, healthy write session/session id+digest, state digest, predecessor records; plan marked consumed before writes; tests cover missing/mismatch, wrong kind, stale state/session/predecessor, expired TTL, replay, not-approved. UI `isPlanConfirmable` requires exact plan id + kind + approval + no attempt; only `ApplyFlow.tsx:104-119` / `RestoreFlow.tsx:80-97` call execute; no default/empty confirmation. |
| Apply never auto-restores; restore separate token/plan | **Pass** | Separate `studio_plan_restore`/`studio_execute_restore` commands and `restore_*` plan IDs; kind checks; tests cross-execute apply↔restore and verify rejection; UI separate confirmation inputs/state. |
| Backup captured pre-write; no blind retry/rollback | **Pass** | Backup snapshot registered after precondition/state checks and before loop; plan consumed before writes; core `Session::apply` re-reads predecessor; fault tests assert one A1 on NACK/timeout/readback mismatch and backup retained for explicit restore. |
| Fault / partial / unknown accounting; ACK vs readback vs state vs persisted/audio/hardware | **Pass** | `ExecutePlanResponse` separates `ok`, `result`, `writes_attempted`, `writes_performed`/`a1_frames`, `state_mutated`/`state_mutated_observed`, per-record ACK/readback, `readback_verification`, `verification`; always-false `persisted_verified`/`dsp_audio_effect_verified`/`hardware_validated`; tests cover NACK, timeout, partial+explicit restore, readback mismatch ACK-true/readback-false, verify read-only. |
| `writesPerformed == a1Frames > 0` claim | **Pass** | Computed from observed device A1 request-log delta in `operations.rs`; verified for plans (0/false), execute success/faults (1+ / true), verify (0/false); matches documented attempted-write semantics. |
| Narrow typed change sets; no arbitrary raw/address edits | **Pass** | `ChangeSetRequest` only PEQ freq/gain/bandwidth, routing lane 0/100, crossover HPF/LPF frequency, time raw `{0,5,10,20}`; strict `deny_unknown_fields`; tests reject `rawBytes`, `address`, `record`, `typeCode`, `enableByte`, unknown records, duplicate bands/lanes. |
| Policy range / non-clamping / padding & unknown preservation / untouched channels | **Pass** | Core `validate_record_mutation` rejects out-of-range/discrete/unsupported changes without clamping; PEQ bytes 6..7, r31 bytes 6..7, r32 bytes 2,3,6,7 preserved; one channel per apply plan; tests assert untouched bytes/other channels; frontend validation never clamps. |
| Preset immutability/versioning/ID traversal/symlink/corrupt | **Pass** | Atomic temp+fsync+rename, never overwrite, series/version increments; strict id allowlist (no dots/slashes), symlink root/file rejection, regular-file/1 MiB limits, schema/kind/id/block/hex/SHA-256 validation on read, corrupt files reported on list; tests cover traversal, symlink root/file, corrupt JSON/mismatch, bad root, non-regular entries. (Low hardening L4.) |
| Snapshot/restore limitations truthful | **Pass** | `restore_not_supported` for Bank03/globals differences; metadata mismatch makes restore plan unapproved; mode always unknown; mode warning; in-memory-only registry clearly documented/UI-labeled; zero-write/non-atomicity wording accurate. (Bank03/globals branch lacks direct test — M6.) |
| Capability boundary / no hardware/network/shell | **Pass** | `core:default` only, no plugins, no hardware crates/paths, `unsafe_code = "forbid"`, fs only isolated preset store, CSP self, boundary tests. |

### UX / visual review (vision inspection + current-binary smoke)

Inspected committed screenshots at 1280px and 390px (with enlarged/cropped
checks of mobile content) and ran the freshly built debug binary under Xvfb
(`1440x1000x24`) with isolated `HOME`/`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/
`XDG_CACHE_HOME`/`ZAC_STUDIO_PRESET_DIR`; navigated Connection, Diagnostics,
Crossover, Presets and PEQ. App log contained only Mesa DRI3 warnings; no
hardware/device-node access; scratch data isolated under `/tmp` and removed
afterward.

- **Original non-clone design:** pass — custom dark grid/teal identity, custom
  brand mark, not a DCP680 clone.
- **Evidence labels / UNKNOWN / unsupported:** pass — evidence vocabulary,
  per-field chips, `LIMITER_SUPPORTED=false`, pinning scope only H3 r17, r34..r36
  read-only, crossover type/slope disabled, time-alignment two INFERRED models,
  `mode: null`, proof flags false; no `LIVE` badge.
- **Local draft vs device / simulator scope:** pass — per-screen draft banners,
  staged-change review, plan zero-write callouts, truthful result/verify panels;
  explicit apply/restore confirmation boxes separate; backup path explicit;
  success badges scope-qualified ("Applied to in-memory simulator", not
  EEPROM/persisted/hardware).
- **Failure/stale/partial styling:** pass in code/tests/screenshots — danger
  panels, no success styling for partial/unknown, no automatic retry, Re-plan
  action, confirmation disabled after attempt; stale reasons explained.
- **Delete preset confirmation/danger:** pass — inline confirmation with
  `button--danger` "Confirm delete" and cancel; local-only wording.
- **Restore target availability:** pass with M5 limitation — prior-session
  preset source snapshots are labeled as requiring in-memory registry and
  fail safely; backup snapshot path works in-session.
- **PEQ chart:** pass — log frequency axis labels, dB axis, band/summed/0dB
  legend, "Not a measurement" badge, nominal-model assumptions, headroom and
  clipping not modeled caution, accessible title/desc and table summary.
- **Compare clarity:** pass — base/target reference cards, metadata warnings,
  changed/unchanged counts, per-record byte and decoded-field diffs, Bank03/
  globals equality warnings, UNKNOWN pad handling.
- **Delete/confirm/keyboard/a11y:** labels, roles, aria-live/describedby,
  focus-visible outlines, skip link, reduced-motion CSS exist; gaps are the
  global Read-only ambiguity (M2), nav focus not moved to main (L1), no
  automated axe/keyboard checks (M6), and small secondary text/touch sizes (L1).
- **Mobile 390px:** no horizontal clipping/overflow observed in captures;
  pages are very tall (4.6k–8.9k px) with small secondary tags (L1). Screenshot
  coverage gaps are M3.

### Roadmap §7 and exit-gate completeness

| §7 item | Status | Notes |
|---|---|---|
| 1 Connection (Offline Demo/simulator, identity/mode, read-only, simulated labels) | **Met visually; copy defect M1/M2** | Simulator identity/fixtures/mode unknown/proof flags correct; stale lede contradicts writes; global Read-only badge ambiguous. |
| 2 Overview H1–H10, local labels/roles, gain/mute/polarity/delay, unknown/unsupported | **Met** | Tests/runtime/API verify all 10 channels and evidence; committed screenshot doesn't show H1–H10 cards (M3). |
| 3 Mixer routing matrix/current-proposed/verified lanes/no implicit channel changes | **Met** | Local drafts, diff, unsupported rejection, no clamp. |
| 4 PEQ 31 slots/log chart/numeric controls/Q/evidence/no measured claim | **Met** | Modeled nominal curve clearly labeled; padding preserved. |
| 5 Crossover known freq only, disabled type/slope, no undocumented predicted curve | **Met** | Type/slope disabled; no fabricated response. |
| 6 Time alignment distance/raw/time calculator, farthest ref, temp/units, no silent overflow | **Met** | Out-of-policy flagged/refused, no clamp. |
| 7 Presets save/load/compare, versioned atomic portable format, preview → explicit apply/verified restore | **Partial (M5)** | Persisted local presets inspect/compare; apply from staged drafts and in-memory snapshot restore work and are tested; cross-session preset apply/restore absent and documented. |
| 8 Diagnostics raw frames/ACK-readback/logs/error details/evidence/export sanitized bundle | **Partial (M4)** | Summary/evidence/channel records exist; raw frame/log view and sanitized export missing; nav marked Scaffold. |
| 9 Offline demo interactions, no hardware, nominal filter response | **Met** | Simulator-backed; no hardware path. |
| UX: status/draft/apply/verified/unknown obvious; safe disconnect/draft behavior | **Mostly met** | Explicit states present; no transport disconnect exists in simulator-only build (defer with real transport). |
| UX: numeric/keyboard/touch/undo; explicit preview/confirmation/completion | **Met with L1 polish** | Undo/reset, diffs, typed confirmation, completion/verify; small secondary text/touch targets/focus management noted. |
| UX: accessibility readable/contrast/labels/focus | **Partial (L1/M6)** | Strong labels/contrast/focus-visible/reduced-motion; no automated a11y tests; small tags. |
| UX: narrow mobile layouts, no Bluetooth | **Met with L1** | 390px no horizontal overflow; tall pages; Bluetooth absent. |
| UX: package demo build on available desktop OS; document untested targets | **Partial (M7)** | Linux debug no-bundle build succeeds; dev `.deb` builds only via CLI override; Windows/macOS documented untested. |
| **Exit gate:** working demo app with each MVP screen | **Mostly met** | All 8 screens render; Diagnostics slice partial (M4). |
| **Exit gate:** end-to-end simulator tests | **Partial (M6)** | Backend service+simulator E2E and contract/screen tests pass; no automated real-IPC UI/fault E2E. |
| **Exit gate:** visual QA desktop/mobile, no clipping/overflow | **Partial (M3/L1)** | Current Presets-flow captures + README mocked measurements; 6 screens stale; no horizontal overflow observed; tall mobile pages. |
| **Exit gate:** safe apply path and failure UI tested | **Met at unit/backend; Partial E2E (M6)** | Extensive backend fault tests and mocked FE failure UI; no runtime fault UI injection. |
| **Exit gate:** build artifacts/demo instructions | **Partial (M7)** | `--no-bundle` debug binary + accurate README run instructions; `.deb` feasible via undocumented override; not installed smoke-tested; fixture path portability caveat. |
| **Exit gate:** independent review | **This report** | CHANGES REQUIRED (no Blocker/High). |

### Packaging / build status details

| Attempt | Command | Result |
|---|---|---|
| Debug desktop build, no bundle | `CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle` (in `apps/studio`) | **Exit 0**; binary `/tmp/zac-studio-target/debug/zac-studio` (207,844,184 bytes, ELF x86-64); frontend `beforeBuildCommand` ran `tsc --noEmit && vite build` OK. |
| Dev `.deb` build (non-mutating config override) | `CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --ci --bundles deb --config '{"bundle":{"active":true,"icon":["icons/icon.png"]}}'` | **Exit 0**; artifact `/tmp/zac-studio-target/debug/bundle/deb/ZAC Studio_0.1.0_amd64.deb` (51,868,996 bytes / 49.47 MiB). `dpkg-deb --info`: package `zac-studio` 0.1.0 amd64, Depends `libwebkit2gtk-4.1-0, libgtk-3-0`, Maintainer `zac009`, stale description from `Cargo.toml`. Contents include `/usr/bin/zac-studio` (207,845,408 bytes), `/usr/lib/ZAC Studio/gstreamer-1.0/libgsttauriasset.so`, `.desktop`, 128×128 icon. Not installed/launched from package. |
| Runtime smoke | Built debug binary under `Xvfb :97`, isolated `HOME`/`XDG_*`, no hardware | Started and rendered Connection, Diagnostics, Crossover, Presets and PEQ; screenshots captured in `/tmp` scratch; isolated `XDG_DATA_HOME` received only com.zac009.studio WebKit support files; no app errors beyond Mesa DRI3 warnings. |

## Limitations of this review

- Linux-only, offline; **no real hardware/HID/USB/UART/device-node access**;
  H1/H2 remain unauthorized and untested. Windows/macOS untested.
- Reviewer did not re-drive the full interactive capture→save→stage→plan→
  confirm→apply→verify→restore sequence through the GUI (the implementer's
  README/screenshots document a runtime smoke; this review independently ran
  the backend service/simulator tests, frontend screen tests, build, and a
  screen-render/navigation smoke). Failure states were verified through code,
  backend fault tests and mocked FE tests, not runtime fault injection (M6).
- The `.deb` artifact was inspected, not installed or executed from an
  installed location; no Windows/macOS packaging attempted.
- No syscall tracer was used; absence of hardware/network/device-node access
  rests on source/config/dependency inspection, boundary tests and observed
  runtime behavior.
- `/tmp/zac-studio-target` is a shared scratch target dir; only stale duplicate
  scratch build outputs were deleted to resolve the tmpfs quota; review
  scratch/log/crop dirs were removed after use. The `.deb` artifact remains
  under `/tmp` for inspection only and is not tracked.
- The review branch is at `89e22ae`; `a424cdb` (task-board status update) lives
  on `feat/zac-studio` and was not merged into this worktree by design.

## Suggested remediation track

1. **R1 (copy/truthfulness, M1/M2/L4):** fix Connection lede, scope the global
   read-only status badge, update stale descriptions; add FE assertions.
2. **R2 (visual QA, M3/L1):** refresh all screen screenshots from the current
   build (incl. full Overview H1–H10, Diagnostics, mobile and Presets
   plan/confirm/result/error states), label/remove historical captures, commit
   a reproducible capture/layout script; address mobile vertical bloat, tiny
   tags, touch sizes and nav focus.
3. **R3 (Diagnostics, M4):** implement raw-frame/log view + sanitized path-free
   export and tests, or record explicit owner-approved scope reduction.
4. **R4 (preset restore/apply, M5):** add explicit confirmed preset→snapshot
   import/apply path, or record owner acceptance of in-memory-only restore and
   mark unavailable prior-session options clearly.
5. **R5 (tests/a11y, M6/L3/L4):** automated real-backend/UI E2E with fault
   injection; axe/keyboard tests; backend tests for Bank03/globals and
   metadata-mismatch restore; race guard test; preset JSON strictness tests.
6. **R6 (packaging, M7):** add/documented Linux `.deb` packaging slice with
   accurate metadata/icon set, fixture bundling/relative resolution, installed
   package smoke, and untested-target notes, or owner acceptance of the
   no-bundle demo policy.
7. **Re-review:** after R1–R6 (or documented owner decisions for M4/M5/M7),
   run the same gates plus the new E2E/a11y/packaging checks; a follow-up
   `phase-3-review-r2.md` can then accept the Phase 3 offline exit gate.
