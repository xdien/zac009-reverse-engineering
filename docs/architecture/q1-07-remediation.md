# Q1-07 — Remediation of Q1-06 independent-review findings

Date: 2026-12-30 · Branch: `feature/qt-qml-frontend` · Base: `852264e` (Q1-06 FAIL)
Authority: `docs/architecture/q1-review.md` (historical FAIL, **untouched** by Q1-07).
Scope: offline only. No hardware/USB/HID access, no physical writes, no Tauri
changes, no publish/tag/sign/merge, no push.

**Verdict wording:** Q1-07 remediation is complete and ready for independent
re-review. **No re-review PASS is claimed.** The Q1-06 `FAIL` remains the
historical verdict until a reviewer re-runs the gates.

## Artifact

| Item | Value |
|---|---|
| File | `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` |
| Delivered path | `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` (+ `.sha256`) |
| Size | **34,744,824 bytes** |
| SHA-256 | `d0c291289d981a14c8218b1ce29c7d0e53c59c41606f88b456a4a90aa9b5c8d9` |
| Supersedes | Q1-05 artifact 34,740,728 B / `d9ce6f178fb742e170ceca89fb4b911d68ba3d9cbbb0c6cd025337983dd6be95` (must not be used for verification) |
| Build | bookworm container `q0-bookworm`, image `rust:1.88-bookworm` digest `sha256:1dc2982f2cd4ba58fff5557629297b31e4ef59c02d8a38594afe9b02f59c4bd2`, cargo 1.101.0 / rustc 1.88.0, Qt 6.4.2 (incl. `qml6-module-qtquick-dialogs`), fresh `build-release` via `scripts/build-appimage.sh …/dist-q1` |
| Bundle checks | GLIBC max **2.35** (`readelf -V` sweep of extracted bundle); platforms xcb/offscreen/minimal (no Wayland plugin — see L10); QtQuick.Dialogs module present; `ldd` with bundled `LD_LIBRARY_PATH`: **0 missing** |
| Q0 preservation | `ZAC-Studio-Qt-x86_64.AppImage` and `ZAC-Studio-Qt-Q0.1.0-x86_64.AppImage` both still SHA-256 `83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f` — untouched |

Provenance: the delivered file is the container build in
`apps/studio-qt/dist-q1/` (git-ignored). Every source file it embeds
(`q1.rs`, `response.rs` ×2, `backend.cpp/.h`, `Main.qml`, `AppRun`,
`rust-toolchain.toml`) predates the AppImage timestamp, and the extracted
binary/QML were string-checked for the Q1-07 markers
(`E_MISSING_GENERATION`, discard dialog, `Zoom +` on `zoomInButton`, Q1
AppRun header). Rebuilds reproduce **behavior, not byte-identical binaries**
(L6).

## Finding matrix

| Finding | Fix (location) | Test evidence | Status |
|---|---|---|---|
| **High-1** generation guard dropped on Qt path | Rust `check_generation` (`crates/zac009-qtbridge/src/q1.rs`) now mandatory for every mutating command: absent/zero → `E_MISSING_GENERATION`, mismatch → `E_STALE_GENERATION`; reads unaffected. C++ `q1Command` injects `expected_generation` into JSON args; `onQ1WorkerResult` compares request id **and** generation and drops stale replies without publishing; paired-state lambda publishes only on acceptance. `take_snapshot` (generation-creating) and `disconnect` keep documented nonzero-mismatch semantics; `export_h1` stays read-only. | Rust `missing_and_zero_generation_refused_for_every_mutating_command` (all 24 mutating commands × absent/zero/stale + reads pass); QtTest `q1NoStaleOverloadAfterReconnect` now **requires** `E_STALE_GENERATION` (dirty stays 0) and zero-gen `E_MISSING_GENERATION` | FIXED |
| **High-2** Q1 snapshot mutated by Q0 refresh | `snap.bank04 = raws.to_vec()` mutation deleted in `Q1State::sync_from_channels`; snapshot taken by `take_snapshot` is frozen for the generation (refresh semantics documented in code; explicit `take_snapshot` bumps generation) | Rust `q0_refresh_never_mutates_q1_snapshot_or_draft`: snapshot hash+generation, draft hash, dirty count all unchanged across `snapshot_json`/`diagnostics_json`/`channel_response` after a device-side mutation | FIXED |
| **High-3** parity headline counts | `q1-04-parity.md`, `q1-handoff-report.md`, `task-board.md` corrected with derivation: **16 IMPLEMENTED / 6 PARTIAL (7,11,16,17,18,24) / 5 EVIDENCE_BLOCKED (9,25,26,27,30) / 3 NOT_IMPLEMENTED (21,28,29) = 30** (recount verified against rows 1–30) | Docs recount (this pass) | FIXED |
| **Medium-1** `preset_compare` id traversal | `is_safe_id` on both ids before any path join (`cmd_preset_compare` `load_raw` closure); dead unvalidated closure removed. All preset paths (get/load/delete/export/rename/import) validate ids | Rust `preset_id_traversal_refused_everywhere`: `../`, `..\..\`, absolute, `a/b`, space, dot-name, empty, NUL → `E_VALIDATION` on compare/get/load/delete/export/rename/import; victim preset untouched | FIXED |
| **Medium-2** C++ file IO any path | C++ `saveTextToFile`/`readTextFile` (`backend.cpp`) enforce the Rust `validate_export_path` policy (absolute, safe name, real non-symlink parent, regular non-symlink target, 2 MiB cap); Rust adds `validate_path`/`read_file_text`/`write_file_text` commands with the same policy. QML dialogs only pass user-chosen paths; content still validated by Rust import commands | Rust `validated_file_io_commands_enforce_path_policy`; QtTest `q1ValidatedFileIo` + `q1RustValidatedFileCommands` (relative/symlink/dir/hidden/missing-parent refused) | FIXED |
| **Medium-3** absent HPF/LPF flat 0 dB traces | Analysis `response.rs`: absent cutoff → **empty** trace arrays (combined sums present components only). QML strokes HPF/LPF only when `hpf_present`/`lpf_present` and non-empty; toggles disabled with reason tooltip; caption names unavailable traces | Rust `absent_crossover_traces_are_empty_not_flat` (+ HPF-only case); QtTest `q1ZoomLabelsAndAbsentTraceToggles` toggle/flag agreement | FIXED |
| **Medium-4** manual discard-warning claim | Implemented (not just documented): `discardDirtyDialog` in `Main.qml` guards Disconnect, source switch, and window close when `dirtyCount > 0` (`guardedDisconnect`/`guardedModeSwitch`/`onClosing`); cancel keeps session+draft, confirm discards draft only — never writes hardware. Manual updated to match | QtTest `q1DirtyDraftConfirmOnDisconnect` (dialog opens, still connected; reject keeps draft; accept disconnects) | FIXED |
| **Medium-5** task-board stale header/gates | Header: Updated 2026-12-30, branch `feature/qt-qml-frontend`. Hardware gates: H1 = Q0 owner-confirmed connection/firmware (Q0-06) + Q1 15-block export `PENDING_OWNER`; H2 `NOT_REQUESTED`. Q0-04 row marked historical beside intact Q0-06 PASS. Q1-07 row added | Docs review (this pass) | FIXED |
| **Medium-6** studio-qt README stale | Q1 section added (artifact, `dist-q1` build, six workspaces, Q1 docs, Wayland note); stale "Q1 — not implemented" removed. Root `README.md` body updated (crates, Q0/Q1 state) | Docs review (this pass) | FIXED |
| **L1** PEQ decode failure → flat curve | `response_for_block` returns explicit `ResponseError::PeqDecodeFailed`; JSON emits `model_status:"unavailable"` + `peq_response: decode failed, excluded` note with empty traces — never a synthesised flat cascade | Rust `peq_decode_failed_error_is_explicit`; draft-response unavailable branch in dispatch | FIXED |
| **L2** `publishQ1State` duplicate/gen-0 guard | Single guard: `gen < m_q1Generation ⇒ drop` (includes gen-0 once state is showing), folded into High-1 | QtTest `q1AsyncBridgeRequestIdsAndGeneration` + stale-reply cases | FIXED |
| **L3** duplicate bridge headers | Deleted `crates/zac009-qtbridge/src/zac_q0_bridge.h` + `src/zac_q1_bridge.h`; crate-root headers are canonical (CMake includes crate root). `q1-01` reference corrected (L5) | Host + bookworm builds compile/link against root headers; QtTest 38/38 both | FIXED |
| **L4** destructor `wait()` / sync file IO on GUI thread | **Note only** (reviewer: acceptable for desktop RC; bounded by transport timeout). Not code-changed in Q1-07 | — | NOT FIXED (by design, documented) |
| **L5** `q1-01` "both copies identical" | Sentence corrected: canonical root copy; former `src/` duplicates removed in Q1-07 after textual divergence (declarations functionally equal) | Docs review | FIXED |
| **L6** toolchain reproducibility honesty | `rust-toolchain.toml` comment: `channel="stable"` intentionally unpinned; container image digest + cargo/rustc/Qt versions recorded here and in `q1-05-release-report.md`; behavioral, not byte-identical, reproducibility. Host cargo 1.100.1 vs container 1.101.0 stated | Docs review | FIXED |
| **L7** screenshot coverage overstatement | `q1-05-release-report.md` qualified: six workspaces at both sizes; disconnected / mock-real / tuning-h6 at **1280×720 only** | `ls` of both screenshot dirs (15 files each) | FIXED |
| **L8** `q1-03-ui` SpinBox/count provenance | §6 historical note (StepField since Q1-03b, wheel-unfocused pinned by test); QtTest delta provenance corrected (Q0 review 10 → 12 at Q1-02 start) | Docs review | FIXED |
| **L9** zoom glyphs swapped vs effect | `Main.qml`: `zoomInButton` now "Zoom +" / "Zoom frequency axis in" (increases `freqZoom`), `zoomOutButton` "Zoom −" / out. Manual wording already generic ("Zoom +/−") and remains accurate | QtTest `q1ZoomLabelsAndAbsentTraceToggles` (glyphs, accessible names, `freqZoom` direction) | FIXED |
| **L10** AppRun comment / Wayland / 1280 clipping | AppRun header updated to Q1 filename + plugin note: bundled platforms xcb/offscreen/minimal only, **no Wayland plugin** — Wayland hosts run via XWayland (documented in AppRun, release report, studio-qt README). Residual 1280×720 cosmetic clipping (Reset-view button/timestamp) is pre-existing, content remains reachable/scrollable; not a functional defect | Extracted AppRun inspected; packaged screenshots visually inspected (tuning 1280 shows clipped "Reset vie…" label — known cosmetic) | FIXED (comment/docs); clipping noted |

Screenshot-harness fix (this pass, found by regenerating): the 8 blank
390-byte packaged PNGs were caused by the harness killing only the `env`
wrapper, leaving the AppImage squashfs child alive to shadow later captures.
`scripts/screenshot-smoke-q1.sh` now launches via `setsid`, kills the whole
process group, and fails loudly on any capture < 2 KB. All 15 packaged +
15 dev screenshots regenerated from the rebuilt artifact / fresh dev build
and validated (>118 KB each, correct dimensions, 15 distinct MD5s in the
packaged set; tuning/real-mock frames visually inspected — simulator banner,
nominal-model caption, draft editor, corrected Zoom +/−).

## Verification (Q1-07 gates, re-run this pass)

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` (offline) | **406 passed / 0 failed** (400 at Q1-05 + 2 analysis + 4 qtbridge regression) |
| Python `python3 -m unittest discover -s python-zac009/tests` | **308 ran, OK (skipped=7)** |
| QtTest offscreen+software, host Qt 6.10.2 (`apps/studio-qt/build`) | **38 passed / 0 failed** (34 at Q1-05 + 4 new: validated file IO ×2, zoom/absent-traces, dirty-confirm) |
| QtTest offscreen+software, bookworm Qt 6.4.2 (fresh `/tmp/q1-bookworm-build`) | **38 passed / 0 failed** |
| `git diff --check` | clean |
| Tauri diff vs `492e9ac` (`apps/studio/`) | empty (0 lines) |
| Packaged smoke (new artifact, Xvfb software, isolated HOME) | disconnected default correct (Source: DISCONNECTED, APPLY-blocked badge, six tabs, Zoom +/−); `--appimage-extract` bundle verified (GLIBC max 2.35, ldd 0 missing, Dialogs present); 15 packaged screenshots regenerated non-blank |
| Q0 artifacts | SHA-256 unchanged (`83d25d65…da5f` ×2) |

`q1-review.md` untouched (historical FAIL). Gates NOT_RUN (unchanged):
GPU/default rendering, Wayland, Gentoo, real USB HID.

## Commits

Single Q1-07 remediation commit on `feature/qt-qml-frontend` (hash recorded
in the handoff/task-board at commit time; see `git log`). No push.

## Remaining / not fixed

- **L4** — note only (destructor `wait()` can briefly delay close; sync file
  IO on GUI thread). Acceptable per reviewer; revisit if async close is ever
  prioritised.
- **L10 cosmetic** — minor 1280×720 label clipping (Reset-view button,
  timestamp) persists; content is scrollable/present. No functional impact.
- Live measurement/capture `NOT_IMPLEMENTED`; H1 15-block real export
  `PENDING_OWNER`; H2 `NOT_REQUESTED`; Wayland/GPU/Gentoo/real-HID NOT_RUN.
- Independent re-review of Q1-07: **pending** — this document claims
  remediation completeness, not a PASS.
