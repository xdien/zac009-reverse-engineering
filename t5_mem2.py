#!/usr/bin/env python3
"""Read VA bytes/strings/floats from DCP680.exe image (offline static, task5)."""
import struct, sys
import t5_rsrc as R

_DATA, _RS_RVA, _RS_SZ, _SECS = R.load_pe()

def read(va, n):
    off = R.rva2off(va - 0x400000, _SECS)
    if off is None:
        raise ValueError("unmapped va %#x" % va)
    return _DATA[off:off+n]

def cstr(va, n=256):
    b = read(va, n)
    return b.split(b"\0")[0].decode("latin1", "replace")

def wstr(va, n=512):
    b = read(va, n)
    out = []
    for i in range(0, len(b)-1, 2):
        w = struct.unpack_from("<H", b, i)[0]
        if w == 0:
            break
        out.append(chr(w))
    return "".join(out)

if __name__ == "__main__":
    for a in sys.argv[1:]:
        va = int(a, 16)
        b = read(va, 32)
        print(hex(va), b.hex(" "))
        print("  cstr:", repr(cstr(va)))
        print("  wstr:", repr(wstr(va)))
