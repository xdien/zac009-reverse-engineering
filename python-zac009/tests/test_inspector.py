import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from test_zac009 import Fake, ROOT, VERSION_RSP, synthetic_reports
from zac009 import ReadOnlyClient
from zac009.__main__ import main
from zac009.export import export_banks, sha256
from zac009.inspector import format_inspection, inspect_export

FIXTURE = json.loads(Path(__file__).with_name('inspector_fixture.json').read_text())
FW = ROOT / 'input/flash_64k.bin'


def make_export(path, fail=None, version=True):
    replies = [VERSION_RSP] if version else []
    if version:
        for group, count, size in [(3, 5, 288), (4, 10, 296)]:
            for i in range(count):
                if (group, i) == fail:
                    # No later replies: export stops on the first failure.
                    export_banks(ReadOnlyClient(Fake(replies)), path, source='synthetic inspector regression')
                    return
                raw = bytearray(size)
                if group == 4:
                    for record in FIXTURE['records']:
                        if record['output'] == i:
                            offset = record['record'] * 8
                            raw[offset:offset+8] = bytes.fromhex(record['runtime'])
                replies.extend(synthetic_reports(bytes((0x53, 1, 0, group, i, 0x77, 0, 0)), raw))
    export_banks(ReadOnlyClient(Fake(replies)), path, source='synthetic inspector regression')


class InspectTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.path = self.root / 'export'

    def test_capture_excerpts_and_static_transport(self):
        make_export(self.path)
        report = inspect_export(self.path)
        self.assertTrue(report['complete'])
        self.assertEqual(report['summary']['observed_verbatim_records'], 360)
        self.assertEqual(report['summary']['bank03_observed_zero_bytes'], 1440)
        self.assertEqual(report['summary']['eq_slot_comparisons'], 0)
        self.assertEqual(report['banks']['03']['blocks'][0]['records'][0]['usart2']['path'],
                         'not_sent_by_traced_paths')
        for f in FIXTURE['records']:
            r = report['banks']['04']['blocks'][f['output']]['records'][f['record']]
            self.assertEqual(r['bank_offset'], f['bank_offset'])
            self.assertEqual(r['runtime_hex'], f['runtime'])
            self.assertIsNone(r['template_hex'])
            self.assertEqual(r['usart2']['predicted_payload_hex_if_applied'], f['runtime'] if f['tx'] else None)
            if 'u16le' in f:
                self.assertEqual([x['runtime_value'] for x in r['fields'][:3]], f['u16le'])
                self.assertEqual([x['usart2_frame_offset'] for x in r['fields']], [12, 14, 16, 18])
        r31 = report['banks']['04']['blocks'][0]['records'][31]
        f31 = next(f for f in r31['fields'] if f['offset'] == 2)
        self.assertEqual((f31['runtime_value'], f31['semantic_confidence']), (600, 'high'))
        self.assertIn('r31_local', f31['evidence'])

    @unittest.skipUnless(FW.is_file(), 'pinned workspace flash not distributed with package')
    def test_fallback_fixture_and_separation_on_partial(self):
        make_export(self.path, fail=(4, 1))
        report = inspect_export(self.path, firmware=FW)
        blocks = report['banks']['04']['blocks']
        for f in FIXTURE['records']:
            r = blocks[f['output']]['records'][f['record']]
            self.assertEqual(r['template_hex'], f['template'])
            self.assertEqual(r['template_address'], f['flash_va'])
            if f['output'] != 0:
                self.assertIsNone(r['runtime_hex'])
                self.assertIsNone(r['differing_byte_offsets'])
                self.assertIsNone(r['packed_aggregate_offset'])
                self.assertIsNone(r['usart2']['predicted_payload_hex_if_applied'])
                self.assertTrue(all(v['runtime_value'] is None for v in r['fields']))
        self.assertEqual([b['status'] for b in blocks], ['ok', 'failed'] + ['not_attempted'] * 8)
        self.assertEqual(report['summary']['eq_slot_comparisons'], 31)
        self.assertEqual(blocks[0]['records'][2]['differing_byte_offsets'], [2, 4])
        self.assertIn('not_attempted', format_inspection(report))
        bad = self.root / 'flash.bin'
        data = bytearray(FW.read_bytes())
        data[-1] ^= 1
        bad.write_bytes(data)
        with self.assertRaisesRegex(ValueError, 'pinned original'):
            inspect_export(self.path, firmware=bad)

    def test_partial_without_version_no_fabricated_runtime(self):
        make_export(self.path, version=False)
        report = inspect_export(self.path)
        self.assertFalse(report['complete'])
        self.assertEqual(report['summary']['observed_blocks'], {'03': 0, '04': 0})
        self.assertEqual(report['summary']['bank03_observed_bytes'], 0)
        self.assertEqual(report['summary']['eq_runtime_counts']['frequency_code_candidate'], {})
        for b in report['banks']['04']['blocks']:
            self.assertIsNone(b['runtime_zero_bytes'])
            self.assertTrue(all(r['runtime_hex'] is None for r in b['records']))

    def test_cli_offline_and_no_overwrite(self):
        make_export(self.path, fail=(4, 1))
        out = self.root / 'inspect.json'
        stderr, stdout = io.StringIO(), io.StringIO()
        with patch('zac009.__main__.Hidraw', side_effect=AssertionError('no device access')), \
                contextlib.redirect_stderr(stderr), contextlib.redirect_stdout(stdout):
            args = ['inspect', str(self.path)]
            flags = ['--format', 'json', '--output', str(out)]
            self.assertEqual(main(args), 0)
            self.assertIn('crossover-like pair', stdout.getvalue())
            self.assertEqual(main(args + flags), 0)
            original = out.read_bytes()
            self.assertFalse(json.loads(original)['complete'])
            self.assertEqual(main(args + flags), 1)
            self.assertEqual(out.read_bytes(), original)
            self.assertEqual(main(args + ['--output', str(self.path / 'new.txt')]), 1)
            self.assertFalse((self.path / 'new.txt').exists())

    def test_tamper_rejected_at_file_aggregate_and_block_layers(self):
        make_export(self.path)
        aggregate, bank = (self.path / f for f in ['all-banks.bin', 'bank-04.bin'])
        data = bytearray(bank.read_bytes())
        data[16] ^= 1
        bank.write_bytes(data)
        with self.assertRaisesRegex(ValueError, 'SHA-256 mismatch'):
            inspect_export(self.path)
        meta = self.path / 'manifest.json'
        doc = json.loads(meta.read_bytes())
        doc['banks']['04']['sha256'] = sha256(data)
        meta.write_text(json.dumps(doc))
        with self.assertRaisesRegex(ValueError, 'aggregate mismatch'):
            inspect_export(self.path)
        new = aggregate.read_bytes()[:1440] + data
        aggregate.write_bytes(new)
        doc['aggregate']['sha256'] = sha256(new)
        meta.write_text(json.dumps(doc))
        with self.assertRaisesRegex(ValueError, 'block hash/size mismatch'):
            inspect_export(self.path)

    @unittest.skipUnless((ROOT / 'python-zac009/export-01/bank-04.bin').is_file(), 'owner snapshot not distributed')
    def test_fixture_matches_original_capture_bytes(self):
        bank = (ROOT / 'python-zac009/export-01/bank-04.bin').read_bytes()
        self.assertIn(sha256(bank), FIXTURE['provenance']['snapshot'])
        for f in FIXTURE['records']:
            at = f['bank_offset']
            self.assertEqual(bank[at:at+8].hex(), f['runtime'])
