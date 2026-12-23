import unittest

from zac009_sdk import (ExperimentalGateError, G0Control, G1Control, G2Control, ValidationError,
                        cm_to_ms, decode_g0, decode_g1, decode_g2, decode_globals, decode_ms,
                        decode_time, encode_raw, encode_time, ms_to_cm, patch_g0, patch_g1,
                        patch_g2, clamp_ui_raw_candidate, UI_MAX_RAW, MAX_UI_MS)
from zac009_sdk.time_alignment import patch_r31_time

R31_BASELINE = bytes.fromhex('0100580200000006')
G0 = bytes.fromhex('04 00 01 00 00 00 00 00')
G1 = bytes.fromhex('3c 00 19 00 00 32 01 00')
G2 = bytes.fromhex('06 0c 0f 12 16 17 00 00')


class TimeAlignmentTests(unittest.TestCase):
    def test_decode_boundaries(self):
        for raw, ms in ((0, 0.0), (10, 1.0), (20, 2.0), (98, 9.8), (99, 9.9),
                        (100, 10.0), (101, 11.0), (190, 100.0), (420, 330.0),
                        (960, 870.0), (65535, 65445.0)):
            with self.subTest(raw=raw):
                self.assertEqual(decode_ms(raw), ms)
        self.assertEqual(decode_ms(99), 9.9)
        self.assertEqual(decode_ms(100), 10.0)
        self.assertEqual(decode_ms(101), 11.0)
        self.assertEqual(decode_ms(420), 330.0)
        self.assertEqual(UI_MAX_RAW, 960)
        self.assertEqual(MAX_UI_MS, 870.0)
        self.assertEqual(clamp_ui_raw_candidate(0), 0)
        self.assertEqual(clamp_ui_raw_candidate(960), 960)
        self.assertEqual(clamp_ui_raw_candidate(961), 960)
        self.assertEqual(clamp_ui_raw_candidate(420), 420)
        self.assertEqual(clamp_ui_raw_candidate(-1), 0)
        with self.assertRaises(ValidationError):
            clamp_ui_raw_candidate(True)
        with self.assertRaises(ValidationError):
            decode_ms(-1)
        with self.assertRaises(ValidationError):
            decode_ms(65536)
        with self.assertRaises(ValidationError):
            decode_ms(True)

    def test_encode_inverse(self):
        for ms, raw in ((0.0, 0), (0.1, 1), (1.0, 10), (2.0, 20), (9.9, 99),
                        (10.0, 100), (100.0, 190), (330.0, 420), (870.0, 960)):
            with self.subTest(ms=ms):
                self.assertEqual(encode_raw(ms), raw)
                self.assertEqual(decode_ms(encode_raw(ms)), ms)
        for bad in (-0.1, float('nan'), float('inf'), '1'):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                encode_raw(bad)
        value = decode_time(10)
        self.assertEqual(value.raw, 10)
        self.assertEqual(value.physical, 1.0)
        self.assertEqual(value.display, '1.0 ms')
        self.assertEqual(value.confidence, 'unverified-peer')
        self.assertEqual(encode_time(1.0).raw, 10)

    def test_distance_conversion_hypothesis(self):
        self.assertEqual(ms_to_cm(1.0), 34.3)
        self.assertEqual(cm_to_ms(34.3), 1.0)
        self.assertEqual(cm_to_ms(ms_to_cm(2.0)), 2.0)
        for bad in (-1, '1'):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                ms_to_cm(bad)
            with self.assertRaises(ValidationError):
                cm_to_ms(bad)

    def test_patch_r31_time_preserves_other_bytes(self):
        self.assertEqual(patch_r31_time(R31_BASELINE, 0), R31_BASELINE)
        self.assertEqual(patch_r31_time(R31_BASELINE, 10).hex(), '010058020a000006')
        self.assertEqual(patch_r31_time(R31_BASELINE, 20).hex(), '0100580214000006')
        # No auto-clamp in the raw patch helper (UI clamp 960 is candidate only).
        self.assertEqual(patch_r31_time(R31_BASELINE, 960).hex(), '01005802c0030006')
        self.assertEqual(patch_r31_time(R31_BASELINE, 1000).hex(), '01005802e8030006')
        with self.assertRaises(ValidationError):
            patch_r31_time(R31_BASELINE, -1)
        with self.assertRaises(ValidationError):
            patch_r31_time(b'1234567', 10)


class GlobalsTests(unittest.TestCase):
    def test_decode_defaults(self):
        g0 = decode_g0(G0)
        self.assertEqual(g0.mode.raw, 4)
        self.assertEqual(g0.mode.display, '4')
        self.assertEqual(g0.mode.confidence, 'verified-static')
        self.assertEqual(g0.flags.raw, 1)
        self.assertEqual(g0.flags.confidence, 'verified-static')
        self.assertEqual(g0.field3.raw, 0)
        self.assertEqual(g0.field3.confidence, 'unverified-data')
        self.assertEqual(g0.reserved4_7, b'\0\0\0\0')

        g1 = decode_g1(G1)
        self.assertEqual(g1.level.raw, 60)
        self.assertEqual(g1.level.physical, 60.0)
        self.assertEqual(g1.level.display, '60')
        self.assertEqual(g1.level.confidence, 'unverified-peer')
        self.assertEqual(g1.gate.raw, 1)
        self.assertEqual(g1.gate.confidence, 'verified-static')
        self.assertEqual(g1.unknown2.raw, 25)
        self.assertEqual(g1.unknown5.raw, 50)

        g2 = decode_g2(G2)
        self.assertEqual(g2.raw, G2)
        bundle = decode_globals(G0 + G1 + G2)
        self.assertEqual(bundle['G0'].mode.raw, 4)
        self.assertEqual(bundle['G1'].level.raw, 60)
        self.assertEqual(bundle['G2'].raw, G2)
        with self.assertRaises(ValidationError):
            decode_g0(b'1234567')
        with self.assertRaises(ValidationError):
            decode_globals(b'123')

    def test_patch_rmw(self):
        self.assertEqual(patch_g0(G0, 'mode', 4), G0)
        self.assertEqual(patch_g0(G0, 'mode', 2).hex(), '0200010000000000')
        self.assertEqual(patch_g0(G0, 'flags', 3).hex(), '0400030000000000')
        self.assertEqual(patch_g0(G0, 'field3', 7).hex(), '0400010700000000')
        self.assertEqual(patch_g1(G1, 'level', 60), G1)
        self.assertEqual(patch_g1(G1, 'level', 66).hex(), '4200190000320100')
        self.assertEqual(patch_g1(G1, 'gate', 0).hex(), '3c00190000320000')
        self.assertEqual(patch_g2(G2, G2), G2)
        self.assertEqual(patch_g2(G2, b'\xff' * 8), b'\xff' * 8)
        for fn, args in ((patch_g0, (G0, 'mode', 6)), (patch_g0, (G0, 'mode', -1)),
                         (patch_g0, (G0, 'flags', 256)), (patch_g1, (G1, 'level', 67)),
                         (patch_g1, (G1, 'level', -1)), (patch_g1, (G1, 'gate', 2)),
                         (patch_g2, (G2, b'123'))):
            with self.subTest(fn=fn.__name__, args=args), self.assertRaises(ValidationError):
                fn(*args)

    def test_controls_gate(self):
        with self.assertRaises(ExperimentalGateError):
            G0Control(G0).set('mode', 2)
        mode_ctrl = G0Control(G0, experimental=True)
        self.assertEqual(mode_ctrl.set('mode', 2).hex(), '0200010000000000')
        level_ctrl = G1Control(G1, experimental=True, risk_acknowledged=True)
        self.assertEqual(level_ctrl.set('level', 66).hex(), '4200190000320100')
        with self.assertRaises(ExperimentalGateError):
            G1Control(G1, experimental=True, risk_acknowledged=False).set('level', 66)
        gate_ctrl = G1Control(G1, experimental=True)
        self.assertEqual(gate_ctrl.set('gate', 0).hex(), '3c00190000320000')
        with self.assertRaises(ExperimentalGateError):
            G2Control(G2, experimental=True, risk_acknowledged=False).set_raw(G2)
        self.assertEqual(G2Control(G2, experimental=True, risk_acknowledged=True)
                         .set_raw(b'\x01' * 8), b'\x01' * 8)


if __name__ == '__main__':
    unittest.main()
