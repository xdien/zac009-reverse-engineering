#!/usr/bin/env python3
"""Offline tests for polarity/phase/limiter signal generator, plotter and docs.

No hardware access anywhere: only temporary dumps, committed WAVs and synthetic
measurement CSV files are read/written.
"""
from __future__ import annotations

import csv
import hashlib
import json
import math
import struct
import sys
import tempfile
import unittest
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PY = Path(__file__).resolve().parents[1]
TOOLS = PY / 'tools'
DOCS = PY / 'docs'
SIGNALS = DOCS / 'examples' / 'polarity-phase-limiter'
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import generate_polarity_phase_limiter_signals as gen  # noqa: E402
import plot_limiter_transfer as plot  # noqa: E402


def read_wav(path: Path):
    with wave.open(str(path), 'rb') as w:
        params = (w.getnchannels(), w.getsampwidth(), w.getframerate(), w.getnframes())
        raw = w.readframes(w.getnframes())
    samples = struct.unpack('<%dh' % (len(raw) // 2), raw)
    left = samples[0::2]
    right = samples[1::2]
    return params, left, right, raw


def peak(xs):
    return max(abs(x) for x in xs)


class SignalTests(unittest.TestCase):
    def test_p1_stereo_identical_low_level_1khz(self):
        params, left, right, _ = read_wav(SIGNALS / 'p1_polarity_1khz_stereo.wav')
        self.assertEqual(params, (2, 2, 48000, 96000))
        self.assertEqual(left, right)
        self.assertEqual(peak(left), 3277)  # -20 dBFS
        # 1 kHz, 2 s => 2000 cycles => ~4000 zero crossings
        crossings = sum(1 for i in range(1, len(left))
                        if (left[i - 1] < 0) != (left[i] < 0))
        self.assertLessEqual(abs(crossings - 4000), 4)
        self.assertLess(peak(left), 32767)

    def test_l1_exact_steps_and_no_p2(self):
        path = SIGNALS / 'l1_limiter_threshold_steps_1khz_stereo.wav'
        params, left, right, _ = read_wav(path)
        self.assertEqual(params[0:3], (2, 2, 48000))
        self.assertEqual(left, right)
        self.assertLess(peak(left), 32767)
        step = 72000
        ramp = 2400
        for index, db in enumerate(gen.L1_STEPS_DBFS):
            start = index * (step + ramp)
            window = left[start + int(0.5 * 48000): start + int(1.3 * 48000)]
            measured_db = 20 * math.log10(peak(window) / 32767.0)
            self.assertAlmostEqual(measured_db, db, delta=0.15, msg=f'step {db} dBFS')
        self.assertFalse(any(SIGNALS.glob('p2*')))
        # ~10 ms fade-in and cosine ramps are present (not instant clipping)
        self.assertLess(abs(left[0]), 100)

    def test_l2_l3_low_high_segments_stereo_identical(self):
        for name, min_len in (('l2_limiter_attack_release_1khz_stereo.wav', 120000),
                              ('l3_limiter_channel_independence_1khz_stereo.wav', 90000)):
            params, left, right, _ = read_wav(SIGNALS / name)
            self.assertEqual(params[0:3], (2, 2, 48000))
            self.assertEqual(left, right)
            self.assertGreaterEqual(len(left), min_len)
            self.assertGreater(peak(left), 15000)  # high segment ~ -6 dBFS
            low_window = left[1000:5000]
            self.assertLess(peak(low_window), 4000)  # low segment well below high
            self.assertLess(peak(left), 32767)

    def test_generator_deterministic_matches_committed_wavs(self):
        with tempfile.TemporaryDirectory() as tmp:
            manifest = gen.generate_all(Path(tmp))
            self.assertEqual(manifest['p2']['status'], 'DEFERRED_NOT_PREPARED')
            self.assertEqual(manifest['l1_steps_dbfs'], list(gen.L1_STEPS_DBFS))
            for key, info in manifest['samples'].items():
                name = Path(info['file']).name
                committed = SIGNALS / name
                self.assertTrue(committed.exists(), name)
                self.assertEqual(hashlib.sha256(committed.read_bytes()).hexdigest(), info['sha256'])
                self.assertLess(info['peak_abs_sample'], 32767)


class PlotTests(unittest.TestCase):
    def _write_csv(self, path: Path, rows: list[dict], header=None):
        header = header or ['input_dbfs', 'output_dbfs_limiter_disabled',
                            'output_dbfs_limiter_enabled']
        with path.open('w', newline='', encoding='utf-8') as handle:
            writer = csv.DictWriter(handle, fieldnames=header)
            writer.writeheader()
            for row in rows:
                writer.writerow(row)

    def test_threshold_estimate_and_svg_json(self):
        rows = []
        for input_db in (-40, -30, -24, -18, -12, -9, -6, -3):
            disabled = input_db + 12.0
            enabled = disabled if input_db <= -18 else (-18.0 + 12.0) + 0.2 * (input_db + 18.0)
            rows.append({
                'input_dbfs': input_db,
                'output_dbfs_limiter_disabled': round(disabled, 3),
                'output_dbfs_limiter_enabled': round(enabled, 3),
            })
        with tempfile.TemporaryDirectory() as tmp:
            csv_path = Path(tmp) / 'measurements.csv'
            svg_path = Path(tmp) / 'transfer.svg'
            json_path = Path(tmp) / 'transfer.json'
            self._write_csv(csv_path, rows)
            summary = plot.plot_and_estimate(csv_path, svg_path, json_path)
            self.assertEqual(summary['threshold_status'], 'ESTIMATED')
            self.assertGreaterEqual(summary['threshold_input_dbfs'], -18.0)
            self.assertLess(summary['threshold_input_dbfs'], -17.0)
            self.assertEqual(summary['threshold_first_observed_input_dbfs'], -12.0)
            self.assertGreater(summary['max_gain_reduction_db'], 4.0)
            svg = svg_path.read_text(encoding='utf-8')
            self.assertIn('<svg', svg)
            self.assertIn('Limiter transfer curve', svg)
            self.assertIn('threshold', svg)
            loaded = json.loads(json_path.read_text(encoding='utf-8'))
            self.assertEqual(loaded['threshold_input_dbfs'], summary['threshold_input_dbfs'])

    def test_blank_template_is_rejected_with_clear_error(self):
        with self.assertRaises(ValueError) as ctx:
            plot.load_measurements(SIGNALS / 'l1-limiter-transfer-template.csv')
        self.assertIn('blank', str(ctx.exception))

    def test_missing_columns_and_too_few_rows(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'bad.csv'
            path.write_text('input_dbfs,output\n-40,-20\n', encoding='utf-8')
            with self.assertRaises(ValueError) as ctx:
                plot.load_measurements(path)
            self.assertIn('missing required CSV column', str(ctx.exception))
            path.write_text('input_dbfs,output_dbfs_limiter_disabled,'
                            'output_dbfs_limiter_enabled\n-40,-20,-20\n', encoding='utf-8')
            with self.assertRaises(ValueError) as ctx:
                plot.load_measurements(path)
            self.assertIn('at least two', str(ctx.exception))


class DocumentationTests(unittest.TestCase):
    def test_plan_and_checklist_safety(self):
        plan = (DOCS / 'hardware-validation-plan.md').read_text(encoding='utf-8')
        for text in ('NOT EXECUTED — PENDING OPERATOR APPROVAL', 'P1', 'P2',
                     'L1', 'L2', 'L3', 'DEFERRED', 'backup', 'restor',
                     'without speakers', 'BTL', 'RCA', '180'):
            self.assertIn(text, plan)
        self.assertIn('NOT EXECUTED — PENDING OPERATOR APPROVAL', plan)
        checklist = (DOCS / 'polarity-phase-limiter-operator-checklist.md').read_text(encoding='utf-8')
        for text in ('NOT EXECUTED', 'PENDING OPERATOR APPROVAL', 'never connect',
                     'RESTORED_VERIFIED', 'Bank04'):
            self.assertIn(text.lower(), checklist.lower())

    def test_sdk_proposal_does_not_promote_write(self):
        proposal = (DOCS / 'polarity-phase-limiter-sdk-proposal.md').read_text(encoding='utf-8')
        self.assertIn('read-only/dry-run', proposal)
        self.assertIn('OperatorApproval', proposal)
        self.assertIn('No limiter enable/disable setter', proposal)
        self.assertIn('No continuous-phase setter', proposal)

    def test_committed_signals_and_template_exist(self):
        for name in ('p1_polarity_1khz_stereo.wav',
                     'l1_limiter_threshold_steps_1khz_stereo.wav',
                     'l2_limiter_attack_release_1khz_stereo.wav',
                     'l3_limiter_channel_independence_1khz_stereo.wav'):
            self.assertTrue((SIGNALS / name).exists(), name)
        template = (SIGNALS / 'l1-limiter-transfer-template.csv').read_text(encoding='utf-8')
        self.assertIn('output_dbfs_limiter_disabled', template)
        self.assertIn('output_dbfs_limiter_enabled', template)


if __name__ == '__main__':
    unittest.main()
