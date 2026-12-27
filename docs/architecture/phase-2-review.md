# ZAC Studio — Phase 2 Independent Review (P2-04)

- **Branch / base:** `feat/zac-studio-p2-review` at `004e236`
  (`docs: record integrated CLI and start Phase 2 review`).
- **Reviewer:** independent QA / reviewer (P2-04).
- **Date:** 2026-12-27.
- **Scope:** Phase 2 offline deliverables at `004e236`: `zac009-simulator`,
  `zac009-cli`, `zac009-usb`, related docs/READMEs, Phase 2 exit gate
  P2-offline, roadmap §6, §2.3 safety semantics and Phase 1/ADR constraints.
- **Environment:** offline only. No hardware, HID, USB, UART, device-node,
  network, firmware/EEPROM or Python SDK operation was performed. H1 and H2
  remain unauthorized.

## Verdict: **CHANGES REQUIRED**

The Phase 2 offline implementation is substantially complete and the gates
pass, but the CLI's automation-facing JSON for the simulator scenarios
reports inaccurate top-level write state (**F1**, High). Fix F1, re-run the
gates and re-review before accepting the Phase 2 offline exit gate. The
remaining findings are Medium/Low consistency and labeling issues.

**Phase 2 offline exit gate is NOT accepted yet.** Phase 3 offline should not
start until the fix and re-review complete. Hardware gates H1/H2 remain
**NOT_REQUESTED / unauthorized**.

## Findings

### F1 — High: simulator scenarios report misleading top-level `writes_performed` / `a1_frames`

**Evidence**

- `crates/zac009-cli/src/render.rs:47-58` — `base_success()` always seeds
  `"writes_performed": false` and `"a1_frames": 0`.
- `crates/zac009-cli/src/scenario.rs:297-319` — `run_roundtrip()` starts from
  `base_success("simulator")`, overrides top-level `a1_frames` at line 303
  (actual `2`), but never overrides top-level `writes_performed`. The nested
  `result` at lines 305-316 says `writes_performed: true`.
- `crates/zac009-cli/src/scenario.rs:618-637` — `run_faults()` starts from
  `base_success("simulator")` and sets neither top-level `writes_performed`
  nor `a1_frames`/`a2_frames`; the three cases (lines 532-568) actually send
  A1 frames (`2`, `2`, `1`; total `5`) and A2 frames (`8`, `8`, `5`; total
  `21`), and two cases mutate live RAM before restore.
- Observed CLI output at `004e236`:
  - `simulator --scenario roundtrip`:
    `"writes_performed": false`, `"a1_frames": 2`,
    `"result": {..., "writes_performed": true}`,
    `"simulator_state": {"pending_flush": true, ...}`.
  - `simulator --scenario faults`:
    `"writes_performed": false`, `"a1_frames": 0`, no top-level
    `a2_frames`, while cases report `a1_frames` `2/2/1` and
    `mutation_observed_in_readback` `true/true/false`.
- `crates/zac009-cli/tests/cli.rs:904-973` asserts only roundtrip top-level
  `a1_frames` and nested `result` fields; it does not assert top-level
  `writes_performed` or the faults scenario's aggregate top-level frame
  counts. This is how the contradiction slipped through.

**Impact:** Yes — this is contradictory and misleading for Hermes/automation.
A consumer reading top-level `writes_performed`/`a1_frames` (the contract
documented in `crates/zac009-cli/README.md:66-73,159-181`) would conclude no
writes occurred in the roundtrip scenario and zero A1 frames in the faults
scenario. The nested values are correct, but automation commonly reads the
top-level envelope.

**Fix:** Remove the misleading write/frame defaults from `base_success()` or
make every command set them explicitly. In `run_roundtrip()`, set top-level
`writes_performed: true` and the actual counts (or expose unambiguous fields
such as `write_frames_sent` and `state_mutated`). In `run_faults()`, aggregate
top-level `a1_frames`/`a2_frames` from the cases (or report them under an
explicit `cases_a1_frames`/`cases_a2_frames`) and set top-level
`writes_performed: true` with the caveat that writes are simulator RAM only.
Add CLI tests asserting top-level consistency for both scenarios.

### F2 — Medium: fixture-selection flags are silently ignored by commands that do not load fixtures

**Evidence**

- `crates/zac009-cli/src/args.rs:54-59,65-95` accepts `--fixture-dir`,
  `--fixture-bank03` and `--fixture-bank04` as global options for every
  command.
- `crates/zac009-cli/src/commands.rs:158-203` (`devices`),
  `crates/zac009-cli/src/commands.rs:695-755` (`diff`) and
  `crates/zac009-cli/src/commands.rs:757-795` (`validate-preset`) parse and
  accept these options but never call `load_fixtures()`.
- `--log-output` is explicitly rejected for offline commands
  (`reject_offline_log_output`, `commands.rs:140-152`), but fixture options
  are not.
- Observed at `004e236`:
  - `devices --fixture-dir /nonexistent` → exit `0`, `ok: true`.
  - `diff a.zacdev a.zacdev --fixture-dir /nonexistent` → exit `0`,
    `ok: true`.
  - `validate-preset a.zacdev --fixture-dir /nonexistent` → exit `0`,
    `ok: true`.

**Impact:** Global-option contract is inconsistent. Automation supplying a
mistyped or missing fixture path to `devices`/`diff`/`validate-preset` gets a
silent success instead of the documented exit-3 fixture error, while the same
flag on session commands is validated and rejected.

**Fix:** Either reject fixture options on commands that do not use them (exit
2, matching the `--log-output` policy), or load/validate them consistently and
document the behavior. Add tests for all three commands.

### F3 — Low: `--transport usb` error envelope labels the transport as simulator

**Evidence**

- `crates/zac009-cli/src/error.rs:91-96` unconditionally emits
  `"simulated": true`, `"transport": "simulator"` for every error.
- `crates/zac009-cli/src/commands.rs:101-115` returns this envelope for
  `--transport usb` (observed: `requested_transport: "usb"`,
  `"transport": "simulator"`, exit 5).
- `crates/zac009-cli/README.md:66-68` explicitly documents that all results
  including errors carry these fields.

**Impact:** Low/misleading. The requested transport was USB and no simulator
session ran; an automation consumer keying on `transport` may misclassify the
unsupported-transport error as a simulator result. Exit 5 and
`hardware_access: false` remain correct.

**Fix:** Use a neutral/`value: "none"` or `"unsupported"` transport label (or
omit `transport`) for pre-transport errors, while keeping
`requested_transport: "usb"`; update README/error tests accordingly.

### F4 — Low: `diagnostics` lists the nominal PEQ response model as supported but the CLI exposes no command/field for it

**Evidence**

- `crates/zac009-cli/src/commands.rs:1242-1253` includes
  `"nominal RBJ PEQ response model (labeled nominal-unmeasured, not measured
  hardware response)"` in the CLI `supported` array.
- The command dispatch list (`commands.rs:122-137`) has no PEQ-response
  command or option; the model exists only as the `zac009-simulator`
  `peq_response` library API and its tests
  (`crates/zac009-simulator/src/peq_response.rs`,
  `crates/zac009-simulator/tests/peq_response.rs`).

**Impact:** Low; minor overclaim in diagnostics JSON. The model itself is
correctly labeled nominal/unmeasured and tested.

**Fix:** Add a CLI surface for nominal PEQ response (e.g. `simulate-peq` or a
`read-channel` modeled-response section), or relabel the diagnostics entry as
a workspace/library capability rather than a CLI command.

### F5 — Low: `writes_performed` on error enrichment conflates frame-sent with state-mutated

**Evidence**

- `crates/zac009-cli/src/commands.rs:49-57` sets `writes_performed` to
  `a1_frames > 0` for policy errors.
- A pre-dispatch simulator timeout sends/schedules an A1 frame without mutating
  device state (see `scenario.rs:595-601`, where the timeout case explicitly
  has `mutation_observed_in_readback: false` but `a1_frames: 1`).

**Impact:** Low today because the CLI has no fault-injection flag for
`apply`; it becomes misleading if fault injection is exposed. Fix: define
`writes_performed`/`a1_frames` semantics explicitly (e.g. distinguish
`write_frames_sent`/`writes_attempted` from `state_mutated`), or document that
`writes_performed` means "an A1 frame was sent" and report mutation
separately.

## Gate and hygiene results

All commands ran offline from the worktree root.

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings` | exit 0 |
| `cargo test --workspace --offline` | **182 passed, 0 failed, 0 ignored** (doc-tests 0) |
| `cargo test --workspace --all-features --offline` | 183 passed, 0 failed, 0 ignored (USB feature test adds 1) |
| `cargo test -p zac009-usb --offline` | 18 passed |
| `cargo test -p zac009-usb --offline --features hidapi` | 19 passed |
| `python3 scripts/check_fixtures.py` | `fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries`, exit 0 |
| `PYTHON_BIN=python3 ./scripts/ci.sh` | exit 0; Python **308 tests OK (skipped=7)**; Rust fmt/clippy/test pass |
| `git diff --check` | exit 0 |
| `git diff --stat 004e236 -- python-zac009 fixtures scripts` | empty — no Python/fixture/script changes |
| Third-party dependencies | none; `Cargo.lock` contains only the six workspace crates |
| `unsafe` | none; crates use `#![forbid(unsafe_code)]` / workspace lint `unsafe_code = "forbid"` |
| Tracked `.scratch`/`target` | none (`.scratch/` is ignored) |
| New personal paths/secrets in Phase 2 diff | none; Phase 2 added only negative `/home/` assertions in tests; pre-existing historical root scripts/reports retain author-local paths as previously documented preservation exceptions |

Per-suite `cargo test --workspace --offline` counts:

| Crate | Suites | Total |
|---|---|---|
| `zac009-cli` | lib 6, main 0, `tests/cli.rs` 11 | 17 |
| `zac009-core` | lib 3; channel 3, crossover 5, evidence 6, globals 6, output 9, peq 9, plan 13, remediation 10, routing 7, session 8, time_alignment 5 | 84 |
| `zac009-protocol` | lib 0; frame 7, requests_responses 17 | 24 |
| `zac009-simulator` | lib 0; device_transport 15, fixtures 5, peq_response 6, session 12 | 38 |
| `zac009-transport` | lib 0; transport 1 | 1 |
| `zac009-usb` | lib 0; usb_adapter 18 | 18 |
| **Total** | | **182** |

Note: the prompt's approximate `~164+` matches Phase 2 completion at P2-02
(164); P2-03 added the 18 USB adapter tests, producing 182 at `004e236`.

## Focus-area assessment

### 1. Simulator fidelity — PASS (no fidelity defect found)

- `SimulatorDevice` dispatch read/write paths, slot/group/index/selector
  validation, `0x52` error frames, version/global/block replies and ACK
  construction match `python-zac009/zac009_sdk/mock_dsp.py`.
- Bank04/global dirty masks, explicit `flush_eeprom()`, power-cycle
  `reload_from_eeprom()`, diagnostics-only Bank03, default globals and the G1
  gate-byte serialization (`gate == 0` forces byte 0 to 0, explicitly labeled
  modeled static-analysis serialization, not DSP proof) match the reference.
- Fault semantics match the Python reference for `nack`, `timeout`,
  `disconnect`, `bad_checksum`, `bad_echo`, `malformed_length`, `corrupt_read`
  and `drop_report`, including `target`, `skip`, `after_write`, post-dispatch
  write mutation, lost ACKs, corrupted readback, and pre-dispatch timeout.
  Tolerated differences are documented in `crates/zac009-simulator/src/lib.rs`
  (structured `Protocol` error on bad host reports vs Python silent drop;
  timestamp-free deterministic logs; no duplicate high-level Python client
  facade/Unicorn harness).
- Fixture loading verifies exact size/SHA-256 and rejects device/proc/sys,
  symlink and non-regular paths. The three tracked fixture hashes match
  `fixtures/manifest.json` (`export-01/bank-03.bin`,
  `export-01/bank-04.bin`, `preset-mode4/bank-04.bin`), and the Rust metadata
  provenance/limitations strings are asserted against the manifest.
- `peq_response` matches the Python RBJ peaking-biquad model, octave-Q
  mapping, raw bandwidth decoding, validation boundaries and TEST-013
  goldens; labels are explicitly `nominal-unmeasured` /
  `INFERRED_NOMINAL_MODEL` / `measured = false`. No measured-audio claim is
  made.
- `SimulatorTransport` exposes `IS_SIMULATOR == true` and serial
  `ZAC009-SIMULATOR`; no hardware/HID/USB/UART/network/device-file path exists
  in the crate.

### 2. CLI safety and UX — CHANGES REQUIRED (F1; plus F2–F5)

- Read-only defaults, version-only `info` session, zero-A1 dry-run `plan`,
  exact-plan-ID `apply`, explicit `--confirm`, ACK/readback/DSP/persistence
  separation, simulator discriminator and exit codes 0–5 behave as documented.
- Probes (75-command matrix plus edge probes under untracked `.scratch/`)
  confirmed valid single-document JSON, all results carry
  `simulated: true`/`transport: "simulator"` (see F3 for the USB error
  nuance), no leaked workspace/personal paths in default outputs, and
  deterministic plan IDs across separate `plan`/`apply` processes.
  - `plan`: A1 frames `0`, A2 frames `2`; log confirms zero A1.
  - `apply`: exact confirm succeeds, `ack_received: true`,
    `readback_matches: true`, `dsp_effect_verified: false`,
    `persisted_verified: false`, `writes_performed: true`, A1 frames `1`,
    dirty block `[2]`, `pending_flush: true`, live/eeprom hashes differ.
  - `apply --restore-snapshot`: restore plan/apply works with a differing
    `ZACBLK01` target; wrong block → exit 4 `snapshot_mismatch`; same-state
    restore → exit 4 `no_change`.
  - Missing/mismatched confirmation → exit 4 with zero A1 frames; missing/
    corrupt fixtures and snapshots → exit 3; usage errors → exit 2;
    `--transport usb` → exit 5 with no log file/hardware access.
- `validate-preset` correctly separates policy/codec errors (exit 1) from
  informational UNKNOWN/unsupported notes (e.g. r34–r36, r31 bytes 6..7,
  r32 codes, PEQ pad) and globals warnings; valid fixture snapshots validate
  with 0 errors.
- `snapshot`/`diff` handle `ZACDEV01`/`ZACBLK01`, block subsets, missing-block
  differences, byte/record/metadata diffs and type mismatches correctly; diff
  returns exit 1 for differing snapshots.
- Documented limitation (not a finding): each CLI process starts from fresh
  fixture state, so cross-process `apply` then `read-channel` cannot observe
  the simulator mutation; the full read/plan/apply/readback/restore roundtrip
  is demonstrated in-process by `simulator --scenario roundtrip` and by
  apply's own readback. Plan IDs are deterministic across processes because
  session IDs start from 1 in each fresh process; predecessor binding still
  rejects stale states.
- Crate docs/READMEs match observed behavior except the findings above.

### 3. USB adapter boundary — PASS (offline boundary; native backend deferred)

- No native backend, hidapi dependency, OS HID API, `unsafe`, process spawn,
  `/dev`/sysfs access or auto I/O exists; `NoNativeBackend` and the
  feature-gated `hidapi` placeholder return structured
  `HidError::Unsupported`, and mock tests cover only in-memory behavior.
- `ExpectedUsbConfig` defaults to VID `0x0483`, PID `0x5750`, interface `0`,
  64-byte payload, no report ID; `validate()` rejects non-64 sizes and
  explicit report ID 0; `validate_device()` rejects wrong VID/PID/interface/
  report size before backend `open`, and post-open handle info is revalidated.
- Enumeration filters without opening; uniqueness is required; single-owner
  `&mut self` lifecycle, idempotent close, closed/disconnected rejection,
  no retries, and write-fault latching after ambiguous send are implemented and
  tested (18 tests default, 19 with `hidapi`).
- `IS_SIMULATED == false` and `TransportKind::UsbHid` are explicit; docs make
  no false hardware-validation claims.
- **Acceptability of deferring native hidapi for P2-offline:** acceptable.
  The P2-offline gate does not require a live HID backend; H1 is optional
  until owner approval, the crate fails closed, and
  `docs/architecture/phase-2-usb-adapter.md` + `crates/zac009-usb/README.md`
  explicitly document the dependency/license/offline-build blocker, OS
  permission guidance (least privilege, no `chmod 777`/root, Windows no
  elevation/driver swaps, macOS IOKit/TCC caveat) and the read-only H1
  verification checklist. Native USB functionality is not delivered or
  claimed; H1/H2 remain unauthorized.

### 4. Exit gate P2-offline — disposition

| Gate item | Disposition |
|---|---|
| CLI and simulator complete read/plan/apply/readback/restore roundtrips | **Met functionally, not accepted due F1.** CLI roundtrips work with documented fresh-process state; simulator roundtrip performs all steps and verify/restore; top-level scenario JSON must be corrected before acceptance. |
| Verified no auto physical I/O | **Met.** Simulator-only CLI; `--transport usb` exits 5 before any I/O; USB crate fail-closed `Unsupported`; no OS/HID/native/third-party code; source inspection and offline probes show no device access. |
| Tests cover missed ACK and partial errors | **Met.** Simulator/session tests cover dropped ACK (`drop_report` write → `WriteUnknownAfterTimeout`), corrupted ACK (`bad_checksum`/`bad_echo`/`malformed_length` → `AckRejected`), corrupted readback, precondition read failure, disconnect, multi-report partial drop, and explicit readback recovery; core remediation tests cover stepwise restore partial failure; CLI `faults` scenario covers corrupted ACK, missed ACK after mutation and pre-dispatch timeout. CLI faults are single-record; multi-record partial restore remains in core tests. |
| Windows/macOS/Linux instructions | **Met (documented; only Linux simulator run was executed).** CLI README covers Linux/macOS/Windows simulator use and Windows atomic-replace fallback; USB docs cover per-OS least-privilege guidance and H1 checks; no broad permission instructions. Windows/macOS runtime behavior is untested and explicitly caveated. |
| No auto physical I/O / hardware gates H1/H2 unauthorized | **Met.** Docs consistently mark H1/H2 NOT_REQUESTED/unauthorized; no hardware operation was performed in this review or Phase 2 commits. |
| USB adapter boundary and native-backend deferral | **Met for P2-offline** with explicit H1 blocker/checklist; native OS backend deferred as documented. |

## Limitations of this review

- All verification was offline on Linux; no real ZAC-009, HID, USB, UART,
  `/dev/hidraw`, wiring, firmware or EEPROM interaction was performed. H1/H2
  were not requested or attempted.
- No syscall tracer was used to prove the absence of OS calls; the conclusion
  is based on source/dependency inspection and observed behavior of all
  commands and tests (no OS/HID APIs, process spawns or third-party crates in
  the Phase 2 crates).
- Windows and macOS instructions were reviewed for accuracy/least privilege
  but not executed on those platforms.
- Historical root scripts/reports preserve pre-existing author-local paths;
  Phase 2 changes added no personal paths or secrets.
- Probe artifacts were created only under untracked `.scratch/` and are not
  committed.

## Required follow-up

1. Fix **F1** (prefer also **F2** and clarify **F3–F5**), add regression tests
   for top-level scenario summaries and fixture-flag handling.
2. Re-run `cargo fmt`, clippy (default + all-features), workspace tests,
   `scripts/check_fixtures.py`, `PYTHON_BIN=python3 ./scripts/ci.sh` and
   `git diff --check`.
3. Request re-review of the fix commit. On PASS, record Phase 2 offline exit
   gate acceptance and allow Phase 3 offline work to start. Keep H1/H2
   unauthorized until separate owner approval.
