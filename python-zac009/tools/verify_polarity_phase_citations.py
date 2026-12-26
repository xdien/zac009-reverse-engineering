#!/usr/bin/env python3
"""Offline verifier for ZAC-009 Track A polarity/phase citations and candidate CSV.

Re-derives every citation row from the pinned raw artifacts:
  - /home/xdien/zac-chs-re-ghidra/DCP680.exe + out/full_disasm.txt (PE code/bytes,
    RT_DIALOG resource 108, AFX message map at 0x7C6D40, raw string presence/absence)
  - verified-run/evidence/listing.tsv (ZAC-009 MLPH-EV1.03 instructions/references)
  - verified-run/input/flash_64k.bin (templates/literals)
  - verified-run/evidence/ghidra_functions.csv (function inventory)
  - export-01 / preset-mode4 bank files (observed byte surveys)

Also validates python-zac009/docs/polarity-phase-candidates.csv schema and the
analysis report's bracketed citation ids.  Strictly static/offline.  Exit 0 on
success, 1 on verification failure.
"""
from __future__ import annotations

import csv
import hashlib
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DOCS = ROOT / "python-zac009" / "docs"
CITATIONS = DOCS / "polarity-phase-citations.csv"
CANDIDATES = DOCS / "polarity-phase-candidates.csv"
ANALYSIS = DOCS / "polarity-phase-analysis.md"

DCP = Path("/home/xdien/zac-chs-re-ghidra/DCP680.exe")
DISASM = Path("/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt")

FLASH_BASE = 0x08000000

PINNED = {
    str(DCP): "b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29",
    str(DISASM): "80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b",
    "verified-run/evidence/listing.tsv": "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
    "verified-run/input/flash_64k.bin": "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
    "verified-run/evidence/ghidra_functions.csv": "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
    "python-zac009/export-01/bank-04.bin": "f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72",
    "python-zac009/export-01/bank-03.bin": "52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517",
    "preset-mode4/bank-04.bin": "7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e",
    "dcp_bank296.txt": "f75e461e01cbe7052b95f7d1aadd1835729140c7f779f1dfd4c204d2e67cc7e2",
    "dcp_296fields_writers.txt": "c9a3cc7cc3c8fdec6a91687359b83ec098a5fc33956bd6d29b8646e869514207",
    "verified-run/evidence/decompiled/080098ec.c": "3584d07ac088a0d30158c722c271a087667e79ba1e69f4c786ec36069254bc5d",
    "verified-run/evidence/decompiled/0800a1a0.c": "20dc340fead410a484db78c8887d8b9f63482ab709fc5cf57e3601877dfcea6a",
    "verified-run/evidence/decompiled/0800802c.c": "7b15fc63f85cab150d66db962461df7d0bf21583088d7638adeba1922f42e2b0",
    "verified-run/evidence/decompiled/0800aaa4.c": "bc7aa1075c09ca5ed0a782900e21b38e5801df410f745d64271be538579d79d5",
    "verified-run/evidence/decompiled/0800c1ec.c": "93adfbbbe37cc49e08bd203a19402fa9a3d27562ea55f70d7c4e1a0795561ea1",
}

CAND_FIELDS = [
    "rank", "candidate_id", "mechanism", "location", "host_command",
    "record", "offset", "bitmask", "valid_values", "units", "scaling",
    "status", "confidence", "falsifier", "evidence", "alternative_interpretations",
]
ALLOWED_STATUS = {"VERIFIED_STATIC", "VERIFIED_RUNTIME", "HYPOTHESIS", "UNKNOWN"}

_cache = {}


def read_bytes(source: str) -> bytes:
    p = Path(source)
    if not p.is_absolute():
        p = ROOT / p
    if str(p) not in _cache:
        _cache[str(p)] = p.read_bytes()
    return _cache[str(p)]


def norm_ws(s: str) -> str:
    return re.sub(r"\s+", " ", s).strip()


def lownorm(s: str) -> str:
    return norm_ws(s).lower()


# ---------------------------------------------------------------------------
# DCP680 PE helpers
# ---------------------------------------------------------------------------
class PE:
    def __init__(self, path: Path):
        self.data = path.read_bytes()
        e_lfanew = struct.unpack_from("<I", self.data, 0x3C)[0]
        if self.data[e_lfanew:e_lfanew + 4] != b"PE\0\0":
            raise ValueError("not PE")
        self.image_base = struct.unpack_from("<I", self.data, e_lfanew + 0x34)[0]
        if struct.unpack_from("<H", self.data, e_lfanew + 0x18)[0] != 0x10B:
            raise ValueError("not PE32")
        nsec = struct.unpack_from("<H", self.data, e_lfanew + 0x6)[0]
        opt_size = struct.unpack_from("<H", self.data, e_lfanew + 0x14)[0]
        sec_off = e_lfanew + 24 + opt_size
        self.secs = []
        for i in range(nsec):
            o = sec_off + i * 40
            name = self.data[o:o + 8].rstrip(b"\0").decode("ascii", "replace")
            vsz, va, rsz, rp = struct.unpack_from("<IIII", self.data, o + 8)
            self.secs.append((name, va, vsz, rp, rsz))
        self.disasm_lines = read_bytes(str(DISASM)).decode("utf-8", "replace").splitlines()

    def va2off(self, va: int) -> int | None:
        rva = va - self.image_base
        for name, sva, vsz, rp, rsz in self.secs:
            if sva <= rva < sva + max(vsz, rsz):
                return rp + (rva - sva)
        return None

    def off2va(self, fo: int) -> int | None:
        for name, sva, vsz, rp, rsz in self.secs:
            if rp <= fo < rp + rsz:
                return self.image_base + sva + (fo - rp)
        return None

    def pe_bytes(self, va: int, n: int) -> bytes:
        o = self.va2off(va)
        if o is None:
            raise ValueError(f"VA {va:#x} not mapped")
        b = self.data[o:o + n]
        if len(b) != n:
            raise ValueError(f"VA {va:#x} len {n} truncated")
        return b

    def disasm_line(self, va: int) -> tuple[bytes, str, int]:
        rx = re.compile(r"^\s*%x:" % va)
        hits = [(i + 1, l) for i, l in enumerate(self.disasm_lines) if rx.match(l)]
        if len(hits) != 1:
            raise ValueError(f"VA {va:#x}: {len(hits)} disasm lines")
        line_no, line = hits[0]
        parts = line.split("\t")
        # objdump lines have leading address and usually 2 tab fields (bytes, insn)
        if len(parts) < 3:
            raise ValueError(f"VA {va:#x}: unparsable disasm line {line!r}")
        hexpart = parts[1].strip()
        instr = norm_ws("\t".join(parts[2:]))
        try:
            b = bytes.fromhex(hexpart.replace(" ", ""))
        except ValueError as exc:
            raise ValueError(f"VA {va:#x}: bad disasm bytes {hexpart!r}: {exc}")
        return b, instr, line_no

    # ---- PE resources -----------------------------------------------------
    def _resource_base(self) -> int:
        for name, sva, vsz, rp, rsz in self.secs:
            if name == ".rsrc":
                return rp
        raise ValueError(".rsrc section missing")

    def _res_entries(self, base: int):
        data = self.data

        def rs(off: int) -> str:
            c = struct.unpack_from("<H", data, off)[0]
            if c & 0x8000:
                noff = base + (c & 0x7FFF)
                n = struct.unpack_from("<H", data, noff)[0]
                return data[noff + 2:noff + 2 + 2 * n].decode("utf-16le", "replace")
            return str(c)

        def walk(off: int, path=()):
            nn, ni = struct.unpack_from("<HH", data, off + 12)
            for i in range(nn + ni):
                nmv, dv = struct.unpack_from("<II", data, off + 16 + i * 8)
                if nmv & 0x80000000:
                    nm = rs(base + (nmv & 0x7FFFFFFF))
                else:
                    nm = nmv
                if dv & 0x80000000:
                    yield from walk(base + (dv & 0x7FFFFFFF), path + (nm,))
                else:
                    doff = base + dv
                    drva, dsz, cp, _res = struct.unpack_from("<IIII", data, doff)
                    fo = self.va2off(self.image_base + drva)
                    if fo is None:
                        continue
                    yield path + (nm,), self.image_base + drva, fo, dsz
        rbase_va = self.image_base + [s[1] for s in self.secs if s[0] == ".rsrc"][0]
        yield from walk(self._resource_base())

    def dialogs(self):
        if "dialogs" in _cache:
            return _cache["dialogs"]
        out = {}
        for path, va, fo, sz in self._res_entries(self._resource_base()):
            if path and path[0] in (5, "5"):
                did = path[1] if len(path) > 1 else None
                try:
                    out[int(did)] = parse_dialog(self.data[fo:fo + sz])
                except Exception:
                    pass
        _cache["dialogs"] = out
        return out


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
        dlgVer, sig, helpID, exStyle, style, cdit, x, y, cx, cy = struct.unpack_from("<HHIIIHhhhh", buf, 0)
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
            i_help, i_ex, i_st, ix, iy, icx, icy, cid = struct.unpack_from("<IIIhhhhI", buf, p)
            p += 24
        else:
            i_st, i_ex, ix, iy, icx, icy, cid = struct.unpack_from("<IIhhhhH", buf, p)
            p += 18
        icls, p = _read_sz_or_ord(buf, p)
        itxt, p = _read_sz_or_ord(buf, p)
        extra = struct.unpack_from("<H", buf, p)[0]
        p += 2 + extra
        items.append({"id": cid, "cls": icls, "text": itxt, "style": i_st,
                      "exstyle": i_ex, "x": ix, "y": iy, "cx": icx, "cy": icy})
    return {"ex": ex, "style": style, "title": title, "class": cls,
            "font": font, "items": items, "cdit": cdit}


# ---------------------------------------------------------------------------
# ZAC listing / flash helpers
# ---------------------------------------------------------------------------
def listing_rows():
    if "listing_rows" in _cache:
        return _cache["listing_rows"]
    rows = []
    with open(ROOT / "verified-run/evidence/listing.tsv", encoding="utf-8") as fh:
        for i, r in enumerate(csv.DictReader(fh, delimiter="\t"), start=2):
            rows.append({
                "line": i,
                "addr": r["address"].strip().lower(),
                "fn": r["function"].strip().lower(),
                "instr": r["instruction"].strip(),
                "refs": r["references"].strip(),
            })
    _cache["listing_rows"] = rows
    return rows


def listing_by_addr():
    if "listing_by_addr" in _cache:
        return _cache["listing_by_addr"]
    d = {r["addr"]: r for r in listing_rows()}
    _cache["listing_by_addr"] = d
    return d


def ref_tokens(refs: str):
    return [(m.group(1).lower(), m.group(2)) for m in
            re.finditer(r"([0-9a-fA-F]{8}):([A-Z_]+)", refs)]


# ---------------------------------------------------------------------------
# Derivation by kind
# ---------------------------------------------------------------------------
def derive(row: dict) -> list[str]:
    kind = row["kind"].strip()
    src = row["source"].strip()
    loc = row["locator"].strip()
    exp = row["expected"].strip()
    enc = row["enclosing_function"].strip()
    note = row["refs_or_note"].strip()
    cid = row["cite_id"].strip()
    errs: list[str] = []

    if kind in ("sha", "sha256"):
        m = re.match(r"^sha256(;\s*lines)?$", loc)
        if not m:
            return [f"{cid}: bad sha locator {loc!r}"]
        data = read_bytes(src)
        if str(Path(src)) in PINNED and str(Path(src)) == str(DCP):
            pass
        md = re.match(r"^([0-9a-f]{64})(?:\s+lines=(\d+))?$", exp)
        if not md:
            return [f"{cid}: bad sha expected {exp!r}"]
        want, want_lines = md.group(1), md.group(2)
        actual = hashlib.sha256(data).hexdigest()
        if actual != want:
            errs.append(f"{cid}: sha256 {actual} != {want}")
        pin = PINNED.get(src)
        if pin is None:
            errs.append(f"{cid}: source not in pin table: {src}")
        elif actual != pin:
            errs.append(f"{cid}: sha256 {actual} != pin {pin}")
        if m.group(1):
            if want_lines is None:
                errs.append(f"{cid}: locator has '; lines' but expected lacks lines=N")
            elif data.count(b"\n") != int(want_lines):
                errs.append(f"{cid}: lines {data.count(b'\\n')} != {want_lines}")
        elif want_lines is not None:
            errs.append(f"{cid}: expected lines=N but locator lacks '; lines'")
        return errs

    if kind == "pe":
        if not src.endswith("DCP680.exe"):
            return [f"{cid}: pe rows must source DCP680.exe"]
        m = re.match(r"^va\s+0x([0-9a-fA-F]+)$", loc)
        if not m:
            return [f"{cid}: bad pe locator {loc!r}"]
        va = int(m.group(1), 16)
        pe = _cache.setdefault("pe", PE(DCP))
        raw = pe.pe_bytes(va, len(exp.split("::")[0].strip().replace(" ", "")) // 2) if "::" in exp else b""
        try:
            dis_b, dis_i, _ = pe.disasm_line(va)
        except ValueError as exc:
            return [f"{cid}: {exc}"]
        if "::" not in exp:
            return [f"{cid}: pe expected must be '<hex> :: <instr>'"]
        ehex, einstr = exp.split("::", 1)
        ehex = re.sub(r"\s+", "", ehex).lower()
        einstr = norm_ws(einstr)
        if len(raw) != len(dis_b):
            # derive raw using disasm byte length (same instruction)
            raw = pe.pe_bytes(va, len(dis_b))
        rawhex = raw.hex()
        if rawhex != ehex:
            errs.append(f"{cid}: PE bytes @ {va:#x} = {rawhex}, expected {ehex}")
        if dis_b.hex() != rawhex:
            errs.append(f"{cid}: disasm bytes @ {va:#x} = {dis_b.hex()} != PE bytes {rawhex}")
        if dis_i != einstr:
            errs.append(f"{cid}: disasm instr @ {va:#x} = {dis_i!r}, expected {einstr!r}")
        if not enc:
            errs.append(f"{cid}: empty enclosing_function")
        return errs

    if kind == "pebytes":
        m = re.match(r"^va\s+0x([0-9a-fA-F]+);\s*len\s+(\d+)$", loc)
        if not m:
            return [f"{cid}: bad pebytes locator {loc!r}"]
        va, n = int(m.group(1), 16), int(m.group(2))
        got = _cache.setdefault("pe", PE(DCP)).pe_bytes(va, n).hex()
        want = re.sub(r"\s+", "", exp).lower()
        if got != want:
            errs.append(f"{cid}: PE bytes @ {va:#x}+{n} = {got}, expected {want}")
        return errs

    if kind == "pe_absent":
        m = re.match(r"^terms=(.+);\s*enc=([\w-]+)$", loc)
        if not m:
            return [f"{cid}: bad pe_absent locator {loc!r}"]
        terms = [t for t in m.group(1).split("|") if t]
        encoding = m.group(2)
        blob = _cache.setdefault("dcp_blob", DCP.read_bytes())
        total = 0
        for t in terms:
            try:
                b = t.encode(encoding)
            except LookupError:
                return [f"{cid}: unknown encoding {encoding!r}"]
            total += blob.count(b)
        try:
            want = int(exp)
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if total != want:
            errs.append(f"{cid}: PE raw byte search terms={terms!r} enc={encoding} found {total}, expected {want}")
        return errs

    if kind == "pe_msgmap":
        m = re.match(r"^va\s+0x([0-9a-fA-F]+)$", loc)
        if not m:
            return [f"{cid}: bad pe_msgmap locator {loc!r}"]
        va = int(m.group(1), 16)
        pe = _cache.setdefault("pe", PE(DCP))
        o = pe.va2off(va)
        if o is None:
            return [f"{cid}: msgmap VA {va:#x} not mapped"]
        entries = []
        for i in range(512):
            rec = pe.data[o + 24 * i:o + 24 * i + 24]
            if rec == b"\0" * 24:
                break
            msg, code, idlo, idhi, sig, pfn = struct.unpack("<IIIIII", rec)
            entries.append((msg, code, idlo, idhi, sig, pfn))
        pol_entries = [e for e in entries if 3070 <= e[2] <= 3077]
        ids = [e[2] for e in pol_entries]
        if len(pol_entries) != 8 or ids != list(range(3070, 3078)):
            errs.append(f"{cid}: polarity msgmap entries={len(pol_entries)} ids={ids[:10]}")
        wrapper_ok = True
        handler = None
        for i, (msg, code, idlo, idhi, sig, pfn) in enumerate(pol_entries):
            if not (msg == 0x111 and code == 0 and idlo == idhi == 3070 + i and sig == 0xC):
                errs.append(f"{cid}: bad msgmap entry {i}: {(msg, code, idlo, idhi, sig, pfn)}")
                wrapper_ok = False
            # resolve thunk chain
            cur = pfn
            seen = 0
            while seen < 6:
                oo = pe.va2off(cur)
                if oo is None:
                    break
                if pe.data[oo] == 0xE9:
                    rel = struct.unpack_from("<i", pe.data, oo + 1)[0]
                    cur = cur + 5 + rel
                    seen += 1
                else:
                    break
            wrapper = cur
            # wrapper calls 0x405367 after pushing channel i; inspect disasm lines
            try:
                wb, wi, wln = pe.disasm_line(wrapper)
            except ValueError as exc:
                errs.append(f"{cid}: wrapper {wrapper:#x}: {exc}")
                wrapper_ok = False
                continue
            # gather up to 100 disasm lines
            body = "\n".join(pe.disasm_lines[wln - 1:wln + 100])
            push_rx = rf"push\s+0x{i:x}\b"
            if not re.search(push_rx, body):
                errs.append(f"{cid}: wrapper {wrapper:#x} lacks push 0x{i:x}")
                wrapper_ok = False
            if "call   0x405367" not in body and "call 0x405367" not in re.sub(r"\s+", " ", body):
                errs.append(f"{cid}: wrapper {wrapper:#x} lacks call 0x405367")
                wrapper_ok = False
            try:
                tb, ti, _ = pe.disasm_line(0x405367)
                if ti != "jmp 0x4c4e30":
                    errs.append(f"{cid}: thunk 0x405367 is {ti!r}")
                handler = "0x4c4e30"
            except ValueError as exc:
                errs.append(f"{cid}: {exc}")
        summary = (f"entries={len(entries)};ids=3070..3077;msg=0x111;code=0;"
                   f"sig=0xc;channels=0..7;wrappers_ok={wrapper_ok};handler={handler}")
        if exp and summary != exp:
            errs.append(f"{cid}: msgmap summary {summary!r} != expected {exp!r}")
        return errs

    if kind == "pe_dialog":
        m = re.match(r"^id=(\d+);\s*ids=(\d+)\.\.(\d+);\s*cls=([^;]+);\s*style=0x([0-9a-fA-F]+);\s*y=(-?\d+)$", loc)
        if not m:
            return [f"{cid}: bad pe_dialog locator {loc!r}"]
        did, id0, id1 = int(m.group(1)), int(m.group(2)), int(m.group(3))
        want_cls, want_style, want_y = m.group(4), int(m.group(5), 16), int(m.group(6))
        dialogs = _cache.setdefault("pe", PE(DCP)).dialogs()
        if did not in dialogs:
            return [f"{cid}: dialog {did} not found"]
        items = [it for it in dialogs[did]["items"] if id0 <= it["id"] <= id1]
        got_ids = [it["id"] for it in items]
        if got_ids != list(range(id0, id1 + 1)):
            errs.append(f"{cid}: dialog {did} ids {got_ids} != {list(range(id0, id1 + 1))}")
        for it in items:
            if it["cls"] != want_cls:
                errs.append(f"{cid}: id {it['id']} cls {it['cls']!r} != {want_cls!r}")
            if it["style"] != want_style:
                errs.append(f"{cid}: id {it['id']} style {it['style']:#x} != {want_style:#x}")
            if it["y"] != want_y:
                errs.append(f"{cid}: id {it['id']} y {it['y']} != {want_y}")
        xs = ",".join(str(it["x"]) for it in items)
        others = 0
        for odid, dlg in dialogs.items():
            if odid == did:
                continue
            if any(id0 <= it["id"] <= id1 for it in dlg["items"]):
                others += 1
        summary = (f"dialog={did};ids={id0}..{id1};count={len(items)};cls={want_cls};"
                   f"style={want_style:#x};y={want_y};xs={xs};other_dialogs={others}")
        if exp and summary != exp:
            errs.append(f"{cid}: dialog summary {summary!r} != expected {exp!r}")
        return errs

    if kind == "instr":
        m = re.match(r"^line\s+(\d+);\s*addr\s+([0-9a-fA-F]{8})$", loc)
        if not m:
            return [f"{cid}: bad instr locator {loc!r}"]
        line_no, addr = int(m.group(1)), m.group(2).lower()
        rec = listing_by_addr().get(addr)
        if rec is None:
            return [f"{cid}: listing has no {addr}"]
        if rec["line"] != line_no:
            errs.append(f"{cid}: addr {addr} is line {rec['line']}, expected {line_no}")
        if rec["fn"] != enc.lower():
            errs.append(f"{cid}: listing fn={rec['fn']!r}, expected {enc.lower()!r}")
        if norm_ws(rec["instr"]) != norm_ws(exp):
            errs.append(f"{cid}: instr={rec['instr']!r}, expected {exp!r}")
        if note.startswith("refs="):
            for tok in note[5:].split():
                if tok.lower() not in rec["refs"].lower():
                    errs.append(f"{cid}: refs token {tok} missing from {rec['refs']!r}")
        return errs

    if kind == "lit":
        m = re.match(r"^offset\s+0x([0-9a-fA-F]+)(?:;\s*addr\s+0x([0-9a-fA-F]+))?$", loc)
        if not m:
            return [f"{cid}: bad lit locator {loc!r}"]
        off = int(m.group(1), 16)
        if m.group(2) and int(m.group(2), 16) != FLASH_BASE + off:
            errs.append(f"{cid}: addr mismatch")
        fb = read_bytes(src)
        if off + 4 > len(fb):
            return [f"{cid}: lit offset out of range"]
        got = int.from_bytes(fb[off:off + 4], "little")
        if not re.match(r"^0x[0-9a-fA-F]{8}$", exp):
            return [f"{cid}: bad lit expected {exp!r}"]
        want = int(exp, 16)
        if got != want:
            errs.append(f"{cid}: u32 @ {FLASH_BASE + off:#x} = {got:#010x}, expected {want:#010x}")
        return errs

    if kind == "bytes":
        m = re.match(r"^offset\s+0x([0-9a-fA-F]+);\s*len\s+(\d+)(?:;\s*addr\s+0x([0-9a-fA-F]+))?$", loc)
        if not m:
            return [f"{cid}: bad bytes locator {loc!r}"]
        off, ln = int(m.group(1), 16), int(m.group(2))
        if m.group(3) and int(m.group(3), 16) != FLASH_BASE + off:
            errs.append(f"{cid}: addr mismatch")
        data = read_bytes(src)
        got = data[off:off + ln].hex()
        want = re.sub(r"\s+", "", exp).lower()
        if got != want:
            errs.append(f"{cid}: bytes @ 0x{off:x}+{ln} = {got}, expected {want}")
        return errs

    if kind == "decomp":
        m = re.match(r"^line\s+(\d+)$", loc)
        if not m:
            return [f"{cid}: bad decomp locator {loc!r}"]
        lines = read_bytes(src).decode("utf-8", "replace").splitlines()
        ln = int(m.group(1))
        if not (1 <= ln <= len(lines)):
            return [f"{cid}: decomp line {ln} out of range"]
        actual = norm_ws(lines[ln - 1])
        if norm_ws(exp) not in actual:
            errs.append(f"{cid}: {src}:{ln} {actual!r} lacks {norm_ws(exp)!r}")
        return errs

    if kind == "ghidra":
        m = re.match(r"^entry\s+([0-9a-fA-F]{8});\s*field\s+(\w+)$", loc)
        if not m:
            return [f"{cid}: bad ghidra locator {loc!r}"]
        ent, field = m.group(1).lower(), m.group(2)
        lines = read_bytes(src).decode().splitlines()
        hdr = lines[0].split(",")
        rec = None
        for l in lines[1:]:
            parts = l.split(",")
            if parts and parts[0].lower() == ent:
                rec = parts
                break
        if rec is None:
            return [f"{cid}: no ghidra row {ent}"]
        if field not in hdr:
            return [f"{cid}: unknown ghidra field {field}"]
        actual = rec[hdr.index(field)].strip()
        want = "" if exp == "EMPTY" else exp
        if actual != want:
            errs.append(f"{cid}: ghidra {ent}.{field}={actual!r} != {want!r}")
        return errs

    if kind == "survey":
        m = re.match(
            r"^start=0x([0-9a-fA-F]+);\s*stride=0x([0-9a-fA-F]+);\s*blocks=(\d+);\s*record=(\d+);\s*off=(\d+);\s*len=(\d+)$", loc)
        if not m:
            return [f"{cid}: bad survey locator {loc!r}"]
        start, stride, blocks, recno, off, ln = (
            int(m.group(1), 16), int(m.group(2), 16), int(m.group(3)),
            int(m.group(4)), int(m.group(5)), int(m.group(6)))
        data = read_bytes(src)
        counts = {}
        for i in range(blocks):
            pos = start + i * stride + recno * 8 + off
            val = data[pos:pos + ln].hex()
            counts[val] = counts.get(val, 0) + 1
        got = ",".join(f"0x{k}:{v}" for k, v in sorted(counts.items()))
        want = re.sub(r"\s+", "", exp).lower()
        if got != want:
            errs.append(f"{cid}: survey counts {got}, expected {want}")
        return errs

    if kind == "allzero":
        m = re.match(r"^len\s+(\d+)$", loc)
        if not m:
            return [f"{cid}: bad allzero locator {loc!r}"]
        data = read_bytes(src)
        ok = len(data) == int(m.group(1)) and set(data) <= {0}
        if str(ok).lower() != exp.lower():
            errs.append(f"{cid}: allzero len={len(data)} ok={ok}, expected {exp}")
        return errs

    if kind == "refscan":
        m = re.match(
            r"^base=0x([0-9a-fA-F]+);\s*stride=0x([0-9a-fA-F]+);\s*blocks=(\d+)\.\.(\d+);\s*bytes=0x([0-9a-fA-F]+)(?:\.\.0x([0-9a-fA-F]+))?$", loc)
        if not m:
            return [f"{cid}: bad refscan locator {loc!r}"]
        base, stride = int(m.group(1), 16), int(m.group(2), 16)
        b0, b1 = int(m.group(3)), int(m.group(4))
        by0 = int(m.group(5), 16)
        by1 = int(m.group(6), 16) if m.group(6) else by0
        addrs = set()
        for b in range(b0, b1 + 1):
            for by in range(by0, by1 + 1):
                addrs.add(base + b * stride + by)
        total = 0
        for r in listing_rows():
            for tok_addr, _kind in ref_tokens(r["refs"]):
                if int(tok_addr, 16) in addrs:
                    total += 1
        try:
            want = int(exp)
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if total != want:
            errs.append(f"{cid}: refscan found {total} refs, expected {want}")
        return errs

    if kind == "reftok":
        m = re.match(r"^token=([0-9a-fA-F]{8}:[A-Za-z_]+)$", loc)
        if not m:
            return [f"{cid}: bad reftok locator {loc!r}"]
        token = m.group(1).lower()
        total = sum(1 for r in listing_rows() if token in r["refs"].lower())
        try:
            want = int(exp)
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if total != want:
            errs.append(f"{cid}: token {token} found in {total} rows, expected {want}")
        return errs

    if kind == "instr_regex":
        m = re.match(r"^instr\s+regex\s+(.+)$", loc)
        if not m:
            return [f"{cid}: bad instr_regex locator {loc!r}"]
        try:
            rx = re.compile(m.group(1))
        except re.error as exc:
            return [f"{cid}: bad regex {exc}"]
        total = sum(1 for r in listing_rows() if rx.search(r["instr"]))
        try:
            want = int(exp)
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if total != want:
            errs.append(f"{cid}: instr regex found {total}, expected {want}")
        return errs

    return [f"{cid}: unknown kind {kind!r}"]


def verify_citations():
    errs = []
    with open(CITATIONS, newline="", encoding="utf-8") as fh:
        rd = csv.DictReader(fh)
        rows = list(rd)
        if rd.fieldnames != ["cite_id", "claim_id", "kind", "source", "locator",
                             "enclosing_function", "expected", "refs_or_note", "label"]:
            errs.append(f"citations CSV header mismatch: {rd.fieldnames}")
    ids = set()
    for r in rows:
        cid = r["cite_id"].strip()
        if not cid or cid in ids:
            errs.append(f"bad/duplicate cite_id {cid!r}")
        ids.add(cid)
        for e in derive(r):
            errs.append(e)
    return rows, errs


def verify_candidates():
    errs = []
    with open(CANDIDATES, newline="", encoding="utf-8") as fh:
        rd = csv.DictReader(fh)
        fields = rd.fieldnames
        rows = list(rd)
    for f in CAND_FIELDS:
        if f not in fields:
            errs.append(f"candidates CSV missing column {f}")
    ranks = []
    cids = set()
    for i, r in enumerate(rows, start=2):
        cid = r.get("candidate_id", "").strip()
        if not cid:
            errs.append(f"candidates line {i}: empty candidate_id")
        if cid in cids:
            errs.append(f"candidates line {i}: duplicate candidate_id {cid}")
        cids.add(cid)
        try:
            ranks.append(int(r.get("rank", "")))
        except ValueError:
            errs.append(f"candidates line {i}: bad rank {r.get('rank')!r}")
        if r.get("status", "").strip() not in ALLOWED_STATUS:
            errs.append(f"candidates line {i}: bad status {r.get('status')!r}")
        for f in ("mechanism", "location", "evidence", "units", "scaling", "confidence"):
            if not r.get(f, "").strip():
                errs.append(f"candidates line {i}: empty {f}")
        if r.get("status", "").strip() in ("HYPOTHESIS", "UNKNOWN") and not r.get("falsifier", "").strip():
            errs.append(f"candidates line {i}: non-verified row lacks falsifier")
    if sorted(ranks) != list(range(1, len(rows) + 1)):
        errs.append(f"candidate ranks are not 1..{len(rows)}: {ranks}")
    return rows, errs


def verify_doc(cit_rows, cand_rows):
    errs = []
    if not ANALYSIS.exists():
        return ["analysis report missing"]
    text = ANALYSIS.read_text(encoding="utf-8")
    cite_ids = {r["cite_id"].strip() for r in cit_rows}
    cand_ids = {r["candidate_id"].strip() for r in cand_rows}
    all_refs = set(re.findall(r"\[(PP-[A-Z0-9-]+)\]", text))
    missing = sorted(c for c in all_refs if c not in cite_ids and c not in cand_ids)
    if missing:
        errs.append(f"doc cites unknown ids: {missing[:20]}")
    doc_cites = all_refs & cite_ids
    for cid in sorted(cand_ids):
        if cid not in text:
            errs.append(f"candidate {cid} not mentioned in analysis")
    uncited = sorted(c for c in cite_ids if c not in doc_cites)
    if uncited:
        errs.append(f"citation rows never referenced in analysis: {uncited[:30]} (n={len(uncited)})")
    # required strings / guards
    for token in ["PENDING", "PXE", "AV1.08", "NOT EXECUTED", "polarity", "phase"]:
        if token.lower() not in text.lower():
            errs.append(f"analysis missing required topic token {token!r}")
    return errs


def main():
    cit_rows, e1 = verify_citations()
    cand_rows, e2 = verify_candidates()
    e3 = []
    if not e1 and not e2:
        e3 = verify_doc(cit_rows, cand_rows)
    errs = e1 + e2 + e3
    if errs:
        print(f"FAIL: {len(errs)} problem(s)")
        for e in errs:
            print("  -", e)
        return 1
    print(f"OK: {len(cit_rows)} citation rows verified from pinned artifacts")
    print(f"OK: {len(cand_rows)} candidate rows valid (schema + ranks + status)")
    print(f"OK: analysis doc citation/candidate reference & guard checks ({ANALYSIS.name})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
