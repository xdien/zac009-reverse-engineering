#!/usr/bin/env python3
"""Detail comparison of Bank 04 EQ r00..r30 across blocks and sources."""
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FL = (ROOT / "input/flash_64k.bin").read_bytes()
TPL_OF = 0x0800C58E - 0x08000000
m2 = (ROOT / "python-zac009/export-01/bank-04.bin").read_bytes()
m4 = (ROOT / "preset-mode4/bank-04.bin").read_bytes()
B = 296


def blk(data, i, base=0):
    return data[base + i * B: base + (i + 1) * B]


def rec(b, r):
    return struct.unpack_from("<HHHBB", b, r * 8)


def main():
    print("m4 block0 eq sha:", [blk(m4, i)[:248].hex()[:16] for i in range(10)])
    print("m4 eq blocks equal to block0:",
          [blk(m4, i)[:248] == blk(m4, 0)[:248] for i in range(10)])
    print("m2 eq blocks equal to block0:",
          [blk(m2, i)[:248] == blk(m2, 0)[:248] for i in range(10)])
    tpls = [blk(FL, i, TPL_OF) for i in range(10)]
    print("tpl eq blocks equal to block0:",
          [tpls[i][:248] == tpls[0][:248] for i in range(10)])

    print("\nm4 blk8 records:")
    for r in range(37):
        print("r%02d off=%03x %s" % (r, r * 8, struct.unpack_from("<HHHBB", blk(m4, 8), r * 8)))

    print("\nm4 blk8 vs blk0 differences:")
    for r in range(31):
        a = rec(blk(m4, 0), r); b = rec(blk(m4, 8), r)
        if a != b:
            print("r%02d blk0=%s blk8=%s" % (r, a, b))

    print("\nm2 blocks 0..9 r00..r30 unique freqs per block:")
    for i in range(10):
        recs = [rec(blk(m2, i), r) for r in range(31)]
        print("blk%d freqs=%s" % (i, [x[0] for x in recs]))
    print("\nm4 blocks 0..9 r00..r30 freqs per block:")
    for i in range(10):
        recs = [rec(blk(m4, i), r) for r in range(31)]
        print("blk%d freqs=%s" % (i, [x[0] for x in recs]))
    print("\ntpl blocks 0..9 r00..r30 freqs per block:")
    for i in range(10):
        recs = [rec(blk(FL, i, TPL_OF), r) for r in range(31)]
        print("blk%d freqs=%s" % (i, [x[0] for x in recs]))

    # m4 block8 Q vs gains
    print("\nm4 blk8 (f,g,q):")
    for r in range(31):
        print(r, rec(blk(m4, 8), r))
    # gain vs Q relation in m4 blk0
    print("\nm4 blk0 gain/Q:")
    for r in range(31):
        f, g, q, x, y = rec(blk(m4, 0), r)
        print("r%02d f=%d g=%d q=%d (g-600=%d)" % (r, f, g, q, g - 600))

    # min/max of all fields
    for name, data, off in [("m2", m2, 0), ("m4", m4, 0), ("tpl", FL, TPL_OF)]:
        fs = []; gs = []; qs = []; b6 = set(); b7 = set()
        for i in range(10):
            bb = blk(data, i, off)
            for r in range(31):
                f, g, q, x, y = rec(bb, r)
                fs.append(f); gs.append(g); qs.append(q); b6.add(x); b7.add(y)
        print(name, "freq min/max", min(fs), max(fs), "gain", min(gs), max(gs),
              "Q", min(qs), max(qs), "b6", b6, "b7", b7)


if __name__ == "__main__":
    main()
