#!/usr/bin/env python3
"""Dump app/boot vector table and entry call chain."""
import struct
from zaclib import *
for base in [0x08000000, 0x08005000]:
    print("vector table at 0x%08x:" % base)
    for i in range(0, 8):
        v = u32(base + 4*i)
        print("  [%2d] 0x%08x" % (i, v))
