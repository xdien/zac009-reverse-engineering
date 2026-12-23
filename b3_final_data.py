#!/usr/bin/env python3
"""Final offline verification + artefact generation for Bank 03 report."""
import hashlib
import struct
from pathlib import Path

ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

def fwslice(va, n):
    return fw[va - BASE: va - BASE + n]

b0 = fwslice(0x0800D23E, 288)   # template for block 0 (literal 0800843c)
b14 = fwslice(0x0800D11E, 288)  # template for blocks 1..4 (literal 08008440)
blocks = [b0] + [b14] * 4
out = b''.join(blocks)
(ROOT / 'bank03-template-5blocks.bin').write_bytes(out)
print('bank03-template-5blocks.bin', len(out), hashlib.sha256(out).hexdigest())

# record compare with Bank04 template
t4 = fwslice(0x0800C58E, 296)
eq_same = all(b0[r*8:r*8+8] == t4[r*8:r*8+8] for r in range(31))
print('Bank03 r00-r30 == Bank04 template r00-r30:', eq_same)
for r in range(31, 36):
    print(f'r{r}: b0={b0[r*8:r*8+8].hex(" ")} b14={b14[r*8:r*8+8].hex(" ")} b04={t4[r*8:r*8+8].hex(" ")}')

# diff b0/b14
d = [i for i in range(288) if b0[i] != b14[i]]
print('b0 vs b14 diffs:', [hex(i) for i in d])

# runtime zero
rt = (ROOT / 'python-zac009/export-01/bank-03.bin').read_bytes()
print('runtime bank03 len/nonzero/sha:', len(rt), sum(1 for x in rt if x), hashlib.sha256(rt).hexdigest())

# formulas
B3 = 0x20000806
B4 = 0x20000DA6
print('B3 end (5*0x120):', hex(B3 + 5*0x120), '== B4?', B3 + 5*0x120 == B4)
for blk in (0, 1, 4, 5, 6):
    print(f'B3 blk{blk}: RAM {hex(B3 + blk*0x120)} EEPROM s0 {hex(0x400 + blk*0x120)} EEPROM s1 {hex(0x400 + 0x1120 + blk*0x120)}')
print('Bank04 blk0 RAM', hex(B4), 'EEPROM slot0', hex(0x9A0))
print('Bank03 block5 EEPROM slot0', hex(0x400+5*0x120), '= Bank04 slot0 base 0x9a0?', 0x400+5*0x120 == 0x9A0)
print('Bank03 block5 EEPROM slot1', hex(0x400+0x1120+5*0x120), '= Bank04 slot1 base?', 0x400+0x1120+5*0x120 == 0x9A0+0x1120)

# UART1 bug arithmetic
sub = 0x15
blk = sub - 0x0B
addr = B4 + blk*0x128
print('UART1 sub 0x15 -> block', blk, 'Bank04 base formula', hex(addr),
      '+0xfa r31+2 =', hex(addr + 0xFA), '; 080098ec(4,10,0x1f) reads at', hex(addr + 0x1F*8),
      'for 8 bytes to', hex(addr + 0x1F*8 + 7))
for sub2 in range(0x0b, 0x23):
    if sub2 - 0x0b > 9:
        print(f'  sub {sub2:#04x} -> block {sub2-0x0b:#04x} addr {B4+(sub2-0x0b)*0x128:#x}')
        break

# Write a formatted template dump
with open(ROOT / 'bank03-template-dump.txt', 'w') as f:
    f.write('Bank 03 reconstructed template (5 blocks x 288) from code mapping\n')
    f.write('block0 = flash@0x0800D23E (literal 0x0800843c)\n')
    f.write('block1..4 = flash@0x0800D11E (literal 0x08008440)\n\n')
    for i, b in enumerate(blocks):
        f.write(f'=== block {i} ===\n')
        for off in range(0, 288, 16):
            chunk = b[off:off+16]
            f.write(f'{off:03X}: ' + ' '.join(f'{x:02x}' for x in chunk) + '\n')
        f.write('\n')
    f.write('=== record map (8 bytes/record) ===\n')
    for r in range(36):
        r0 = b0[r*8:r*8+8]
        r1 = b14[r*8:r*8+8]
        f.write(f'r{r:02d} 0x{r*8:03X}  b0={r0.hex(" ")}  b1..4={r1.hex(" ")}'
                f'  u16={struct.unpack("<4H", r0)}\n')
print('wrote bank03-template-dump.txt')
