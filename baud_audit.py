#!/usr/bin/env python3
"""Static audit of ZAC-009 clock tree / USART BRR constants from flash_64k.bin."""
import struct, sys

FW = open('/home/xdien/.hermes/cache/scratch/zac009/input/flash_64k.bin','rb').read()
BASE = 0x08000000

def r(va, n=4):
    o = va - BASE
    return FW[o:o+n]

def u16(va): return struct.unpack('<H', r(va,2))[0]
def u32(va): return struct.unpack('<I', r(va,4))[0]

GLOBALS = {
    'DAT_08007d5c (RCC ptr)': 0x08007d5c,
    'DAT_08007d60 (HSI 8MHz)': 0x08007d60,
    'DAT_08007d64 (shift table ptr)': 0x08007d64,
    'DAT_08007d68 (HSE 8MHz)': 0x08007d68,
    'DAT_08009e58 (USART1 base)': 0x08009e58,
    'DAT_08009bf0 (GPIOA)': 0x08009bf0,
    'DAT_08009bf4 (GPIOC)': 0x08009bf4,
    'DAT_08009bf8 (USART1)': 0x08009bf8,
    'DAT_08009bfc (USART2)': 0x08009bfc,
    'DAT_08009c00 (USART3)': 0x08009c00,
}
print("=== constant words ===")
for name, va in GLOBALS.items():
    print(f"{name:32s} @0x{va:08x} = 0x{u32(va):08x}  bytes={r(va,8).hex()}")

print("\n=== shift tables ===")
for nm, pva in (('AHB shift table', u32(0x08007d64)),):
    print(nm, hex(pva))
    # pva is a pointer into reg or absolute? The code loads ldrb [r3,r1], so pva should be a RAM/flash pointer
    if 0x08000000 <= pva < 0x08010000:
        d = r(pva - 8, 32)
        print('  bytes[-8..+24]:', d.hex())
    elif 0x20000000 <= pva < 0x20005000:
        print('  (RAM table, initialized elsewhere)')
    else:
        print('  other', hex(pva))
        # try masked pointer if it looks like a literal in code?
        print('  raw @0x08007d64:', r(0x08007d64,8).hex())

print("\n=== clock constants at 0x08008cbc/0x08008cc0/0x08008fa8.. ===")
for va in range(0x08008fac, 0x08008ff4, 4):
    print(f"  0x{va:08x}: 0x{u32(va):08x}")

print("\n=== USART INIT writes in listing (08009ab8 block) ===")
print("(inspect listing.tsv 08009ab8..08009e00 for 40021018/4002101C/40004408/4000440C/40013808)")

# Parse listing tsv
import csv
rows = []
with open('/home/xdien/.hermes/cache/scratch/zac009/verified-run/evidence/listing.tsv') as f:
    rdr = csv.reader(f, delimiter='\t')
    hdr = next(rdr, None)
    for row in rdr:
        rows.append(row)
print("listing header:", hdr, "rows:", len(rows))
# Columns: print first few
for row in rows[:3]:
    print(row)

def find_writes(target, addr_lo=None, addr_hi=None):
    out = []
    for row in rows:
        if len(row) < 4: continue
        fa = row[0]
        ref = row[3].upper()
        if target in ref and ('WRITE' in ref or 'READ' in ref):
            out.append(row)
    return out

for target in ['40004408','4000440C','40004410','40004414','40013808','40004808','40021004','40021018','4002101C']:
    hits = [row for row in rows if len(row) >= 4 and target in row[3].upper()]
    writes = [row for row in hits if 'WRITE' in row[3].upper()]
    reads = [row for row in hits if 'READ' in row[3].upper()]
    print(f"\n-- {target}: {len(hits)} refs, {len(writes)} writes, {len(reads)} reads")
    for row in writes[:15]:
        print('  W', row[:4])
    for row in reads[:8]:
        print('  R', row[:4])
