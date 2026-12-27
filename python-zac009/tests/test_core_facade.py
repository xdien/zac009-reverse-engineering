"""Offline tests for the Core SDK v0.1 ZAC009 facade and safety regression.

Everything runs against the in-memory ``MockDsp`` / ``MockTransport``; no
hardware, HID or serial device is ever opened.
"""
import hashlib
import unittest
from pathlib import Path

from zac009 import APP_VERSION, ZAC009
from zac009.core import (CORE_VERSION, EVIDENCE_LEVELS, FIELD_EVIDENCE, INFERRED,
                         POLARITY_CLASSIFICATION, POLARITY_VERIFIED_CHANNEL,
                         POLARITY_VERIFIED_RAW_VALUES,
                         TIME_ALIGNMENT_CLASSIFICATION,
                         TIME_ALIGNMENT_ENCODING_CLASSIFICATION,
                         TIME_ALIGNMENT_RAW_MAX, TIME_ALIGNMENT_SAMPLE_RATE_HZ,
                         TIME_ALIGNMENT_UNIT_US, TIME_ALIGNMENT_VERIFIED_RAW_VALUES,
                         UNKNOWN, VERIFIED_RUNTIME, VERIFIED_STATIC, Channel,
                         bandwidth_oct_to_raw, eq_gain_db_to_raw, evidence_of,
                         gain_db_to_raw, normalize_channel, normalize_lanes,
                         raw_to_gain_db, time_ms_to_raw, time_raw_is_verified_safe,
                         time_raw_to_ms, time_raw_to_seconds, time_seconds_to_raw)
from zac009_sdk import ExperimentalGateError, MockDsp, MockTransport, SafetyLayer
from zac009_sdk import SafetyViolation, ValidationError
from zac009_sdk.safety import validate_write_target, verify_backup_integrity

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
BANK03 = (ROOT / 'python-zac009/export-01/bank-03.bin').read_bytes()
BLOCK7 = 7 * 296


def crafted_bank():
    """Bank04 with non-zero UNKNOWN bytes in block 7 (H8) to prove RMW safety."""
    bank = bytearray(BANK_MODE4)
    b = BLOCK7
    bank[b + 248 + 1] = 0x01                               # r31 polarity (1=Reverse, VERIFIED_RUNTIME H3)
    bank[b + 248 + 4:b + 248 + 6] = bytes([0x34, 0x12])    # r31 time alignment (UNKNOWN)
    bank[b + 248 + 6] = 0x01                               # r31 eq_on
    bank[b + 248 + 7] = 0x06                               # r31 eq_preset
    bank[b + 256 + 2] = 0x02                               # r32 hpf type code (UNKNOWN)
    bank[b + 256 + 3] = 0x05                               # r32 hpf filter code (INFERRED)
    bank[b + 256 + 6] = 0x01                               # r32 lpf type code
    bank[b + 256 + 7] = 0x07                               # r32 lpf filter code
    bank[b + 0x110:b + 0x118] = bytes([0xAA, 0xBB, 0xCC, 0xDD, 0x11, 0x22, 0x33, 0x44])  # r34
    bank[b + 0x118:b + 0x120] = bytes([0x55, 0x66, 0x77, 0x88, 0x99, 0x01, 0x02, 0x03])  # r35
    bank[b + 0x120:b + 0x128] = b'name1234'                # r36
    eq19 = b + 19 * 8
    bank[eq19 + 6] = 0x5A                                  # r19 pad +6..7 (UNKNOWN)
    bank[eq19 + 7] = 0xA5
    return bytes(bank)


CRAFTED_BANK = crafted_bank()
FIXED_R34 = bytes([0xAA, 0xBB, 0xCC, 0xDD, 0x11, 0x22, 0x33, 0x44])
FIXED_R35 = bytes([0x55, 0x66, 0x77, 0x88, 0x99, 0x01, 0x02, 0x03])
FIXED_R36 = b'name1234'
FIXED_PAD19 = bytes([0x5A, 0xA5])
DEFAULT_GLOBALS_HEX = '0400010000000000' '3c00190000320100' '060c0f1216170000'


class SpyTransport:
    """DspTransport proxy that records every write_record call."""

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


class RaiseOnWrite(SpyTransport):
    def write_record(self, group, index, record, payload):
        raise AssertionError('write_record must never be called on a dry run')


class IndexMappingTests(unittest.TestCase):
    def test_public_channels_map_to_internal_blocks(self):
        for n in range(1, 11):
            for index in (n, f'H{n}', f'h{n}', f' H{n} ', str(n)):
                with self.subTest(index=index):
                    self.assertEqual(normalize_channel(index), (n - 1, f'H{n}'))
        self.assertEqual(normalize_channel(8), (7, 'H8'))
        self.assertEqual(normalize_channel('H10'), (9, 'H10'))

    def test_channel_object_mapping(self):
        dsp = ZAC009.mock(bank04=CRAFTED_BANK)
        ch = dsp.channel(8)
        self.assertIsInstance(ch, Channel)
        self.assertEqual((ch.block, ch.channel_id, ch.number), (7, 'H8', 8))
        self.assertEqual(repr(ch), 'Channel(H8, block=7)')
        self.assertEqual(dsp.channel('H8').block, 7)
        self.assertEqual((dsp.channel(10).block, dsp.channel(10).channel_id), (9, 'H10'))
        self.assertEqual(dsp.channel('H10').block, 9)
        self.assertEqual(dsp.channel(1).block, 0)

    def test_invalid_channels_rejected(self):
        for bad in (0, -1, 11, 12, 100, True, False, 8.0, 'H0', 'H11', 'H-1', 'H', '',
                    '8.0', 'H8x', None, [8], '0', '11'):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                normalize_channel(bad)
        with self.assertRaises(ValueError):
            normalize_channel(0)
        dsp = ZAC009.mock(bank04=CRAFTED_BANK)
        for bad in (0, 11, True):
            with self.subTest(channel=bad), self.assertRaises(ValidationError):
                dsp.channel(bad)

    def test_routing_lanes_validation(self):
        self.assertEqual(normalize_lanes([2, 0]), (0, 2))
        self.assertEqual(normalize_lanes([7]), (7,))
        self.assertEqual(normalize_lanes([]), ())
        for bad in ([8], [-1], [0, 0], [True], '02', None, {'0': 1}, [0.5], [0, 8]):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                normalize_lanes(bad)

    def test_block_ten_and_invalid_write_targets_rejected(self):
        device = MockDsp(bank04=CRAFTED_BANK)
        spy = SpyTransport(MockTransport(device))
        dsp = ZAC009(spy, address=1, experimental=True, risk_acknowledged=True,
                     mock_device=device)
        ch = dsp.channel(8)
        with self.assertRaises(ValidationError):
            dsp._read_block(10)
        with self.assertRaises(ValidationError):
            Channel(dsp, 11)
        with self.assertRaises(SafetyViolation):
            validate_write_target(4, 10, 31, bytes(8))
        with self.assertRaises(ValidationError):
            ch._plan_and_write(31, bytes(7), dry_run=True, confirm=False,
                               note='size probe', evidence=VERIFIED_RUNTIME, basis='probe')
        with self.assertRaises(SafetyViolation):
            ch._plan_and_write(37, bytes(8), dry_run=True, confirm=False,
                               note='record probe', evidence=VERIFIED_RUNTIME, basis='probe')
        with self.assertRaises(SafetyViolation):
            ch._plan_and_write(33, bytes([0x32] * 8), dry_run=True, confirm=False,
                               note='r33 policy probe', evidence=VERIFIED_RUNTIME,
                               basis='probe')
        self.assertEqual(spy.write_calls, [])
        self.assertEqual(bytes(device.bank04), CRAFTED_BANK)


class ReadSurfaceTests(unittest.TestCase):
    def setUp(self):
        self.dsp = ZAC009.mock(bank04=CRAFTED_BANK)

    def test_version_and_info(self):
        self.assertEqual(APP_VERSION, b'MLPH-EV1.03')
        self.assertEqual(self.dsp.version, 'MLPH-EV1.03')
        self.assertEqual(self.dsp.version_bytes, b'MLPH-EV1.03')
        self.assertIs(self.dsp.experimental, False)
        self.assertIs(self.dsp.risk_acknowledged, False)
        info = self.dsp.info()
        self.assertEqual(info['core_version'], CORE_VERSION)
        self.assertEqual(info['core_version'], '0.1')
        self.assertEqual(info['version'], 'MLPH-EV1.03')
        self.assertEqual(info['app_version'], 'MLPH-EV1.03')
        self.assertIs(info['mock'], True)
        self.assertIs(info['writes_enabled'], False)
        self.assertEqual(info['indexing']['public_channel'], 'H1..H10 or 1..10')
        self.assertEqual(info['indexing']['internal_block'], '0..9 (public channel minus 1)')
        self.assertEqual(info['block_geometry'],
                         {'group': 4, 'blocks': 10, 'block_size': 296, 'records_per_block': 37})
        self.assertIn('factory reset', info['not_available_in_core_v0_1'])

    def test_globals_status_and_source_are_read_only(self):
        raw24 = self.dsp.read_globals_raw()
        self.assertEqual(raw24, bytes.fromhex(DEFAULT_GLOBALS_HEX))
        gv = self.dsp.read_globals()
        self.assertEqual(gv['G0']['source_or_mode_byte']['raw'], 4)
        self.assertEqual(gv['G0']['source_or_mode_byte']['label'], 'UNKNOWN')
        self.assertEqual(gv['G0']['source_or_mode_byte']['evidence'], UNKNOWN)
        self.assertEqual(gv['G0']['flags']['raw'], 1)
        self.assertIs(gv['G0']['flags']['boot_ready_bit0'], True)
        self.assertEqual(gv['G0']['flags']['evidence'], VERIFIED_STATIC)
        self.assertEqual(gv['G0']['unknown1']['raw'], 0)
        self.assertEqual(gv['G0']['unknown1']['evidence'], UNKNOWN)
        self.assertEqual(gv['G0']['field3']['raw'], 0)
        self.assertEqual(gv['G0']['field3']['evidence'], UNKNOWN)
        self.assertEqual(gv['G0']['reserved4_7_hex']['hex'], '00000000')
        self.assertEqual(gv['G0']['reserved4_7_hex']['evidence'], UNKNOWN)
        self.assertEqual(gv['G1']['unknown2']['raw'], 25)
        self.assertEqual(gv['G1']['unknown2']['evidence'], UNKNOWN)
        self.assertEqual(gv['G1']['unknown3_4_hex']['hex'], '0000')
        self.assertEqual(gv['G1']['unknown3_4_hex']['evidence'], UNKNOWN)
        self.assertEqual(gv['G1']['unknown5']['raw'], 50)
        self.assertEqual(gv['G1']['unknown5']['evidence'], UNKNOWN)
        self.assertEqual(gv['G1']['unknown7']['raw'], 0)
        self.assertEqual(gv['G1']['unknown7']['evidence'], UNKNOWN)
        self.assertEqual(gv['G1']['gate']['raw'], 1)
        self.assertIs(gv['G1']['gate']['open'], True)
        self.assertEqual(gv['G2']['evidence'], UNKNOWN)

        st = self.dsp.status()
        self.assertEqual(st['version'], 'MLPH-EV1.03')
        self.assertEqual(st['master_volume']['raw'], 60)
        self.assertEqual(st['source']['source_byte']['raw'], 4)
        self.assertEqual(st['source']['source_byte']['label'], 'UNKNOWN')

        src = self.dsp.source
        self.assertEqual(src.read_raw(), raw24[0:8])
        quick = src.get_status()
        self.assertEqual(quick['source_byte']['raw'], 4)
        self.assertEqual(quick['source_byte']['label'], 'UNKNOWN')
        self.assertIsNone(quick['source_byte']['name'])
        self.assertEqual(quick['source_byte']['evidence'], UNKNOWN)
        self.assertEqual(quick['flags']['raw'], 1)
        self.assertEqual(quick['flags']['evidence'], VERIFIED_STATIC)
        self.assertIs(quick['read_only'], True)
        self.assertIs(quick['switch_api'], False)
        self.assertEqual(quick['unknown_bytes']['reserved4_7_hex'], '00000000')
        self.assertEqual(quick['unknown_bytes']['evidence'], UNKNOWN)
        self.assertTrue(quick['pending_hardware_validation'])
        for forbidden in ('set', 'write', 'switch'):
            self.assertFalse(hasattr(src, forbidden))
        bad_names = [name for name in dir(src)
                     if not name.startswith('__')
                     and any(token in name.lower() for token in ('set', 'write', 'switch'))]
        self.assertEqual(bad_names, [])

    def test_master_volume_formula_and_verified_window(self):
        mv = self.dsp.master_volume()
        self.assertEqual(mv['raw'], 60)
        self.assertEqual(mv['gain_db'], -6)
        self.assertEqual(mv['gain_db_formula'], 'raw - 66')
        self.assertEqual(mv['reference_raw'], 66)
        self.assertEqual(mv['reference_gain_db'], 0.0)
        self.assertEqual(mv['evidence'], VERIFIED_RUNTIME)
        self.assertIs(mv['in_verified_window'], True)
        self.assertEqual(mv['verified_window']['raw_min'], 48)
        self.assertEqual(mv['verified_window']['raw_max'], 66)
        self.assertEqual(mv['verified_window']['test'], 'TEST-009')
        self.assertIn('0.06 dB/step', mv['verified_window']['step_note'])
        self.assertIn('0.32 dB', mv['verified_window']['step_note'])
        self.assertIn('per-step slope', mv['basis'])

        at_ref = ZAC009.mock(bank04=CRAFTED_BANK, globals_raw=bytes.fromhex(
            '0400010000000000' '4200190000320100' '060c0f1216170000'))
        mv_ref = at_ref.master_volume()
        self.assertEqual((mv_ref['raw'], mv_ref['gain_db']), (66, 0))
        self.assertIs(mv_ref['in_verified_window'], True)

        below = ZAC009.mock(bank04=CRAFTED_BANK, globals_raw=bytes.fromhex(
            '0400010000000000' '2800190000320100' '060c0f1216170000'))
        mv_below = below.master_volume()
        self.assertEqual((mv_below['raw'], mv_below['gain_db']), (40, -26))
        self.assertIs(mv_below['in_verified_window'], False)

    def test_channel_read_codecs(self):
        ch = self.dsp.channel(8)
        snap = ch.read()
        self.assertEqual(snap['channel'], 'H8')
        self.assertEqual(snap['block'], 7)
        self.assertEqual(snap['block_size'], 296)
        self.assertEqual(snap['block_sha256'],
                         hashlib.sha256(CRAFTED_BANK[BLOCK7:BLOCK7 + 296]).hexdigest())
        self.assertEqual(snap['enabled']['raw'], 1)
        self.assertIs(snap['enabled']['enabled'], True)
        self.assertEqual(snap['enabled']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(snap['polarity']['raw'], 1)
        self.assertIs(snap['polarity']['inverted'], True)
        self.assertEqual(snap['polarity']['label'], 'Reverse')
        self.assertEqual(snap['polarity']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(snap['polarity']['classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(snap['polarity']['verified_scope'],
                         {'channel': 'H3', 'tested_raw_values': [0, 1]})
        self.assertEqual(snap['gain']['raw'], 600)
        self.assertEqual(snap['gain']['gain_db'], 0.0)
        self.assertEqual(snap['gain']['gain_db_formula'], '(raw - 600) / 10')
        self.assertEqual(snap['gain']['reference_raw'], 600)
        self.assertIs(snap['gain']['in_verified_window'], True)
        self.assertEqual(snap['gain']['verified_window']['raw_min'], 480)
        self.assertEqual(snap['gain']['verified_window']['raw_max'], 600)
        self.assertEqual(snap['gain']['verified_window']['test'], 'TEST-006')
        self.assertEqual(snap['crossover']['hpf_freq']['raw'], 60)
        self.assertEqual(snap['crossover']['hpf_freq']['hz'], 60)
        self.assertEqual(snap['crossover']['hpf_freq']['unit'], 'Hz')
        self.assertEqual(snap['crossover']['hpf_freq']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(snap['crossover']['lpf_freq']['raw'], 16000)
        self.assertEqual(snap['crossover']['lpf_freq']['hz'], 16000)
        self.assertEqual(snap['crossover']['hpf_type_code']['raw'], 0x02)
        self.assertEqual(snap['crossover']['hpf_type_code']['evidence'], UNKNOWN)
        self.assertIsNone(snap['crossover']['hpf_type_code']['label'])
        self.assertEqual(snap['crossover']['hpf_filter_code']['raw'], 0x05)
        self.assertEqual(snap['crossover']['hpf_filter_code']['evidence'], INFERRED)
        self.assertEqual(snap['crossover']['lpf_type_code']['raw'], 0x01)
        self.assertEqual(snap['crossover']['lpf_type_code']['evidence'], UNKNOWN)
        self.assertEqual(snap['crossover']['lpf_filter_code']['raw'], 0x07)
        self.assertEqual(snap['crossover']['lpf_filter_code']['evidence'], UNKNOWN)
        self.assertIs(snap['crossover']['no_slope_db_claim'], True)
        self.assertIs(snap['crossover']['filter_code_bytes_preserved_by_rmw'], True)
        self.assertEqual(snap['routing']['lanes'], [0x64] * 8)
        self.assertEqual(snap['routing']['active_lanes'], list(range(8)))
        self.assertEqual(snap['routing']['outside_verified_values'], [])
        self.assertEqual(snap['routing']['verified_values'], {'off': 0, 'on': 0x64})
        self.assertEqual(snap['routing']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(snap['routing']['lane_semantics']['evidence'], INFERRED)
        self.assertEqual(snap['record_hex'], {
            'r31': '0101580234120106', 'r32': '3c000205803e0107', 'r33': '64' * 8,
            'r34': FIXED_R34.hex(), 'r35': FIXED_R35.hex(), 'r36': FIXED_R36.hex()})

        en = ch.get_enabled()
        self.assertEqual((en['raw'], en['enabled'], en['evidence']),
                         (1, True, VERIFIED_RUNTIME))
        pol = ch.get_polarity()
        self.assertEqual((pol['raw'], pol['inverted'], pol['label'], pol['evidence']),
                         (1, True, 'Reverse', VERIFIED_RUNTIME))
        gain = ch.get_gain()
        self.assertEqual((gain['raw'], gain['gain_db']), (600, 0.0))
        cr = ch.get_crossover()
        self.assertEqual(cr['hpf_freq']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(cr['lpf_freq']['evidence'], VERIFIED_RUNTIME)
        rt = ch.get_routing()
        self.assertEqual(rt['lanes'], [0x64] * 8)

        eq = ch.get_eq(19)
        self.assertEqual(eq['band'], 19)
        self.assertEqual(eq['record_hex'], '4006580270005aa5')
        self.assertEqual((eq['freq']['raw'], eq['freq']['hz_candidate']), (1600, 1600))
        self.assertEqual(eq['freq']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(eq['freq']['functional_classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(eq['freq']['encoding_classification'], 'INFERRED')
        self.assertEqual((eq['gain']['raw'], eq['gain']['gain_db_candidate']), (600, 0.0))
        self.assertEqual(eq['gain']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual((eq['bandwidth']['raw'], eq['bandwidth']['octaves_candidate']),
                         (112, 1.17))
        self.assertEqual(eq['bandwidth']['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(eq['bandwidth']['encoding_classification'], 'INFERRED')
        self.assertIs(eq['r31_6_is_eq_bypass'], False)
        self.assertEqual(eq['reserved_hex'], '5aa5')
        self.assertEqual(eq['reserved']['evidence'], UNKNOWN)

    def test_out_of_window_gain_readings_are_flagged(self):
        bank = bytearray(CRAFTED_BANK)
        bank[BLOCK7 + 248 + 2:BLOCK7 + 248 + 4] = bytes([0xD6, 0x01])  # raw 470
        ch = ZAC009.mock(bank04=bytes(bank)).channel(8)
        g = ch.get_gain()
        self.assertEqual((g['raw'], g['gain_db']), (470, -13.0))
        self.assertIs(g['in_verified_window'], False)
        bank[BLOCK7 + 248 + 2:BLOCK7 + 248 + 4] = bytes([0x1C, 0x02])  # raw 540
        g2 = ZAC009.mock(bank04=bytes(bank)).channel(8).get_gain()
        self.assertEqual((g2['raw'], g2['gain_db']), (540, -6.0))
        self.assertIs(g2['in_verified_window'], True)

    def test_eq_band_validation(self):
        ch = self.dsp.channel(8)
        for bad in (31, -1, True, '19', None):
            with self.subTest(band=bad), self.assertRaises(ValidationError):
                ch.get_eq(bad)

    def test_channel_1_and_channel_10_read_their_own_blocks(self):
        dsp = ZAC009.mock(bank04=BANK_MODE4)
        r1 = dsp.channel(1).read()
        self.assertEqual((r1['channel'], r1['block']), ('H1', 0))
        self.assertEqual(r1['record_hex']['r31'], '0100580200000006')
        self.assertEqual(r1['record_hex']['r33'], '6400000000000000')
        r10 = dsp.channel(10).read()
        self.assertEqual((r10['channel'], r10['block']), ('H10', 9))
        self.assertEqual(r10['record_hex']['r33'], '0000000000640000')
        self.assertEqual(r10['crossover']['hpf_freq']['raw'], 60)


class TimeAlignmentCoreTests(unittest.TestCase):
    def test_provisional_units_range_and_roundtrip(self):
        self.assertEqual(TIME_ALIGNMENT_SAMPLE_RATE_HZ, 48000)
        self.assertEqual(TIME_ALIGNMENT_CLASSIFICATION, 'VERIFIED_RUNTIME')
        self.assertEqual(TIME_ALIGNMENT_ENCODING_CLASSIFICATION, 'INFERRED')
        self.assertEqual(TIME_ALIGNMENT_VERIFIED_RAW_VALUES, (0, 5, 10, 20))
        self.assertTrue(time_raw_is_verified_safe(20))
        self.assertFalse(time_raw_is_verified_safe(24))
        self.assertFalse(time_raw_is_verified_safe(TIME_ALIGNMENT_RAW_MAX))
        self.assertAlmostEqual(TIME_ALIGNMENT_UNIT_US, 20.833333333333336)
        expected_ms = (5, 0.10416666666666667), (10, 0.20833333333333334), \
                      (20, 0.4166666666666667)
        for raw, ms in expected_ms:
            with self.subTest(raw=raw):
                self.assertAlmostEqual(time_raw_to_ms(raw), ms)
                self.assertAlmostEqual(time_raw_to_seconds(raw), ms / 1000.0)
                self.assertEqual(time_ms_to_raw(ms), raw)
                self.assertEqual(time_seconds_to_raw(ms / 1000.0), raw)
        self.assertEqual(time_ms_to_raw(0.0), 0)
        self.assertEqual(time_ms_to_raw(1365.3125), TIME_ALIGNMENT_RAW_MAX)
        self.assertEqual(time_raw_to_ms(TIME_ALIGNMENT_RAW_MAX), 1365.3125)
        self.assertAlmostEqual(time_ms_to_raw(0.5), 24)
        self.assertAlmostEqual(time_ms_to_raw(2.0), 96)

    def test_invalid_units_and_raw_are_rejected(self):
        for value in (-1, 65536, True, False, 1.5, '10', None):
            with self.subTest(value=value):
                with self.assertRaises(ValidationError):
                    time_raw_to_ms(value)
        for value in (-0.1, float('nan'), float('inf'), 1365.3126, True, '1'):
            with self.subTest(value=value):
                with self.assertRaises(ValidationError):
                    time_ms_to_raw(value)
        for value in (-1.0, float('nan'), float('inf'), 1.3653126, True, '1'):
            with self.subTest(value=value):
                with self.assertRaises(ValidationError):
                    time_seconds_to_raw(value)

    def test_readonly_get_and_channel_read_decode_raw_0_and_crafted_raw(self):
        baseline = ZAC009.mock(bank04=BANK_MODE4)
        h1 = baseline.channel(1).get_time_alignment()
        self.assertEqual((h1['raw'], h1['delay_ms'], h1['display']), (0, 0.0, '0.0000 ms'))
        self.assertEqual(h1['evidence'], VERIFIED_RUNTIME)
        self.assertIs(h1['sample_rate_verified'], False)
        self.assertIs(h1['max_supported_verified'], False)
        self.assertIs(h1['persistence_verified'], False)
        self.assertIs(h1['burst_repeatability_verified'], False)
        self.assertEqual(h1['classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(h1['functional_classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(h1['encoding_classification'], 'INFERRED')
        self.assertEqual(h1['verified_scope']['channel'], 'H3')
        self.assertEqual(h1['verified_scope']['tested_raw_values'], [0, 5, 10, 20])
        self.assertIn('raw / 48000', h1['encoding_provisional'])
        self.assertIn('VERIFIED_RUNTIME', h1['basis'])
        self.assertIn('encoding is separate and INFERRED', h1['basis'])
        self.assertEqual(h1['encoding_evidence']['evidence'], 'INFERRED')
        self.assertEqual(h1['max_delay_evidence']['evidence'], UNKNOWN)
        self.assertEqual(h1['persistence_evidence']['evidence'], UNKNOWN)

        crafted = ZAC009.mock(bank04=CRAFTED_BANK)
        h8 = crafted.channel(8).get_time_alignment()
        self.assertEqual(h8['raw'], 0x1234)
        self.assertAlmostEqual(h8['delay_ms'], 4660 / 48.0)
        self.assertAlmostEqual(h8['delay_us'], 97083.33333333333)
        self.assertAlmostEqual(h8['delay_seconds'], 4660 / 48000.0)
        self.assertEqual(h8['display'], '97.0833 ms')
        self.assertEqual(crafted.channel(8).read()['time_alignment']['raw'], 0x1234)
        self.assertEqual(crafted.channel(8).read()['record_hex']['r31'], '0101580234120106')

    def test_set_time_alignment_dry_run_patches_only_two_bytes(self):
        dsp = ZAC009.mock(bank04=CRAFTED_BANK)
        ch = dsp.channel(8)
        plan = ch.set_time_alignment(raw=10)
        self.assertIs(plan['dry_run'], True)
        self.assertIs(plan['written'], False)
        self.assertEqual(plan['status'], 'dry_run')
        self.assertEqual(plan['old_record_hex'], '0101580234120106')
        self.assertEqual(plan['new_record_hex'], '010158020a000106')
        self.assertEqual(plan['diff'], [
            {'offset': 0xFC, 'record': 31, 'record_offset': 4, 'old': '34', 'new': '0a'},
            {'offset': 0xFD, 'record': 31, 'record_offset': 5, 'old': '12', 'new': '00'},
        ])
        self.assertEqual(plan['changed_bytes'], 2)
        self.assertEqual(plan['time_raw'], 10)
        self.assertAlmostEqual(plan['delay_ms'], 10 / 48.0)
        self.assertEqual(plan['classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(plan['encoding_classification'], 'INFERRED')
        self.assertIs(plan['safe_verified_value'], True)
        self.assertIs(plan['sample_rate_verified'], False)
        self.assertEqual(ch.get_time_alignment()['raw'], 0x1234)

        # Default writes reject the u16 transport value 24 (not H3-tested safe).
        with self.assertRaises(ValidationError):
            ch.set_time_alignment(delay_ms=0.5)
        plan2 = ch.set_time_alignment(delay_ms=0.5, allow_unverified=True)
        self.assertEqual(plan2['new_record_hex'], '0101580218000106')
        self.assertEqual(plan2['time_raw'], 24)
        self.assertIs(plan2['safe_verified_value'], False)
        plan3 = ch.set_time_alignment(delay_seconds=20 / 48000.0)
        self.assertEqual(plan3['new_record_hex'], '0101580214000106')
        self.assertEqual(plan3['time_raw'], 20)
        self.assertIs(plan3['safe_verified_value'], True)

    def test_set_time_alignment_requires_one_value(self):
        ch = ZAC009.mock(bank04=CRAFTED_BANK).channel(8)
        for kwargs in ({}, {'raw': 10, 'delay_ms': 10 / 48.0}):
            with self.subTest(kwargs=kwargs):
                with self.assertRaises(ValidationError):
                    ch.set_time_alignment(**kwargs)
        with self.assertRaises(ValidationError):
            ch.set_time_alignment(raw=65536)
        with self.assertRaises(ValidationError):
            ch.set_time_alignment(delay_ms=-0.1)
        for raw in (1, 15, 24, 65535):
            with self.subTest(raw=raw):
                with self.assertRaises(ValidationError):
                    ch.set_time_alignment(raw=raw)
        plan = ch.set_time_alignment(raw=65535, allow_unverified=True)
        self.assertEqual(plan['new_record_hex'], '01015802ffff0106')
        self.assertIs(plan['safe_verified_value'], False)
        self.assertIs(plan['dry_run'], True)


class PolarityCoreTests(unittest.TestCase):
    def test_encoding_scope_and_decode(self):
        self.assertEqual(POLARITY_CLASSIFICATION, 'VERIFIED_RUNTIME')
        self.assertEqual(POLARITY_VERIFIED_CHANNEL, 'H3')
        self.assertEqual(POLARITY_VERIFIED_RAW_VALUES, (0, 1))
        h3 = ZAC009.mock(bank04=BANK_MODE4).channel(3)
        p = h3.get_polarity()
        self.assertEqual((p['raw'], p['inverted'], p['label']), (0, False, 'Normal'))
        self.assertEqual(p['encoding'], '0 = Normal, 1 = Reverse')
        self.assertEqual(p['evidence'], VERIFIED_RUNTIME)
        self.assertEqual(p['classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(p['verified_scope'], {'channel': 'H3', 'tested_raw_values': [0, 1]})
        self.assertIs(p['other_values_verified'], False)
        self.assertIs(p['other_outputs_verified'], False)
        self.assertIs(p['persistence_verified'], False)
        self.assertIn('no quantitative phase or amplitude measurement claimed', p['note'])
        self.assertEqual(h3.read()['polarity'], p)

        crafted = ZAC009.mock(bank04=CRAFTED_BANK).channel(8).get_polarity()
        self.assertEqual((crafted['raw'], crafted['inverted'], crafted['label']),
                         (1, True, 'Reverse'))

        basis = FIELD_EVIDENCE['output.polarity'][1]
        for token in ('H3 A/B/A', '0=Normal, 1=Reverse verified on H3 only',
                      'other values, other outputs', 'UNKNOWN',
                      'no quantitative phase/amplitude measurement claimed'):
            self.assertIn(token, basis)
        self.assertNotIn('all output channels', basis)

    def test_other_values_remain_unknown(self):
        bank = bytearray(BANK_MODE4)
        bank[2 * 296 + 0xF9] = 0x02
        p = ZAC009.mock(bank04=bytes(bank)).channel(3).get_polarity()
        self.assertEqual((p['raw'], p['inverted'], p['label']), (2, None, 'UNKNOWN'))
        self.assertEqual(p['encoding'], '0 = Normal, 1 = Reverse')
        self.assertIs(p['other_values_verified'], False)
        self.assertIn('other values', p['note'])

    def test_dry_run_defaults_and_exact_single_byte_diff(self):
        dsp = ZAC009.mock(bank04=BANK_MODE4)
        h3 = dsp.channel(3)
        plan = h3.set_polarity(True)
        self.assertIs(plan['dry_run'], True)
        self.assertIs(plan['written'], False)
        self.assertEqual(plan['status'], 'dry_run')
        self.assertEqual(plan['old_record_hex'], '0100580200000006')
        self.assertEqual(plan['new_record_hex'], '0101580200000006')
        self.assertEqual(plan['diff'], [{
            'offset': 0xF9, 'record': 31, 'record_offset': 1, 'old': '00', 'new': '01'}])
        self.assertEqual(plan['changed_bytes'], 1)
        self.assertEqual((plan['polarity_raw'], plan['inverted'], plan['polarity_label']),
                         (1, True, 'Reverse'))
        self.assertEqual(plan['classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(plan['verified_scope'], {'channel': 'H3', 'tested_raw_values': [0, 1]})
        self.assertIs(plan['other_values_verified'], False)
        self.assertIs(plan['other_outputs_verified'], False)
        self.assertIs(plan['persistence_verified'], False)
        self.assertIs(plan['persisted_verified'], False)
        self.assertEqual(h3.get_polarity()['raw'], 0)
        self.assertEqual(h3.read()['record_hex']['r31'], '0100580200000006')

        reverse = ZAC009.mock(bank04=CRAFTED_BANK).channel(8).set_polarity(False)
        self.assertEqual(reverse['diff'], [{
            'offset': 0xF9, 'record': 31, 'record_offset': 1, 'old': '01', 'new': '00'}])
        self.assertEqual(reverse['polarity_label'], 'Normal')

    def test_set_polarity_requires_bool(self):
        h3 = ZAC009.mock(bank04=BANK_MODE4).channel(3)
        for bad in (1, 0, 'true', None, [], 1.0):
            with self.subTest(value=bad), self.assertRaises(ValidationError):
                h3.set_polarity(bad)


class EvidenceTests(unittest.TestCase):
    def test_evidence_vocabulary_and_field_matrix(self):
        self.assertEqual(EVIDENCE_LEVELS,
                         ('VERIFIED_STATIC', 'VERIFIED_RUNTIME', 'INFERRED', 'UNKNOWN'))
        for field, (level, basis) in FIELD_EVIDENCE.items():
            with self.subTest(field=field):
                self.assertIn(level, EVIDENCE_LEVELS)
                self.assertTrue(basis)
                self.assertEqual(evidence_of(field),
                                 {'field': field, 'level': level, 'basis': basis})
        with self.assertRaises(ValidationError):
            evidence_of('nope')
        for field, expected in (('output.enable', VERIFIED_RUNTIME),
                                ('output.gain', VERIFIED_RUNTIME),
                                ('master_volume', VERIFIED_RUNTIME),
                                ('crossover.hpf_freq', VERIFIED_RUNTIME),
                                ('crossover.lpf_freq', VERIFIED_RUNTIME),
                                ('routing.lanes', VERIFIED_RUNTIME),
                                ('crossover.hpf_filter_code', INFERRED),
                                ('output.time_alignment', VERIFIED_RUNTIME),
                                ('output.time_alignment.encoding', INFERRED),
                                ('output.time_alignment.max_delay', UNKNOWN),
                                ('output.time_alignment.persistence', UNKNOWN),
                                ('source.g0_flags', VERIFIED_STATIC),
                                ('globals.g1_gate', VERIFIED_STATIC),
                                ('output.polarity', VERIFIED_RUNTIME),
                                ('source.g0_0', UNKNOWN),
                                ('globals.g2', UNKNOWN)):
            with self.subTest(field=field):
                self.assertEqual(FIELD_EVIDENCE[field][0], expected)

    def test_legacy_metadata_confidence_unchanged(self):
        import zac009_sdk.metadata as legacy_meta
        legacy = legacy_meta.ParameterMap()
        self.assertEqual(legacy.meta('r31.enable').confidence, 'unverified-peer')
        self.assertEqual(legacy.meta('r31.level').confidence, 'unverified-peer')
        self.assertEqual(legacy.meta('G1.level').confidence, 'unverified-peer')
        self.assertEqual(legacy.meta('eq.q').confidence, 'unverified-data')
        self.assertEqual(legacy.meta('G0.mode').confidence, 'verified-static')


class DryRunTests(unittest.TestCase):
    def setUp(self):
        self.device = MockDsp(bank04=CRAFTED_BANK)
        self.transport = MockTransport(self.device)
        self.spy = RaiseOnWrite(self.transport)
        self.dsp = ZAC009(self.spy, address=1, experimental=True, risk_acknowledged=True)
        self.ch = self.dsp.channel(8)

    def test_all_setters_default_to_dry_run_without_touching_write_record(self):
        plans = [
            self.ch.set_enabled(False),
            self.ch.set_polarity(False),
            self.ch.set_gain(-6.0),
            self.ch.set_time_alignment(raw=10),
            self.ch.set_crossover(hpf_hz=1000),
            self.ch.set_crossover(lpf_hz=100),
            self.ch.set_routing([0, 2]),
            self.ch.set_eq(19, gain_db=-3.0),
            self.ch.set_eq(19, freq_hz=2500),
            self.ch.set_eq(19, bandwidth_oct=1.12),
        ]
        for plan in plans:
            self.assertIs(plan['dry_run'], True)
            self.assertIs(plan['written'], False)
            self.assertEqual(plan['status'], 'dry_run')
            self.assertIs(plan['persisted_verified'], False)
            self.assertEqual(plan['channel'], 'H8')
            self.assertEqual(plan['block'], 7)
            self.assertEqual(plan['changed_bytes'], len(plan['diff']))
            self.assertTrue(all(d['record'] == plan['record'] for d in plan['diff']))
        self.assertEqual(self.spy.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), CRAFTED_BANK)

    def test_dry_run_diffs_and_unknown_bytes_are_exact(self):
        plan = self.ch.set_gain(-6.0)
        self.assertEqual((plan['record'], plan['gain_raw'], plan['gain_db']), (31, 540, -6.0))
        self.assertEqual(plan['diff'], [{'offset': 0xFA, 'record': 31, 'record_offset': 2,
                                         'old': '58', 'new': '1c'}])
        self.assertEqual(plan['new_record_hex'], '01011c0234120106')

        plan = self.ch.set_enabled(False)
        self.assertEqual(plan['diff'], [{'offset': 0xF8, 'record': 31, 'record_offset': 0,
                                         'old': '01', 'new': '00'}])

        plan = self.ch.set_crossover(hpf_hz=1000)
        self.assertEqual(plan['diff'], [
            {'offset': 0x100, 'record': 32, 'record_offset': 0, 'old': '3c', 'new': 'e8'},
            {'offset': 0x101, 'record': 32, 'record_offset': 1, 'old': '00', 'new': '03'}])
        self.assertEqual(plan['new_record_hex'], 'e8030205803e0107')
        self.assertEqual(plan['hpf_hz'], 1000)

        plan = self.ch.set_routing([0, 2])
        self.assertEqual(plan['new_record_hex'], '6400640000000000')
        self.assertEqual(plan['active_lanes'], [0, 2])
        self.assertEqual(plan['changed_bytes'], 6)

        plan = self.ch.set_eq(19, gain_db=-3.0)
        self.assertEqual(plan['record'], 19)
        self.assertEqual(plan['new_record_hex'], '40063a0270005aa5')
        self.assertEqual(plan['patched_fields'], ['gain'])
        self.assertEqual(self.spy.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), CRAFTED_BANK)

    def test_set_eq_basis_matches_the_patched_fields(self):
        freq = self.ch.set_eq(19, freq_hz=2500)
        self.assertEqual(freq['patched_fields'], ['freq'])
        self.assertTrue(freq['basis'].startswith('freq: '))
        self.assertIn(FIELD_EVIDENCE['eq.freq'][1], freq['basis'])
        self.assertNotIn(FIELD_EVIDENCE['eq.gain'][1], freq['basis'])

        bw = self.ch.set_eq(19, bandwidth_oct=1.12)
        self.assertEqual(bw['patched_fields'], ['q'])
        self.assertTrue(bw['basis'].startswith('q: '))
        self.assertIn(FIELD_EVIDENCE['eq.bandwidth'][1], bw['basis'])

        both = self.ch.set_eq(19, freq_hz=2500, gain_db=-3.0)
        self.assertEqual(both['patched_fields'], ['freq', 'gain'])
        self.assertIn('freq: ' + FIELD_EVIDENCE['eq.freq'][1], both['basis'])
        self.assertIn('gain: ' + FIELD_EVIDENCE['eq.gain'][1], both['basis'])
        self.assertNotIn(FIELD_EVIDENCE['eq.bandwidth'][1], both['basis'])

    def test_dry_run_works_with_closed_write_gates(self):
        dsp = ZAC009.mock(bank04=CRAFTED_BANK)
        plan = dsp.channel(8).set_gain(-6.0)
        self.assertEqual(plan['status'], 'dry_run')
        self.assertEqual(plan['new_record_hex'], '01011c0234120106')


class WriteGateTests(unittest.TestCase):
    def setUp(self):
        self.device = MockDsp(bank04=CRAFTED_BANK)
        self.spy = SpyTransport(MockTransport(self.device))
        self.closed = ZAC009(self.spy, address=1)
        self.ch = self.closed.channel(8)

    def test_real_write_requires_confirm_true(self):
        with self.assertRaises(SafetyViolation):
            self.ch.set_gain(-6.0, dry_run=False, confirm=False)
        with self.assertRaises(SafetyViolation):
            self.ch.set_gain(-6.0, dry_run=False)
        with self.assertRaises(SafetyViolation):
            self.ch.set_polarity(False, dry_run=False, confirm=False)
        with self.assertRaises(SafetyViolation):
            self.ch.set_polarity(False, dry_run=False)
        self.assertEqual(self.spy.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), CRAFTED_BANK)

    def test_closed_experimental_gates_raise_before_write(self):
        with self.assertRaises(ExperimentalGateError):
            self.ch.set_gain(-6.0, dry_run=False, confirm=True)
        with self.assertRaises(ExperimentalGateError):
            self.ch.set_polarity(False, dry_run=False, confirm=True)
        self.assertEqual(self.spy.write_calls, [])
        self.assertEqual(bytes(self.device.bank04), CRAFTED_BANK)

    def test_argument_validation_before_any_write(self):
        for args in ((-12.1,), (0.1,), (13,), (-13,), ('x',), (True,), (float('inf'),),
                     (float('nan'),)):
            with self.subTest(gain=args), self.assertRaises(ValidationError):
                self.ch.set_gain(*args)
        self.assertEqual(gain_db_to_raw(-12.0), 480)
        self.assertEqual(gain_db_to_raw(0.0), 600)
        self.assertEqual(raw_to_gain_db(600), 0.0)
        self.assertEqual(raw_to_gain_db(570), -3.0)
        self.assertEqual(raw_to_gain_db(480), -12.0)
        for bad in (1, 0, 'on'):
            with self.subTest(enabled=bad), self.assertRaises(ValidationError):
                self.ch.set_enabled(bad)
        for bad in (1, 0, 'reverse'):
            with self.subTest(polarity=bad), self.assertRaises(ValidationError):
                self.ch.set_polarity(bad)
        with self.assertRaises(ValidationError):
            self.ch.set_crossover()
        for kwargs in ({'hpf_hz': 0}, {'lpf_hz': 20001}, {'hpf_hz': 60.5},
                       {'lpf_hz': True}):
            with self.subTest(kwargs=kwargs), self.assertRaises(ValidationError):
                self.ch.set_crossover(**kwargs)
        with self.assertRaises(ValidationError):
            self.ch.set_eq(19)
        with self.assertRaises(ValidationError):
            self.ch.set_eq(31, gain_db=-3.0)
        for kwargs in ({'gain_db': 100}, {'bandwidth_oct': 0}, {'bandwidth_oct': 50},
                       {'freq_hz': 0}):
            with self.subTest(kwargs=kwargs), self.assertRaises(ValidationError):
                self.ch.set_eq(19, **kwargs)
        self.assertEqual(eq_gain_db_to_raw(0.0), 600)
        self.assertEqual(eq_gain_db_to_raw(-3.0), 570)
        self.assertEqual(bandwidth_oct_to_raw(1.17), 112)
        self.assertEqual(bandwidth_oct_to_raw(2.29), 224)
        self.assertEqual(bandwidth_oct_to_raw(1.12), 107)
        self.assertEqual(bandwidth_oct_to_raw(0.33), 28)
        self.assertEqual(self.spy.write_calls, [])


class RmwWriteTests(unittest.TestCase):
    def setUp(self):
        self.device = MockDsp(bank04=CRAFTED_BANK)
        self.spy = SpyTransport(MockTransport(self.device))
        self.dsp = ZAC009(self.spy, address=1, experimental=True, risk_acknowledged=True,
                          mock_device=self.device)
        self.ch = self.dsp.channel(8)

    def block7(self):
        return bytes(self.device.bank04)[BLOCK7:BLOCK7 + 296]

    def assert_unknown_bytes_intact(self, block):
        self.assertEqual(block[248:256], bytes([0x01, 0x01, 0x1C, 0x02, 0x34, 0x12, 0x01, 0x06]))
        self.assertEqual(block[0x110:0x118], FIXED_R34)
        self.assertEqual(block[0x118:0x120], FIXED_R35)
        self.assertEqual(block[0x120:0x128], FIXED_R36)
        self.assertEqual(block[19 * 8 + 6:19 * 8 + 8], FIXED_PAD19)

    def test_set_gain_real_write_verified_and_unknown_bytes_preserved(self):
        res = self.ch.set_gain(-6.0, dry_run=False, confirm=True)
        self.assertIs(res['written'], True)
        self.assertIs(res['dry_run'], False)
        self.assertEqual(res['status'], 'verified')
        self.assertEqual((res['gain_raw'], res['gain_db']), (540, -6.0))
        self.assertIs(res['persisted_verified'], False)
        self.assertIn('EEPROM', res['persistence_note'])
        self.assertEqual(res['readback_record_hex'], '01011c0234120106')
        self.assertEqual(res['diff'], [{'offset': 0xFA, 'old': '58', 'new': '1c',
                                        'record': 31, 'record_offset': 2}])
        self.assertIs(res['diff_within_expected_record'], True)
        self.assertEqual(res['block_sha256_before'],
                         hashlib.sha256(CRAFTED_BANK[BLOCK7:BLOCK7 + 296]).hexdigest())
        self.assertEqual(res['block_sha256_after'],
                         hashlib.sha256(self.block7()).hexdigest())
        self.assertEqual(len(self.spy.write_calls), 1)
        self.assertEqual(self.spy.write_calls[0][:3], (4, 7, 31))
        blk = self.block7()
        self.assertEqual(blk[256:264], bytes.fromhex('3c000205803e0107'))  # r32 untouched
        self.assert_unknown_bytes_intact(blk)
        self.assertEqual(bytes(self.device.bank04)[:BLOCK7], CRAFTED_BANK[:BLOCK7])
        self.assertEqual(bytes(self.device.bank04)[BLOCK7 + 296:], CRAFTED_BANK[BLOCK7 + 296:])

    def test_set_polarity_real_write_preserves_other_bytes(self):
        before = self.block7()
        res = self.ch.set_polarity(False, dry_run=False, confirm=True)
        after = self.block7()
        self.assertIs(res['written'], True)
        self.assertEqual(res['status'], 'verified')
        self.assertEqual(res['readback_record_hex'], '0100580234120106')
        self.assertEqual((res['polarity_raw'], res['inverted'], res['polarity_label']),
                         (0, False, 'Normal'))
        self.assertEqual(res['classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(res['verified_scope'], {'channel': 'H3', 'tested_raw_values': [0, 1]})
        self.assertEqual(res['diff'], [{
            'offset': 0xF9, 'record': 31, 'record_offset': 1, 'old': '01', 'new': '00'}])
        self.assertEqual([i for i in range(296) if before[i] != after[i]], [249])
        self.assertEqual(after[0xF8:0x100], bytes.fromhex('0100580234120106'))
        self.assertEqual(after[0x110:0x118], FIXED_R34)
        self.assertEqual(after[0x118:0x120], FIXED_R35)
        self.assertEqual(after[0x120:0x128], FIXED_R36)
        self.assertEqual(after[19 * 8 + 6:19 * 8 + 8], FIXED_PAD19)
        self.assertEqual(len(self.spy.write_calls), 1)
        self.assertEqual(self.spy.write_calls[0][:3], (4, 7, 31))
        self.assertEqual(self.ch.get_polarity()['raw'], 0)
        self.assertEqual(bytes(self.device.bank04)[:BLOCK7], CRAFTED_BANK[:BLOCK7])
        self.assertEqual(bytes(self.device.bank04)[BLOCK7 + 296:], CRAFTED_BANK[BLOCK7 + 296:])

        back = self.ch.set_polarity(True, dry_run=False, confirm=True)
        self.assertEqual(back['readback_record_hex'], '0101580234120106')
        self.assertEqual(back['diff'], [{
            'offset': 0xF9, 'record': 31, 'record_offset': 1, 'old': '00', 'new': '01'}])
        self.assertEqual(self.block7()[0xF8:0x100], bytes.fromhex('0101580234120106'))
        self.assertIs(self.ch.get_polarity()['inverted'], True)

    def test_set_time_alignment_real_write_preserves_other_bytes(self):
        before = self.block7()
        res = self.ch.set_time_alignment(raw=10, dry_run=False, confirm=True)
        after = self.block7()
        self.assertIs(res['written'], True)
        self.assertEqual(res['status'], 'verified')
        self.assertEqual(res['readback_record_hex'], '010158020a000106')
        self.assertEqual(res['time_raw'], 10)
        self.assertAlmostEqual(res['delay_ms'], 10 / 48.0)
        self.assertEqual(res['classification'], 'VERIFIED_RUNTIME')
        self.assertEqual(res['encoding_classification'], 'INFERRED')
        self.assertIs(res['safe_verified_value'], True)
        self.assertEqual(res['verified_safe_raw_values'], [0, 5, 10, 20])
        self.assertIs(res['sample_rate_verified'], False)
        self.assertIs(res['max_supported_verified'], False)
        self.assertIs(res['persistence_verified'], False)
        self.assertIs(res['persisted_verified'], False)
        with self.assertRaises(ValidationError):
            self.ch.set_time_alignment(raw=24, dry_run=False, confirm=True)
        self.assertEqual(len(self.spy.write_calls), 1)
        self.assertEqual(res['diff'], [
            {'offset': 0xFC, 'record': 31, 'record_offset': 4, 'old': '34', 'new': '0a'},
            {'offset': 0xFD, 'record': 31, 'record_offset': 5, 'old': '12', 'new': '00'},
        ])
        self.assertEqual([i for i in range(296) if before[i] != after[i]], [252, 253])
        self.assertEqual(after[0x110:0x118], FIXED_R34)
        self.assertEqual(after[0x118:0x120], FIXED_R35)
        self.assertEqual(after[0x120:0x128], FIXED_R36)
        self.assertEqual(after[19 * 8 + 6:19 * 8 + 8], FIXED_PAD19)
        self.assertEqual(len(self.spy.write_calls), 1)
        self.assertEqual(self.spy.write_calls[0][:3], (4, 7, 31))
        self.assertEqual(bytes(self.device.bank04)[:BLOCK7], CRAFTED_BANK[:BLOCK7])
        self.assertEqual(bytes(self.device.bank04)[BLOCK7 + 296:], CRAFTED_BANK[BLOCK7 + 296:])

    def test_set_enabled_real_write_toggles_only_r31_byte0(self):
        res = self.ch.set_enabled(False, dry_run=False, confirm=True)
        self.assertEqual(res['readback_record_hex'], '0001580234120106')
        self.assertEqual(res['diff'], [{'offset': 0xF8, 'old': '01', 'new': '00',
                                        'record': 31, 'record_offset': 0}])
        res = self.ch.set_enabled(True, dry_run=False, confirm=True)
        self.assertEqual(res['readback_record_hex'], '0101580234120106')
        self.assertEqual(res['diff'], [{'offset': 0xF8, 'old': '00', 'new': '01',
                                        'record': 31, 'record_offset': 0}])
        self.assertEqual(len(self.spy.write_calls), 2)

    def test_set_crossover_real_write_preserves_filter_codes(self):
        res = self.ch.set_crossover(hpf_hz=1000, dry_run=False, confirm=True)
        self.assertEqual(res['readback_record_hex'], 'e8030205803e0107')
        self.assertEqual(res['diff'], [
            {'offset': 0x100, 'old': '3c', 'new': 'e8', 'record': 32, 'record_offset': 0},
            {'offset': 0x101, 'old': '00', 'new': '03', 'record': 32, 'record_offset': 1}])
        self.assertEqual(res['diff'], res['record_diff'])
        self.assertEqual(self.block7()[256:264], bytes.fromhex('e8030205803e0107'))

    def test_set_routing_real_write_only_00_or_64(self):
        res = self.ch.set_routing([0, 2], dry_run=False, confirm=True)
        self.assertEqual(res['readback_record_hex'], '6400640000000000')
        self.assertEqual(res['active_lanes'], [0, 2])
        self.assertEqual(res['lanes'], [0x64, 0, 0x64, 0, 0, 0, 0, 0])
        self.assertEqual(res['changed_bytes'], 6)
        res = self.ch.set_routing([], dry_run=False, confirm=True)
        self.assertEqual(res['readback_record_hex'], '0000000000000000')
        self.assertEqual(res['readback_record_hex'], '00' * 8)

    def test_set_eq_real_write_preserves_pad_and_untouched_words(self):
        res = self.ch.set_eq(19, gain_db=-3.0, dry_run=False, confirm=True)
        self.assertEqual(res['readback_record_hex'], '40063a0270005aa5')
        self.assertEqual(res['changed_bytes'], 1)
        self.assertEqual(res['diff'], [{'offset': 19 * 8 + 2, 'old': '58', 'new': '3a',
                                        'record': 19, 'record_offset': 2}])
        self.assertEqual(res['readback_record_hex'][-4:], '5aa5')
        res = self.ch.set_eq(19, freq_hz=2500, bandwidth_oct=1.12, dry_run=False,
                             confirm=True)
        self.assertEqual(res['readback_record_hex'], 'c4093a026b005aa5')
        self.assertEqual(self.block7()[19 * 8:19 * 8 + 8].hex(), 'c4093a026b005aa5')

    def test_full_sequence_then_reads_reflect_state(self):
        self.ch.set_gain(-6.0, dry_run=False, confirm=True)
        self.ch.set_enabled(False, dry_run=False, confirm=True)
        self.ch.set_enabled(True, dry_run=False, confirm=True)
        self.ch.set_crossover(hpf_hz=1000, dry_run=False, confirm=True)
        self.ch.set_routing([0, 2], dry_run=False, confirm=True)
        self.ch.set_eq(19, gain_db=-3.0, dry_run=False, confirm=True)
        self.ch.set_eq(19, freq_hz=2500, bandwidth_oct=1.12, dry_run=False, confirm=True)
        blk = self.block7()
        self.assertEqual(blk[248:256], bytes([0x01, 0x01, 0x1C, 0x02, 0x34, 0x12, 0x01, 0x06]))
        self.assertEqual(blk[256:264], bytes.fromhex('e8030205803e0107'))
        self.assertEqual(blk[264:272], bytes.fromhex('6400640000000000'))
        self.assertEqual(blk[19 * 8:19 * 8 + 8].hex(), 'c4093a026b005aa5')
        self.assert_unknown_bytes_intact(blk)

        g = self.ch.get_gain()
        self.assertEqual((g['raw'], g['gain_db']), (540, -6.0))
        self.assertIs(g['in_verified_window'], True)
        self.assertIs(self.ch.get_enabled()['enabled'], True)
        self.assertEqual(self.ch.get_crossover()['hpf_freq']['raw'], 1000)
        self.assertEqual(self.ch.get_crossover()['hpf_filter_code']['raw'], 0x05)
        self.assertEqual(self.ch.get_routing()['active_lanes'], [0, 2])
        eq_read = self.ch.get_eq(19)
        self.assertEqual((eq_read['freq']['raw'], eq_read['gain']['raw']), (2500, 570))
        self.assertEqual(eq_read['reserved_hex'], '5aa5')

    def test_context_manager_closes_facade(self):
        with ZAC009.mock(bank04=CRAFTED_BANK) as d:
            self.assertEqual(d.version, 'MLPH-EV1.03')
        self.assertIs(d._closed, True)


class RollbackRegressionTests(unittest.TestCase):
    """Regression for SafetyLayer._rollback_one_record multi-record-in-one-block."""

    def baseline_device(self):
        return MockDsp(bank04=BANK_MODE4, bank03=BANK03)

    def make_layer(self, transport):
        return SafetyLayer(transport, experimental=True, risk_acknowledged=True)

    def test_rollback_restores_three_records_in_the_same_block(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = self.make_layer(transport)
        backup = layer.backup()
        base = 7 * 296
        device.bank04[base + 31 * 8] = 0x00
        device.bank04[base + 33 * 8:base + 33 * 8 + 8] = bytes.fromhex('6400640000000000')
        device.bank04[base + 36 * 8 + 7] = 0xFF
        self.assertNotEqual(bytes(device.bank04), BANK_MODE4)
        transport.reset_session()
        layer = self.make_layer(transport)
        self.assertTrue(verify_backup_integrity(backup))
        self.assertIs(layer.verify_diff_zero(backup), False)

        result = layer.rollback(backup)
        self.assertEqual(result['status'], 'restored')
        self.assertIs(result['diff_zero'], True)
        self.assertEqual(len(result['writes']), 3)
        self.assertEqual([(w['block'], w['record']) for w in result['writes']],
                         [(7, 31), (7, 33), (7, 36)])
        self.assertEqual(bytes(device.bank04), BANK_MODE4)
        self.assertIs(result['persisted_verified'], False)
        self.assertIn('asynchronous', result['persistence_note'])
        self.assertIs(layer.verify_diff_zero(backup), True)

    def test_strict_whole_block_check_remains_when_expected_block_is_unset(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = self.make_layer(transport)
        backup = layer.backup()
        base = 7 * 296
        device.bank04[base + 31 * 8] = 0x00
        device.bank04[base + 33 * 8:base + 33 * 8 + 8] = bytes.fromhex('6400640000000000')
        transport.reset_session()
        layer = self.make_layer(transport)
        layer.read_version()
        # Default (expected_block=None) keeps the strict whole-block comparison
        # used by write_record's unexpected-diff path: another differing record
        # in the same block makes the check fail even though r31 was restored.
        ok, info = layer._rollback_one_record(backup, 7, 31)
        self.assertFalse(ok)
        self.assertIn('rollback readback still differs', info)
        self.assertEqual(device.bank04[base + 31 * 8], BANK_MODE4[base + 31 * 8])

    def test_scoped_rollback_restores_selected_block_then_remaining_block(self):
        device = self.baseline_device()
        transport = MockTransport(device)
        layer = self.make_layer(transport)
        backup = layer.backup()
        base = 7 * 296
        device.bank04[0] ^= 0x01
        device.bank04[base + 31 * 8] = 0x00
        device.bank04[base + 33 * 8:base + 33 * 8 + 8] = bytes.fromhex('6400640000000000')
        device.bank04[base + 36 * 8 + 7] = 0xFF
        transport.reset_session()
        layer = self.make_layer(transport)

        scoped = layer.rollback(backup, blocks=[7])
        self.assertEqual(scoped['status'], 'restored')
        self.assertEqual(scoped['blocks'], [7])
        self.assertEqual(len(scoped['writes']), 3)
        self.assertEqual([(w['block'], w['record']) for w in scoped['writes']],
                         [(7, 31), (7, 33), (7, 36)])
        self.assertIs(scoped['diff_zero'], True)
        self.assertEqual(bytes(device.bank04)[base:base + 296], BANK_MODE4[base:base + 296])
        self.assertEqual(device.bank04[0], BANK_MODE4[0] ^ 0x01)

        rest = layer.rollback(backup)
        self.assertEqual(rest['status'], 'restored')
        self.assertEqual([(w['block'], w['record']) for w in rest['writes']], [(0, 0)])
        self.assertEqual(bytes(device.bank04), BANK_MODE4)


if __name__ == '__main__':
    unittest.main()
