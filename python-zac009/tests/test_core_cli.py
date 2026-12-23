"""Offline subprocess tests for the Core SDK v0.1 CLI (``python3 -m zac009``).

All CLI calls use ``--mock`` (in-memory MockDsp): no hardware is opened, no
hidraw/serial device is touched. Dry-run and confirmation behavior is verified
through the mock protocol log (``--mock-log``): every real record write is a
``direction == "request"`` entry with ``kind == "0xa1"``.
"""
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1]


def make_bank():
    bank = bytearray(2960)
    base = 7 * 296  # H8 -> block 7
    records = {
        0x13: '4006580270000000',  # r19 PEQ band baseline
        0x1F: '0100580200000006',  # r31 enable=1, gain raw 600, eq_on=0, preset=6
        0x20: '3c000001803e0001',  # r32 HPF 60 / LPF 16000, filter codes 00 01
        0x21: '64' * 8,            # r33 all 8 lanes on
        0x22: '04003800f4010100',  # r34 channel id + preamble
        0x23: 'a4013800f4010001',  # r35 form A flag 1
        0x24: '7a7a000000000000',  # r36 non-zero unknown bytes
    }
    for rec, hexs in records.items():
        data = bytes.fromhex(hexs)
        assert len(data) == 8
        bank[base + rec * 8:base + rec * 8 + 8] = data
    return bytes(bank)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


class CliTestBase(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls._tmp = tempfile.TemporaryDirectory(prefix='zac009-cli-test-')
        cls.tmp = Path(cls._tmp.name)
        cls.base = make_bank()
        cls.bank_file = cls.tmp / 'h8-bank.bin'
        cls.bank_file.write_bytes(cls.base)
        mutated = bytearray(cls.base)
        mbase = 7 * 296
        mutated[mbase + 31 * 8:mbase + 31 * 8 + 8] = bytes.fromhex('01001c0200000006')
        mutated[mbase + 33 * 8:mbase + 33 * 8 + 8] = bytes.fromhex('6400640000000000')
        mutated[mbase + 36 * 8:mbase + 36 * 8 + 8] = bytes.fromhex('7a7a0000000000ff')
        cls.mutated = bytes(mutated)
        cls.mutated_file = cls.tmp / 'h8-bank-mutated.bin'
        cls.mutated_file.write_bytes(cls.mutated)
        cls.mock = ['--mock', '--mock-bank', str(cls.bank_file)]
        cls.mut_mock = ['--mock', '--mock-bank', str(cls.mutated_file)]

    @classmethod
    def tearDownClass(cls):
        cls._tmp.cleanup()

    def run_cli(self, args, *, stdin=None, timeout=60):
        env = dict(os.environ)
        env['PYTHONPATH'] = str(PROJECT)
        return subprocess.run([sys.executable, '-m', 'zac009', *args], cwd=PROJECT,
                              capture_output=True, text=True, timeout=timeout,
                              input=stdin, env=env)

    def run_json(self, args, expect_rc=0):
        proc = self.run_cli([*args, '--json'] if '--json' not in args else args)
        self.assertEqual(proc.returncode, expect_rc,
                         f'args={args}\nstdout={proc.stdout}\nstderr={proc.stderr}')
        if expect_rc == 0:
            return json.loads(proc.stdout)
        return proc

    def write_requests(self, log_path):
        path = Path(log_path)
        if not path.exists():
            return []
        entries = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
        return [e for e in entries
                if e.get('direction') == 'request' and e.get('kind') == '0xa1']

    def new_log(self, name):
        return self.tmp / name


class CliCapabilityAndReadTests(CliTestBase):
    def test_help_lists_no_forbidden_commands(self):
        proc = self.run_cli(['--help'])
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertNotIn('factory-reset', proc.stdout)
        self.assertNotIn('firmware-update', proc.stdout)
        self.assertIn('factory reset', proc.stdout)
        for forbidden in ('factory-reset', 'factory_reset', 'firmware-update',
                          'firmware_update', 'reset'):
            with self.subTest(command=forbidden):
                bad = self.run_cli([forbidden])
                self.assertEqual(bad.returncode, 2)
                self.assertIn('invalid choice', bad.stderr)

    def test_source_has_no_write_path_and_mock_flags_are_gated(self):
        proc = self.run_cli([*self.mock, 'source', '--apply', '--confirm'])
        self.assertEqual(proc.returncode, 2)
        self.assertIn('unrecognized arguments', proc.stderr)
        for args in (['--mock-bank', str(self.bank_file), 'info'],
                     ['--mock-log', str(self.new_log('x.jsonl')), 'info']):
            with self.subTest(args=args):
                bad = self.run_cli(args)
                self.assertEqual(bad.returncode, 2)
                self.assertIn('require --mock', bad.stderr)

    def test_read_only_commands_json(self):
        info = self.run_json([*self.mock, 'info'])
        self.assertIs(info['mock'], True)
        self.assertEqual(info['version'], 'MLPH-EV1.03')
        self.assertEqual(info['core_version'], '0.1')
        self.assertIs(info['experimental'], False)
        self.assertIs(info['writes_enabled'], False)
        self.assertIn('factory reset', ' '.join(info['not_available_in_core_v0_1']))
        self.assertEqual(info['indexing']['public_channel'], 'H1..H10 or 1..10')

        status = self.run_json([*self.mock, 'status'])
        self.assertEqual(status['version'], 'MLPH-EV1.03')
        self.assertEqual(status['master_volume']['raw'], 60)
        self.assertEqual(status['master_volume']['gain_db'], -6)
        self.assertIs(status['master_volume']['in_verified_window'], True)
        self.assertEqual(status['source']['source_byte']['label'], 'UNKNOWN')
        self.assertIs(status['source']['switch_api'], False)

        source = self.run_json([*self.mock, 'source'])
        self.assertIs(source['read_only'], True)
        self.assertIs(source['switch_api'], False)
        self.assertEqual(source['source_byte']['label'], 'UNKNOWN')
        self.assertIsNone(source['source_byte']['name'])
        self.assertEqual(source['raw_hex'], '0400010000000000')

        show = self.run_json([*self.mock, 'channel', '8', 'show', '--eq-band', '19'])
        self.assertEqual((show['channel'], show['block']), ('H8', 7))
        self.assertEqual((show['enabled']['enabled'], show['enabled']['raw']), (True, 1))
        self.assertEqual((show['gain']['raw'], show['gain']['gain_db']), (600, 0.0))
        self.assertIs(show['gain']['in_verified_window'], True)
        self.assertEqual(show['crossover']['hpf_freq']['hz'], 60)
        self.assertEqual(show['crossover']['lpf_freq']['hz'], 16000)
        self.assertEqual(show['crossover']['hpf_filter_code']['raw'], 1)
        self.assertEqual(show['routing']['active_lanes'], list(range(8)))
        self.assertEqual(show['record_hex']['r31'], '0100580200000006')
        self.assertEqual(show['record_hex']['r36'], '7a7a000000000000')
        self.assertEqual(show['eq_band']['band'], 19)
        self.assertEqual(show['eq_band']['freq']['raw'], 1600)
        self.assertEqual(show['eq_band']['gain']['raw'], 600)
        self.assertEqual(show['eq_band']['bandwidth']['raw'], 112)

    def test_connection_options_before_and_after_subcommand(self):
        before = self.run_json(['--mock', '--mock-bank', str(self.bank_file), 'info'])
        after = self.run_json(['info', '--mock', '--mock-bank', str(self.bank_file)])
        self.assertEqual(before, after)
        self.assertEqual(self.run_json([*self.mock, '--address', '01', 'info'])['address'], 1)
        bad_timeout = self.run_cli([*self.mock, '--timeout', '99', 'info'])
        self.assertEqual(bad_timeout.returncode, 1)
        self.assertIn('timeout', bad_timeout.stderr)


class CliDryRunAndValidationTests(CliTestBase):
    def test_text_dry_run_is_labelled_and_sends_no_write(self):
        log = self.new_log('text-dry.jsonl')
        proc = self.run_cli([*self.mock, '--mock-log', str(log),
                             'channel', '8', 'mute', '--dry-run'])
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn('DRY-RUN: no write frame sent', proc.stdout)
        self.assertIn('new_record_hex: 0000580200000006', proc.stdout)
        self.assertEqual(self.write_requests(log), [])

    def test_mutations_default_to_dry_run_with_zero_write_frames(self):
        cases = [
            (['channel', '8', 'gain', '--db', '-12'], 31, '0100e00100000006'),
            (['channel', '8', 'mute'], 31, '0000580200000006'),
            (['channel', '8', 'unmute'], 31, '0100580200000006'),
            (['channel', '8', 'enable'], 31, '0100580200000006'),
            (['channel', '8', 'crossover', '--hpf', '100'], 32, '64000001803e0001'),
            (['channel', '8', 'routing', '--lanes', '0,2'], 33, '6400640000000000'),
            (['channel', '8', 'eq', '19', '--freq', '2500', '--db', '-3',
              '--bandwidth', '2.24'], 19, 'c4093a02e0000000'),
        ]
        for index, (cmd, record, new_hex) in enumerate(cases):
            log = self.new_log(f'dry-{index}.jsonl')
            with self.subTest(cmd=cmd):
                payload = self.run_json([*self.mock, '--mock-log', str(log), *cmd])
                self.assertIs(payload['dry_run'], True)
                self.assertIs(payload['written'], False)
                self.assertEqual(payload['status'], 'dry_run')
                self.assertEqual(payload['channel'], 'H8')
                self.assertEqual(payload['block'], 7)
                self.assertEqual(payload['record'], record)
                self.assertEqual(payload['new_record_hex'], new_hex)
                self.assertIs(payload['persisted_verified'], False)
                self.assertEqual(self.write_requests(log), [])
        # Explicit --dry-run matches the default.
        explicit = self.run_json([*self.mock, 'channel', '8', 'gain', '--db', '-6',
                                  '--dry-run'])
        self.assertIs(explicit['dry_run'], True)
        self.assertEqual(explicit['new_record_hex'], '01001c0200000006')
        # Exact diff for the gain plan.
        gain = self.run_json([*self.mock, 'channel', '8', 'gain', '--db', '-12'])
        self.assertEqual(gain['old_record_hex'], '0100580200000006')
        self.assertEqual([(d['record_offset'], d['old'], d['new']) for d in gain['diff']],
                         [(2, '58', 'e0'), (3, '02', '01')])
        self.assertEqual(gain['changed_bytes'], 2)
        eq = self.run_json([*self.mock, 'channel', '8', 'eq', '19', '--freq', '2500',
                            '--db', '-3', '--bandwidth', '2.24'])
        self.assertEqual(eq['patched_fields'], ['freq', 'gain', 'q'])

    def test_apply_requires_confirmation_and_writes_one_frame(self):
        log = self.new_log('apply.jsonl')
        refused = self.run_cli([*self.mock, '--mock-log', str(log),
                                'channel', '8', 'gain', '--db', '-12', '--apply'])
        self.assertEqual(refused.returncode, 2)
        self.assertIn('without explicit confirmation', refused.stderr)
        self.assertEqual(self.write_requests(log), [])

        confirm_only = self.run_cli([*self.mock, 'channel', '8', 'gain', '--db', '-12',
                                     '--confirm'])
        self.assertEqual(confirm_only.returncode, 2)
        self.assertIn('--confirm only applies together with --apply', confirm_only.stderr)

        both = self.run_cli([*self.mock, 'channel', '8', 'gain', '--db', '-12',
                             '--dry-run', '--apply'])
        self.assertEqual(both.returncode, 2)
        self.assertIn('not allowed with argument', both.stderr)

        log2 = self.new_log('apply-ok.jsonl')
        applied = self.run_json([*self.mock, '--mock-log', str(log2),
                                 'channel', '8', 'gain', '--db', '-12',
                                 '--apply', '--confirm'])
        self.assertEqual(applied['status'], 'verified')
        self.assertIs(applied['written'], True)
        self.assertIs(applied['dry_run'], False)
        self.assertEqual(applied['old_record_hex'], '0100580200000006')
        self.assertEqual(applied['new_record_hex'], '0100e00100000006')
        self.assertEqual(applied['readback_record_hex'], '0100e00100000006')
        self.assertIs(applied['diff_within_expected_record'], True)
        self.assertIs(applied['persisted_verified'], False)
        self.assertEqual([(d['record'], d['record_offset'], d['old'], d['new'])
                          for d in applied['diff']], [(31, 2, '58', 'e0'), (31, 3, '02', '01')])
        self.assertEqual(applied['backup']['sha256'], sha256(self.base))
        self.assertEqual(len(self.write_requests(log2)), 1)

    def test_invalid_channel_and_range_rejections(self):
        for bad_channel in ('0', '11', 'H0', 'H11', '-1', 'abc', '8.0'):
            with self.subTest(channel=bad_channel):
                proc = self.run_cli([*self.mock, 'channel', bad_channel, 'show'])
                self.assertEqual(proc.returncode, 1)
                self.assertIn('channel index', proc.stderr)
        cases = [
            (['channel', '8', 'gain', '--db', '-20'], 'outside the verified runtime window'),
            (['channel', '8', 'gain', '--db', '1'], 'outside the verified runtime window'),
            (['channel', '8', 'crossover', '--hpf', '0'], 'outside 1..20000'),
            (['channel', '8', 'crossover', '--lpf', '30000'], 'outside 1..20000'),
            (['channel', '8', 'crossover'], 'needs hpf_hz and/or lpf_hz'),
            (['channel', '8', 'routing', '--lanes', '0,8'], 'route lane 8 outside 0..7'),
            (['channel', '8', 'routing', '--lanes', '0,0'], 'duplicate route lane 0'),
            (['channel', '8', 'eq', '31', '--freq', '100'], 'outside 0..30'),
            (['channel', '8', 'eq', '5', '--db', '200'], 'outside 0..1200'),
            (['channel', '8', 'eq', '5', '--bandwidth', '50'], 'outside software sanity range'),
            (['channel', '8', 'eq', '5'], 'needs freq_hz, gain_db and/or bandwidth_oct'),
        ]
        for args, needle in cases:
            with self.subTest(args=args):
                proc = self.run_cli([*self.mock, *args])
                self.assertEqual(proc.returncode, 1)
                self.assertIn(needle, proc.stderr)
        bad_lanes = self.run_cli([*self.mock, 'channel', '8', 'routing', '--lanes', '0,x'])
        self.assertEqual(bad_lanes.returncode, 2)
        self.assertIn('lanes must be comma-separated', bad_lanes.stderr)


class CliBackupRollbackTests(CliTestBase):
    def test_backup_and_rollback_three_records_in_one_block(self):
        bkdir = self.tmp / 'backups'
        bkdir.mkdir()
        backup = self.run_json([*self.mock, 'backup', str(bkdir), '--label', 'cli-test'])
        bin_path = Path(backup['files']['bin'])
        man_path = Path(backup['files']['manifest'])
        self.assertEqual(bin_path.read_bytes(), self.base)
        self.assertEqual(len(bin_path.read_bytes()), 2960)
        self.assertEqual(sha256(bin_path.read_bytes()), backup['manifest']['sha256'])
        self.assertTrue(man_path.is_file())
        self.assertEqual(json.loads(man_path.read_text()), backup['manifest'])
        metadata = backup['manifest']['metadata']
        self.assertEqual(metadata['version_ascii'], 'MLPH-EV1.03')
        self.assertEqual(metadata['globals_raw_hex'],
                         '04000100000000003c00190000320100060c0f1216170000')
        self.assertEqual(len(backup['manifest']['block_sha256']), 10)

        again = self.run_cli([*self.mock, 'backup', str(bkdir)])
        self.assertEqual(again.returncode, 1)
        self.assertIn('already exists', again.stderr)
        missing_dir = self.run_cli([*self.mock, 'backup', str(self.tmp / 'nope')])
        self.assertEqual(missing_dir.returncode, 1)
        self.assertIn('does not exist', missing_dir.stderr)

        dry_log = self.new_log('rollback-dry.jsonl')
        plan = self.run_json([*self.mut_mock, '--mock-log', str(dry_log),
                              'rollback', str(bin_path)])
        self.assertEqual(plan['status'], 'dry_run')
        self.assertIs(plan['dry_run'], True)
        self.assertIs(plan['written'], False)
        self.assertEqual(plan['changed_records'], 3)
        self.assertEqual([(p['block'], p['record']) for p in plan['plan']],
                         [(7, 31), (7, 33), (7, 36)])
        self.assertEqual(plan['plan'][0]['current_record_hex'], '01001c0200000006')
        self.assertEqual(plan['plan'][0]['target_record_hex'], '0100580200000006')
        self.assertEqual(self.write_requests(dry_log), [])

        no_confirm = self.run_cli([*self.mut_mock, 'rollback', str(bin_path), '--apply'])
        self.assertEqual(no_confirm.returncode, 2)
        self.assertIn('without explicit confirmation', no_confirm.stderr)

        applied = self.run_json([*self.mut_mock, 'rollback', str(bin_path),
                                 '--apply', '--confirm'])
        self.assertEqual(applied['status'], 'restored')
        self.assertIs(applied['diff_zero'], True)
        self.assertIs(applied['written'], True)
        self.assertIs(applied['dry_run'], False)
        self.assertEqual([(w['block'], w['record'], w['from_hex'], w['to_hex'])
                          for w in applied['writes']],
                         [(7, 31, '01001c0200000006', '0100580200000006'),
                          (7, 33, '6400640000000000', '6464646464646464'),
                          (7, 36, '7a7a0000000000ff', '7a7a000000000000')])
        self.assertIs(applied['persisted_verified'], False)
        self.assertEqual(applied['backup']['sha256'], backup['manifest']['sha256'])

    def test_rollback_rejects_tampered_manifest_without_writing(self):
        bkdir = self.tmp / 'tamper'
        bkdir.mkdir()
        backup = self.run_json([*self.mock, 'backup', str(bkdir)])
        bin_path = Path(backup['files']['bin'])
        man_path = Path(backup['files']['manifest'])
        manifest = json.loads(man_path.read_text())
        manifest['sha256'] = '00' * 32
        man_path.write_text(json.dumps(manifest))
        proc = self.run_cli([*self.mut_mock, 'rollback', str(bin_path),
                             '--apply', '--confirm'])
        self.assertEqual(proc.returncode, 1)
        self.assertIn('SHA-256 does not match', proc.stderr)

    def test_rollback_rejects_version_mismatch_without_writing(self):
        bkdir = self.tmp / 'version'
        bkdir.mkdir()
        backup = self.run_json([*self.mock, 'backup', str(bkdir)])
        bin_path = Path(backup['files']['bin'])
        man_path = Path(backup['files']['manifest'])
        manifest = json.loads(man_path.read_text())
        manifest['metadata']['version_hex'] = b'MLPH-EV9.99'.hex()
        manifest['metadata']['version_ascii'] = 'MLPH-EV9.99'
        man_path.write_text(json.dumps(manifest))
        log = self.new_log('version-mismatch.jsonl')
        proc = self.run_cli([*self.mut_mock, '--mock-log', str(log),
                             'rollback', str(bin_path), '--apply', '--confirm'])
        self.assertEqual(proc.returncode, 1)
        self.assertIn('does not match live device version', proc.stderr)
        self.assertEqual(self.write_requests(log), [])


if __name__ == '__main__':
    unittest.main()
