#!/usr/bin/env python3
"""Dump Bank04/Bank03 record values from flash templates + runtime exports."""
import json, os, struct
from zaclib import *

TPL_B4 = 0x0800C58E
TPL_B3_0 = 0x0800D23E
TPL_B3_1 = 0x0800D11E

def rec(va, idx, n=8):
    return flash()[va-BASE+idx*8: va-BASE+idx*8+n]

print("Bank04 template block0 records r31..r36:")
for i in range(31, 37):
    print("  r%02d @0x%03x: %s" % (i, i*8, rec(TPL_B4, i).hex()))
print("Bank04 template block9 records r31..r36:")
for i in range(31, 37):
    print("  r%02d: %s" % (i, rec(TPL_B4 + 9*0x128, i).hex()))
print("Bank04 EQ r00..r03 block0:")
for i in range(0, 4):
    print("  r%02d: %s" % (i, rec(TPL_B4, i).hex()))
print("Bank03 tpl block0 r31..r35:")
for i in range(31, 36):
    print("  r%02d: %s" % (i, rec(TPL_B3_0, i).hex()))
print("Bank03 tpl block1 r31..r35:")
for i in range(31, 36):
    print("  r%02d: %s" % (i, rec(TPL_B3_1, i).hex()))

for path, label in [("python-zac009/export-01/bank-04.bin", "mode02 export"),
                    ("preset-mode4/bank-04.bin", "mode04 preset")]:
    if not os.path.exists(path):
        print("missing", path); continue
    b = open(path, "rb").read()
    print("\n%s (%d bytes, %d blocks):" % (label, len(b), len(b)//296))
    for blk in range(min(10, len(b)//296)):
        base = blk*296
        vals = []
        for i in range(31, 37):
            vals.append("r%02d=%s" % (i, b[base+i*8:base+i*8+8].hex()))
        print("  H%-2d %s" % (blk+1, " | ".join(vals)))
