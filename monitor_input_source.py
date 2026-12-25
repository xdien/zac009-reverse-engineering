#!/usr/bin/env python3
"""ZAC-009 Runtime Input Source Monitor (read-only, Core SDK based).

Safety invariants for this tool:
  * Read-only operations only: version A2/09/04 and globals G0/G1/G2
    via A2/09/02, A2/09/05, A2/09/06.
  * No A1 frames, no EEPROM writes, no firmware changes, no mode switching.
  * No automatic retry on malformed responses or timeouts.  A failed read
    aborts the session after preserving CSV/raw/timeline artefacts.

GPIO identities (PB8/PB9) and G0[0] source names are PROVISIONAL until
runtime verification.  Markers are operator-supplied observations, not
inferred source names.
"""
from __future__ import annotations

import argparse
import csv
import json
import shutil
import sys
import threading
import time
import zipfile
from collections import deque
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SDK_DIR = ROOT / 'python-zac009'
if str(SDK_DIR) not in sys.path:
    sys.path.insert(0, str(SDK_DIR))

from zac009 import ZAC009  # noqa: E402

MARKER_EVENTS = ('PLAY', 'PAUSE', 'RCA_ACTIVE', 'BT_ACTIVE')
GLOBAL_COMMANDS = ((2, 'G0', 'A2/09/02'), (5, 'G1', 'A2/09/05'), (6, 'G2', 'A2/09/06'))
CSV_FIELDS = [
    'record_type', 'seq', 'data_origin', 'wallclock_utc', 'mono_ms', 'mono_end_ms',
    'elapsed_ms', 'event', 'event_source', 'g0_hex', 'g1_hex', 'g2_hex',
    'g0_0_hex', 'g0_2_bit1', 'g1_6_hex', 'changed_blocks', 'byte_changes', 'note',
]
PROVISIONAL_NOTE = (
    'PB8/PB9 identities and G0[0] source names are PROVISIONAL/UNVERIFIED '
    'until runtime verification; no G0[0] value is assigned an official source name.'
)
DEMO_NOTE = 'SYNTHETIC DEMO DATA — NOT HARDWARE MEASUREMENT'


def iso_utc_now():
    """UTC wall clock with millisecond precision."""
    return datetime.now(timezone.utc).isoformat(timespec='milliseconds').replace('+00:00', 'Z')


def iso_utc_from_wall_ns(wall_ns):
    return datetime.fromtimestamp(wall_ns / 1e9, timezone.utc).isoformat(
        timespec='milliseconds').replace('+00:00', 'Z')


def extract_tracked(g0, g1, g2):
    """Extract the explicitly tracked fields from raw 8-byte globals."""
    if len(g0) != 8 or len(g1) != 8 or len(g2) != 8:
        raise ValueError('G0/G1/G2 must each be exactly 8 bytes')
    return {
        'g0_0_hex': f'{g0[0]:02x}',
        'g0_2_bit1': 1 if (g0[2] & 0x02) else 0,
        'g1_6_hex': f'{g1[6]:02x}',
    }


def format_byte_changes(previous, g0, g1, g2):
    """Return (changed_blocks, byte_changes_text, change_list).

    previous is None on the first sample (no diff emitted).  Each change is
    ``BLOCK[offset]:old->new`` with two-digit lowercase hex.
    """
    if previous is None:
        return '', '', []
    current = {'G0': g0, 'G1': g1, 'G2': g2}
    changes = []
    changed_blocks = []
    for name in ('G0', 'G1', 'G2'):
        old = previous[name]
        new = current[name]
        block_changed = False
        for index, (old_byte, new_byte) in enumerate(zip(old, new)):
            if old_byte != new_byte:
                block_changed = True
                changes.append(f'{name}[{index}]:{old_byte:02x}->{new_byte:02x}')
        if block_changed:
            changed_blocks.append(name)
    return ','.join(changed_blocks), ';'.join(changes), changes


def read_global_payload(dsp, index):
    """Read one verified global index (2, 5, 6) through the Core SDK.

    Uses the SDK's existing read_global path; no write method exists here.
    """
    if index not in (2, 5, 6):
        raise ValueError(f'global index outside verified set: {index!r}')
    transport = getattr(dsp, 'transport', None)
    if transport is None:
        raise RuntimeError('Core SDK object has no transport')
    if hasattr(transport, 'read_global'):
        raw = transport.read_global(index)
    else:
        client = getattr(transport, 'client', None)
        if client is None or not hasattr(client, 'read_global'):
            raise RuntimeError('Core SDK transport exposes no read_global')
        raw = client.read_global(index)
    if not isinstance(raw, (bytes, bytearray)) or len(raw) != 8:
        raise ValueError(f'global {index} returned {len(raw) if isinstance(raw, (bytes, bytearray)) else type(raw).__name__} bytes, expected 8')
    return bytes(raw)


def parse_marker_line(line):
    """Parse a marker-file/stdin line.  Returns (event, is_stop) or (None, False)."""
    if line is None:
        return None, False
    text = line.strip().upper()
    if not text or text.startswith('#'):
        return None, False
    if text == 'STOP':
        return None, True
    if text in MARKER_EVENTS:
        return text, False
    return None, False


def detect_analyzer_info():
    """Report what can be verified about logic-analyzer tooling on this host."""
    return {
        'logic_analyzer_model': 'unknown / not identified at implementation time (no logic analyzer enumerated on the analysis host)',
        'supported_tools': {
            'sigrok-cli': shutil.which('sigrok-cli'),
            'pulseview': shutil.which('pulseview'),
        },
        'supported_import_formats': [
            '.sr (sigrok session zip; channels 0-based, configurable)',
            'CSV with time_ms or sample column plus pb8/pb9 columns',
        ],
        'timing_alignment': 'requires explicit --analyzer-offset-ms; zero is an assumption, not a measurement',
        'provisional_note': PROVISIONAL_NOTE,
    }


# ---------------------------------------------------------------------------
# Logic-analyzer import (optional, offline)
# ---------------------------------------------------------------------------
def _parse_samplerate(text):
    parts = text.strip().split()
    if not parts:
        raise ValueError('empty samplerate')
    value = float(parts[0])
    multiplier = 1.0
    if len(parts) > 1:
        unit = parts[1].lower()
        if unit.startswith('k'):
            multiplier = 1e3
        elif unit.startswith('m'):
            multiplier = 1e6
        elif unit.startswith('g'):
            multiplier = 1e9
    return int(value * multiplier)


def _extract_sr_bits(path, channel):
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        metadata = archive.read('metadata').decode('utf-8', 'replace') if 'metadata' in names else ''
        rate = None
        unitsize = 1
        for line in metadata.splitlines():
            line = line.strip()
            if line.startswith('samplerate='):
                rate = _parse_samplerate(line.split('=', 1)[1])
            elif line.startswith('unitsize='):
                unitsize = int(line.split('=', 1)[1])
        if rate is None:
            raise ValueError(f'{path}: sigrok metadata missing samplerate')
        chunks = sorted(
            (name for name in names if name.startswith('logic-1-')),
            key=lambda name: int(name.rsplit('-', 1)[1]),
        )
        raw = bytearray()
        for chunk in chunks:
            raw.extend(archive.read(chunk))
    bits = bytearray(len(raw) // unitsize)
    if unitsize == 1:
        mask = 1 << channel
        for index, byte in enumerate(raw):
            bits[index] = 1 if (byte & mask) else 0
    else:
        byte_index = channel // 8
        bit_index = channel % 8
        for index in range(len(bits)):
            bits[index] = (raw[index * unitsize + byte_index] >> bit_index) & 1
    return rate, bits


def _edges_from_bits(name, bits, rate_hz, offset_ms):
    if rate_hz <= 0:
        raise ValueError('sample rate must be positive')
    edges = []
    previous = None
    for index, bit in enumerate(bits):
        value = 1 if bit else 0
        if previous is not None and value != previous:
            t_capture_ms = index * 1000.0 / rate_hz
            edges.append({
                'signal': name,
                't_capture_ms': round(t_capture_ms, 3),
                't_elapsed_ms': round(t_capture_ms + offset_ms, 3),
                'old': previous,
                'new': value,
                'provisional': True,
            })
        previous = value
    return edges


def _find_csv_column(headers, candidate_names):
    lowered = [header.strip().lower() for header in headers]
    for candidate in candidate_names:
        if candidate in lowered:
            return lowered.index(candidate)
    return None


def load_analyzer_capture(path, *, pb8_channel=0, pb9_channel=1,
                          sample_rate_hz=None, offset_ms=None):
    """Load a sigrok .sr or logic CSV capture and extract PB8/PB9 edges.

    Returns a dict with metadata and edges.  ``offset_ms`` maps capture time
    to monitor elapsed time: ``t_elapsed_ms = t_capture_ms + offset_ms``.
    When offset_ms is None, zero is used and the result is marked unaligned.
    """
    path = Path(path)
    assigned_offset = 0.0 if offset_ms is None else float(offset_ms)
    aligned = offset_ms is not None
    if path.suffix.lower() == '.sr':
        rate, pb8_bits = _extract_sr_bits(path, int(pb8_channel))
        _, pb9_bits = _extract_sr_bits(path, int(pb9_channel))
        if len(pb8_bits) != len(pb9_bits):
            raise ValueError('PB8/PB9 channel sample counts differ')
        edges = (_edges_from_bits('PB8', pb8_bits, rate, assigned_offset) +
                 _edges_from_bits('PB9', pb9_bits, rate, assigned_offset))
        return {
            'path': str(path), 'format': 'sigrok_sr', 'sample_rate_hz': rate,
            'total_samples': len(pb8_bits), 'duration_ms': round(len(pb8_bits) * 1000.0 / rate, 3),
            'offset_ms': assigned_offset, 'aligned': aligned, 'edges': edges,
            'pb8_channel': int(pb8_channel), 'pb9_channel': int(pb9_channel),
        }

    if path.suffix.lower() not in ('.csv', '.txt'):
        raise ValueError(f'unsupported analyzer capture format: {path.suffix}')
    with path.open(newline='', encoding='utf-8-sig') as handle:
        reader = csv.reader(handle)
        rows = [row for row in reader if any(cell.strip() for cell in row)]
    if len(rows) < 2:
        raise ValueError(f'{path}: CSV has no data rows')
    headers = rows[0]
    time_idx = _find_csv_column(headers, ('time_ms', 't_ms', 'time'))
    sample_idx = _find_csv_column(headers, ('sample', 'samples'))
    pb8_idx = _find_csv_column(headers, ('pb8', 'ch0', 'd0', 'channel0'))
    pb9_idx = _find_csv_column(headers, ('pb9', 'ch1', 'd1', 'channel1'))
    if pb8_idx is None or pb9_idx is None:
        if len(headers) >= 3:
            pb8_idx, pb9_idx = 1, 2
        else:
            raise ValueError(f'{path}: need pb8/pb9 columns (or at least 3 columns)')
    if time_idx is None and sample_idx is None:
        if len(headers) >= 3:
            time_idx = 0
        else:
            raise ValueError(f'{path}: need time_ms or sample column')
    times_ms = []
    pb8_bits = []
    pb9_bits = []
    for row in rows[1:]:
        try:
            if time_idx is not None:
                times_ms.append(float(row[time_idx]))
            else:
                if not sample_rate_hz:
                    raise ValueError('sample-index CSV requires --analyzer-sample-rate')
                times_ms.append(float(row[sample_idx]) * 1000.0 / float(sample_rate_hz))
            pb8_bits.append(1 if str(row[pb8_idx]).strip().lower() in ('1', 'true', 'high', 'h') else 0)
            pb9_bits.append(1 if str(row[pb9_idx]).strip().lower() in ('1', 'true', 'high', 'h') else 0)
        except (IndexError, ValueError) as exc:
            raise ValueError(f'{path}: malformed CSV row {row!r}: {exc}') from exc
    if len(times_ms) >= 2:
        deltas = [b - a for a, b in zip(times_ms, times_ms[1:]) if b >= a]
        inferred_rate = (1000.0 / (sum(deltas) / len(deltas))) if deltas and sum(deltas) else None
    else:
        inferred_rate = None
    edges = []
    previous_pb8 = previous_pb9 = None
    for time_ms, pb8, pb9 in zip(times_ms, pb8_bits, pb9_bits):
        for name, previous, value in (('PB8', previous_pb8, pb8), ('PB9', previous_pb9, pb9)):
            if previous is not None and value != previous:
                edges.append({
                    'signal': name,
                    't_capture_ms': round(time_ms, 3),
                    't_elapsed_ms': round(time_ms + assigned_offset, 3),
                    'old': previous, 'new': value, 'provisional': True,
                })
        previous_pb8, previous_pb9 = pb8, pb9
    return {
        'path': str(path), 'format': 'logic_csv', 'sample_rate_hz': inferred_rate,
        'total_samples': len(times_ms),
        'duration_ms': round(times_ms[-1] - times_ms[0], 3) if times_ms else 0.0,
        'offset_ms': assigned_offset, 'aligned': aligned, 'edges': edges,
    }


# ---------------------------------------------------------------------------
# Output writers
# ---------------------------------------------------------------------------
class MonitorOutputs:
    def __init__(self, prefix, *, data_origin, session_meta):
        self.prefix = Path(prefix)
        self.prefix.parent.mkdir(parents=True, exist_ok=True)
        self.csv_path = Path(str(self.prefix) + '.csv')
        self.raw_path = Path(str(self.prefix) + '.raw.log')
        self.timeline_path = Path(str(self.prefix) + '.timeline.md')
        self.data_origin = data_origin
        self.session_meta = dict(session_meta)
        self._csv_handle = self.csv_path.open('w', newline='', encoding='utf-8')
        self._raw_handle = self.raw_path.open('w', encoding='utf-8')
        self._writer = csv.DictWriter(self._csv_handle, fieldnames=CSV_FIELDS)
        self._writer.writeheader()
        self._csv_handle.flush()
        self._raw_handle.write(
            f'# ZAC-009 Runtime Input Source Monitor raw hex log | data_origin={data_origin}\n'
            f'# {PROVISIONAL_NOTE}\n'
        )
        if data_origin == 'synthetic_demo':
            self._raw_handle.write(f'# {DEMO_NOTE}\n')
        self._raw_handle.flush()
        self.previous = None
        self.sample_seq = 0
        self.samples = []
        self.markers = []
        self.errors = []

    def write_sample(self, *, mono_start_ms, mono_end_ms, wallclock_utc, elapsed_ms,
                     g0, g1, g2, reads):
        self.sample_seq += 1
        changed_blocks, changes_text, change_list = format_byte_changes(
            self.previous, g0, g1, g2)
        tracked = extract_tracked(g0, g1, g2)
        row = {
            'record_type': 'sample', 'seq': self.sample_seq,
            'data_origin': self.data_origin, 'wallclock_utc': wallclock_utc,
            'mono_ms': mono_start_ms, 'mono_end_ms': mono_end_ms,
            'elapsed_ms': elapsed_ms, 'event': '', 'event_source': '',
            'g0_hex': g0.hex(), 'g1_hex': g1.hex(), 'g2_hex': g2.hex(),
            'g0_0_hex': tracked['g0_0_hex'], 'g0_2_bit1': tracked['g0_2_bit1'],
            'g1_6_hex': tracked['g1_6_hex'], 'changed_blocks': changed_blocks,
            'byte_changes': changes_text, 'note': '',
        }
        self._writer.writerow(row)
        self._csv_handle.flush()
        self._raw_handle.write(
            f'[{wallclock_utc}] mono_ms={mono_start_ms} elapsed_ms={elapsed_ms} '
            f'seq={self.sample_seq} SAMPLE raw24={g0.hex()}{g1.hex()}{g2.hex()}\n'
        )
        for read in reads:
            self._raw_handle.write(
                f'  READ {read["name"]} cmd={read["cmd"]} mono_ms={read["mono_ms"]} '
                f'raw_hex={read["raw"].hex(" ")}\n'
            )
        for change in change_list:
            self._raw_handle.write(f'  CHANGE {change}\n')
        self._raw_handle.flush()
        sample = {
            'seq': self.sample_seq, 'wallclock_utc': wallclock_utc,
            'mono_ms': mono_start_ms, 'mono_end_ms': mono_end_ms,
            'elapsed_ms': elapsed_ms, 'g0': g0, 'g1': g1, 'g2': g2,
            'tracked': tracked, 'change_list': change_list,
        }
        self.samples.append(sample)
        self.previous = {'G0': g0, 'G1': g1, 'G2': g2}
        return row

    def write_marker(self, *, event, event_source, mono_ms, elapsed_ms,
                     wallclock_utc, snapshot):
        row = {
            'record_type': 'marker', 'seq': '', 'data_origin': self.data_origin,
            'wallclock_utc': wallclock_utc, 'mono_ms': mono_ms, 'mono_end_ms': '',
            'elapsed_ms': elapsed_ms, 'event': event, 'event_source': event_source,
            'g0_hex': snapshot['g0'].hex() if snapshot else '',
            'g1_hex': snapshot['g1'].hex() if snapshot else '',
            'g2_hex': snapshot['g2'].hex() if snapshot else '',
            'g0_0_hex': snapshot['tracked']['g0_0_hex'] if snapshot else '',
            'g0_2_bit1': snapshot['tracked']['g0_2_bit1'] if snapshot else '',
            'g1_6_hex': snapshot['tracked']['g1_6_hex'] if snapshot else '',
            'changed_blocks': '', 'byte_changes': '', 'note': 'operator marker',
        }
        self._writer.writerow(row)
        self._csv_handle.flush()
        self._raw_handle.write(
            f'[{wallclock_utc}] mono_ms={mono_ms} elapsed_ms={elapsed_ms} '
            f'MARKER event={event} source={event_source}\n'
        )
        self._raw_handle.flush()
        marker = {
            'event': event, 'event_source': event_source,
            'mono_ms': mono_ms, 'elapsed_ms': elapsed_ms,
            'wallclock_utc': wallclock_utc,
        }
        self.markers.append(marker)
        return row

    def write_error(self, *, message, mono_ms, elapsed_ms, wallclock_utc):
        row = {
            'record_type': 'error', 'seq': '', 'data_origin': self.data_origin,
            'wallclock_utc': wallclock_utc, 'mono_ms': mono_ms, 'mono_end_ms': '',
            'elapsed_ms': elapsed_ms, 'event': '', 'event_source': '',
            'g0_hex': '', 'g1_hex': '', 'g2_hex': '', 'g0_0_hex': '',
            'g0_2_bit1': '', 'g1_6_hex': '', 'changed_blocks': '',
            'byte_changes': '', 'note': message,
        }
        self._writer.writerow(row)
        self._csv_handle.flush()
        self._raw_handle.write(
            f'[{wallclock_utc}] mono_ms={mono_ms} elapsed_ms={elapsed_ms} '
            f'ERROR {message}\n'
        )
        self._raw_handle.flush()
        self.errors.append({'message': message, 'elapsed_ms': elapsed_ms,
                            'mono_ms': mono_ms})
        return row

    def close(self):
        for handle in (self._csv_handle, self._raw_handle):
            try:
                handle.close()
            except OSError:
                pass

    def write_timeline(self, *, analyzer=None, interval_ms=None, duration_ms=None):
        rows = build_timeline_events(self.samples, self.markers, analyzer)
        path = self.timeline_path
        with path.open('w', encoding='utf-8') as handle:
            handle.write('# ZAC-009 Runtime Input Source Monitor — Timeline Correlation\n\n')
            handle.write(f'- data_origin: **{self.data_origin}**\n')
            if self.data_origin == 'synthetic_demo':
                handle.write(f'- **{DEMO_NOTE}**\n')
            handle.write(f'- duration_ms: {duration_ms if duration_ms is not None else "unknown"}\n')
            handle.write(f'- interval_ms: {interval_ms if interval_ms is not None else "unknown"}\n')
            handle.write(f'- samples: {len(self.samples)}; markers: {len(self.markers)}; errors: {len(self.errors)}\n')
            handle.write(f'- {PROVISIONAL_NOTE}\n')
            handle.write(f'- source: `{self.session_meta.get("source", "unknown")}`\n\n')
            if analyzer:
                handle.write('## Logic analyzer import\n\n')
                handle.write(f'- file: `{analyzer.get("path")}`\n')
                handle.write(f'- format: {analyzer.get("format")}\n')
                handle.write(f'- analyzer_model: {analyzer.get("analyzer_model", "unknown / not identified")}\n')
                handle.write(f'- PB8/PB9 identities: PROVISIONAL (channel mapping must be verified on bench)\n')
                handle.write(f'- offset_ms (monitor elapsed = capture + offset): {analyzer.get("offset_ms")}\n')
                handle.write(f'- alignment: {("explicit --analyzer-offset-ms" if analyzer.get("aligned") else "ASSUMED ZERO — unverified")}\n')
                handle.write(f'- edges: {len(analyzer.get("edges", []))}\n\n')
            handle.write('## Correlation timeline\n\n')
            handle.write('| t_elapsed_ms | t_mono_ms | source | event | detail | provisional |\n')
            handle.write('|---:|---:|---|---|---|---|\n')
            for event in rows:
                handle.write(
                    f'| {event["t_elapsed_ms"]} | {event["t_mono_ms"]} | {event["source"]} | '
                    f'{event["event"]} | {event["detail"]} | '
                    f'{"yes" if event["provisional"] else "no"} |\n'
                )
            handle.write('\n## Marker intervals\n\n')
            intervals = marker_intervals(self.markers)
            if intervals:
                for first, second, delta in intervals:
                    handle.write(f'- {first} -> {second}: {delta} ms\n')
            else:
                handle.write('- none (need at least two markers)\n')
            handle.write('\n## Field-change summary\n\n')
            for field_name in ('G0[0]', 'G0[2] bit1', 'G1[6]'):
                changes = [event for event in rows if event['event'] == field_name]
                if not changes:
                    handle.write(f'- {field_name}: no changes observed\n')
                else:
                    for event in changes:
                        handle.write(f'- {field_name} at {event["t_elapsed_ms"]} ms: {event["detail"]}\n')
            handle.write('\n## Correlation notes\n\n')
            handle.write('- Timeline correlates operator markers, tracked G0/G1 fields, and optional PB8/PB9 edges by elapsed time.\n')
            handle.write('- A PB8/PB9 edge before a G0 byte change may exceed poll resolution; do not infer causality from ordering alone.\n')
            handle.write('- Source names remain UNKNOWN until independently verified; marker labels are operator claims.\n')
            if analyzer and not analyzer.get('aligned'):
                handle.write('- Analyzer alignment is ASSUMED ZERO. Re-run with an explicit `--analyzer-offset-ms` for quantitative correlation.\n')
        return path


def marker_intervals(markers):
    ordered = sorted(markers, key=lambda item: item['elapsed_ms'])
    result = []
    for first, second in zip(ordered, ordered[1:]):
        if first['event'] == second['event'] and first['event_source'] == second['event_source']:
            continue
        result.append((first['event'], second['event'],
                       round(second['elapsed_ms'] - first['elapsed_ms'], 3)))
    return result


def build_timeline_events(samples, markers, analyzer=None):
    events = []
    previous = None
    for sample in samples:
        tracked = sample['tracked']
        if previous is not None:
            old = previous['tracked']
            if tracked['g0_0_hex'] != old['g0_0_hex']:
                events.append({
                    't_elapsed_ms': sample['elapsed_ms'],
                    't_mono_ms': sample['mono_ms'], 'source': 'monitor',
                    'event': 'G0[0]',
                    'detail': f"{old['g0_0_hex']} -> {tracked['g0_0_hex']}",
                    'provisional': True,
                })
            if tracked['g0_2_bit1'] != old['g0_2_bit1']:
                events.append({
                    't_elapsed_ms': sample['elapsed_ms'],
                    't_mono_ms': sample['mono_ms'], 'source': 'monitor',
                    'event': 'G0[2] bit1',
                    'detail': f"{old['g0_2_bit1']} -> {tracked['g0_2_bit1']}",
                    'provisional': True,
                })
            if tracked['g1_6_hex'] != old['g1_6_hex']:
                events.append({
                    't_elapsed_ms': sample['elapsed_ms'],
                    't_mono_ms': sample['mono_ms'], 'source': 'monitor',
                    'event': 'G1[6]',
                    'detail': f"{old['g1_6_hex']} -> {tracked['g1_6_hex']}",
                    'provisional': True,
                })
        previous = sample
    for marker in markers:
        events.append({
            't_elapsed_ms': marker['elapsed_ms'], 't_mono_ms': marker['mono_ms'],
            'source': marker['event_source'], 'event': 'MARKER:' + marker['event'],
            'detail': 'operator event marker', 'provisional': True,
        })
    if analyzer:
        for edge in analyzer.get('edges', []):
            events.append({
                't_elapsed_ms': edge['t_elapsed_ms'],
                't_mono_ms': '',
                'source': 'logic_analyzer', 'event': edge['signal'],
                'detail': f"{edge['old']} -> {edge['new']} (capture {edge['t_capture_ms']} ms)",
                'provisional': True,
            })
    events.sort(key=lambda item: (float(item['t_elapsed_ms']), str(item['source']), str(item['event'])))
    return events


# ---------------------------------------------------------------------------
# Session engine
# ---------------------------------------------------------------------------
@dataclass
class SessionResult:
    exit_code: int
    csv_path: Path
    raw_path: Path
    timeline_path: Path
    samples: int
    markers: int
    errors: int
    error_message: str = ''


def _demo_state_for_elapsed(device, elapsed_ms):
    """Deterministic synthetic globals for --demo only (never used live)."""
    initial_g0 = bytes.fromhex('04 00 03 00 00 00 00 00')
    bt_g0 = bytes.fromhex('02 00 01 00 00 00 00 00')
    g1_gate = bytes.fromhex('3c 00 19 00 00 32 01 00')
    g1_closed = bytes.fromhex('3c 00 19 00 00 32 00 00')
    g2 = bytes.fromhex('06 0c 0f 12 16 17 00 00')
    if elapsed_ms < 800:
        g0, g1 = initial_g0, g1_gate
    elif elapsed_ms < 3100:
        g0, g1 = bt_g0, g1_closed
    else:
        g0, g1 = initial_g0, g1_gate
    device.globals_ram[0:8] = g0
    device.globals_ram[8:16] = g1
    device.globals_ram[16:24] = g2


def _drain_marker_file(path, offset):
    events = []
    if path is None:
        return events, offset
    file_path = Path(path)
    if not file_path.exists():
        return events, offset
    with file_path.open('r', encoding='utf-8') as handle:
        handle.seek(offset)
        while True:
            position = handle.tell()
            line = handle.readline()
            if not line:
                break
            if not line.endswith('\n'):
                handle.seek(position)
                break
            offset = handle.tell()
            event, is_stop = parse_marker_line(line)
            if is_stop:
                events.append(('STOP', None))
            elif event:
                events.append((event, None))
    return events, offset


class _StdinMarkerReader(threading.Thread):
    def __init__(self, stream, queue):
        super().__init__(daemon=True)
        self.stream = stream
        self.queue = queue

    def run(self):
        try:
            for line in self.stream:
                event, is_stop = parse_marker_line(line)
                if is_stop:
                    self.queue.append(('STOP', time.monotonic_ns()))
                elif event:
                    self.queue.append((event, time.monotonic_ns()))
        except (OSError, ValueError):
            return


def run_session(*, dsp, outputs, duration_s, interval_ms, marker_file=None,
                demo_schedule=None, clock_ns=time.monotonic_ns, sleep=time.sleep,
                wallclock_fn=iso_utc_now, stdin_stream=None, stop_after_errors=True):
    """Run one read-only polling session.

    A malformed response/timeout is recorded once and aborts immediately;
    there is no retry path.  Returns SessionResult.
    """
    output = outputs
    start_ns = clock_ns()
    duration_ms = int(round(duration_s * 1000))
    interval_ns = int(interval_ms * 1_000_000)
    marker_queue = deque()
    marker_offset = 0
    stop_requested = False
    error_message = ''
    stdin_reader = None
    if stdin_stream is not None:
        stdin_reader = _StdinMarkerReader(stdin_stream, marker_queue)
        stdin_reader.start()

    def record_marker(event, *, source, elapsed_ms, ts_ns=None):
        nonlocal start_ns
        if ts_ns is None:
            ts_ns = clock_ns()
        if elapsed_ms is None:
            elapsed_ms = max(0.0, (ts_ns - start_ns) / 1e6)
        snapshot = None
        if output.samples:
            last = output.samples[-1]
            snapshot = {'g0': last['g0'], 'g1': last['g1'], 'g2': last['g2'],
                        'tracked': last['tracked']}
        output.write_marker(
            event=event, event_source=source,
            mono_ms=(start_ns + int(elapsed_ms * 1e6)) // 1_000_000,
            elapsed_ms=round(elapsed_ms, 3),
            wallclock_utc=iso_utc_from_wall_ns(time.time_ns()) if wallclock_fn is iso_utc_now
            else wallclock_fn(),
            snapshot=snapshot,
        )

    try:
        # Version handshake once; never retried.
        dsp.version
    except Exception as exc:  # noqa: BLE001 - preserve log and abort
        error_message = f'version verification failed: {type(exc).__name__}: {exc}'
        output.write_error(message=error_message, mono_ms=start_ns // 1_000_000,
                           elapsed_ms=0.0, wallclock_utc=wallclock_fn())
        return _finish(output, exit_code=2, error_message=error_message)

    try:
        while True:
            now_ns = clock_ns()
            elapsed_ms = (now_ns - start_ns) / 1e6
            if elapsed_ms >= duration_ms or stop_requested:
                break

            # Collect operator / demo markers before the next sample.
            file_events, marker_offset = _drain_marker_file(marker_file, marker_offset)
            for event, ts_ns in file_events:
                if event == 'STOP':
                    stop_requested = True
                    continue
                record_marker(event, source='marker_file', elapsed_ms=None, ts_ns=ts_ns)
            while marker_queue:
                event, ts_ns = marker_queue.popleft()
                if event == 'STOP':
                    stop_requested = True
                    continue
                record_marker(event, source='stdin', elapsed_ms=None, ts_ns=ts_ns)
            if demo_schedule:
                for scheduled_ms, event in list(demo_schedule):
                    if elapsed_ms >= scheduled_ms:
                        record_marker(event, source='demo_schedule',
                                      elapsed_ms=float(scheduled_ms))
                        demo_schedule.remove((scheduled_ms, event))
            if stop_requested:
                break

            if demo_schedule is not None and getattr(outputs, 'data_origin', '') == 'synthetic_demo':
                device = getattr(dsp, 'mock_device', None)
                if device is not None:
                    _demo_state_for_elapsed(device, elapsed_ms)

            reads = []
            payload = {}
            sample_start_ns = clock_ns()
            try:
                for index, name, command in GLOBAL_COMMANDS:
                    read_start_ns = clock_ns()
                    raw = read_global_payload(dsp, index)
                    read_end_ns = clock_ns()
                    payload[name] = raw
                    reads.append({
                        'name': name, 'cmd': command, 'raw': raw,
                        'mono_ms': read_start_ns // 1_000_000,
                        'mono_end_ms': read_end_ns // 1_000_000,
                    })
                sample_end_ns = clock_ns()
            except Exception as exc:  # noqa: BLE001 - no retry, abort safely
                error_message = f'read failed: {type(exc).__name__}: {exc}'
                output.write_error(
                    message=error_message,
                    mono_ms=clock_ns() // 1_000_000,
                    elapsed_ms=round((clock_ns() - start_ns) / 1e6, 3),
                    wallclock_utc=wallclock_fn(),
                )
                break

            output.write_sample(
                mono_start_ms=sample_start_ns // 1_000_000,
                mono_end_ms=sample_end_ns // 1_000_000,
                wallclock_utc=wallclock_fn(),
                elapsed_ms=round((sample_start_ns - start_ns) / 1e6, 3),
                g0=payload['G0'], g1=payload['G1'], g2=payload['G2'],
                reads=reads,
            )

            next_tick_ns = sample_start_ns + interval_ns
            current_ns = clock_ns()
            if next_tick_ns > current_ns:
                sleep((next_tick_ns - current_ns) / 1e9)
    finally:
        pass

    exit_code = 2 if error_message else 0
    return _finish(output, exit_code=exit_code, error_message=error_message)


def _finish(output, *, exit_code, error_message):
    return SessionResult(
        exit_code=exit_code, csv_path=output.csv_path, raw_path=output.raw_path,
        timeline_path=output.timeline_path, samples=len(output.samples),
        markers=len(output.markers), errors=len(output.errors),
        error_message=error_message,
    )


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------
def build_parser():
    parser = argparse.ArgumentParser(
        description='Read-only ZAC-009 runtime input source monitor (G0/G1/G2 polling).')
    parser.add_argument('--serial', help='USB HID serial (default: SDK auto-detect)')
    parser.add_argument('--interval-ms', type=int, default=250,
                        help='poll interval in ms (250–500; default 250)')
    parser.add_argument('--duration', type=float, default=None,
                        help='monitoring duration in seconds (default 120; demo default 4)')
    parser.add_argument('--out-prefix', default=None,
                        help='output prefix; writes .csv, .raw.log, .timeline.md')
    parser.add_argument('--marker-file', default=None,
                        help='file whose new lines are PLAY/PAUSE/RCA_ACTIVE/BT_ACTIVE/STOP')
    parser.add_argument('--demo', action='store_true',
                        help='offline SYNTHETIC demo using MockDsp (never opens hardware)')
    parser.add_argument('--analyzer-info', action='store_true',
                        help='print logic-analyzer tool/status information and exit')
    parser.add_argument('--analyzer-file', default=None,
                        help='optional sigrok .sr or logic CSV capture to import')
    parser.add_argument('--analyzer-offset-ms', type=float, default=None,
                        help='monitor elapsed ms corresponding to capture t=0; omit = assumed 0 (unverified)')
    parser.add_argument('--analyzer-sample-rate', type=float, default=None,
                        help='sample rate for sample-index CSV captures')
    parser.add_argument('--pb8-channel', type=int, default=0,
                        help='sigrok channel index for PB8 (default 0; provisional)')
    parser.add_argument('--pb9-channel', type=int, default=1,
                        help='sigrok channel index for PB9 (default 1; provisional)')
    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.analyzer_info:
        print(json.dumps(detect_analyzer_info(), indent=2, sort_keys=True))
        return 0
    if not 250 <= args.interval_ms <= 500:
        parser.error('--interval-ms must be between 250 and 500')
    if args.duration is not None and args.duration <= 0:
        parser.error('--duration must be positive')
    duration = args.duration if args.duration is not None else (4.0 if args.demo else 120.0)
    timestamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    prefix = args.out_prefix or f'runtime-monitor-{timestamp}'
    analyzer = None
    if args.analyzer_file:
        try:
            analyzer = load_analyzer_capture(
                args.analyzer_file, pb8_channel=args.pb8_channel,
                pb9_channel=args.pb9_channel,
                sample_rate_hz=args.analyzer_sample_rate,
                offset_ms=args.analyzer_offset_ms,
            )
            analyzer['analyzer_model'] = 'unknown / not identified (tools: sigrok-cli/PulseView)'
        except Exception as exc:  # noqa: BLE001
            parser.error(f'analyzer import failed: {exc}')
    origin = 'synthetic_demo' if args.demo else 'live'
    outputs = MonitorOutputs(
        prefix, data_origin=origin,
        session_meta={'source': 'ZAC009.mock (SYNTHETIC DEMO)' if args.demo
                      else f'ZAC009.connect serial={args.serial or "auto"}'},
    )
    dsp = None
    stdin_stream = None
    try:
        if args.demo:
            from zac009_sdk.mock_dsp import MockDsp
            device = MockDsp()
            dsp = ZAC009.mock(device=device)
            demo_schedule = [
                (200, 'RCA_ACTIVE'), (800, 'PLAY'), (850, 'BT_ACTIVE'),
                (2800, 'PAUSE'), (3100, 'RCA_ACTIVE'),
            ]
            if args.duration is None:
                duration = 4.0
        else:
            dsp = ZAC009.connect(serial=args.serial)
            demo_schedule = None
            if sys.stdin is not None and sys.stdin.isatty():
                stdin_stream = sys.stdin
        result = run_session(
            dsp=dsp, outputs=outputs, duration_s=duration,
            interval_ms=args.interval_ms, marker_file=args.marker_file,
            demo_schedule=demo_schedule, stdin_stream=stdin_stream,
        )
    except Exception as exc:  # noqa: BLE001
        message = f'session setup failed: {type(exc).__name__}: {exc}'
        outputs.write_error(message=message, mono_ms=0, elapsed_ms=0.0,
                            wallclock_utc=iso_utc_now())
        result = _finish(outputs, exit_code=2, error_message=message)
    finally:
        if dsp is not None:
            try:
                dsp.close()
            except Exception:  # noqa: BLE001
                pass
    try:
        outputs.write_timeline(analyzer=analyzer, interval_ms=args.interval_ms,
                               duration_ms=int(duration * 1000))
    except OSError as exc:
        outputs.write_error(message=f'timeline write failed: {exc}', mono_ms=0,
                            elapsed_ms=0.0, wallclock_utc=iso_utc_now())
    outputs.close()
    print(json.dumps({
        'exit_code': result.exit_code,
        'data_origin': origin,
        'samples': result.samples,
        'markers': result.markers,
        'errors': result.errors,
        'csv': str(result.csv_path),
        'raw_log': str(result.raw_path),
        'timeline': str(result.timeline_path),
        'error': result.error_message,
        'provisional_note': PROVISIONAL_NOTE,
    }, indent=2, sort_keys=True))
    if result.error_message:
        print(result.error_message, file=sys.stderr)
    return result.exit_code


if __name__ == '__main__':
    sys.exit(main())
