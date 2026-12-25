"""Offline tests for monitor_input_source.py (no hardware access)."""
import ast
import csv
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import monitor_input_source as monitor
from zac009 import ProtocolError, ZAC009


class FakeClock:
    def __init__(self, start_ns=10_000_000_000):
        self.now = start_ns

    def ns(self):
        return self.now

    def sleep(self, seconds):
        self.now += int(round(seconds * 1_000_000_000))


class FakeTransport:
    def __init__(self, payloads=None, fail_on=None):
        self.payloads = payloads or {
            'G0': bytes.fromhex('04 00 03 00 00 00 00 00'),
            'G1': bytes.fromhex('3c 00 19 00 00 32 01 00'),
            'G2': bytes.fromhex('06 0c 0f 12 16 17 00 00'),
        }
        self.fail_on = fail_on
        self.calls = []

    def read_global(self, index):
        self.calls.append(index)
        if self.fail_on == index:
            raise ProtocolError('malformed response (test fault)')
        return self.payloads[{2: 'G0', 5: 'G1', 6: 'G2'}[index]]


class FakeDsp:
    version = 'MLPH-EV1.03'

    def __init__(self, payloads=None, fail_on=None):
        self.transport = FakeTransport(payloads, fail_on=fail_on)
        self.mock_device = None
        self.closed = False

    def close(self):
        self.closed = True


class MonitorInputSourceTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.tmp_path = Path(self.tmp.name)
        self.wallclock = lambda: '2026-01-01T00:00:00.000Z'

    def tearDown(self):
        self.tmp.cleanup()

    def _outputs(self, name='run', origin='synthetic_demo'):
        return monitor.MonitorOutputs(
            self.tmp_path / name, data_origin=origin,
            session_meta={'source': 'test'})

    def test_extract_tracked_fields(self):
        tracked = monitor.extract_tracked(
            bytes.fromhex('02 00 03 00 00 00 00 00'),
            bytes.fromhex('3c 00 19 00 00 32 01 00'),
            bytes.fromhex('06 0c 0f 12 16 17 00 00'))
        self.assertEqual(tracked, {'g0_0_hex': '02', 'g0_2_bit1': 1, 'g1_6_hex': '01'})
        tracked = monitor.extract_tracked(
            bytes.fromhex('04 00 01 00 00 00 00 00'),
            bytes.fromhex('3c 00 19 00 00 32 00 00'),
            bytes.fromhex('06 0c 0f 12 16 17 00 00'))
        self.assertEqual(tracked['g0_2_bit1'], 0)
        self.assertEqual(tracked['g1_6_hex'], '00')

    def test_byte_changes_first_and_subsequent(self):
        g0 = bytes.fromhex('04 00 03 00 00 00 00 00')
        g1 = bytes.fromhex('3c 00 19 00 00 32 01 00')
        g2 = bytes.fromhex('06 0c 0f 12 16 17 00 00')
        blocks, text, changes = monitor.format_byte_changes(None, g0, g1, g2)
        self.assertEqual((blocks, text, changes), ('', '', []))
        new_g0 = bytes.fromhex('02 00 01 00 00 00 00 00')
        new_g1 = bytes.fromhex('3c 00 19 00 00 32 00 00')
        blocks, text, changes = monitor.format_byte_changes(
            {'G0': g0, 'G1': g1, 'G2': g2}, new_g0, new_g1, g2)
        self.assertEqual(blocks, 'G0,G1')
        self.assertEqual(changes, ['G0[0]:04->02', 'G0[2]:03->01', 'G1[6]:01->00'])
        self.assertIn('G1[6]:01->00', text)

    def test_write_sample_csv_and_raw_hex_log(self):
        outputs = self._outputs()
        reads = [
            {'name': 'G0', 'cmd': 'A2/09/02', 'raw': bytes.fromhex('04 00 03 00 00 00 00 00'), 'mono_ms': 1000},
            {'name': 'G1', 'cmd': 'A2/09/05', 'raw': bytes.fromhex('3c 00 19 00 00 32 01 00'), 'mono_ms': 1000},
            {'name': 'G2', 'cmd': 'A2/09/06', 'raw': bytes.fromhex('06 0c 0f 12 16 17 00 00'), 'mono_ms': 1000},
        ]
        outputs.write_sample(
            mono_start_ms=1000, mono_end_ms=1001, wallclock_utc=self.wallclock(),
            elapsed_ms=0.0, g0=reads[0]['raw'], g1=reads[1]['raw'], g2=reads[2]['raw'], reads=reads)
        new_g0 = bytes.fromhex('02 00 01 00 00 00 00 00')
        new_g1 = bytes.fromhex('3c 00 19 00 00 32 00 00')
        outputs.write_sample(
            mono_start_ms=1250, mono_end_ms=1251, wallclock_utc=self.wallclock(),
            elapsed_ms=250.0, g0=new_g0, g1=new_g1, g2=reads[2]['raw'], reads=reads)
        outputs.write_marker(
            event='PLAY', event_source='stdin', mono_ms=1100, elapsed_ms=100.0,
            wallclock_utc=self.wallclock(),
            snapshot={'g0': new_g0, 'g1': new_g1, 'g2': reads[2]['raw'],
                      'tracked': monitor.extract_tracked(new_g0, new_g1, reads[2]['raw'])})
        outputs.close()
        with outputs.csv_path.open(newline='', encoding='utf-8') as handle:
            rows = list(csv.DictReader(handle))
        self.assertEqual(list(rows[0].keys()), monitor.CSV_FIELDS)
        self.assertEqual([row['record_type'] for row in rows], ['sample', 'sample', 'marker'])
        self.assertEqual(rows[1]['changed_blocks'], 'G0,G1')
        self.assertIn('G1[6]:01->00', rows[1]['byte_changes'])
        self.assertEqual(rows[2]['event'], 'PLAY')
        raw = outputs.raw_path.read_text(encoding='utf-8')
        self.assertIn('raw24=04000300000000003c00190000320100060c0f1216170000', raw)
        self.assertIn('CHANGE G1[6]:01->00', raw)
        self.assertIn('MARKER event=PLAY source=stdin', raw)
        self.assertIn('SYNTHETIC DEMO DATA', raw)

    def test_session_120_seconds_supported_with_fake_clock(self):
        clock = FakeClock()
        outputs = self._outputs('duration120', origin='test')
        dsp = FakeDsp()
        result = monitor.run_session(
            dsp=dsp, outputs=outputs, duration_s=120.0, interval_ms=250,
            clock_ns=clock.ns, sleep=clock.sleep, wallclock_fn=self.wallclock)
        outputs.close()
        self.assertEqual(result.exit_code, 0)
        self.assertEqual(result.samples, 480)  # t=0 .. 119.75 s at 250 ms
        self.assertEqual(dsp.transport.calls[:3], [2, 5, 6])
        self.assertEqual(len(dsp.transport.calls), 480 * 3)
        self.assertFalse(result.errors)

    def test_marker_file_events_and_stop(self):
        marker_file = self.tmp_path / 'markers.txt'
        marker_file.write_text('PLAY\nBT_ACTIVE\nSTOP\n', encoding='utf-8')
        clock = FakeClock()
        outputs = self._outputs('markers', origin='test')
        result = monitor.run_session(
            dsp=FakeDsp(), outputs=outputs, duration_s=10.0, interval_ms=250,
            marker_file=marker_file, clock_ns=clock.ns, sleep=clock.sleep,
            wallclock_fn=self.wallclock)
        outputs.close()
        self.assertEqual(result.exit_code, 0)
        self.assertEqual(result.samples, 0)  # STOP observed before first sample
        self.assertEqual([m['event'] for m in outputs.markers], ['PLAY', 'BT_ACTIVE'])
        raw = outputs.raw_path.read_text(encoding='utf-8')
        self.assertIn('MARKER event=PLAY source=marker_file', raw)

    def test_malformed_response_aborts_without_retry(self):
        clock = FakeClock()
        outputs = self._outputs('error', origin='test')
        dsp = FakeDsp(fail_on=2)
        result = monitor.run_session(
            dsp=dsp, outputs=outputs, duration_s=10.0, interval_ms=250,
            clock_ns=clock.ns, sleep=clock.sleep, wallclock_fn=self.wallclock)
        outputs.close()
        self.assertEqual(result.exit_code, 2)
        self.assertEqual(dsp.transport.calls, [2])  # exactly one G0 read; no retry
        self.assertEqual(result.errors, 1)
        self.assertEqual(result.samples, 0)
        with outputs.csv_path.open(newline='', encoding='utf-8') as handle:
            rows = list(csv.DictReader(handle))
        self.assertEqual(rows[-1]['record_type'], 'error')
        self.assertIn('read failed', rows[-1]['note'])
        self.assertIn('ERROR read failed', outputs.raw_path.read_text(encoding='utf-8'))

    def test_version_failure_aborts_without_polling(self):
        class VersionFailDsp:
            @property
            def version(self):
                raise ProtocolError('bad version response')
            def close(self):
                pass
        clock = FakeClock()
        outputs = self._outputs('version-error', origin='test')
        result = monitor.run_session(
            dsp=VersionFailDsp(), outputs=outputs, duration_s=10.0, interval_ms=250,
            clock_ns=clock.ns, sleep=clock.sleep, wallclock_fn=self.wallclock)
        outputs.close()
        self.assertEqual(result.exit_code, 2)
        self.assertEqual(result.samples, 0)
        self.assertIn('version verification failed', result.error_message)

    def test_analyzer_csv_import_and_alignment(self):
        path = self.tmp_path / 'logic.csv'
        path.write_text('time_ms,pb8,pb9\n0,0,0\n10,1,0\n20,1,1\n30,0,1\n', encoding='utf-8')
        result = monitor.load_analyzer_capture(path, offset_ms=50)
        self.assertTrue(result['aligned'])
        self.assertEqual(result['offset_ms'], 50.0)
        edges = [(e['signal'], e['t_capture_ms'], e['t_elapsed_ms'], e['new']) for e in result['edges']]
        self.assertEqual(edges, [
            ('PB8', 10.0, 60.0, 1), ('PB9', 20.0, 70.0, 1), ('PB8', 30.0, 80.0, 0)])
        unaligned = monitor.load_analyzer_capture(path, offset_ms=None)
        self.assertFalse(unaligned['aligned'])
        self.assertEqual(unaligned['offset_ms'], 0.0)

    def test_analyzer_sr_import(self):
        path = self.tmp_path / 'capture.sr'
        samples = bytes([0, 0, 1, 1, 3, 3, 2, 2])  # bit0=PB8, bit1=PB9
        with zipfile.ZipFile(path, 'w') as archive:
            archive.writestr('metadata', 'sigrok\nsamplerate=1000 Hz\nunitsize=1\ntotal probes=2\n')
            archive.writestr('logic-1-1', samples)
        result = monitor.load_analyzer_capture(path, pb8_channel=0, pb9_channel=1, offset_ms=100)
        edges = [(e['signal'], e['t_capture_ms'], e['t_elapsed_ms'], e['new']) for e in result['edges']]
        self.assertEqual(edges, [
            ('PB8', 2.0, 102.0, 1), ('PB8', 6.0, 106.0, 0), ('PB9', 4.0, 104.0, 1)])
        self.assertEqual(result['format'], 'sigrok_sr')
        self.assertEqual(result['sample_rate_hz'], 1000)

    def test_timeline_correlation_includes_markers_fields_and_edges(self):
        samples = [
            {'seq': 1, 'elapsed_ms': 0.0, 'mono_ms': 1000,
             'tracked': {'g0_0_hex': '04', 'g0_2_bit1': 1, 'g1_6_hex': '01'}},
            {'seq': 2, 'elapsed_ms': 250.0, 'mono_ms': 1250,
             'tracked': {'g0_0_hex': '02', 'g0_2_bit1': 0, 'g1_6_hex': '00'}},
        ]
        markers = [{'event': 'PLAY', 'event_source': 'stdin', 'elapsed_ms': 100.0, 'mono_ms': 1100}]
        analyzer = {'edges': [
            {'signal': 'PB8', 't_capture_ms': 90.0, 't_elapsed_ms': 90.0, 'old': 0, 'new': 1},
            {'signal': 'PB9', 't_capture_ms': 110.0, 't_elapsed_ms': 110.0, 'old': 0, 'new': 1},
        ]}
        events = monitor.build_timeline_events(samples, markers, analyzer)
        self.assertEqual([e['event'] for e in events],
                         ['PB8', 'MARKER:PLAY', 'PB9', 'G0[0]', 'G0[2] bit1', 'G1[6]'])
        self.assertTrue(all(e['provisional'] for e in events))
        self.assertEqual(monitor.marker_intervals(
            markers + [{'event': 'PAUSE', 'event_source': 'stdin', 'elapsed_ms': 300.0, 'mono_ms': 1300}]),
            [('PLAY', 'PAUSE', 200.0)])

    def test_timeline_written_with_provisional_note_and_analyzer_warning(self):
        analyzer_path = self.tmp_path / 'logic.csv'
        analyzer_path.write_text('time_ms,pb8,pb9\n0,0,0\n10,1,0\n', encoding='utf-8')
        analyzer = monitor.load_analyzer_capture(analyzer_path, offset_ms=None)
        outputs = self._outputs('timeline', origin='test')
        outputs.write_sample(
            mono_start_ms=1000, mono_end_ms=1001, wallclock_utc=self.wallclock(),
            elapsed_ms=0.0, g0=bytes.fromhex('04 00 03 00 00 00 00 00'),
            g1=bytes.fromhex('3c 00 19 00 00 32 01 00'),
            g2=bytes.fromhex('06 0c 0f 12 16 17 00 00'), reads=[])
        outputs.write_sample(
            mono_start_ms=1250, mono_end_ms=1251, wallclock_utc=self.wallclock(),
            elapsed_ms=250.0, g0=bytes.fromhex('02 00 01 00 00 00 00 00'),
            g1=bytes.fromhex('3c 00 19 00 00 32 00 00'),
            g2=bytes.fromhex('06 0c 0f 12 16 17 00 00'), reads=[])
        outputs.write_marker(event='PAUSE', event_source='stdin', mono_ms=1300,
                             elapsed_ms=300.0, wallclock_utc=self.wallclock(), snapshot=None)
        path = outputs.write_timeline(analyzer=analyzer, interval_ms=250, duration_ms=1000)
        outputs.close()
        text = path.read_text(encoding='utf-8')
        self.assertIn('PROVISIONAL/UNVERIFIED', text)
        self.assertIn('ASSUMED ZERO', text)
        self.assertIn('MARKER:PAUSE', text)
        self.assertIn('G0[0]', text)
        self.assertIn('PB8', text)
        self.assertIn('G1[6]', text)

    def test_script_has_no_write_calls_or_a1_frames(self):
        source = (ROOT / 'monitor_input_source.py').read_text(encoding='utf-8')
        tree = ast.parse(source)
        forbidden_calls = {'write_record', 'write_report', 'write_r33', 'write_global', 'write_globals'}
        local_log_methods = {'write_sample', 'write_marker', 'write_error', 'write_timeline'}
        for node in ast.walk(tree):
            if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute):
                self.assertNotIn(node.func.attr, forbidden_calls)
                if node.func.attr.startswith('write_'):
                    self.assertIn(node.func.attr, local_log_methods,
                                  f'non-logging write-like call found: {node.func.attr}')
        self.assertNotIn("'0xa1'", source)
        self.assertNotIn('0xA1', source)
        self.assertEqual([item[0] for item in monitor.GLOBAL_COMMANDS], [2, 5, 6])
        self.assertEqual([item[2] for item in monitor.GLOBAL_COMMANDS],
                         ['A2/09/02', 'A2/09/05', 'A2/09/06'])

    def test_demo_uses_mock_and_is_labelled_synthetic(self):
        clock = FakeClock()
        device_score = ZAC009.mock()
        outputs = self._outputs('demo-engine', origin='synthetic_demo')
        result = monitor.run_session(
            dsp=device_score, outputs=outputs, duration_s=4.0, interval_ms=250,
            demo_schedule=[(200, 'RCA_ACTIVE'), (800, 'PLAY'), (850, 'BT_ACTIVE'),
                           (2800, 'PAUSE'), (3100, 'RCA_ACTIVE')],
            clock_ns=clock.ns, sleep=clock.sleep, wallclock_fn=self.wallclock)
        outputs.close()
        self.assertEqual(result.exit_code, 0)
        self.assertGreater(result.samples, 0)
        text = outputs.raw_path.read_text(encoding='utf-8')
        self.assertIn('SYNTHETIC DEMO DATA', text)
        self.assertIn('data_origin=synthetic_demo', text)

    def test_analyzer_info_reports_unknown_model_and_formats(self):
        info = monitor.detect_analyzer_info()
        self.assertIn('unknown', info['logic_analyzer_model'])
        self.assertIn('supported_tools', info)
        self.assertTrue(any('.sr' in item for item in info['supported_import_formats']))


if __name__ == '__main__':
    unittest.main()
