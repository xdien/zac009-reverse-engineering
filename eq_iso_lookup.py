#!/usr/bin/env python3
"""Check for ISO 1/3-octave frequency tables in firmware; equality matrices for EQ blocks."""
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FW = (ROOT / "input/flash_64k.bin").read_bytes()
ISO = [20, 25, 32, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630,
       800, 1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000,
       12500, 16000, 20000]
seq16 = b"".join(struct.pack("<H", x) for x in ISO)
seq32 = b"".join(struct.pack("<I", x) for x in ISO)
print("ISO u16 table occurrences in flash:", FW.find(seq16))
print("ISO u32 table occurrences in flash:", FW.find(seq32))
# shorter prefixes
for n in (4, 8, 16, 31):
    pat = b"".join(struct.pack("<H", x) for x in ISO[:n])
    hits = []
    st = 0
    while True:
        k = FW.find(pat, st)
        if k < 0:
            break
        hits.append(hex(0x08000000 + k))
        st = k + 1
    print("u16 ISO prefix len", n, "hits:", hits[:10])

# equality pattern of EQ blocks
m2 = (ROOT / "python-zac009/export-01/bank-04.bin").read_bytes()
m4 = (ROOT / "preset-mode4/bank-04.bin").read_bytes()
TPL_OF = 0x0800C58E - 0x08000000


def eqblk(data, i, base=0):
    return data[base + i * 296: base + i * 296 + 248]


for name, data, base in (("m2", m2, 0), ("m4", m4, 0), ("tpl", FW, TPL_OF)):
    print("\n", name, "equality matrix (r00-r30)")
    for i in range(10):
        row = "".join("." if eqblk(data, i, base) == eqblk(data, j, base) else "X" for j in range(10))
        print("H%02d" % (i + 1), row)
