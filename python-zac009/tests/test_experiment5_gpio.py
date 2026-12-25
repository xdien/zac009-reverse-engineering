"""Offline tests for experiment5_gpio.py (no hardware, no sigrok required)."""
import csv
import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import experiment5_gpio as e5


def write_synthetic_analyzer_csv(path, edges):
    """edges: list of (time_ms, pb8, pb9) transitions."""
    with Path(path).open('w', newline='', encoding='utf-8') as handle:
        writer = csv.writer(handle)
        writer.writerow(['time_ms', 'pb8', 'pb9'])
        for row in edges:
            writer.writerow(row)


class Experiment5GpioTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.tmp_path = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_condition_definitions(self):
        self.assertEqual(e5.CONDITIONS['A']['poll_interval_ms'], None)
        self.assertFalse(e5.CONDITIONS['A']['hid_expected'])
        self.assertFalse(e5.CONDITIONS['B']['polling'])
        self.assertEqual(e5.CONDITIONS['C']['poll_interval_ms'], 1000)
        self.assertEqual(e5.CONDITIONS['D']['poll_interval_ms'], 250)
        self.assertEqual(e5.TARGET_CYCLES, 3)

    def test_three_cycles_and_fall_latency_comparison(self):
        csv_path = self.tmp_path / 'three-cycles.csv'
        write_synthetic_analyzer_csv(csv_path, [
            (0, 0, 0), (1000, 0, 0),
            (5000, 1, 0), (5010, 1, 1), (30000, 0, 1), (34702, 0, 0),
            (40000, 1, 0), (40005, 1, 1), (60000, 0, 1), (62625, 0, 0),
            (70000, 1, 0), (70010, 1, 1), (85000, 0, 1), (90000, 0, 0),
            (95000, 0, 0),
        ])
        result = e5.analyze_sr(csv_path)
        self.assertEqual(result['cycle_count'], 3)
        self.assertEqual(result['initial_levels'], {'PB8': 0, 'PB9': 0})
        self.assertEqual(result['baseline_warning'], '')
        self.assertEqual([c['pb8_to_pb9_fall_ms'] for c in result['cycles']],
                         [4702.0, 2625.0, 5000.0])
        self.assertEqual([c['pb8_to_pb9_rise_ms'] for c in result['cycles']],
                         [10.0, 5.0, 10.0])
        self.assertEqual(result['fall_latency_ms']['count'], 3)
        self.assertAlmostEqual(result['fall_latency_ms']['mean'], 4109.0)
        self.assertAlmostEqual(result['comparison']['mean_fall_latency_s'], 4.109)
        self.assertAlmostEqual(result['comparison']['difference_from_previous_ms'], -593.0)
        self.assertAlmostEqual(result['comparison']['difference_from_static_estimate_ms'], 1484.0)

    def test_initial_high_warning(self):
        csv_path = self.tmp_path / 'initial-high.csv'
        write_synthetic_analyzer_csv(csv_path, [
            (0, 0, 1), (500, 0, 0),
            (2000, 1, 0), (2500, 1, 1), (10000, 0, 1), (12000, 0, 0),
        ])
        result = e5.analyze_sr(csv_path)
        self.assertEqual(result['cycle_count'], 1)
        self.assertTrue(result['baseline_warning'])

    def test_short_glitch_ignored(self):
        csv_path = self.tmp_path / 'glitch.csv'
        write_synthetic_analyzer_csv(csv_path, [
            (0, 0, 0),
            (100, 1, 0), (110, 0, 0),  # 10 ms glitch, ignored by min_high_ms
            (2000, 1, 0), (2500, 1, 1), (10000, 0, 1), (12000, 0, 0),
        ])
        result = e5.analyze_sr(csv_path, min_high_ms=500.0)
        self.assertEqual(result['cycle_count'], 1)
        self.assertEqual(result['cycles'][0]['pb8_to_pb9_fall_ms'], 2000.0)

    def test_poller_summary_metrics(self):
        records = [
            {'seq': 1, 'status': 'ok', 'response_latency_ms': 5.0,
             'interval_since_prev_start_ms': '', 'g0_hex': '04'},
            {'seq': 2, 'status': 'ok', 'response_latency_ms': 6.0,
             'interval_since_prev_start_ms': 1000.0, 'g0_hex': '04'},
            {'seq': 3, 'status': 'ok', 'response_latency_ms': 4.0,
             'interval_since_prev_start_ms': 1010.0, 'g0_hex': '02'},
        ]
        summary = e5.summarize_poller_records(records, 1000)
        self.assertEqual(summary['valid_reads'], 3)
        self.assertAlmostEqual(summary['actual_interval_ms']['mean'], 1005.0)
        self.assertAlmostEqual(summary['actual_poll_rate_hz'], 1000.0 / 1005.0)
        self.assertAlmostEqual(summary['response_latency_ms']['mean'], 5.0)
        self.assertEqual(summary['g0_values'], ['02', '04'])

    def test_poller_error_is_not_retried(self):
        class ErrorClient:
            def __init__(self):
                self.calls = 0

            def read_global(self, index):
                self.calls += 1
                raise RuntimeError('synthetic fault')

        class ErrorDsp:
            version = 'MLPH-EV1.03'

            def __init__(self):
                self.transport = type('T', (), {'client': ErrorClient()})()
                self.closed = False

            def close(self):
                self.closed = True

        dsp = ErrorDsp()
        poller = e5.G0Poller('C', 250, 5.0, dsp_factory=lambda: dsp)
        poller.run()
        self.assertIsNotNone(poller.error)
        self.assertIn('synthetic fault', poller.error)
        self.assertEqual(len(poller.records), 1)
        self.assertEqual(poller.records[0]['status'], 'error')
        self.assertEqual(dsp.transport.client.calls, 1)
        self.assertTrue(dsp.closed)

    def test_poller_ok_read_only_g0(self):
        class Client:
            def __init__(self):
                self.indices = []

            def read_global(self, index):
                self.indices.append(index)
                return bytes.fromhex('0400030000000000')

        class Dsp:
            version = 'MLPH-EV1.03'

            def __init__(self):
                self.transport = type('T', (), {'client': Client()})()
                self.closed = False

            def close(self):
                self.closed = True

        dsp = Dsp()
        poller = e5.G0Poller('D', 150, 0.35, dsp_factory=lambda: dsp)
        poller.start()
        poller.ready_event.wait(timeout=2.0)
        poller.join(timeout=3.0)
        self.assertIsNone(poller.error)
        self.assertGreaterEqual(len(poller.records), 2)
        self.assertTrue(all(r['status'] == 'ok' for r in poller.records))
        self.assertEqual(set(dsp.transport.client.indices), {2})
        self.assertTrue(dsp.closed)
        summary = e5.summarize_poller_records(poller.records, 150)
        self.assertEqual(summary['errors'], [])
        self.assertEqual(summary['g0_values'], ['0400030000000000'])

    def test_markdown_writer_and_json_serializable(self):
        csv_path = self.tmp_path / 'one-cycle.csv'
        write_synthetic_analyzer_csv(csv_path, [
            (0, 0, 0), (5000, 1, 0), (5010, 1, 1), (30000, 0, 1), (34702, 0, 0),
        ])
        analyzer = e5.analyze_sr(csv_path)
        records = [{'seq': 1, 'status': 'ok', 'response_latency_ms': 5.0,
                    'interval_since_prev_start_ms': '', 'g0_hex': '04'}]
        summary = e5.summarize_condition('D', analyzer, records, 250)
        json.dumps(summary)
        md_path = self.tmp_path / 'summary.md'
        e5.write_summary_markdown(summary, md_path)
        text = md_path.read_text(encoding='utf-8')
        self.assertIn('Experiment 5 — condition D', text)
        self.assertIn('PB8 fall → PB9 fall', text)
        self.assertIn('Actual interval stats', text)


if __name__ == '__main__':
    unittest.main()
