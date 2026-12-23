#!/usr/bin/env python3
"""Offline parser for Bank 04 EQ records r00..r30 (offset 0x000..0x0F7).

Reads only local files; no device I/O.
"""
import hashlib
import json
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FLASH = ROOT / "input/flash_64k.bin"
M2 = ROOT / "python-zac009/export-01/bank-04.bin"
M4 = ROOT / "preset-mode4/bank-04.bin"
TEMPLATE_VA = 0x0800C58E
BLOCK = 296
REC = 8
NBAND = 31


def blocks(data, base=0):
    return [data[base + i * BLOCK: base + (i + 1) * BLOCK] for i in range(10)]


def template_blocks():
    fl = FLASH.read_bytes()
    off = TEMPLATE_VA - 0x08000000
    return [fl[off + i * BLOCK: off + (i + 1) * BLOCK] for i in range(10)]


def parse_record(b):
    freq, gain, q, b6, b7 = struct.unpack_from("<HHHBB", b, 0)
    return freq, gain, q, b6, b7


def main():
    fl = FLASH.read_bytes()
    m2 = M2.read_bytes()
    m4 = M4.read_bytes()
    print("flash", len(fl), hashlib.sha256(fl).hexdigest())
    print("mode02", len(m2), hashlib.sha256(m2).hexdigest())
    print("mode04", len(m4), hashlib.sha256(m4).hexdigest())
    print("blocks: m2=%d m4=%d" % (len(m2) // BLOCK, len(m4) // BLOCK))

    srcs = {"m2": blocks(m2), "m4": blocks(m4), "tpl": template_blocks()}
    for name, blks in srcs.items():
        print("\n== %s ==" % name)
        for bi, blk in enumerate(blks):
            recs = [parse_record(blk[r * REC:(r + 1) * REC]) for r in range(NBAND)]
            freqs = [x[0] for x in recs]
            gains = [x[1] for x in recs]
            qs = [x[2] for x in recs]
            b6 = sorted(set(x[3] for x in recs))
            b7 = sorted(set(x[4] for x in recs))
            print(
                "blk%02d freq[%s..%s] gain min=%d max=%d nonzeroQ=%s "
                "Qvals=%s b6=%s b7=%s"
                % (
                    bi,
                    freqs[0],
                    freqs[-1],
                    min(gains),
                    max(gains),
                    sum(1 for q in qs if q),
                    sorted(set(qs)),
                    b6,
                    b7,
                )
            )

    # ISO check: freq same across all blocks/sources?
    all_freqs = set()
    for name, blks in srcs.items():
        for blk in blks:
            for r in range(NBAND):
                all_freqs.add(parse_record(blk[r * REC:(r + 1) * REC])[0])
    print("\nunique freq values across all blocks/sources (%d):" % len(all_freqs))
    print(sorted(all_freqs))

    # per-band detail for block 0 of each source
    print("\nband | m2(freq,gain,Q,b6,b7) | m4 | tpl")
    for r in range(NBAND):
        vals = []
        for name in ("m2", "m4", "tpl"):
            vals.append(parse_record(srcs[name][0][r * REC:(r + 1) * REC]))
        print("r%02d %s | %s | %s | %s" % (r, vals[0][0], vals[0][1:], vals[1][1:], vals[2][1:]))

    # all-block frequency consistency and summary ranges by source & block
    print("\nfreqs per band (block0 m2):", [parse_record(srcs["m2"][0][r * REC:(r + 1) * REC])[0] for r in range(NBAND)])
    for name, blks in srcs.items():
        print("\n### %s block x band table (freq,gain,Q) ###" % name)
        for bi, blk in enumerate(blks):
            recs = [parse_record(blk[r * REC:(r + 1) * REC]) for r in range(NBAND)]
            print("blk%d" % bi)
            print(" freq:", " ".join(str(x[0]) for x in recs))
            print(" gain:", " ".join(str(x[1]) for x in recs))
            print(" Q   :", " ".join(str(x[2]) for x in recs))
            print(" b6/7:", " ".join("%d/%d" % (x[3], x[4]) for x in recs))

    # global min/max
    for name, blks in srcs.items():
        gs = []; qs = []
        for blk in blks:
            for r in range(NBAND):
                f, g, q, b6, b7 = parse_record(blk[r * REC:(r + 1) * REC])
                gs.append(g); qs.append(q)
        print(name, "gain min/max", min(gs), max(gs), "Q min/max", min(qs), max(qs),
              "Q nonzero distinct", sorted(set(q for q in qs if q))[:30], "count", len(set(qs)))

    # backup manifest comparison
    mf = ROOT / "backup-20261222-203654/manifest.json"
    if mf.exists():
        j = json.loads(mf.read_text())
        print("\nmanifest keys:", list(j.keys())[:20])
        print("manifest snippet:", str(j)[:500])


if __name__ == "__main__":
    main()
