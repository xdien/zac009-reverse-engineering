import unittest

from zac009_sdk import (DEFAULT_SAMPLE_RATE_HZ, PEQ_RESPONSE_ASSUMPTIONS,
                        PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_MODEL,
                        ValidationError, bandwidth_oct_to_q, peq_band_response_db,
                        peq_response_db, peq_response_delta_db)


class PEQResponseTests(unittest.TestCase):
    def test_model_metadata_is_explicitly_nominal_inferred(self):
        self.assertEqual(DEFAULT_SAMPLE_RATE_HZ, 48000.0)
        self.assertEqual(PEQ_RESPONSE_CLASSIFICATION, 'INFERRED_NOMINAL_MODEL')
        self.assertIn('sqrt(2**N)/(2**N - 1)', PEQ_RESPONSE_MODEL)
        self.assertIn('not calibrated hardware fact', PEQ_RESPONSE_ASSUMPTIONS)
        self.assertIn('fs=48000', PEQ_RESPONSE_ASSUMPTIONS)

    def test_bandwidth_to_q_mapping(self):
        self.assertAlmostEqual(bandwidth_oct_to_q(1.17), 1.1999189084143262, places=12)
        self.assertAlmostEqual(bandwidth_oct_to_q(2.29), 0.5684170595649216, places=12)
        self.assertAlmostEqual(bandwidth_oct_to_q(1.0), 2.0 ** 0.5, places=12)
        for bad in (0, -1, True, float('inf'), float('nan'), '1.17', 100):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                bandwidth_oct_to_q(bad)

    def test_test013_frequency_shift_predictions(self):
        # TEST-013 nominal model: A=775 Hz, B=1250 Hz, gain -6 dB, raw bandwidth 112.
        freqs = [500, 775, 1250, 2000]
        expected = [1.907, 3.51, -3.51, -1.741]
        predicted = peq_response_delta_db(
            freqs, center_a_hz=775, center_b_hz=1250, gain_db=-6.0, bandwidth_raw=112)
        self.assertEqual(len(predicted), 4)
        for freq, got, want in zip(freqs, predicted, expected):
            with self.subTest(freq=freq):
                self.assertAlmostEqual(got, want, delta=0.002)

        # Absolute A/B curves at the same points.
        a = peq_response_db(freqs, center_hz=775, gain_db=-6.0, bandwidth_raw=112)
        b = peq_response_db(freqs, center_hz=1250, gain_db=-6.0, bandwidth_raw=112)
        for got_a, want_a in zip(a, [-2.76, -6.0, -2.49, -0.787]):
            self.assertAlmostEqual(got_a, want_a, delta=0.002)
        for got_b, want_b in zip(b, [-0.853, -2.49, -6.0, -2.528]):
            self.assertAlmostEqual(got_b, want_b, delta=0.002)
        for got, got_a, got_b in zip(predicted, a, b):
            self.assertAlmostEqual(got, got_b - got_a, places=12)

    def test_center_gain_and_octave_vs_raw_equivalence(self):
        for center in (775, 1250):
            self.assertAlmostEqual(
                peq_band_response_db(center, center_hz=center, gain_db=-6.0,
                                     bandwidth_raw=112),
                -6.0, places=9)
            self.assertAlmostEqual(
                peq_band_response_db(center, center_hz=center, gain_db=-6.0,
                                     bandwidth_oct=1.17),
                -6.0, places=9)
        # raw 224 maps to 2.29 oct; explicit Q and octaves agree.
        q = bandwidth_oct_to_q(2.29)
        at500 = peq_band_response_db(500, center_hz=775, gain_db=-6.0,
                                     bandwidth_raw=224)
        explicit = peq_band_response_db(500, center_hz=775, gain_db=-6.0, q=q)
        self.assertAlmostEqual(at500, explicit, places=12)
        self.assertAlmostEqual(
            peq_band_response_db(500, center_hz=775, gain_db=-6.0, bandwidth_oct=2.29),
            at500, places=12)

    def test_scalar_and_sequence_inputs(self):
        scalar = peq_response_db(775, center_hz=775, gain_db=-6.0, bandwidth_raw=112)
        self.assertIsInstance(scalar, float)
        seq = peq_response_db((500, 775), center_hz=775, gain_db=-6.0, bandwidth_raw=112)
        self.assertIsInstance(seq, list)
        self.assertEqual(len(seq), 2)
        delta_scalar = peq_response_delta_db(
            500, center_a_hz=775, center_b_hz=1250, gain_db=-6.0, bandwidth_raw=112)
        self.assertIsInstance(delta_scalar, float)
        self.assertAlmostEqual(delta_scalar, 1.907, delta=0.002)

    def test_input_validation(self):
        base = dict(center_hz=775, gain_db=-6.0, bandwidth_raw=112)
        for kwargs in (
            dict(center_hz=775, gain_db=-6.0),  # missing bandwidth/Q
            dict(center_hz=775, gain_db=-6.0, bandwidth_raw=112, q=1.0),
            dict(center_hz=775, gain_db=-6.0, bandwidth_oct=1.17, q=1.0),
            dict(center_hz=775, gain_db=-6.0, bandwidth_oct=1.17, bandwidth_raw=112),
        ):
            with self.subTest(kwargs=kwargs), self.assertRaises(ValidationError):
                peq_band_response_db(500, **kwargs)
        for freq in (0, -1, True, float('nan'), float('inf'), '500'):
            with self.subTest(freq=freq), self.assertRaises(ValidationError):
                peq_band_response_db(freq, **base)
        with self.assertRaises(ValidationError):
            peq_band_response_db(24001, **base)  # above Nyquist at 48 kHz
        with self.assertRaises(ValidationError):
            peq_band_response_db(500, center_hz=24000, gain_db=-6.0, bandwidth_raw=112)
        for gain in (float('nan'), float('inf'), True, 'x'):
            with self.subTest(gain=gain), self.assertRaises(ValidationError):
                peq_band_response_db(500, center_hz=775, gain_db=gain, bandwidth_raw=112)
        with self.assertRaises(ValidationError):
            peq_band_response_db(500, center_hz=775, gain_db=-6.0, bandwidth_raw=112.0)
        with self.assertRaises(ValidationError):
            peq_band_response_db([500], center_hz=775, gain_db=-6.0, bandwidth_raw=112,
                                 sample_rate_hz=0)
        with self.assertRaises(ValidationError):
            peq_response_db('500', center_hz=775, gain_db=-6.0, bandwidth_raw=112)
        with self.assertRaises(ValidationError):
            peq_response_db({'500': 1}, center_hz=775, gain_db=-6.0, bandwidth_raw=112)
        with self.assertRaises(ValidationError):
            peq_response_delta_db(500, center_a_hz=775, center_b_hz=1250,
                                  gain_db=-6.0)


if __name__ == '__main__':
    unittest.main()
