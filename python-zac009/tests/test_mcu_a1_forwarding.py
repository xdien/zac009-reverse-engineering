#!/usr/bin/env python3
"""Offline Unicorn tests for ZAC-009 MLPH-EV1.03 A1 group-04 forwarding.

These tests run only when the optional ``unicorn`` package is installed; the
static evidence reports do not depend on Unicorn.  They exercise the real
ingress parser, dispatcher, A1 handler and USART2 serializer with the explicit
stubs documented in ``mcu-to-dsp-track-d-offline-emulation.md``.
"""
from __future__ import annotations

import importlib.util
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "python-zac009" / "tools" / "mcu_a1_offline_emulator.py"
HAS_UNICORN = importlib.util.find_spec("unicorn") is not None


def _load_tool():
    spec = importlib.util.spec_from_file_location("mcu_a1_offline_emulator", TOOL)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


@unittest.skipUnless(HAS_UNICORN, "unicorn optional dependency not installed")
class TestMcuA1ForwardingOffline(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = _load_tool()
        cls.flash, cls.ram = cls.mod.load_inputs()
        cls.res = {}
        cases = [
            ("r17", 0x11, "1122334455667788", 0, 0, 0),
            ("r31", 0x1F, "a1b2c3d4e5f60718", 0, 0, 0),
            ("r35", 0x23, "0f1e2d3c4b5a6978", 0, 0, 0),
            ("r35_flag1", 0x23, "0f1e2d3c4b5a6978", 1, 0, 0),
            ("r35_block2_c8", 0x23, "c8003800f4010001", 0, 2, 0),
            ("r35_block2_a4", 0x23, "a4013800f4010001", 0, 2, 0),
            ("r35_block2_64", 0x23, "64003800f4010001", 0, 2, 0),
        ]
        for name, rec, payload_hex, byte10, block, _ in cases:
            cls.res[name] = cls.mod.run_case(
                cls.flash, cls.ram, name, rec, bytes.fromhex(payload_hex),
                byte10=byte10, block=block,
            )

    def _tx(self, name):
        return self.res[name].usart2_bytes_hex

    def test_input_hashes(self):
        for name, result in self.res.items():
            self.assertEqual(result.errors, [], name)
            self.assertEqual(
                result.inputs_sha256,
                {
                    "flash_64k.bin": "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
                    "app_init_ram.bin": "1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642",
                },
                name,
            )

    def test_r17_r31_r35_same_path(self):
        names = ("r17", "r31", "r35")
        first = self.res[names[0]]
        self.assertEqual(first.call_sequence.count("usart2_5a_serializer"), 1)
        self.assertEqual(first.call_counts.get("usart2_5a_serializer"), 1)
        for name in names[1:]:
            other = self.res[name]
            self.assertEqual(first.block_path, other.block_path, name)
            self.assertEqual(first.call_counts, other.call_counts, name)
            self.assertEqual(first.call_sequence, other.call_sequence, name)
            self.assertEqual(first.stub_hits, other.stub_hits, name)

    def test_expected_usart2_frames(self):
        expected = {
            "r17": "5a 5a 5a ee 51 01 03 04 00 11 00 08 11 22 33 44 55 66 77 88 00 11 d7 aa",
            "r31": "5a 5a 5a ee 51 01 03 04 00 1f 00 08 a1 b2 c3 d4 e5 f6 07 18 00 1f 57 aa",
            "r35": "5a 5a 5a ee 51 01 03 04 00 23 00 08 0f 1e 2d 3c 4b 5a 69 78 00 23 5f aa",
            "r35_flag1": "5a 5a 5a ee 51 01 03 04 00 23 01 08 0f 1e 2d 3c 4b 5a 69 78 00 23 5e aa",
            "r35_block2_c8": "5a 5a 5a ee 51 01 03 04 02 23 00 08 c8 00 38 00 f4 01 00 01 02 23 5b aa",
            "r35_block2_a4": "5a 5a 5a ee 51 01 03 04 02 23 00 08 a4 01 38 00 f4 01 00 01 02 23 36 aa",
            "r35_block2_64": "5a 5a 5a ee 51 01 03 04 02 23 00 08 64 00 38 00 f4 01 00 01 02 23 f7 aa",
        }
        for name, frame in expected.items():
            self.assertEqual(self._tx(name), frame, name)

    def test_block2_ram_destination_and_flags(self):
        for name, payload in (
            ("r35_block2_c8", "c8 00 38 00 f4 01 00 01"),
            ("r35_block2_a4", "a4 01 38 00 f4 01 00 01"),
            ("r35_block2_64", "64 00 38 00 f4 01 00 01"),
        ):
            r = self.res[name]
            self.assertEqual(r.bank04_record_after_hex, payload, name)
            self.assertEqual(r.bank04_writes[0]["addr"], "0x2000110e", name)
            self.assertEqual(r.bank04_writes[0]["pc"], "0x800a408", name)
            self.assertEqual(len(r.gate_reads), 2, name)
            self.assertFalse(r.gate_writes, name)

    def test_f_flag_path_is_not_a_branch(self):
        r = self.res["r35_flag1"]
        self.assertEqual(
            r.gate_writes,
            [{"pc": "0x800a4a6", "value": 1},
             {"pc": "0x800a4b4", "value": 0}],
        )
        self.assertEqual(len(r.gate_reads), 2)
        self.assertEqual(r.frame_ready_before, 0)
        self.assertEqual(r.frame_ready_after_ingress, 1)
        # The flag=1 variant differs only in the immediate flag-write blocks.
        diff = set(r.block_path) ^ set(self.res["r35"].block_path)
        self.assertEqual(diff, {0x0800A466, 0x0800A4A4, 0x0800A4B4})


if __name__ == "__main__":
    unittest.main()
