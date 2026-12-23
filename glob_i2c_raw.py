#!/usr/bin/env python3
"""Minimal sigrok raw I2C decoder for the boot capture (offline)."""
import os, sys

D = "i2c-sr-extract"
files = sorted([f for f in os.listdir(D) if f.startswith("logic-1-")], key=lambda x: int(x.split("-")[-1]))
CH = 4194304

def bit_at(i):
    fi = i // CH
    if fi >= len(files):
        return 0
    with open(os.path.join(D, files[fi]), "rb") as f:
        f.seek(i % CH)
        b = f.read(1)[0]
    return b

print("files", len(files))
# sample a few values
for i in [0, 1000, 1561057, 1766855, 1766941]:
    print(i, hex(bit_at(i)))
