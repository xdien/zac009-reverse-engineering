# Q1 Independent Review — Full Qt/QML Workbench + AppImage RC (Q1-06)

**Reviewer:** independent (this document)  
**Date:** 2026-12-30  
**Worktree / branch:** `/home/xdien/workspaces/zac-studio-worktrees/qt-qml`, `feature/qt-qml-frontend`  
**Base commit reviewed:** `9f49142` — *build(qt): package Q1 AppImage RC and add release/parity/manuals (Q1-05)*  
**Task reviewed against:** `.scratch/Q1-task.md` (§3–§10, gates §8/§9)  
**Modus:** read-only source review + independently re-run gates + artifact extraction/run. No `/dev/hidraw*` or device was opened; no hardware interaction of any kind. The only files written by this review are this report and the Q1-06 task-board row.

Developer claims were **not** trusted: every gate below was re-run by the reviewer, and every source claim in §2 was traced in code.

---

## 1. Verdict

```
Q1 implementation: FAIL  (functional, safe read-only RC; two High integrity defects + one High docs defect below)
Graph/channel integrity audit: PASS (see §3)
GATE-Q1-OFFLINE: FAIL  (per task §8: PASS requires no Blocker/High/Medium; 2 High + 4 Medium open)
GATE-Q1-OWNER: PENDING_OWNER  (never PASS by reviewer; owner checklist §8)
H1 real device: owner-confirmed earlier Q0 discovery/connection/firmware MLPH-EV1.03; Q1 full 15-block export PENDING_OWNER (0/15 captured)
H2 physical writes: NOT_REQUESTED
Feature parity: rows accurate, headline count wrong — actual 16 IMPLEMENTED / 6 PARTIAL / 5 EVIDENCE_BLOCKED / 3 NOT_IMPLEMENTED (30 rows)
AppImage: /home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage, 34740728 bytes,
          SHA-256 d9ce6f178fb742e170ceca89fb4b911d68ba3d9cbbb0c6cd025337983dd6be95
Branch & commit: feature/qt-qml-frontend @ 9f49142 (+ this review commit)
Tests & independent review: Rust 400 passed / 0 failed (60 suites, reviewer re-run);
  Python 308 OK skipped=7 (reviewer re-run); QtTest 34/34 both host Qt 6.10.2 and clean
  bookworm Qt 6.4.2 container rebuild (reviewer re-run); fmt/clippy/diff-check clean;
  Tauri diff vs 492e9ac empty. Findings: 2 High (code), 1 High (docs), 4 Medium, 10 Low.
Known limitations: nominal-model curves only (Fs 48 kHz assumed, crossover family/order/slope
  unknown); TA raw provisional/inferred; live capture NOT_IMPLEMENTED; no Wayland plugin bundled;
  normal GPU renderer NOT_RUN. See §7.
Next owner action: fix High/Medium below (or explicitly accept them), rebuild, then GATE-Q1-OWNER
  checklist in docs/q1-gentoo-acceptance.md. Keep Q0.1.0 AppImage as rollback. H2 needs separate authorization.
```

### Why FAIL and not PASS

Task §8 is unconditional: *"PASS only if … independent review finds no unresolved blocking flaw"* and brief instruction for this review: *if PASS, no Blocker/High/Medium*. There are two High code defects (generation guard dropped on the production Qt path; Q1 snapshot mutated in place at unchanged generation), three Medium defects that are reachable in shipped code paths, one Medium preset path-validation gap, and one High documentation defect (parity headline count). None of these is a hardware-safety bypass — the read-only guarantee itself holds (see §4) — but the documented generation/draft invariants are not enforced end-to-end, and the parity summary numbers in three documents are arithmetically wrong. Per §8 that is FAIL (remediable; no evidence was found that the workbench is unusable or that any hardware write is possible).

---

## 2. Findings (severity-ranked; exact file/line/repro/minimal fix)

Line numbers are at `9f49142`. Severity follows the Q0-review convention (Blocker > High > Medium > Low).

### High-1 — Expected-generation guard is dropped on the production QML→C++→Rust path; stale edits can land on the new draft

- `crates/zac009-qtbridge/src/q1.rs:1146-1160` — `check_generation` only checks *if the argument is present*; absent ⇒ pass.
- `apps/studio-qt/src/backend.cpp:598-659` — `setPeqBand`, `setOutput`, `setDelayRawProvisional`, `setCrossover`, `setRoutingLane` accept `expectedGeneration` but **never put it in the JSON args**; it is only passed to `q1Command`.
- `apps/studio-qt/src/backend.cpp:557-578` — `Backend::q1Command` stores it in `m_q1OutstandingGen` and never injects it into the request.
- `apps/studio-qt/src/backend.cpp:669-682` — `onQ1WorkerResult` receives `expectedGeneration` and never compares it (only request id), despite the header contract at `backend.h:12-22` ("A result whose request id OR generation no longer matches is discarded untouched").
- QML *does* pass `backend.q1Generation` (`Main.qml:138-141` and every editor call site), so the value reaches C++ and dies there.
- The QtTest that should prove this instead codifies the weakness: `apps/studio-qt/tests/test_backend.cpp:779-793` (`q1NoStaleOverloadAfterReconnect`) accepts **either** refusal **or** silent application (`applied but coherent; generation doc'd in Rust`).

**Repro reasoning:** connect → snapshot gen₁ → user queues an edit → reconnect (gen₂, new draft) → the in-flight/queued stale edit executes against the gen₂ draft with no `E_STALE_GENERATION`. The user can unknowingly edit a different device's/fixture's draft. Impact is draft-only (no hardware write is reachable — see §4), but it breaks the fail-closed stale-action invariant the Q1 docs and header claim.

**Minimal fix:** inject `expected_generation` into args for mutating commands in `Backend::q1Command` (when ≠ 0); compare-and-drop in `onQ1WorkerResult`; make Rust `check_generation` mandatory for mutating commands; tighten the QtTest to require refusal.

### High-2 — Q1 "immutable" snapshot is mutated in place by a Q0 refresh, at unchanged generation

- `crates/zac009-qtbridge/src/lib.rs:609-634` — `snapshot_json_inner` re-reads the device on every Q0 snapshot/diagnostics/channel-response call and calls `sync_from_channels`.
- `crates/zac009-qtbridge/src/q1.rs:555-579` — `sync_from_channels` executes `snap.bank04 = raws.to_vec()` (line 565), mutating the snapshot that `take_snapshot` froze.
- Generation is **not** bumped by this refresh (bumps occur only on connect/fail/disconnect/export/take_snapshot), and `draft.source_generation` still equals it.

**Repro reasoning:** take Q1 snapshot → make draft edits (dirty > 0) → any Q0 `snapshot()` (e.g. opening Diagnostics, `requestSnapshot`) re-reads the device → snapshot bytes silently change under the draft → dirty count recomputed against the *new* snapshot (`q1.rs:605-625`) can shrink or vanish, and snapshot response traces repaint with no generation change. This defeats the simultaneity/coherence claim at `q1.rs:12-16`.

**Minimal fix:** delete the `snap.bank04 = …` assignment so the snapshot taken by `take_snapshot` stays frozen; or, if refresh-sync is genuinely intended, bump the generation and invalidate/rebase the draft explicitly.

### High-3 (docs) — Parity headline count is arithmetically wrong in three documents

- `docs/architecture/q1-04-parity.md:75-77` claims *"20 IMPLEMENTED, 5 PARTIAL (rows 7, 11, 16, 17, 18, 24 …), 8 EVIDENCE_BLOCKED rows, 3 NOT_IMPLEMENTED rows"* (= 36). The same sentence lists **6** PARTIAL rows while saying "5".
- Reviewer recount of rows 1–30 (`q1-04-parity.md:31-60`, status column): **16 IMPLEMENTED / 6 PARTIAL (7, 11, 16, 17, 18, 24) / 5 EVIDENCE_BLOCKED (9, 25, 26, 27, 30) / 3 NOT_IMPLEMENTED (21, 28, 29) = 30**. No row accounting yields 20 IMPLEMENTED; the "8 blocked" apparently counts sub-items (rows 7/11/18) without saying so.
- Propagated verbatim to `docs/q1-handoff-report.md:28` and `docs/architecture/task-board.md:127` (Q1-04 row).
- The per-row statuses and evidence links themselves are accurate (spot-checked by reviewer; see §6). Only the summary arithmetic is wrong.

**Minimal fix:** correct all three summaries to 16/6/5/3 (or define sub-item counting explicitly and show the derivation). Note the brief for this review itself repeated the wrong 20/5/8/3 figure — treat this section as authoritative.

### Medium-1 — `preset_compare` live path skips preset-ID validation (path traversal into an out-of-store read)

- `crates/zac009-qtbridge/src/q1.rs:3840-3863` — the checked `_get_unused` closure validates `is_safe_id`, but it is **dead code** (`#[allow(unused_variables)]`).
- `crates/zac009-qtbridge/src/q1.rs:3865-3874` — the live `load_raw` closure joins `root.join(format!("{id}.json"))` with **no validation**. `preset_id_a = "../../x"` reads `<outside>.json`.
- Impact is bounded (full record validation + expected-id match still apply, so this is an out-of-store read/oracle, not draft injection), but it bypasses the ID policy enforced everywhere else (`q1.rs:134-140`).

**Minimal fix:** call `is_safe_id` in `load_raw` (and delete the dead closure).

### Medium-2 — C++ file IO bypasses all Rust path validation

- `apps/studio-qt/src/backend.cpp:389-397` — `saveTextToFile` truncates/writes any path, follows symlinks, no checks.
- `apps/studio-qt/src/backend.cpp:399-407` — `readTextFile` reads any path into QML JS.
- Both are `Q_INVOKABLE` (`backend.h:154-155`). All current QML call sites pass FileDialog-chosen paths (`Main.qml:2511,2522,2533,3001,3172`), so practical risk today is low — but any future/compromised QML can overwrite arbitrary user-writable files or read arbitrary files, completely bypassing the careful `validate_export_path` (`q1.rs:402-433`) that the Rust export/import commands enforce.

**Minimal fix:** route save/export through Rust commands with `validate_export_path`, or add equivalent absolute-path + symlink + regular-file checks in C++.

### Medium-3 — Absent HPF/LPF are plotted as flat 0 dB traces (null-fill in the trace, mitigated by caption)

- `crates/zac009-analysis/src/response.rs:295-302` — `hpf_db`/`lpf_db` are zero-filled when the cutoff is unknown, and emitted identically to a true flat response (`crates/zac009-qtbridge/src/response.rs:129-134`).
- `apps/studio-qt/qml/Main.qml:1525-1528` — QML strokes `hpf_db`/`lpf_db` whenever the toggles are on, without checking `hpf_present`/`lpf_present`.
- The caption does say "PARTIAL: unknown crossover components excluded" (`Main.qml:897-900`), which mitigates, but a flat green/purple line at 0 dB still reads as "filter present, fully open" — exactly the confusion the no-null-fill rule exists to prevent. (Contrast: the *combined* trace and the model metadata handle exclusion correctly; markers already null-skip at `Main.qml:1534-1552`.)

**Minimal fix:** stroke HPF/LPF only when present (use the existing `hpf_present`/`lpf_present` flags).

### Medium-4 — Manual claims a dirty-draft discard warning that does not exist

- `docs/q1-user-manual.md:133-134` — *"Disconnecting, closing, or switching source never writes anything and warns before discarding a dirty draft."*
- Reviewer grep: no confirm/warn dialog exists in QML or backend for disconnect/close/switch; only a dirty label (`Main.qml:385-390`). The "never writes" half is true (see §4); the "warns before discarding" half is not implemented.

**Minimal fix:** either implement a discard confirmation, or correct the manual to say the draft is discarded with only the dirty indicator shown.

### Medium-5 — Task-board header and hardware-gate section contradict the recorded Q0/Q1 state

- `docs/architecture/task-board.md:3-5` — still `Updated: 2026-12-28`, `Branch: feat/zac-studio (from origin/main d61eac2)`.
- `docs/architecture/task-board.md:142` — hardware gates still say **H1: NOT_REQUESTED**, contradicting the Q0-06 owner PASS row (`task-board.md:118`, `docs/q0-owner-acceptance.md`: owner confirmed discovery/connection/firmware `MLPH-EV1.03`) and the Q1 state (H1 tooling ready, full export PENDING_OWNER). Row 116 also retains a stale "GATE-Q0-OWNER PENDING_OWNER" beside row 118's PASS.
- The Q0 PASS itself is preserved correctly elsewhere (rows 116/118); this is a stale-header/section defect, not a loss of Q0 evidence.

**Minimal fix:** update header date/branch and the hardware-gates section (H1: Q0 owner-confirmed connection/firmware; Q1 15-block export PENDING_OWNER; H2 NOT_REQUESTED).

### Medium-6 — `apps/studio-qt/README.md` AppImage/UI section is stale Q0-only

- `apps/studio-qt/README.md:169` — *"Diagnostics nav (future features labelled `Q1 — not implemented`)"* contradicts the six shipped Q1 workspaces.
- `apps/studio-qt/README.md:176-188` — AppImage section documents only the Q0 artifact (name/hash/path); no Q1 RC, hash, or `dist-q1` build. The Q1-05 commit did not touch this file (the handoff at `docs/q1-handoff-report.md:84` claims only a root-README pointer).

**Minimal fix:** add a Q1 section (artifact name/hash/size, `dist-q1`, six-workspace description) or replace the stale text.

### Low findings (non-blocking; listed for the fix pass)

| # | Location | Issue | Minimal fix |
|---|---|---|---|
| L1 | `crates/zac009-qtbridge/src/response.rs:55-59` | PEQ decode failure ⇒ `Err(_) => Vec::new()` ⇒ empty cascade ⇒ flat 0 dB PEQ trace with no exclusion note. Practically unreachable for well-formed 296 B blocks (core decode fails only on length/evidence-table errors), but if reached it invents a flat EQ. | On decode error return the explicit `model_status:"unavailable"` object (pattern at `response.rs:144-154`), or add a `peq_response: excluded (decode failed)` component. |
| L2 | `apps/studio-qt/src/backend.cpp:741-747` | `publishQ1State` has duplicate conditions; a gen-0 document always overwrites current state; the first branch is subsumed by the second. Combined with High-1, C++ stale-state protection is weaker than `backend.h:18-22` claims. | Fold into one `gen < m_q1Generation ⇒ drop` check including gen 0 once state is non-empty. |
| L3 | `crates/zac009-qtbridge/zac_q0_bridge.h` vs `src/zac_q0_bridge.h` | Duplicated headers have diverged (root copy carries inline Q1 declarations at `:87-94`; `src/` copy appends them differently). Builds work because CMake includes the crate root, but the `src/` copies are a maintenance trap. Recurrence of Q0-review Low L8(c). | Delete `src/*.h` duplicates or generate both from one source. |
| L4 | `apps/studio-qt/src/backend.cpp:162-165`, `389-407` | Destructor `m_thread->wait()` can hang window close while a hidraw read is in flight (bounded by transport timeout, so transient); `saveTextToFile`/`readTextFile` run synchronously on the GUI thread. Acceptable for a desktop RC. | Note only; consider async close/timeout later. |
| L5 | `docs/architecture/q1-01-audit-response.md:193` | "both header copies identical" is now false (see L3); declarations are functionally equal. | Correct the sentence. |
| L6 | `docs/architecture/q1-05-release-report.md:29-30,90` | "cargo 1.101.0 / rust:1.88-bookworm" is historical narrative, not a repo pin: `rust-toolchain.toml` says only `channel="stable"`; host cargo here is 1.100.1. Reproduce commands are therefore not bit-reproducible as pinned. | Pin `channel`/`components` in `rust-toolchain.toml` or state the image digest. (Reviewer container rebuild used cargo 1.101.0 and Qt 6.4.2 as claimed — see §5.) |
| L7 | `docs/architecture/q1-05-release-report.md:170-171` | "(1280×720 and 1920×1080, all six workspaces + H6 + disconnected + mock-real)" overstates: disconnected, real-mock and tuning-h6 exist **only at 1280×720** in both screenshot dirs (`q1-03-ui.md:290-296` states this correctly). | Qualify the sentence. |
| L8 | `docs/architecture/q1-03-ui.md:183` vs `:225`; `:201` | §6 "SpinBoxes do not react to wheel…" is stale after §8 replaced all SpinBoxes with StepField. "Q0's 12 cases" — Q0 review recorded 10 (`q0-review.md:128`); 12 = pre-Q1-03 count including Q1-01's 2 additions. | Update §6 text and the case-count provenance. |
| L9 | `apps/studio-qt/qml/Main.qml:918-925` (manual `docs/q1-user-manual.md:66`) | Zoom glyphs swapped vs effect: "Zoom −" narrows the range (zooms in), "Zoom +" widens it; accessible names follow the glyph, not the effect. Visible in both tuning screenshots. | Swap glyphs or labels to match effect. |
| L10 | Package cosmetic (extracted artifact) | AppRun header comment still says `(Qt/QML, Q0)` and references the Q0 filename (logic correct); no Wayland platform plugin bundled (xcb/offscreen/minimal only — Wayland hosts depend on XWayland; consistent with Wayland = NOT_RUN if documented); minor text clipping at default 1280×720 in packaged screenshot (Reset-view button, timestamp, verified-window line — content scrollable/present). | Update AppRun comment; document Wayland/XWayland expectation; consider the clipping in the same fix pass as L9. |

No Blocker findings: no hardware-write path, no silent simulator fallback, no invented crossover cutoff, and no measured-acoustic claim was found anywhere.

---

## 3. Graph / channel integrity audit — PASS

Independent of the developer's Q1-01 audit (`docs/architecture/q1-01-audit-response.md`), the reviewer re-derived the fixture facts directly from raw bytes:

**Fixture:** `python-zac009/export-01/bank-04.bin` — 2960 bytes, SHA-256 `f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72`, **exactly** the hash recorded in `fixtures/manifest.json:175`. Ten 296-byte channel blocks; every block hash is distinct:

```
H1  sha256=2c590c298830…  H6  sha256=5fb9ad523f33…
H2  sha256=2f669f6b698e…  H7  sha256=45c33c3b872d…
H3  sha256=dc33441bc3e8…  H8  sha256=a1ae223bcd52…
H4  sha256=de102f94ccee…  H9  sha256=0dc2217247a0…
H5  sha256=4346213e0bd4…  H10 sha256=cee5d203fec9…
```

**Known raw words (independent decode, `struct.unpack_from` on r31@248 / r32@256):**

```
H1  r31[:8]=(0, 600, 0, 1537, 20, 256, 16000, 256)   r32 freq words=(20, 256, 16000, 256)
H6  r31[:8]=(0, 600, 0, 1536, 1000, 256, 16000, 256) r32 freq words=(1000, 256, 16000, 256)
H9  r31[:8]=(1, 600, 0, 1536, 20, 256, 100, 256)     r32 freq words=(20, 256, 100, 256)
H10 r31[:8]=(0, 600, 0, 1536, 20, 256, 100, 256)     r32 freq words=(20, 256, 100, 256)
```

**Conclusions (confirming and sharpening Q1-01):**

1. **H9 ≡ H10 for PEQ and crossover words, by data — not by bug.** Bytes `[0:248]` (PEQ r0–r30) are identical between H9 and H10; the decoded HPF/LPF frequency words are identical (20 / 100). The blocks differ elsewhere (`[248:256]` first word 1 vs 0 — the enable byte — and the r34/r35 tail), so full-block hashes differ, as they must. Any plot showing only PEQ+HPF/LPF magnitude therefore legitimately coincides for H9/H10 on this fixture. The owner's Q0 observation ("very similar graphs") is explained by fixture data equality plus all-zero gains, **not** by a shared/stale series — provided the Q1 path is used (Q0 plotted a QML-computed PEQ-only curve; Q1 plots the Rust nominal combined model — see below).
2. **H6 is genuinely distinct** (different r32 HPF word 1000 vs 20, different PEQ bytes, different block hash) and distinct from H1/H9/H10. H1/H6/H9/H10 are four pairwise-distinct PEQ/crossover signatures.
3. **Mapping has a single conversion point.** `ChannelId` (`crates/zac009-core/src/channel.rs:41-50,95-97`): public number 1..=10, `block_index = number−1`; `parse` rejects H0/H11/signed/non-ASCII (`channel.rs:62-85`). All bridge/QML paths funnel through it (`q1.rs:258-285` accepts `Hn`, 1-based number, or 0-based index +1; state builders use `ChannelId::new(idx+1)`). No second hand-rolled mapping was found. Record layout inside a block (PEQ r0–r30 @ 8 B stride, r31@248, r32@256, r33@264, tail r34–r36@272..296, `q1.rs:628-687`) matches the core codecs.
4. **H1 export block list is the verified list, not an inferred one.** `verified_export_blocks()` (`export01.rs:40-72`) = group 0x03 ×5 @ 288 B, base `0x20000806` + group 0x04 ×10 @ 296 B, base `0x20000DA6` — byte-for-byte the Python `BANKS`/manifest list (anchors `536872966`/`536874406`, last block `0x2000180E`). First failure stops the sweep; later blocks are explicit `not_attempted` with `sha256:null, hex:null`; nothing is synthesised (`export01.rs:157-212`); disconnected export is `invalid` with all blocks `not_attempted` (`lib.rs:549-587`).
5. **No H9 cutoff is invented.** There is no channel-specific special-casing anywhere (grep-verified). A decoded 0 Hz cutoff word → `None` → excluded with an explicit `excluded_components` entry, never modelled (`response.rs:46-54,78-80`; `analysis/response.rs:332-339`). H9/H10 "Sub/Center" are owner-observed labels only, qualified as such in UI and docs.
6. **Response math (nominal model) is evidence-honest:** RBJ peaking biquad, octave→Q `Q=sqrt(2^N)/(2^N−1)` with `N=raw·0.01+0.05` (never read as direct Q); sample rate forced to an explicitly-flagged assumed 48 kHz (`assumed_48000_not_verified`, shown in QML caption); crossover = labelled nominal Butterworth-2 magnitude from decoded cutoffs only, family/order/slope named UNKNOWN; gain applied to combined only when decoded; polarity/delay never applied to magnitude (golden-tested); `measured:false` hardcoded; QML refuses to plot anything whose `model_status != "nominal_unmeasured"` and captions "NOMINAL MODEL (Rust) — NOT MEASURED" plus PARTIAL status. The one labelling defect is Medium-3 (absent HPF/LPF stroked as flat traces) and Low L1 (PEQ decode-failure flattening).
7. **Deterministic distinct-channel tests exist** and pass in the reviewer's run: `q1_audit.rs:96` (tracked fixture vs known raw words), `:225` (distinct synthetic channels switch without stale/off-by-one), `:638` (export/response paths send only queries — zero A1), plus response goldens in `analysis/response.rs:530-756` (unity, octave-BW-not-Q, nominal crossover, polarity/delay magnitude-neutrality, invalid/boundary fail-closed).

**Graph/channel integrity audit verdict: PASS** — with Medium-3/Low-L1 as presentation defects on top of a correct model, and High-1/High-2 as draft-coherence defects (they affect which *draft* a stale edit lands in, not the correctness of the snapshot→graph derivation for the selected channel).

---

## 4. Safety regression verdict — PASS (read-only guarantee holds)

Traced adversarially over every C ABI export. No hardware-write bypass exists:

- **No write symbol is exported.** Q0: `zac_q0_init/free/list_devices/connect_json/disconnect/snapshot/channel_response_json/export_h1_json` (`lib.rs:1356-1564`), `zac_q1_export_h1_json` (`lib.rs:1540-1554`); Q1: `zac_q1_command_json/state_json` (`q1.rs:4203-4228`). There is no apply/flash/reset/write export to call.
- **All sessions are `WritePolicy::ReadOnly`** (real `lib.rs:1081-1083`, simulator `lib.rs:1180-1183`, test seams `:1598-1601,1750-1753`); core independently refuses plan/apply under ReadOnly (`session.rs:918-931,1387`) — defence in depth below the bridge.
- **The Q1 dispatcher refuses 14 physical-commit names** (`apply_to_device`, restore, write, …) with `E_H2_NOT_REQUESTED` (`q1.rs:3911-3926,4054-4061`); everything else unknown gets `E_UNKNOWN_COMMAND` (`q1.rs:4062-4068`). Case/whitespace variants fall into the unknown bucket and still fail closed. Capabilities hardcode `real_apply_blocked:true` (`q1.rs:980-985`). The only `apply` name reachable from QML is `requestBlockedApply()` → asks Rust to refuse (`backend.cpp:591-596`).
- **REAL mode has no simulator fallback.** REAL connect is firmware-gated to exact `MLPH-EV1.03` and closes otherwise (`lib.rs:1097-1110`); failure paths return error snapshots, never simulator data (`lib.rs:1039-1075`, `q1.rs:4122-4128`). The user must explicitly choose Simulator vs Real; nothing auto-connects (`main.cpp:3-7`).
- **Zero-A1 recording tests pass in the reviewer's run:** `q1_service.rs:267` `forbidden_write_commands_always_refused_without_frames` (every forbidden name refused, zero frames sent), `:1397` `real_mode_mock_draft_preview_only_and_no_fallback` + `assert_zero_a1` (`:75-87`), `q1_audit.rs:638` `export_and_response_paths_send_only_queries`, `bridge_offline.rs:147` (all-frames-are-A2 `assert_all_queries`), and Qt `:237` `noWriteSlotExposed` (meta-object allow-list: only `requestBlockedApply` may contain "apply"; no "write"/"send" slots) + `:748` `q1ForbiddenApplyBlockedInRust`. Direct-API and malicious/stale-UI write attempts are covered at the Rust layer; the Qt layer's weaker generation handling (High-1) cannot reach a write because none exists.
- **Draft/snapshot separation (core mechanism) is sound:** `mutate_channel` patches only `draft.bank04`, pushes bounded history (50), never touches the snapshot (`q1.rs:1177-1211`); `copy_channel` preserves target unknown bytes and the whole r34–r36 tail (`q1.rs:1652-1664`); `clear_session` on connect/disconnect/failure wipes snapshot+draft+history+measurements (`q1.rs:539-550`, `lib.rs:488-511`). The defects are at the seams (High-1: generation not forwarded by C++; High-2: Q0 refresh mutates the snapshot), not in the core mechanism.
- **Lifecycle/threading:** single dedicated `QThread`, all bridge calls queued, GUI never blocks (`backend.cpp:127-175,557-589`); request-id supersession drops late replies (`backend.cpp:669-682`); transport switch/connect clear displayed state instantly (`backend.cpp:193-211,285-310`). (Low L4: destructor `wait()` can briefly delay close.)
- **Presets:** own directory (`$ZAC_QT_PRESET_DIR` / `XDG_DATA_HOME/zac-studio-qt/presets`, `q1.rs:305-321`), never the Tauri store; IDs restricted to `[A-Za-z0-9_-]{1,128}` before any path join at save/get/delete/rename/export (`q1.rs:134-140`) — **except** the `preset_compare` live path (Medium-1); root/target symlink rejection (`q1.rs:323-400`); atomic no-clobber writes; 2 MiB cap; full structural validation (schema/kind/protocol/firmware, per-block size+SHA-256, bank size+SHA, globals SHA) on load/import (`q1.rs:3029-3143`). Tauri diff is empty (see §5), so no Tauri file can have been overwritten.
- **Auto EQ / Auto TA fail closed:** Auto EQ requires snapshot+measurement, refuses non-dB units, proposal-only with explicit `auto_eq_preview_to_draft` (`q1.rs:2094-2296`); Auto TA requires snapshot (`E_NO_SNAPSHOT`), refuses WAV sample-rate mismatch, draft preview requires explicit `provisional:true` + `preview_to_draft:true`, labelled "raw/48000 INFERRED (provisional)" (`q1.rs:2434,2541-2662,2768,2926-2931`). DEMO fixtures carry DEMO provenance in-band; QML labels estimated-after as "never re-measured". Live capture/playback is honestly `NOT_IMPLEMENTED` (`q1.rs:986-988`), disabled in UI with reason.
- **No network/telemetry/arbitrary console:** no http/Tcp/Udp in bridge/C++/QML/packaging; bridge deps are workspace crates + `serde_json` only; Qt CMake links no Network module; AppRun performs no downloads; the command dispatcher is a closed match (no shell/`Process` execution anywhere; the QML "centre console" is a static text label).
- **ACK/RAM/DSP/persistence are kept distinct** in export evidence (`export01.rs:265-270`: `dsp_effect_verified:false`, `persisted_verified:false`); limiter/unknown records are preserved raw and never exposed as writable controls.

**Safety regression verdict: PASS.** The read-only/H2 guarantee is enforced in Rust *and* in core policy, not merely by disabled QML buttons. This PASS does not rescue GATE-Q1-OFFLINE, because §8 additionally requires the generation/coherence invariants (High-1/High-2) and complete/correct documentation (High-3, Mediums).

---

## 5. Evidence matrix (task §7 engineering gates + §8 criteria) — reviewer-run results

| Gate / item | Command (reviewer-run) | Result |
|---|---|---|
| Rust fmt | `cargo fmt --all -- --check` | **clean** (exit 0) |
| Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | **clean** (exit 0, no warnings) |
| Rust tests | `cargo test --workspace --offline` | **400 passed / 0 failed**, 60 suites, exit 0 (reviewer summed per-suite `test result` lines from full log; matches the claimed 400 — the docs-audit agent's static `#[test]` grep count of 401 includes one ignored/cfg-gated test; the *run* total is 400) |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 OK, skipped=7** (exactly as expected; `--check` generated-outputs sub-check also OK) |
| QtTest (host Qt 6.10.2) | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software apps/studio-qt/build/zac009-qt-tests` | **34 passed / 0 failed / 0 skipped** (36.0 s; one benign `QWARN` about assigning `undefined` to bool at `Main.qml:2895` inside a passing test) |
| QtTest (clean bookworm rebuild) | `docker exec q0-bookworm … bash apps/studio-qt/scripts/build.sh /tmp/q1rev-build` then offscreen run | **34 passed / 0 failed** (34.5 s). Container: Debian 12, Qt **6.4.2**, cargo **1.101.0** — matches claimed pins. Rebuilt binary SHA-256 `69e2da29…` ≠ delivered AppImage binary (expected: different link/strip/AppImage toolchain; **behavior reproduced, bytes not identical** — stated explicitly per task §7). Delivered artifact was **not** overwritten. |
| QML load | QtTest instantiates real `Main.qml` (34 tests drive the real bridge + QML); packaged AppImage under Xvfb loads the same QML with empty stderr | **PASS** |
| Tauri untouched | `git diff 492e9ac..HEAD -- apps/studio/src-tauri apps/studio/src` | **empty (0 lines)**. Also `python-zac009/` diff empty over the same range. Merge-base of HEAD and `492e9ac` is `492e9ac` itself, so the range is the whole Q0+Q1 series. |
| Diff check | `git diff --check` | **clean** |
| Fixture provenance | `fixtures/manifest.json` entries vs files on disk | `bank-04.bin` hash `f11f8713…` matches manifest `:175` exactly (reviewer-recomputed); second tracked fixture `52dbd436…` (`manifest.json:160`) present. No invented captures found. |
| Independent numeric check | Python `struct`/`hashlib` over `bank-04.bin` (reviewer, §3) | H9≡H10 PEQ+r32 by data; H1/H6/H9/H10 pairwise distinct; H6 distinct from H1/H9/H10; known r31/r32 words as tabulated in §3 |
| Artifact hash/size | `sha256sum` + `stat` + `sha256sum -c` on all three sidecars | Q1: **34,740,728 B, `d9ce6f17…be95` OK**; Q0 original and Q0.1.0 copy: **33,761,784 B, `83d25d65…da5f` OK**, byte-identical to each other (`cmp` clean). Q0 preserved untouched. |
| Package inspection | `--appimage-extract` to temp dir; `readelf -V` sweep; `ldd` with bundled `LD_LIBRARY_PATH` | Max **GLIBC_2.35** over all bundled ELFs (claim confirmed exactly); GLIBCXX max 3.4.30 (consistent with the 2.35/Ubuntu-22.04-era baseline; unstated in docs — Info). Bundled Qt **6.4.2**; platforms offscreen/xcb/minimal present (no Wayland plugin — Low L10); QML modules QtQuick/{Dialogs ✓, Controls, Layouts, Window, Templates, Shapes} all present; **Q1-vs-Q0 bundle diff = exactly the 3 Dialogs libs + 53 Dialogs QML files + licenses** (claim confirmed); no missing libs, no host-Qt leak; **no bundled GPU drivers** (host GL/EGL/X11/fontconfig stacks used by design); desktop metadata `Name=ZAC Studio Qt`, `GenericName=…(Q1 RC)`, `Categories=Audio;AudioVideo;`; licenses present, NOTICE honestly flags pending owner legal review |
| Packaged run | Xvfb + `QT_QUICK_BACKEND=software`, isolated HOME/XDG, `--appimage-extract-and-run` and `--software` | **Alive ≥12 s, empty stderr, no QML errors**; disconnected default correct (Source: DISCONNECTED, "APPLY blocked — H2 policy", H1–H10 chips with owner-observed Sub/Center qualification, six tabs, "Nominal model (Rust) — NOT MEASURED"); offscreen variant also alive. No REAL connect was attempted (no device access by design). Minor 1280×720 clipping noted (Low L10). |
| Screenshots | `apps/studio-qt/screenshots/q1/` + `q1-packaged/` (15 PNGs each, dimensions verified by `file`, all 30 MD5-distinct) + reviewer visual inspection of tuning/measurement packaged shots | Six workspaces at both sizes in both sets; disconnected/H6/mock-REAL only at 1280×720 (Low L7). Tuning shot: SIMULATOR banner, FW `MLPH-EV1.03`, per-channel cards, nominal-model caption with Fs-assumed + excluded-components count, HPF/LPF markers, 31-band PEQ table — legible, no placeholder chart. Measurement shot: DEMO library entry labelled "DEMO synthetic measurement (fixture, not a real capture)", MEASURED vs estimated-after legend with "never re-measured", proposals table, live capture disabled with reason — as claimed. Zoom glyph swap visible (Low L9). |
| Docs/parity honesty | Full read of q1-01…05, manual, Gentoo, H1 guide, handoff, task-board, READMEs; per-row link spot-checks | Per-row parity evidence accurate; **headline count wrong** (High-3); manual warn claim unimplemented (Medium-4); task-board header/H1 line stale (Medium-5); studio-qt README stale (Medium-6); no false PASS anywhere (measured-acoustic never claimed; H1 = simulator-only; NOT_RUN/H2 consistent) |

**NOT_RUN by reviewer (explicit):** normal GPU/default renderer (software forced throughout; stated in docs as NOT_RUN), Wayland session (no plugin bundled), Gentoo desktop (checklist in `docs/q1-gentoo-acceptance.md` remains blank for the owner), real USB HID / any real-device read (device access forbidden for this review), physical acoustic performance of any kind, FUSE-mount launch (extract-and-run + extracted AppRun used instead), old-host (glibc-2.35) runtime (review host is glibc 2.43; ABI verified statically via `readelf` instead), Tauri test-suite execution (Tauri tree is byte-unchanged vs `492e9ac`, so its previously-recorded results stand; re-running the full Tauri suite was out of scope and unnecessary to prove "untouched").

---

## 6. Docs & parity verification summary

Verified true (reviewer-checked): artifact hash/size and Q0 preservation in `q1-05-release-report.md:5-21`, `docs/q1-gentoo-acceptance.md:3-5`, `docs/q1-handoff-report.md:34-36`; Qt 6.4.2 / GLIBC 2.35 / Dialogs-addition claims against the extracted bundle; linuxdeploy pin SHAs (`q1-05:106-108` = `build-appimage.sh:52-54`); bundled `Main.qml` identical to tracked source; CMake `VERSION 1.0.0`; all 30 parity rows' code/test references exist (17 `#[test]` in `q1_service.rs`, 6 in `q1_audit.rs`, 10 in analysis `response.rs`, 2 in `export01.rs`; Tauri ranges accurate); workspace arithmetic 383+17=400 holds and matches the reviewer run; QtTest 34 slots incl. `initTestCase`; relative links clean across Q1 docs; manual workspace names/preset dir ("Load DEMO measurement", "Preview into draft", H1 entry points in Presets+Diagnostics, clickable TA schematic) all present in QML; Q0 PASS preserved (`task-board.md:116,118`, `docs/q0-owner-acceptance.md` owner-reported scope honest).

Wrong/stale: High-3 (parity counts, ×3 docs), Medium-4 (manual warn claim), Medium-5 (task-board header + H1 line), Medium-6 (studio-qt README), Lows L5–L8. Root `README.md:5-12` body still says "Phase 0 foundations"/two crates (pointer to Q1 handoff is present) — cosmetic, folded into Medium-6's fix pass. Absolute `/home/xdien/Downloads/…` paths in `q1-05:8,16,147` and handoff:34 are not portable — acceptable for a private RC handoff, noted for the public-release pass.

---

## 7. Known limitations / remaining PARTIAL & NOT_IMPLEMENTED (confirmed accurate)

- **PARTIAL (6):** crossover editing (cutoff Hz only; family/order/slope EVIDENCE_BLOCKED — shown disabled with reason); routing draft editing (conservative `0x00`/`0x64` policy only; routing/source *mode* change EVIDENCE_BLOCKED); preset rename/export/import/compare (Qt-side partial vs Tauri three-way compare); H1 full backup/export (tooling + schema complete and simulator-verified; **0/15 real blocks captured**); plan/apply/verify/restore (draft preview only; any device apply EVIDENCE_BLOCKED H2); diagnostics export (bounded/sanitized subset of Tauri's).
- **EVIDENCE_BLOCKED (5 rows):** band bypass; limiter/unknown r34–r36 controls; globals G0/G1/G2 editing; master-volume/source device effects; hardware writes & preset recall to device (single H2 gate).
- **NOT_IMPLEMENTED (3):** live capture/playback; Bluetooth control; Android build/runtime.
- Nominal-model caveats (documented and UI-labelled): Fs 48 kHz assumed-not-verified; BW→Q via evidence-derived octave mapping; crossover nominal Butterworth-2 magnitude only; TA raw values INFERRED/provisional; SPL uncalibrated. None is presented as device truth.
- Packaging caveats: no Wayland plugin (XWayland-dependent), GLIBCXX_3.4.30 floor unstated, host must supply glibc/loader/libstdc++/GL/X11/fontconfig stacks (by AppImage design), license set partial with owner legal review pending, unsigned private artifact.

These limitations are honestly documented; they are **not** the cause of the FAIL verdict. The FAIL is caused by High-1/High-2/High-3 + Mediums above.

---

## 8. Gates

### GATE-Q1-OFFLINE (§8): **FAIL**

§8 PASS requires: verifiable mapping/graph audit ✅ (§3 PASS) · full supported workflow usable in simulator/offline ✅ (QtTest 34/34 + packaged smoke + screenshots) · REAL read-only with valid provenance ✅ (§4) · all critical tests pass ✅ (400/308/34, reviewer-run) · **independent review finds no unresolved blocking flaw ❌** (High-1, High-2, High-3 open) · packaged AppImage launches + software-rendered functionality tested ✅ · documentation and parity matrix complete ❌ in headline numbers (`q1-04:75-77`, propagated ×2) and manual/task-board details (Medium-4/5/6). Per the review brief ("if PASS, no Blocker/High/Medium"), the presence of 2 High code defects + 1 High docs defect + 6 Mediums mandates FAIL. No Blocker exists; nothing here requires re-architecture — High-1/High-2 are small, localized fixes (forward/compare generation; stop mutating the frozen snapshot), Medium-1 is a one-line validation, Medium-3 a presence check, and the rest are doc corrections. After those fixes + a re-run of the affected tests, a re-review should be able to pass this gate without repeating the full audit.

H1 physical export pending does **not** by itself block an offline PASS (§8) — it is not part of the FAIL rationale.

### GATE-Q1-OWNER (§9): **PENDING_OWNER**

Never PASS by reviewer. Owner checklist (unchanged from `docs/q1-gentoo-acceptance.md`, to be run on Gentoo after the fixes above):

1. Verify checksum (`sha256sum -c`), launch Q1 AppImage on Gentoo in normal and `--software` renderers; compare responsiveness/UI at actual screen size.
2. Simulator/offline workflow: tuning H1/H6 distinct curves, routing, TA, preset save → relaunch → load, DEMO measurement / Auto EQ proposal, undo.
3. REAL: confirm `0483:5750`, firmware `MLPH-EV1.03`, no simulator fallback; REAL draft edits change preview only.
4. If authorized: full read-only H1 export (15 blocks: group 03 ×5 @288 B + group 04 ×10 @296 B, slot 0); compare raw/decoded/GUI for H9, H10, and one main channel. No configuration write.
5. Error/unplug handling; keep Q0.1.0 AppImage available as rollback.
6. Owner records Q1 PASS/FAIL. H2 (bounded writes/readback/rollback) requires a later separate authorization. No merge, publish, tag, or signing in Q1.

### H1 / H2 status

- **H1 real device:** Q0 discovery/connection/firmware `MLPH-EV1.03` were owner-confirmed on Gentoo (recorded at `edf5155`, `docs/q0-owner-acceptance.md`). The Q1 full 15-block export has **not** been executed on hardware: status **PENDING_OWNER**, outstanding items = the authorized 15-block read-only export + raw/decoded/GUI comparison for H9/H10/one main channel (see `docs/q1-h1-export-guide.md`). Simulator-verified tooling must not be read as H1 completion.
- **H2 physical writes: NOT_REQUESTED.** Rust-refused (`E_H2_NOT_REQUESTED`), zero write frames in all recording tests (reviewer-verified, §4).

---

## 9. Review method & independence notes

Three parallel read-only sub-audits (source/safety, docs/parity, artifact/package) were run under briefs that forbade edits and any device access; their findings were then **individually re-verified by the reviewer in primary sources** before inclusion (generation forwarding traced through `q1.rs`/`backend.cpp`/`backend.h`; `sync_from_channels` mutation read in situ; parity recount performed programmatically row-by-row; fixture bytes decoded independently in Python; artifact hashes/sidecars/`cmp` recomputed; QtTest run twice — host binary and clean container rebuild). Where sub-audit and reviewer runs differed in visibility only (e.g. Rust totals), the reviewer's complete logs govern (§5). All commands in §5 are reviewer-executed. No delivered artifact was overwritten (hashes re-verified after all runs); the container rebuild wrote only to `/tmp/q1rev-build` inside the existing `q0-bookworm` container. The working tree was clean before and after this review except for the two permitted writes (this file + the Q1-06 task-board row).

**Commits under review:** Q1-01 `f58287e`, `b3485eb`, `791ce79`; Q1-02 `bc5e2f5`; Q1-03 `0c56f0a`, `56ef858`, `341dbd9`, `aae278c`; Q1-05 `9f49142`. Q0 owner acceptance at `edf5155` (owner-reported). This review does not modify any of them.
