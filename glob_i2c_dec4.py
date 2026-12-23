#!/usr/bin/env python3
"""I2C decode using midpoints of SCL-high runs (robust against 1-sample noise)."""
import os, sys
D = "i2c-sr-extract"
files = sorted([f for f in os.listdir(D) if f.startswith("logic-1-")], key=lambda x: int(x.split("-")[-1]))
data = b"".join(open(os.path.join(D, f), "rb").read() for f in files)
a = int(sys.argv[1]) if len(sys.argv) > 1 else 1766850
b = int(sys.argv[2]) if len(sys.argv) > 2 else 1767500

def scl(i): return (data[i] >> 1) & 1
def sda(i): return data[i] & 1

i = a
bits = []
while i < b:
    if scl(i) == 0:
        i += 1
        continue
    j = i
    while j < b and scl(j) == 1:
        j += 1
    if j - i >= 4:
        mid = (i + j) // 2
        bits.append((i, sda(mid)))
    i = j
print("bits:", len(bits))
for k in range(0, len(bits) // 9 * 9, 9):
    g = bits[k:k+9]
    v = 0
    for _, s in g[:8]:
        v = (v << 1) | s
    print("%8d 0x%02x %s" % (g[0][0], v, "ACK" if g[8][1] == 0 else "NACK"))
print("rem", bits[len(bits)//9*9:])
