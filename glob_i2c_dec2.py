#!/usr/bin/env python3
"""Clean I2C read of 0x390: just print SDA/SCL transitions in range."""
import os
D = "i2c-sr-extract"
files = sorted([f for f in os.listdir(D) if f.startswith("logic-1-")], key=lambda x: int(x.split("-")[-1]))
data = b"".join(open(os.path.join(D, f), "rb").read() for f in files)
a, b = 1766935, 1767490
# print compressed run-length with (scl,sda)
last=None; start=a
runs=[]
for i in range(a,b):
    v=data[i]&3
    if v!=last:
        if last is not None: runs.append((start,i,last))
        last=v; start=i
runs.append((start,b,last))
for s,e,v in runs:
    print("%8d..%8d len=%3d SCL=%d SDA=%d" % (s,e,e-s,(v>>1)&1,v&1))
