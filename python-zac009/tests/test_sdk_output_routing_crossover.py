import unittest
from pathlib import Path

from zac009_sdk import (CrossoverControl, ExperimentalGateError, OutputControl,
                        RoutingMatrix, TYPE_CANDIDATES, ValidationError, decode_output,
                        decode_r32, decode_r33, patch_r31, patch_r32, patch_r33,
                        route_pattern)
from zac009_sdk.output import R31_OFFSET
from zac009_sdk.routing import R33_OFFSET

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
BLOCK7 = BANK_MODE4[7 * 296:8 * 296]


class OutputTests(unittest.TestCase):
    def test_decode_r31_baseline(self):
        state = decode_output(BLOCK7)
        self.assertEqual(state.record.hex(), '0100580200000006')
        self.assertEqual(state.enable.raw, 1)
        self.assertEqual(state.enable.display, 'on')
        self.assertEqual(state.enable.confidence, 'unverified-data')
        self.assertEqual(state.level.raw, 600)
        self.assertEqual(state.level.physical, 60.0)
        self.assertEqual(state.level.display, '60.0')
        self.assertEqual(state.level.gain_db_hypothesis, 0.0)
        self.assertEqual(state.level.gain_display_hypothesis, '0.0 dB')
        self.assertEqual(state.level.confidence, 'unverified-peer')
        self.assertEqual(state.time.raw, 0)
        self.assertEqual(state.time.physical, 0.0)
        self.assertEqual(state.flag6.raw, 0)
        self.assertEqual(state.flag6.confidence, 'unverified-data')
        self.assertEqual(state.ver7.raw, 6)
        self.assertEqual(decode_output(BLOCK7[R31_OFFSET:R31_OFFSET + 8]).record, state.record)

    def test_patch_r31_exact_known_frames(self):
        old = BLOCK7[R31_OFFSET:R31_OFFSET + 8]
        expected = {
            570: '01003a0200000006',
            540: '01001c0200000006',
            480: '0100e00100000006',
        }
        for raw, hex_value in expected.items():
            with self.subTest(raw=raw):
                new = patch_r31(old, 'level', raw)
                self.assertEqual(new.hex(), hex_value)
                self.assertEqual(patch_r31(old, 'level', 600), old)
        self.assertEqual(patch_r31(old, 'enable', 1), old)
        self.assertEqual(patch_r31(old, 'enable', 0).hex(), '0000580200000006')
        self.assertEqual(patch_r31(old, 'time', 10).hex(), '010058020a000006')
        self.assertEqual(patch_r31(old, 'flag6', 1).hex(), '0100580200000106')
        with self.assertRaises(ValidationError):
            patch_r31(old, 'enable', 2)
        with self.assertRaises(ValidationError):
            patch_r31(old, 'level', 70000)
        with self.assertRaises(ValidationError):
            patch_r31(b'1234567', 'level', 600)

    def test_output_control_gate(self):
        control = OutputControl(BLOCK7)
        with self.assertRaises(ExperimentalGateError):
            control.set_level(570)
        with self.assertRaises(ExperimentalGateError):
            control.set_level(570, experimental=True)
        gated = OutputControl(BLOCK7, experimental=True, risk_acknowledged=True)
        new_block = gated.set_level(570)
        self.assertEqual(len(new_block), 296)
        diffs = [i for i, (a, b) in enumerate(zip(BLOCK7, new_block)) if a != b]
        self.assertEqual(diffs, [R31_OFFSET + 2])
        self.assertEqual(new_block[R31_OFFSET:R31_OFFSET + 8].hex(), '01003a0200000006')
        self.assertEqual(gated.set_level(600), BLOCK7)
        self.assertEqual(gated.set_level_db_candidate(-12)[R31_OFFSET:R31_OFFSET + 8].hex(),
                         '0100e00100000006')


class RoutingTests(unittest.TestCase):
    def test_decode_matrix_and_patterns(self):
        matrix = RoutingMatrix(BANK_MODE4)
        self.assertEqual(len(matrix.rows()), 10)
        row = matrix.row(7)
        self.assertEqual(row.record.hex(), '6464646464646464')
        self.assertEqual([lane.raw for lane in row.lanes], [100] * 8)
        self.assertEqual([lane.physical for lane in row.lanes], [100.0] * 8)
        self.assertEqual(row.lanes[0].display, '100%')
        self.assertEqual(row.lanes[0].confidence, 'unverified-data')
        self.assertEqual(route_pattern('left').hex(), '6400640064006400')
        self.assertEqual(route_pattern('right').hex(), '0064006400640064')
        self.assertEqual(route_pattern('none').hex(), '0000000000000000')
        # mode04 block 9 has only lane 6 at 100 as observed in the real baseline.
        self.assertEqual(matrix.records[9].hex(), '0000000000640000')
        self.assertEqual(matrix.records[8].hex(), '6464646464646464')

    def test_patch_and_gate(self):
        old = bytes.fromhex('64' * 8)
        self.assertEqual(patch_r33(old, 0, 0x32).hex(), '3264646464646464')
        self.assertEqual(patch_r33(old, 7, 0).hex(), '6464646464646400')
        self.assertEqual(patch_r33(old, 0, 100), old)
        with self.assertRaises(ValidationError):
            patch_r33(old, 8, 1)
        with self.assertRaises(ValidationError):
            patch_r33(old, 0, 101)
        with self.assertRaises(ValidationError):
            patch_r33(old, 0, -1)
        matrix = RoutingMatrix(BANK_MODE4)
        with self.assertRaises(ExperimentalGateError):
            matrix.set_lane(7, 0, 50)
        with self.assertRaises(ExperimentalGateError):
            matrix.set_lane(7, 0, 50, experimental=True, risk_acknowledged=False)
        gated = RoutingMatrix(BANK_MODE4, experimental=True, risk_acknowledged=True)
        new_matrix = gated.set_lane(7, 0, 50)
        self.assertEqual(new_matrix.records[7].hex(), '3264646464646464')
        new_bank = new_matrix.apply_to_bank(BANK_MODE4)
        diffs = [i for i, (a, b) in enumerate(zip(BANK_MODE4, new_bank)) if a != b]
        self.assertEqual(diffs, [7 * 296 + R33_OFFSET])
        self.assertEqual(len(matrix.apply_to_bank(BANK_MODE4)), len(BANK_MODE4))
        self.assertEqual(decode_r33(bytes.fromhex('6400640064006400')).lanes[0].raw, 100)
        with self.assertRaises(ValidationError):
            RoutingMatrix(b'123')


class CrossoverTests(unittest.TestCase):
    def test_decode_baseline_and_candidates(self):
        state = decode_r32(BLOCK7)
        self.assertEqual(state.record.hex(), '3c000001803e0001')
        self.assertEqual(state.hpf_freq.raw, 60)
        self.assertEqual(state.hpf_type.raw, 0)
        self.assertEqual(state.hpf_slope.raw, 1)
        self.assertEqual(state.lpf_freq.raw, 16000)
        self.assertEqual(state.lpf_type.raw, 0)
        self.assertEqual(state.lpf_slope.raw, 1)
        self.assertEqual(state.hpf_type.physical, 'Linkwitz-Riley')
        self.assertEqual(state.hpf_type.confidence, 'unverified-peer')
        self.assertEqual(TYPE_CANDIDATES[2], 'Butterworth')
        # HPF 60 Hz is real H8 data: DCP clamp >=1000 is NOT applied to ZAC.
        self.assertEqual(decode_r32(BLOCK7[256:264]).hpf_freq.raw, 60)

    def test_patch_exact_and_validation(self):
        old = bytes.fromhex('3c000001803e0001')
        self.assertEqual(patch_r32(old, 'hpf_freq', 120).hex(), '78000001803e0001')
        self.assertEqual(patch_r32(old, 'lpf_freq', 8000).hex(), '3c000001401f0001')
        for field in ('hpf_freq', 'hpf_type', 'hpf_slope', 'lpf_freq', 'lpf_type', 'lpf_slope'):
            self.assertEqual(patch_r32(old, field, decode_r32(old).to_dict() and
                                       getattr(decode_r32(old), field).raw), old)
        for field, bad in (('hpf_freq', 0), ('hpf_freq', 20001), ('lpf_freq', 0),
                           ('hpf_type', 3), ('lpf_type', -1), ('hpf_slope', 7),
                           ('lpf_slope', 7)):
            with self.subTest(field=field, bad=bad), self.assertRaises(ValidationError):
                patch_r32(old, field, bad)
        with self.assertRaises(ValidationError):
            patch_r32(b'1234567', 'hpf_freq', 100)
        with self.assertRaises(ValidationError):
            patch_r32(old, 'unknown', 1)

    def test_crossover_gate(self):
        control = CrossoverControl(BLOCK7)
        with self.assertRaises(ExperimentalGateError):
            control.set_hpf_freq(120)
        with self.assertRaises(ExperimentalGateError):
            control.set_hpf_freq(120, experimental=True)
        gated = CrossoverControl(BLOCK7, experimental=True, risk_acknowledged=True)
        new_block = gated.set_hpf_freq(120)
        diffs = [i for i, (a, b) in enumerate(zip(BLOCK7, new_block)) if a != b]
        self.assertEqual(diffs, [256])
        self.assertEqual(new_block[256:264].hex(), '78000001803e0001')
        self.assertEqual(gated.set_lpf_freq(8000)[256:264].hex(), '3c000001401f0001')
        self.assertEqual(gated.set_hpf_freq(60), BLOCK7)
        # Diff locations: HPF 60->120 changes only byte 0; LPF 16000->8000 changes bytes 4,5.
        lpf_block = gated.set_lpf_freq(8000)
        lpf_diffs = [i for i, (a, b) in enumerate(zip(BLOCK7, lpf_block)) if a != b]
        self.assertEqual(lpf_diffs, [260, 261])


if __name__ == '__main__':
    unittest.main()
