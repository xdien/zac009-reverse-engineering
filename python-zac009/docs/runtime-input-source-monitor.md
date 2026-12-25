# ZAC-009 Runtime Input Source Monitor

## Scope and safety invariants

`monitor_input_source.py` is a read-only monitor for the ZAC-009 runtime globals. It uses the
existing Core SDK (`python-zac009`) and only the verified read commands:

- `A2/09/02` -> `G0` (8 bytes)
- `A2/09/05` -> `G1` (8 bytes)
- `A2/09/06` -> `G2` (8 bytes)

It never sends A1 commands, never writes EEPROM, never modifies firmware, never performs a mode
switch, and never retries a malformed response or timeout. A failed read is recorded once and the
session aborts with exit code 2 after flushing the CSV/raw/timeline artefacts.

**Provisional labels:** `PB8`/`PB9` identities and `G0[0]` source names are provisional until runtime
verification. The tool does not assign `0x02 = Bluetooth` or `0x04 = RCA`; it only records raw bytes
and operator-supplied markers (`PLAY`, `PAUSE`, `RCA_ACTIVE`, `BT_ACTIVE`).

## Logic analyzer identification (checked first)

Checked on the analysis host `xdien@100.120.39.16` (Gentoo):

- Supported tools present: `/usr/bin/sigrok-cli` and `/usr/bin/pulseview`.
- `lsusb` at check time showed **no logic analyzer enumerated** (only the Bluetooth dongle, keyboard,
  mouse and hubs); no ZAC-009 HID (`0483:5750`) was attached either.
- Therefore the actual logic analyzer **model is not identified** yet. Existing captures used sigrok
  `.sr` files, so import support is implemented for sigrok `.sr` and simple logic CSV.
- Run the built-in probe on the bench host to see current tool availability:

```bash
python3 monitor_input_source.py --analyzer-info
```

`--analyzer-info` reports `logic_analyzer_model` as unknown/unidentified rather than guessing, plus
the detected `sigrok-cli`/`pulseview` paths and the supported import formats.

## Usage — live 120-second session

From the repository root:

```bash
python3 monitor_input_source.py \
  --duration 120 \
  --interval-ms 250 \
  --out-prefix runs/zac009-live-$(date -u +%Y%m%dT%H%M%SZ) \
  --marker-file /tmp/zac009-markers.txt
```

Defaults/outputs:

- `--duration 120` (seconds; default 120 for live runs)
- `--interval-ms 250` (allowed 250–500; default 250)
- `--out-prefix PREFIX` produces `PREFIX.csv`, `PREFIX.raw.log`, `PREFIX.timeline.md`
- `--serial SERIAL` selects a specific HID serial; omitted uses the SDK auto-detection
- `--marker-file FILE` reads new marker lines appended to `FILE`

The monitor verifies the application version once, then polls `G0`, `G1`, `G2` individually on each
cycle. It does not retry a read. If `0483:5750` is absent, the session fails safely with an error
record and non-zero exit code.

### Manual event markers

Use any of the four required markers: `PLAY`, `PAUSE`, `RCA_ACTIVE`, `BT_ACTIVE` (one per line).

- Interactive terminal (TTY): type a marker and press Enter. Timestamp is taken when the line is
  received.
- Non-TTY / supervising agent: append markers from another shell while the monitor runs:

```bash
echo PLAY >> /tmp/zac009-markers.txt
echo PAUSE >> /tmp/zac009-markers.txt
echo RCA_ACTIVE >> /tmp/zac009-markers.txt
echo BT_ACTIVE >> /tmp/zac009-markers.txt
```

Marker-file polling occurs at each loop iteration; its timestamp is when the line is observed, so
expect up to one poll interval of marker-file latency. `STOP` stops a session cleanly. Unknown lines
and `#` comments are ignored. Markers are operator claims, not source-name verification. Marker CSV
rows carry the most recent completed sample snapshot; use marker `mono_ms`/`elapsed_ms` and
`PREFIX.raw.log` for exact ordering.

## CSV schema

Each row is either `sample`, `marker`, or `error` in `record_type`.

| Column | Meaning |
|---|---|
| `record_type`, `seq` | `sample` rows increment `seq`; marker/error `seq` is blank |
| `data_origin` | `live` or `synthetic_demo` |
| `wallclock_utc`, `mono_ms`, `mono_end_ms` | UTC wall clock (ms) and monotonic milliseconds |
| `elapsed_ms` | milliseconds since session start |
| `event`, `event_source` | marker event and source (`stdin`, `marker_file`, `demo_schedule`) |
| `g0_hex`, `g1_hex`, `g2_hex` | Full raw 8-byte global blocks (hex) |
| `g0_0_hex` | `G0[0]` raw byte (hex) |
| `g0_2_bit1` | Bit 1 of `G0[2]` as `0`/`1` |
| `g1_6_hex` | `G1[6]` raw byte (hex) |
| `changed_blocks`, `byte_changes` | Byte-level diff vs previous sample (`G0[0]:04->02;...`) |
| `note` | Marker note or error message |

`PREFIX.raw.log` contains all raw `G0`/`G1`/`G2` bytes per read, per-read millisecond timestamps,
`CHANGE` lines for every changed byte, and marker/error lines.

## Optional logic analyzer import and timeline

Import a sigrok `.sr` capture (0-based channels, PB8 default 0, PB9 default 1):

```bash
python3 monitor_input_source.py \
  --duration 120 --interval-ms 250 --out-prefix runs/zac009-live \
  --analyzer-file capture.sr --pb8-channel 0 --pb9-channel 1 \
  --analyzer-offset-ms 1500
```

Or a CSV capture with `time_ms,pb8,pb9` columns (a `sample,pb8,pb9` file also works with
`--analyzer-sample-rate HZ`). Edge times are converted to monitor elapsed time using:

`t_elapsed_ms = t_capture_ms + --analyzer-offset-ms`

where `--analyzer-offset-ms` is the monitor elapsed time corresponding to capture `t=0`. If omitted,
zero is used and the timeline explicitly labels alignment **ASSUMED ZERO — unverified**. Synchronizing
with an external trigger or shared marker is required for quantitative cross-device delays. PB8/PB9
channel identities are provisional and must be confirmed on the bench.

The `.timeline.md` output merges operator markers, tracked `G0[0]`/`G0[2] bit1`/`G1[6]` changes, and
imported PB8/PB9 edges in elapsed-time order, with marker intervals and a field-change summary.

## Offline synthetic demo deliverables

The following files are generated with `--demo` (mock DSP, **not hardware measurement**):

- `python-zac009/docs/examples/runtime-monitor/demo.csv`
- `python-zac009/docs/examples/runtime-monitor/demo.raw.log`
- `python-zac009/docs/examples/runtime-monitor/demo.timeline.md`
- `python-zac009/docs/examples/runtime-monitor/demo-analyzer.csv` (synthetic analyzer input)

Regenerate:

```bash
python3 monitor_input_source.py --demo --duration 4 --interval-ms 250 \
  --out-prefix python-zac009/docs/examples/runtime-monitor/demo \
  --analyzer-file python-zac009/docs/examples/runtime-monitor/demo-analyzer.csv \
  --analyzer-offset-ms 0
```

Every CSV row, raw log line and timeline header labels synthetic data with
`synthetic_demo` / `SYNTHETIC DEMO DATA — NOT HARDWARE MEASUREMENT`.

## Tests

```bash
cd python-zac009
python3 -m unittest tests.test_monitor_input_source -v
python3 -m unittest discover tests
```

The monitor tests cover byte diffs, bit extraction, CSV/raw schema, markers, a 120-second session with
a fake clock, malformed-response abort without retry, analyzer `.sr`/CSV import and alignment, timeline
correlation, and an AST guard that rejects SDK write calls/A1 literals in the monitor script.

## Current limitation

No live hardware session was run during implementation: no ZAC-009 HID (`0483:5750`) and no logic
analyzer were enumerated on the analysis host. The live path is ready but requires the device on
the bench host and a run with operator markers for real correlation data.
