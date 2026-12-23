#!/usr/bin/env python3
"""Analyze backup blocks and compare with export-01."""
import json
from pathlib import Path

def parse_payload(hex_str):
    """Convert hex string to bytes."""
    return bytes.fromhex(hex_str.replace(' ', ''))

def extract_record(payload, record_idx):
    """Extract 8-byte record from payload."""
    start = record_idx * 8
    if start + 8 > len(payload):
        return None
    return payload[start:start+8]

def analyze_block(payload_hex, block_id):
    """Analyze a single block's key records."""
    payload = parse_payload(payload_hex)
    if len(payload) != 296:
        return None
    
    # r31 at offset 248 (31 * 8)
    r31 = extract_record(payload, 31)
    # r32 at offset 256 (32 * 8)
    r32 = extract_record(payload, 32)
    # r33 at offset 264 (33 * 8)
    r33 = extract_record(payload, 33)
    
    return {
        'block': block_id,
        'r31': r31.hex(' ') if r31 else None,
        'r31+0': r31[0] if r31 else None,
        'r31+6': r31[6] if r31 else None,
        'r32': r32.hex(' ') if r32 else None,
        'r33': r33.hex(' ') if r33 else None,
    }

def main():
    # Load new backup
    new_backup = Path('/home/xdien/.hermes/cache/scratch/zac009/backup-20261222-203654/manifest.json')
    with open(new_backup) as f:
        new_data = json.load(f)
    
    # Load old export-01
    old_backup = Path('/home/xdien/.hermes/cache/scratch/zac009/python-zac009/export-01/manifest.json')
    with open(old_backup) as f:
        old_data = json.load(f)
    
    print("=" * 80)
    print("SO SÁNH BACKUP MỚI vs EXPORT-01 CŨ")
    print("=" * 80)
    
    # Analyze new backup blocks
    print("\n### BACKUP MỚI (backup-20261222-203654)")
    print(f"Timestamp: {new_data.get('timestamp', 'N/A')}")
    print(f"Version: {new_data.get('version', 'N/A')}")
    
    print("\n| Block | r31+0 | r31+6 | r31 (hex)           | r32 (hex)           | r33 (hex)           |")
    print("|-------|-------|-------|---------------------|---------------------|---------------------|")
    
    new_results = []
    for blk in range(10):
        query_key = f"bank_04_block_{blk}"
        frame_data = new_data['queries'][query_key]['frames'][0]
        payload_hex = frame_data['payload_hex']
        
        result = analyze_block(payload_hex, blk)
        new_results.append(result)
        
        if result:
            print(f"| {blk:5d} | {result['r31+0']:5d} | {result['r31+6']:5d} | {result['r31']:<19} | {result['r32']:<19} | {result['r33']:<19} |")
    
    # Analyze old export-01 blocks
    print("\n### EXPORT-01 CŨ")
    print(f"Timestamp: {old_data.get('timestamp', old_data.get('utc_started', 'N/A'))}")
    print(f"Version: {old_data.get('version', old_data.get('firmware_evidence', 'N/A'))}")
    
    # Export-01 uses 'banks' key instead of 'queries'
    old_banks = old_data.get('banks', old_data.get('queries', {}))
    
    print("\n| Block | r31+0 | r31+6 | r31 (hex)           | r32 (hex)           | r33 (hex)           |")
    print("|-------|-------|-------|---------------------|---------------------|---------------------|")
    
    old_results = []
    for blk in range(10):
        query_key = f"bank_04_block_{blk}"
        if query_key in old_banks:
            frame_data = old_banks[query_key]['frames'][0]
            payload_hex = frame_data['payload_hex']
        else:
            # Try alternative key format
            alt_key = f"block_{blk}"
            if alt_key in old_data.get('banks', {}):
                frame_data = old_data['banks'][alt_key]['frames'][0]
                payload_hex = frame_data['payload_hex']
            else:
                # Load from bank file
                bank_file = Path('/home/xdien/.hermes/cache/scratch/zac009/python-zac009/export-01') / f'bank_04_block_{blk}.bin'
                if bank_file.exists():
                    payload_hex = bank_file.read_bytes().hex(' ')
                else:
                    old_results.append(None)
                    continue
        
        result = analyze_block(payload_hex, blk)
        old_results.append(result)
        
        if result:
            print(f"| {blk:5d} | {result['r31+0']:5d} | {result['r31+6']:5d} | {result['r31']:<19} | {result['r32']:<19} | {result['r33']:<19} |")
    
    # Compare differences
    print("\n" + "=" * 80)
    print("SO SÁNH CHI TIẾT")
    print("=" * 80)
    
    print("\n### Khác biệt r31+0 (enable flag?)")
    print("| Block | Mới | Cũ  | Thay đổi |")
    print("|-------|-----|-----|----------|")
    for blk in range(10):
        new_val = new_results[blk]['r31+0']
        old_val = old_results[blk]['r31+0']
        diff = "✓" if new_val != old_val else ""
        print(f"| {blk:5d} | {new_val:3d} | {old_val:3d} | {diff:8s} |")
    
    print("\n### Khác biệt r31+6")
    print("| Block | Mới | Cũ  | Thay đổi |")
    print("|-------|-----|-----|----------|")
    for blk in range(10):
        new_val = new_results[blk]['r31+6']
        old_val = old_results[blk]['r31+6']
        diff = "✓" if new_val != old_val else ""
        print(f"| {blk:5d} | {new_val:3d} | {old_val:3d} | {diff:8s} |")
    
    print("\n### Khác biệt r32 (crossover)")
    print("| Block | Mới                 | Cũ                  |")
    print("|-------|---------------------|---------------------|")
    for blk in range(10):
        new_val = new_results[blk]['r32']
        old_val = old_results[blk]['r32']
        marker = " ←" if new_val != old_val else ""
        print(f"| {blk:5d} | {new_val} | {old_val}{marker} |")
    
    print("\n### Khác biệt r33 (routing matrix)")
    print("| Block | Mới                 | Cũ                  |")
    print("|-------|---------------------|---------------------|")
    for blk in range(10):
        new_val = new_results[blk]['r33']
        old_val = old_results[blk]['r33']
        marker = " ←" if new_val != old_val else ""
        print(f"| {blk:5d} | {new_val} | {old_val}{marker} |")
    
    # Pattern analysis
    print("\n" + "=" * 80)
    print("PHÂN TÍCH PATTERN")
    print("=" * 80)
    
    # Count r31+0 patterns
    new_r31_0_count = sum(1 for r in new_results if r['r31+0'] == 1)
    old_r31_0_count = sum(1 for r in old_results if r['r31+0'] == 1)
    
    print(f"\nSố output có r31+0=1:")
    print(f"  Mới: {new_r31_0_count}/10")
    print(f"  Cũ:  {old_r31_0_count}/10")
    
    if new_r31_0_count == 1:
        print(f"\n  ⚠ Chỉ có 1 output active (block {next(i for i, r in enumerate(new_results) if r['r31+0'] == 1)})")
        print(f"  → Phù hợp với triệu chứng 'chỉ H3 phát'")
    
    # Check r33 routing
    print("\nRouting matrix r33 (non-zero lanes):")
    for blk in range(10):
        r33_bytes = bytes.fromhex(new_results[blk]['r33'].replace(' ', ''))
        active_lanes = [i for i, b in enumerate(r33_bytes) if b != 0]
        if active_lanes:
            print(f"  Block {blk}: lanes {active_lanes} = {[r33_bytes[i] for i in active_lanes]}")
        else:
            print(f"  Block {blk}: tất cả lanes = 0")

if __name__ == '__main__':
    main()
