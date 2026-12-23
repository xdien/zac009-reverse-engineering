#!/usr/bin/env python3
"""Parse sigrok I2C CSV and reconstruct transactions."""
import sys
import json

path = sys.argv[1]
with open(path) as f:
    lines = [l.strip() for l in f if l.strip()]

# Reconstruct bytes from bit lines + address/data annotations
transactions = []
current = None
bits = []
expected_bits = 8

def flush_bits(target):
    """Convert accumulated bits into a byte value."""
    if len(bits) >= 8:
        val = 0
        for b in bits[:8]:
            val = (val << 1) | (1 if b == '1' else 0)
        return val, bits[8:]
    return None, bits

i = 0
while i < len(lines):
    line = lines[i]
    
    if line == 'i2c-1: Start' or line == 'i2c-1: Start repeat':
        # Flush any pending
        if current:
            transactions.append(current)
        current = {
            'start': line,
            'addr_byte': None,
            'addr_rw': None,
            'addr_7bit': None,
            'bytes': [],
            'acks': [],
            'stop': False,
            'notes': []
        }
        bits = []
        i += 1
        continue
    
    if line == 'i2c-1: Stop':
        if current:
            current['stop'] = True
            transactions.append(current)
            current = None
        bits = []
        i += 1
        continue
    
    if current is None:
        i += 1
        continue
    
    if line in ('i2c-1: 0', 'i2c-1: 1'):
        bits.append(line[-1])
        i += 1
        continue
    
    if line.startswith('i2c-1: Write') or line.startswith('i2c-1: Read'):
        # Direction bit - combine with prior bits
        rw_bit = 0 if line.endswith('Write') else 1
        if len(bits) >= 7:
            addr_high = 0
            for b in bits[-7:]:
                addr_high = (addr_high << 1) | (1 if b == '1' else 0)
            current['addr_7bit'] = addr_high
            current['addr_rw'] = rw_bit
            bits = []
        i += 1
        continue
    
    if line == 'i2c-1: Address write' or line == 'i2c-1: Address read':
        # Next line is the value
        i += 1
        if i < len(lines):
            try:
                val = int(lines[i], 16)
                current['addr_byte'] = val
                current['addr_7bit'] = val >> 1
                current['addr_rw'] = val & 1
            except ValueError:
                pass
        bits = []
        i += 1
        continue
    
    if line == 'i2c-1: Data write' or line == 'i2c-1: Data read':
        # Next line is the value
        i += 1
        if i < len(lines):
            try:
                val = int(lines[i], 16)
                current['bytes'].append(('data', val, 'W' if line.endswith('write') else 'R'))
            except ValueError:
                pass
        bits = []
        i += 1
        continue
    
    if line == 'i2c-1: ACK':
        current['acks'].append('ACK')
        bits = []
        i += 1
        continue
    
    if line == 'i2c-1: NACK':
        current['acks'].append('NACK')
        bits = []
        i += 1
        continue
    
    i += 1

if current:
    transactions.append(current)

# Also handle "bit + ack" pattern: after Address/Data annotation, there may be remaining bits before ACK
# Let's count by addr_7bit
from collections import Counter
addr_counts = Counter()
for t in transactions:
    if t['addr_7bit'] is not None:
        addr_counts[t['addr_7bit']] += 1

print("=== I2C transactions by 7-bit address ===")
for addr, count in addr_counts.most_common():
    rw_label = ""
    print(f"  0x{addr:02X} ({addr}): {count} transactions")

print(f"\nTotal transactions: {len(transactions)}")

# Show first N transactions detail
print("\n=== First 30 transactions ===")
for idx, t in enumerate(transactions[:30]):
    addr7 = t['addr_7bit']
    rw = 'R' if t['addr_rw'] == 1 else 'W'
    data_bytes = [b[1] for b in t['bytes']]
    data_hex = ' '.join(f'{b:02X}' for b in data_bytes[:16])
    if len(data_bytes) > 16:
        data_hex += ' ...'
    print(f"[{idx:3d}] 7bit=0x{addr7:02X} {rw} data=[{data_hex}] stop={t['stop']} acks={len(t['acks'])}")

# Find AT24C256C (expected 0x50 7-bit)
print("\n=== Transactions at 7-bit 0x50 (expected AT24C256C) ===")
at24_trans = [t for t in transactions if t['addr_7bit'] == 0x50]
print(f"Count: {len(at24_trans)}")
for idx, t in enumerate(at24_trans[:20]):
    rw = 'R' if t['addr_rw'] == 1 else 'W'
    data_bytes = [b[1] for b in t['bytes']]
    data_hex = ' '.join(f'{b:02X}' for b in data_bytes[:32])
    print(f"  [{idx}] {rw} data=[{data_hex}]")

# Save transactions JSON
with open('/home/xdien/.hermes/cache/scratch/zac009/i2c-analysis/transactions.json', 'w') as f:
    json.dump([{
        'start': t['start'],
        'addr_7bit': t['addr_7bit'],
        'addr_byte': t['addr_byte'],
        'rw': 'R' if t['addr_rw'] == 1 else 'W',
        'bytes': t['bytes'],
        'acks': t['acks'],
        'stop': t['stop']
    } for t in transactions], f, indent=2)
print("\nSaved transactions.json")
