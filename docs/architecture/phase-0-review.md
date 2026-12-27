# Phase 0 Independent Review — ZAC Studio

- **Reviewer:** Independent QA / architecture / security review (did not author the changes)
- **Reviewed HEAD:** `1481b15` (`feat/zac-studio-p0-review`, based on `feat/zac-studio` / base `d61eac2`)
- **Review date:** 2026-12-27
- **Mode:** offline, read-only; no hardware, HID/USB/UART, network, firmware/EEPROM,
  publication, force-push or history rewrite. Only this report was added.
- **Verdict:** **CHANGES REQUIRED** (small, offline, non-hardware fixes; no
  safety/security blocker and no evidence fabrication).

## Verification performed

Commands and checks executed locally in this clean worktree:

| Check | Result |
|---|---|
| `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | `Ran 308 tests ... OK (skipped=7)` (5 optional unicorn, 2 pinned workspace flash/snapshot; matches audit) |
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | pass; 6 protocol + 1 transport = **7 tests** (matches audit/task board) |
| Manifest hash/size verification over `fixtures[]`, `metadata_fixtures[]`, `firmware` | 73 fixtures + 5 metadata + firmware all present, all sha256/size match |
| Manifest `protocol_fixtures[]` validation | 25 entries: frame_hex round-trip/checksum/length/report padding match Python `zac009.frame`; `5A` USART2 frames XOR-checksum match |
| Rust golden vectors vs `python-zac009/zac009/frame.py` | exact match (TEST-015 W1 frame and ACK frame encode/decode/response-key) |
| `python-zac009/export-01/manifest.json` internal hashes vs tracked binaries | match (`bank-03.bin`, `bank-04.bin`, `all-banks.bin`) |
| Tracked fixture provenance vs docs | cited hashes found in existing reports; no invented capture found |
| CI workflow / `.scratch` | no `.github` workflow; `.scratch/` untracked and ignored; working tree clean |
| Hardware operations | none performed by this review; Phase 0 commits/artifacts show offline work only |

## Findings

### F1 — Declared MSRV (1.85) is not satisfied by the code — Medium (must fix)

- `Cargo.toml:10-11` and `docs/architecture/ADR-0001-workspace-and-layering.md:32`
  declare `edition = "2024"` and `rust-version = "1.85"`.
- `crates/zac009-protocol/src/lib.rs:274-275` and `:321-322` use let-chains
  (`if let Some(expected) = ... && ...`), which were stabilized in Rust **1.88**
  (not 1.85). The crate will not compile on the declared MSRV; the audit only
  exercised Rust 1.100.1, so this was not caught.
- `rust-toolchain.toml:2` uses `channel = "stable"` (not reproducible/pinned;
  also see F8).

**Fix:** either raise `rust-version = "1.88"` in `Cargo.toml` and update
`ADR-0001`/audit to match, or rewrite the two let-chains as nested `if let` to
keep a true 1.85 MSRV.

### F2 — Fixture manifest does not match ADR-0004 schema / roadmap requirement — Medium (must fix)

- `docs/architecture/ADR-0004-fixture-provenance.md:15-19` specifies
  `schema_version: 1` and per-fixture fields `path, size, sha256, kind,
  source, evidence_class, limitations` plus (where applicable)
  `firmware_version, mode, block, record, test_ids, raw_fields`.
- `docs/architecture/zac-studio-development-roadmap.md:34` requires provenance,
  firmware, mode, block, record, raw values, test IDs, limitations, hashes.
- Actual `fixtures/manifest.json`:
  - `schema_version` is `"1.0.0"` (`fixtures/manifest.json:3`), not `1`.
  - All 73 `fixtures[]` and 5 `metadata_fixtures[]` use `"provenance"`
    (`fixtures/manifest.json:43` etc.), not `"source"`; `protocol_fixtures[]`
    use `"source"` (`:752` etc.), so the manifest itself is internally
    inconsistent.
  - **0/73** `fixtures[]` entries contain structured `firmware_version`, `mode`,
    `block`, `record`, `test_ids` or `raw_fields` keys; only 4/25
    `protocol_fixtures[]` carry `block`/`record`. Those details exist only in
    free-text provenance/limitations, which is not machine-readable as required.

**Fix:** align the manifest and ADR. Preferred: add the required structured
fields (at least for the EEPROM banks, firmware/RAM snapshots, polarity block,
TEST-009 frames/reports, synthetic signals) and unify `source`/`provenance`
with `schema_version`; or, if the schema is intentionally revised, amend
ADR-0004 with the actual schema and document the deviation from the roadmap
requirement. Re-verify all hashes after regeneration.

### F3 — Tracked `export-01/manifest.json` is unindexed and contains live-device identifiers — Medium/Low (must document/fix)

- `python-zac009/export-01/manifest.json` is newly tracked (commit `55775e8`)
  but has **no entry** in `fixtures[]` or `metadata_fixtures[]` of
  `fixtures/manifest.json` (grepped: zero references). `phase-0-audit.md:113-116`
  and `phase-0-audit.md:124` claim the manifest/fixtures are indexed and
  verified; the notes at `fixtures/manifest.json` even say
  `python-zac009/export-01/*` is in `fixtures[]`, which is untrue for
  `manifest.json`.
- `python-zac009/export-01/manifest.json:213-223` embeds live-device
  identifiers: `"node_at_open": "/dev/hidraw4"`, `"serial": "497521743638"`,
  a host sysfs path, and descriptor bytes. ADR-0004 (`:21-22`) says "Do not
  embed secrets or live-device identifiers in fixtures or manifest"; the
  roadmap (`§2.3`) asks to redact unnecessary serial/paths.
- Mitigation: the same serial already appears in pre-existing tracked files
  (`backup_live.py`, `test-00*-report.md`, `h3-diagnosis/*`,
  `python-zac009/docs/*`), so this is **not a newly introduced secret/credential**,
  and preserving original evidence is required. Still, the newly tracked file
  is an unindexed fixture and conflicts with the stated policy.
- `preset-mode4/bank-04.bin` and the four export fixtures themselves match
  cited docs/hashes and are correctly labeled `VERIFIED_RUNTIME`; only the
  ancillary `manifest.json` is missing from the manifest.

**Fix:** add a `metadata_fixtures[]` entry for
`python-zac009/export-01/manifest.json` (size, sha256, provenance citing
`export.py`, limitations noting device serial/path presence and that hashes were
verified), and either document an explicit ADR-0004 exception for preserved
historical evidence or provide a sanitized copy for distribution. Also verify
whether `fixtures/manifest.json` notes should say `export-01/*.bin` rather than
`*`.

### F4 — Stale/incorrect limitation text in manifest — Low (must fix)

- `fixtures/manifest.json:739` says for `python-zac009/tests/inspector_fixture.json`:
  `"runtime source bank-04.bin is absent from this worktree."` This is now false:
  `python-zac009/export-01/bank-04.bin` is tracked and verified in the same
  commit. Per ADR-0004 immutability, record this correction (new manifest
  entry/version or a new reason note) rather than silently editing in place.

**Fix:** update the manifest entry/limitation text (and hash/size if the
metadata file changes) and record the reason in the manifest notes/report.

### F5 — Evidence vocabulary drift between ADR-0003 and manifest — Low (must align)

- `docs/architecture/ADR-0003-evidence-and-safety.md:21-27` lists
  `OFFLINE_EMULATED` as one of the core evidence classes and does **not**
  mention `SYNTHETIC`.
- `fixtures/manifest.json:16-26` lists core = `VERIFIED_STATIC`,
  `VERIFIED_RUNTIME`, `INFERRED`, `UNKNOWN`, and puts `OFFLINE_EMULATED` with
  `SYNTHETIC` under `auxiliary_markers`; nine fixtures use `SYNTHETIC`, and
  seven protocol fixtures use `OFFLINE_EMULATED`.
- This is a direct ADR-vs-data mismatch that can confuse Phase 1 validation
  tooling.

**Fix:** amend ADR-0003 to include `SYNTHETIC` and state whether
`OFFLINE_EMULATED` is core or auxiliary, matching the manifest vocabulary.

### F6 — Inventory crate naming conflicts with ADR-0001/workspace — Low (must align)

- `docs/architecture/python-sdk-inventory.md:357-371` and the migration table
  (`:380-405` etc.) propose `zac-protocol`, `zac-transport`, `zac-core`,
  `zac-analysis`, `zac-simulator`, `zac-cli`.
- ADR-0001 (`:19-28`) and the actual workspace `Cargo.toml:3-6` /
  `crates/zac009-*` use the `zac009-*` prefix.
- The integration note at the top of the inventory addresses fixtures only and
  does not reconcile crate names.

**Fix:** update the inventory crate names to `zac009-*` (or add a clear
"superseded by ADR-0001" note) so Phase 1 work cannot start from conflicting
names.

### F7 — Personal absolute paths in tracked docs — Low (must fix)

- `docs/architecture/phase-0-audit.md:20` exposes
  `/home/xdien/.hermes/cache/scratch/legacy-AGENTS-zac009-polarity.md`.
- `docs/architecture/python-sdk-inventory.md:64` exposes a full venv path under
  `/home/xdien/.hermes/...`.
- Roadmap `§2.3` and ADR-0003 logging/presentation require redacting
  unnecessary personal paths in shared artifacts.

**Fix:** replace with a generic description (e.g. "archived outside the repo;
not tracked") and remove the repository owner's absolute home path.

### F8 — Minor audit/doc accuracy and reproducibility notes — Low

- `docs/architecture/phase-0-audit.md:64` says the inventory is "633 lines";
  the current file is 642 lines (9-line integration note was appended).
- `rust-toolchain.toml:2` declares `channel = "stable"` while the audit records
  Rust 1.100.1; "stable" floats. Confirm whether the intended policy is pinned
  toolchain or stable-floating, and align `rust-toolchain.toml`/docs.
- `docs/architecture/phase-0-audit.md:59-60` claims the optional Unicorn venv
  run reports `OK (skipped=2)`; this could not be verified in this environment
  (no `unicorn` installed) and should be recorded as an unverified/external
  observation unless reproduced.
- `docs/architecture/phase-0-audit.md:125-127` still has the fresh-worktree
  baseline and reviewer acceptance unchecked, while `task-board.md:19` has
  P0-06 `IN_REVIEW`; this is conservative (not false), but should be updated
  with the verified result (see below).

### F9 — Non-blocking architecture/test coverage notes

- **Transport cancellation:** ADR-0002 (`:49-50`) says disconnect/close wakes
  pending work, but `Transport::close(&mut self)`
  (`crates/zac009-transport/src/lib.rs:101-108`) cannot interrupt a blocking
  `receive(&mut self, timeout)` on another thread, and `receive` returning
  `Vec<u8>` has no enforced bound in the trait. Phase 1/2 should define a
  cancellation mechanism (e.g. cancellation token/owned handle) and document
  how `MAX_MESSAGE_BYTES` (4096, `zac009-transport/src/lib.rs:11`) relates to
  `MAX_PAYLOAD` (65535, `zac009-protocol/src/lib.rs:17`) before implementing
  adapters.
- **Protocol tests:** the codec matches Python and handles untrusted input,
  but tests do not cover `PayloadTooLarge`, `PayloadExceedsBound`,
  `BadSyncOrTruncatedHeader` for short input, or nonzero padding in a
  multi-report frame. Add these in Phase 1 (no Phase 0 behavior defect found).

## Answers to required checks

1. **Owner constraints (no hardware mutation authority, no fabricated
   evidence, dry-run/default safety, evidence classes, ACK/readback/persistence
   distinction, unknown fields read-only):** **Satisfied.** No hardware
   access/mutation code or automation exists in the Phase 0 changes; all
   Rust/Python tests are offline; ADR-0003 encodes dry-run default, explicit
   apply bound to session/device/plan/predecessor, precondition re-read,
   unknown/reserved read-only, timeout => `UNKNOWN` with no blind retry, and
   distinct ACK/readback/measured/persistence states. Manifest limitations
   consistently carry `persisted_verified=false` for runtime write artifacts.
   Nine synthetic fixtures and seven offline-emulated protocol fixtures are
   labeled separately; cited hashes exist in existing repo evidence. Caveats:
   manifest schema gaps (F2/F4), the unindexed `export-01/manifest.json` with
   serial/paths (F3), and vocabulary drift (F5); none is a fabricated capture
   or a hardware authorization.

2. **Workspace/layering and protocol codec correctness:** **Layering aligned.**
   Only `zac009-protocol` (pure codec, no HID/fs/async/side effects) and
   `zac009-transport` (trait, typed errors, bounded message constant) exist;
   no empty placeholder crates; no unimplemented feature is claimed in
   ADR/README/audit (USB HID/BLE/SPP/core/UI explicitly deferred). **Codec is
   byte-for-byte faithful to `python-zac009/zac009/frame.py`**: sync `77 77 77
   EE`, field order (`kind,address,slot,group,index,selector,echo`), XOR over
   bytes `[4, end-2)`, little-endian length, `0xAA` terminator, 64-byte report
   padding with no extra report on exact multiples, strict length/bounds/
   padding/error ordering, no panic on short input. Golden vectors verified
   against Python and cited TEST-015/ACK docs. No mismatch found; only minor
   untested error paths (F9). MSRV declaration is wrong (F1) — fix.

3. **Fixture manifest/hashes and tracked fixtures:** **Hashes/sizes fully
   consistent** for all 73 fixtures, 5 metadata fixtures, firmware entry,
   protocol fixture checksums/frames, and export-01 internal bank hashes.
   No fabricated captures or credentials/private keys observed. Gaps:
   `export-01/manifest.json` untracked in manifest and contains
   pre-existing live serial/`/dev/hidraw4`/sysfs identifiers (F3); stale
   "bank-04.bin absent" limitation (F4); schema does not meet ADR-0004/roadmap
   structured fields (F2); protocol fixtures use `source` while fixtures use
   `provenance` (F2).

4. **ADR internal consistency:** Transport timeout/no-blind-retry semantics,
   sync worker strategy, no-publish/LICENSE stance, Tauri 2/React/TS/Vite app
   stack and worktree branch policy are internally consistent with the
   roadmap and skeleton. Inconsistencies: **MSRV 1.85 vs let-chains 1.88**
   (F1), **crate naming `zac-*` in inventory vs `zac009-*` in ADR/workspace**
   (F6), evidence vocabulary drift (F5), and the ADR-0004 schema vs actual
   manifest (F2). Cancellation primitive is under-specified for Phase 1/2
   (F9).

5. **Task-board statuses and audit claims truthful:** **Yes, with the
   caveats below.** Verified independently: fresh clean worktree Python suite
   (fixtures tracked) = **308 tests OK, skipped=7**; Rust workspace = **7
   tests** and fmt/clippy pass; **no CI workflow** (local `scripts/ci.sh` is
   executable and matches the documented commands); **no hardware** evidence
   or operations in Phase 0 commits. `P0-04`/`P0-05`/`P0-07` claims match.
   `P0-06` `IN_REVIEW` and the unchecked exit-gate items in
   `phase-0-audit.md:125-127` are conservative and truthful; the lead should
   record the verified 308/7 result and close P0-06/P0-08 after fixes. Minor
   stale count (`633` vs `642` lines, F8) and unverified Unicorn `skipped=2`
   claim (F8) noted. Historical inventory §5.1 failure numbers describe the
   pre-fixture worktree and are correctly scoped by its integration note.

6. **Blocking safety/security/architecture issue:** **No safety or security
   blocker.** No hardware mutation path, no fabricated evidence, no secret
   credentials, protocol codec correct, and evidence semantics preserved.
   **Phase 0 acceptance is blocked only by the offline fixes F1-F3 (and the
   quick doc alignments F4-F7)**; there is no reason to stop planning or
   offline Phase 1 protocol work conceptually, but P0-08 sign-off should wait
   until these corrections are committed.

## Required fixes before Phase 0 sign-off

1. Resolve the MSRV contradiction (F1): bump `rust-version`/ADR to 1.88 or
   remove let-chains to honor 1.85; decide/pin toolchain policy (F8).
2. Bring `fixtures/manifest.json` into conformance with ADR-0004/roadmap (F2):
   unify `source`/`provenance`, `schema_version`, and add structured
   `firmware_version`/`mode`/`block`/`record`/`test_ids`/`raw_fields` where
   applicable (or amend ADR-0004 explicitly with owner-visible rationale).
3. Index `python-zac009/export-01/manifest.json` in `fixtures/manifest.json`
   and document/handle its live-device serial and host paths per ADR-0004
   (F3).
4. Correct the stale `inspector_fixture.json` limitation and any manifest
   note/versioning per ADR-0004 (F4).
5. Align ADR-0003 evidence classes with the manifest vocabulary (F5).
6. Rename inventory crate proposals to `zac009-*` / mark superseded (F6).
7. Redact personal `/home/xdien/...` paths from tracked docs (F7).
8. Update the audit/task board with the verified fresh-worktree baseline
   (`308 OK, skipped=7`), corrected line count, and close P0-06/P0-08 after
   fixes (F8).

## Residual risks (non-blocking)

- License remains an owner decision; no `LICENSE` file, `publish = false`
  correctly prevents publication.
- Only Linux was exercised; Windows/macOS/mobile packaging and Tauri
  build/plugin versions are untested until Phase 3.
- Hardware gates H1/H2 remain untouched and require explicit owner approval;
  `persisted_verified=false` and `UNKNOWN` r31[6]/r34/r35 semantics must stay
  preserved in Phase 1.
- Transport cancellation handle and message-bound relationship need explicit
  design in Phase 1/2 (F9).
- Optional Unicorn emulator regression was not runnable in this environment.
