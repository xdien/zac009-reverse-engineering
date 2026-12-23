#!/usr/bin/env python3
"""Parse full_disasm.txt (objdump i386 listing) into fast lookup maps.
Offline helper for DCP680 task 5. No I/O outside local files.
"""
import re, bisect, os

LISTING = "/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt"
LINE = re.compile(r"^\s*([0-9a-f]{6,8}):\t([0-9a-f ]+)\t(.*)$")

_cache = {}

def load():
    if "rows" in _cache:
        return _cache
    rows = []  # (addr, bytes_hex, text)
    with open(LISTING, "r", errors="replace") as f:
        for line in f:
            m = LINE.match(line.rstrip("\n"))
            if not m:
                continue
            try:
                a = int(m.group(1), 16)
            except ValueError:
                continue
            rows.append((a, m.group(2).strip(), m.group(3).strip()))
    rows.sort(key=lambda r: r[0])
    _cache["rows"] = rows
    _cache["addrs"] = [r[0] for r in rows]
    _cache["byaddr"] = {r[0]: r for r in rows}
    return _cache

def row(addr):
    c = load()
    a = addr if isinstance(addr, int) else int(addr, 16)
    return c["byaddr"].get(a)

def disasm(addr, count=40):
    c = load()
    a = addr if isinstance(addr, int) else int(addr, 16)
    i = bisect.bisect_left(c["addrs"], a)
    out = []
    for k in range(i, min(i + count, len(c["rows"]))):
        r = c["rows"][k]
        if out and r[0] != out[-1][0] + len(bytes.fromhex(out[-1][1])):
            break
        out.append(r)
    return out

def fmt(rows):
    return "\n".join("%08x:\t%-24s %s" % (a, b, t) for a, b, t in rows)

def thunk_target(addr, depth=4):
    """Follow e9 rel32 / eb rel8 / ff 25 abs32 to final target (int) or None."""
    for _ in range(depth):
        r = row(addr)
        if not r:
            return None
        b = bytes.fromhex(r[1])
        if b[:1] == b"\xe9" and len(b) >= 5:
            rel = int.from_bytes(b[1:5], "little", signed=True)
            addr = addr + 5 + rel
        elif b[:1] == b"\xeb" and len(b) >= 2:
            rel = int.from_bytes(b[1:2], "little", signed=True)
            addr = addr + 2 + rel
        elif b[:2] == b"\xff\x25" and len(b) >= 6:
            slot = int.from_bytes(b[2:6], "little")
            return ("iat", slot)
        else:
            return addr
    return addr

def jmp_or_target(addr):
    t = thunk_target(addr)
    if t is None:
        return None
    if isinstance(t, tuple):
        return t
    # if landed on a function prologue
    return t

def refs_to_imm(value, lo=0x401000, hi=0x7c0000):
    """Return list of (addr, row) whose instruction text mentions hex value (immediate/disp)."""
    c = load()
    hx = "%x" % value
    out = []
    for a, b, t in c["rows"]:
        if lo <= a <= hi and ("0x" + hx) in t:
            out.append((a, b, t))
    return out

if __name__ == "__main__":
    import sys
    for a in sys.argv[1:]:
        ai = int(a, 16)
        print("### %08x -> %s" % (ai, thunk_target(ai)))
        print(fmt(disasm(ai, 25)))
