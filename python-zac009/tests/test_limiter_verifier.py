#!/usr/bin/env python3
"""Offline tamper-resistance tests for the Track B limiter verifier."""
import csv
import importlib.util
import shutil
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "python-zac009/tools/verify_limiter_citations.py"
DOC = REPO / "python-zac009/docs/limiter-analysis.md"
CIT = REPO / "python-zac009/docs/limiter-citations.csv"
CAND = REPO / "python-zac009/docs/limiter-candidates.csv"

spec = importlib.util.spec_from_file_location("verify_limiter_citations", TOOL)
vl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vl)


class LimiterVerifierTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.v = vl.Verifier(check_pins=True)
        with CIT.open(newline="") as fh:
            cls.cit_rows = list(csv.DictReader(fh))
        with CAND.open(newline="") as fh:
            cls.cand_rows = list(csv.DictReader(fh))

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="limiter-verify-"))

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def _copy(self, src, name, transform=None):
        dst = self.tmp / name
        if src.suffix == ".csv":
            with src.open(newline="") as fh:
                rows = list(csv.DictReader(fh))
                fields = list(rows[0].keys())
            if transform:
                transform(rows)
            with dst.open("w", newline="") as fh:
                w = csv.DictWriter(fh, fieldnames=fields)
                w.writeheader()
                w.writerows(rows)
        else:
            dst.write_text(transform(src.read_text()) if transform else src.read_text())
        return dst

    def test_full_check_passes(self):
        msg = self.v.check_all()
        self.assertTrue(msg.startswith("OK: 172 limiter citation checks + 36 candidate rows"))

    def test_pins_count(self):
        self.assertEqual(len(vl.PINS), 10)
        self.assertEqual(self.v.pin_check, 10)

    def test_tampered_citation_fails(self):
        def bad(rows):
            rows[0]["expected"] = "deadbeef"
        c = self._copy(CIT, "citations.csv", bad)
        with self.assertRaises(vl.VerifyError):
            self.v.check_all(doc_path=DOC, cit_path=c, cand_path=CAND)

    def test_verified_runtime_rejected(self):
        def bad(rows):
            rows[0]["status"] = "VERIFIED_RUNTIME"
        cand = self._copy(CAND, "candidates.csv", bad)
        with self.assertRaises(vl.VerifyError):
            self.v.check_all(doc_path=DOC, cit_path=CIT, cand_path=cand)

    def test_unknown_evidence_ref_rejected(self):
        def bad(rows):
            rows[0]["evidence"] = "L-NOPE-999"
        cand = self._copy(CAND, "candidates.csv", bad)
        with self.assertRaises(vl.VerifyError):
            self.v.check_all(doc_path=DOC, cit_path=CIT, cand_path=cand)

    def test_missing_candidate_in_doc_fails(self):
        target = self.cand_rows[-1]["candidate_id"]
        doc = self._copy(DOC, "analysis.md", lambda t: t.replace(target, "REMOVED"))
        with self.assertRaises(vl.VerifyError):
            self.v.check_all(doc_path=doc, cit_path=CIT, cand_path=CAND)

    def test_unknown_doc_citation_fails(self):
        doc = self._copy(DOC, "analysis.md", lambda t: t + "\nsee L-ZZZ-99\n")
        with self.assertRaises(vl.VerifyError):
            self.v.check_all(doc_path=doc, cit_path=CIT, cand_path=CAND)

    def test_cli_check_exit_zero(self):
        self.assertEqual(vl.main(["--check"]), 0)


if __name__ == "__main__":
    unittest.main()
