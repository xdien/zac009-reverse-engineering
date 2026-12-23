import unittest

from zac009_sdk import (CONFIDENCE_LEVELS, ExperimentalGateError, ParamMeta, ParamValue,
                        ParameterMap, ValidationError, normalize_confidence)
from zac009_sdk.metadata import require_write_permission, validate_range


def r34_field_ids(record):
    return [f['name'] for f in record['layout']]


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
        for fid in ('eq.freq', 'eq.gain', 'eq.q', 'r31.enable', 'r31.polarity',
                    'r31.level', 'r31.time', 'r31.eq_on', 'r31.eq_preset',
                    'r32.hpf_freq', 'r32.hpf_slope', 'r32.lpf_slope', 'r33.lane',
                    'r34.id', 'r36.name', 'G0.mode', 'G1.level', 'G1.gate', 'G2.raw'):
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
        # Task-5 r31 fields are DCP-verified-static but ZAC unverified-peer only.
        for fid in ('r31.enable', 'r31.polarity', 'r31.level', 'r31.time',
                    'r31.eq_on', 'r31.eq_preset'):
            with self.subTest(fid=fid):
                self.assertEqual(pmap.meta(fid).confidence, 'unverified-peer')
        # Deprecated aliases resolve to the corrected fields.
        self.assertEqual(pmap.meta('r31.flag6').id, 'r31.eq_on')
        self.assertEqual(pmap.meta('r31.ver7').id, 'r31.eq_preset')
        self.assertEqual(pmap.meta('r31.pad1').id, 'r31.polarity')
        self.assertEqual(pmap.meta('G0.mode').confidence, 'verified-static')
        self.assertEqual(pmap.meta('G1.gate').confidence, 'verified-static')

    def test_task5_parameter_map_r31_r32_consistency(self):
        import json
        from pathlib import Path
        data = json.loads(Path(ParameterMap().path).read_text(encoding='utf-8'))
        recs = {r['id']: r for r in data['bank04']['records']}
        r31_layout = {f['name']: f for f in recs['r31']['layout']}
        expected_r31 = {'enable': 0, 'polarity': 1, 'level': 2, 'time': 4,
                        'eq_on': 6, 'eq_preset': 7}
        for name, offset in expected_r31.items():
            self.assertIn(name, r31_layout)
            self.assertEqual(r31_layout[name]['offset'], offset)
        for old in ('pad1', 'flag6', 'ver7'):
            self.assertNotIn(old, r31_layout)
        self.assertIn('Task-5', recs['r31']['task5_ref'])
        self.assertIn('task5_ref', recs['r32'])
        self.assertIn('unverified-peer', recs['r31']['confidence'])
        self.assertIn('0x4b17a0', ' '.join(recs['r31']['evidence']))
        self.assertIn('0x4afa80', ' '.join(recs['r31']['evidence']))
        self.assertIn('byte6=0', ' '.join(recs['r31']['evidence']))
        self.assertIn('byte7=6', ' '.join(recs['r31']['evidence']))

        r32_layout = {f['name']: f for f in recs['r32']['layout']}
        expected_r32 = {'hpf_freq': 0, 'hpf_type': 2, 'hpf_slope': 3,
                        'lpf_freq': 4, 'lpf_type': 6, 'lpf_slope': 7}
        for name, offset in expected_r32.items():
            self.assertIn(name, r32_layout)
            self.assertEqual(r32_layout[name]['offset'], offset)
        self.assertNotIn('hpf_oct', r32_layout)
        self.assertNotIn('lpf_oct', r32_layout)
        self.assertIn('unverified-peer', recs['r32']['confidence'])
        self.assertIn('strict', ' '.join(recs['r32']['evidence']).lower())
        self.assertIn('HPF', ' '.join(recs['r32']['evidence']))

        # r34/r35 keep legacy field names for compatibility plus candidate semantics.
        for rec_id in ('r34', 'r35'):
            rec = recs[rec_id]
            self.assertEqual(rec['confidence'], 'unverified-data')
            self.assertIn('dcp_semantics_candidate', rec)
            self.assertIn('dcp_evidence', rec)
            self.assertIn('mismatch', rec)
            self.assertTrue(rec['confidence'].startswith('unverified'))
        self.assertEqual(r34_field_ids(recs['r34']), ['id', 'c56', 'c500', 'flag', 'pad'])
        self.assertEqual(r34_field_ids(recs['r35']), ['c420', 'c56', 'c500', 'flag', 'dd'])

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
