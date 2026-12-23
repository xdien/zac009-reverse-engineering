#!/usr/bin/env python3
"""Dump Bank03 template EQ records for parameter-map."""
from zaclib import *
def rec(va, idx, n=8):
    return flash()[va-BASE+idx*8: va-BASE+idx*8+n]
for name, va in (("tpl-B3-block0", 0x0800D23E), ("tpl-B3-block1", 0x0800D11E)):
    print(name)
    for i in range(0, 6):
        print("  r%02d %s" % (i, rec(va, i).hex()))
    for i in range(29, 36):
        print("  r%02d %s" % (i, rec(va, i).hex()))
print("tpl-B4-block0")
for i in list(range(0, 4)) + list(range(30, 37)):
    print("  r%02d %s" % (i, rec(0x0800C58E, i).hex()))
