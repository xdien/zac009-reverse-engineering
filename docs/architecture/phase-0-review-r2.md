# Phase 0 Independent Re-review — ZAC Studio

- **Reviewer:** Independent QA / architecture / security review (did not author the changes)
- **Reviewed HEAD:** `8365f86` on `feat/zac-studio-p0-review-r2`
  (base `feat/zac-studio`; first review `fa8f540` at `1481b15`)
- **Review date:** 2026-12-27
- **Mode:** offline, read-only; no hardware, HID/USB/UART, network, firmware/EEPROM,
  publication, force-push or history rewrite. Only this report was added.
- **Verdict:** **PASS** — all blocking first-review findings are resolved; one
  low-severity documentation count drift and minor wording nits remain non-blocking.
  Phase 0 may proceed to Phase 1 offline work. Hardware gates H1/H2 remain
  unauthorized (`NOT_REQUESTED`).

## Verification performed

Commands and checks executed locally in this clean worktree (HEAD `8365f86`):

| Check | Result |
|---|---|
| `python3 scripts/check_fixtures.py` | pass: `fixture-manifest OK: 73 fixtures, 6 metadata, 25 protocol entries` |
| `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | pass: `Ran 308 tests ... OK (skipped=7)` |
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | pass |
| `cargo test --offline --workspace` | pass; 7 protocol tests (`tests/frame.rs`) + 1 transport test (`tests/transport.rs`) = **8 tests** |
| `PYTHON_BIN=python3 ./scripts/ci.sh` | exit 0 (fixture check, Python suite, fmt, clippy, tests) |
| Independent manifest hash/size recomputation over `fixtures[]`, `metadata_fixtures[]`, `firmware` | 73 fixtures + 6 metadata + firmware present; all sha256/size match actual files |
| Independent protocol fixture recomputation | 25 entries carry all structured keys; all 21 `frame_hex` entries (HID 77-77-77-EE and USART2 5A-5A-5A-EE) match length, terminator and XOR checksum; top-level `length`/`checksum` match; 4 record-state entries carry `record_hex`/`block_sha256` |
| `python-zac009/export-01/manifest.json` internal hashes | entry size/sha256 match file; all bank/block/aggregate hashes match tracked binaries |
| Diff scope `1481b15..HEAD` | only Rust protocol source/tests, docs, `fixtures/manifest.json`, `scripts/check_fixtures.py`, `scripts/ci.sh`; fixture binaries and Python reference untouched; no `.scratch/` tracked; working tree clean |
| Toolchain available | only Rust 1.100.1 stable installed; 1.85 MSRV verified by source inspection, not compiled on 1.85 in this offline environment |
| Optional Unicorn | not installed (`ModuleNotFoundError: unicorn`); optional test not re-run |

## First-review findings disposition

### F1 — MSRV / let-chains — **Resolved**

- `Cargo.toml:10-11` declares `edition = "2024"`, `rust-version = "1.85"`;
  `resolver = "3"` and edition 2024 are supported by Rust 1.85.
- Both let-chains were rewritten as nested `if let` blocks
  (`crates/zac009-protocol/src/lib.rs:274-281`, `:321-328`). No remaining
  let-chain (`if let ... &&`) or other post-1.85 language/API feature found in
  the workspace (`div_ceil`, `u16::try_from`, `matches!`, etc. are older than 1.85).
- Toolchain policy is now documented in
  `docs/architecture/ADR-0001-workspace-and-layering.md:32-38`: `stable` channel
  tracks current development (1.100.1 used), source must stay 1.85-compatible,
  and a 1.85 CI check is required once that toolchain is available.
- Residual: only Rust 1.100.1 is available offline here, so 1.85 compatibility
  is verified by inspection, not by an actual 1.85 compile.

### F2 — Fixture manifest schema vs ADR-0004 / roadmap — **Resolved**

- Schema now matches ADR-0004: `schema: "zac009-fixture-manifest/1"`,
  `schema_version: "1.0.0"` (`fixtures/manifest.json:2-3`), canonical
  `provenance` on all 73 fixtures, 6 metadata fixtures and 25 protocol fixtures
  (zero `source` keys remain), and all entries carry structured
  `firmware_version`, `mode`, `block`, `record`, `raw_values`, `test_ids`
  (nulls explicitly documented in `ADR-0004-fixture-provenance.md:20-21`,
  `:25-29` and manifest note at `fixtures/manifest.json` notes).
- Structured values are supported by per-entry provenance (e.g. mode 2/4 for
  exports/preset, block 2/7 for polarity/TEST-009 artifacts, TEST IDs where
  applicable); nullable fields use `null`, not guessed values. No fabricated
  values observed.
- All hashes/sizes still match actual files; `scripts/check_fixtures.py` guards
  this in `scripts/ci.sh`. Add-only structured fields and `source`→`provenance`
  unification break no in-repo consumer (no code reads `fixtures/manifest.json`
  except the new checker).
- Minor nit (non-blocking): ADR-0004 `:17-20` says each fixture/metadata/protocol
  entry has `kind`, but protocol entries use `protocol`/`direction` instead
  (e.g. `fixtures/manifest.json:1342`). The checker intentionally does not
  require `kind` on protocol entries; wording could be clarified in a later
  ADR edit. Also `generated_at`/`worktree_branch`/`source_commit`
  (`fixtures/manifest.json:4,7-8`) still describe the original generation
  snapshot; the schema amendment is instead recorded in the notes correction log.

### F3 — Tracked `export-01/manifest.json` indexing and preservation exception — **Resolved**

- `python-zac009/export-01/manifest.json` is indexed in `metadata_fixtures[]`
  with correct size (8147) and sha256
  (`923a80c76aa427afce6a65fc09f8621c21c05c222aabc3353d1f5c874a422f89`);
  provenance/limitations identify it as preserved export metadata.
- ADR-0004 `:33-39` documents the explicit preservation exception for
  pre-existing legacy device identifiers (must not template new captures, must
  not be externally distributed unsanitized, provide sanitized copy if needed);
  the manifest note also documents it.
- No new secrets/identifiers were introduced by the fix commits: the export
  manifest bytes are unchanged since `55775e8`, and the new metadata entry does
  not embed serials/paths. Existing pre-existing historical docs under repo
  root and `python-zac009/docs/` still contain historical personal paths/serials
  by preservation policy; out of Phase 0 scope, but worth a later sanitization
  pass before external distribution.

### F4 — Stale `inspector_fixture.json` limitation — **Resolved**

- `metadata_fixtures[]` entry for `python-zac009/tests/inspector_fixture.json`
  now states `bank-04.bin` is tracked/verified with matching sha256, and
  retains `persisted_verified=false` semantics.
- Metadata file bytes/hash/size are unchanged vs `1481b15`; correction is
  recorded in the manifest notes correction log under ADR-0004 `:40-43`
  immutability rule.

### F5 — Evidence vocabulary alignment — **Resolved**

- ADR-0003 `:21-34` now lists `OFFLINE_EMULATED` as a core class and documents
  `SYNTHETIC` as an auxiliary fixture-source marker, matching
  `fixtures/manifest.json` `evidence_class_vocabulary.core` (same five classes)
  and `auxiliary_markers` (`SYNTHETIC` only). Usage counts are consistent:
  9 `SYNTHETIC` fixtures, 7 `OFFLINE_EMULATED` protocol entries.

### F6 — Inventory crate naming — **Resolved**

- `docs/architecture/python-sdk-inventory.md:359-372` and the migration table
  (`:382-407`) now use `zac009-protocol`, `zac009-transport`, `zac009-core`,
  `zac009-analysis`, `zac009-simulator`, `zac009-cli`, matching ADR-0001 and
  the workspace. No leftover `zac-*` names outside the historical first-review
  report quoting the old finding.

### F7 — Personal absolute paths in Phase 0 docs — **Resolved (scoped)**

- `phase-0-audit.md:20` and `python-sdk-inventory.md:66` now use generic
  descriptions; the first review report's path examples were redacted to
  `<home>/...` (only those three lines changed; substantive findings intact).
- No personal absolute paths remain in `docs/architecture/` (excluding
  placeholder `<home>`), `fixtures/manifest.json`, `scripts/`, `crates/`, or
  root `README.md`. Pre-existing historical reports elsewhere in the repo were
  not modified (preservation policy; see F3 residual note).

### F8 — Audit/task-board accuracy — **Resolved, with one low-severity residual**

- Verified: clean worktree Python baseline `308 OK (skipped=7)`; inventory line
  count `644` matches `wc -l`; optional Unicorn `OK (skipped=2)` claim is now
  explicitly scoped as a prior lead observation, not independently reproduced
  (matches this environment where `unicorn` is absent); task board P0-06 `DONE`
  with the verified clean-worktree baseline and P0-08 `IN_REVIEW` pending this
  re-review; audit exit-gate final reviewer-acceptance box remains unchecked
  until sign-off.
- **Low residual (non-blocking):** Rust test count in the docs is stale after
  `e68ae90` added a seventh protocol test. Actual suite at HEAD is **8 tests**
  (7 protocol + 1 transport), whereas `phase-0-audit.md:90` says the protocol
  crate has `6 tests` and `task-board.md:17` says `7 tests`. Historical
  `phase-0-audit.md:137` (`6+1` at `1481b15`) is accurate for that commit.
  Recommend correcting the two current-status lines in a follow-up docs edit;
  it does not affect code, safety, evidence or architecture acceptance.

### F9 — Non-blocking transport/protocol notes — **Resolved**

- ADR-0002 `:64-73` documents the cancellation boundary (close cannot interrupt
  a blocking `receive`; Phase 1/2 must implement/test cancellation token or
  pollable handle) and the relation between `MAX_PAYLOAD` (65,535 wire u16
  limit) and `MAX_MESSAGE_BYTES` (4096 transport job bound), with core adapters
  rejecting oversized requests before send.
- `crates/zac009-protocol/tests/frame.rs:145-176` adds coverage for
  `PayloadTooLarge`, short-input `BadSyncOrTruncatedHeader`,
  `PayloadExceedsBound` (both constructor paths), and nonzero padding in a
  multi-report frame. All pass.

## Check for regressions introduced by fixes

- No JSON schema break for in-repo consumers: `source`→`provenance` and added
  fields are reflected in ADR-0004 and `scripts/check_fixtures.py`; no other
  code parses `fixtures/manifest.json`. Fixture binaries and Python reference
  are untouched; export manifest internal hashes remain valid.
- `scripts/ci.sh` runs cleanly (exit 0), includes the fixture checker, and keeps
  Unicorn optional/gated by `EMULATOR_PYTHON`; no network or hardware usage.
- Only documentation misclaim found is the stale Rust test count in F8; all
  other counts/claims checked match independently observed results.
- No hardware/HID/USB/UART operations, no firmware/EEPROM writes, no new
  credentials or captures were introduced by the fix commits.

## Blocking issues

None.

## Residual risks / notes (non-blocking)

- Rust 1.85 compatibility was not compiler-verified offline (only 1.100.1
  installed); ADR-0001 records the required 1.85 CI check.
- Stale Rust test counts at `phase-0-audit.md:90` and `task-board.md:17`
  (actual 8 tests); ADR-0004 `kind` wording for protocol entries; manifest
  `generated_at`/`source_commit` reflect original generation rather than the
  schema-amendment commit. All documentation-only.
- License remains an owner decision; `publish = false` prevents publication.
- Only Linux exercised; hardware gates H1/H2 remain `NOT_REQUESTED` and require
  explicit owner approval; `persisted_verified=false` / `UNKNOWN` semantics
  (r31[6], r34, r35) must remain preserved in Phase 1.
- Pre-existing historical repo documents outside `docs/architecture/` still
  contain personal paths/legacy device identifiers; preserved intentionally,
  should be sanitized before any external distribution.

## Verdict

**PASS.** All blocking first-review findings (F1–F3) and documentation/schema
alignments (F4–F7, F9) are resolved; Phase 0 exit-gate evidence is verified
offline and no safety/security/architecture blocker remains. **Phase 0 may
proceed to Phase 1 offline work.** Hardware gates H1/H2 remain unauthorized and
NOT_REQUESTED; no hardware operation is authorized by this review.
