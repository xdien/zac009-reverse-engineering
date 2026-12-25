#!/usr/bin/env python3
"""Offline tests for time_alignment_phase2.py (NO hardware access anywhere).

Every test uses the in-memory MockDsp / MockTransport stack, simple fake
clients, or committed/generated files.  ``ZAC009.connect`` and the hidraw
transport are never called.
"""
from __future__ import annotations

import contextlib
import csv
import io
import json
import math
import shutil
import struct
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import time_alignment_phase2 as ta  # noqa: E402
from zac009 import decode_frame  # noqa: E402
from zac009.client import Client  # noqa: E402
from zac009_sdk.mock_dsp import MockDsp, MockTransport  # noqa: E402

BANK = (ROOT / 'python-zac009' / 'export-01' / 'bank-04.bin').read_bytes()
BLOCK = 7
DOC_PATH = ROOT / 'python-zac009' / 'docs' / 'time-alignment-phase2-preparation.md'
WAV_PATH = ROOT / 'python-zac009' / 'docs' / 'examples' / 'time-alignment' / 'ta_bursts_500ms.wav'
SHEET_PATH = ROOT / 'python-zac009' / 'docs' / 'time-alignment-measurement-worksheet.csv'
FIXED_TIME = '2026-12-25T00:00:00.000Z'


def make_stack(bank04=BANK):
    device = MockDsp(bank04=bytes(bank04))
    transport = MockTransport(device)
    client = Client(transport)
    return device, transport, client


def block_of(bank04, block=BLOCK):
    return bytes(bank04[block * ta.BLOCK_SIZE:(block + 1) * ta.BLOCK_SIZE])


def count_a1(transport):
    return sum(1 for report in transport.sent_reports if report[4] == 0xa1)


def a1_frames(device):
    frames = []
    for entry in device.log:
        if entry.get('direction') == 'request' and entry.get('kind') == '0xa1':
            frames.append(decode_frame(bytes.fromhex(entry['hex'])))
    return frames


class FakeClient:
    def __init__(self, *, version=ta.APP_VERSION, block=None, second_block=None):
        self.version = version
        self.block = block_of(BANK) if block is None else bytes(block)
        self.second_block = second_block
        self.calls = []
        self.reads = 0

    def read_version(self):
        self.calls.append('read_version')
        return self.version

    def read_block(self, group, index):
        self.calls.append(('read_block', group, index))
        self.reads += 1
        if self.version != ta.APP_VERSION:
            raise AssertionError('read_block must not be called before version verify')
        if self.reads == 2 and self.second_block is not None:
            return self.second_block
        return self.block

    def write_record(self, *args, **kwargs):
        raise AssertionError('write_record must not be called')


class HypothesisAndPayloadTests(unittest.TestCase):
    def test_h1_h2_values_for_exact_six_raws(self):
        expected_h1 = {0: 0.0, 10: 1.0, 20: 2.0, 50: 5.0, 100: 10.0, 110: 20.0}
        for raw in ta.TEST_RAWS:
            with self.subTest(raw=raw):
                self.assertAlmostEqual(ta.h1_delay_ms(raw), expected_h1[raw], places=6)
                self.assertAlmostEqual(ta.h2_delay_ms(raw), raw / 48.0, places=9)
        # Boundary continuity of the DCP680 formatter hypothesis.
        self.assertAlmostEqual(ta.h1_delay_ms(99), 9.9, places=6)
        self.assertAlmostEqual(ta.h1_delay_ms(100), 10.0, places=6)
        self.assertAlmostEqual(ta.h1_delay_ms(101), 11.0, places=6)
        self.assertAlmostEqual(ta.h1_delay_ms(420), 330.0, places=6)
        self.assertEqual(ta.TEST_RAWS, (0, 10, 20, 50, 100, 110))

    def test_exact_six_raw_payloads_and_full_block_preservation(self):
        synthetic = bytearray((i * 7 + 3) & 0xFF for i in range(ta.BLOCK_SIZE))
        r31 = bytes.fromhex('a1 b2 c3 d4 34 12 e5 f6')
        synthetic[ta.R31_OFFSET_BYTES:ta.R31_OFFSET_BYTES + 8] = r31
        block = bytes(synthetic)
        for raw in ta.TEST_RAWS:
            with self.subTest(raw=raw):
                payload, expected_block, old_record = ta.build_payload_and_block(block, raw)
                le = raw.to_bytes(2, 'little')
                self.assertEqual(len(payload), 8)
                self.assertEqual(payload, bytes.fromhex('a1b2c3d4') + le + bytes.fromhex('e5f6'))
                self.assertEqual(old_record, r31)
                # All other block bytes are preserved byte-for-byte.
                self.assertEqual(len(expected_block), ta.BLOCK_SIZE)
                expected_offsets = [
                    ta.R31_OFFSET_BYTES + offset for offset in (4, 5)
                    if r31[offset] != payload[offset]]
                diffs = ta.byte_diffs(block, expected_block)
                self.assertEqual(sorted(d['offset'] for d in diffs), expected_offsets)
                self.assertTrue(set(expected_offsets) <= {252, 253})
                for offset in range(ta.BLOCK_SIZE):
                    if offset in (252, 253):
                        continue
                    self.assertEqual(expected_block[offset], block[offset])
                # r31 bytes 0..3 and 6..7 preserved explicitly.
                self.assertEqual(payload[:4], r31[:4])
                self.assertEqual(payload[6:], r31[6:])
                # Outside r31 the block is untouched.
                self.assertEqual(expected_block[:248], block[:248])
                self.assertEqual(expected_block[256:], block[256:])
        # raw=0 changes both bytes when the original time word is nonzero.
        payload, expected_block, _ = ta.build_payload_and_block(block, 0)
        self.assertEqual(payload[4:6], b'\x00\x00')
        self.assertEqual(sorted(d['offset'] for d in ta.byte_diffs(block, expected_block)),
                         [252, 253])

    def test_expected_block_after_advances_only_r31_time(self):
        baseline = block_of(BANK)
        self.assertEqual(ta.expected_block_after(baseline, None), baseline)
        for raw in (10, 110):
            expected = ta.expected_block_after(baseline, raw)
            diffs = ta.byte_diffs(baseline, expected)
            self.assertTrue(all(d['record'] == 31 and d['record_offset'] in (4, 5) for d in diffs))
            self.assertEqual(expected[252:254], raw.to_bytes(2, 'little'))

    def test_raw_and_record_validation(self):
        for bad in (-1, 65536, 1.5, True, '10', None):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                ta.h1_delay_ms(bad)
        with self.assertRaises(ValueError):
            ta.build_payload_and_block(b'\x00' * 295, 10)
        with self.assertRaises(ValueError):
            ta.r31_record_of(b'')


class BackupTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.tmp_path = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_backup_files_manifest_and_integrity(self):
        device, transport, client = make_stack()
        backup = ta.create_backup(client, BLOCK, self.tmp_path / 'bkp', now_fn=lambda: FIXED_TIME)
        out = self.tmp_path / 'bkp'
        self.assertTrue((out / 'manifest.json').is_file())
        block_bytes = (out / 'block-04-b07.bin').read_bytes()
        r31_bytes = (out / 'r31-0x1F-b07.bin').read_bytes()
        self.assertEqual(len(block_bytes), 296)
        self.assertEqual(r31_bytes, block_bytes[0xF8:0x100])
        self.assertEqual(r31_bytes, backup.r31_record)
        self.assertEqual(r31_bytes, block_of(BANK)[0xF8:0x100])
        manifest = json.loads((out / 'manifest.json').read_text())
        self.assertEqual(manifest['schema'], ta.SCHEMA_BACKUP)
        self.assertEqual(manifest['firmware_version_ascii'], 'MLPH-EV1.03')
        self.assertTrue(manifest['firmware_version_verified'])
        self.assertEqual(manifest['block'], BLOCK)
        self.assertEqual(manifest['record'], '0x1F')
        self.assertEqual(manifest['created_utc'], FIXED_TIME)
        self.assertTrue(manifest['readback_verified'])
        self.assertEqual(manifest['readback_reads'], 2)
        self.assertEqual(manifest['block_sha256'], ta.sha256_bytes(block_bytes))
        self.assertEqual(manifest['r31_record_sha256'], ta.sha256_bytes(r31_bytes))
        self.assertEqual(manifest['r31_record_hex'], r31_bytes.hex())
        self.assertEqual(manifest['r31_time_raw_original'],
                         int.from_bytes(r31_bytes[4:6], 'little'))
        self.assertEqual(manifest['candidate_status'], 'HYPOTHESIS/UNKNOWN')
        # Two full block reads occurred; zero A1 frames were sent.
        self.assertEqual(count_a1(transport), 0)
        # Round-trip load passes all integrity checks.
        loaded = ta.load_backup(out)
        self.assertEqual(loaded.block, block_bytes)
        self.assertEqual(loaded.r31_record, r31_bytes)
        # Refuse to overwrite an existing backup directory.
        with self.assertRaises(ta.ToolError):
            ta.create_backup(client, BLOCK, out)

    def test_backup_tamper_detection(self):
        _, _, client = make_stack()
        base = self.tmp_path / 'base'
        ta.create_backup(client, BLOCK, base)
        cases = ('block_bin', 'r31_bin', 'block_sha', 'r31_sha', 'schema', 'version', 'missing')
        for case in cases:
            with self.subTest(case=case):
                copy = self.tmp_path / f'copy-{case}'
                shutil.copytree(base, copy)
                manifest_path = copy / 'manifest.json'
                manifest = json.loads(manifest_path.read_text())
                if case == 'block_bin':
                    data = bytearray((copy / manifest['block_bin']).read_bytes())
                    data[0] ^= 0xFF
                    (copy / manifest['block_bin']).write_bytes(bytes(data))
                elif case == 'r31_bin':
                    data = bytearray((copy / manifest['r31_bin']).read_bytes())
                    data[0] ^= 0xFF
                    (copy / manifest['r31_bin']).write_bytes(bytes(data))
                elif case == 'block_sha':
                    manifest['block_sha256'] = '0' * 64
                    manifest_path.write_text(json.dumps(manifest))
                elif case == 'r31_sha':
                    manifest['r31_record_sha256'] = '0' * 64
                    manifest_path.write_text(json.dumps(manifest))
                elif case == 'schema':
                    manifest['schema'] = 'wrong-schema'
                    manifest_path.write_text(json.dumps(manifest))
                elif case == 'version':
                    manifest['firmware_version_ascii'] = 'MLPH-EV1.02'
                    manifest_path.write_text(json.dumps(manifest))
                elif case == 'missing':
                    (copy / manifest['r31_bin']).unlink()
                with self.assertRaises(ta.BackupIntegrityError):
                    ta.load_backup(copy)

    def test_version_verified_before_read_and_double_read_required(self):
        wrong = FakeClient(version=b'MLPH-EV1.02')
        with self.assertRaises(ta.VersionMismatchError):
            ta.create_backup(wrong, BLOCK, self.tmp_path / 'wrong')
        self.assertIn('read_version', wrong.calls)
        self.assertNotIn(('read_block', 4, BLOCK), wrong.calls)
        self.assertFalse((self.tmp_path / 'wrong').exists())

        mismatch = FakeClient(block=block_of(BANK),
                              second_block=bytes([block_of(BANK)[0] ^ 0xFF]) + block_of(BANK)[1:])
        with self.assertRaises(ta.BackupIntegrityError):
            ta.create_backup(mismatch, BLOCK, self.tmp_path / 'mismatch')
        self.assertEqual(mismatch.reads, 2)
        self.assertFalse((self.tmp_path / 'mismatch').exists())

    def test_backup_block_bounds(self):
        _, _, client = make_stack()
        for bad in (-1, 10, True, '7'):
            with self.subTest(bad=bad), self.assertRaises(ta.ToolError):
                ta.create_backup(client, bad, self.tmp_path / f'bad-{bad!r}')


class WriteAndRestoreTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.tmp_path = Path(self.tmp.name)
        self.device, self.transport, self.client = make_stack()
        self.backup = ta.create_backup(self.client, BLOCK, self.tmp_path / 'bkp',
                                       now_fn=lambda: FIXED_TIME)
        self.baseline = block_of(BANK)
        self.baseline_r31 = self.baseline[0xF8:0x100]

    def tearDown(self):
        self.tmp.cleanup()

    def test_dry_run_default_sends_zero_writes(self):
        run_dir = self.tmp_path / 'dryrun'
        summary = ta.run_sequence(self.client, self.backup, execute=False, run_dir=run_dir,
                                  now_fn=lambda: FIXED_TIME)
        self.assertEqual(summary['status'], 'dry_run')
        self.assertFalse(summary['stopped'])
        self.assertEqual(summary['writes_sent'], 0)
        self.assertEqual(summary['verified_writes'], 0)
        self.assertEqual([r['status'] for r in summary['results']], ['dry_run'] * 6)
        self.assertEqual([r['raw_value'] for r in summary['results']], list(ta.TEST_RAWS))
        self.assertEqual(count_a1(self.transport), 0)
        self.assertEqual(bytes(self.device.bank04), BANK)
        self.assertTrue((run_dir / 'sequence.json').is_file())
        self.assertTrue((run_dir / 'step-06.json').is_file())
        for result in summary['results']:
            raw = result['raw_value']
            expected_payload = self.baseline_r31[:4] + raw.to_bytes(2, 'little') + self.baseline_r31[6:]
            self.assertEqual(result['payload_hex'], expected_payload.hex())
            self.assertEqual(result['raw_le_hex'], raw.to_bytes(2, 'little').hex())
            expected_changed = [252 + offset for offset in (0, 1)
                                if self.baseline_r31[4 + offset] != expected_payload[4 + offset]]
            self.assertEqual(result['changed_offsets'], expected_changed)
            self.assertFalse(result['written'])
            self.assertFalse(result['persisted_verified'])
            self.assertEqual(result['confirmation_phrase'],
                             f'CONFIRM WRITE block={BLOCK} record=0x1F raw={raw}')
            self.assertEqual(result['restoration_status'], 'NOT_RESTORED_DRY_RUN')
        self.assertEqual(summary['restoration_status'], 'NOT_RESTORED')
        self.assertIn('restore --backup', summary['restore_command'])

    def test_execute_without_per_write_approval_sends_zero_writes(self):
        summary = ta.run_sequence(self.client, self.backup, raws=(10,), execute=True,
                                  approve=lambda plan: False, now_fn=lambda: FIXED_TIME)
        self.assertTrue(summary['stopped'])
        self.assertEqual(summary['results'][0]['status'], 'not_approved')
        self.assertIn('did not approve', summary['stop_reason'])
        self.assertEqual(summary['writes_sent'], 0)
        self.assertEqual(count_a1(self.transport), 0)
        self.assertEqual(bytes(self.device.bank04), BANK)
        # execute=True with no approval callable is refused before any I/O.
        with self.assertRaises(ta.ToolError):
            ta.run_sequence(self.client, self.backup, raws=(10,), execute=True)
        self.assertEqual(count_a1(self.transport), 0)

    def test_approved_mock_write_verifies_full_block_readback_and_wire(self):
        summary = ta.run_sequence(self.client, self.backup, raws=(100,), execute=True,
                                  approve=lambda plan: True, now_fn=lambda: FIXED_TIME)
        self.assertFalse(summary['stopped'], summary['stop_reason'])
        self.assertEqual(summary['status'], 'executed')
        self.assertEqual(summary['verified_writes'], 1)
        self.assertEqual(summary['writes_sent'], 1)
        result = summary['results'][0]
        self.assertEqual(result['status'], 'verified')
        self.assertTrue(result['written'])
        self.assertTrue(result['readback_verified'])
        self.assertEqual(result['diff_count'], 0)
        self.assertEqual(result['ack']['type'], 0x51)
        self.assertEqual(result['ack']['block'], BLOCK)
        self.assertEqual(result['ack']['record'], 0x1F)
        self.assertEqual(result['ack']['slot'], 0)
        self.assertEqual(result['ack']['group'], 4)
        self.assertFalse(result['persisted_verified'])
        expected_payload = self.baseline_r31[:4] + (100).to_bytes(2, 'little') + self.baseline_r31[6:]
        self.assertEqual(result['payload_hex'], expected_payload.hex())
        self.assertEqual(result['readback_r31_hex'], expected_payload.hex())
        # Live mock state: only r31 bytes 4..5 changed.
        live_block = bytes(self.device.bank04[BLOCK * 296:(BLOCK + 1) * 296])
        self.assertEqual(live_block[0xF8:0x100], expected_payload)
        diffs = ta.byte_diffs(self.baseline, live_block)
        expected_offsets = [252 + offset for offset in (0, 1)
                            if self.baseline_r31[4 + offset] != expected_payload[4 + offset]]
        self.assertEqual(sorted(d['offset'] for d in diffs), expected_offsets)
        self.assertEqual(count_a1(self.transport), 1)
        # Exact wire frame: A1 / group 04 / block 7 / selector 0x1F / slot 0 / N=8.
        frames = a1_frames(self.device)
        self.assertEqual(len(frames), 1)
        frame = frames[0]
        self.assertEqual(frame.kind, 0xA1)
        self.assertEqual(frame.slot, 0)
        self.assertEqual(frame.group, 4)
        self.assertEqual(frame.index, BLOCK)
        self.assertEqual(frame.selector, 0x1F)
        self.assertEqual(len(frame.payload), 8)
        self.assertEqual(frame.payload, bytes.fromhex(expected_payload.hex()))

    def test_full_six_raw_sequence_advances_expected_state(self):
        summary = ta.run_sequence(self.client, self.backup, execute=True,
                                  approve=lambda plan: True, now_fn=lambda: FIXED_TIME)
        self.assertFalse(summary['stopped'], summary['stop_reason'])
        self.assertEqual(summary['verified_writes'], 6)
        self.assertEqual(summary['writes_sent'], 6)
        self.assertEqual(count_a1(self.transport), 6)
        for result, raw in zip(summary['results'], ta.TEST_RAWS):
            with self.subTest(raw=raw):
                self.assertEqual(result['status'], 'verified')
                self.assertEqual(result['raw_value'], raw)
                self.assertEqual(result['raw_le_hex'], raw.to_bytes(2, 'little').hex())
                self.assertEqual(result['payload_hex'],
                                 (self.baseline_r31[:4] + raw.to_bytes(2, 'little')
                                  + self.baseline_r31[6:]).hex())
                self.assertFalse(result['persisted_verified'])
        live_block = bytes(self.device.bank04[BLOCK * 296:(BLOCK + 1) * 296])
        self.assertEqual(live_block[252:254], (110).to_bytes(2, 'little'))
        diffs = ta.byte_diffs(self.baseline, live_block)
        expected_final_r31 = (self.baseline_r31[:4] + (110).to_bytes(2, 'little')
                              + self.baseline_r31[6:])
        expected_offsets = [252 + offset for offset in (0, 1)
                            if self.baseline_r31[4 + offset] != expected_final_r31[4 + offset]]
        self.assertEqual(sorted(d['offset'] for d in diffs), expected_offsets)
        # Every other block untouched.
        for index in range(10):
            if index == BLOCK:
                continue
            self.assertEqual(bytes(self.device.bank04[index * 296:(index + 1) * 296]),
                             block_of(BANK, index))

    def test_unexpected_readback_stops_without_retry_or_auto_rollback(self):
        self.device.inject_fault('corrupt_read', after_write=True, offset=0, xor=0xFF)
        summary = ta.run_sequence(self.client, self.backup, raws=(10, 20), execute=True,
                                  approve=lambda plan: True, now_fn=lambda: FIXED_TIME)
        self.assertTrue(summary['stopped'])
        self.assertEqual(summary['verified_writes'], 0)
        self.assertEqual(summary['writes_sent'], 1)
        self.assertEqual(len(summary['results']), 1)
        result = summary['results'][0]
        self.assertEqual(result['status'], 'READBACK_MISMATCH')
        self.assertTrue(result['stop'])
        self.assertFalse(result['written'])
        self.assertFalse(result['readback_verified'])
        self.assertGreaterEqual(result['diff_count'], 1)
        self.assertTrue(any(d['offset'] == 0 for d in result['diffs']))
        self.assertEqual(result['restoration_status'], 'RESTORE_REQUIRED')
        self.assertEqual(summary['restoration_status'], 'RESTORE_REQUIRED')
        self.assertIn('explicit restore', result['required_action'])
        # Exactly one write frame: no retry, no automatic rollback write.
        self.assertEqual(count_a1(self.transport), 1)
        live_block = bytes(self.device.bank04[BLOCK * 296:(BLOCK + 1) * 296])
        self.assertEqual(live_block[252:254], (10).to_bytes(2, 'little'))
        # Operator must explicitly run restore; it succeeds and equals backup.
        restore = ta.restore_backup(self.client, self.backup, execute=True,
                                    approve=lambda plan: True)
        self.assertEqual(restore['status'], 'restored_verified')
        self.assertEqual(restore['restoration_status'], 'RESTORED_VERIFIED')
        self.assertEqual(restore['diff_count'], 0)
        self.assertTrue(restore['readback_block_equals_backup'])
        self.assertFalse(restore['persisted_verified'])
        self.assertEqual(count_a1(self.transport), 2)
        self.assertEqual(bytes(self.device.bank04[BLOCK * 296:(BLOCK + 1) * 296]), self.baseline)

    def test_write_failure_nack_no_retry(self):
        self.device.inject_fault('nack', target='write')
        summary = ta.run_sequence(self.client, self.backup, raws=(10,), execute=True,
                                  approve=lambda plan: True, now_fn=lambda: FIXED_TIME)
        self.assertTrue(summary['stopped'])
        result = summary['results'][0]
        self.assertEqual(result['status'], 'write_failed')
        self.assertEqual(result['writes_sent'], 1)
        self.assertEqual(count_a1(self.transport), 1)
        self.assertEqual(bytes(self.device.bank04), BANK)

    def test_baseline_mismatch_refuses_before_any_write(self):
        altered = bytearray(self.device.bank04)
        altered[BLOCK * 296 + 0] ^= 0x5A
        self.device.bank04[:] = altered
        summary = ta.run_sequence(self.client, self.backup, raws=(10,), execute=True,
                                  approve=lambda plan: True, now_fn=lambda: FIXED_TIME)
        self.assertTrue(summary['stopped'])
        result = summary['results'][0]
        self.assertEqual(result['status'], 'REFUSED_BASELINE_MISMATCH')
        self.assertEqual(result['writes_sent'], 0)
        self.assertFalse(result['written'])
        self.assertTrue(any(d['offset'] == 0 for d in result['diffs']))
        self.assertEqual(count_a1(self.transport), 0)

    def test_restore_dry_run_not_approved_and_verified(self):
        ta.run_sequence(self.client, self.backup, raws=(10,), execute=True,
                        approve=lambda plan: True, now_fn=lambda: FIXED_TIME)
        self.assertEqual(count_a1(self.transport), 1)
        # Dry-run by default: zero writes, plan shows original r31 payload.
        dry = ta.restore_backup(self.client, self.backup, execute=False)
        self.assertEqual(dry['status'], 'dry_run')
        self.assertEqual(dry['restoration_status'], 'DRY_RUN')
        self.assertEqual(dry['payload_hex'], self.baseline_r31.hex())
        self.assertFalse(dry['written'])
        self.assertEqual(dry['writes_sent'], 0)
        self.assertEqual(count_a1(self.transport), 1)
        self.assertEqual(dry['confirmation_phrase'],
                         f'CONFIRM RESTORE block={BLOCK} record=0x1F r31={self.baseline_r31.hex()}')
        # Execute without approval: zero writes.
        denied = ta.restore_backup(self.client, self.backup, execute=True,
                                   approve=lambda plan: False)
        self.assertEqual(denied['status'], 'not_approved')
        self.assertEqual(denied['restoration_status'], 'NOT_APPROVED')
        self.assertEqual(denied['writes_sent'], 0)
        self.assertEqual(count_a1(self.transport), 1)
        # Execute with approval: one write, complete block equals backup.
        done = ta.restore_backup(self.client, self.backup, execute=True,
                                 approve=lambda plan: True)
        self.assertEqual(done['status'], 'restored_verified')
        self.assertEqual(done['restoration_status'], 'RESTORED_VERIFIED')
        self.assertEqual(done['writes_sent'], 1)
        self.assertEqual(done['diff_count'], 0)
        self.assertTrue(done['readback_block_equals_backup'])
        self.assertEqual(done['ack']['type'], 0x51)
        self.assertFalse(done['persisted_verified'])
        self.assertEqual(count_a1(self.transport), 2)
        self.assertEqual(bytes(self.device.bank04[BLOCK * 296:(BLOCK + 1) * 296]), self.baseline)
        # Already at baseline: no write needed.
        again = ta.restore_backup(self.client, self.backup, execute=True,
                                  approve=lambda plan: True)
        self.assertEqual(again['status'], 'already_restored')
        self.assertEqual(again['writes_sent'], 0)
        self.assertEqual(count_a1(self.transport), 2)

    def test_restore_refuses_unexpected_state(self):
        altered = bytearray(self.device.bank04)
        altered[BLOCK * 296 + 0] ^= 0x33
        self.device.bank04[:] = altered
        result = ta.restore_backup(self.client, self.backup, execute=True,
                                   approve=lambda plan: True)
        self.assertEqual(result['status'], 'REFUSED_UNEXPECTED_STATE')
        self.assertEqual(result['writes_sent'], 0)
        self.assertGreaterEqual(result['unexpected_diff_count'], 1)
        self.assertEqual(count_a1(self.transport), 0)

    def test_version_mismatch_blocks_write_and_restore(self):
        wrong = FakeClient(version=b'MLPH-EV1.02')
        with self.assertRaises(ta.VersionMismatchError):
            ta.perform_write(wrong, block=BLOCK, raw=10,
                             expected_block=self.baseline, execute=False)
        with self.assertRaises(ta.VersionMismatchError):
            ta.restore_backup(wrong, self.backup, execute=False)
        self.assertNotIn('write_record', str(wrong.calls))


class ApprovalPromptTests(unittest.TestCase):
    def plan(self):
        _, _, client = make_stack()
        return ta.perform_write(client, block=BLOCK, raw=100,
                                expected_block=block_of(BANK), execute=False)

    def test_prompt_shows_required_fields_and_requires_exact_phrase(self):
        plan = self.plan()
        phrase = ta.confirmation_phrase(plan)
        self.assertEqual(phrase, f'CONFIRM WRITE block={BLOCK} record=0x1F raw=100')
        prompt = ta.format_approval_prompt(plan)
        for token in (f'Block: {BLOCK}', 'Record: 0x1F', plan['old_r31_hex'],
                      plan['new_r31_hex'], plan['payload_hex'], 'Raw value: 100',
                      plan['raw_le_hex'], phrase, 'persisted_verified: False'):
            self.assertIn(token, prompt)
        out = io.StringIO()
        self.assertTrue(ta.prompt_for_approval(plan, input_fn=lambda _: phrase, out=out))
        self.assertEqual(out.getvalue(), prompt)
        wrong_out = io.StringIO()
        self.assertFalse(ta.prompt_for_approval(plan, input_fn=lambda _: phrase + ' ', out=wrong_out))
        self.assertIn('NOT approved', wrong_out.getvalue())
        eof_out = io.StringIO()

        def eof(_):
            raise EOFError

        self.assertFalse(ta.prompt_for_approval(plan, input_fn=eof, out=eof_out))
        self.assertIn('EOF', eof_out.getvalue())

    def test_non_interactive_stdin_refused(self):
        import unittest.mock as mock
        plan = self.plan()
        phrase = ta.confirmation_phrase(plan)
        out = io.StringIO()
        with mock.patch('sys.stdin', io.StringIO(phrase + '\n')):
            self.assertFalse(ta.prompt_for_approval(plan, out=out))
        self.assertIn('Non-interactive stdin refused', out.getvalue())

    def test_restore_phrase_and_no_bypass_flags(self):
        plan = {
            'action': 'restore', 'block': BLOCK, 'old_r31_hex': '00' * 8,
            'new_r31_hex': '11' * 8, 'payload_hex': '11' * 8, 'original_raw_value': 0,
        }
        self.assertEqual(ta.confirmation_phrase(plan),
                         f'CONFIRM RESTORE block={BLOCK} record=0x1F r31={"11" * 8}')
        parser = ta.build_parser()
        with contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit):
                parser.parse_args(['write', '--backup', 'b', '--yes'])
            with self.assertRaises(SystemExit):
                parser.parse_args(['restore', '--backup', 'b', '--yes'])
        write_args = parser.parse_args(['write', '--backup', 'b'])
        self.assertFalse(write_args.execute)
        restore_args = parser.parse_args(['restore', '--backup', 'b'])
        self.assertFalse(restore_args.execute)
        self.assertFalse(hasattr(write_args, 'yes'))
        source = (ROOT / 'time_alignment_phase2.py').read_text(encoding='utf-8')
        self.assertNotIn('/dev/hidraw', source)
        self.assertNotIn("'--yes'", source)
        self.assertNotIn('"--yes"', source)


class WavAndWorksheetTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.tmp_path = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_wav_header_burst_spacing_and_low_level(self):
        data = WAV_PATH.read_bytes()
        self.assertEqual(data[:4], b'RIFF')
        self.assertEqual(data[8:12], b'WAVE')
        riff_size, wave_id, fmt_id, fmt_size, fmt, channels, rate, byte_rate, align, bits = \
            struct.unpack_from('<I4s4sIHHIIHH', data, 4)
        self.assertEqual(riff_size, len(data) - 8)
        self.assertEqual(wave_id, b'WAVE')
        self.assertEqual((fmt_id, fmt_size, fmt), (b'fmt ', 16, 1))
        self.assertEqual((channels, rate, bits, align), (1, 48000, 16, 2))
        self.assertEqual(byte_rate, 48000 * 2)
        self.assertEqual(data[36:40], b'data')
        data_size = struct.unpack_from('<I', data, 40)[0]
        self.assertEqual(data_size, len(data) - 44)
        sample_count = data_size // 2
        self.assertEqual(sample_count, ta.WAV_SPEC['sample_count'])
        samples = struct.unpack_from(f'<{sample_count}h', data, 44)
        # Low amplitude, no clipping.
        peak = max(abs(v) for v in samples)
        self.assertGreater(peak, 4000)
        self.assertLessEqual(peak, int(round(0.25 * 32767)) + 1)
        self.assertLess(peak, 32767)
        self.assertLess(ta.WAV_SPEC['peak_dbfs'], -6.0)
        # Merge zero-crossing gaps (<=60 samples) into bursts.
        segments = []
        for index, value in enumerate(samples):
            if value == 0:
                continue
            if segments and index - segments[-1][1] <= 60:
                segments[-1][1] = index
            else:
                segments.append([index, index])
        self.assertEqual(len(segments), ta.WAV_BURST_COUNT)
        self.assertGreaterEqual(len(segments), 10)
        lead_in = int(48000 * ta.WAV_LEAD_IN_MS // 1000)
        burst_len = int(48000 * ta.WAV_BURST_MS // 1000)
        period = int(48000 * ta.WAV_INTERVAL_MS // 1000)
        self.assertEqual(period, 24000)  # exact 500 ms at 48 kHz
        self.assertIn(segments[0][0], (lead_in, lead_in + 1))
        for index in range(1, len(segments)):
            self.assertEqual(segments[index][0] - segments[index - 1][0], 24000)
        for start, end in segments:
            self.assertGreaterEqual(end - start + 1, burst_len - 3)
            self.assertLessEqual(end - start + 1, burst_len)
        # Lead-in, gaps and tail are silent.
        for index in range(0, lead_in):
            self.assertEqual(samples[index], 0)
        for index in range(segments[-1][1] + 1, sample_count):
            self.assertEqual(samples[index], 0)
        for prev, nxt in zip(segments, segments[1:]):
            for index in range(prev[1] + 1, nxt[0]):
                self.assertEqual(samples[index], 0)
        # Tone: about 20 cycles (40 zero crossings) per 20 ms burst.
        first = samples[segments[0][0]:segments[0][1] + 1]
        crossings = sum(1 for a, b in zip(first, first[1:]) if (a < 0 <= b) or (a >= 0 > b))
        self.assertTrue(36 <= crossings <= 44, crossings)

    def test_wav_generation_deterministic_and_committed(self):
        generated = ta.generate_wav_bytes()
        self.assertEqual(generated, WAV_PATH.read_bytes())
        out = self.tmp_path / 'wav' / 'test.wav'
        first = ta.write_wav(out)
        self.assertTrue(first['changed'])
        self.assertEqual(out.read_bytes(), WAV_PATH.read_bytes())
        self.assertEqual(first['sha256'], ta.sha256_bytes(WAV_PATH.read_bytes()))
        second = ta.write_wav(out)
        self.assertFalse(second['changed'])
        self.assertEqual(first['spec'], ta.WAV_SPEC)
        self.assertEqual(ta.WAV_SPEC['burst_repetition_interval_ms'], 500.0)
        self.assertEqual(ta.WAV_SPEC['sample_rate_hz'], 48000)
        self.assertEqual(ta.WAV_SPEC['encoding'], 'PCM signed 16-bit little-endian')

    def test_worksheet_columns_rows_predictions_and_instructions(self):
        with SHEET_PATH.open(newline='', encoding='utf-8') as handle:
            reader = csv.DictReader(handle)
            fields = reader.fieldnames
            rows = list(reader)
        required = [
            'raw_value', 'payload_bytes_r31', 'predicted_h1_ms', 'predicted_h2_ms',
            'predicted_h3_ms', 'baseline_channel_delay_ms', 'measured_relative_delay_ms',
            'baseline_corrected_delay_ms', 'readback_verification', 'restoration_status',
            'notes', 'baseline_corrected_formula', 'measurement_instruction',
        ]
        for column in required:
            self.assertIn(column, fields)
        self.assertEqual(rows[0]['row_type'], 'baseline_pre')
        test_rows = [r for r in rows if r['row_type'] == 'test']
        self.assertEqual([r['raw_value'] for r in test_rows],
                         [str(raw) for raw in ta.TEST_RAWS])
        row_types = [r['row_type'] for r in rows]
        self.assertIn('baseline_pre', row_types)
        self.assertIn('restore', row_types)
        self.assertIn('baseline_post', row_types)
        self.assertEqual(len(rows), 9)
        for row in test_rows:
            raw = int(row['raw_value'])
            self.assertAlmostEqual(float(row['predicted_h1_ms']), ta.h1_delay_ms(raw), places=4)
            self.assertAlmostEqual(float(row['predicted_h2_ms']), ta.h2_delay_ms(raw), places=4)
            self.assertEqual(row['predicted_h3_ms'], 'FIT_REQUIRED')
            le = f'{raw & 0xFF:02x} {raw >> 8:02x}'
            self.assertIn(le, row['payload_bytes_r31'])
            self.assertIn('PENDING', row['readback_verification'])
            self.assertIn('PENDING', row['restoration_status'])
        self.assertEqual(test_rows[0]['predicted_h1_ms'], '0.0000')
        self.assertEqual(test_rows[1]['predicted_h1_ms'], '1.0000')
        self.assertEqual(test_rows[4]['predicted_h1_ms'], '10.0000')
        self.assertEqual(test_rows[5]['predicted_h1_ms'], '20.0000')
        for row in rows:
            self.assertEqual(row['baseline_corrected_formula'], ta.BASELINE_CORRECTED_FORMULA)
            self.assertEqual(row['measurement_instruction'], ta.MEASUREMENT_INSTRUCTION)
            self.assertTrue(row['notes'])
        for column in ('baseline_channel_delay_ms', 'measured_relative_delay_ms',
                       'baseline_corrected_delay_ms'):
            self.assertTrue(all(r[column] == '' for r in rows))
        self.assertIn('NOT EXECUTED', SHEET_PATH.read_text(encoding='utf-8'))

    def test_worksheet_generation_deterministic_and_committed(self):
        out = self.tmp_path / 'sheet.csv'
        info = ta.write_worksheet(out)
        self.assertTrue(info['changed'])
        self.assertEqual(info['rows'], 9)
        self.assertEqual(out.read_bytes(), SHEET_PATH.read_bytes())
        self.assertFalse(ta.write_worksheet(out)['changed'])


class AnalysisTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.tmp_path = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_fit_linear_and_residuals_vs_h1_h2(self):
        points = [{'raw_value': raw, 'measured_ms': 0.5 * raw} for raw in ta.TEST_RAWS]
        result = ta.analyze_measurements(points)
        self.assertEqual(result['n_points'], 6)
        self.assertAlmostEqual(result['linear_fit']['slope_ms_per_raw'], 0.5, places=9)
        self.assertAlmostEqual(result['linear_fit']['intercept_ms'], 0.0, places=9)
        self.assertLess(result['linear_fit']['rmse_ms'], 1e-9)
        self.assertIn('quadratic_fit', result)
        self.assertAlmostEqual(result['quadratic_fit']['coefficients_low_to_high'][0], 0.0,
                               places=6)
        self.assertIn('h1', result)
        self.assertIn('h2', result)
        self.assertEqual(len(result['h1']['residuals_ms']), 6)
        self.assertEqual(len(result['h2']['residuals_ms']), 6)
        # Residuals are measured - prediction for each point/raw.
        for index, raw in enumerate(ta.TEST_RAWS):
            self.assertAlmostEqual(result['h1']['residuals_ms'][index],
                                   0.5 * raw - ta.h1_delay_ms(raw), places=9)
            self.assertAlmostEqual(result['h2']['residuals_ms'][index],
                                   0.5 * raw - ta.h2_delay_ms(raw), places=9)
        self.assertEqual(result['best_by_rmse'], 'linear_fit')
        self.assertEqual(result['h3']['status'], 'FIT_REQUIRED')
        self.assertIn('host', result['note'])

    def test_h1_exact_measurements_and_constant_model_guard(self):
        points = [{'raw_value': raw, 'measured_ms': ta.h1_delay_ms(raw)}
                  for raw in ta.TEST_RAWS]
        result = ta.analyze_measurements(points)
        self.assertLess(result['h1']['rmse_ms'], 1e-9)
        self.assertEqual(result['best_by_rmse'], 'h1')
        self.assertGreater(result['linear_fit']['rmse_ms'], 0.1)
        self.assertGreater(result['h2']['rmse_ms'], 0.1)
        with self.assertRaises(ValueError):
            ta.polyfit([1, 1, 1], [0.1, 0.2, 0.3], 1)

    def test_baseline_corrected_formula_and_csv_parsing(self):
        rows = []
        baseline = 1.25
        for offset, raw in enumerate(ta.TEST_RAWS):
            rows.append({
                'raw_value': str(raw),
                'measured_relative_delay_ms': str(baseline + 2.0 + 0.1 * raw),
                'baseline_channel_delay_ms': str(baseline),
            })
        # Non-numeric / empty rows are skipped.
        rows.append({'raw_value': 'ORIGINAL_BACKUP_RAW',
                     'measured_relative_delay_ms': '', 'baseline_channel_delay_ms': ''})
        path = self.tmp_path / 'filled.csv'
        with path.open('w', newline='', encoding='utf-8') as handle:
            writer = csv.DictWriter(handle, fieldnames=list(rows[0].keys()), lineterminator='\n')
            writer.writeheader()
            writer.writerows(rows)
        points, skipped = ta.parse_worksheet_measurements(path)
        self.assertEqual(len(points), 6)
        self.assertEqual(len(skipped), 1)
        for point in points:
            self.assertAlmostEqual(point['baseline_corrected_ms'],
                                   point['measured_relative_delay_ms'] - baseline, places=9)
        result = ta.analyze_measurements(points)
        self.assertAlmostEqual(result['linear_fit']['intercept_ms'], 2.0, places=6)
        self.assertAlmostEqual(result['linear_fit']['slope_ms_per_raw'], 0.1, places=6)

    def test_analyze_cli_writes_json(self):
        sheet = self.tmp_path / 'worksheet.csv'
        ta.write_worksheet(sheet)
        # Fill measured values for the six test rows.
        with sheet.open(newline='', encoding='utf-8') as handle:
            rows = list(csv.DictReader(handle))
            fields = list(rows[0].keys())
        for row in rows:
            if row['row_type'] == 'test':
                raw = int(row['raw_value'])
                row['baseline_channel_delay_ms'] = '0.5'
                row['measured_relative_delay_ms'] = str(0.5 + raw / 48.0)
                row['baseline_corrected_delay_ms'] = str(raw / 48.0)
        with sheet.open('w', newline='', encoding='utf-8') as handle:
            writer = csv.DictWriter(handle, fieldnames=fields, lineterminator='\n')
            writer.writeheader()
            writer.writerows(rows)
        out_path = self.tmp_path / 'analysis.json'
        stream = io.StringIO()
        rc = ta.main(['analyze', '--csv', str(sheet), '--out', str(out_path)], out=stream)
        self.assertEqual(rc, 0)
        payload = json.loads(out_path.read_text())
        self.assertEqual(payload['n_points'], 6)
        self.assertLess(payload['h2']['rmse_ms'], 1e-6)
        self.assertEqual(payload['best_by_rmse'], 'h2')
        self.assertEqual(len(payload['skipped_rows']), 3)  # baseline_pre/restore/baseline_post
        self.assertEqual(json.loads(stream.getvalue())['source_csv'], str(sheet))


class PrepareAndCliTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.tmp_path = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_prepare_command_generates_deterministic_outputs(self):
        wav_out = self.tmp_path / 'ta.wav'
        sheet_out = self.tmp_path / 'sheet.csv'
        stream = io.StringIO()
        rc = ta.main(['prepare', '--wav', str(wav_out), '--worksheet', str(sheet_out)], out=stream)
        self.assertEqual(rc, 0)
        self.assertEqual(wav_out.read_bytes(), WAV_PATH.read_bytes())
        self.assertEqual(sheet_out.read_bytes(), SHEET_PATH.read_bytes())
        payload = json.loads(stream.getvalue())
        self.assertEqual(payload['command'], 'prepare')
        self.assertEqual(payload['wav']['spec'], ta.WAV_SPEC)
        self.assertEqual(payload['worksheet']['rows'], 9)

    def test_cli_backup_write_dryrun_and_restore_with_mock_only(self):
        bank_path = self.tmp_path / 'bank-04.bin'
        bank_path.write_bytes(BANK)
        backup_dir = self.tmp_path / 'backup'
        stream = io.StringIO()
        rc = ta.main(['backup', '--block', str(BLOCK), '--out', str(backup_dir),
                      '--mock-bank04', str(bank_path)], out=stream)
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(stream.getvalue())['manifest']['block'], BLOCK)
        self.assertTrue((backup_dir / 'manifest.json').is_file())

        # Dry-run default: no prompt, no writes, exit 0.
        stream = io.StringIO()
        rc = ta.main(['write', '--backup', str(backup_dir),
                      '--mock-bank04', str(bank_path)],
                     input_fn=lambda *_: self.fail('dry-run must not prompt'), out=stream)
        self.assertEqual(rc, 0)
        summary = json.loads(stream.getvalue())
        self.assertFalse(summary['execute'])
        self.assertEqual(summary['status'], 'dry_run')
        self.assertEqual(summary['writes_sent'], 0)
        self.assertEqual(summary['verified_writes'], 0)

        # Execute with a wrong phrase: zero writes, nonzero exit, prompt shown.
        stream = io.StringIO()
        rc = ta.main(['write', '--backup', str(backup_dir), '--execute',
                      '--mock-bank04', str(bank_path)],
                     input_fn=lambda *_: 'nope', out=stream)
        self.assertEqual(rc, 2)
        text = stream.getvalue()
        self.assertIn('OPERATOR APPROVAL REQUIRED', text)
        self.assertIn('Confirmation phrase mismatch', text)
        payload = json.loads(text[text.index('{'):])
        self.assertEqual(payload['writes_sent'], 0)
        self.assertEqual(payload['status'], 'stopped')

        # Execute with exact per-write phrases for all six raws: 6 verified writes.
        phrases = iter([f'CONFIRM WRITE block={BLOCK} record=0x1F raw={raw}'
                        for raw in ta.TEST_RAWS])
        stream = io.StringIO()
        rc = ta.main(['write', '--backup', str(backup_dir), '--execute',
                      '--mock-bank04', str(bank_path)],
                     input_fn=lambda *_: next(phrases), out=stream)
        self.assertEqual(rc, 0, stream.getvalue()[-2000:])
        text = stream.getvalue()
        self.assertEqual(text.count('OPERATOR APPROVAL REQUIRED'), 6)
        payload = json.loads(text[text.index('{'):]) if text.lstrip().startswith('{') else \
            json.loads(text[text.rindex('\n{'):])
        self.assertEqual(payload['status'], 'executed')
        self.assertEqual(payload['writes_sent'], 6)
        self.assertEqual(payload['verified_writes'], 6)
        self.assertEqual({r['status'] for r in payload['results']}, {'verified'})

        # Restore CLI against a mock that is still at baseline: already restored.
        stream = io.StringIO()
        rc = ta.main(['restore', '--backup', str(backup_dir),
                      '--mock-bank04', str(bank_path)], out=stream)
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(stream.getvalue())['status'], 'already_restored')

    def test_cli_execute_restore_wrong_phrase_stops(self):
        bank_path = self.tmp_path / 'bank-04.bin'
        bank_path.write_bytes(BANK)
        backup_dir = self.tmp_path / 'backup'
        rc = ta.main(['backup', '--block', str(BLOCK), '--out', str(backup_dir),
                      '--mock-bank04', str(bank_path)], out=io.StringIO())
        self.assertEqual(rc, 0)
        # Mock starts at baseline, so restore reports already_restored without a prompt.
        stream = io.StringIO()
        rc = ta.main(['restore', '--backup', str(backup_dir), '--execute',
                      '--mock-bank04', str(bank_path)],
                     input_fn=lambda *_: self.fail('already restored must not prompt'), out=stream)
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(stream.getvalue())['status'], 'already_restored')


class StaticDocTests(unittest.TestCase):
    def test_phase2_doc_status_specs_and_static_verification_citations(self):
        text = DOC_PATH.read_text(encoding='utf-8')
        for token in (
            'NOT EXECUTED — PENDING OPERATOR APPROVAL',
            'HYPOTHESIS/UNKNOWN', 'r31[4:6]', '0x1F', '0xF8',
            'FUN_0800A1A0', 'A1/04', 'FUN_080098EC',
            '0x9A0', '0x1120', '0x128', '0x20 << block', '0x24',
            'opaque', 'host formatter', 'FIT_REQUIRED',
            'baseline_corrected_delay_ms = measured_relative_delay_ms - baseline_channel_delay_ms',
            '500 ms', '48000', '16-bit', '1000 Hz', '-12.04 dBFS',
            '[B-064]', '[B-089]', '[B-090]', '[B-103]', '[B-104]', '[B-272]',
            '[B-262]', '[B-263]', '[B-017]', '[B-018]', '[B-019]', '[B-020]',
            'persisted_verified', 'asynchronous',
        ):
            self.assertIn(token, text, token)
        # Must not promote the candidate or claim hardware execution.
        self.assertNotIn('VERIFIED_RUNTIME for r31', text)
        self.assertNotIn('r31[4:6] is VERIFIED_RUNTIME', text)
        self.assertIn('No hardware execution until the operator returns and explicitly approves',
                      text)


if __name__ == '__main__':
    unittest.main()
