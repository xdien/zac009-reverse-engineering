import unittest

from zac009_sdk import (CONFIDENCE_LEVELS, ExperimentalGateError, ParamMeta, ParamValue,
                        ParameterMap, ValidationError, normalize_confidence)
from zac009_sdk.metadata import require_write_permission, validate_range


class MetadataTests(unittest.TestCase):
    def test_normalize_confidence(self):
        self.assertEqual(normalize_confidence('verified-static (layout)'), 'verified-static')
        self.assertEqual(normalize_confidence('verified'), 'verified-static')
        self.assertEqual(normalize_confidence('unverified-data'), 'unverified-data')
        self.assertEqual(normalize_confidence('unverified-peer (unit)'), 'unverified-peer')
        self.assertEqual(normalize_confidence('something unknown'), 'unverified-data')
        self.assertEqual(normalize_confidence(None), 'unverified-data')

    def test_parameter_map_loads_and_every_meta_is_read_only_default(self):
        pmap = ParameterMap()
        self.assertEqual(pmap.data['meta']['firmware'], 'MLPH-EV1.03')
        for fid in ('eq.freq', 'eq.gain', 'eq.q', 'r31.enable', 'r31.level', 'r31.time',
                    'r31.flag6', 'r32.hpf_freq', 'r32.hpf_slope', 'r33.lane', 'r34.id',
                    'r36.name', 'G0.mode', 'G1.level', 'G1.gate', 'G2.raw'):
            with self.subTest(fid=fid):
                meta = pmap.meta(fid)
                self.assertIsInstance(meta, ParamMeta)
                self.assertIn(meta.confidence, CONFIDENCE_LEVELS)
                self.assertTrue(meta.default_read_only)
                self.assertTrue(meta.experimental_required)
                self.assertTrue(meta.evidence)
                self.assertTrue(meta.hypothesis)
                self.assertEqual(meta.layout_confidence, 'verified-static')
        with self.assertRaises(KeyError):
            pmap.meta('does.not.exist')

    def test_confidence_semantics_not_upgraded(self):
        pmap = ParameterMap()
        self.assertEqual(pmap.meta('eq.gain').confidence, 'unverified-peer')
        self.assertEqual(pmap.meta('eq.q').confidence, 'unverified-data')
        self.assertEqual(pmap.meta('r33.lane').confidence, 'unverified-data')
        self.assertEqual(pmap.meta('r32.hpf_type').confidence, 'unverified-peer')
        self.assertEqual(pmap.meta('r31.flag6').confidence, 'unverified-data')
        self.assertEqual(pmap.meta('G0.mode').confidence, 'verified-static')
        self.assertEqual(pmap.meta('G1.gate').confidence, 'verified-static')

    def test_param_value_separates_raw_physical_display(self):
        value = ParamValue(raw=600, physical=0.0, display='0.0 dB',
                           confidence='unverified-peer', hypothesis='DCP formatter')
        self.assertEqual(value.raw, 600)
        self.assertEqual(value.physical, 0.0)
        self.assertEqual(value.display, '0.0 dB')
        with self.assertRaises(ValueError):
            ParamValue(raw=1, physical=None, display='x', confidence='not-a-level')

    def test_write_gate_default_deny(self):
        pmap = ParameterMap()
        gain = pmap.meta('eq.gain')
        with self.assertRaises(ExperimentalGateError):
            require_write_permission(gain)
        with self.assertRaises(ExperimentalGateError):
            require_write_permission(gain, experimental=True)
        self.assertTrue(require_write_permission(gain, experimental=True, risk_acknowledged=True))
        mode = pmap.meta('G0.mode')
        self.assertFalse(mode.risk_ack_required)
        with self.assertRaises(ExperimentalGateError):
            require_write_permission(mode)
        self.assertTrue(require_write_permission(mode, experimental=True))

    def test_validate_range(self):
        pmap = ParameterMap()
        meta = pmap.meta('eq.freq')
        self.assertEqual(validate_range(meta, 1000), 1000)
        for bad in (0, 20001, -1, True, '1000', 1000.0):
            with self.subTest(bad=bad), self.assertRaises(ValidationError):
                validate_range(meta, bad)


if __name__ == '__main__':
    unittest.main()
