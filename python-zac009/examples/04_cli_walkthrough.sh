#!/usr/bin/env bash
# CLI walkthrough for Core SDK v0.1 using the in-memory mock only (no hardware).
# Run from python-zac009/:
#     bash examples/04_cli_walkthrough.sh
set -euo pipefail
cd "$(dirname "$0")/.."

echo '== info (mock) =='
python3 -m zac009 --mock info --json

echo '== status (mock) =='
python3 -m zac009 --mock status --json

echo '== source (mock, read-only) =='
python3 -m zac009 --mock source --json

echo '== channel 8 show (mock) =='
python3 -m zac009 --mock channel 8 show --json

echo '== channel 8 gain --db -6 (dry-run default, no write frame) =='
python3 -m zac009 --mock channel 8 gain --db -6

echo '== channel 8 crossover --hpf 60 --lpf 16000 (dry-run default) =='
python3 -m zac009 --mock channel 8 crossover --hpf 60 --lpf 16000

echo '== channel 8 routing --lanes 0,2 (dry-run default) =='
python3 -m zac009 --mock channel 8 routing --lanes 0,2

echo '== backup to a temp dir (mock) =='
tmpdir=$(mktemp -d)
python3 -m zac009 --mock backup "$tmpdir" --name demo-bank
echo "backup files: $(ls -1 "$tmpdir" | tr '\n' ' ')"

echo '== rollback dry-run from that backup (no write frame) =='
python3 -m zac009 --mock rollback "$tmpdir/demo-bank.bin" --json

rm -rf "$tmpdir"
echo 'OK: mock CLI walkthrough completed; no hardware opened.'
