# Phase 0 — Repository Audit and Foundations

Date: 2026-12-27
Integration branch: `feat/zac-studio` (base `d61eac2`, `origin/main`)
Scope: offline audit and Phase 0 foundations only. **Hardware operations: NONE.**
No HID/USB/UART access, firmware write, reset, debug attachment, serial
injection, EEPROM mutation or parameter experiment was performed.

## 1. Repository baseline

- Authorized remote: `https://github.com/xdien/zac009-reverse-engineering.git`.
- At audit start `HEAD` and `origin/main` were `d61eac2` (the DSP-side
  feasibility report commit, after `d7ce361` deep-static forwarding work).
- Existing repo contains the Python reference SDK, preserved reverse-engineering
  reports, `verified-run/` firmware/RAM evidence and a Python Unicorn MCU
  forwarding harness.
- No Rust workspace, Tauri app, JavaScript package manifest, Rust toolchain
  pin or project license file existed. `AGENTS.md` was untracked and contained
  stale context for the prior `zac009-polarity-limiter` project; it was archived
  outside the repo (untracked, location not committed) and replaced with current
  project context.
- Four tests-required runtime export fixtures were gitignored and therefore
  absent from fresh git worktrees: `python-zac009/export-01/{bank-03.bin,
  bank-04.bin,all-banks.bin}` and `preset-mode4/bank-04.bin`. The audit
  workstream reproduced the failure (`FAILED (failures=21, errors=11)` in a
  fresh worktree). **Resolution:** narrow `.gitignore` exceptions were added
  and these evidence fixtures are tracked, with hashes/sizes verified in
  `fixtures/manifest.json`. A fresh worktree must re-run the Python baseline
  after this change; the result is recorded in the phase report and local CI.

## 2. Toolchain / environment

| Item | Value |
|---|---|
| Host | Linux 7.0.0-48-generic x86_64 |
| Python | 3.14.9 |
| Rust / Cargo | 1.100.1 (stable, `~/.cargo/bin`) |
| Node / npm / pnpm | v22.23.4 / 10.9.9 / 10.19.0 |
| Git | 2.53.0 |
| Rust edition / MSRV | 2024 / 1.85 |
| Hardware | none accessed; all tests use mock/offline data |

The local CI equivalent is `scripts/ci.sh`; it runs Python tests, Rust format,
clippy and workspace tests without hardware or network. Unicorn emulator tests
remain optional via `EMULATOR_PYTHON` (the optional venv with `unicorn==2.1.4`).
No GitHub Actions workflow was added in Phase 0 because repository policy/remote
CI configuration was not established; the local script is the declared gate.

## 3. Python reference baseline

Before adding Rust/CI docs, the reference test command in the working repo ran:

```text
PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q
308 tests OK (skipped=7; skipped reasons: 5 optional unicorn, 2 pinned workspace
flash/snapshot not distributed)
```

With the optional Unicorn venv used for MCU emulator regression, the lead
previously recorded five `test_mcu_a1_forwarding` tests passing and the suite
reporting `OK (skipped=2)`. That optional dependency was not present in the
independent reviewer worktree, so the `skipped=2` run is a recorded observation
from the earlier session rather than independently re-run there; the stdlib
baseline (`308 OK`, `skipped=7`) was independently verified in a clean worktree.

Fresh-worktree issue and resolution are documented in §1. The Python reference
source and tests were not modified. The detailed API/evidence inventory is in
[`python-sdk-inventory.md`](python-sdk-inventory.md): 644 lines covering the
`zac009` Core SDK, CLI, legacy `zac009` modules, `zac009_sdk`, mock transports,
evidence/range limits and draft migration mapping.

### Existing known limits carried into migration

- `r31[6]`, `r34`, `r35` and DSP limiter/enable meanings remain **UNKNOWN** on
  ZAC-009; DCP680 labels are not ZAC proof.
- Tested runtime coverage is partial (e.g. H3 r17 PEQ, polarity, time alignment
  tests); never claim all 310 bands, all outputs, all raw ranges or all modes.
- ACK/readback do not prove DSP application or EEPROM durability;
  `persisted_verified=false` remains for runtime write results.
- USB HID framing and MCU forwarding evidence are static/offline; no physical
  wire capture or DSP firmware image exists.

## 4. Rust workspace foundations

Created a compiled workspace (`Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`):

- `crates/zac009-protocol` — pure USB HID long-frame codec: sync, XOR,
  little-endian length, strict validation, 64-byte report encode/reassembly,
  typed errors; 6 tests including exact TEST-015/ACK vectors and malformed input.
- `crates/zac009-transport` — bounded byte-message `Transport` trait with
  `DeviceIdentity`, `ConnectionState`, `TransportError` and explicit send/recv
  deadlines; 1 mock-transport test. USB HID and future BLE/SPP adapters are
  intentionally not implemented yet.
- `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass.
- No empty core/CLI/UI crates were created; those are added with real
  implementation in subsequent phases.

## 5. Architecture decisions and fixtures

Accepted ADRs:

- [`ADR-0001`](ADR-0001-workspace-and-layering.md) workspace/layering, Rust
  edition/MSRV, std-only initial crates, no premature license claim.
- [`ADR-0002`](ADR-0002-transport-and-session.md) synchronous bounded transport,
  dedicated I/O worker, single session owner, timeout ambiguity/no blind retry.
- [`ADR-0003`](ADR-0003-evidence-and-safety.md) evidence classes, dry-run first,
  write plan/precondition/readback, unknown fields read-only and persistence
  distinction.
- [`ADR-0004`](ADR-0004-fixture-provenance.md) manifest schema and immutability.
- [`ADR-0005`](ADR-0005-application-stack.md) Tauri 2 + React/TS/Vite
  local-first stack, platform boundary and later mobile/Bluetooth gates.
- [`ADR-0006`](ADR-0006-worktrees-and-integration.md) feature branch/worktree
  ownership and integration rules.

`fixtures/manifest.json` records 73 verified binary/synthetic fixtures plus 6
metadata fixtures, `schema_version` `"1.0.0"`, with structured
`firmware_version`/`mode`/`block`/`record`/`raw_values`/`test_ids` keys on every
fixture/metadata/protocol entry (null = not applicable/not established), and
zero missing expected assets. Hashes/sizes are programmatically verified; no
raw capture was invented, and synthetic/offline-emulated entries are labeled
separately. `python-zac009/export-01/manifest.json` is indexed as preserved
historical metadata (it contains legacy device identifiers also present in
older tracked evidence; excluded from external distribution). `scripts/ci.sh`
runs `scripts/check_fixtures.py` to re-verify hashes/schema.

## 6. Phase 0 exit gate and open items

- [x] Repo audit and current baseline documented.
- [x] Task ownership and phase ledger (`task-board.md`).
- [x] Rust workspace skeleton compiles and passes tests.
- [x] ADRs and safety/evidence model written.
- [x] Fixture manifest checked with provenance/hashes.
- [x] Fresh-worktree Python baseline re-run after fixture tracking:
      `PYTHON_BIN=python3 ./scripts/ci.sh` in a clean worktree at `1481b15`
      → `Ran 308 tests ... OK (skipped=7)`, Rust 8 tests OK, fmt/clippy pass.
- [x] Independent reviewer initial pass recorded (`phase-0-review.md`):
      CHANGES REQUIRED; offline fixes F1–F8 committed (`e68ae90`, `0564e57`,
      `4cf0485`).
- [x] Independent reviewer re-review accepted (`phase-0-review-r2.md`,
      `39bf924`): PASS; no blocking findings; one non-blocking test-count drift
      corrected here. Hardware gates H1/H2 remain unauthorized.

Open decisions/risks:
- License is undecided (no `LICENSE`; `publish = false`); owner decision needed
  before public release.
- No remote CI provider workflow yet; local `scripts/ci.sh` is the gate.
- Only Linux is currently exercised; Windows/macOS/mobile packaging is untested.
- Hardware gates H1/H2 remain untouched and require explicit owner approval.
