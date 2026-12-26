#!/usr/bin/env python3
"""Tests for python-zac009/tools/verify_time_alignment_citations.py.

Stdlib-only unittest suite.  Fixture tests monkeypatch the verifier's doc paths
to temporary CSVs/reports while re-deriving every row from the real pinned
artifacts under the repository root.
"""
from __future__ import annotations

import contextlib
import csv
import importlib.util
import io
import re
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "python-zac009" / "tools" / "verify_time_alignment_citations.py"
FIELDS = [
    "cite_id", "claim_id", "kind", "source", "locator",
    "enclosing_function", "expected", "refs_or_note", "label",
]
SYNTH_FIELDS = FIELDS + ["track"]


def load_verifier():
    spec = importlib.util.spec_from_file_location("verify_ta_citations_test", TOOL)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def read_real_row(path: Path, cite_id: str) -> dict[str, str]:
    with path.open(newline="") as fh:
        for row in csv.DictReader(fh):
            if row["cite_id"] == cite_id:
                return {f: row[f] for f in FIELDS}
    raise AssertionError(f"{cite_id} not in {path}")


def write_rows(path: Path, rows: list[dict[str, str]], fields=FIELDS):
    with path.open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=fields, lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({f: r.get(f, "") for f in fields})


class VerifierFixture(unittest.TestCase):
    mod = None

    @classmethod
    def setUpClass(cls):
        cls.mod = load_verifier()
        cls.real_a = REPO / "python-zac009" / "docs" / "time-alignment-track-a-citations.csv"
        cls.real_b = REPO / "python-zac009" / "docs" / "time-alignment-track-b-citations.csv"
        cls.good_a = [
            read_real_row(cls.real_a, "A-PIN-01"),
            read_real_row(cls.real_a, "A-R31-01"),
            read_real_row(cls.real_a, "A-STR-08"),
            read_real_row(cls.real_a, "A-T108-M01"),
        ]
        cls.good_b = [
            read_real_row(cls.real_b, cid)
            for cid in [
                "B-PIN-01", "B-001", "B-022", "B-028-0", "B-046",
                "B-063", "B-079", "B-149", "B-230",
            ]
        ]
        cls.good_b += [
            {
                "cite_id": "B-900", "claim_id": "GHIDRA-TEST", "kind": "ghidra",
                "source": "verified-run/evidence/ghidra_functions.csv",
                "locator": "entry 080000ec; field name",
                "enclosing_function": "", "expected": "FUN_080000ec",
                "refs_or_note": "synthetic fixture ghidra row", "label": "VERIFIED_STATIC",
            },
            {
                "cite_id": "B-901", "claim_id": "GHIDRA-ABSENT-TEST", "kind": "ghidra_absent",
                "source": "verified-run/evidence/ghidra_functions.csv",
                "locator": "entries deadbeef cafe0000",
                "enclosing_function": "", "expected": "0",
                "refs_or_note": "synthetic fixture absence row", "label": "VERIFIED_STATIC",
            },
        ]

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.docs = Path(self.tmp.name) / "docs"
        self.docs.mkdir()
        self.saved = {
            "DOCS": self.mod.DOCS,
            "TRACK_A_CSV": self.mod.TRACK_A_CSV,
            "TRACK_B_CSV": self.mod.TRACK_B_CSV,
            "SYNTH_CSV": self.mod.SYNTH_CSV,
            "ANALYSIS_DOC": self.mod.ANALYSIS_DOC,
            "HARDWARE_PLAN": self.mod.HARDWARE_PLAN,
            "GROUPS": self.mod.GROUPS,
            "PINNED_OUT_OF_REPO": self.mod.PINNED_OUT_OF_REPO,
            "preflight": self.mod.preflight,
        }
        self.mod.DOCS = self.docs
        self.mod.TRACK_A_CSV = self.docs / "time-alignment-track-a-citations.csv"
        self.mod.TRACK_B_CSV = self.docs / "time-alignment-track-b-citations.csv"
        self.mod.SYNTH_CSV = self.docs / "time-alignment-citations.csv"
        self.mod.ANALYSIS_DOC = self.docs / "time-alignment-analysis.md"
        self.mod.HARDWARE_PLAN = self.docs / "time-alignment-hardware-validation-plan.md"
        self.a_rows = [dict(r) for r in self.good_a]
        self.b_rows = [dict(r) for r in self.good_b]
        self.write_tracks()
        self.set_groups(self.a_rows, self.b_rows)
        self.write_doc(self.valid_doc())
        self.mod.HARDWARE_PLAN.write_text(
            "# Future validation plan\n\nNOT EXECUTED\nPENDING OPERATOR APPROVAL\n"
        )
        # Row-level fixture tests do not need the 39 MB preflight on every call;
        # preflight itself is tested explicitly below.
        self.mod.preflight = lambda: []

    def tearDown(self):
        for k, v in self.saved.items():
            setattr(self.mod, k, v)
        self.tmp.cleanup()

    # ---- helpers ---------------------------------------------------------
    def write_tracks(self):
        write_rows(self.mod.TRACK_A_CSV, self.a_rows)
        write_rows(self.mod.TRACK_B_CSV, self.b_rows)

    def set_groups(self, a_rows, b_rows):
        self.mod.GROUPS = [
            ("A", [("A", r["cite_id"]) for r in a_rows]),
            ("B", [("B", r["cite_id"]) for r in b_rows]),
        ]

    def run_main(self, argv):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                rc = self.mod.main(list(argv))
            except SystemExit as exc:
                rc = int(exc.code or 0)
        return rc, out.getvalue(), err.getvalue()

    def emit(self):
        rc, out, err = self.run_main(["--emit"])
        self.assertEqual(rc, 0, (out, err))
        return out

    def valid_doc(self):
        ids = [r["cite_id"] for r in self.a_rows] + [r["cite_id"] for r in self.b_rows]
        cites = " ".join(f"[{cid}]" for cid in ids)
        return f"""# Time Alignment static analysis fixture

Strictly static; no hardware; NOT EXECUTED.

Pins: VERIFIED_STATIC, HYPOTHESIS, UNKNOWN. PXE-DSP AV1.08 is PENDING/BLOCKED.

### H1 Candidate A
Rank: 1
Rationale: address 0x0800a3f8 and [B-046].
Falsifier: [B-063] would refute if nonzero.
Confidence: VERIFIED_STATIC

### H2 Candidate B
Rank: 2
Rationale: address 0x080081f0 and [B-001].
Falsifier: [B-028-0] would refute.
Confidence: HYPOTHESIS

### H3 Candidate C
Rank: 3
Rationale: address 0x4b1740 and [A-R31-01].
Falsifier: no runtime proof yet [A-PIN-01].
Confidence: UNKNOWN

## PENDING ITEMS
- Hardware validation not executed.

## ERRATA (append-only)
- None yet.

## Citation appendix
{cites}
"""

    def write_doc(self, text):
        self.mod.ANALYSIS_DOC.write_text(text)

    def check_fail(self, argv=None):
        rc, out, err = self.run_main(argv or ["--check"])
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL:", out)
        return out

    def check_ok(self, argv=None):
        rc, out, err = self.run_main(argv or ["--check"])
        self.assertEqual(rc, 0, (out, err))
        return out

    def n_total(self):
        return len(self.a_rows) + len(self.b_rows)

    # ---- composition / --emit / --check ---------------------------------
    def test_emit_check_and_exact_final_lines(self):
        out = self.emit()
        self.assertRegex(
            out.strip(),
            rf"^wrote .*time-alignment-citations\.csv \({self.n_total()} rows\)$",
        )
        self.assertTrue(self.mod.SYNTH_CSV.exists())
        # default and --check agree
        out_default = self.check_ok([])
        self.assertEqual(out_default.splitlines()[-1], f"OK: {self.n_total()} citations verified")
        out_check = self.check_ok(["--check"])
        self.assertEqual(out_check.splitlines()[-1], f"OK: {self.n_total()} citations verified")
        # idempotent re-emit
        out2 = self.emit()
        self.assertEqual(out.strip(), out2.strip())

    def test_emit_refuses_to_overwrite_different_bytes(self):
        self.emit()
        before = self.mod.SYNTH_CSV.read_bytes()
        tampered = before + b'C-ZZZ,CLAIM,sha,verified-run/input/flash_64k.bin,sha256,,0,,VERIFIED_STATIC\n'
        self.mod.SYNTH_CSV.write_bytes(tampered)
        rc, out, _ = self.run_main(["--emit"])
        self.assertEqual(rc, 1)
        self.assertFalse(out.startswith("wrote "))
        self.assertIn("FAIL:", out)
        self.assertEqual(self.mod.SYNTH_CSV.read_bytes(), tampered)

    def test_check_requires_synthesis_csv_and_row_equality(self):
        rc, out, _ = self.run_main(["--check"])
        self.assertEqual(rc, 1)
        self.assertIn("CSV missing", out)
        self.emit()
        # tamper expected cell in synthesis -> fail
        with self.mod.SYNTH_CSV.open(newline="") as fh:
            rows = list(csv.DictReader(fh))
        rows[0]["expected"] = "0" * 64
        write_rows(self.mod.SYNTH_CSV, rows, SYNTH_FIELDS)
        out = self.check_fail(["--check"])
        self.assertIn("differs from per-track composition", out)

    def test_groups_validation_fail_closed(self):
        self.mod.GROUPS = [("A", [("A", self.a_rows[0]["cite_id"])])]
        rc, out, _ = self.run_main(["--emit"])
        self.assertEqual(rc, 1)
        self.assertIn("GROUPS does not cover", out)
        # duplicate member
        self.set_groups(self.a_rows, self.b_rows)
        self.mod.GROUPS = [
            ("A", [("A", r["cite_id"]) for r in self.a_rows] * 2),
            ("B", [("B", r["cite_id"]) for r in self.b_rows]),
        ]
        rc, out, _ = self.run_main(["--emit"])
        self.assertEqual(rc, 1)
        self.assertIn("GROUPS duplicate member", out)
        # unknown member id
        self.mod.GROUPS = [
            ("A", [("A", r["cite_id"]) for r in self.a_rows] + [("A", "A-NOPE")]),
            ("B", [("B", r["cite_id"]) for r in self.b_rows]),
        ]
        rc, out, _ = self.run_main(["--emit"])
        self.assertEqual(rc, 1)
        self.assertIn("GROUPS references missing", out)

    # ---- audit-tracks ----------------------------------------------------
    def test_audit_tracks_specs_and_counts(self):
        self.emit()
        rc, out, _ = self.run_main(["--audit-tracks"])
        self.assertEqual(rc, 0, out)
        self.assertEqual(out.splitlines()[-1], f"OK: {self.n_total()} citations verified")
        self.assertIn(f"TRACK A: OK: {len(self.a_rows)} citations verified", out)
        self.assertIn(f"TRACK B: OK: {len(self.b_rows)} citations verified", out)
        rc, out, _ = self.run_main(["--audit-tracks", "A"])
        self.assertEqual(rc, 0, out)
        self.assertEqual(out.splitlines()[-1], f"OK: {len(self.a_rows)} citations verified")
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 0, out)
        self.assertEqual(out.splitlines()[-1], f"OK: {len(self.b_rows)} citations verified")
        rc, out, _ = self.run_main(["--audit-tracks", "all"])
        self.assertEqual(rc, 0, out)
        self.assertEqual(out.splitlines()[-1], f"OK: {self.n_total()} citations verified")
        rc, out, err = self.run_main(["--audit-tracks", "Z"])
        self.assertEqual(rc, 2)
        self.assertIn("usage", err)

    def test_audit_tracks_works_without_synthesis_for_ab_but_fails_c(self):
        rc, out, _ = self.run_main(["--audit-tracks", "A,B"])
        self.assertEqual(rc, 0, out)
        rc, out, _ = self.run_main(["--audit-tracks", "C"])
        self.assertEqual(rc, 1)
        self.assertIn("FAIL", out)
        # empty C suffix succeeds once synthesis exists
        self.emit()
        rc, out, _ = self.run_main(["--audit-tracks", "C"])
        self.assertEqual(rc, 0, out)
        self.assertEqual(out.splitlines()[-1], "OK: 0 citations verified")

    def test_audit_tracks_missing_track_csv_and_crosscheck(self):
        self.mod.TRACK_B_CSV.unlink()
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.assertIn("FAIL", out)
        self.write_tracks()
        self.emit()
        with self.mod.SYNTH_CSV.open(newline="") as fh:
            rows = list(csv.DictReader(fh))
        rows[0]["expected"] = "0" * 64
        write_rows(self.mod.SYNTH_CSV, rows, SYNTH_FIELDS)
        rc, out, _ = self.run_main(["--audit-tracks", "A"])
        self.assertEqual(rc, 1)
        self.assertIn("synthesis A", out)

    def test_audit_tracks_fails_on_malformed_synthesis_header(self):
        # Contract §6.2 fail-closed: a malformed synthesis CSV must fail the
        # synthesis cross-check for A/B and the C audit, not be silently ignored.
        self.emit()
        self.mod.SYNTH_CSV.write_text("wrong,header\nfoo,bar\n", encoding="utf-8")
        rc, out, _ = self.run_main(["--audit-tracks", "A"])
        self.assertEqual(rc, 1, out)
        self.assertIn("unexpected columns", out)
        self.assertNotIn("TRACK A: OK", out)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1, out)
        self.assertIn("unexpected columns", out)
        rc, out, _ = self.run_main(["--audit-tracks", "C"])
        self.assertEqual(rc, 1, out)
        self.assertIn("unexpected columns", out)
        self.assertIn("TRACK C: FAIL", out)
        self.check_fail(["--check"])

    def test_audit_tracks_fails_on_duplicate_synthesis_rows(self):
        # Duplicate cite_ids (even C suffix rows) must fail --audit-tracks C
        # and the A/B cross-check exactly as --check does (§1.1, §6.2).
        self.emit()
        with self.mod.SYNTH_CSV.open(newline="") as fh:
            rows = list(csv.DictReader(fh))
        dup = {
            "cite_id": "C-DUP", "claim_id": "SYNTH-DUP", "kind": "absent_refs",
            "source": "verified-run/evidence/listing.tsv",
            "locator": "refs regex deadbeefdeadbeef",
            "enclosing_function": "", "expected": "0",
            "refs_or_note": "synthetic duplicate C row", "label": "HYPOTHESIS",
            "track": "C",
        }
        rows.extend([dict(dup), dict(dup)])
        write_rows(self.mod.SYNTH_CSV, rows, SYNTH_FIELDS)
        rc, out, _ = self.run_main(["--audit-tracks", "C"])
        self.assertEqual(rc, 1, out)
        self.assertIn("duplicate cite_id C-DUP", out)
        self.assertNotIn("TRACK C: OK", out)
        rc, out, _ = self.run_main(["--audit-tracks", "A"])
        self.assertEqual(rc, 1, out)
        self.assertIn("duplicate cite_id C-DUP", out)
        self.check_fail(["--check"])

    def test_ref_tokens_case_insensitive_and_wrong_ref_fails(self):
        # §3 refs_or_note addr:TYPE tokens are matched case-insensitively ...
        self.assertEqual(self.mod._ref_tokens("refs 0800ad2c:read"), ["0800ad2c:read"])
        self.assertEqual(self.mod._ref_tokens("refs 0800AD2C:READ"), ["0800ad2c:read"])
        self.assertEqual(
            self.mod._ref_tokens("refs 20000ea0:Data"), ["20000ea0:data"]
        )
        # ... and a real row with a wrong ref token must FAIL (B-046 idx 4
        # carries a lowercase 'refs 20000ea0:data' note).
        self.assertIn("B-046", self.good_b[4]["cite_id"])
        self.assertEqual(
            self.mod._ref_tokens(self.good_b[4]["refs_or_note"]), ["20000ea0:data"]
        )
        out = self.mutate_b_and_fail(4, refs_or_note="refs deadbeef:data")
        self.assertIn("deadbeef:data", out)
        self.write_tracks()
        # wrong TYPE for the real address also fails
        out = self.mutate_b_and_fail(4, refs_or_note="refs 20000ea0:write")
        self.assertIn("20000ea0:write", out)
        self.write_tracks()

    def test_c_rows_allowed_and_validated(self):
        base_rows = self.a_rows + self.b_rows
        c_row = {
            "cite_id": "C-001", "claim_id": "SYNTH-TEST", "kind": "absent_refs",
            "source": "verified-run/evidence/listing.tsv",
            "locator": "refs regex deadbeefdeadbeef",
            "enclosing_function": "", "expected": "0",
            "refs_or_note": "synthetic C row", "label": "HYPOTHESIS",
        }
        rows = [dict(r, track="A") for r in self.a_rows] + [
            dict(r, track="B") for r in self.b_rows
        ] + [dict(c_row, track="C")]
        write_rows(self.mod.SYNTH_CSV, rows, SYNTH_FIELDS)
        out = self.check_ok(["--check"])
        self.assertEqual(out.splitlines()[-1], f"OK: {len(rows)} citations verified")
        rc, out, _ = self.run_main(["--audit-tracks", "all"])
        self.assertEqual(rc, 0, out)
        self.assertIn("TRACK C: OK: 1 citations verified", out)
        # C row with a kind outside C's allowed set fails
        bad = dict(c_row, kind="bytes", locator="offset 0x0; len 1", expected="00")
        rows[-1] = dict(bad, track="C")
        write_rows(self.mod.SYNTH_CSV, rows, SYNTH_FIELDS)
        out = self.check_fail()
        self.assertIn("kind 'bytes' not allowed in partition C", out)
        # C row with absolute source fails partition source rule
        bad2 = dict(c_row, source="/home/xdien/zac-chs-re-ghidra/DCP680.exe")
        rows[-1] = dict(bad2, track="C")
        write_rows(self.mod.SYNTH_CSV, rows, SYNTH_FIELDS)
        out = self.check_fail()
        self.assertIn("absolute source", out)

    def test_partition_prefix_kind_duplicate_and_source_rules(self):
        # wrong prefix in B CSV
        bad = [dict(r) for r in self.b_rows]
        bad[0]["cite_id"] = "X-BAD"
        write_rows(self.mod.TRACK_B_CSV, bad)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.assertIn("must match ^B-", out)
        # kind outside B allowed set
        bad = [dict(r) for r in self.b_rows]
        bad[0]["kind"] = "pe"
        write_rows(self.mod.TRACK_B_CSV, bad)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.assertIn("kind 'pe' not allowed in partition B", out)
        # absolute sha source in B rejected
        bad = [dict(r) for r in self.b_rows]
        bad[0]["source"] = "/home/xdien/zac-chs-re-ghidra/DCP680.exe"
        write_rows(self.mod.TRACK_B_CSV, bad)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.assertIn("absolute source", out)
        # duplicate cite_id
        bad = [dict(r) for r in self.b_rows]
        bad.append(dict(bad[0]))
        write_rows(self.mod.TRACK_B_CSV, bad)
        self.set_groups(self.a_rows, bad)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.assertIn("duplicate cite_id", out)
        # bad label
        bad = [dict(r) for r in self.b_rows]
        bad[0]["label"] = "MAYBE"
        write_rows(self.mod.TRACK_B_CSV, bad)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.assertIn("invalid label", out)

    # ---- per-kind negative re-derivation tests ---------------------------
    def mutate_b_and_fail(self, idx, **changes):
        rows = [dict(r) for r in self.good_b]
        rows[idx].update(changes)
        write_rows(self.mod.TRACK_B_CSV, rows)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL:", out)
        return out

    def test_instr_mismatch_cases(self):
        idx = 4  # B-046
        self.assertIn("B-046", self.good_b[idx]["cite_id"])
        cases = [
            {"locator": "line 1; addr 0800ab7a"},
            {"expected": "ldrh.w r3,[r2,#0xfb]"},
            {"enclosing_function": "0800a000"},
            {"refs_or_note": "refs 20001340:READ; wrong token"},
            {"locator": "line 13469; addr 08000000"},
        ]
        for ch in cases:
            with self.subTest(ch=ch):
                self.mutate_b_and_fail(idx, **ch)
                self.write_tracks()

    def test_lit_and_bytes_mismatch_cases(self):
        # B-001 lit idx 1
        out = self.mutate_b_and_fail(1, expected="0x20000DA7")
        self.assertIn("B-001", out)
        self.write_tracks()
        # B-022 bytes idx 2
        out = self.mutate_b_and_fail(2, expected="00" * 8)
        self.assertIn("B-022", out)
        self.write_tracks()
        # bytes from in-repo export extract (B-028-0 idx 3) is allowed
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 0, out)
        # missing bytes source fails
        self.mutate_b_and_fail(3, source="python-zac009/no-such-file.bin")
        self.write_tracks()
        # addr assertion mismatch on flash bytes
        self.mutate_b_and_fail(2, locator="offset 0xc686; len 8; addr 0x0800c687")
        self.write_tracks()

    def test_decomp_xref_absent_strings_ghidra_mismatches(self):
        # decomp idx 8
        self.assertIn("B-230", self.good_b[8]["cite_id"])
        self.mutate_b_and_fail(8, expected="not in the file")
        self.write_tracks()
        self.mutate_b_and_fail(8, source="verified-run/evidence/decompiled/080073f8.txt")
        self.write_tracks()
        # xref idx 7
        self.mutate_b_and_fail(7, expected="08008086")
        self.write_tracks()
        # absent_refs idx 5 expected 0 instead of 8
        self.mutate_b_and_fail(5, expected="7")
        self.write_tracks()
        # strings_absent idx 6 expected 1
        self.mutate_b_and_fail(6, expected="1")
        self.write_tracks()
        # ghidra idx 9
        self.mutate_b_and_fail(9, expected="FUN_080000ed")
        self.write_tracks()
        # ghidra_absent idx 10 expected 1
        self.mutate_b_and_fail(10, expected="1")
        self.write_tracks()
        # ghidra_absent with an existing entry -> expected must be 1 -> fail
        self.mutate_b_and_fail(10, locator="entries 080000ec", expected="0")
        self.write_tracks()

    def test_ghidra_exact_case_match(self):
        # Contract §3: ghidra compares the exact cell value (no case folding).
        self.assertIn("B-900", self.good_b[9]["cite_id"])
        out = self.mutate_b_and_fail(9, expected="fun_080000ec")
        self.assertIn("B-900", out)
        self.write_tracks()
        out = self.mutate_b_and_fail(9, expected="FUN_080000EC")
        self.assertIn("B-900", out)
        self.write_tracks()

    def test_str_search_counts_empty_entries_and_unescape_order(self):
        # §4.2 single-pass unescape: an escaped backslash before n/r/t is not a
        # control character, while real escapes still decode.
        self.assertEqual(self.mod._unescape_expected(r"a\\nb"), "a\\nb")
        self.assertEqual(self.mod._unescape_expected(r"a\nb"), "a\nb")
        self.assertEqual(self.mod._unescape_expected(r"\t\r\\"), "\t\r\\")
        # §4.2 search counts every decoded entry where re.search matches,
        # including empty RT_STRING entries.
        blocks = self.mod.rt_string_blocks(self.mod.pe_bytes())
        empties = sum(1 for key in blocks for s in blocks[key] if re.search("^$", s))
        self.assertGreater(empties, 0)
        a_rows = [dict(r) for r in self.good_a]
        a_rows.append({
            "cite_id": "A-STR-EMPTY", "claim_id": "STR-EMPTY", "kind": "str",
            "source": "/home/xdien/zac-chs-re-ghidra/DCP680.exe",
            "locator": "search ^$; encoding utf-16le",
            "enclosing_function": "", "expected": str(empties),
            "refs_or_note": "", "label": "VERIFIED_STATIC",
        })
        write_rows(self.mod.TRACK_A_CSV, a_rows)
        self.set_groups(a_rows, self.b_rows)
        out = self.check_ok(["--audit-tracks", "A"])
        self.assertEqual(out.splitlines()[-1], f"OK: {len(a_rows)} citations verified")
        bad = [dict(r) for r in a_rows]
        bad[-1]["expected"] = str(empties + 1)
        write_rows(self.mod.TRACK_A_CSV, bad)
        self.set_groups(bad, self.b_rows)
        rc, out, _ = self.run_main(["--audit-tracks", "A"])
        self.assertEqual(rc, 1, out)
        self.assertIn("A-STR-EMPTY", out)

    def test_sha_mismatch_and_unpinned_absolute_source(self):
        # Replace B-PIN-01 with wrong sha
        rows = [dict(r) for r in self.good_b]
        rows[0]["expected"] = "0" * 64
        write_rows(self.mod.TRACK_B_CSV, rows)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.assertIn("sha256", out)
        self.write_tracks()
        # unpinned absolute source in B sha is caught by partition rule
        rows[0]["source"] = "/tmp/not-pinned.bin"
        write_rows(self.mod.TRACK_B_CSV, rows)
        rc, out, _ = self.run_main(["--audit-tracks", "B"])
        self.assertEqual(rc, 1)
        self.write_tracks()
        # A sha with wrong line count (use listing.tsv relative not allowed for A sha?
        # A sha allows pinned absolute or repo-relative? A source may be in-repo
        # relative per §4.3; put a bad-lines row in A.
        # Use a temporary A row on the repo-relative listing.tsv.
        a = [dict(r) for r in self.good_a]
        a.append({
            "cite_id": "A-LINES-TEST", "claim_id": "LINES", "kind": "sha",
            "source": "verified-run/evidence/listing.tsv",
            "locator": "sha256; lines", "enclosing_function": "",
            "expected": "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819 lines=999999",
            "refs_or_note": "", "label": "VERIFIED_STATIC",
        })
        write_rows(self.mod.TRACK_A_CSV, a)
        self.set_groups(a, self.b_rows)
        rc, out, _ = self.run_main(["--audit-tracks", "A"])
        self.assertEqual(rc, 1)
        self.assertIn("line count", out)
        write_rows(self.mod.TRACK_A_CSV, self.good_a)
        self.set_groups(self.good_a, self.good_b)

    # ---- preflight -------------------------------------------------------
    def test_preflight_fail_closed_on_missing_or_bad_pin(self):
        self.mod.preflight = self.saved["preflight"]
        saved = self.mod.PINNED_OUT_OF_REPO
        try:
            missing = str(Path(self.tmp.name) / "missing.bin")
            self.mod.PINNED_OUT_OF_REPO = {
                **saved,
                missing: {"sha256": "0" * 64, "bytes": 1, "lines": None},
            }
            rc, out, _ = self.run_main(["--emit"])
            self.assertEqual(rc, 1)
            self.assertIn("FAIL: pinned artifact missing", out)
            # bad pin on a tiny temp file with a known length
            tiny = Path(self.tmp.name) / "tiny.bin"
            tiny.write_bytes(b"x")
            self.mod.PINNED_OUT_OF_REPO = {
                **saved,
                str(tiny): {"sha256": "0" * 64, "bytes": 2, "lines": None},
            }
            rc, out, _ = self.run_main(["--emit"])
            self.assertEqual(rc, 1)
            self.assertIn("FAIL: pinned artifact", out)
            self.assertIn("size", out)
        finally:
            self.mod.PINNED_OUT_OF_REPO = saved

    # ---- --check-doc guards ---------------------------------------------
    def test_check_doc_passes_and_implies_rows(self):
        self.emit()
        rc, out, _ = self.run_main(["--check-doc"])
        self.assertEqual(rc, 0, out)
        self.assertIn("OK --check-doc", out)
        self.assertEqual(out.splitlines()[-1], f"OK: {self.n_total()} citations verified")

    def doc_fail(self, text):
        self.write_doc(text)
        out = self.check_fail(["--check-doc"])
        return out

    def test_check_doc_citation_presence_and_unknown(self):
        self.emit()
        doc = self.valid_doc()
        self.assertIn("report lacks citation", self.doc_fail(doc.replace("[B-046]", "")))
        self.assertIn("unknown id", self.doc_fail(doc + "\n[B-NOPE]\n"))
        self.assertIn("unknown id", self.doc_fail(doc + "\n[C-NOPE]\n"))

    def test_check_doc_hypothesis_structure(self):
        self.emit()
        doc = self.valid_doc()
        self.assertIn("ranked hypotheses numbering", self.doc_fail(doc.replace("### H3", "### H4")))
        self.assertIn("Rank", self.doc_fail(doc.replace("Rank: 2", "Order: 2")))
        self.assertIn("Falsifier", self.doc_fail(doc.replace("Falsifier: [B-028-0]", "Refute: [B-028-0]")))
        self.assertIn("hex address", self.doc_fail(doc.replace("0x080081f0", "address")))
        self.assertIn("Confidence line lacks", self.doc_fail(doc.replace("Confidence: HYPOTHESIS", "Confidence: MAYBE")))
        self.assertIn("at least three", self.doc_fail(doc.replace("### H3", "### Q3").replace("### H2", "### Q2")))

    def test_check_doc_required_tokens_and_files(self):
        self.emit()
        doc = self.valid_doc()
        for token in ["VERIFIED_STATIC", "HYPOTHESIS", "UNKNOWN", "PENDING ITEMS",
                      "PXE-DSP", "AV1.08", "PENDING/BLOCKED", "NOT EXECUTED"]:
            with self.subTest(token=token):
                text = doc.replace(token, "")
                if token == "HYPOTHESIS":
                    text = doc.replace("Confidence: HYPOTHESIS", "Confidence: VERIFIED_STATIC").replace(token, "", 1)
                self.assertIn("lacks required token", self.doc_fail(text))
        self.mod.HARDWARE_PLAN.write_text("NOT EXECUTED\n")
        self.assertIn("PENDING OPERATOR APPROVAL", self.doc_fail(doc))
        self.mod.HARDWARE_PLAN.unlink()
        self.assertIn("hardware plan missing", self.doc_fail(doc))

    def test_check_doc_name_and_bank03_guards(self):
        self.emit()
        doc = self.valid_doc()
        out = self.doc_fail(doc + "\nThe r31 field is Bluetooth.\n")
        self.assertIn("source-name token", out)
        # qualified is allowed
        self.write_doc(doc + "\nThe source name Bluetooth is provisional and unverified.\n")
        rc, out, _ = self.run_main(["--check-doc"])
        self.assertEqual(rc, 0, out)
        out = self.doc_fail(doc + "\nBank 03 is Time Alignment.\n")
        self.assertIn("Bank 03", out)
        self.write_doc(doc + "\nBank 03 is not assumed to be Time Alignment; unknown.\n")
        rc, out, _ = self.run_main(["--check-doc"])
        self.assertEqual(rc, 0, out)
        out = self.doc_fail(doc + "\nThis field is confirmed Time Alignment.\n")
        self.assertIn("confirmed Time Alignment", out)
        self.write_doc(doc + "\nThis field is not confirmed Time Alignment.\n")
        rc, out, _ = self.run_main(["--check-doc"])
        self.assertEqual(rc, 0, out)
        # missing append-only errata marker / section
        out = self.doc_fail(doc.replace("append-only", "note"))
        self.assertIn("append-only", out)
        out = self.doc_fail(doc.replace("ERRATA", "NOTES"))
        self.assertIn("ERRATA", out)

    def test_check_doc_pending_items_requires_heading(self):
        self.emit()
        doc = self.valid_doc()
        # Keep the words "PENDING ITEMS" in prose so the token check passes;
        # only the section heading is removed (contract §6.2 gap).
        text = doc.replace("## PENDING ITEMS", "## OPEN QUESTIONS")
        text = text.replace("Strictly static", "PENDING ITEMS remain open. Strictly static")
        out = self.doc_fail(text)
        self.assertIn("lacks a PENDING ITEMS section heading", out)
        self.assertNotIn("lacks required token 'PENDING ITEMS'", out)
        # Heading present but section empty -> still fail.
        empty = doc.replace(
            "## PENDING ITEMS\n- Hardware validation not executed.",
            "## PENDING ITEMS\n\n## ERRATA (append-only)",
        )
        self.assertIn("PENDING ITEMS section is empty", self.doc_fail(empty))

    def test_check_doc_errata_append_only_tied_to_header_or_section(self):
        self.emit()
        doc = self.valid_doc()
        # Keep "append-only" in prose so the old substring check would pass;
        # only the ERRATA header loses the append-only marking.
        text = doc.replace("## ERRATA (append-only)", "## ERRATA (notes)")
        text = text.replace("Strictly static", "Errata are append-only. Strictly static")
        out = self.doc_fail(text)
        self.assertIn("ERRATA section must be marked append-only", out)
        # append-only inside the ERRATA section body is accepted.
        good = doc.replace("## ERRATA (append-only)", "## ERRATA")
        good = good.replace("- None yet.", "- None yet. This section is append-only.")
        self.write_doc(good)
        rc, out, _ = self.run_main(["--check-doc"])
        self.assertEqual(rc, 0, out)


class VerifierRepoIntegration(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_verifier()

    def test_real_preflight_and_ab_audit(self):
        self.assertEqual(self.mod.preflight(), [])
        with (REPO / "python-zac009/docs/time-alignment-track-a-citations.csv").open(newline="") as fh:
            expected_a = sum(1 for _ in csv.DictReader(fh))
        with (REPO / "python-zac009/docs/time-alignment-track-b-citations.csv").open(newline="") as fh:
            expected_b = sum(1 for _ in csv.DictReader(fh))
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = self.mod.main(["--audit-tracks", "A,B"])
        self.assertEqual(rc, 0, out.getvalue())
        lines = out.getvalue().splitlines()
        self.assertIn(f"TRACK A: OK: {expected_a} citations verified", lines)
        self.assertIn(f"TRACK B: OK: {expected_b} citations verified", lines)
        self.assertEqual(lines[-1], f"OK: {expected_a + expected_b} citations verified")

    def test_track_b_evidence_pending_items_and_hw_plan_procedure(self):
        tb = (REPO / "python-zac009/docs/time-alignment-track-b-evidence.md").read_text(
            encoding="utf-8"
        )
        self.assertIn("## PENDING ITEMS", tb)
        hw = (
            REPO / "python-zac009/docs/time-alignment-hardware-validation-plan.md"
        ).read_text(encoding="utf-8")
        for token in (
            "NOT EXECUTED", "PENDING OPERATOR APPROVAL", "two-channel", "RCA",
            "pulse", "burst", "0 ms", "1 ms", "2 ms", "5 ms",
            "Restore the original value", "trigger", "Probe setup",
            "Expected waveform", "state capture/backup", "restore",
            "Only one probe",
        ):
            with self.subTest(token=token):
                self.assertIn(token, hw)

    def test_candidates_matrix_contract_and_h3_locality(self):
        docs = REPO / "python-zac009" / "docs"
        with (docs / "time-alignment-citations.csv").open(newline="") as fh:
            cite_ids = {r["cite_id"] for r in csv.DictReader(fh)}
        with (docs / "time-alignment-candidates.csv").open(newline="") as fh:
            reader = csv.DictReader(fh)
            fields = reader.fieldnames or []
            rows = list(reader)
        for col in (
            "candidate_id", "rank", "field", "address_space", "offset",
            "status", "disposition", "confidence", "falsifier", "evidence",
        ):
            self.assertIn(col, fields)
        self.assertEqual(
            [r["candidate_id"] for r in rows],
            [f"CAND-{i:02d}" for i in range(1, 9)],
        )
        self.assertEqual([r["rank"] for r in rows], [str(i) for i in range(1, 9)])
        vocab = {"VERIFIED_STATIC", "VERIFIED_RUNTIME", "RUNTIME_SUPPORTED_HYPOTHESIS",
                 "HYPOTHESIS", "UNKNOWN"}
        for row in rows:
            with self.subTest(candidate=row["candidate_id"]):
                for col in fields:
                    self.assertTrue(row[col].strip(), f"empty {col}")
                self.assertIn(row["confidence"], vocab)
                self.assertGreater(len(row["falsifier"].strip()), 20)
                evidence = [x.strip() for x in row["evidence"].split(",")]
                self.assertTrue(evidence)
                for cid in evidence:
                    self.assertIn(cid, cite_ids)
        analysis = (docs / "time-alignment-analysis.md").read_text(encoding="utf-8")
        start = analysis.index("### H3")
        end = analysis.index("\n## ", start)
        h3 = analysis[start:end]
        for cid in ("[B-012]", "[B-013]", "[B-014]", "[B-015]"):
            self.assertIn(cid, h3)

    def test_canonical_pe_and_str_vectors(self):
        # Exercise the two new-kind canonical vectors through a temp docs dir
        # but with the real preflight enabled.
        with tempfile.TemporaryDirectory() as td:
            docs = Path(td)
            mod = load_verifier()
            mod.preflight = lambda: []
            mod.DOCS = docs
            mod.TRACK_A_CSV = docs / "time-alignment-track-a-citations.csv"
            mod.TRACK_B_CSV = docs / "time-alignment-track-b-citations.csv"
            mod.SYNTH_CSV = docs / "time-alignment-citations.csv"
            a_rows = [
                {
                    "cite_id": "A-CODE", "claim_id": "CODE", "kind": "pe",
                    "source": "/home/xdien/zac-chs-re-ghidra/DCP680.exe",
                    "locator": "va 0x4b1740; len 7; disasm out/full_disasm.txt",
                    "enclosing_function": "FUN_004b1720",
                    "expected": "668b80681e0000 :: mov ax,WORD PTR [eax+0x1e68]",
                    "refs_or_note": "", "label": "VERIFIED_STATIC",
                },
                {
                    "cite_id": "A-DATA", "claim_id": "DATA", "kind": "pe",
                    "source": "/home/xdien/zac-chs-re-ghidra/DCP680.exe",
                    "locator": "va 0x7be310; len 8",
                    "enclosing_function": "", "expected": "0000000000002440",
                    "refs_or_note": "", "label": "VERIFIED_STATIC",
                },
                {
                    "cite_id": "A-STR-HIT", "claim_id": "STR", "kind": "str",
                    "source": "/home/xdien/zac-chs-re-ghidra/DCP680.exe",
                    "locator": "resid 6112; encoding utf-16le",
                    "enclosing_function": "", "expected": "English",
                    "refs_or_note": "", "label": "VERIFIED_STATIC",
                },
                {
                    "cite_id": "A-STR-ABS", "claim_id": "STRABS", "kind": "str",
                    "source": "/home/xdien/zac-chs-re-ghidra/DCP680.exe",
                    "locator": "search 延时|延迟|距离|时间校准; encoding utf-16le",
                    "enclosing_function": "", "expected": "0",
                    "refs_or_note": "", "label": "VERIFIED_STATIC",
                },
            ]
            write_rows(mod.TRACK_A_CSV, a_rows)
            write_rows(mod.TRACK_B_CSV, [])
            mod.GROUPS = [("A", [("A", r["cite_id"]) for r in a_rows])]
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                rc = mod.main(["--audit-tracks", "A"])
            self.assertEqual(rc, 0, out.getvalue())
            self.assertEqual(out.getvalue().splitlines()[-1], "OK: 4 citations verified")
            # tamper each canonical vector -> FAIL
            mutations = [
                (0, {"expected": "668b80681e0000 :: mov ax,WORD PTR [eax+0x1e69]"}),
                (1, {"expected": "0000000000002441"}),
                (2, {"expected": "Engl!sh"}),
                (3, {"expected": "1"}),
                (2, {"locator": "resid 6112; encoding utf-16le; lang 1033"}),
            ]
            for i, mut in mutations:
                rows = [dict(r) for r in a_rows]
                rows[i].update(mut)
                write_rows(mod.TRACK_A_CSV, rows)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    rc = mod.main(["--audit-tracks", "A"])
                self.assertEqual(rc, 1, (i, mut, out.getvalue()))
                self.assertIn("FAIL:", out.getvalue())


if __name__ == "__main__":
    unittest.main()
