import unittest
from dataclasses import replace
from pathlib import Path

from zac009 import ProtocolError
from zac009_sdk import (BackupMismatchError, Bank03ControlError, ExperimentalGateError,
                        FaultedSessionError, MockDsp, MockTransport, RecoveryRequiredError,
                        SafetyLayer, SafetyViolation, UnexpectedDiffError, ValidationError,
                        diagnostic_read_bank03_raw, validate_write_target)
from zac009_sdk.safety import validate_payload_policy

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
BANK03 = (ROOT / 'python-zac009/export-01/bank-03.bin').read_bytes()
R33_OFFSET_BLOCK7 = 7 * 296 + 264


def a1_sent(transport):
    return [r for r in transport.sent_reports if r[4] == 0xa1]


class SpyTransport:
    def __init__(self, inner):
        self.inner = inner
        self.calls = []

    def read_version(self):
        self.calls.append('read_version')
        return self.inner.read_version()

    def read_block(self, group, index):
        self.calls.append(('read_block', group, index))
        return self.inner.read_block(group, index)

    def read_globals(self):
        self.calls.append('read_globals')
        return self.inner.read_globals()

    def write_record(self, group, index, record, payload):
        self.calls.append(('write_record', group, index, record, payload.hex()))
        return self.inner.write_record(group, index, record, payload)


class SafetyValidationTests(unittest.TestCase):
    def test_validate_target_scope(self):
        payload = b'12345678'
        self.assertTrue(validate_write_target(4, 0, 0, payload))
        self.assertTrue(validate_write_target(4, 9, 0x24, bytearray(payload)))
        with self.assertRaises(Bank03ControlError):
            validate_write_target(3, 0, 0, payload)
        for args in ((5, 0, 0, payload), (9, 0, 0, payload), (4, -1, 0, payload),
                     (4, 10, 0, payload), (4, 0, -1, payload), (4, 0, 0x25, payload),
                     (4, True, 0, payload), (4, 0, True, payload),
                     (4, 0, 0, b'1234567'), (4, 0, 0, b'123456789'), (4, 0, 0, '12345678')):
            with self.subTest(args=args), self.assertRaises(SafetyViolation):
                validate_write_target(*args)
        with self.assertRaises(SafetyViolation):
            validate_write_target(4, 0, 0, payload, slot=1)

    def test_r33_value_policy(self):
        validate_payload_policy(33, bytes.fromhex('64' * 8))
        validate_payload_policy(31, bytes(range(8)))  # non-r33 untouched by this policy
        for bad in ('32' + '64' * 7, '00' * 7 + '01'):
            with self.subTest(payload=bad), self.assertRaises(SafetyViolation):
                validate_payload_policy(33, bytes.fromhex(bad))
        validate_payload_policy(33, bytes.fromhex('32' + '64' * 7),
                                allow_experimental_values=True)
        with self.assertRaises(SafetyViolation):
            validate_payload_policy(33, bytes.fromhex('65' + '00' * 7),
                                    allow_experimental_values=True)


class SafetyLayerTests(unittest.TestCase):
    def baseline_device(self):
        return MockDsp(bank04=BANK_MODE4, bank03=BANK03)

    def test_default_deny_and_no_send(self):
        transport = MockTransport(self.baseline_device())
        layer = SafetyLayer(transport)
        payload = b'\x64' * 8
        with self.assertRaises(ExperimentalGateError):
            layer.write_record(block=7, record=33, payload=payload)
        self.assertEqual(transport.sent_reports, [])
        layer = SafetyLayer(transport, experimental=True)
        with self.assertRaises(ExperimentalGateError):
            layer.write_record(block=7, record=33, payload=payload)
        self.assertEqual(transport.sent_reports, [])
        # Even before backup, conservative r33 policy rejects 0x32.
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True)
        with self.assertRaises(SafetyViolation):
            layer.write_record(block=7, record=33, payload=bytes.fromhex('32' + '64' * 7))
        self.assertEqual(transport.sent_reports, [])

    def test_out_of_range_rejected_before_io(self):
        transport = MockTransport(self.baseline_device())
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True,
                            allow_experimental_values=True)
        for kwargs in ({'block': 10, 'record': 33, 'payload': b'\0' * 8},
                       {'block': -1, 'record': 33, 'payload': b'\0' * 8},
                       {'block': 7, 'record': 37, 'payload': b'\0' * 8},
                       {'block': 7, 'record': 33, 'payload': b'\0' * 7}):
            with self.subTest(kwargs=kwargs), self.assertRaises(SafetyViolation):
                layer.write_record(**kwargs)
        self.assertEqual(transport.sent_reports, [])

    def test_backup_order_metadata_and_async_persistence(self):
        device = self.baseline_device()
        inner = MockTransport(device)
        spy = SpyTransport(inner)
        layer = SafetyLayer(spy, experimental=True, risk_acknowledged=True,
                            allow_experimental_values=True)
        payload = bytes.fromhex('32' + '64' * 7)
        result = layer.write_record(block=7, record=33, payload=payload)
        self.assertEqual(result['status'], 'verified')
        names = [call if isinstance(call, str) else call[0] for call in spy.calls]
        write_index = names.index('write_record')
        self.assertGreater(write_index, 0)
        self.assertEqual(spy.calls[write_index], ('write_record', 4, 7, 33, payload.hex()))
        # Full backup + baseline re-read happen before the single write.
        self.assertGreaterEqual(names[:write_index].count('read_version'), 2)
        self.assertGreaterEqual(names[:write_index].count('read_block'), 20)
        self.assertGreaterEqual(names[:write_index].count('read_globals'), 2)
        self.assertEqual(names[write_index + 1:], ['read_block'])
        self.assertEqual(names.count('write_record'), 1)

        backup = result['backup']
        self.assertEqual(backup['sha256'], '7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e')
        self.assertEqual(backup['mode'], 4)
        self.assertEqual(backup['globals_status'], {'status': 'ok'})
        self.assertEqual(len(backup['globals_raw_hex']), 48)
        self.assertEqual(result['diff'], [{'offset': 264, 'old': '64', 'new': '32',
                                           'record': 33, 'record_offset': 0}])
        self.assertTrue(result['diff_within_expected_record'])
        self.assertEqual(result['readback_record_hex'], payload.hex())
        self.assertFalse(result['persisted_verified'])
        self.assertIn('asynchronous', result['persistence_note'])
        self.assertEqual(result['ack']['type'], 0x51)
        # RAM changed immediately, EEPROM still old until flush.
        self.assertEqual(device.bank04[R33_OFFSET_BLOCK7], 0x32)
        self.assertEqual(device.eeprom_bank04[R33_OFFSET_BLOCK7], 0x64)
        self.assertTrue(device.pending_flush)
        self.assertEqual(device.dirty_mask, 1 << 7)

    def test_baseline_mismatch_aborts_before_write(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True,
                            allow_experimental_values=True)
        backup = layer.backup()
        device.bank04[0] ^= 0x01  # live state drifted after backup
        with self.assertRaises(BackupMismatchError):
            layer.write_record(block=7, record=33, payload=bytes.fromhex('32' + '64' * 7),
                               backup=backup)
        self.assertEqual(a1_sent(transport), [])
        # Globals drift is also a baseline mismatch.
        device2 = self.baseline_device()
        transport2 = MockTransport(device2)
        layer2 = SafetyLayer(transport2, experimental=True, risk_acknowledged=True,
                             allow_experimental_values=True)
        backup2 = layer2.backup()
        device2.globals_ram[0] = 2
        with self.assertRaises(BackupMismatchError):
            layer2.write_record(block=7, record=33, payload=bytes.fromhex('32' + '64' * 7),
                                backup=backup2)
        self.assertEqual(a1_sent(transport2), [])
        # Explicit expected old record mismatch also rejects.
        device3 = self.baseline_device()
        transport3 = MockTransport(device3)
        layer3 = SafetyLayer(transport3, experimental=True, risk_acknowledged=True,
                             allow_experimental_values=True)
        with self.assertRaises(BackupMismatchError):
            layer3.write_record(block=7, record=33, payload=bytes.fromhex('32' + '64' * 7),
                                expected_old_record=b'\x00' * 8)
        self.assertEqual(a1_sent(transport3), [])

    def test_r33_experimental_value_requires_explicit_flag(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True)
        with self.assertRaises(SafetyViolation):
            layer.write_record(block=7, record=33, payload=bytes.fromhex('32' + '64' * 7))
        self.assertEqual(transport.sent_reports, [])
        # Conservative values still work without the experimental value flag.
        result = layer.write_record(block=7, record=33, payload=bytes.fromhex('00' * 8))
        self.assertEqual(result['status'], 'verified')
        self.assertEqual(device.bank04[R33_OFFSET_BLOCK7], 0x00)

    def test_unexpected_diff_rolls_back(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True,
                            allow_experimental_values=True)
        backup = layer.backup()
        # Corrupt only the post-write readback payload (byte 0 of block7).
        device.inject_fault('corrupt_read', target='read', after_write=True,
                            offset=0, xor=0xFF)
        payload = bytes.fromhex('32' + '64' * 7)
        with self.assertRaises(UnexpectedDiffError):
            layer.write_record(block=7, record=33, payload=payload, backup=backup)
        self.assertEqual(bytes(device.bank04), BANK_MODE4)
        self.assertEqual(len(a1_sent(transport)), 2)  # original + rollback only
        self.assertEqual(layer.last_result['status'], 'unexpected_diff_rolled_back')
        self.assertTrue(layer.last_result['rolled_back'])

    def test_rollback_failure_requires_recovery(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True,
                            allow_experimental_values=True)
        backup = layer.backup()
        device.inject_fault('corrupt_read', target='read', after_write=True,
                            offset=0, xor=0xFF)
        device.inject_fault('nack', target='write')
        with self.assertRaises(RecoveryRequiredError):
            layer.write_record(block=7, record=33, payload=bytes.fromhex('32' + '64' * 7),
                               backup=backup)
        self.assertTrue(layer.recovery_required)
        self.assertTrue(layer.faulted)
        with self.assertRaises(RecoveryRequiredError):
            layer.write_record(block=7, record=33, payload=bytes.fromhex('64' * 8))
        plan = layer.recovery_plan(backup)
        self.assertEqual(plan['status'], 'RECOVERY_REQUIRED')
        self.assertEqual(plan['backup_sha256'], backup.sha256)
        text = ' '.join(plan['steps']).lower()
        self.assertIn('do not', text)
        self.assertIn('diff against the backup', text)
        self.assertIn('rollback', text)

    def test_no_retry_on_timeout_then_manual_recovery(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True,
                            allow_experimental_values=True)
        backup = layer.backup()
        device.inject_fault('timeout', target='write')
        payload = bytes.fromhex('32' + '64' * 7)
        with self.assertRaises(TimeoutError):
            layer.write_record(block=7, record=33, payload=payload, backup=backup)
        self.assertEqual(len(a1_sent(transport)), 1)  # no automatic retry
        self.assertTrue(layer.faulted)
        self.assertFalse(layer.recovery_required)
        with self.assertRaises(FaultedSessionError):
            layer.write_record(block=7, record=33, payload=payload, backup=backup)
        self.assertIn('no retry', layer.recovery_plan(backup)['steps'][0].lower())
        # Manual recovery: reset session, read/diff, then rollback via new layer.
        transport.reset_session()
        layer2 = SafetyLayer(transport, experimental=True, risk_acknowledged=True,
                             allow_experimental_values=True)
        # The mock drops the reply before applying; recovery reads back and compares.
        self.assertTrue(layer2.verify_diff_zero(backup))
        restored = layer2.rollback(backup)
        self.assertEqual(restored['status'], 'restored')
        self.assertEqual(restored['writes'], [])
        self.assertTrue(restored['diff_zero'])
        self.assertEqual(bytes(device.bank04), BANK_MODE4)
        self.assertTrue(layer2.verify_diff_zero(backup))

    def test_bad_ack_echo_checksum_disconnect_malformed_no_retry(self):
        cases = (
            ('nack', ProtocolError),
            ('bad_checksum', ProtocolError),
            ('bad_echo', ProtocolError),
            ('malformed_length', ProtocolError),
            ('drop_report', TimeoutError),
            ('disconnect', OSError),
        )
        for kind, expected in cases:
            with self.subTest(kind=kind):
                device = self.baseline_device()
                transport = MockTransport(device)
                layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True,
                                    allow_experimental_values=True)
                backup = layer.backup()
                device.inject_fault(kind, target='write')
                with self.assertRaises(expected):
                    layer.write_record(block=7, record=33,
                                       payload=bytes.fromhex('32' + '64' * 7),
                                       backup=backup)
                self.assertTrue(layer.faulted, kind)
                self.assertEqual(len(a1_sent(transport)), 1, kind)
                with self.assertRaises(FaultedSessionError):
                    layer.write_record(block=7, record=33, payload=b'\x00' * 8, backup=backup)
                self.assertEqual(len(a1_sent(transport)), 1, kind)

    def test_rollback_restores_multiple_records_and_verifies_zero(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True)
        backup = layer.backup()
        device.bank04[0] ^= 0x01
        device.bank04[7 * 296 + 264] = 0x00
        device.bank04[7 * 296 + 265] = 0x00
        transport.reset_session()  # keep a clean protocol session for rollback
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True)
        self.assertFalse(layer.verify_diff_zero(backup))
        result = layer.rollback(backup)
        self.assertEqual(result['status'], 'restored')
        self.assertEqual(len(result['writes']), 2)
        self.assertEqual(sorted((w['block'], w['record']) for w in result['writes']),
                         [(0, 0), (7, 33)])
        self.assertTrue(result['diff_zero'])
        self.assertEqual(bytes(device.bank04), BANK_MODE4)
        self.assertFalse(result['persisted_verified'])

    def test_rollback_rejects_backup_version_mismatch_without_writing(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True)
        backup = layer.backup()
        device.bank04[0] ^= 0x01
        transport.reset_session()
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True)
        wrong = replace(backup, version=b'MLPH-EV9.99')
        with self.assertRaises(BackupMismatchError):
            layer.rollback(wrong)
        self.assertEqual(a1_sent(transport), [])
        self.assertEqual(device.bank04[0], BANK_MODE4[0] ^ 0x01)

    def test_diagnostic_bank03_raw_is_excluded_from_audio_control(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        result = diagnostic_read_bank03_raw(transport, block=1)
        self.assertTrue(result['diagnostic_only'])
        self.assertFalse(result['audio_control'])
        self.assertTrue(result['excluded_from_default_pipeline'])
        self.assertEqual(result['confidence'], 'unverified-data')
        self.assertEqual(result['size'], 288)
        self.assertEqual(result['data'], BANK03[288:576])
        self.assertTrue(result['evidence'])
        self.assertIn('NOT part', result['note'])
        with self.assertRaises(ValidationError):
            diagnostic_read_bank03_raw(transport, block=5)
        # Normal backup never reads Bank03 (group 3).
        transport2 = MockTransport(self.baseline_device())
        layer = SafetyLayer(transport2, experimental=True, risk_acknowledged=True)
        layer.backup()
        for report in transport2.sent_reports:
            if report[4] == 0xa2:
                self.assertNotEqual(report[7], 3)
        self.assertFalse(hasattr(layer, 'write_bank03'))
        self.assertFalse(hasattr(layer, 'write_group3'))
        with self.assertRaises(Bank03ControlError):
            validate_write_target(3, 0, 0, b'12345678')


if __name__ == '__main__':
    unittest.main()
