#!/usr/bin/env python3
"""Verify template block pointer tables in flash at 0x08008454.. and 0x0800799c.."""
import struct

fl = open('/home/xdien/.hermes/cache/scratch/zac009/input/flash_64k.bin', 'rb').read()


def u32(va):
    return struct.unpack_from('<I', fl, va - 0x08000000)[0]


print('table @0x08008454 (10 ptrs, A2/A1 read handler):')
for i in range(10):
    va = 0x08008454 + 4 * i
    p = u32(va)
    print(f'  [{i}] @0x{va:08X} -> 0x{p:08X}  r31sig={fl[p-0x08000000+0xF8:p-0x08000000+0x100].hex(" ")}')

print('table @0x0800799c (10 ptrs, factory slot write):')
for i in range(10):
    va = 0x0800799c + 4 * i
    p = u32(va)
    print(f'  [{i}] @0x{va:08X} -> 0x{p:08X}  r31sig={fl[p-0x08000000+0xF8:p-0x08000000+0x100].hex(" ")}')

print('table @0x08008450 (RAM base ptr): 0x%08X' % u32(0x08008450))
print('table @0x0800844c? 0x%08X' % u32(0x0800844c))
