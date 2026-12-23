#!/usr/bin/env python3
"""I2C decode: group by SCL rising edges; choose best sample offset by voting."""
import os, sys
D = "i2c-sr-extract"
files = sorted([f for f in os.listdir(D) if f.startswith("logic-1-")], key=lambda x: int(x.split("-")[-1]))
data = b"".join(open(os.path.join(D, f), "rb").read() for f in files)
a = int(sys.argv[1]); b = int(sys.argv[2])

edges = []
prev = data[a] & 2
for i in range(a + 1, b):
    cur = data[i] & 2
    if prev == 0 and cur == 2:
        edges.append(i)
    prev = cur
print("scl rises:", len(edges))
for off in range(0, 3):
    bits = [data[min(i + off, b - 1)] & 1 for i in edges]
    print("== off", off)
    for k in range(0, len(bits) // 9 * 9, 9):
        g = bits[k:k+9]
        v = 0
        for s in g[:8]:
            v = (v << 1) | s
        print("  %8d 0x%02x %s" % (edges[k], v, "ACK" if g[8] == 0 else "NACK"))
