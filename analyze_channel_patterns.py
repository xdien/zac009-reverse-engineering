#!/usr/bin/env python3
"""Compare new backup with export-01 to identify channel selection patterns."""
import json
from pathlib import Path

def load_new_backup(path):
    """Load new backup format."""
    with open(path / 'manifest.json') as f:
        manifest = json.load(f)
    
    blocks = []
    for i in range(10):
        key = f'bank_04_block_{i}'
        if key in manifest['queries']:
            payload_hex = manifest['queries'][key]['payload'][0]
            payload = bytes.fromhex(payload_hex)
            blocks.append({
                'block_id': i,
                'payload': payload,
                'r31': payload[248:256],
                'r32': payload[256:264],
                'r33': payload[264:272]
            })
    
    return manifest, blocks

def load_export01(path):
    """Load export-01 format."""
    with open(path / 'manifest.json') as f:
        manifest = json.load(f)
    
    blocks = []
    if 'banks' in manifest and '04' in manifest['banks']:
        for i in range(10):
            if i < len(manifest['banks']['04']):
                payload_hex = manifest['banks']['04'][i]['payload'][0]
                payload = bytes.fromhex(payload_hex)
                blocks.append({
                    'block_id': i,
                    'payload': payload,
                    'r31': payload[248:256],
                    'r32': payload[256:264],
                    'r33': payload[264:272]
                })
    
    return manifest, blocks

def analyze_pattern(blocks, label):
    """Analyze r31 patterns in blocks."""
    print(f"\n{'='*60}")
    print(f"{label}")
    print('='*60)
    
    print("\nRecord 31 (per-output control flags):")
    print(f"{'Block':<6} {'r31+0':<6} {'r31+6':<6} {'r31+7':<6} {'r31 hex':<20}")
    print('-' * 50)
    
    active_blocks = []
    for b in blocks:
        r31 = b['r31']
        r31_plus_0 = r31[0]
        r31_plus_6 = r31[6]
        r31_plus_7 = r31[7]
        
        marker = ''
        if r31_plus_0 == 1:
            marker = ' ← ENABLED?'
            active_blocks.append(b['block_id'])
        elif r31_plus_6 == 1:
            marker = ' ← gate=1'
        
        print(f"{b['block_id']:<6} {r31_plus_0:<6} {r31_plus_6:<6} {r31_plus_7:<6} {r31.hex():<20}{marker}")
    
    print(f"\nBlocks with r31+0=1: {active_blocks}")
    print(f"Count: {len(active_blocks)}")
    
    print("\nRecord 32 (routing matrix):")
    print(f"{'Block':<6} {'r32 hex':<20}")
    print('-' * 30)
    for b in blocks:
        print(f"{b['block_id']:<6} {b['r32'].hex():<20}")
    
    print("\nRecord 33 (additional flags):")
    print(f"{'Block':<6} {'r33 hex':<20}")
    print('-' * 30)
    for b in blocks:
        print(f"{b['block_id']:<6} {b['r33'].hex():<20}")
    
    return active_blocks

def compare_blocks(new_blocks, old_blocks):
    """Compare corresponding blocks between new and old."""
    print("\n" + "="*60)
    print("COMPARISON: NEW vs EXPORT-01")
    print("="*60)
    
    print(f"\n{'Block':<6} {'Old r31+0':<10} {'New r31+0':<10} {'Changed?':<10}")
    print('-' * 40)
    
    for i in range(min(len(new_blocks), len(old_blocks))):
        old_r31_plus_0 = old_blocks[i]['r31'][0]
        new_r31_plus_0 = new_blocks[i]['r31'][0]
        changed = 'YES' if old_r31_plus_0 != new_r31_plus_0 else 'no'
        print(f"{i:<6} {old_r31_plus_0:<10} {new_r31_plus_0:<10} {changed:<10}")

def main():
    new_path = Path('/home/xdien/.hermes/cache/scratch/zac009/backup-20261222-203654')
    old_path = Path('/home/xdien/.hermes/cache/scratch/zac009/python-zac009/export-01')
    
    print("Loading new backup...")
    new_manifest, new_blocks = load_new_backup(new_path)
    print(f"Loaded {len(new_blocks)} blocks from new backup")
    
    print("\nLoading export-01...")
    old_manifest, old_blocks = load_export01(old_path)
    print(f"Loaded {len(old_blocks)} blocks from export-01")
    
    # Analyze patterns
    new_active = analyze_pattern(new_blocks, "NEW BACKUP (backup-20261222-203654)")
    old_active = analyze_pattern(old_blocks, "EXPORT-01 (historical)")
    
    # Compare
    if old_blocks:
        compare_blocks(new_blocks, old_blocks)
    
    # Summary
    print("\n" + "="*60)
    print("SUMMARY")
    print("="*60)
    print(f"New backup active blocks (r31+0=1): {new_active}")
    print(f"Export-01 active blocks (r31+0=1): {old_active}")
    
    if new_active and old_active:
        if set(new_active) == set(old_active):
            print("✓ Pattern unchanged")
        else:
            print("✗ Pattern CHANGED")
            print(f"  Newly disabled: {set(old_active) - set(new_active)}")
            print(f"  Newly enabled: {set(new_active) - set(old_active)}")

if __name__ == '__main__':
    main()
