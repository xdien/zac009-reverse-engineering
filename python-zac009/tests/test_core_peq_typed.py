"""Typed PEQ write API tests through the Core SDK SafetyLayer RMW path."""
import unittest
from pathlib import Path

from zac009 import ZAC009
from zac009.core import (EQ_R31_6_CLASSIFICATION, FIELD_EVIDENCE, INFERRED, UNKNOWN,
                         VERIFIED_RUNTIME)
from zac009_sdk import (ExperimentalGateError, MockDsp, MockTransport, PEQBand,
                        PEQBandUpdate, PEQSettings, SafetyViolation, ValidationError)

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
BLOCK7 = 7 * 296


def crafted_bank():
    bank = bytearray(BANK_MODE4)
    b = BLOCK7
    # Non-zero UNKNOWN r19 pad bytes.
    bank[b + 19 * 8 + 6] = 0x5A
    bank[b + 19 * 8 + 7] = 0xA5
    # TEST-011: r31[6] has UNKNOWN semantics; prove it is preserved, not treated as bypass.
    bank[b + 248 + 6] = 0x01
    return bytes(bank)


CRAFTED = crafted_bank()


class SpyTransport:
    def __init__(self, inner):
        self.inner = inner
        self.write_calls = []

    def read_version(self):
        return self.inner.read_version()

    def read_block(self, group, index):
        return self.inner.read_block(group, index)

    def read_globals(self):
        return self.inner.read_globals()

    def write_record(self, group, index, record, payload):
        self.write_calls.append((group, index, record, bytes(payload)))
        return self.inner.write_record(group, index, record, payload)


class TypedPEQCoreTests(unittest.TestCase):
    def setUp(self):
        self.device = MockDsp(bank04=CRAFTED)
        self.spy = SpyTransport(MockTransport(self.device))
        self.dsp = ZAC009(self.spy, address=1, experimental=True,
                          risk_acknowledged=True, mock_device=self.device)
        self.ch = self.dsp.channel(8)

    def test_typed_read_preserves_pad_and_decodes_physical_values(self):
        band = self.ch.get_eq_typed(19)
        self.assertIsInstance(band, PEQBand)
        self.assertEqual(band.index, 19)
        self.assertEqual(band.record.hex(), '4006580270005aa5')
        self.assertEqual(band.pad, b'\x5a\xa5')
        self.assertEqual((band.freq_hz, band.gain_db, band.bandwidth_oct),
                         (1600, 0.0, 1.17))
        self.assertEqual(band.q, band.bandwidth)
        as_dict = self.ch.get_eq(19)
        self.assertEqual(as_dict['reserved_hex'], '5aa5')
        self.assertEqual(as_dict['freq']['functional_classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(as_dict['freq']['encoding_classification'], 'INFERRED')
        self.assertEqual(as_dict['bandwidth']['functional_classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(as_dict['bandwidth']['encoding_classification'], 'INFERRED')
        self.assertEqual(as_dict['r31_6_classification'], 'UNKNOWN')
        self.assertIs(as_dict['r31_6_is_eq_bypass'], False)
        self.assertIs(as_dict['all_bands_verified'], False)
        self.assertIs(as_dict['persistence_verified'], False)
        # Four frequency concepts remain separate in the read payload.
        f = as_dict['freq']
        self.assertEqual((f['transport_range']['min'], f['transport_range']['max']),
                         (0, 65535))
        self.assertEqual((f['static_candidate_range_hz']['min'],
                          f['static_candidate_range_hz']['max']), (20, 20000))
        self.assertEqual(f['verified_scope']['tested_raw_values_hz'], [775, 1250])
        self.assertEqual(f['verified_scope']['channel'], 'H3')
        self.assertEqual(f['verified_scope']['block'], 2)
        self.assertEqual(f['verified_scope']['record'], 17)

    def test_typed_write_defaults_to_dry_run_with_no_transport_writes(self):
        plan = self.ch.set_eq_typed(19, PEQBandUpdate(gain_db=-3.0))
        self.assertIs(plan['dry_run'], True)
        self.assertIs(plan['written'], False)
        self.assertEqual(plan['status'], 'dry_run')
        self.assertIs(plan['persisted_verified'], False)
        self.assertEqual(plan['new_record_hex'], '40063a0270005aa5')
        self.assertEqual(plan['patched_fields'], ['gain'])
        self.assertEqual(plan['typed_update'], 'PEQBandUpdate')
        self.assertEqual(plan['functional_classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(plan['encoding_classification'], 'INFERRED')
        self.assertIs(plan['r31_6_is_eq_bypass'], False)
        self.assertIs(plan['all_bands_verified'], False)
        self.assertEqual(plan['verified_scope']['channel'], 'H3')
        self.assertEqual(plan['verified_scope']['tested_values']['freq_hz'], [775, 1250])
        self.assertEqual(plan['verified_scope']['tested_values']['gain_raw'], [540, 593])
        self.assertEqual(plan['verified_scope']['tested_values']['bandwidth_raw'],
                         [112, 224])
        self.assertEqual(plan['diff'], [{'offset': 19 * 8 + 2, 'record': 19,
                                         'record_offset': 2, 'old': '58', 'new': '3a'}])
        self.assertEqual(self.spy.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), CRAFTED)

    def test_typed_write_confirm_and_experimental_gates_unchanged(self):
        before = bytes(self.device.bank04)
        with self.assertRaises(SafetyViolation):
            self.ch.set_eq_typed(19, PEQBandUpdate(gain_db=-3.0), dry_run=False,
                                 confirm=False)
        with self.assertRaises(SafetyViolation):
            self.ch.set_eq_typed(19, PEQBandUpdate(gain_db=-3.0), dry_run=False)
        self.assertEqual(self.spy.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), before)

        spy2 = SpyTransport(MockTransport(self.device))
        closed = ZAC009(spy2, address=1)
        with self.assertRaises(ExperimentalGateError):
            closed.channel(8).set_eq_typed(19, PEQBandUpdate(gain_db=-3.0),
                                           dry_run=False, confirm=True)
        self.assertEqual(spy2.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), before)

        exp_only = ZAC009(self.spy, address=1, experimental=True,
                          risk_acknowledged=False, mock_device=self.device)
        with self.assertRaises(ExperimentalGateError):
            exp_only.channel(8).set_eq_typed(19, PEQBandUpdate(gain_db=-3.0),
                                             dry_run=False, confirm=True)
        self.assertEqual(self.spy.write_calls, [])
        # Dry-run remains available even with gates closed.
        plan = closed.channel(8).set_eq_typed(19, PEQBandUpdate(gain_db=-3.0))
        self.assertEqual(plan['status'], 'dry_run')

    def test_typed_write_validation_before_any_write(self):
        bad_updates = (
            {'gain_db': -3.0},
            PEQBand(19, b'12345678', None, None, None, b'\x00\x00'),
            'not-an-update',
            None,
        )
        for update in bad_updates:
            with self.subTest(update=update), self.assertRaises(ValidationError):
                self.ch.set_eq_typed(19, update, dry_run=False, confirm=True)
        with self.assertRaises(ValidationError):
            self.ch.set_eq_typed(31, PEQBandUpdate(gain_db=-3.0))
        with self.assertRaises(ValidationError):
            self.ch.set_eq_typed(19, PEQBandUpdate(freq_hz=19))
        with self.assertRaises(ValidationError):
            self.ch.set_eq_typed(19, PEQBandUpdate(gain_db=100.0))
        with self.assertRaises(ValidationError):
            self.ch.set_eq_typed(19, PEQBandUpdate(bandwidth_oct=50.0))
        self.assertEqual(self.spy.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), CRAFTED)

    def test_full_typed_settings_rmw_changes_only_band_field_bytes(self):
        before = bytes(self.device.bank04)
        result = self.ch.set_eq_typed(
            19, PEQSettings(freq_hz=775, gain_db=-6.0, bandwidth_oct=1.17),
            dry_run=False, confirm=True)
        self.assertEqual(result['status'], 'verified')
        self.assertIs(result['written'], True)
        self.assertIs(result['dry_run'], False)
        self.assertIs(result['persisted_verified'], False)
        self.assertEqual(result['readback_record_hex'], '07031c0270005aa5')
        self.assertEqual(result['patched_fields'], ['freq', 'gain', 'q'])
        self.assertEqual(result['typed_update'], 'PEQSettings')
        self.assertIs(result['r31_6_is_eq_bypass'], False)
        self.assertEqual(len(self.spy.write_calls), 1)
        # Exact RMW diff: only actually changed bytes in r19 (bandwidth raw 112 unchanged).
        self.assertEqual(len(result['diff']), 3)
        self.assertEqual({d['record'] for d in result['diff']}, {19})
        self.assertEqual([d['record_offset'] for d in result['diff']], [0, 1, 2])
        after = bytes(self.device.bank04)
        start = BLOCK7 + 19 * 8
        diffs = [i for i, (a, b) in enumerate(zip(before, after)) if a != b]
        self.assertEqual(diffs, list(range(start, start + 3)))
        self.assertEqual(after[start:start + 8].hex(), '07031c0270005aa5')
        self.assertEqual(after[start + 6:start + 8], b'\x5a\xa5')
        # Unrelated r31 (including r31[6]), r32/r33/r34.. and other blocks unchanged.
        self.assertEqual(after[BLOCK7 + 248:BLOCK7 + 296],
                         before[BLOCK7 + 248:BLOCK7 + 296])
        self.assertEqual(after[BLOCK7 + 248 + 6], 0x01)
        self.assertEqual(after[:BLOCK7], before[:BLOCK7])
        self.assertEqual(after[BLOCK7 + 296:], before[BLOCK7 + 296:])
        band = self.ch.get_eq_typed(19)
        self.assertEqual((band.freq_hz, band.gain_db, band.bandwidth_oct),
                         (775, -6.0, 1.17))
        self.assertEqual(band.pad, b'\x5a\xa5')

    def test_partial_typed_update_only_touches_requested_word(self):
        before = bytes(self.device.bank04)
        result = self.ch.set_eq_typed(19, PEQBandUpdate(freq_hz=1250),
                                      dry_run=False, confirm=True)
        self.assertEqual(result['readback_record_hex'], 'e204580270005aa5')
        self.assertEqual(result['patched_fields'], ['freq'])
        self.assertEqual({d['record'] for d in result['diff']}, {19})
        self.assertEqual([d['record_offset'] for d in result['diff']], [0, 1])
        after = bytes(self.device.bank04)
        start = BLOCK7 + 19 * 8
        diffs = [i for i, (a, b) in enumerate(zip(before, after)) if a != b]
        self.assertEqual(diffs, [start, start + 1])
        self.assertEqual(after[start + 6:start + 8], b'\x5a\xa5')
        self.assertEqual(after[BLOCK7 + 248:BLOCK7 + 296],
                         before[BLOCK7 + 248:BLOCK7 + 296])

    def test_evidence_labels_and_no_r31_bypass_api(self):
        self.assertEqual(EQ_R31_6_CLASSIFICATION, 'UNKNOWN')
        self.assertEqual(FIELD_EVIDENCE['output.eq_on'][0], UNKNOWN)
        self.assertIn('NOT implemented or claimed as an EQ bypass/enable',
                      FIELD_EVIDENCE['output.eq_on'][1])
        self.assertEqual(FIELD_EVIDENCE['eq.freq'][0], VERIFIED_RUNTIME)
        self.assertEqual(FIELD_EVIDENCE['eq.freq.encoding'][0], INFERRED)
        self.assertEqual(FIELD_EVIDENCE['eq.freq.hardware_operating_range'][0],
                         VERIFIED_RUNTIME)
        self.assertEqual(FIELD_EVIDENCE['eq.gain'][0], VERIFIED_RUNTIME)
        self.assertEqual(FIELD_EVIDENCE['eq.gain.encoding'][0], INFERRED)
        self.assertEqual(FIELD_EVIDENCE['eq.bandwidth'][0], VERIFIED_RUNTIME)
        self.assertEqual(FIELD_EVIDENCE['eq.bandwidth.encoding'][0], INFERRED)
        self.assertEqual(FIELD_EVIDENCE['eq.q'][0], VERIFIED_RUNTIME)
        for name in ('set_eq_bypass', 'set_eq_enabled', 'set_eq_on', 'bypass_eq'):
            self.assertFalse(hasattr(self.ch, name), name)

        # Toggling via r31[6] is not exposed; a PEQ write leaves it byte-identical.
        res = self.ch.set_eq_typed(19, PEQBandUpdate(gain_db=-3.0),
                                   dry_run=False, confirm=True)
        self.assertEqual(res['r31_6_classification'], 'UNKNOWN')
        self.assertIs(res['r31_6_is_eq_bypass'], False)
        self.assertEqual(bytes(self.device.bank04)[BLOCK7 + 248 + 6], 0x01)


if __name__ == '__main__':
    unittest.main()
