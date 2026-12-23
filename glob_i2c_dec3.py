#!/usr/bin/env python3
"""I2C read of EEPROM 0x390.. with robust SCL-rise sampling."""
import os
D = "i2c-sr-extract"
files = sorted([f for f in os.listdir(D) if f.startswith("logic-1-")], key=lambda x: int(x.split("-")[-1]))
data = b"".join(open(os.path.join(D, f), "rb").read() for f in files)
a, b = 1766850, 1767500
# collect SCL rising edges (sample a few after edge)
edges = []
prev = data[a] & 3
for i in range(a + 1, b):
    v = data[i] & 3
    if ((prev >> 1) & 1) == 0 and ((v >> 1) & 1) == 1:
        # sample sda at i+2
        sda = data[min(i + 2, b - 1)] & 1
        edges.append((i, sda))
    prev = v
print("edges", len(edges))
# group into 9-bit
bits = []
for i, s in edges:
    bits.append((i, s))
for k in range(0, len(bits) // 9 * 9, 9):
    grp = bits[k:k + 9]
    val = 0
    for _, s in grp[:8]:
        val = (val << 1) | s
    ack = "ACK" if grp[8][1] == 0 else "NACK"
    print("%8d byte=0x%02x %s" % (grp[0][0], val, ack))
rem = bits[len(bits)//9*9:]
print("remainder:", [(i, s) for i, s in rem])
