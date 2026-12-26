#!/usr/bin/env python3
"""Offline tests for polarity_phase1.py (NO hardware access anywhere)."""
from __future__ import annotations

import hashlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import polarity_phase1 as pp  # noqa: E402
import time_alignment_phase2 as ta  # noqa: E402
from zac009.client import Client  # noqa: E402
from zac009_sdk.mock_dsp import MockDsp, MockTransport  # noqa: E402

FIXTURE = ROOT / 'python-zac009' / 'tests' / 'fixtures' / 'polarity-h3-block02-20261226.bin'
BLOCK = FIXTURE.read_bytes()
TARGET_OFFSET = 0xF9
EXPECTED_WRITE_FRAME = (
    '77 77 77 ee a1 01 00 04 02 1f 00 00 08 00 '
    '01 01 58 02 00 00 00 06 ed aa'
)


def make_backup(root: Path) -> Path:
    backup_dir = root / 'backup-b02'
    backup_dir.mkdir()
    r31 = BLOCK[0xF8:0x100]
    (backup_dir / 'block-04-b02.bin').write_bytes(BLOCK)
    (backup_dir / 'r31-0x1F-b02.bin').write_bytes(r31)
    manifest = {
        'schema': ta.SCHEMA_BACKUP,
        'firmware_version_ascii': 'MLPH-EV1.03',
        'block': 2,
        'block_bin': 'block-04-b02.bin',
        'r31_bin': 'r31-0x1F-b02.bin',
        'block_sha256': hashlib.sha256(BLOCK).hexdigest(),
        'r31_record_sha256': hashlib.sha256(r31).hexdigest(),
        'r31_record_hex': r31.hex(),
    }
    (backup_dir / 'manifest.json').write_text(json.dumps(manifest), encoding='utf-8')
    return backup_dir


def make_stack(bank_block=BLOCK):
    device = MockDsp(bank04=bytes(bank_block) * 10)
    transport = MockTransport(device)
    client = Client(transport)
    return device, transport, client


def count_a1(transport):
    return sum(1 for report in transport.sent_reports if report[4] == 0xa1)


class PolarityExperimentTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.backup = pp.load_verified_backup(make_backup(Path(self.tmp.name)))
        self.device, self.transport, self.client = make_stack()

    def test_dry_run_plans_exactly_offset_f9_and_sends_nothing(self):
        result = pp.execute_write(self.client, self.backup, execute=False)
        self.assertEqual(result['status'], 'dry_run')
        self.assertEqual(result['writes_sent'], 0)
        self.assertEqual(result['changed_offsets'], [TARGET_OFFSET])
        self.assertEqual(result['payload_hex'], '0101580200000006')
        self.assertEqual(result['expected_block_sha256'],
                         pp.EXPECTED_AFTER_BLOCK_SHA256)
        self.assertEqual(result['frame_hex'], EXPECTED_WRITE_FRAME)
        self.assertEqual(count_a1(self.transport), 0)

    def test_approved_write_changes_only_offset_f9(self):
        result = pp.execute_write(self.client, self.backup, execute=True,
                                  approve=lambda plan: True)
        self.assertEqual(result['status'], 'verified')
        self.assertEqual(result['writes_sent'], 1)
        self.assertTrue(result['readback_verified'])
        self.assertFalse(result['persisted_verified'])
        self.assertEqual(count_a1(self.transport), 1)
        live = bytes(self.device.bank04[2 * 296:3 * 296])
        diffs = [i for i, (a, b) in enumerate(zip(BLOCK, live)) if a != b]
        self.assertEqual(diffs, [TARGET_OFFSET])
        self.assertEqual(live[TARGET_OFFSET], 1)
        self.assertEqual(live[0xFE], BLOCK[0xFE])

    def test_restore_dry_run_execute_and_already_original(self):
        pp.execute_write(self.client, self.backup, execute=True,
                         approve=lambda plan: True)
        dry = pp.execute_restore(self.client, self.backup, execute=False)
        self.assertEqual(dry['status'], 'dry_run')
        self.assertEqual(dry['payload_hex'], '0100580200000006')
        self.assertEqual(count_a1(self.transport), 1)
        restored = pp.execute_restore(self.client, self.backup, execute=True,
                                      approve=lambda plan: True)
        self.assertEqual(restored['status'], 'RESTORED_VERIFIED')
        self.assertEqual(restored['readback_block_sha256'], self.backup.block_sha256)
        self.assertEqual(count_a1(self.transport), 2)
        again = pp.execute_restore(self.client, self.backup, execute=False)
        self.assertEqual(again['status'], 'ALREADY_ORIGINAL')
        self.assertEqual(again['writes_sent'], 0)

    def test_unapproved_write_sends_nothing(self):
        result = pp.execute_write(self.client, self.backup, execute=True,
                                  approve=lambda plan: False)
        self.assertEqual(result['status'], 'not_approved')
        self.assertEqual(result['writes_sent'], 0)
        self.assertEqual(count_a1(self.transport), 0)

    def test_baseline_mismatch_is_refused(self):
        changed = bytearray(BLOCK)
        changed[0] ^= 0xFF
        result = pp.build_write_plan(bytes(changed), self.backup)
        self.assertEqual(result['status'], 'REFUSED_BASELINE_MISMATCH')
        self.assertEqual(result['writes_sent'], 0)
        self.assertEqual(result['diffs'][0]['offset'], 0)

    def test_non_tty_prompt_refuses(self):
        plan = pp.build_write_plan(BLOCK, self.backup)
        out = io.StringIO()
        with mock.patch.object(sys, 'stdin', io.StringIO()):
            self.assertFalse(pp.approve_plan(plan, out=out))
        self.assertIn('Non-interactive stdin refused', out.getvalue())

    def test_restore_refuses_unrelated_diff(self):
        changed = bytearray(BLOCK)
        changed[TARGET_OFFSET] = 1
        changed[0] ^= 0xFF
        result = pp.build_restore_plan(bytes(changed), self.backup)
        self.assertEqual(result['status'], 'REFUSED_BASELINE_MISMATCH')
        self.assertEqual(result['writes_sent'], 0)


if __name__ == '__main__':
    unittest.main()
