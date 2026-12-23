#!/usr/bin/env python3
"""Decode I2C transactions from sigrok raw capture around sample ranges."""
import os, sys
D = "i2c-sr-extract"
files = sorted([f for f in os.listdir(D) if f.startswith("logic-1-")], key=lambda x: int(x.split("-")[-1]))
CH = 4194304
data = b"".join(open(os.path.join(D, f), "rb").read() for f in files)
N = len(data)

def decode(start, end):
    out = []
    sda = (data[start] >> 0) & 1
    scl = (data[start] >> 1) & 1
    bits = []
    state = "IDLE"
    i = start
    while i < end:
        v = data[i] & 3
        nsda, nscl = v & 1, (v >> 1) & 1
        if scl and nscl and sda and not nsda:  # start
            if bits:
                out.append(("bits", "".join(bits)))
            out.append(("START", i))
            bits = []
        elif scl and nscl and not sda and nsda:  # stop
            if bits:
                out.append(("bits", "".join(bits)))
            out.append(("STOP", i))
            bits = []
        elif not scl and nscl:  # rising edge, sample SDA
            bits.append(str(nsda))
            if len(bits) == 9:
                b = int("".join(bits[:8]), 2)
                out.append(("BYTE", i, "0x%02x" % b, "ACK" if bits[8] == "0" else "NACK"))
                bits = []
        sda, scl = nsda, nscl
        i += 1
    if bits:
        out.append(("bits", "".join(bits)))
    return out

if __name__ == "__main__":
    a = int(sys.argv[1]); b = int(sys.argv[2])
    for ev in decode(a, b):
        print(ev)
