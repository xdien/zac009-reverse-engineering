# ZAC Studio — Agent Context

**Project:** ZAC Studio for ZULEX ALFINE / CARDA ZAC-009, firmware `MLPH-EV1.03`.
**Status:** active; master roadmap execution in progress.
**Authority:** the owner-authorized roadmap in
`docs/architecture/zac-studio-development-roadmap.md` (source brief) and the
current task in `docs/architecture/task-board.md`.

## Non-negotiable safety rules

- Default to read-only; no hardware writes, reset/power-cycle, debug attach,
  UART injection, firmware flashing, EEPROM mutation, blind probing or
  automatic validation without explicit owner approval for the exact scope.
- Never bypass repository or approval policy; never run HID/USB/UART hardware
  commands from offline tests.
- Preserve `python-zac009/` reference behavior and all existing evidence.
- Never claim ACK, RAM readback, measured audio effect and verified EEPROM
  persistence are the same state.
- Do not expose unverified limiter/unknown records as writable controls.
- No pushing, force-pushing, branch deletion or package publication unless
  current policy and the owner permit it.

## Working layout

- `docs/architecture/` — roadmap, ADRs, task board, audit/inventory.
- `docs/architecture/evidence/` — evidence notes and fixture documentation.
- `fixtures/` — machine-readable fixture manifest and sanitized fixtures.
- `crates/` — Rust workspace (`zac009-protocol`, `zac009-transport`; more
  added only when real code exists).
- `python-zac009/` — preserved Python reference SDK, tests, docs and offline
  Unicorn emulator.
- Existing reverse-engineering reports at repo root are historical evidence.

## Local checks

```bash
PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q
python3 python-zac009/tests/test_mcu_a1_forwarding.py -v  # needs optional unicorn venv
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Use `fixtures/manifest.json` for fixture provenance; never invent captures.
