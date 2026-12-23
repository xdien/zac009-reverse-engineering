#!/usr/bin/env python3
"""Offline verification of Task-5 facts from DCP680.exe / disassembly cache.

Prints:
  - constants used by time formatter 0x4b4830 (0.1 and 10.0)
  - boundary values raw 98..101 under the decompiled rule
  - default object/bank meanings summarized from handler decompiles
No binary execution; reads static data only via t5_mem2.
"""
import struct
import t5_mem2 as M

def dbl(va):
    return struct.unpack('<d', M.read(va, 8))[0]

def t_to_ms(raw):
    # FUN_004b4830: raw<100 -> raw*0.1; raw>=100 -> (raw-100)+10
    return raw * dbl(0x7c2c78) if raw < 100 else (raw - 100) + dbl(0x7be310)

def at_time_fmt(raw):
    # FUN_004b4a80: raw<7 -> (raw+3)*0.1 ms; else raw-6 ms (%dms)
    return (raw + 3) * dbl(0x7c2c78) if raw < 7 else float(raw - 6)

def main():
    print('const 0x7c2c78 =', dbl(0x7c2c78))
    print('const 0x7be310 =', dbl(0x7be310))
    print('const 0x7c6708 =', dbl(0x7c6708), '(dB offset in FUN_004b4990)')
    for r in (0, 98, 99, 100, 101, 420):
        print(f'r31 time raw={r} -> {t_to_ms(r):.1f} ms')
    for r in (0, 5, 6, 7, 56, 100):
        print(f'r35[1] raw={r} -> {at_time_fmt(r)} ms')
    print('level default 420 -> %.1f dBu' % (420 * dbl(0x7c2c78) - dbl(0x7c6708)))
    print('296 bank base 0x81d9e8; r31 0x81dae0, r32 0x81dae8, r34 0x81daf8, r35 0x81db00, r36 0x81db08')
    print('288 bank base 0x81d328; noisegate byte block*0x120+0x108')
    print('handlers: 0x43a500 level, 0x43a910 at.time, 0x43ac80 re.time(control-50)')
    print('          0x43b8c0 threshold(<=level), 0x43be40 ratio, 0x43c2e0 attack(control-50), 0x43c790 release')
    print('source combo 2063 handler 0x43a420 = no-op; noisegate 0x43a450 -> InData 0x4d3d60 -> 288 +0x108')

if __name__ == '__main__':
    main()
