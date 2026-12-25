#!/usr/bin/env python3
"""ZAC-009 Experiment 5 — simplified PB8/PB9 GPIO latency vs USB HID polling.

Accessible signals only: PB8 (D0) and PB9 (D1). No UART capture, no UART
injection, no EEPROM writes, no firmware changes, no GPIO injection, no A1
commands. Conditions C/D only perform read-only A2/09/02 (G0) reads after the
SDK verifies A2/09/04 (MLPH-EV1.03).

Conditions (90 s analyzer capture each, 20 kHz = nearest supported rate to
10 kHz on Saleae Logic / fx2lafw):
  A: USB HID disconnected, no polling
  B: USB HID connected, no polling
  C: USB HID connected, G0 read-only polling every 1000 ms
  D: USB HID connected, G0 read-only polling every 250 ms

GPIO edge timestamps always come from the logic analyzer capture clock.
The HID poller logs its own monotonic request start/end timestamps so actual
polling period and response latency are measured independently.
"""
from __future__ import annotations

import argparse
import csv
import json
import math
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SDK_DIR = ROOT / 'python-zac009'
if str(SDK_DIR) not in sys.path:
    sys.path.insert(0, str(SDK_DIR))
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import monitor_input_source as monitor  # noqa: E402
from zac009 import ZAC009  # noqa: E402

DEFAULT_SAMPLE_RATE = '20kHz'  # fx2lafw minimum; nearest supported to 10 kHz
DEFAULT_DURATION_S = 90.0
TARGET_CYCLES = 3
PREVIOUS_MEASURED_FALL_LATENCY_S = 4.702
STATIC_ESTIMATE_FALL_LATENCY_S = 2.625
USB_VID_PID_RE = re.compile(r'0483:5750', re.IGNORECASE)

CONDITIONS = {
    'A': {
        'label': 'USB HID disconnected; no polling',
        'hid_expected': False,
        'polling': False,
        'poll_interval_ms': None,
    },
    'B': {
        'label': 'USB HID connected; no polling',
        'hid_expected': True,
        'polling': False,
        'poll_interval_ms': None,
    },
    'C': {
        'label': 'USB HID connected; G0 read-only every 1000 ms',
        'hid_expected': True,
        'polling': True,
        'poll_interval_ms': 1000,
    },
    'D': {
        'label': 'USB HID connected; G0 read-only every 250 ms',
        'hid_expected': True,
        'polling': True,
        'poll_interval_ms': 250,
    },
}

POLLER_FIELDS = [
    'seq', 'condition', 'target_interval_ms', 'request_start_perf_ns',
    'request_end_perf_ns', 'wallclock_utc', 'response_latency_ms',
    'interval_since_prev_start_ms', 'g0_hex', 'status', 'error',
]


def iso_utc_now():
    return datetime.now(timezone.utc).isoformat(timespec='milliseconds').replace('+00:00', 'Z')


def hid_present():
    """Return True/False if lsusb can answer; None when lsusb is unavailable."""
    if shutil.which('lsusb') is None:
        return None
    proc = subprocess.run(['lsusb'], capture_output=True, text=True, timeout=10)
    if proc.returncode != 0:
        return None
    return bool(USB_VID_PID_RE.search(proc.stdout))


def percentile(values, fraction):
    if not values:
        return None
    ordered = sorted(values)
    if len(ordered) == 1:
        return ordered[0]
    index = (len(ordered) - 1) * fraction
    lower = int(math.floor(index))
    upper = int(math.ceil(index))
    if lower == upper:
        return ordered[lower]
    weight = index - lower
    return ordered[lower] * (1.0 - weight) + ordered[upper] * weight


def summarize_values(values):
    values = [float(v) for v in values if v is not None]
    if not values:
        return {'count': 0, 'mean': None, 'median': None, 'min': None, 'max': None, 'p95': None}
    return {
        'count': len(values),
        'mean': statistics.fmean(values),
        'median': statistics.median(values),
        'min': min(values),
        'max': max(values),
        'p95': percentile(values, 0.95),
    }


class G0Poller(threading.Thread):
    """Read-only A2/09/02(G0) poller with request/response timing.

    No retry: the first read failure is recorded and the poller stops.
    """

    def __init__(self, condition, interval_ms, duration_s, *, timeout_s=1.0,
                 dsp_factory=None):
        super().__init__(name='g0-poller', daemon=True)
        self.condition = condition
        self.interval_ms = float(interval_ms)
        self.duration_s = float(duration_s)
        self.timeout_s = float(timeout_s)
        self.dsp_factory = dsp_factory or (lambda: ZAC009.connect(timeout=self.timeout_s))
        self.stop_event = threading.Event()
        self.ready_event = threading.Event()
        self.records = []
        self.error = None
        self.version = None
        self._dsp = None

    def stop(self):
        self.stop_event.set()

    def run(self):
        start_ns = time.perf_counter_ns()
        interval_ns = int(round(self.interval_ms * 1_000_000))
        end_ns = start_ns + int(round(self.duration_s * 1_000_000_000))
        previous_start_ns = None
        seq = 0
        try:
            dsp = self.dsp_factory()
            self._dsp = dsp
            self.version = dsp.version
            client = getattr(getattr(dsp, 'transport', None), 'client', None)
            if client is None:
                raise RuntimeError('Core SDK transport has no client for G0 read')
            self.ready_event.set()
            next_start_ns = time.perf_counter_ns()
            while not self.stop_event.is_set():
                now_ns = time.perf_counter_ns()
                if now_ns >= end_ns:
                    break
                if next_start_ns > now_ns:
                    self.stop_event.wait((next_start_ns - now_ns) / 1e9)
                    if self.stop_event.is_set():
                        break
                request_start_ns = time.perf_counter_ns()
                if request_start_ns >= end_ns:
                    break
                wallclock = iso_utc_now()
                seq += 1
                interval_since_previous = (
                    (request_start_ns - previous_start_ns) / 1e6
                    if previous_start_ns is not None else None
                )
                try:
                    g0 = client.read_global(2)
                    request_end_ns = time.perf_counter_ns()
                    g0 = bytes(g0)
                    if len(g0) != 8:
                        raise ValueError(f'G0 returned {len(g0)} bytes, expected 8')
                    latency_ms = (request_end_ns - request_start_ns) / 1e6
                    self.records.append({
                        'seq': seq, 'condition': self.condition,
                        'target_interval_ms': self.interval_ms,
                        'request_start_perf_ns': request_start_ns,
                        'request_end_perf_ns': request_end_ns,
                        'wallclock_utc': wallclock,
                        'response_latency_ms': round(latency_ms, 3),
                        'interval_since_prev_start_ms': (
                            round(interval_since_previous, 3)
                            if interval_since_previous is not None else ''
                        ),
                        'g0_hex': g0.hex(), 'status': 'ok', 'error': '',
                    })
                except Exception as exc:  # no retry; abort condition
                    request_end_ns = time.perf_counter_ns()
                    latency_ms = (request_end_ns - request_start_ns) / 1e6
                    self.error = f'{type(exc).__name__}: {exc}'
                    self.records.append({
                        'seq': seq, 'condition': self.condition,
                        'target_interval_ms': self.interval_ms,
                        'request_start_perf_ns': request_start_ns,
                        'request_end_perf_ns': request_end_ns,
                        'wallclock_utc': wallclock,
                        'response_latency_ms': round(latency_ms, 3),
                        'interval_since_prev_start_ms': (
                            round(interval_since_previous, 3)
                            if interval_since_previous is not None else ''
                        ),
                        'g0_hex': '', 'status': 'error', 'error': self.error,
                    })
                    break
                previous_start_ns = request_start_ns
                next_start_ns += interval_ns
                if next_start_ns < request_end_ns:
                    next_start_ns = request_end_ns
        except Exception as exc:
            self.error = f'{type(exc).__name__}: {exc}'
        finally:
            self.ready_event.set()
            if self._dsp is not None:
                try:
                    self._dsp.close()
                except Exception:
                    pass


def write_poller_csv(records, path):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('w', newline='', encoding='utf-8') as handle:
        writer = csv.DictWriter(handle, fieldnames=POLLER_FIELDS)
        writer.writeheader()
        for record in records:
            writer.writerow({field: record.get(field, '') for field in POLLER_FIELDS})
    return path


def load_poller_records(path):
    with Path(path).open(newline='', encoding='utf-8') as handle:
        return list(csv.DictReader(handle))


def summarize_poller_records(records, target_interval_ms=None):
    ok = [r for r in records if str(r.get('status', 'ok')) == 'ok']
    latencies = [float(r['response_latency_ms']) for r in ok if r.get('response_latency_ms') not in (None, '')]
    intervals = []
    for r in ok:
        value = r.get('interval_since_prev_start_ms')
        if value not in (None, ''):
            intervals.append(float(value))
    if intervals:
        actual_rate_hz = 1000.0 / statistics.fmean(intervals)
    else:
        actual_rate_hz = None
    return {
        'target_interval_ms': target_interval_ms,
        'valid_reads': len(ok),
        'errors': [r.get('error') for r in records if str(r.get('status')) == 'error' and r.get('error')],
        'actual_interval_ms': summarize_values(intervals),
        'actual_poll_rate_hz': actual_rate_hz,
        'response_latency_ms': summarize_values(latencies),
        'g0_values': sorted(set(r.get('g0_hex', '') for r in ok)),
    }


def measurements_from_edges(edges, *, min_high_ms=500.0):
    """Pair PB8/PB9 high intervals using analyzer capture timestamps only."""
    def intervals(signal):
        result = []
        start = None
        for edge in sorted((e for e in edges if e['signal'] == signal),
                           key=lambda e: e['t_capture_ms']):
            t = float(edge['t_capture_ms'])
            if edge['old'] == 0 and edge['new'] == 1:
                start = t
            elif edge['old'] == 1 and edge['new'] == 0 and start is not None:
                if t - start >= min_high_ms:
                    result.append({'rise_ms': start, 'fall_ms': t})
                start = None
        return result

    pb8 = intervals('PB8')
    pb9 = intervals('PB9')
    cycles = []
    used_pb9 = set()
    for b8 in pb8:
        candidates = []
        for index, b9 in enumerate(pb9):
            if index in used_pb9:
                continue
            overlap = min(b8['fall_ms'], b9['fall_ms']) - max(b8['rise_ms'], b9['rise_ms'])
            if overlap > 0:
                candidates.append((overlap, index, b9))
        if not candidates:
            # No overlap: fall back to nearest PB9 rise, within 10 s.
            candidates = [
                (-abs(b9['rise_ms'] - b8['rise_ms']), index, b9)
                for index, b9 in enumerate(pb9)
                if index not in used_pb9 and abs(b9['rise_ms'] - b8['rise_ms']) <= 10_000.0
            ]
        if not candidates:
            continue
        overlap, index, b9 = max(candidates, key=lambda item: item[0])
        used_pb9.add(index)
        cycles.append({
            'cycle': len(cycles) + 1,
            'pb8_rise_ms': round(b8['rise_ms'], 3),
            'pb9_rise_ms': round(b9['rise_ms'], 3),
            'pb8_to_pb9_rise_ms': round(b9['rise_ms'] - b8['rise_ms'], 3),
            'pb8_fall_ms': round(b8['fall_ms'], 3),
            'pb9_fall_ms': round(b9['fall_ms'], 3),
            'pb8_to_pb9_fall_ms': round(b9['fall_ms'] - b8['fall_ms'], 3),
            'pb8_high_ms': round(b8['fall_ms'] - b8['rise_ms'], 3),
            'pb9_high_ms': round(b9['fall_ms'] - b9['rise_ms'], 3),
            'paired_by_overlap': overlap > 0,
        })
    cycles.sort(key=lambda c: c['pb8_rise_ms'])
    for index, cycle in enumerate(cycles, start=1):
        cycle['cycle'] = index
    return cycles


def analyze_sr(sr_path, *, pb8_channel=0, pb9_channel=1, min_high_ms=500.0):
    capture = monitor.load_analyzer_capture(
        str(sr_path), pb8_channel=pb8_channel, pb9_channel=pb9_channel,
        offset_ms=None)
    edges = sorted(capture['edges'], key=lambda e: e['t_capture_ms'])
    initial = {}
    for signal in ('PB8', 'PB9'):
        signal_edges = [e for e in edges if e['signal'] == signal]
        initial[signal] = signal_edges[0]['old'] if signal_edges else None
    cycles = measurements_from_edges(edges, min_high_ms=min_high_ms)
    rise = [c['pb8_to_pb9_rise_ms'] for c in cycles]
    fall = [c['pb8_to_pb9_fall_ms'] for c in cycles]
    mean_fall_s = (statistics.fmean(fall) / 1000.0) if fall else None
    result = {
        'capture': {
            'path': str(sr_path),
            'format': capture['format'],
            'sample_rate_hz': capture['sample_rate_hz'],
            'total_samples': capture['total_samples'],
            'duration_ms': capture['duration_ms'],
            'edge_count': len(edges),
            'timing_basis': 'logic analyzer own capture timestamps (t_capture_ms)',
        },
        'initial_levels': initial,
        'baseline_warning': (
            'Capture starts with PB8 and/or PB9 high; baseline RCA state was not low.'
            if any(initial.get(s) == 1 for s in ('PB8', 'PB9')) else ''
        ),
        'cycle_count': len(cycles),
        'target_cycles': TARGET_CYCLES,
        'cycles': cycles,
        'rise_latency_ms': summarize_values(rise),
        'fall_latency_ms': summarize_values(fall),
        'comparison': {
            'previous_measured_fall_latency_s': PREVIOUS_MEASURED_FALL_LATENCY_S,
            'static_estimate_fall_latency_s': STATIC_ESTIMATE_FALL_LATENCY_S,
            'mean_fall_latency_s': mean_fall_s,
            'difference_from_previous_ms': (
                (mean_fall_s - PREVIOUS_MEASURED_FALL_LATENCY_S) * 1000.0
                if mean_fall_s is not None else None
            ),
            'difference_from_static_estimate_ms': (
                (mean_fall_s - STATIC_ESTIMATE_FALL_LATENCY_S) * 1000.0
                if mean_fall_s is not None else None
            ),
        },
    }
    return result


def summarize_condition(condition, analyzer_result, poller_records, target_interval_ms):
    poller = None
    if target_interval_ms is not None:
        poller = summarize_poller_records(poller_records or [], target_interval_ms)
    return {
        'experiment': 'ZAC-009 Experiment 5 simplified (PB8/PB9 only)',
        'condition': condition,
        'condition_label': CONDITIONS[condition]['label'],
        'analyzer': analyzer_result,
        'poller': poller,
        'generated_utc': iso_utc_now(),
    }


def write_summary_markdown(summary, path):
    cond = summary['condition']
    analyzer = summary['analyzer']
    cycles = analyzer['cycles']
    comparison = analyzer['comparison']
    poller = summary.get('poller')
    lines = [
        f'# Experiment 5 — condition {cond}',
        '',
        f'- Condition: **{cond}** — {summary["condition_label"]}',
        f'- Generated UTC: `{summary["generated_utc"]}`',
        f'- GPIO timing basis: {analyzer["capture"]["timing_basis"]}',
        f'- Capture: {analyzer["capture"]["path"]}',
        f'- Sample rate: {analyzer["capture"]["sample_rate_hz"]} Hz; duration: {analyzer["capture"]["duration_ms"]} ms',
        f'- Cycles found: **{analyzer["cycle_count"]}** (target {analyzer["target_cycles"]})',
        '',
    ]
    if analyzer.get('baseline_warning'):
        lines.append(f'> WARNING: {analyzer["baseline_warning"]}')
        lines.append('')
    lines.extend([
        '## GPIO cycles (logic analyzer timestamps)',
        '',
        '| # | PB8 rise ms | PB9 rise ms | PB8→PB9 rise ms | PB8 fall ms | PB9 fall ms | PB8→PB9 fall ms |',
        '|---:|---:|---:|---:|---:|---:|---:|',
    ])
    for c in cycles:
        lines.append(
            f'| {c["cycle"]} | {c["pb8_rise_ms"]:.3f} | {c["pb9_rise_ms"]:.3f} | '
            f'{c["pb8_to_pb9_rise_ms"]:.3f} | {c["pb8_fall_ms"]:.3f} | '
            f'{c["pb9_fall_ms"]:.3f} | {c["pb8_to_pb9_fall_ms"]:.3f} |'
        )
    if not cycles:
        lines.append('| — | — | — | — | — | — | — |')
    lines.extend([
        '',
        '## GPIO latency summary',
        '',
        f'- PB8 rise → PB9 rise: {analyzer["rise_latency_ms"]}',
        f'- PB8 fall → PB9 fall: {analyzer["fall_latency_ms"]}',
        f'- Previous measured fall latency: {comparison["previous_measured_fall_latency_s"]:.3f} s',
        f'- Nominal static estimate fall latency: {comparison["static_estimate_fall_latency_s"]:.3f} s',
        f'- Mean fall latency: {comparison["mean_fall_latency_s"]}',
        f'- Delta vs previous measured: {comparison["difference_from_previous_ms"]} ms',
        f'- Delta vs static estimate: {comparison["difference_from_static_estimate_ms"]} ms',
        '',
        '## HID G0 polling',
        '',
    ])
    if poller is None:
        lines.append('- Not applicable for this condition (no G0 polling).')
    else:
        lines.extend([
            f'- Target interval: {poller["target_interval_ms"]} ms',
            f'- Valid reads: {poller["valid_reads"]}; errors: {poller["errors"]}',
            f'- Actual interval stats (ms): {poller["actual_interval_ms"]}',
            f'- Actual poll rate: {poller["actual_poll_rate_hz"]} Hz',
            f'- Response latency stats (ms): {poller["response_latency_ms"]}',
            f'- G0 values observed: {poller["g0_values"]}',
        ])
    lines.append('')
    Path(path).write_text('\n'.join(lines) + '\n', encoding='utf-8')
    return Path(path)


def build_analyzer_command(sample_rate, duration_s, sr_path):
    return [
        'sigrok-cli', '-d', 'fx2lafw', '--config', f'samplerate={sample_rate}',
        '--channels', 'D0,D1', '--time', str(int(round(duration_s * 1000.0))),
        '-o', str(sr_path),
    ]


def preflight_condition(condition):
    expected = CONDITIONS[condition]['hid_expected']
    present = hid_present()
    if present is None:
        print('WARNING: lsusb unavailable; cannot verify USB HID presence.')
        return True
    if expected and not present:
        print('ERROR: condition requires USB HID 0483:5750 connected, but lsusb does not show it.')
        return False
    if not expected and present:
        print('ERROR: condition A requires USB HID 0483:5750 disconnected, but lsusb still shows it.')
        return False
    print(f'USB HID 0483:5750 present: {present} (expected {expected})')
    return True


def run_condition(args):
    condition = args.condition
    spec = CONDITIONS[condition]
    if not preflight_condition(condition):
        return 2
    if shutil.which('sigrok-cli') is None:
        print('ERROR: sigrok-cli not found.')
        return 2
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    run_id = args.run_id or (
        f'e5-{condition}-' + datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ'))
    sr_path = out_dir / f'{run_id}.sr'
    sigrok_log = out_dir / f'{run_id}.sigrok.log'
    poller_csv = out_dir / f'{run_id}.poller.csv'
    summary_json = out_dir / f'{run_id}.summary.json'
    summary_md = out_dir / f'{run_id}.summary.md'
    if sr_path.exists() and not args.force:
        print(f'ERROR: output exists: {sr_path} (use --force or a new --run-id)')
        return 2

    print(f'\nCondition {condition}: {spec["label"]}')
    print(f'Capture: {args.sample_rate}, D0=PB8, D1=PB9, duration {args.duration:g} s')
    print('Keep the amplifier powered and Bluetooth connected. Do not unplug analyzer probes.')
    print('Perform 3 playback/pause cycles; pause, wait for RCA audio to return, then wait a few seconds for PB9 fall.')
    if not args.yes:
        input('Press Enter to start capture...')

    cmd = build_analyzer_command(args.sample_rate, args.duration, sr_path)
    poller = None
    with sigrok_log.open('w', encoding='utf-8') as log_handle:
        proc = subprocess.Popen(cmd, stdout=log_handle, stderr=subprocess.STDOUT)
        if spec['polling']:
            poller = G0Poller(condition, spec['poll_interval_ms'], args.duration,
                              timeout_s=args.timeout_s)
            poller.start()
            poller.ready_event.wait(timeout=3.0)
            if poller.error:
                print(f'ERROR: G0 poller failed before capture: {poller.error}')
                proc.terminate()
                try:
                    proc.wait(timeout=3.0)
                except subprocess.TimeoutExpired:
                    proc.kill()
                return 3
        print(f'CAPTURE STARTED: {run_id}  ({args.duration:g} s)')
        sys.stdout.flush()
        start = time.monotonic()
        last_report = 0
        while proc.poll() is None:
            elapsed = time.monotonic() - start
            if elapsed >= last_report + 10:
                last_report = int(elapsed)
                print(f'  {int(elapsed)} s elapsed; {max(0.0, args.duration - elapsed):.0f} s remaining')
                sys.stdout.flush()
            if poller is not None and poller.error:
                print(f'ERROR: G0 poller failure during capture: {poller.error}')
                break
            time.sleep(0.2)
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=3.0)
            except subprocess.TimeoutExpired:
                proc.kill()
    if poller is not None:
        poller.stop()
        poller.join(timeout=args.duration + 5.0)

    analyzer_rc = proc.returncode
    log_text = sigrok_log.read_text(encoding='utf-8', errors='replace') if sigrok_log.exists() else ''
    print(f'Analyzer return code: {analyzer_rc}; capture exists: {sr_path.exists()}')
    if log_text.strip():
        print('sigrok log:')
        for line in log_text.strip().splitlines()[:20]:
            print(f'  {line}')
    if analyzer_rc != 0 or not sr_path.exists():
        print('ERROR: analyzer capture failed.')
        return 4

    poller_records = []
    if poller is not None:
        poller_records = list(poller.records)
        write_poller_csv(poller_records, poller_csv)
        print(f'Poller reads: {len(poller_records)}; error: {poller.error}')
        if poller.error:
            print('ERROR: HID poller failed; this condition is not valid for comparison.')
    analyzer_result = analyze_sr(sr_path, min_high_ms=args.min_high_ms)
    summary = summarize_condition(condition, analyzer_result, poller_records,
                                  spec['poll_interval_ms'])
    summary_json.write_text(json.dumps(summary, indent=2) + '\n', encoding='utf-8')
    write_summary_markdown(summary, summary_md)

    print('\nCycles:')
    for cycle in analyzer_result['cycles']:
        print(f"  #{cycle['cycle']}: rise {cycle['pb8_to_pb9_rise_ms']:.3f} ms; "
              f"fall {cycle['pb8_to_pb9_fall_ms']:.3f} ms; "
              f"PB8 high {cycle['pb8_high_ms']:.3f} ms; PB9 high {cycle['pb9_high_ms']:.3f} ms")
    if analyzer_result['cycle_count'] < TARGET_CYCLES:
        print(f"WARNING: only {analyzer_result['cycle_count']} complete PB8/PB9 cycles found "
              f"(target {TARGET_CYCLES}); repeat this condition.")
    print(f'Summary: {summary_md}')
    print(f'JSON: {summary_json}')
    if poller is not None and poller.error:
        return 5
    return 0


def analyze_existing(args):
    sr_path = Path(args.sr)
    if not sr_path.exists():
        print(f'ERROR: capture not found: {sr_path}')
        return 2
    poller_records = []
    if args.poller:
        poller_records = load_poller_records(args.poller)
    analyzer_result = analyze_sr(sr_path, min_high_ms=args.min_high_ms)
    summary = summarize_condition(args.condition, analyzer_result, poller_records,
                                  CONDITIONS[args.condition]['poll_interval_ms'])
    out_prefix = Path(args.out_prefix) if args.out_prefix else sr_path.with_suffix('')
    summary_json = Path(str(out_prefix) + '.summary.json')
    summary_md = Path(str(out_prefix) + '.summary.md')
    summary_json.write_text(json.dumps(summary, indent=2) + '\n', encoding='utf-8')
    write_summary_markdown(summary, summary_md)
    print(json.dumps(summary, indent=2))
    print(f'Summary: {summary_md}')
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)

    run = sub.add_parser('run', help='run one condition (capture + poller + analysis)')
    run.add_argument('--condition', required=True, choices=sorted(CONDITIONS))
    run.add_argument('--run-id', default=None)
    run.add_argument('--duration', type=float, default=DEFAULT_DURATION_S)
    run.add_argument('--sample-rate', default=DEFAULT_SAMPLE_RATE)
    run.add_argument('--out-dir', default=str(ROOT / 'runs' / 'experiment5'))
    run.add_argument('--timeout-s', type=float, default=1.0)
    run.add_argument('--min-high-ms', type=float, default=500.0)
    run.add_argument('--yes', action='store_true', help='do not prompt for Enter')
    run.add_argument('--force', action='store_true')
    run.set_defaults(func=run_condition)

    analyze = sub.add_parser('analyze', help='analyze an existing .sr capture')
    analyze.add_argument('--condition', required=True, choices=sorted(CONDITIONS))
    analyze.add_argument('--sr', required=True)
    analyze.add_argument('--poller', default=None)
    analyze.add_argument('--out-prefix', default=None)
    analyze.add_argument('--min-high-ms', type=float, default=500.0)
    analyze.set_defaults(func=analyze_existing)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == '__main__':
    raise SystemExit(main())
