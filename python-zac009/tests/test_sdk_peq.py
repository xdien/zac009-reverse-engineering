import unittest
from pathlib import Path

from zac009_sdk import (ExperimentalGateError, PEQBand, PEQBandUpdate, PEQBlock,
                        PEQSettings, ValidationError, bandwidth_oct_to_raw,
                        bandwidth_raw_to_oct, decode_band, freq_hz_to_raw,
                        freq_raw_to_hz, gain_db_to_raw, gain_raw_to_db, patch_block,
                        patch_record)
from zac009_sdk.peq import (BLOCK_SIZE, NUM_BANDS, PEQ_BANDWIDTH_ENCODING_STATUS,
                            PEQ_BANDWIDTH_EVIDENCE, PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES,
                            PEQ_EVIDENCE, PEQ_FREQ_ENCODING_CLASSIFICATION,
                            PEQ_FREQ_ENCODING_EVIDENCE, PEQ_FREQ_EVIDENCE,
                            PEQ_FREQ_FUNCTIONAL_CLASSIFICATION,
                            PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ,
                            PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
                            PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ, PEQ_FREQ_TRANSPORT_MAX,
                            PEQ_FREQ_TRANSPORT_MIN,
                            PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ, PEQ_GAIN_EVIDENCE,
                            PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES, PEQ_R31_6_CLASSIFICATION,
                            PEQ_R31_6_NOTE, PEQ_RUNTIME_VERIFIED_SCOPE)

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
        self.assertEqual(bands[18].q.display, '0.05 Oct')
        self.assertEqual(bands[18].q.physical, 0.05)
        self.assertEqual(bands[18].record.hex(), 'e204580200000000')
        self.assertEqual(bands[20].q.raw, 112)
        self.assertEqual(bands[20].record.hex(), 'd007580270000000')
        # Round-trip decode does not change bytes.
        self.assertEqual(b''.join(b.record for b in bands), BLOCK7[:248])

    def test_gain_scaling_hypothesis(self):
        self.assertEqual(gain_raw_to_db(600), 0.0)
        self.assertEqual(gain_raw_to_db(593), -0.7)
        self.assertEqual(gain_raw_to_db(570), -3.0)
        self.assertEqual(gain_raw_to_db(540), -6.0)
        self.assertEqual(gain_raw_to_db(480), -12.0)
        self.assertEqual(gain_db_to_raw(-6.0), 540)
        self.assertEqual(gain_db_to_raw(-0.7), 593)
        for raw in (0, 480, 540, 570, 593, 600, 1200):
            self.assertEqual(gain_db_to_raw(gain_raw_to_db(raw)), raw)

    def test_bandwidth_octave_candidate_known_vectors(self):
        self.assertEqual(bandwidth_raw_to_oct(112), 1.17)
        self.assertEqual(bandwidth_raw_to_oct(224), 2.29)
        self.assertEqual(bandwidth_raw_to_oct(0), 0.05)
        self.assertEqual(bandwidth_oct_to_raw(1.17), 112)
        self.assertEqual(bandwidth_oct_to_raw(2.29), 224)
        for raw in (0, 33, 107, 112, 224, 1000):
            self.assertEqual(bandwidth_oct_to_raw(bandwidth_raw_to_oct(raw)), raw)
        # Direct old Q=raw/100 scaling must not silently roundtrip as octaves.
        self.assertNotEqual(bandwidth_oct_to_raw(1.12), 112)
        self.assertEqual(bandwidth_oct_to_raw(1.12), 107)
        for bad in (-1, 65536, True, 1.5, '1.2'):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                bandwidth_raw_to_oct(bad)
        for bad in (0.04, 50, True, float('inf'), '1.17'):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                bandwidth_oct_to_raw(bad)

    def test_frequency_codec_and_evidence_concept_separation(self):
        # Inferred identity codec over the u16 transport range.
        self.assertEqual(freq_raw_to_hz(775), 775)
        self.assertEqual(freq_raw_to_hz(1250), 1250)
        self.assertEqual(freq_hz_to_raw(775), 775)
        self.assertEqual(freq_raw_to_hz(0), 0)
        self.assertEqual(freq_hz_to_raw(65535), 65535)
        for bad in (-1, 65536, True, '775'):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                freq_raw_to_hz(bad)
        # Four concepts are kept separate.
        self.assertEqual(PEQ_FREQ_FUNCTIONAL_CLASSIFICATION, 'VERIFIED_RUNTIME')
        self.assertEqual(PEQ_FREQ_ENCODING_CLASSIFICATION, 'INFERRED')
        self.assertEqual((PEQ_FREQ_TRANSPORT_MIN, PEQ_FREQ_TRANSPORT_MAX), (0, 65535))
        self.assertEqual((PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ,
                          PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ), (20, 20000))
        self.assertEqual(PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ, (775, 1250))
        self.assertEqual(PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ, (775, 1250))
        self.assertIn('NOT a hardware operating range',
                      PEQ_FREQ_EVIDENCE['transport_range']['note'])
        self.assertIn('not all runtime-verified',
                      PEQ_FREQ_EVIDENCE['static_candidate_range_hz']['note'])
        self.assertIs(PEQ_FREQ_EVIDENCE['all_bands_verified'], False)
        self.assertIs(PEQ_FREQ_EVIDENCE['persistence_verified'], False)
        self.assertIn('775/1250 Hz only', PEQ_FREQ_ENCODING_EVIDENCE)

    def test_evidence_metadata_not_bypass_and_scopes(self):
        self.assertEqual(PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES, (540, 593))
        self.assertEqual(PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES, (112, 224))
        self.assertEqual(PEQ_BANDWIDTH_ENCODING_STATUS,
                         'HYPOTHESIS_STRONGLY_SUPPORTED')
        self.assertEqual(PEQ_R31_6_CLASSIFICATION, 'UNKNOWN')
        self.assertIn('NOT an EQ bypass/enable', PEQ_R31_6_NOTE)
        self.assertIn('TEST-011', PEQ_R31_6_NOTE)
        for key in ('eq.freq', 'eq.gain', 'eq.bandwidth', 'eq.q'):
            self.assertIn(key, PEQ_EVIDENCE)
            self.assertIs(PEQ_EVIDENCE[key]['all_bands_verified'], False)
            self.assertIs(PEQ_EVIDENCE[key]['persistence_verified'], False)
        self.assertIs(PEQ_BANDWIDTH_EVIDENCE['direct_q_raw_over_100_contradicted'], True)
        self.assertIn('H3 Bank04 block2 record r17 only', PEQ_RUNTIME_VERIFIED_SCOPE)

    def test_typed_decode_preserves_pad_and_exposes_physical_values(self):
        raw = bytes.fromhex('07031c0270005aa5')  # 775 Hz, -6.0 dB, 112 raw, pad 5a a5
        band = decode_band(raw, 17)
        self.assertIsInstance(band, PEQBand)
        self.assertEqual(band.record, raw)
        self.assertEqual(band.pad, b'\x5a\xa5')
        self.assertEqual(band.reserved, b'\x5a\xa5')
        self.assertEqual((band.freq_hz, band.freq.raw, band.freq.physical,
                          band.freq.display), (775, 775, 775, '775 Hz'))
        self.assertEqual((band.gain_db, band.gain.raw, band.gain.display),
                         (-6.0, 540, '-6.0 dB'))
        self.assertEqual((band.bandwidth_oct, band.bandwidth.raw, band.bandwidth.display),
                         (1.17, 112, '1.17 Oct'))
        self.assertEqual(band.q, band.bandwidth)
        as_dict = band.to_dict()
        self.assertEqual(as_dict['record'], raw.hex())
        self.assertEqual(as_dict['pad'], '5aa5')
        self.assertIn('eq.bandwidth', as_dict['evidence'])

        settings = PEQSettings.from_band(band)
        self.assertEqual(settings.to_patches(), [('freq', 775), ('gain', 540), ('q', 112)])
        self.assertEqual(settings.to_dict()['raw'],
                         {'freq': 775, 'gain': 540, 'q': 112})

    def test_typed_settings_and_update_validation(self):
        full = PEQSettings(freq_hz=1250, gain_db=-6.0, bandwidth_oct=1.17)
        self.assertEqual(full.to_patches(), [('freq', 1250), ('gain', 540), ('q', 112)])
        update = PEQBandUpdate(gain_db=-0.7)
        self.assertEqual(update.to_patches(), [('gain', 593)])
        self.assertEqual(PEQBandUpdate(freq_hz=775, bandwidth_oct=2.29).to_patches(),
                         [('freq', 775), ('q', 224)])
        with self.assertRaises(ValidationError):
            PEQBandUpdate()
        with self.assertRaises(ValidationError):
            PEQSettings(freq_hz=19, gain_db=0.0, bandwidth_oct=1.17)
        with self.assertRaises(ValidationError):
            PEQSettings(freq_hz=20001, gain_db=0.0, bandwidth_oct=1.17)
        with self.assertRaises(ValidationError):
            PEQSettings(freq_hz=775, gain_db=100.0, bandwidth_oct=1.17)
        with self.assertRaises(ValidationError):
            PEQSettings(freq_hz=775, gain_db=0.0, bandwidth_oct=50.0)
        with self.assertRaises(ValidationError):
            PEQSettings(freq_hz=True, gain_db=0.0, bandwidth_oct=1.17)
        with self.assertRaises(ValidationError):
            PEQSettings.from_band('not-a-band')
        with self.assertRaises(ValidationError):
            PEQBandUpdate(freq_hz=0)
        with self.assertRaises(ValidationError):
            PEQBandUpdate(gain_db=float('nan'))
        with self.assertRaises(ValidationError):
            PEQBandUpdate(bandwidth_oct=0.0)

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
        # r31/r32/r33/r34.. tail is outside the PEQ records and must stay untouched.
        self.assertEqual(new_block[248:], BLOCK7[248:])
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
