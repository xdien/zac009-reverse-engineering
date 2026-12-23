import copy
import unittest
from pathlib import Path

from zac009_sdk import (MockDsp, MockTransport, SafetyLayer, build_plan,
                        validate_plan)
from zac009_sdk.experiments import REQUIRED_SECTIONS

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
BLOCK7 = BANK_MODE4[7 * 296:8 * 296]
EXPECTED_IDS = [
    'T1_routing_left_right_none',
    'T2_mixing_weight_100_vs_50',
    'T3_output_gain_600_570_540_480',
    'T4_PEQ_1000Hz_gain_0_vs_minus12dB',
    'T5_PEQ_Q_52_vs_112',
    'T6_crossover_HPF_LPF_frequency',
    'T7_time_alignment_0_10_20',
    'T8_polarity_candidate_r31_byte1',
]


class ExperimentsValidation(unittest.TestCase):
    def test_plan_has_eight_ordered_complete_tests(self):
        plan = build_plan()
        self.assertEqual(plan['status'], 'PREPARATION_ONLY_NOT_EXECUTED')
        self.assertIn('no live device commands were sent', plan['disclaimer'])
        self.assertEqual(len(plan['tests']), 8)
        self.assertEqual([t['id'] for t in plan['tests']], EXPECTED_IDS)
        self.assertEqual([t['order'] for t in plan['tests']], list(range(1, 9)))
        for test in plan['tests']:
            for section in REQUIRED_SECTIONS:
                self.assertTrue(test[section], f'{test["id"]} missing {section}')
            self.assertEqual(test['baseline']['block_index'], 7)
            self.assertEqual(test['baseline']['block_sha256'],
                             'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4')
            self.assertEqual(test['baseline']['bank_sha256'],
                             '7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e')
            self.assertEqual(len(bytes.fromhex(test['baseline']['record_hex'])), 8)
            self.assertEqual(len(bytes.fromhex(test['baseline']['block_hex'])), 296)
            self.assertIn('dừng', test['stop_condition'].lower())
        self.assertTrue(validate_plan(plan))

    def test_test8_is_gated_off(self):
        t8 = build_plan()['tests'][7]
        self.assertEqual(t8['id'], 'T8_polarity_candidate_r31_byte1')
        self.assertFalse(t8['enabled'])
        self.assertTrue(t8['requires_risk_review'])
        self.assertEqual(t8['exact_byte_diff']['steps'][0]['to_record_hex'],
                         '0101580200000006')
        self.assertEqual(t8['exact_byte_diff']['steps'][0]['bytes_diff'],
                         [{'record_offset': 1, 'before_hex': '00', 'after_hex': '01'}])
        self.assertIn('r31[1]', t8['hypothesis'])
        # Explicitly states byte 6 is EQ on/off, not polarity.
        self.assertIn('EQ on/off', t8['hypothesis'])
        self.assertIn('byte6', t8['exact_byte_diff']['risk_note'])
        self.assertTrue(t8['risk_review_checklist'])

    def test_exact_byte_diffs_match_baseline_records(self):
        tests = build_plan()['tests']
        t1 = tests[0]['exact_byte_diff']['steps']
        self.assertEqual([s['to_record_hex'] for s in t1],
                         ['6400640064006400', '0064006400640064', '0000000000000000'])
        t2 = tests[1]['exact_byte_diff']['steps'][0]
        self.assertEqual(t2['to_record_hex'], '3264646464646464')
        self.assertEqual(t2['bytes_diff'], [{'record_offset': 0, 'before_hex': '64',
                                             'after_hex': '32'}])
        t3 = tests[2]['exact_byte_diff']['steps']
        self.assertEqual([s['to_record_hex'] for s in t3],
                         ['01003a0200000006', '01001c0200000006', '0100e00100000006'])
        self.assertEqual([s['changed_byte_count'] for s in t3], [1, 1, 2])
        t4 = tests[3]['exact_byte_diff']['steps']
        self.assertEqual([s['to_record_hex'] for s in t4],
                         ['e803580200000000', 'e803e00100000000'])
        self.assertTrue(tests[3]['exact_byte_diff']['sequential'])
        self.assertEqual(tests[3]['baseline']['record_hex'], 'e204580200000000')
        t5 = tests[4]['exact_byte_diff']['steps']
        self.assertEqual(tests[4]['baseline']['record_hex'], 'd007580270000000')
        self.assertEqual([s['to_record_hex'] for s in t5],
                         ['d007580234000000', 'd007580270000000'])
        t6 = tests[5]['exact_byte_diff']['steps']
        self.assertEqual([s['to_record_hex'] for s in t6],
                         ['78000001803e0001', '3c000001401f0001'])
        self.assertEqual(tests[5]['baseline']['record_hex'], '3c000001803e0001')
        self.assertIn('Link_Ril', tests[5]['hypothesis'])
        self.assertIn('12dB/Oct', tests[5]['hypothesis'])
        self.assertIn('mode', tests[5]['hypothesis'])
        self.assertIn('LPF slope', tests[5]['expected_result'])
        t7 = tests[6]['exact_byte_diff']['steps']
        self.assertEqual([s['to_record_hex'] for s in t7],
                         ['010058020a000006', '0100580214000006'])
        self.assertEqual(tests[7]['baseline']['record_hex'], '0100580200000006')

    def test_plan_tampering_rejected(self):
        plan = build_plan()
        bad = copy.deepcopy(plan)
        bad['tests'][0]['hypothesis'] = ''
        with self.assertRaises(ValueError):
            validate_plan(bad)
        bad = copy.deepcopy(plan)
        bad['tests'][0], bad['tests'][1] = bad['tests'][1], bad['tests'][0]
        with self.assertRaises(ValueError):
            validate_plan(bad)
        bad = copy.deepcopy(plan)
        bad['tests'][0]['baseline']['record_sha256'] = '0' * 64
        with self.assertRaises(ValueError):
            validate_plan(bad)
        bad = copy.deepcopy(plan)
        bad['tests'][7]['enabled'] = True
        with self.assertRaises(ValueError):
            validate_plan(bad)
        bad = copy.deepcopy(plan)
        bad['status'] = 'LIVE'
        with self.assertRaises(ValueError):
            validate_plan(bad)

    def test_dry_run_simulation_on_mock_only(self):
        """Clearly-labelled simulation; NOT experimental evidence."""
        plan = build_plan()
        executed = []
        for test in plan['tests']:
            if not test['enabled']:
                continue
            exact = test['exact_byte_diff']
            steps = exact['steps']
            if exact.get('sequential'):
                device = MockDsp(bank04=BANK_MODE4)
                transport = MockTransport(device)
                layer = SafetyLayer(transport, experimental=True,
                                    risk_acknowledged=True,
                                    allow_experimental_values=True)
            for step in steps:
                if not exact.get('sequential'):
                    device = MockDsp(bank04=BANK_MODE4)
                    transport = MockTransport(device)
                    layer = SafetyLayer(transport, experimental=True,
                                        risk_acknowledged=True,
                                        allow_experimental_values=True)
                block = test['baseline']['block_index']
                record = step['record_index']
                payload = bytes.fromhex(step['to_record_hex'])
                result = layer.write_record(
                    block=block, record=record, payload=payload,
                    expected_old_record=bytes.fromhex(step['from_record_hex']))
                self.assertEqual(result['status'], 'verified')
                self.assertEqual(result['readback_record_hex'], payload.hex())
                self.assertTrue(result['diff_within_expected_record'])
                self.assertFalse(result['persisted_verified'])
                executed.append((test['id'], step['label'], result['status'],
                                 result['readback_record_hex'], 'SIMULATION'))
        self.assertEqual(len(executed), 15)  # 3+1+3+2+2+2+2 simulation steps
        self.assertTrue(all(row[-1] == 'SIMULATION' for row in executed))

    def test_experiments_module_is_offline(self):
        text = Path(__file__).resolve().parents[1].joinpath(
            'zac009_sdk', 'experiments.py').read_text(encoding='utf-8')
        for forbidden in ('os.open', 'hidraw', '/dev/', 'serial.Serial'):
            self.assertNotIn(forbidden, text)


if __name__ == '__main__':
    unittest.main()
