#!/usr/bin/env python3
"""Regression tests on the 60 s passive USART2 cold-boot capture (offline only).

Fixture: ``usart2-decoder/fixtures/coldboot-60s-20261231.sr``
(sha256 208496bda11d4c8fc06d77f302a738a242a3bbfaf930e098b7fc383693e8f33f,
60 s @ 2 MS/s, ch0 = MCU->DSP PA2, ch1 = DSP->MCU PA3, probes clipped).

The test only reads the capture and checked-in backup snapshots. No serial
port, HID device or network access happens here.
"""
from __future__ import annotations

import hashlib
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DECODER_DIR = ROOT / "usart2-decoder"
if str(DECODER_DIR) not in sys.path:
    sys.path.insert(0, str(DECODER_DIR))

import boot_decode  # noqa: E402

CAPTURE = DECODER_DIR / "fixtures" / "coldboot-60s-20261231.sr"
CAPTURE_SHA256 = "208496bda11d4c8fc06d77f302a738a242a3bbfaf930e098b7fc383693e8f33f"
BANK04_SHA256 = "ad136ef3e73b0ef005a851f5d73f1456116a403ab9af01adae1e21f6786ca04c"

EXPECTED_PHASES = [
    ("handshake_retry", 196, 4.9378, 11.7730, None),
    ("mode_apply", 3, 12.0715, 12.2545, 4),
    ("bulk_prologue", 2, 12.3398, 12.3685, None),
    ("bulk_sweep", 360, 12.3973, 24.9814, None),
    ("bulk_epilogue", 1, 25.0164, 25.0164, None),
    ("mode_apply", 3, 25.3036, 25.4868, 2),
    ("steady_resend", 937, 25.5778, 59.9768, None),
]

EXPECTED_GLOBALS_TRANSITIONS = [
    # index, time, rec, flag, data  (the group-9 frames outside the steady loop)
    (196, 12.0715, 1, 0, "0000190000320000"),   # gate closed (G1[6]=0)
    (197, 12.1693, 0, 0, "0400030000000000"),   # G0: mode 0x04
    (198, 12.2545, 1, 0, "4200190000320100"),   # gate restored
    (199, 12.3398, 1, 1, "0000190000320000"),   # bulk prologue, flag=1
    (200, 12.3685, 0, 1, "0400030000000000"),
    (561, 25.0164, 1, 1, "4200190000320100"),   # bulk epilogue, flag=1
    (562, 25.3036, 1, 0, "0000190000320000"),   # mode apply #2: gate closed
    (563, 25.4014, 0, 0, "0200030000000000"),   # G0: mode 0x02
    (564, 25.4868, 1, 0, "4200190000320100"),
]


class BootCaptureRegressionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.summary = boot_decode.decode_capture(str(CAPTURE))
        cls.tx = boot_decode.decode_tx_frames(str(CAPTURE))
        cls.recs = boot_decode.bank04_records(cls.tx)

    # -- capture identity / geometry -------------------------------------
    def test_fixture_sha256_and_geometry(self):
        self.assertEqual(boot_decode.sha256_file(str(CAPTURE)), CAPTURE_SHA256)
        src = self.summary["source"]
        self.assertEqual(src["sha256"], CAPTURE_SHA256)
        self.assertEqual(src["samplerate_hz"], 2_000_000)
        self.assertEqual(src["samples"], 120_000_000)
        self.assertAlmostEqual(src["duration_s"], 60.0, places=3)

    # -- frame counts ------------------------------------------------------
    def test_tx_frames(self):
        tx = self.summary["tx"]
        self.assertEqual(tx["frames"], 1502)
        self.assertEqual(tx["xor_ok"], 1502)
        self.assertEqual(tx["partials"], 0)
        self.assertAlmostEqual(tx["first_t"], 4.937807, places=4)
        self.assertAlmostEqual(tx["last_t"], 59.976797, places=4)
        self.assertTrue(all(f["xor_ok"] for f in self.tx))

    def test_rx_frames_and_eras(self):
        rx = self.summary["rx"]
        self.assertEqual(rx["frames"], 1254)
        self.assertEqual(rx["marker_ok"], 1254)
        self.assertEqual(rx["partials"], 1)
        eras = rx["eras"]
        self.assertEqual([(e["signature"], e["count"]) for e in eras],
                         [("zero14", 356), ("data14", 898)])
        self.assertAlmostEqual(eras[0]["t0"], 11.7760, places=3)
        self.assertAlmostEqual(eras[0]["t1"], 25.5077, places=3)
        self.assertAlmostEqual(eras[1]["t0"], 25.5996, places=3)
        self.assertAlmostEqual(eras[1]["t1"], 59.9478, places=3)
        self.assertEqual(rx["status_values"], ["0x%02x" % s for s in range(0x30, 0x40)])

    # -- boot phase structure ---------------------------------------------
    def test_phase_sequence(self):
        got = [(p["name"], p["count"], round(p["t0"], 4), round(p["t1"], 4),
                p.get("mode")) for p in self.summary["phases"]]
        self.assertEqual(got, EXPECTED_PHASES)

    def test_phase_periods(self):
        periods = {p["name"]: p["period_ms_median"] for p in self.summary["phases"]
                   if p["period_ms_median"] is not None}
        self.assertAlmostEqual(periods["handshake_retry"], 35.053, places=2)
        self.assertAlmostEqual(periods["bulk_sweep"], 35.053, places=2)
        self.assertAlmostEqual(periods["steady_resend"], 36.755, places=2)

    def test_gaps(self):
        gaps = self.summary["gaps"]
        big = [g for g in gaps if g["gap_ms"] > 150]
        self.assertEqual([round(g["gap_ms"], 1) for g in big], [298.5, 287.2])
        self.assertEqual([g["after_index"] for g in big], [195, 561])
        self.assertEqual([g["from"] for g in big], [11.773, 25.0164])

    # -- group 9 global frames --------------------------------------------
    def test_globals_outside_steady_loop(self):
        got = [(g["index"], round(g["time"], 4), g["rec"], g["flag"], g["data"])
               for g in self.summary["globals_frames"]]
        self.assertEqual(got, EXPECTED_GLOBALS_TRANSITIONS)

    def test_global_gate_semantics(self):
        # gated G1 frame: byte 6 (G1[6]) == 0 and byte 0 forced to 0 -> 00 00 .. 00
        for g in self.summary["globals_frames"]:
            if g["rec"] != 1:
                continue
            data = bytes.fromhex(g["data"])
            self.assertEqual(data[6], g["gate_byte"])
            if g["gate_byte"] == 0:
                self.assertEqual(data[:2], b"\x00\x00")
                self.assertEqual(data[6:], b"\x00\x00")
            else:
                self.assertEqual(data, bytes.fromhex("4200190000320100"))

    # -- flag byte ---------------------------------------------------------
    def test_flag_byte_window(self):
        flagged = {i for i, f in enumerate(self.tx) if f["flag"] == 1}
        # flag=1 covers bulk prologue (199-200), the 360-record sweep (201-560)
        # and the bulk epilogue (561); everything else has flag=0.
        self.assertEqual(flagged, set(range(199, 562)))
        self.assertTrue(all(f["flag"] == 0 for i, f in enumerate(self.tx)
                            if i < 199 or i > 561))

    def test_steady_loop_payload(self):
        steady = self.tx[565:]
        self.assertEqual(len(steady), 937)
        for f in steady:
            self.assertEqual((f["group"], f["p3"], f["flag"]), (9, 1, 0))
            self.assertEqual(bytes(f["data"]).hex(), "4200190000320100")

    # -- Bank04 reconstruction --------------------------------------------
    def test_bank04_complete_and_hash(self):
        bank = self.summary["bank04"]
        self.assertTrue(bank["complete"])
        self.assertEqual(bank["blocks"], 10)
        self.assertEqual(bank["records_per_block"], 36)
        self.assertEqual(bank["records"], 360)
        self.assertEqual(bank["bytes"], 2880)
        self.assertEqual(bank["sha256"], BANK04_SHA256)
        raw = boot_decode.bank04_bytes(self.tx)
        self.assertEqual(len(raw), 2880)
        self.assertEqual(hashlib.sha256(raw).hexdigest(), BANK04_SHA256)

    def test_bank04_sweep_order(self):
        sweep = [(i, f["p2"], f["p3"]) for i, f in enumerate(self.tx)
                 if f["group"] == 4 and f["flag"] == 1]
        self.assertEqual(len(sweep), 360)
        self.assertEqual([(b, r) for _i, b, r in sweep],
                         [(b, r) for b in range(10) for r in range(36)])
        self.assertEqual([i for i, _b, _r in sweep], list(range(201, 561)))

    def test_bank04_block_uniformity(self):
        # blocks 0..7 and 9 differ only in the per-block identity records 33/34;
        # block 8 is a different EQ shape (documented H9 in r00-r30-eq-analysis.md).
        def diffs(b):
            return [r for r in range(36) if self.recs[(b, r)] != self.recs[(0, r)]]
        for b in (1, 2, 3, 5, 6, 9):
            self.assertEqual(diffs(b), [33, 34], "block %d" % b)
        self.assertEqual(diffs(4), [33])
        self.assertEqual(diffs(7), [34])
        self.assertEqual(len(diffs(8)), 35)
        self.assertEqual(self.recs[(7, 33)].hex(), "6400000000000000")

    # -- comparison against the existing HID/EEPROM backups ---------------
    def test_bank04_matches_mode4_preset(self):
        preset = (ROOT / "preset-mode4" / "bank-04.bin").read_bytes()
        self.assertEqual(len(preset), 2960)  # 10 x 296 B (37 records)
        diffs = [(b, r) for b in range(10) for r in range(36)
                 if preset[b * 296 + r * 8:b * 296 + r * 8 + 8] != self.recs[(b, r)]]
        self.assertEqual(diffs, [(7, 33)])
        self.assertEqual(preset[7 * 296 + 33 * 8:7 * 296 + 33 * 8 + 8].hex(),
                         "6464646464646464")

    def test_bank04_matches_hid_block7_readback(self):
        path = (ROOT / "test-009-G0-20261223T142325Z" / "bank04_block7_before.bin")
        if not path.is_file():
            self.skipTest("block-7 HID readback not present in this checkout")
        block7 = path.read_bytes()
        self.assertEqual(len(block7), 296)
        for r in range(36):
            self.assertEqual(block7[r * 8:r * 8 + 8], self.recs[(7, r)], "rec %d" % r)

    def test_bank04_differs_from_mode02_export(self):
        # export-01 is a different device configuration snapshot (mode 02),
        # so only a small fraction of records can coincidentally agree.
        export = (ROOT / "python-zac009" / "export-01" / "bank-04.bin").read_bytes()
        self.assertEqual(len(export), 2960)
        same = sum(1 for b in range(10) for r in range(36)
                   if export[b * 296 + r * 8:b * 296 + r * 8 + 8] == self.recs[(b, r)])
        self.assertEqual(same, 39)
        self.assertNotEqual(export, boot_decode.bank04_bytes(self.tx))


if __name__ == "__main__":
    unittest.main()
