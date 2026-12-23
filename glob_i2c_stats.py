#!/usr/bin/env python3
import os
from collections import Counter
D = "i2c-sr-extract"
files = sorted([f for f in os.listdir(D) if f.startswith("logic-1-")], key=lambda x: int(x.split("-")[-1]))
data = b"".join(open(os.path.join(D, f), "rb").read() for f in files)
print("len", len(data))
print("unique values (top):", Counter(data).most_common(12))
# find transitions in low bits within 1560000..1562000
seg = data[1560000:1563000]
print("first unique:", Counter(seg).most_common(8))
# print sequence of changes for lower 4 bits
last = None
changes = []
for i, b in enumerate(data[:2000000]):
    v = b & 0x0f
    if v != last:
        changes.append((i, hex(v)))
        last = v
        if len(changes) > 20: break
print(changes)
