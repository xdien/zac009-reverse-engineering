#!/usr/bin/env python3
"""Candidate-unit arithmetic for the r34/r35 constants 56, 420, 500, (800 bank03 template).

No firmware consumer exists; these are arithmetic candidates only (unverified).
"""
from pathlib import Path

vals = [56, 420, 500, 800]
print('Candidate interpretations of values', vals)
print('\n-- A) delay in samples @ 48 kHz (c=343 m/s) --')
for v in vals:
    ms = v / 48.0
    m = v / 48000.0 * 343.0
    print(f'  {v:4d} smp -> {ms:8.4f} ms -> {m:6.4f} m  ({m*100:7.2f} cm)')
print('\n-- B) delay in samples @ 44.1 kHz --')
for v in vals:
    ms = v / 44.1
    m = v / 44100.0 * 343.0
    print(f'  {v:4d} smp -> {ms:8.4f} ms -> {m:6.4f} m')

print('\n-- C) distance in cm (x0.01 m) --')
for v in vals:
    print(f'  {v:4d} cm -> {v/100:5.2f} m')

print('\n-- D) time in 0.1 ms --')
for v in vals:
    print(f'  {v:4d} -> {v/10:5.1f} ms -> samples@48k = {v/10*48:7.1f}')

print('\n-- E) time in microseconds --')
for v in vals:
    print(f'  {v:4d} us -> {v/1000:6.3f} ms -> {v/1000*0.343:6.3f} m')

print('\n-- F) samples @48k to reach round distances (m) --')
for d in (0.4, 0.5, 1.0, 2.0, 3.0, 3.5, 4.0, 5.0):
    print(f'  {d:4.1f} m -> {d*48000/343:8.2f} samples')
print('\n-- G) raw ratios --')
print('  420/56 =', 420/56, ' 500/56 =', 500/56, ' 800/56 =', 800/56)

print('\n-- H) bank03 template context values --')
print('  bank03 block0 last u16 of 0xF8 record = 0x01C2 =', 0x01C2)
print('  bank03 block1 last u16 of 0xF8 record = 0x0258 =', 0x0258)
