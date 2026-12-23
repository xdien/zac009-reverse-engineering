#!/usr/bin/env python3
"""Create a small synthetic capture (raw + .sr) for CLI smoke test of u2dec.py."""
import zipfile, sys
sys.path.insert(0, ".")
from u2dec import gen_uart_stream, xor_bytes

rate = 1000000
baud = 57600
frame = bytearray([0x5A, 0x5A, 0x5A, 0xEE, 0x51, 0x01, 0x03, 0x04, 0x02, 0x1F, 0x00, 0x08,
                   0x58, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x02, 0x1F])
frame += bytes([xor_bytes(frame[4:22]), 0xAA])
rx = bytes([0x7F, 0x7F, 0x7F]) + bytes(range(0x10, 0x1F)) + bytes([0x30, 0x5A])

st = gen_uart_stream(bytes(frame), baud, rate)
gap = bytearray([1]) * 2000
st += gap
st += gen_uart_stream(rx, baud, rate)
# channel 1 = inverted idle (just noise), channel 0 = stream
raw = bytes(((b & 1) | 0x02) for b in st)
open("u2dec_selftest.raw", "wb").write(raw)
with zipfile.ZipFile("u2dec_selftest.sr", "w") as z:
    z.writestr("metadata", "[global]\nsigrok version=0.6.0\n\n[device 1]\ncapturefile=logic-1\ntotal probes=2\nsamplerate=1 MHz\nunitsize=1\nprobe1=TX\nprobe2=RX\n")
    z.writestr("logic-1-1", raw)
print("wrote u2dec_selftest.raw / u2dec_selftest.sr (%d samples)" % len(st))
