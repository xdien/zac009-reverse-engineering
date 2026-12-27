# ZAC Studio — Phase 2 Independent Re-review r2 (after F1–F5 remediation)

- **Branch / HEAD:** `feat/zac-studio-p2-review-r2` at `c1a569a`
  (`docs: record Phase 2 remediation and request re-review`), base `c1a569a`.
- **Remediation under review:** `0ff5b64`
  (`fix(cli): correct scenario accounting, fixture flags, error labels`) against
  `7b8eb3e` (`docs: complete Phase 2 independent review (changes required)`) and
  the findings F1–F5 in `docs/architecture/phase-2-review.md`.
- **Reviewer:** independent QA / reviewer (P2-04 re-review r2).
- **Date:** 2026-12-27.
- **Scope:** Phase 2 CLI remediation and Phase 2 offline exit gate (P2-offline).
  Changed files since `7b8eb3e`: `crates/zac009-cli/**` (README, `src/commands.rs`,
  `src/error.rs`, `src/render.rs`, `src/runtime.rs`, `src/scenario.rs`,
  `tests/cli.rs`, `tests/common/mod.rs`) plus `docs/architecture/task-board.md`
  (lead). No changes under `python-zac009/`, `fixtures/`, `scripts/`, root
  `Cargo.toml`/`Cargo.lock`, or any other crate.
- **Environment:** offline only on Linux. No hardware, HID, USB, UART,
  `/dev/hidraw*`, OS USB enumeration, network, firmware/EEPROM write, Python SDK
  edit, push or history rewrite was performed. H1 and H2 remain unauthorized.

## Verdict: **PASS**

F1–F5 are resolved with regression tests, all required gates pass independently,
and no blocking/high/medium regressions were found. Residual items are Low and
non-blocking (listed separately below).

**Phase 2 offline exit gate is ACCEPTED.** Phase 3 offline work may start.
Hardware gates **H1/H2 remain NOT_REQUESTED / unauthorized** until separate
owner approval; this acceptance covers offline simulator/CLI scope only.

## Finding verification

### F1 — Resolved: simulator scenario top-level accounting is consistent

**Code**
- `crates/zac009-cli/src/render.rs:45-88` — `base_success()` no longer seeds
  `writes_performed`/`a1_frames`; every command calls `set_write_accounting()`,
  which derives `writes_performed` from `a1_frames > 0` and sets `a2_frames` and
  `state_mutated` explicitly.
- `crates/zac009-cli/src/scenario.rs:297-330` — `run_roundtrip()` sets
  top-level and nested `result` accounting from the actual log counts
  (`a1_frames`, `a2_frames`) and observed mutation.
- `crates/zac009-cli/src/scenario.rs:645-692` — `run_faults()` aggregates
  per-case `a1_frames`/`a2_frames` and mutation/restore counts to top level and
  repeats totals in `result`.

**Independent CLI probes (`target/debug/zac009`, offline)**
- `simulator --scenario roundtrip` → exit 0:
  top-level `writes_performed: true`, `a1_frames: 2`, `a2_frames: 9`,
  `state_mutated: true`, `state_restored_to_snapshot: true`,
  `simulator_state.pending_flush: true`; nested `result` repeats
  `writes_performed: true`, `state_mutated: true`, `a1_frames: 2`,
  `a2_frames: 9`. No top-level/nested contradiction.
- `simulator --scenario faults` → exit 0:
  top-level `writes_performed: true`, `a1_frames: 5`, `a2_frames: 21`,
  `state_mutated: true`, `mutation_observed_case_count: 2`,
  `restore_applied_case_count: 2`,
  `final_state_matches_original_case_count: 3`; nested `result` repeats
  `writes_performed: true`, `state_mutated: true`, `a1_frames: 5`,
  `a2_frames: 21`, `mutation_observed_case_count: 2`,
  `restore_applied_case_count: 2`.
  Per-case: `corrupted_ack_bad_checksum` `2/8`, mutation `true`, restore `true`;
  `missed_ack_after_mutation_drop_report` `2/8`, mutation `true`, restore `true`;
  `timeout_before_dispatch_no_reply` `1/5`, mutation `false`, restore `false`.
  Case sums equal top-level totals; `state_mutated == any(mutation_observed_in_readback)`.
- All commands probed (`devices`, `info`, `read-channel`, `snapshot`, `diff`,
  `validate-preset`, `plan`, `apply`, `simulator` both scenarios, `diagnostics`)
  carry all four top-level accounting fields and satisfy
  `writes_performed == (a1_frames > 0)`; offline commands report `0/0/false/false`.
  `plan` log had 0 A1 frames; `apply` reported `a1_frames: 1`,
  `writes_performed: true`, `state_mutated: true`.

**Contract/tests**
- `crates/zac009-cli/README.md:88-102,211-235` and `HELP_TEXT` define
  `writes_performed` as "at least one A1 write-request frame was sent (an
  attempted write, including timeout/corrupted-ACK attempts)" and
  `state_mutated` as observed change during the command (not necessarily final
  state) / `null` when unknown. Observed outputs match the documented values
  (roundtrip `2/9/true/true`, faults `5/21/true/true`).
- `crates/zac009-cli/tests/cli.rs:936-1059` asserts top-level, nested `result`
  and per-case aggregates for both scenarios; `all_commands_report_consistent_write_accounting`
  (`tests/cli.rs:1179-1257`) asserts the invariant across every command.

### F2 — Resolved: fixture-selection flags rejected on non-fixture commands

**Code**
- `crates/zac009-cli/src/commands.rs:173-194` — `reject_fixture_options()`
  returns exit-2 `invalid_arguments` when `--fixture-dir`/`--fixture-bank03`/
  `--fixture-bank04` is supplied to a command that does not load fixtures.
- Called by `cmd_devices` (`commands.rs:203`), `cmd_diff` (`commands.rs:739`)
  and `cmd_validate_preset` (`commands.rs:801`). README global-option table and
  `HELP_TEXT` option-applicability section document the rejection.

**Independent CLI probes (offline)**
- Matrix of `devices`, `diff <a> <a>`, `validate-preset <a>` each with
  `--fixture-dir` (nonexistent and the valid `python-zac009/export-01`),
  `--fixture-bank03` (nonexistent and the real `export-01/bank-03.bin`),
  `--fixture-bank04` (nonexistent, real `export-01/bank-04.bin`, and
  `preset-mode4/bank-04.bin`): all 21 combinations exited **2** with
  `error.code: "invalid_arguments"`, message naming the option and command, and
  error envelope `simulated: false, transport: "none"`. No silent success.
- Tests: `fixture_options_rejected_on_commands_that_do_not_load_fixtures`
  (`tests/cli.rs:1259-1320`) covers all three commands and all three options
  with nonexistent and existing paths.

### F3 — Resolved: error envelope transport discriminator

**Code**
- `crates/zac009-cli/src/error.rs:18-109` — `CliError` defaults to
  `simulated: false, transport: "none"`; `.in_simulator()` sets
  `simulated: true, transport: "simulator"`. `runtime.rs` marks all session/
  plan/apply errors `.in_simulator()`; `read-channel` decode, snapshot encode
  and scenario errors are also marked `.in_simulator()`. Usage errors,
  `--transport usb`, offline-command errors, pre-session fixture/snapshot load
  errors and the pre-session apply missing-`--confirm` refusal remain neutral.

**Independent CLI probes (offline)**
- `--transport usb` (bare, with `devices`, after `info`, and with
  `devices --log-output .scratch/usb-should-not-exist.log`) → all exit **5**,
  `ok: false`, `simulated: false`, `transport: "none"`,
  `error.code: "unsupported_transport"`,
  `error.requested_transport: "usb"`, `error.hardware_access: false`,
  `error.os_hid_access: false`; no log file created.
- Usage errors (`bogus-command`, unknown option, invalid channel, missing args,
  invalid transport value, unknown scenario) → exit **2**,
  `simulated: false, transport: "none"`.
- Pre-session fixture/snapshot errors (`info --fixture-dir <missing>`,
  `diff <missing> <missing>`) → exit **3**, `simulated: false, transport: "none"`.
- Simulator policy error (`plan --record 34 ...`) → exit **4**,
  `simulated: true, transport: "simulator"`.
- Apply missing `--confirm` → exit **4**, `simulated: false, transport: "none"`;
  apply wrong `--confirm` → exit **4**, `simulated: true, transport: "simulator"`.
- Tests: `usage_errors_and_unsupported_transport` and
  `apply_confirmation_binding_and_success_flags` (`tests/cli.rs:146-222,711-835`)
  assert both discriminators; helper `assert_no_transport_error_discriminator` /
  `assert_simulator_error_discriminator` in `tests/common/mod.rs`; README lines
  66-78/151-159 and `HELP_TEXT` match observed behavior.

### F4 — Resolved: `diagnostics` PEQ model entry labels library capability

**Code**
- `crates/zac009-cli/src/commands.rs:1280-1291` — `supported` entry is now
  `"zac009-simulator library capability (no CLI command surface yet): nominal
  RBJ PEQ response model, labeled nominal-unmeasured and not a measured
  hardware response"`.

**Independent probe and test**
- `diagnostics` output contains only that entry for the PEQ model; the old
  overclaiming string `"nominal RBJ PEQ response model (labeled
  nominal-unmeasured, not measured hardware response)"` is absent. No
  `peq_response` reference/command exists in `crates/zac009-cli/src` or CLI
  README; the model is exposed only by `crates/zac009-simulator` (`pub mod
  peq_response`). Test `diagnostics_reports_state_and_deterministic_log`
  (`tests/cli.rs:1087-1102`) asserts the new wording and absence of the old
  entry. README lines 239-243/272-275 agree.

### F5 — Resolved: `writes_performed` vs `state_mutated` semantics defined

**Code and tests**
- `crates/zac009-cli/src/commands.rs:49-77,1440-1492` —
  `policy_error_accounting(a1_frames)` returns `state_mutated: false` when
  `a1_frames == 0` and `null` (unknown) when an A1 frame was sent (attempted
  write/possible pre-dispatch timeout/corrupted ACK); `writes_performed`
  remains `a1_frames > 0`. `enrich_policy_error()` applies this to all policy
  errors from `plan`/`apply`; the pre-session missing-`--confirm` refusal sets
  `false/0/false` explicitly.
- README lines 88-102/156-159 and `HELP_TEXT` state the attempted-write
  definition and separate `state_mutated` (`null` = unknown); the unit test
  `policy_error_accounting_uses_attempted_write_definition` and
  `error_envelopes_distinguish_pre_transport_and_simulator_context`
  (`commands.rs:1440-1492`) cover the zero and one-frame cases.
- Probed policy errors with zero A1 frames report
  `writes_performed: false, a1_frames: 0, state_mutated: false`. The CLI still
  exposes no apply fault-injection flag, so the `a1_frames > 0 → null` branch is
  unit-tested rather than end-to-end reachable via CLI (expected; see residual
  Low notes).

## Gate and hygiene results

All commands ran offline from the worktree root (no network/hardware):

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo clippy --workspace --all-targets --all-features --offline -- -D warnings
cargo test --workspace --offline
cargo test --workspace --all-features --offline
python3 scripts/check_fixtures.py
PYTHON_BIN=python3 ./scripts/ci.sh
git diff --check
```

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings` | exit 0 |
| `cargo test --workspace --offline` | **186 passed, 0 failed, 0 ignored** (doc-tests 0) |
| `cargo test --workspace --all-features --offline` | **187 passed, 0 failed, 0 ignored** (USB `hidapi` feature adds 1) |
| `python3 scripts/check_fixtures.py` | `fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries`, exit 0 |
| `PYTHON_BIN=python3 ./scripts/ci.sh` | exit 0; Python **308 tests OK (skipped=7)**; fixture manifest, reference checks (`172 limiter citation checks + 36 candidate rows + 10 pinned artifacts`, generator `--check` 7 outputs match) and Rust workspace fmt/clippy/test pass |
| `git diff --check` | exit 0 |
| `git diff --stat 7b8eb3e..HEAD` | 9 files changed, 730 insertions(+), 134 deletions(-): `crates/zac009-cli/**` (8 files) + `docs/architecture/task-board.md` (lead) |
| `git diff --stat 7b8eb3e..HEAD -- python-zac009 fixtures scripts Cargo.toml Cargo.lock crates/zac009-core crates/zac009-protocol crates/zac009-simulator crates/zac009-transport crates/zac009-usb` | empty — no Python/fixture/script/dependency/other-crate changes |
| Third-party dependencies | unchanged; none added in CLI remediation |
| Tracked `.scratch`/`target` | none (`.scratch/` ignored); probes kept under untracked `.scratch/` |
| Working tree | clean before report commit |

Per-suite counts for `cargo test --workspace --offline`:

| Crate | Suites | Total |
|---|---|---|
| `zac009-cli` | lib 8, main 0, `tests/cli.rs` 13 | 21 |
| `zac009-core` | lib 3; channel 3, crossover 5, evidence 6, globals 6, output 9, peq 9, plan 13, remediation 10, routing 7, session 8, time_alignment 5 | 84 |
| `zac009-protocol` | lib 0; frame 7, requests_responses 17 | 24 |
| `zac009-simulator` | lib 0; device_transport 15, fixtures 5, peq_response 6, session 12 | 38 |
| `zac009-transport` | lib 0; transport 1 | 1 |
| `zac009-usb` | lib 0; usb_adapter 18 (19 with `hidapi`) | 18 |
| **Total** | | **186** (187 all-features) |

Remediation added 4 Rust tests over `7b8eb3e` (CLI integration 11 → 13, CLI lib
6 → 8), matching the task board's P2-05 note (186/187; Python 308 skipped=7).

## Regression and safety assessment

- **Read-only defaults / safety gates:** unchanged and verified — `info` opens
  a read-only session (`write_policy: read-only`,
  `session.write_policy_allows_writes: false`); `plan` emits zero A1 frames
  (JSON `a1_frames: 0`, log count 0); `apply` requires explicit `--confirm`,
  wrong confirmation exits 4 with zero A1 frames in its log, and the matching
  confirmation reports `ack_received: true`, `readback_matches: true`,
  `dsp_effect_verified: false`, `persisted_verified: false`,
  `state_mutated: true`, dirty block `[2]`, `pending_flush: true`, and distinct
  live/EEPROM hashes.
- **Simulator fidelity / core / USB boundary:** no changes under
  `crates/zac009-simulator`, `zac009-core`, `zac009-protocol`,
  `zac009-transport` or `zac009-usb`; their 147 tests (including 18 USB adapter
  tests, 19 with `hidapi`) still pass. No hardware/HID/USB/UART/network path or
  new dependency was added to the CLI.
- **JSON validity / path hygiene:** every probed command and error emitted one
  parseable JSON document with no stderr; existing tests assert no workspace or
  personal absolute paths in default outputs/README.
- **README/help accuracy:** documented roundtrip (`a1_frames 2`, `a2_frames 9`)
  and faults (`a1_frames 5`, `a2_frames 21`, mutation cases 2) values match
  observed output; accounting, option applicability and error-discriminator
  sections match observed behavior.

## Residual Low items (non-blocking)

1. **Offline success envelopes retain `simulated: true, transport: "simulator"`**
   (`diff`, `validate-preset`). This was noted by r1 and remains, but is now
   explicitly documented (README line 66: success envelopes carry
   `"simulated": true`, `"transport": "simulator"`) and accompanied by
   `offline: true`, zero frame counts and `state_mutated: false`;
   `validate-preset` also reports `device_io: false` (`diff` omits
   `device_io`). Classified **Low / acceptable as documented** — an optional
   future refinement would use a neutral transport label or add
   `device_io: false` to `diff`. No hardware work is implied or requested.
2. **Local output/log I/O errors after a read-only simulator session**
   (e.g., `snapshot --output <directory>` or `--log-output <directory>`)
   report `simulated: false, transport: "none"`. This is consistent with "no
   transport-involved session operation", but README's error-discriminator
   enumeration does not explicitly mention output-write I/O errors. **Low /
   documentation nuance**; no hardware implication.
3. **Step-scoped trace fields in `simulator` output:** the `steps[].plan`
   object carries a local `"writes_performed": false` alongside
   `"a1_frames_so_far": 0`, while top-level and `result` correctly report
   `true`/2 (roundtrip) and totals for faults. Top-level contract is unambiguous
   and tested. **Low** clarity observation only.
4. **Latent policy-error accounting edge:** if a `simulator` scenario step ever
   failed with a `plan_error`/`apply_error` (policy, exit 4), `cmd_simulator`
   wraps it with `.in_simulator()` but does not enrich `writes_performed`/
   `a1_frames`/`state_mutated`; README says policy errors include those fields.
   Not reachable through normal tracked-fixture flows (all scenario tests and
   probes pass) and no CLI fault-injection flag exists for `apply`, so the
   F5 one-frame/null branch is unit-tested. **Low / latent**.
5. **F5 end-to-end reachability:** no CLI apply fault-injection flag exists;
   the `a1_frames > 0 → state_mutated: null` error path is covered only by the
   unit test. Consistent with the prior review's note; **Low** until fault
   injection is exposed.

## Exit gate P2-offline disposition

| Gate item | Disposition |
|---|---|
| CLI and simulator complete read/plan/apply/readback/restore roundtrips | **Met and accepted.** Roundtrip/faults scenarios, plan (zero A1) and confirmed apply (ACK/readback/restore evidence) verified offline; F1 top-level accounting now consistent with nested results and README. |
| Verified no auto physical I/O | **Met.** Simulator-only CLI; `--transport usb` exits 5 before any transport/log; no OS/HID/USB/UART/network/device-node access in CLI changes; no new dependencies. |
| Tests cover missed ACK and partial errors | **Met.** Existing simulator/core fault tests unchanged and passing; CLI `faults` scenario covers corrupted ACK, missed ACK after mutation and pre-dispatch timeout with explicit readback recovery. |
| Windows/macOS/Linux instructions | **Met (documented; Linux simulator run executed only).** README platform notes unchanged; Windows/macOS behavior remains untested/caveated. |
| No auto physical I/O / hardware gates H1/H2 unauthorized | **Met.** Docs and outputs consistently mark H1/H2 NOT_REQUESTED/unauthorized; no hardware operation performed. |
| USB adapter boundary and native-backend deferral | **Met for P2-offline.** USB crate unchanged; fail-closed boundary and H1 blocker/checklist remain as previously accepted. |

**Verdict: PASS.** The Phase 2 offline exit gate is accepted and Phase 3
offline work may start. Hardware gates H1/H2 remain NOT_REQUESTED/unauthorized.

## Limitations of this review

- Offline Linux-only verification; no real ZAC-009, HID, USB, UART,
  `/dev/hidraw`, firmware or EEPROM interaction was performed. H1/H2 were not
  requested or attempted.
- No syscall tracer was used to prove absence of OS calls; conclusions rest on
  source/dependency inspection, the unchanged crate boundaries and observed
  command/test behavior, offline throughout.
- Windows/macOS instructions were not executed on those platforms.
- Probe artifacts and logs were kept only under ignored `.scratch/` and are not
  committed.

## Required follow-up

None blocking for Phase 2 offline acceptance. The residual Low items above are
optional polish; any real device work remains gated on separate owner approval
for H1/H2.
