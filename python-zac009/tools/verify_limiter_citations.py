#!/usr/bin/env python3
"""Offline verifier for Track B limiter analysis deliverables.

Re-derives every row of python-zac009/docs/limiter-citations.csv and validates
python-zac009/docs/limiter-candidates.csv against pinned static artifacts:

  * DCP680.exe (MFC control app) + its Ghidra PE-i386 disassembly
  * ZAC-009 MLPH-EV1.03 flash_64k.bin + CSTOOL instruction listing
  * pinned mode02/mode04 Bank03/Bank04 dumps
  * pinned Ghidra decompiled files

No hardware, no device I/O, no firmware writes.  Standard library only.

Usage:
    python3 python-zac009/tools/verify_limiter_citations.py --check

Exit code 0 and a single OK line when every citation and candidate row
verifies.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]

DOC_REL = "python-zac009/docs/limiter-analysis.md"
CIT_REL = "python-zac009/docs/limiter-citations.csv"
CAND_REL = "python-zac009/docs/limiter-candidates.csv"

CIT_FIELDS = [
    "cite_id", "claim_id", "kind", "source", "locator",
    "enclosing_function", "expected", "refs_or_note", "label",
]

CAND_FIELDS = [
    "rank", "candidate_id", "scope", "mechanism", "location", "record",
    "offset", "bitmask", "valid_values", "units", "scaling", "status",
    "confidence", "falsifier", "evidence", "alternative_interpretations",
]

ALLOWED_STATUS = {"VERIFIED_STATIC", "HYPOTHESIS", "UNKNOWN"}
ALLOWED_CONFIDENCE = {"high", "medium", "low"}

# Pinned source artifacts (sha256).  Any drift invalidates all citations.
PINS = {
    "/home/xdien/zac-chs-re-ghidra/DCP680.exe":
        "b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29",
    "/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt":
        "80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b",
    "verified-run/input/flash_64k.bin":
        "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
    "verified-run/evidence/listing.tsv":
        "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
    "verified-run/evidence/ghidra_functions.csv":
        "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
    "python-zac009/export-01/bank-04.bin":
        "f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72",
    "python-zac009/export-01/bank-03.bin":
        "52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517",
    "preset-mode4/bank-04.bin":
        "7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e",
    "verified-run/evidence/decompiled/080098ec.c":
        "3584d07ac088a0d30158c722c271a087667e79ba1e69f4c786ec36069254bc5d",
    "verified-run/evidence/decompiled/0800a1a0.c":
        "20dc340fead410a484db78c8887d8b9f63482ab709fc5cf57e3601877dfcea6a",
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


# --------------------------------------------------------------------------
# Minimal PE reader for DCP680.exe (dialog 108 + RT_DIALOG + message map)
# --------------------------------------------------------------------------
class PE:
    def __init__(self, path: Path):
        self.path = path
        self.blob = path.read_bytes()
        pe = struct.unpack_from("<I", self.blob, 0x3C)[0]
        nsec = struct.unpack_from("<H", self.blob, pe + 6)[0]
        opt = pe + 24
        optsz = struct.unpack_from("<H", self.blob, pe + 20)[0]
        self.image_base = struct.unpack_from("<I", self.blob, opt + 28)[0]
        self.sections = []
        sec = opt + optsz
        for i in range(nsec):
            o = sec + i * 40
            vs, va, rs, ro = struct.unpack_from("<IIII", self.blob, o + 8)
            self.sections.append((va, vs, ro, rs))
        self._disasm = None
        self._dialogs = None

    # ---- address translation ----
    def _rva_to_off(self, va: int) -> int | None:
        if va < self.image_base:
            return None
        rva = va - self.image_base
        for sva, vs, ro, rs in self.sections:
            if sva <= rva < sva + max(vs, rs):
                return ro + (rva - sva)
        return None

    def read(self, va: int, n: int) -> bytes:
        off = self._rva_to_off(va)
        if off is None:
            raise KeyError(f"VA 0x{va:x} not mapped")
        return self.blob[off:off + n]

    def cstr(self, va: int, enc: str = "ascii") -> str:
        out = bytearray()
        step = 2 if enc == "utf-16le" else 1
        off = self._rva_to_off(va)
        if off is None:
            raise KeyError(f"VA 0x{va:x} not mapped")
        while True:
            chunk = self.blob[off:off + step]
            if len(chunk) < step or chunk == b"\0" * step:
                break
            out += chunk
            off += step
        return out.decode(enc, "replace")

    # ---- dialog resources ----
    def _walk_resources(self):
        if self._dialogs is not None:
            return self._dialogs
        b = self.blob
        pe = struct.unpack_from("<I", b, 0x3C)[0]
        opt = pe + 24
        sec = opt + struct.unpack_from("<H", b, pe + 20)[0]
        nsec = struct.unpack_from("<H", b, pe + 6)[0]
        rsrc = None
        for i in range(nsec):
            o = sec + i * 40
            if b[o:o + 5] == b".rsrc":
                vs, va, rs, ro = struct.unpack_from("<IIII", b, o + 8)
                rsrc = (va, ro)
                break
        if rsrc is None:
            raise RuntimeError("no .rsrc section")
        rva0, ro0 = rsrc

        def res_str(off: int) -> str:
            c = struct.unpack_from("<H", b, off)[0]
            if c & 0x8000:
                noff = ro0 + (c & 0x7FFF)
                n = struct.unpack_from("<H", b, noff)[0]
                return b[noff + 2:noff + 2 + 2 * n].decode("utf-16le", "replace")
            return str(c)

        def walk(off: int, path=()):
            nn, ni = struct.unpack_from("<HH", b, off + 12)
            for i in range(nn + ni):
                nmv, dv = struct.unpack_from("<II", b, off + 16 + i * 8)
                if nmv & 0x80000000:
                    nm = res_str(ro0 + (nmv & 0x7FFFFFFF))
                else:
                    nm = nmv
                if dv & 0x80000000:
                    yield from walk(ro0 + (dv & 0x7FFFFFFF), path + (nm,))
                else:
                    doff = ro0 + dv
                    drva, dsz, cp, _res = struct.unpack_from("<IIII", b, doff)
                    fo = self._rva_to_off(self.image_base + drva)
                    if fo is None:
                        continue
                    yield path + (nm,), self.image_base + drva, fo, dsz

        dlgs = {}
        for path, va, fo, sz in walk(ro0):
            if path and path[0] in (5, "5"):
                did = path[1] if len(path) > 1 else None
                if isinstance(did, str) and not did.isdigit():
                    continue
                try:
                    dlgs[int(did)] = parse_dialog(self.blob[fo:fo + sz])
                except Exception:
                    pass
        self._dialogs = dlgs
        return dlgs

    def dialogs(self):
        return self._walk_resources()

    # ---- disassembly ----
    def disasm(self):
        if self._disasm is not None:
            return self._disasm
        path = Path("/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt")
        pat = re.compile(r"^\s*([0-9a-f]+):\s+([0-9a-f ]+?)\s*\t(.*)$")
        idx = {}
        order = []
        with path.open(errors="replace") as fh:
            for raw in fh:
                m = pat.match(raw.rstrip("\n"))
                if not m:
                    continue
                va = int(m.group(1), 16)
                idx[va] = (m.group(2).strip(), m.group(3).strip())
                order.append(va)
        self._disasm = (idx, order)
        return self._disasm

    def instr(self, va: int):
        idx, _ = self.disasm()
        return idx.get(va)

    def next_addr(self, va: int) -> int:
        _, order = self.disasm()
        lo, hi = 0, len(order)
        while lo < hi:
            mid = (lo + hi) // 2
            if order[mid] <= va:
                lo = mid + 1
            else:
                hi = mid
        return order[lo] if lo < len(order) else va

    def follow_jmp(self, va: int, max_steps: int = 12) -> int:
        for _ in range(max_steps):
            ins = self.instr(va)
            if not ins:
                return va
            text = ins[1]
            m = re.match(r"jmp\s+(0x[0-9a-f]+)$", text)
            if not m:
                return va
            nxt = int(m.group(1), 16)
            if nxt == va:
                return va
            va = nxt
        return va

    def function_body(self, start: int, limit_bytes: int = 0x1000):
        """Yield (va, bytes, instr) from start until ret/limit."""
        idx, order = self.disasm()
        out = []
        for va in order:
            if va < start:
                continue
            if va - start > limit_bytes:
                break
            out.append((va, idx[va][0], idx[va][1]))
            if idx[va][1].startswith("ret") and va > start:
                break
        return out

    def body_has_call_to(self, start: int, thunk: int, limit_bytes: int = 0x200):
        for va, _by, ins in self.function_body(start, limit_bytes):
            m = re.match(r"call\s+(0x[0-9a-f]+)$", ins)
            if m and int(m.group(1), 16) == thunk:
                return va
        return None


def _read_sz_or_ord(buf: bytes, p: int):
    w = struct.unpack_from("<H", buf, p)[0]
    if w == 0:
        return "", p + 2
    if w == 0xFFFF:
        return "ORD:%d" % struct.unpack_from("<H", buf, p + 2)[0], p + 4
    chars = []
    while True:
        w = struct.unpack_from("<H", buf, p)[0]
        p += 2
        if w == 0:
            break
        chars.append(chr(w))
    return "".join(chars), p


def parse_dialog(buf: bytes):
    w0, w1 = struct.unpack_from("<HH", buf, 0)
    ex = (w0 == 1 and w1 == 0xFFFF)
    if ex:
        dlgVer, sig, helpID, exStyle, style, cdit, x, y, cx, cy = \
            struct.unpack_from("<HHIIIHhhhh", buf, 0)
        p = 26
    else:
        style, exStyle, cdit, x, y, cx, cy = struct.unpack_from("<IIHhhhh", buf, 0)
        helpID = 0
        p = 18
    menu, p = _read_sz_or_ord(buf, p)
    cls, p = _read_sz_or_ord(buf, p)
    title, p = _read_sz_or_ord(buf, p)
    if ex:
        if cdit > 0:
            pts, wt, it, cs = struct.unpack_from("<HHBB", buf, p)
            p += 6
        font, p = _read_sz_or_ord(buf, p)
    else:
        if style & 0x40:
            p += 2
            font, p = _read_sz_or_ord(buf, p)
        else:
            font = ""
    items = []
    for _ in range(cdit):
        p = (p + 3) & ~3
        if ex:
            i_help, i_ex, i_st, ix, iy, icx, icy, cid = \
                struct.unpack_from("<IIIhhhhI", buf, p)
            p += 24
        else:
            i_st, i_ex, ix, iy, icx, icy, cid = \
                struct.unpack_from("<IIhhhhH", buf, p)
            p += 18
        icls, p = _read_sz_or_ord(buf, p)
        itxt, p = _read_sz_or_ord(buf, p)
        extra = struct.unpack_from("<H", buf, p)[0]
        p += 2 + extra
        items.append({
            "id": cid, "cls": icls, "text": itxt, "style": i_st,
            "exstyle": i_ex, "x": ix, "y": iy, "cx": icx, "cy": icy,
        })
    return {
        "ex": ex, "style": style, "title": title, "class": cls,
        "font": font, "items": items, "cdit": cdit,
    }


# --------------------------------------------------------------------------
# ZAC listing helpers
# --------------------------------------------------------------------------
def load_listing():
    path = REPO / "verified-run/evidence/listing.tsv"
    rows = []
    with path.open() as fh:
        for line in fh:
            parts = line.rstrip("\n").split("\t")
            if len(parts) < 3:
                continue
            try:
                addr = int(parts[0], 16)
            except ValueError:
                continue  # header row
            rows.append({
                "line": len(rows) + 1,
                "addr": addr,
                "function": parts[1],
                "instr": parts[2].strip(),
                "refs": parts[3].strip() if len(parts) > 3 else "",
            })
    return rows


def load_flash() -> bytes:
    return (REPO / "verified-run/input/flash_64k.bin").read_bytes()


# --------------------------------------------------------------------------
# Verifier core
# --------------------------------------------------------------------------
class VerifyError(AssertionError):
    pass


class Verifier:
    def __init__(self, repo: Path = REPO, *, check_pins: bool = True):
        self.repo = repo
        self.dcp_path = Path("/home/xdien/zac-chs-re-ghidra/DCP680.exe")
        self.disasm_path = Path("/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt")
        self._pe = None
        self._listing = None
        self._flash = None
        if check_pins:
            self.pin_check = self._verify_pins()
        else:
            self.pin_check = None

    # ---- artifact access ----
    @property
    def pe(self) -> PE:
        if self._pe is None:
            self._pe = PE(self.dcp_path)
        return self._pe

    @property
    def listing(self):
        if self._listing is None:
            self._listing = load_listing()
        return self._listing

    @property
    def flash(self) -> bytes:
        if self._flash is None:
            self._flash = load_flash()
        return self._flash

    def _verify_pins(self) -> int:
        n = 0
        for rel, want in PINS.items():
            p = Path(rel) if rel.startswith("/") else self.repo / rel
            if not p.exists():
                raise VerifyError(f"pinned artifact missing: {rel}")
            got = sha256_file(p)
            if got != want:
                raise VerifyError(f"pin drift for {rel}: expected {want}, got {got}")
            n += 1
        return n

    def _read_source(self, rel: str) -> bytes:
        p = Path(rel) if rel.startswith("/") else self.repo / rel
        if not p.exists():
            raise VerifyError(f"source missing: {rel}")
        return p.read_bytes()

    # ---- kinds ----
    def check_sha(self, row):
        rel = row["source"]
        expected = row["expected"].strip().lower()
        p = Path(rel) if rel.startswith("/") else self.repo / rel
        got = sha256_file(p)
        self._eq(row, got, expected)
        if len(expected) != 64:
            raise VerifyError("sha expected must be 64 hex chars")

    def check_sha_len(self, row):
        rel = row["source"]
        m = re.match(r"bytes=(\d+); sha256=([0-9a-f]{64})", row["locator"])
        if not m:
            raise VerifyError(f"bad sha_len locator: {row['locator']}")
        n, sha = int(m.group(1)), m.group(2)
        p = Path(rel) if rel.startswith("/") else self.repo / rel
        blob = p.read_bytes()
        if len(blob) != n:
            raise VerifyError(f"size mismatch {rel}: want {n}, got {len(blob)}")
        got = hashlib.sha256(blob).hexdigest()
        self._eq(row, got, sha)

    def check_lit(self, row):
        m = re.search(r"offset 0x([0-9a-f]+)", row["locator"])
        if not m:
            raise VerifyError(f"bad lit locator: {row['locator']}")
        off = int(m.group(1), 16)
        blob = self._read_source(row["source"])
        word = struct.unpack_from("<I", blob, off)[0]
        exp = int(row["expected"], 0)
        if word != exp:
            raise VerifyError(
                f"{row['cite_id']}: literal at 0x{off:x} = 0x{word:08x}, expected 0x{exp:08x}"
            )

    def check_bytes(self, row):
        m = re.search(r"offset 0x([0-9a-f]+); len (\d+)", row["locator"])
        if not m:
            raise VerifyError(f"bad bytes locator: {row['locator']}")
        off, n = int(m.group(1), 16), int(m.group(2))
        blob = self._read_source(row["source"])
        got = blob[off:off + n]
        exp = bytes.fromhex(row["expected"].strip())
        if got != exp:
            raise VerifyError(
                f"{row['cite_id']}: bytes [{off:#x}:{off+n:#x}] mismatch: "
                f"got {got.hex()} expected {exp.hex()}"
            )

    def check_survey(self, row):
        # locator: base=0x0800c58e|0; stride=0x128; off=0x110; len=8; blocks=10
        loc = {kv.split("=")[0].strip(): kv.split("=", 1)[1].strip()
               for kv in row["locator"].split(";") if "=" in kv}
        base = int(loc.get("base", "0"), 0)
        stride = int(loc["stride"], 0)
        off = int(loc["off"], 0)
        n = int(loc["len"], 0)
        blocks = int(loc["blocks"], 0)
        blob = self._read_source(row["source"])
        if base:
            base_off = base - 0x08000000
        else:
            base_off = 0
        got = []
        for i in range(blocks):
            s = base_off + i * stride + off
            got.append(blob[s:s + n].hex())
        self._eq(row, "|".join(got), row["expected"].strip())

    def check_instr(self, row):
        # locator: line N; addr 0800xxxx
        m = re.search(r"line (\d+); addr ([0-9a-f]+)", row["locator"])
        if not m:
            raise VerifyError(f"bad instr locator: {row['locator']}")
        line_no, addr = int(m.group(1)), int(m.group(2), 16)
        r = self.listing[line_no - 1]
        if r["addr"] != addr:
            raise VerifyError(
                f"{row['cite_id']}: listing line {line_no} addr {r['addr']:08x} "
                f"!= expected {addr:08x}"
            )
        if r["instr"] != row["expected"].strip():
            raise VerifyError(
                f"{row['cite_id']}: instruction mismatch: got {r['instr']!r} "
                f"expected {row['expected']!r}"
            )
        fn = row["enclosing_function"]
        if fn and r["function"].lower() != fn.lower():
            raise VerifyError(
                f"{row['cite_id']}: enclosing function {r['function']} != {fn}"
            )
        refs = row["refs_or_note"]
        if refs.startswith("refs "):
            for tok in re.findall(r"[0-9a-f]{8}:[A-Za-z_]+", refs):
                if tok not in r["refs"]:
                    if tok.lower() not in r["refs"].lower():
                        raise VerifyError(
                            f"{row['cite_id']}: refs token {tok} missing in "
                            f"{r['refs']!r}"
                        )

    def check_decomp(self, row):
        m = re.search(r"line (\d+)", row["locator"])
        if not m:
            raise VerifyError(f"bad decomp locator: {row['locator']}")
        line_no = int(m.group(1))
        p = self.repo / row["source"]
        lines = p.read_text(errors="replace").splitlines()
        if line_no < 1 or line_no > len(lines):
            raise VerifyError(f"{row['cite_id']}: decomp line out of range")
        got = lines[line_no - 1].strip()
        if row["expected"].strip() not in got:
            raise VerifyError(
                f"{row['cite_id']}: {p.name}:{line_no} = {got!r}, "
                f"expected substring {row['expected']!r}"
            )

    def check_absent_refs(self, row):
        m = re.search(r"refs regex (.*)", row["locator"])
        if not m:
            raise VerifyError(f"bad absent_refs locator: {row['locator']}")
        rx = re.compile(m.group(1).strip(), re.I)
        hits = 0
        for r in self.listing:
            if rx.search(r["function"]) or rx.search(r["instr"]) or rx.search(r["refs"]):
                hits += 1
        self._eq_int(row, hits, int(row["expected"]))

    def check_termcounts(self, row):
        m = re.search(r"enc=(ascii|utf16le); terms=(.*)$", row["locator"])
        if not m:
            raise VerifyError(f"bad termcounts locator: {row['locator']}")
        enc = "utf-16le" if m.group(1) == "utf16le" else "ascii"
        terms = m.group(2).split("|")
        blob = self._read_source(row["source"]).lower()
        got = []
        for t in terms:
            try:
                needle = t.encode(enc).lower()
            except UnicodeEncodeError:
                raise VerifyError(f"{row['cite_id']}: cannot encode {t!r} as {enc}")
            got.append(f"{t}={blob.count(needle)}")
        self._eq(row, "|".join(got), row["expected"].strip())

    def check_pe_str(self, row):
        m = re.search(r"va=0x([0-9a-f]+); enc=(\w+)", row["locator"])
        if not m:
            raise VerifyError(f"bad pe_str locator: {row['locator']}")
        va = int(m.group(1), 16)
        enc = "utf-16le" if m.group(2) == "utf16le" else "ascii"
        got = self.pe.cstr(va, enc)
        self._eq(row, got, row["expected"])

    def check_pe_dlg_texts(self, row):
        m = re.search(r"id=(\d+); ctrls=([0-9,]+)", row["locator"])
        if not m:
            raise VerifyError(f"bad pe_dlg_texts locator: {row['locator']}")
        rid = int(m.group(1))
        ctrls = [int(x) for x in m.group(2).split(",")]
        dlg = self.pe.dialogs()[rid]
        by_id = {it["id"]: it for it in dlg["items"]}
        got = ";".join(f"{c}={by_id[c]['text']}" for c in ctrls)
        self._eq(row, got, row["expected"])

    def check_pe_dlg_summary(self, row):
        m = re.search(r"id=(\d+)", row["locator"])
        if not m:
            raise VerifyError(f"bad pe_dlg_summary locator: {row['locator']}")
        dlg = self.pe.dialogs()[int(m.group(1))]
        items = dlg["items"]
        from collections import Counter
        cnt = Counter(it["cls"] for it in items)
        checkbox_styles = {2, 3, 5, 6, 9, 10, 11, 12}  # BS_* button bit patterns
        checkbox = sum(
            1 for it in items
            if it["cls"] == "ORD:128" and (it["style"] & 0xF) in checkbox_styles
        )
        groupbox = sum(
            1 for it in items
            if it["cls"] == "ORD:128" and (it["style"] & 0xF) == 7
        )
        got = (
            f"items={len(items)};ex={dlg['ex']};cdit={dlg['cdit']};"
            f"checkbox={checkbox};groupbox={groupbox};edit={cnt['ORD:129']};"
            f"updown={cnt['msctls_updown32']};combo={cnt['ORD:133']};"
            f"static={cnt['ORD:130']}"
        )
        self._eq(row, got, row["expected"])

    def _msgmap(self, rid: int = 0):
        # AFX message map for dialog 108 at 0x7BE970
        va = 0x7BE970
        off = self.pe._rva_to_off(va)
        ents = []
        for i in range(2000):
            rec = self.pe.blob[off + i * 24:off + i * 24 + 24]
            if rec == b"\0" * 24:
                break
            msg, code, idlo, idhi, sig, pfn = struct.unpack("<IIIIII", rec)
            ents.append({
                "msg": msg, "code": code, "idlo": idlo, "idhi": idhi,
                "sig": sig, "pfn": pfn,
            })
        return ents

    def check_pe_msgmap_summary(self, row):
        ents = self._msgmap()
        from collections import Counter
        codes = Counter(e["code"] for e in ents)
        ids = sorted((e["idlo"], e["idhi"]) for e in ents)
        got = (
            f"entries={len(ents)};msg_vals={len(set(e['msg'] for e in ents))};"
            f"msg=0x{ents[0]['msg']:x};code0={codes.get(0, 0)};"
            f"code1={codes.get(1, 0)};sig=0x{ents[0]['sig']:x};"
            f"all_single_id={all(lo == hi for lo, hi in ids)};"
            f"first={ids[0][0]};last={ids[-1][0]}"
        )
        self._eq(row, got, row["expected"])

    def _resolve_map_ctrl(self, ctrl: int):
        for e in self._msgmap():
            if e["idlo"] <= ctrl <= e["idhi"]:
                tgt = self.pe.follow_jmp(e["pfn"])
                return e["pfn"], tgt
        raise VerifyError(f"control id {ctrl} not in dialog 108 message map")

    def check_pe_msgmap_target(self, row):
        m = re.search(r"ctrl=(\d+)", row["locator"])
        if not m:
            raise VerifyError(f"bad pe_msgmap_target locator: {row['locator']}")
        ctrl = int(m.group(1))
        pfn, tgt = self._resolve_map_ctrl(ctrl)
        got = f"pfn=0x{pfn:x};target=0x{tgt:x}"
        self._eq(row, got, row["expected"])

    def check_pe_msgmap_leaf(self, row):
        # locator: ctrl=5620
        # expected: wrapper=0x43a690;call=0x4042f0;leaf=0x43a500;push=0x0
        m = re.search(r"ctrl=(\d+)", row["locator"])
        if not m:
            raise VerifyError(f"bad pe_msgmap_leaf locator: {row['locator']}")
        ctrl = int(m.group(1))
        _pfn, tgt = self._resolve_map_ctrl(ctrl)
        body = self.pe.function_body(tgt, 0x200)
        call_va = None
        call_tgt = None
        push_val = None
        for va, _by, ins in body:
            if ins.startswith("call "):
                call_va = va
                call_tgt = int(ins.split()[1], 16)
                break
            pm = re.match(r"push\s+(0x[0-9a-f]+)$", ins)
            if pm and push_val is None:
                push_val = int(pm.group(1), 16)
        if call_tgt is None:
            got = f"wrapper=0x{tgt:x};call=-;leaf=0x{tgt:x};push=-"
        else:
            leaf = self.pe.follow_jmp(call_tgt)
            got = (
                f"wrapper=0x{tgt:x};call=0x{call_tgt:x};"
                f"leaf=0x{leaf:x};push="
                + ("-" if push_val is None else f"0x{push_val:x}")
            )
        self._eq(row, got, row["expected"].strip())

    def check_pe_instr(self, row):
        m = re.search(r"addr 0x([0-9a-f]+)", row["locator"])
        if not m:
            raise VerifyError(f"bad pe_instr locator: {row['locator']}")
        va = int(m.group(1), 16)
        ins = self.pe.instr(va)
        if ins is None:
            raise VerifyError(f"{row['cite_id']}: no instruction at 0x{va:x}")
        got = f"{ins[0]} :: {ins[1]}"
        self._eq(row, got, row["expected"].strip())

    def check_pe_body_regex(self, row):
        m = re.search(
            r"start=0x([0-9a-f]+); end=0x([0-9a-f]+); regex=(.*)$", row["locator"]
        )
        if not m:
            raise VerifyError(f"bad pe_body_regex locator: {row['locator']}")
        start, end = int(m.group(1), 16), int(m.group(2), 16)
        rx = re.compile(m.group(3))
        hits = 0
        sample = []
        for va, _by, ins in self.pe.function_body(start, end - start):
            if va >= end:
                break
            if rx.search(ins):
                hits += 1
                sample.append(f"{va:x}:{ins}")
        self._eq_int(row, hits, int(row["expected"]))

    def check_pe_termcounts(self, row):
        self.check_termcounts(row)

    # ---- dispatch ----
    KINDS = {
        "sha": "check_sha",
        "sha_len": "check_sha_len",
        "lit": "check_lit",
        "bytes": "check_bytes",
        "survey": "check_survey",
        "instr": "check_instr",
        "decomp": "check_decomp",
        "absent_refs": "check_absent_refs",
        "termcounts": "check_termcounts",
        "pe_str": "check_pe_str",
        "pe_dlg_texts": "check_pe_dlg_texts",
        "pe_dlg_summary": "check_pe_dlg_summary",
        "pe_msgmap_summary": "check_pe_msgmap_summary",
        "pe_msgmap_target": "check_pe_msgmap_target",
        "pe_msgmap_leaf": "check_pe_msgmap_leaf",
        "pe_instr": "check_pe_instr",
        "pe_body_regex": "check_pe_body_regex",
    }

    @staticmethod
    def _eq(row, got, want):
        if got != want:
            raise VerifyError(
                f"{row.get('cite_id', '?')}: expected {want!r}, got {got!r}"
            )

    @staticmethod
    def _eq_int(row, got, want):
        if got != want:
            raise VerifyError(
                f"{row.get('cite_id', '?')}: expected {want}, got {got}"
            )

    def verify_citations(self, path: Path) -> int:
        with path.open(newline="") as fh:
            rows = list(csv.DictReader(fh))
        if not rows:
            raise VerifyError("citations CSV is empty")
        header = list(rows[0].keys())
        if header != CIT_FIELDS:
            raise VerifyError(f"citation header mismatch: {header}")
        seen = set()
        for row in rows:
            cid = row["cite_id"]
            if cid in seen:
                raise VerifyError(f"duplicate cite_id {cid}")
            seen.add(cid)
            kind = row["kind"]
            if kind not in self.KINDS:
                raise VerifyError(f"{cid}: unknown kind {kind!r}")
            getattr(self, self.KINDS[kind])(row)
        return len(rows)

    def verify_candidates(self, cand_path: Path, cit_ids: set[str]) -> tuple[int, list[dict]]:
        with cand_path.open(newline="") as fh:
            reader = csv.DictReader(fh)
            if reader.fieldnames != CAND_FIELDS:
                raise VerifyError(
                    f"candidate header mismatch: {reader.fieldnames}"
                )
            rows = list(reader)
        if not rows:
            raise VerifyError("candidates CSV is empty")
        ranks = []
        ids = set()
        for row in rows:
            cid = row["candidate_id"]
            if not cid:
                raise VerifyError("empty candidate_id")
            if cid in ids:
                raise VerifyError(f"duplicate candidate_id {cid}")
            ids.add(cid)
            try:
                ranks.append(int(row["rank"]))
            except ValueError:
                raise VerifyError(f"{cid}: rank must be integer")
            if row["status"] not in ALLOWED_STATUS:
                raise VerifyError(
                    f"{cid}: status {row['status']!r} not in {sorted(ALLOWED_STATUS)}"
                )
            if row["confidence"] not in ALLOWED_CONFIDENCE:
                raise VerifyError(
                    f"{cid}: confidence {row['confidence']!r} invalid"
                )
            for field in ("falsifier", "units", "scaling", "evidence", "scope",
                          "mechanism", "location"):
                if not row[field].strip():
                    raise VerifyError(f"{cid}: required field {field} empty")
            refs = re.findall(r"L-[A-Z0-9-]+", row["evidence"])
            if not refs:
                raise VerifyError(f"{cid}: evidence must cite at least one L- id")
            for ref in refs:
                if ref not in cit_ids:
                    raise VerifyError(f"{cid}: evidence ref {ref} not in citations")
        if sorted(ranks) != list(range(1, len(rows) + 1)):
            raise VerifyError(f"ranks must be unique 1..{len(rows)}, got {sorted(ranks)}")
        return len(rows), rows

    def verify_doc(self, doc_path: Path, cit_ids: set[str],
                   cand_rows: list[dict]) -> None:
        text = doc_path.read_text(encoding="utf-8")
        required = [
            "Track B", "DCP680", "ZAC-009", "VERIFIED_STATIC", "HYPOTHESIS",
            "UNKNOWN", "limiter-candidates.csv", "limiter-citations.csv",
            "PXE-DSP APP AV1.08",
        ]
        for token in required:
            if token not in text:
                raise VerifyError(f"analysis doc missing required token {token!r}")
        for row in cand_rows:
            if row["candidate_id"] not in text:
                raise VerifyError(
                    f"candidate {row['candidate_id']} not discussed in analysis doc"
                )
        referenced = set(re.findall(r"L-[A-Z]+-[A-Z0-9]*\d", text))
        for row in cand_rows:
            referenced |= set(re.findall(r"L-[A-Z]+-[A-Z0-9]*\d", row["evidence"]))
        missing = sorted(c for c in cit_ids if c not in referenced)
        if missing:
            raise VerifyError(
                f"citations not referenced by doc or candidates: {missing[:8]}"
            )
        for ref in sorted(referenced):
            if ref not in cit_ids:
                raise VerifyError(f"doc references unknown citation {ref}")

    def check_all(self, doc_path=None, cit_path=None, cand_path=None) -> str:
        doc_path = Path(doc_path) if doc_path else self.repo / DOC_REL
        cit_path = Path(cit_path) if cit_path else self.repo / CIT_REL
        cand_path = Path(cand_path) if cand_path else self.repo / CAND_REL
        n_cit = self.verify_citations(cit_path)
        with cit_path.open(newline="") as fh:
            cit_ids = {r["cite_id"] for r in csv.DictReader(fh)}
        n_cand, cand_rows = self.verify_candidates(cand_path, cit_ids)
        self.verify_doc(doc_path, cit_ids, cand_rows)
        pins = self.pin_check if self.pin_check is not None else len(PINS)
        return (
            f"OK: {n_cit} limiter citation checks + {n_cand} candidate rows + "
            f"{pins} pinned artifacts + doc consistency verified"
        )


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true",
                    help="verify citations/candidates/doc against static artifacts")
    ap.add_argument("--docs", nargs=3,
                    metavar=("ANALYSIS", "CITATIONS", "CANDIDATES"),
                    help="override deliverable paths (fixture runs)")
    args = ap.parse_args(argv)
    if not args.check and not args.docs:
        ap.error("nothing to do: pass --check")
    v = Verifier(check_pins=True)
    try:
        msg = v.check_all(*(args.docs or [None, None, None]))
    except VerifyError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    print(msg)
    return 0


if __name__ == "__main__":
    sys.exit(main())
