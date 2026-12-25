# Experiment 5 — simplified PB8/PB9 GPIO latency vs USB HID polling

Status: preparation tooling for live bench use. Scope is deliberately limited
to the two accessible module signals: **PB8** and **PB9**. There is no UART
capture requirement, no UART injection, no EEPROM writes, no firmware changes,
no GPIO injection, and no `A1` commands.

## Wiring and analyzer

- `D0` → **PB8**
- `D1` → **PB9**
- `GND` → **GND**
- Do **not** connect VCC from the analyzer.
- Logic analyzer: Saleae Logic (`fx2lafw`), samplerate **20 kHz**.
  `20 kHz` is the nearest supported rate to the requested 10 kHz (fx2lafw's
  minimum is 20 kHz).
- Capture duration: **90 seconds** per condition.
- Keep the amplifier powered and Bluetooth connected throughout.

## Conditions

| Condition | USB HID `0483:5750` | G0 polling |
|---|---|---|
| A | Disconnected | None |
| B | Connected | None |
| C | Connected | `A2/09/02` read-only every 1000 ms |
| D | Connected | `A2/09/02` read-only every 250 ms |

For conditions C/D the poller verifies the runtime version first and then reads
only `A2/09/02` (G0). It has no write path and does not retry on error.

## Operator sequence (each condition)

Before capture, RCA must be playing and the phone's Bluetooth must be connected
and paused/idle. Confirm PB8/PB9 baseline is low (RCA playback, no Bluetooth
playback).

1. Run the condition command below.
2. Press Enter when prompted; capture starts and prints a 10-second countdown.
3. Perform **three playback/pause cycles** as tightly as practical:
   - Press **Play** on the phone; hold Bluetooth playback for about 1–2 s.
   - Press **Pause**.
   - Wait for RCA audio to return; wait a few more seconds for PB9 fall.
   - Immediately start the next cycle.
4. Wait for the 90-second capture to finish.
5. The script analyzes the `.sr` file automatically, writes `.summary.md` and
   `.summary.json`, and prints the per-cycle timings and any warning.

Because pause-to-RCA restore itself can take roughly 15–30 s, the three cycles
must be started immediately back-to-back to fit in 90 s. If fewer than three
complete PB8/PB9 cycles are found, repeat the same condition.

### Commands (Gentoo)

Run from the repository root directory containing `experiment5_gpio.py`:

```bash
# A: physically disconnect USB HID data cable from Gentoo first
python3 experiment5_gpio.py run --condition A

# B: reconnect USB HID data cable; do not poll HID
python3 experiment5_gpio.py run --condition B

# C: connected; G0 read-only every 1000 ms
python3 experiment5_gpio.py run --condition C

# D: connected; G0 read-only every 250 ms
python3 experiment5_gpio.py run --condition D
```

Connect/disconnect USB only between captures, not during a capture. The script
checks `lsusb` before starting: condition A refuses to run if `0483:5750` is
still present; B/C/D refuse to run if it is absent.

## Measurements

GPIO timing comes exclusively from the **logic analyzer's own capture
timestamps** (sample index / capture samplerate).

For each complete cycle the analyzer reports:

- `PB8 rise → PB9 rise` (ms)
- `PB8 fall → PB9 fall` (ms)
- PB8/PB9 high intervals and raw edge times

Comparisons written into the summary:

- Previous measured fall latency: **4.702 s**
- Nominal static estimate: **2.625 s**
- Mean and median across cycles, plus deltas against both references.

For conditions C/D the poller records an independent CSV with, per read:

- request start/end monotonic timestamps (`perf_counter_ns`)
- `response_latency_ms` = request start → valid 8-byte G0 response
- `interval_since_prev_start_ms` = start-to-start polling period
- `g0_hex`

The summary reports actual interval stats (mean/median/min/max/p95), derived
actual poll rate in Hz, response-latency stats, and any error. The polling
loop schedules starts at the target interval; if a response overruns the
interval, the next start is not delayed artificially, so actual interval/rate
reflect the real behavior.

## Outputs

For run id `e5-A-...` under `runs/experiment5/`:

- `e5-A-....sr` — sigrok capture
- `e5-A-....sigrok.log` — sigrok output
- `e5-A-....poller.csv` — C/D only
- `e5-A-....summary.json` — machine-readable result
- `e5-A-....summary.md` — correlation summary

Existing capture analysis:

```bash
python3 experiment5_gpio.py analyze --condition D --sr runs/experiment5/e5-D-....sr --poller runs/experiment5/e5-D-....poller.csv
```

## Safety and no-retry behavior

- Read-only only: version verify `A2/09/04`, G0 read `A2/09/02` for C/D.
- No `A1` frames, no EEPROM writes, no firmware operations, no UART traffic.
- No automatic retry: a malformed response, timeout, or HID failure aborts the
  poller and marks the condition invalid.
- GPIO identities and G0[0] source names remain provisional in the SDK; this
  experiment measures edge timing, not source naming.
