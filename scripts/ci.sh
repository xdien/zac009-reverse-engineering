#!/bin/sh
# Offline CI equivalent for the ZAC Studio workspace.
# No hardware, HID, UART or network access is performed by this script.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

PYTHON_BIN=${PYTHON_BIN:-python3}
CARGO_BIN=${CARGO_BIN:-cargo}
if ! command -v "$CARGO_BIN" >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
  CARGO_BIN="$HOME/.cargo/bin/cargo"
fi

echo "== Fixture manifest integrity/schema =="
"$PYTHON_BIN" scripts/check_fixtures.py

echo "== Python reference tests (stdlib) =="
PYTHONPATH=python-zac009 "$PYTHON_BIN" -m unittest discover -s python-zac009/tests -q

echo "== Rust workspace =="
"$CARGO_BIN" fmt --all -- --check
"$CARGO_BIN" clippy --workspace --all-targets -- -D warnings
"$CARGO_BIN" test --workspace

if [ -n "${EMULATOR_PYTHON:-}" ] && [ -x "$EMULATOR_PYTHON" ]; then
  echo "== Optional Unicorn MCU forwarding regression =="
  PYTHONPATH=python-zac009 "$EMULATOR_PYTHON" python-zac009/tests/test_mcu_a1_forwarding.py -v
fi
