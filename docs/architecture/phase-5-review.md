# ZAC Studio — Phase 5 independent review (P5-04)

- **Reviewer role:** independent reviewer (this session), worktree
  `feat/zac-studio-p5-04`, base `8a78114`
  (`docs: complete P5-02 mobile offline UX and start Phase 5 review`).
- **Date:** 2026-12-29 (host local).
- **Scope of this review:** docs-only review; the only tracked file written
  is this document. No code, tests, configs, contracts, READMEs,
  screenshots, task board or prior docs were modified. No push.
- **Hardware/network:** none. No HID/USB/Bluetooth/UART/device-node access,
  no `/dev/hidraw*`, no pairing or scans, no network installs (`npm ci
  --offline` from the existing cache only; `node_modules`/`dist` removed
  after the gates; Rust target under `/tmp/zac-studio-target`).
- **Authority:** roadmap §9 Phase 5 exit gate
  ([zac-studio-development-roadmap.md](zac-studio-development-roadmap.md)
  §L262–§L280), P5-01
  ([phase-5-mobile-readiness.md](phase-5-mobile-readiness.md)), P5-02
  ([phase-5-mobile-ux.md](phase-5-mobile-ux.md)), P5-03
  ([phase-5-bluetooth-discovery.md](phase-5-bluetooth-discovery.md)).
  Hardware gates **H1/H2/H3 remain NOT_REQUESTED / unauthorized**.
  Prior gate: Phase 4 offline exit **PASS** (r14,
  [phase-4-review-r14.md](phase-4-review-r14.md)).

## Verdict: **PASS** — Phase 5 offline exit gate accepted

No Blocker, High or Medium finding was confirmed. The P5-02 lifecycle
invalidation is fail-closed at the Rust command boundary (the only place
a stale write could ever originate), P5-03 honestly reports "no control
protocol evidenced" and stops without an adapter, and every platform
claim is scoped to actually tested targets (offline responsive
web/simulator frontend + Linux desktop Tauri build). Eight precise
non-blocking Lows are recorded below; none widens a write path, invents
platform support, or changes the gate outcome. The Phase 5 exit gate
(roadmap §9) is therefore **accepted in its conditional offline form**:
mobile simulator/demo works on actually tested targets; real Bluetooth
integration remains gated on protocol/validation evidence that does not
currently exist; unsupported platforms are honestly reported; no store
publication is implied.

## 1. P5-02 lifecycle safety — verified (highest priority)

### 1.1 Rust generation logic and command boundary

- `lifecycle_generation: u64` lives in `ReadyState` next to `plans`
  (`apps/studio/src-tauri/src/service.rs:90-94`, init `0` at
  `service.rs:185`), guarded by the same `StudioService.inner:
  Mutex<Inner>` as every other operation. Both plan builders stamp the
  current generation into `StoredPlan.lifecycle_generation`
  (apply: `operations.rs:824`; restore: `operations.rs:1047`).
- `lifecycle_invalidate`
  (`apps/studio/src-tauri/src/operations.rs:1128-1167`) bumps the
  generation (`saturating_add(1)`, `:1135`), counts unconsumed
  older-generation plans, records a sanitized `lifecycle_invalidate`
  history entry, and performs **zero simulator reads/writes** (A1/A2
  deltas are computed and returned as `0`). It returns the stored
  structured failure when the service is not `Ready` (`ready_state`,
  `:1133`).
- `execute_plan_common` (`operations.rs:1169+`, shared by apply and
  restore — the only two execute entry points) holds the inner lock for
  the whole call (`:1177`) and, before any session/digest check, backup
  capture or write, rejects a generation mismatch with
  `stale_plan` / `lifecycle_invalidated` (`operations.rs:1268-1278`,
  error text at `error.rs:278,294-295`). Confirmation, kind, approved,
  consumed, expiry, session-identity, state-digest and predecessor
  checks all precede it and are also zero-write rejects, so check
  ordering cannot leak a write. No other code path inserts into or
  executes from `plans` (verified by grep: inserts only at
  `:826`/`:1050`; execute only via `execute_plan_common`;
  `verify_state` is read-only against a plan target, `:1765+`).
- Command boundary: `studio_lifecycle_invalidate` is the 27th command,
  registered in `lib.rs:42,75`; the request DTO uses
  `deny_unknown_fields` (`dto_ops.rs:1108`); the command layer allowlists
  reasons `hidden|pagehide|blur|disconnect` (`commands.rs:34-35,299-301`)
  and returns structured `invalid_request` otherwise (`commands.rs:293-303`).
  Capability remains `core:default` only
  (`apps/studio/src-tauri/capabilities/default.json`, unchanged in the
  window). **No** Cargo/package manifest, lockfile, Tauri config,
  capability, contract or plugin change exists in `679fc2d..8a78114`
  (verified by diff); no new `unsafe`, filesystem, network, process or
  hardware code was added (verified by diff grep).

### 1.2 Race / adversarial analysis (simulator only, no hardware)

| Scenario | Result |
|---|---|
| Plan A built → hidden invalidates → visible → execute A with correct confirmation | Rejected `stale_plan`/`lifecycle_invalidated`, zero writes. Proven at service level (`presets_ops.rs:2130-2162`, frame counts asserted unchanged across the stale attempt) and over real IPC (`ipc_commands.rs:787-848`, incl. history entries). |
| Plan A, invalidate, new plan B, execute B | Works exactly once in the new generation (`presets_ops.rs:2169-2176`; `ipc_commands.rs:840-848`). No replay of A. |
| Manual token reuse / wrong confirmation on stale plan | Still zero-write (confirmation/kind/consumed checks precede any write; consumed plans cannot re-execute). |
| In-flight execute resolving after hidden (frontend) | Token-guarded: `executeRequestRef` bump on invalidate suppresses result painting, draft clearing and backup surfacing (`ApplyFlow.tsx:98-123,188-212`; `RestoreFlow.tsx:76-101,162-183`; FE test `lifecycleInvalidation.test.tsx:208-244`). Backend note: if execute already held the lock and committed before the invalidation arrived, that single explicitly-confirmed simulator write stands, the plan is consumed, and the backup snapshot exists only in the backend registry (never surfaced). This is inherent and correctly hidden from the UI; it is not a replay. |
| In-flight plan response resolving after hidden | Ignored via `planRequestRef` (FE test `:123-149`). |
| Disconnect | Backend accepts reason `disconnect` and stale-executes fail closed; frontend has no disconnect event source in the simulator-only app (see Low L4). A rejecting/unreachable backend still clears local state (FE test `lifecycleApp.test.tsx:162-183`; `lifecycle.ts:46-51`). |
| Unknown reason / unknown fields | Structured `invalid_request` at the command layer (`ipc_commands.rs:812-821`) and DTO layer (`presets_ops.rs:2181-2189`, `deny_unknown_fields`). Generation is not bumped by a rejected-validation call (validation precedes the service call). |
| Concurrency / serialization | All plan/execute/invalidate paths serialize on the one `Mutex<Inner>`; Tauri commands are synchronous, so no inter-command race exists between generation check and writes. `saturating_add` makes overflow practically unreachable (2⁶⁴ events); at saturation further invalidations would be no-ops, so overshoot cannot resurrect a plan (mismatch stays mismatch for any older plan). |
| Restore backup leakage | Guarded with the execute response (above). `useBackupForNewRestore` is only reachable from a painted, token-current result. |
| Visibility while already hidden / duplicate events | Duplicate bumps are harmless (monotonic generation; plans stay stale) but noisy — see Low L3. |

### 1.3 Frontend wiring

- `src/lifecycle.ts:38-88`: `visibilitychange`→hidden / `pagehide` /
  blur-while-hidden invalidate; visible/`focus` after an invalidation
  resumes exactly once (`invalidatedRef`). Listeners are removed on
  unmount (`:81-86`). Blur while visible does **not** invalidate
  (tested, `lifecycleInvalidation.test.tsx:182-206`).
- `App.tsx:57-69` shows a `role="status"` notice and reloads connection
  (read-only) on resume; nothing is replayed. Resume reloads the
  connection summary only — the active screen's read data is not
  auto-refreshed (Low L5).
- `ApplyFlow`/`RestoreFlow` add their own listeners, fully reset plan +
  execute state and clear typed confirmations on invalidate
  (`ApplyFlow.tsx:98-123`; `RestoreFlow.tsx:76-101`), and unmount cleanup
  bumps both tokens (`ApplyFlow.tsx:87-93`; `RestoreFlow.tsx:65-71`).
- Optional-client caveat (documented in `phase-5-mobile-ux.md:98-100`
  and `client.ts:69-76`): with a mock client lacking
  `lifecycleInvalidate`, local clearing/token-guarding still applies but
  the backend generation is not bumped. The shipped
  `tauriStudioClient` always provides it (`client.ts:143-146`), so this
  is not a bypass in the real app.

## 2. Mobile UX / demo honesty — verified

- CSS (`styles.css`): `viewport-fit=cover` (`index.html`), safe-area
  `max()` padding on header/main/sidebar, `100dvh` after `100vh`
  (`styles.css:49,161`), `max-width:100%` guards at ≤560px, 44px label
  rows (`.checkbox-label`, `.stage-channel-label`,
  `.disabled-field-grid .field-label`), sticky routing-matrix first
  column + `.table-scroll-hint`, chart pan (`overflow-x:auto`,
  SVG `min-width:520px`) at ≤560px, `prefers-reduced-motion` preserved
  (`styles.css:529-536`). Desktop defaults are unchanged: section-jump
  and scroll hints are `display:none` outside ≤560px; Overview detail
  starts expanded at ≥861px (`OverviewScreen.tsx:492-494`).
- Disclosure is keyboard-operable with `aria-expanded`/`aria-controls`
  and a real `hidden` body (`OverviewScreen.tsx:524-533,549`; tested
  with keyboard toggle at 390px and expanded-at-1280 at desktop width,
  `responsiveLayout.test.tsx:28-66`). SectionJump renders labelled
  anchor nav (`SectionJump.tsx`, tested `:68-87`).
- Evidence honesty: the P5-02 note and screenshots README label the
  refreshed captures "narrow-desktop-window (390 CSS px), not phone
  captures" and state no Android/iOS build exists. I re-measured all
  54 PNGs: every width is 1280 or 390, and every row of the screenshots
  inventory table matches the actual pixel dimensions exactly
  (machine-checked, 54/54). Headline figures reproduce: mobile
  Overview 390×6700 (was 24100), mobile Diagnostics 390×5950 (was
  8300). I visually inspected the refreshed mobile Overview capture:
  collapsed channel cards with Show-detail toggles render coherently.
- Residual width gap: 320/360px have **no visual captures and no
  width-specific test** — only the 320px CSS floor and structural CSS
  assertions exist. The evidence note discloses this
  (`phase-5-mobile-ux.md:89-102`), but the Studio README one-liner
  overstates it ("structural checks at 320/360/390px") — Low L2.
- No Android/iOS/Bluetooth claim exists in UI copy, READMEs or docs
  (grep-verified); the only "phone" hits are the pre-existing
  uncalibrated phone-microphone analysis flag. Axe remains 0 (below).

## 3. P5-03 Bluetooth discovery — verified

- Verdict logic is sound and honestly bounded: "none found / none
  evidenced" is explicitly *not* proof of absence (§3 absence
  discipline, §6 stop condition). No fabricated ATS2825 specification
  is asserted; snippet-sourced profile lists are disclosed as
  **not relied upon** because direct fetches failed. The fitted-part
  identity is correctly left `UNKNOWN` per the pinned rubric
  (`bt-autoswitch-evidence-rubric.md` A1, spot-checked).
- Internal citations spot-checked against source and all correct:
  `"dsp play"` at roadmap:273 / ADR-0005:37-38; `BLE=`/`SPP=` RAM strings
  and unreachable-builder analysis in `bt-autoswitch-catalogue-b.md`
  (CB-G10/G13/G19); STM32 no-BT-stack at `preset-analysis.md` §6.5;
  transport design rule `crates/zac009-transport/src/lib.rs:4-6`; CLI
  `--transport bluetooth` rejection `crates/zac009-cli/src/args.rs:452`
  + test `tests/cli.rs:161`; diagnostics string `messages.rs:32`;
  Auto-TA `bluetooth_path` latency flag `acoustic.rs:315`; evidence.rs
  naming warning `:702-705`. All 18 local markdown links resolve.
- P5-01/P5-03 consistency: P5-03 §2.2 explicitly corrects P5-01 §4.1's
  incomplete inventory (internal `BLE=`/`SPP=` strings) while upholding
  its conclusion — the right shape of correction, and P5-01 was not
  silently edited afterwards (only its own citation-correction commits).
- No Bluetooth/hardware code or claim was added anywhere in the window
  (grep over Rust/TS: only pre-existing refusal/diagnostic strings).
  §5 passive plan is future-gate-only, forbids connect/pair/GATT/SDP,
  and contains an explicit stop condition; **H3 = NOT_REQUESTED, not
  executed**. Residual: the §3 public-fetch log (P1–P6) is a dated
  record that this offline review did not re-fetch; no verdict depends
  on re-fetching it, since every fetch failure is disclosed in-doc.

## 4. Gates reproduced independently (this session)

| Gate | Command | Result |
|---|---|---|
| Frontend install | `npm ci --offline` (apps/studio) | exit 0, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` | **21 files / 198 tests passed** (186 pre-existing + 12 new lifecycle/responsive) |
| Axe | accessibility suite via project vitest config | **1 file / 2 tests passed**, 0 violations (note: invoking vitest from the repo root without the project config fails with `window is not defined` — a config-discovery artifact of the invocation, not a product defect; the supported `npm test` path passes) |
| Frontend build | `npm run build` | exit 0; only the pre-existing >500 kB chunk warning (`dist` removed) |
| Studio Rust fmt/clippy | `cargo fmt --all -- --check`; clippy `-D warnings` (workspace + studio) | clean |
| Studio Rust tests | `cargo test --manifest-path apps/studio/src-tauri/Cargo.toml --offline` | **99 passed**, 0 failed (10 binaries) |
| Workspace Rust tests | `cargo test --workspace --offline` | **354 passed**, 0 failed (54 result lines) |
| Root offline CI fixtures | `python3 scripts/check_fixtures.py` | `OK: 73 fixtures, 6 metadata, 26 protocol entries` |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 tests, `OK (skipped=7)`** |
| Diff whitespace | `git diff --check` | clean |
| Toolchain truth (P5-01 spot-check) | `rustup target list --installed`, `which`, env/`ls` probes | Only `x86_64-unknown-linux-gnu` + `x86_64-pc-windows-gnu`; no `sdkmanager`/`adb`/`gradle`/Xcode/`swift`; `ANDROID_HOME`/`JAVA_HOME` unset; no `gen/android`/`gen/apple` — P5-01 §2 reproduced |

Scope/security: no dependency, lockfile, plugin, capability, contract,
config or generated-artifact change in `679fc2d..8a78114`; screenshots
54-file inventory matches disk exactly; `node_modules`/`dist`/`.scratch`
cleaned before commit.

## 5. Findings (all non-blocking Lows)

- **L1 — Task board cites a non-ancestor commit hash.**
  `task-board.md` P5-02 row cites `` `b7af4b1`/`ba2add3`/`e02bbd0` ``;
  `ba2add3` is the parallel-branch duplicate of the narrow-viewport
  commit and is **not** an ancestor of `8a78114` (the ancestor is
  `ba34a97`, tree-identical for that commit). Fix: cite `ba34a97`.
  (Review-only scope: not edited here.)
- **L2 — README overstates 320/360px test coverage.**
  `apps/studio/README.md` P5-02 note claims "Vitest/jsdom structural
  checks at 320/360/390px", but `responsiveLayout.test.tsx` exercises
  only 390px and 1280px plus CSS-substring assertions; there is no
  320/360px test or capture (the evidence note discloses this
  correctly). Fix: reword to 390px checks + 320px CSS floor, captures
  pending.
- **L3 — Duplicate backend invalidations per hidden event.**
  App (`lifecycle.ts` via `App.tsx`), `ApplyFlow` and `RestoreFlow`
  each call `studio_lifecycle_invalidate` for the same event, and the
  flows always send reason `hidden` even for `pagehide`/`blur`. Effect
  is fail-closed noise (multiple generation bumps and history entries;
  `invalidatedPending` recounts the same plans). Fix (optional):
  single-owner invalidation, or dedupe in `lifecycle.ts`.
- **L4 — `disconnect` reason has no frontend producer.**
  The backend accepts `disconnect` (`commands.rs:35`) and docs phrase
  the feature as "suspend/hidden/disconnect", but no frontend event
  ever sends it (the simulator app has no disconnectable transport;
  the FE "disconnect" test simulates a rejecting backend). Fix:
  phrase as backend vocabulary ready for a future transport, or wire
  it when a real transport exists.
- **L5 — Resume reloads connection only.** After visible/`focus`,
  `App` reloads the connection summary; the active screen's read data
  (e.g. Overview) is not auto-refreshed and the lifecycle notice is
  never cleared. Read-only staleness only — no write risk. Fix
  (optional): remount/refresh the active screen on resume.
- **L6 — Disclosure default is mount-time only.**
  `OverviewScreen` chooses expanded/collapsed from
  `window.innerWidth` at mount; crossing 861px afterwards (rotation/
  resize) does not re-evaluate. Users can toggle manually. Optional
  improvement, not a defect at tested widths.
- **L7 — `.section-jump` desktop hiding relies on source order.**
  The pre-existing `.section-jump{display:flex}` (`styles.css:2513`)
  is overridden by the later P5-02 `display:none` (`styles.css:2573`),
  re-enabled at ≤560px. Correct today, fragile to future edits.
  Optional: scope the base rule to the new component class.
- **L8 — P5-03 public-web log not re-fetched in this review.**
  §3 fetch outcomes (200/404/denied) are accepted as the dated record;
  failures are disclosed in-doc and no conclusion depends on them.
  No action needed unless the owner wants a live re-check.

## 6. Exit-gate statement

Roadmap §9 exit gate — *"mobile simulator/demo works on actually
tested targets; real Bluetooth integration only when protocol and
validation gates pass; report unsupported platforms/profile
restrictions honestly; no store publication by default"* — is **met**
for Phase 5 in its conditional offline form. Tested targets are the
offline responsive web/simulator frontend (Vitest/jsdom, 390px
narrow-window captures) and the Linux desktop Tauri build; Android/iOS
native builds remain blocked on absent toolchains and are not claimed;
Bluetooth control remains blocked on absent protocol evidence (H3
NOT_REQUESTED) with a passive-only future plan and explicit stop
condition; no nonfunctional adapter was built. **Phase 5 offline exit
gate: PASS.** Next step is the owner's choice recorded in P5-03 §6
(park Bluetooth / approve the §5 passive scan / gather offline board
identity evidence); no Phase 6 item depends on resolving it first.
