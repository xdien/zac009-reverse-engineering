# `zac009-cli` — headless `zac009` CLI (Phase 2, offline simulator mode)

Dependency-free Rust CLI (`std` + workspace crates only) exposing the ZAC-009
core/simulator workflows as one JSON document per command on stdout, with
stable exit codes for automation.

**Phase 2 safety scope:** only the in-memory simulator transport exists.
`--transport usb` is explicitly unsupported (exit 5) and performs **no**
OS/HID/USB/UART access, device enumeration, write, reset, save, mode selection
or probing. Hardware gates H1/H2 remain unauthorized; no hardware validation is
claimed. No third-party crates are used.

## Build and run

Supported toolchain: the workspace Rust toolchain (`rust-version = 1.85`,
workspace `Cargo.toml`; stable/host toolchain works). Linux is the tested
platform in this worktree; the code uses only portable `std` APIs and has no
native dependency.

```bash
cargo build -p zac009-cli --offline
cargo run -p zac009-cli --bin zac009 -- devices --pretty
# or run the built binary directly:
target/debug/zac009 devices
```

- **Linux/macOS:** the commands above apply directly; no device permissions or
  driver access are requested by simulator mode.
- **Windows:** use the same `cargo` commands from PowerShell/cmd. Atomic
  snapshot/log replacement falls back to remove-then-rename when the platform
  refuses to overwrite an existing target; snapshot scratch files are sibling
  `.<name>.tmp-<pid>` files.
- **Hardware caution (all platforms):** `--transport usb` always exits 5 in
  this phase; do not attempt to bypass it. H1/H2 hardware operations are
  unauthorized.

Tests (offline, no network/hardware):

```bash
cargo test -p zac009-cli --offline
```

## Global options

Options may appear before or after the command:

| Option | Meaning |
|---|---|
| `--transport simulator` | Default. Explicit in-memory simulator only. |
| `--transport usb` | Unsupported in this phase: exit 5, no OS/HID access. |
| `--pretty` | Pretty-print JSON. |
| `--json` | Accepted as a no-op (output is always one JSON document). |
| `--fixture-dir <dir>` | Load `<dir>/bank-03.bin` and `<dir>/bank-04.bin` as the tracked export-01 fixtures (hashes/sizes checked). Cannot combine with explicit bank paths. Only for commands that load fixtures (`info`, `read-channel`, `snapshot`, `plan`, `apply`, `simulator`, `diagnostics`); rejected with exit 2 for `devices`, `diff` and `validate-preset`. |
| `--fixture-bank03 <path>` | Explicit export-01 Bank03 fixture path. Only the given fixture is loaded. Same command applicability as `--fixture-dir`. |
| `--fixture-bank04 <path>` | Explicit Bank04 fixture path; hash must match tracked export-01 or `preset-mode4` fixture. Only the given fixture is loaded. Same command applicability as `--fixture-dir`. |
| `--log-output <path>` | For simulator-session commands (`devices`, `info`, `read-channel`, `snapshot`, `plan`, `apply`, `diagnostics`), write the deterministic simulator protocol log as JSONL (no timestamps). Rejected with exit 2 for all other commands. |

Default fixtures are `python-zac009/export-01/bank-03.bin` and
`python-zac009/export-01/bank-04.bin` resolved relative to the repository
worktree (outputs report manifest-relative paths/basenames, not absolute
paths). Explicit `--fixture-bank03`/`--fixture-bank04` never silently mix with
defaults: an omitted bank stays zero/unloaded and is noted in `fixture_note`.
Loading `preset-mode4/bank-04.bin` via `--fixture-bank04` labels the fixture
manifest mode `4` while runtime `mode` stays `null` (unknown).

Success envelopes carry `"simulated": true` and `"transport": "simulator"`.
Error envelopes use a transport discriminator that reflects whether an
in-memory simulator session actually ran:
- `simulated: true`, `transport: "simulator"` for errors from simulator
  session/protocol/plan/apply/scenario operations (including policy refusals
  and fixture-independent session failures).
- `simulated: false`, `transport: "none"` for usage errors (unknown
  option/command, invalid arguments, fixture options on commands that do not
  load fixtures), unsupported `--transport usb` (which exits 5 before any
  transport exists and keeps `error.requested_transport: "usb"` plus
  `hardware_access: false`), offline-command errors (`diff`/`validate-preset`
  file/decode errors), pre-session fixture/snapshot load errors and the
  `apply` missing-`--confirm` refusal (checked before a session opens).

Top-level device/preset `"mode"` is always `null` with
`"mode_status": "unknown"` because no verified mode mapping exists.
Simulator globals use `SimulatorDevice` defaults (`DEFAULT_GLOBALS` matching
the Python reference `MockDsp`), explicitly labeled as simulator defaults and
not a captured device read. ACK, RAM readback, DSP audio effect and EEPROM
persistence are distinct states: `dsp_effect_verified` and
`persisted_verified` are always `false`.

### Write/frame accounting semantics (all commands)

Every success envelope explicitly carries:

| Field | Meaning |
|---|---|
| `writes_performed` | **`true` iff at least one A1 write-request frame was sent to the transport** (an attempted write, including timeout or corrupted-ACK attempts). It does **not** prove ACK, RAM readback match, DSP audio effect, EEPROM persistence or device-state mutation. Always equal to `a1_frames > 0`. |
| `a1_frames` | Number of A1 write-request frames actually sent. |
| `a2_frames` | Number of A2 read-request frames actually sent. |
| `state_mutated` | `true`/`false` when the command observed whether simulated state changed during the command (not necessarily its final state; see restore/verify evidence), `null` when unknown. For `faults` it is `true` iff any simulated case observed mutation in readback/restore; for errors it is `false` only when `a1_frames == 0` and `null` when an A1 frame may have been sent without dispatch (for example a pre-dispatch timeout or corrupted ACK). |

Offline commands (`devices`, `diff`, `validate-preset`) report zero frames and
`writes_performed: false` truthfully. `base_success` does not seed accounting,
so every command populates these fields explicitly. Simulator writes mutate
simulated live RAM only; no automatic EEPROM flush occurs.

## Commands and examples

```bash
# 1. Logical simulator device identity (no hardware enumeration)
target/debug/zac009 devices

# 2. Read-only version-only session info + fixture/global provenance
target/debug/zac009 info

# 3. Read and decode one Bank04 output block (H1..H10)
target/debug/zac009 read-channel H3

# 4. Read-only snapshot capture (all 10 Bank04 blocks + globals)
target/debug/zac009 snapshot --output out/device.zacdev
# subset of blocks, or a single ZACBLK01 block snapshot:
target/debug/zac009 snapshot --output out/subset.zacdev --blocks 0,2,7
target/debug/zac009 snapshot --output out/block2.zacblk --block 2

# 5. Offline diff of ZACDEV01/ZACBLK01 files (exit 0 equal, 1 different)
target/debug/zac009 diff out/a.zacdev out/b.zacdev

# 6. Offline typed conservative validation (exit 0 valid, 1 invalid)
target/debug/zac009 validate-preset out/device.zacdev

# 7. Dry-run write plan (zero A1 frames)
target/debug/zac009 plan --block 2 --record 17 \
  --set-record e8034e0270000000
# explicit restore plan from a ZACBLK01 block snapshot:
target/debug/zac009 plan --restore-snapshot out/block2.zacblk \
  --block 2 --record 17

# 8. Apply: same selection + required --confirm <plan_id>
target/debug/zac009 apply --block 2 --record 17 \
  --set-record e8034e0270000000 --confirm <64-hex-plan-id>
target/debug/zac009 apply --restore-snapshot out/block2.zacblk \
  --block 2 --record 17 --confirm <64-hex-plan-id>

# 9. In-process explicit simulator scenarios
target/debug/zac009 simulator --scenario roundtrip
target/debug/zac009 simulator --scenario faults

# 10. Diagnostics / state / fixture hashes / optional protocol log
target/debug/zac009 diagnostics --log-output out/diag.jsonl
```

### Output/behaviour notes

- **All outputs** are a single JSON document on stdout (compact by default,
  `--pretty` optional). Errors are
  `{"ok":false,"simulated":<bool>,"transport":"simulator"|"none","error":{"code":...,
  "message":...,"exit_code":...}}` with a nonzero exit code. See the error
  transport discriminator contract above (`simulated: false,
  transport: "none"` for pre-transport/usage/offline errors; `simulated: true,
  transport: "simulator"` for simulator session errors). Policy errors also
  include `writes_performed`, `a1_frames` and `state_mutated` with the same
  semantics as success envelopes.
- **`devices` / `info` / `diagnostics`** show simulator identity
  `0483:5750`, firmware `MLPH-EV1.03`, serial `ZAC009-SIMULATOR`, state
  `ready`, `mode: null`, fixture SHA-256/provenance and default-globals
  provenance. `info` opens a read-only session that performs only the version
  read (`A2/09/04`); no block/global write occurs.
- **`read-channel`** decodes and returns raw record hex plus typed values for
  r31 output (enable/polarity/gain/time alignment), PEQ r00..r30, r32
  crossover frequencies/codes, r33 routing lanes and raw read-only r34..r36,
  with per-field evidence classes, encoding classes, UNKNOWN/unsupported notes
  and field-evidence metadata. Invalid channel arguments exit 2.
- **`snapshot`** writes `ZACDEV01` (`DeviceSnapshot::encode`) or `ZACBLK01`
  (`BlockSnapshot::encode`) via a sibling temporary file and rename; missing
  parent directories are created. JSON includes `path`, file `sha256`, `size`,
  `blocks`, nested metadata, `mode: null`, `simulated: true`.
- **`diff`** compares decoded snapshots offline: byte and record differences
  (`block`, `record`, offsets, old/new hex), block-set differences, globals,
  and metadata differences. Exit 0 means equal; 1 means differences; malformed
  or wrong-type/missing snapshot files exit 3.
- **`validate-preset`** performs typed conservative validation across Bank04
  records/globals with no device I/O: PEQ candidate/software bounds, r31
  enable/polarity/gain/time policy windows, r32 frequency bounds, r33
  conservative lane values `{0x00,0x64}`, and informational notes for
  UNKNOWN/unsupported fields (r31 bytes 6..7, r32 type/slope codes, PEQ pad
  bytes, r34..r36/limiter, globals unknown semantics). Error issues make the
  snapshot invalid (exit 1); warnings/info do not. Output lists `issues` with
  severity/code/block/record/offset/field/evidence/message.
- **`plan`** opens a write-capable session only to read the current block and
  build a dry-run `WritePlan`. It sends **zero A1 frames** (reported as
  `a1_frames: 0`, also visible in `--log-output`). Output includes plan ID hex,
  kind (`record-update`/`restore`), block/record, predecessor/proposed record
  hex, byte diff, assessment (`evidence_class`, `evidence_scope`, `risk`),
  expected readback SHA-256, confirmation binding/hint,
  `writes_performed: false` and `state_mutated: false`. Policy refusals exit 4
  with a structured error (including `writes_performed`, `a1_frames`,
  `state_mutated`).
- **`apply`** requires explicit `--confirm <plan_id>` (no default/auto
  confirmation). It re-reads the current fixture state in a fresh simulator
  session, deterministically recomputes the plan ID and refuses mismatched or
  missing confirmation with exit 4 and zero A1 frames. Because each CLI
  process opens exactly one simulator session as its first session, identical
  fixture state + selection produces the same session ID and therefore the same
  plan ID across `plan` then `apply` invocations; confirmation binding still
  checks session/plan/predecessor bytes and any fixture/selection change makes
  the ID differ (refused). On match it confirms and applies (or
  `apply_restore` for `--restore-snapshot`), reporting `ack_received`,
  `readback_matches`, `dsp_effect_verified: false`,
  `persisted_verified: false`, ACK fields, readback SHAs/record hex,
  `writes_performed: true` (one attempted A1 frame), `a1_frames`/`a2_frames`
  actual totals, `state_mutated: true` when the before/after block hashes
  differ (mutation observed via readback), and simulated dirty/EEPROM state
  (writes mutate live RAM only; no automatic EEPROM flush).
- **`simulator --scenario roundtrip`** runs read → snapshot → conservative PEQ
  plan → confirm → apply → explicit readback → explicit restore plan/apply →
  verify in-process against fixture state, returning a step trace. Top-level
  accounting is consistent with the nested `result`: `a1_frames` is `2`,
  `a2_frames` is `9`, `writes_performed: true` (two attempted A1
  apply/restore frames), `state_mutated: true` (mutation observed by explicit
  readback during apply), and `state_restored_to_snapshot: true` with
  `result.restored_to_snapshot: true` (the final block matches the captured
  snapshot; live RAM is restored although the simulated dirty/pending-flush
  bitmap remains). Nested `result` repeats `writes_performed`, `state_mutated`
  and the frame totals.
- **`--scenario faults`** exercises corrupted ACK (`bad_checksum` →
  `AckRejected`), missed ACK after mutation (`drop_report` →
  `WriteUnknownAfterTimeout`), and pre-dispatch timeout (`timeout` →
  `WriteUnknownAfterTimeout`, no mutation), each followed by explicit
  `recover_by_readback(block)` recovery, session-health checks and restore to
  the original snapshot. Top-level accounting aggregates the three cases:
  `a1_frames: 5`, `a2_frames: 21`, `writes_performed: true`, and
  `state_mutated: true` (two of three cases observed mutation in readback;
  one timeout case sent a frame with no mutation). Aggregate counts
  `mutation_observed_case_count`, `restore_applied_case_count` and
  `final_state_matches_original_case_count` are reported alongside per-case
  `a1_frames`, `a2_frames`, `mutation_observed_in_readback` and
  `restore_applied`; nested `result` repeats `writes_performed`,
  `state_mutated` and the totals. No blind retry or rollback is performed.
- **`diagnostics`** reports simulator/transport identity/state, fixture
  hashes/metadata, session write policy, supported/unsupported summary,
  dirty-mask/EEPROM/pending state, protocol log counts and an explicit
  `no_hardware_probe: true` / `hardware_access: false` note. The `supported`
  list labels the nominal RBJ PEQ response model as a `zac009-simulator`
  library capability (labeled nominal-unmeasured, not a measured hardware
  response; no CLI command surface yet). Optional `--log-output` writes
  deterministic JSONL.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success; `diff` equal; `validate-preset` valid. |
| `1` | Negative result: `diff` found differences; `validate-preset` invalid. |
| `2` | Usage/argument error (unknown command/option, missing argument, invalid channel/block/record/hex/blocks/scenario, conflicting options, offline command with `--log-output`, fixture-selection options on `devices`/`diff`/`validate-preset`). |
| `3` | Protocol/transport/session/I/O/snapshot decode/encode/type-mismatch error (including fixture size/SHA-256 mismatches and failed output writes). |
| `4` | Safety/policy/confirmation/stale-plan/readback refusal (`plan`/`apply` policy errors, missing/mismatched confirmation, unsupported mutation, no-change, snapshot mismatch, apply readback/ACK/timeout failures). |
| `5` | Unsupported transport/feature: `--transport usb` in this phase (no OS/HID access attempted). |

## Fixture and simulator limitations

- Only tracked fixtures in `fixtures/manifest.json` are accepted; bytes are
  SHA-256 and length verified by `zac009-simulator` and mismatches are
  rejected (never silently substituted).
- Fixture manifest `mode` labels (2 or 4) are provenance only; runtime device
  mode is always unknown (`null`).
- Bank03 is diagnostic-only; its MCU semantics are UNKNOWN and it is never
  writable.
- Bank04 layout: 10 blocks (`0..=9`), 37 records (`r0..r36`), 8 bytes each.
  Writable conservative policy: PEQ `r0..r30` bytes 0..5, output `r31` bytes
  0..5, crossover `r32` frequency words only, routing `r33` lanes
  `{0x00,0x64}`; unknown records `r34..r36` (including limiter candidates),
  unknown pad bytes, r32 type/slope bytes and limiter controls are read-only.
- PEQ/gain/bandwidth/time numerical encodings are INFERRED and runtime-tested
  only in narrow scopes (for example H3 block 2 r17 PEQ, H3 time values
  `0/5/10/20`, H8 gain window `480..=600`). The nominal RBJ PEQ response model
  exists only as a `zac009-simulator` workspace/library capability (explicitly
  `nominal-unmeasured`, `measured = false`); there is no CLI command surface
  for it yet and it is never a measured audio claim.
- The simulator performs no real EEPROM persistence, hardware probing, DSP
  effect verification or physical I/O; ACK and RAM readback are never promoted
  to DSP effect or EEPROM persistence proof. Hardware gates H1/H2 remain
  unauthorized.
