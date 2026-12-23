import unittest
from pathlib import Path

from zac009_sdk import (ExperimentalGateError, PEQBlock, ValidationError, decode_band,
                        gain_db_to_raw, gain_raw_to_db, patch_block, patch_record)
from zac009_sdk.peq import BLOCK_SIZE, NUM_BANDS

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
BLOCK7 = BANK_MODE4[7 * BLOCK_SIZE:8 * BLOCK_SIZE]


class PEQTests(unittest.TestCase):
    def test_decode_real_mode4_block7(self):
        block = PEQBlock(BLOCK7)
        bands = block.read_all()
        self.assertEqual(len(bands), NUM_BANDS)
        self.assertEqual(bands[18].freq.raw, 1250)
        self.assertEqual(bands[18].gain.raw, 600)
        self.assertEqual(bands[18].gain.physical, 0.0)
        self.assertEqual(bands[18].gain.display, '0.0 dB')
        self.assertEqual(bands[18].gain.confidence, 'unverified-peer')
        self.assertEqual(bands[18].q.raw, 0)
        self.assertEqual(bands[18].q.display, '0')
        self.assertEqual(bands[18].record.hex(), 'e204580200000000')
        self.assertEqual(bands[20].q.raw, 112)
        self.assertEqual(bands[20].record.hex(), 'd007580270000000')
        # Round-trip decode does not change bytes.
        self.assertEqual(b''.join(b.record for b in bands), BLOCK7[:248])

    def test_gain_scaling_hypothesis(self):
        self.assertEqual(gain_raw_to_db(600), 0.0)
        self.assertEqual(gain_raw_to_db(570), -3.0)
        self.assertEqual(gain_raw_to_db(540), -6.0)
        self.assertEqual(gain_raw_to_db(480), -12.0)
        for raw in (0, 480, 540, 570, 600, 1200):
            self.assertEqual(gain_db_to_raw(gain_raw_to_db(raw)), raw)

    def test_patch_record_roundtrip_and_preserve_pad(self):
        old = bytes.fromhex('e204580200000000')
        for field, same in (('freq', 1250), ('gain', 600), ('q', 0)):
            with self.subTest(field=field):
                self.assertEqual(patch_record(old, field, same), old)
        self.assertEqual(patch_record(old, 'freq', 1000).hex(), 'e803580200000000')
        self.assertEqual(patch_record(old, 'gain', 480).hex(), 'e204e00100000000')
        self.assertEqual(patch_record(old, 'q', 52).hex(), 'e204580234000000')
        # Pads are preserved even if non-zero.
        padded = bytes.fromhex('e20458020000a5ff')
        changed = patch_record(padded, 'freq', 1000)
        self.assertEqual(changed.hex(), 'e80358020000a5ff')

    def test_patch_validation(self):
        old = bytes.fromhex('e204580200000000')
        with self.assertRaises(ValidationError):
            patch_record(b'1234567', 'freq', 1000)
        with self.assertRaises(ValidationError):
            patch_record(old, 'unknown', 1)
        for field, value in (('freq', 0), ('freq', 20001), ('gain', -1), ('gain', 1201),
                             ('q', -1), ('q', 65536), ('freq', True), ('gain', '600')):
            with self.subTest(field=field, value=value), self.assertRaises(ValidationError):
                patch_record(old, field, value)
        with self.assertRaises(ValidationError):
            decode_band(b'1234567')
        with self.assertRaises(ValidationError):
            PEQBlock(BLOCK7[:-1])
        with self.assertRaises(ValidationError):
            patch_block(BLOCK7, 31, 'freq', 1000)

    def test_write_gate_and_rmw(self):
        block = PEQBlock(BLOCK7)
        with self.assertRaises(ExperimentalGateError):
            block.patch(18, 'freq', 1000)
        with self.assertRaises(ExperimentalGateError):
            block.patch(18, 'freq', 1000, experimental=True, risk_acknowledged=False)
        gate_block = PEQBlock(BLOCK7, experimental=True, risk_acknowledged=True)
        new_block = gate_block.patch(18, 'freq', 1000)
        self.assertEqual(len(new_block), BLOCK_SIZE)
        self.assertEqual(block.block, BLOCK7)  # immutable original
        diffs = [i for i, (a, b) in enumerate(zip(BLOCK7, new_block)) if a != b]
        self.assertEqual(diffs, [18 * 8, 18 * 8 + 1])
        self.assertEqual(new_block[18 * 8:18 * 8 + 8].hex(), 'e803580200000000')
        # Patching same value produces byte-identical block.
        self.assertEqual(gate_block.patch(18, 'freq', 1250), BLOCK7)

    def test_all_ten_blocks_decode(self):
        for block_index in range(10):
            block = BANK_MODE4[block_index * BLOCK_SIZE:(block_index + 1) * BLOCK_SIZE]
            bands = PEQBlock(block).read_all()
            self.assertEqual(len(bands), 31)
            self.assertEqual(b''.join(b.record for b in bands), block[:248])


if __name__ == '__main__':
    unittest.main()
