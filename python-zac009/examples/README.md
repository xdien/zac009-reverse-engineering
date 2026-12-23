# Core SDK v0.1 examples (offline, mock only)

Run everything from `python-zac009/`; none of these scripts opens `/dev/hidraw*`,
USB, UART or any real device.

| Script | What it shows |
|---|---|
| `01_read_status.py` | `ZAC009.mock()` read API: `info()`, `status()`, `read_globals()`, `master_volume()`, channel read (enable/gain/crossover/routing/EQ), read-only `source.read_raw()` / `get_status()`. |
| `02_dry_run_changes.py` | All setters default to dry-run: prints planned record diffs and proves the mock bank is unchanged. |
| `03_mock_apply_rollback.py` | Mock-only real write with explicit gates + `SafetyLayer` backup/readback/rollback and `persisted_verified=False` note. |
| `04_cli_walkthrough.sh` | `python3 -m zac009 --mock ...` info/status/source/channel/backup/rollback dry-run walkthrough. |

```bash
cd python-zac009
python3 examples/01_read_status.py
python3 examples/02_dry_run_changes.py
python3 examples/03_mock_apply_rollback.py
bash examples/04_cli_walkthrough.sh
```

The scripts use the local gitignored `preset-mode4/bank-04.bin` fixture when it
is present and fall back to an all-zero 2960-byte mock Bank04 otherwise, so they
run in a fresh clone too.

For real hardware use `ZAC009.connect(serial=...)` / the CLI `--serial` path;
real writes require `--apply --confirm` (or TTY `APPLY`), a backup, readback and
byte-diff verification. See `../README.md` and `../docs/protocol-reference.md`.
