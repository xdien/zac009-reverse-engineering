#!/usr/bin/env python3
"""Compute ZAC-009 USART BRR exactly as FUN_08009da0 does, from clock tree constants.
Usage:
  python3 baud_calc.py           # show actual
  python3 baud_calc.py --check   # assert actual values / counterfactual
"""
import struct, sys
FW = open('/home/xdien/.hermes/cache/scratch/zac009/input/flash_64k.bin','rb').read()
def u32(va): return struct.unpack_from('<I', FW, va-0x08000000)[0]
print("constants: RCC=0x%x HSI=%d/2=%d HSE=%d USART1_base=0x%x USART2=0x%x USART3=0x%x" % (
    u32(0x08007d5c), u32(0x08007d60), u32(0x08007d68), u32(0x08007d60),
    u32(0x08009e58), u32(0x08009bfc), u32(0x08009c00)))
# RCC_CFGR after FUN_08008c14: HPRE=0, PPRE1=4 (/2), PPRE2=0, SW=PLL
SYSCLK = 8_000_000 * 9
HCLK = SYSCLK // 1
PCLK1 = HCLK // 2
PCLK2 = HCLK // 1
print("SYSCLK=%d HCLK=%d PCLK1=%d PCLK2=%d" % (SYSCLK, HCLK, PCLK1, PCLK2))

def brr_for(base, baud, cr1_over8=False):
    pclk = PCLK2 if base == u32(0x08009e58) else PCLK1
    if cr1_over8:
        mant_div = 25 * pclk // (2 * baud)
    else:
        mant_div = 25 * pclk // (4 * baud)
    mant = mant_div // 100
    rem = mant_div % 100
    if cr1_over8:
        frac = ((rem * 8 + 50) // 100) & 7
    else:
        frac = ((rem * 16 + 50) // 100) & 0xF
    return (mant << 4) | frac, pclk, mant_div, mant, rem, frac

def baud_from_brr(brr, pclk, over8=False):
    div = (brr >> 4) + (brr & 0xF) / 16.0
    if over8:
        div = (brr >> 4) + (brr & 7) / 8.0
    return pclk / (16.0 * div) if not over8 else pclk / (8.0 * div)

targets = [("USART1", u32(0x08009e58)), ("USART2", u32(0x08009bfc)), ("USART3", u32(0x08009c00))]
baud = 57600
ok = True
for name, base in targets:
    brr, pclk, md, mant, rem, frac = brr_for(base, baud)
    act = baud_from_brr(brr, pclk)
    print("%s base=0x%08x PCLK=%d: %d*25/(4*%d)=%d -> mant=%d rem=%d frac=%d BRR=0x%04X actual=%.3f" % (
        name, base, pclk, pclk, baud, md, mant, rem, frac, brr, act))
    if name == "USART1" and brr != 0x04E2: ok = False
    if name == "USART2" and brr != 0x0271: ok = False
    if name == "USART3" and brr != 0x0271: ok = False

print("\nCounterfactual:")
print("  BRR 0x04E2 with PCLK1=36MHz -> %.1f baud" % baud_from_brr(0x04E2, 36_000_000))
print("  BRR 0x04E2 with PCLK2=72MHz -> %.1f baud" % baud_from_brr(0x04E2, 72_000_000))
print("  BRR 0x0271 with PCLK1=36MHz -> %.1f baud" % baud_from_brr(0x0271, 36_000_000))
if '--check' in sys.argv:
    assert abs(baud_from_brr(0x04E2, 36_000_000) - 28800) < 0.01
    assert abs(baud_from_brr(0x04E2, 72_000_000) - 57600) < 0.01
    assert abs(baud_from_brr(0x0271, 36_000_000) - 57600) < 0.01
    assert brr_for(u32(0x08009bfc), 57600)[0] == 0x0271
    print("CHECK", "PASS" if ok else "FAIL")
    sys.exit(0 if ok else 1)
