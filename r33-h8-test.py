#!/usr/bin/env python3
"""
Live test r33 write on H8 (block 7) in mode 04

Steps:
1. Check active preset and metadata
2. Backup G0 and full Bank 04, save SHA256
3. Write r33 H8 = 64 00 00 00 00 00 00 00
4. Verify ACK, checksum, echo
5. Read back Bank 04, verify only H8 r33 changed
6. Wait for user to test Bluetooth 1000 Hz L/R
7. After user confirm, allow Right only routing test
8. Rollback to original, verify Bank 04

Constraints:
- Validate block 0-9, slot 0, record 0x21, payload 8 bytes, values 0x00 or 0x64 only
- No firmware bugs, no factory reset, no flash, no auto-retry
- No live test until user confirms
"""

import sys
import os
import json
import hashlib
from datetime import datetime

# Add current directory to path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from zac009 import Client
from zac009.hidraw import HidrawTransport

# Constants
H8_BLOCK = 7
R33_RECORD = 0x21
BLOCK_SIZE = 296
NUM_BLOCKS = 10
R33_OFFSET = 0x108

# Allowed values for r33
ALLOWED_VALUES = {0x00, 0x64}

# Test routing patterns
H8_ROUTING_LEFT_ONLY = bytes([0x64, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00])
H8_ROUTING_RIGHT_ONLY = bytes([0x00, 0x64, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00])


def validate_block_index(block):
    """Validate block index is 0-9"""
    if not (0 <= block <= 9):
        raise ValueError(f"Block index must be 0-9, got {block}")


def validate_slot(slot):
    """Validate slot is 0"""
    if slot != 0:
        raise ValueError(f"Slot must be 0 (live preset), got {slot}")


def validate_record(record):
    """Validate record is 0x21 (r33)"""
    if record != R33_RECORD:
        raise ValueError(f"Record must be 0x21 (r33), got {record}")


def validate_payload(payload):
    """Validate payload is 8 bytes with only 0x00 or 0x64"""
    if len(payload) != 8:
        raise ValueError(f"Payload must be 8 bytes, got {len(payload)}")
    
    for i, byte in enumerate(payload):
        if byte not in ALLOWED_VALUES:
            raise ValueError(f"Byte {i} value 0x{byte:02X} not in allowed values {ALLOWED_VALUES}")


def sha256_bytes(data):
    """Calculate SHA256 of bytes"""
    return hashlib.sha256(data).hexdigest()


def find_hidraw_device():
    """Find ZAC-009 HID device"""
    for dev in os.listdir('/sys/class/hidraw'):
        try:
            udev = os.popen(f'udevadm info -q all -n /dev/{dev} 2>/dev/null').read()
            if 'ID_VENDOR_ID=0483' in udev and 'ID_MODEL_ID=5750' in udev:
                return f'/dev/{dev}'
        except:
            pass
    return None


def backup_bank04(client):
    """Backup full Bank 04 and return data + metadata"""
    print("Backing up Bank 04...")
    
    blocks = []
    for block_idx in range(NUM_BLOCKS):
        validate_block_index(block_idx)
        block_data = client.read_block(4, block_idx, slot=0)
        if len(block_data) != BLOCK_SIZE:
            raise ValueError(f"Block {block_idx} size {len(block_data)} != {BLOCK_SIZE}")
        blocks.append(block_data)
    
    full_bank = b''.join(blocks)
    bank_sha = sha256_bytes(full_bank)
    
    # Also backup G0 (group 9, index 2)
    g0_data = client.read_block(9, 2, slot=0)
    g0_sha = sha256_bytes(g0_data)
    
    backup = {
        'timestamp': datetime.now().isoformat(),
        'bank04_sha256': bank_sha,
        'g0_sha256': g0_sha,
        'g0_data': g0_data.hex(),
        'blocks': [block.hex() for block in blocks]
    }
    
    return backup, blocks, g0_data


def verify_ack(response):
    """Verify ACK response"""
    if response['type'] != 0x51:
        raise ValueError(f"Expected ACK type 0x51, got 0x{response['type']:02X}")
    
    if response['length'] != 0:
        raise ValueError(f"Expected ACK length 0, got {response['length']}")
    
    return True


def verify_checksum(frame_data):
    """Verify checksum in frame"""
    # Checksum is XOR of bytes from index 4 to length-2
    payload = frame_data[4:-2]
    expected_checksum = 0
    for byte in payload:
        expected_checksum ^= byte
    
    actual_checksum = frame_data[-2]
    if expected_checksum != actual_checksum:
        raise ValueError(f"Checksum mismatch: expected 0x{expected_checksum:02X}, got 0x{actual_checksum:02X}")
    
    return True


def write_r33_block(client, block, payload):
    """Write r33 to specific block"""
    validate_block_index(block)
    validate_slot(0)
    validate_record(R33_RECORD)
    validate_payload(payload)
    
    print(f"Writing r33 to block {block}: {payload.hex()}")
    
    # Use the client's write_r33 method which handles frame building and verification
    response = client.write_r33(4, block, payload, slot=0)
    
    print("✓ Write successful, ACK verified")
    return response


def read_and_verify(client, backup_blocks, block, expected_r33):
    """Read back Bank 04 and verify only r33 changed"""
    print(f"Reading back Bank 04 to verify changes...")
    
    new_blocks = []
    for block_idx in range(NUM_BLOCKS):
        validate_block_index(block_idx)
        new_block = client.read_block(4, block_idx, slot=0)
        new_blocks.append(new_block)
    
    # Verify only block H8 r33 changed
    for block_idx in range(NUM_BLOCKS):
        old_block = bytes.fromhex(backup_blocks[block_idx])
        new_block = new_blocks[block_idx]
        
        if block_idx == block:
            # This is H8 - verify r33 changed
            old_r33 = old_block[R33_OFFSET:R33_OFFSET+8]
            new_r33 = new_block[R33_OFFSET:R33_OFFSET+8]
            
            if new_r33 != expected_r33:
                raise ValueError(f"H8 r33 mismatch: expected {expected_r33.hex()}, got {new_r33.hex()}")
            
            # Verify only r33 changed (bytes 0x108-0x10F)
            old_before_r33 = old_block[:R33_OFFSET]
            new_before_r33 = new_block[:R33_OFFSET]
            if old_before_r33 != new_before_r33:
                raise ValueError(f"H8 bytes before r33 changed!")
            
            old_after_r33 = old_block[R33_OFFSET+8:]
            new_after_r33 = new_block[R33_OFFSET+8:]
            if old_after_r33 != new_after_r33:
                raise ValueError(f"H8 bytes after r33 changed!")
            
            print(f"✓ H8 r33 changed to {new_r33.hex()} as expected")
        else:
            # Other blocks should be unchanged
            if old_block != new_block:
                raise ValueError(f"Block {block_idx} changed unexpectedly!")
    
    print("✓ Verification passed: only H8 r33 changed")


def main():
    """Main test flow"""
    print("=" * 70)
    print("R33 Live Test on H8 (Block 7) - Mode 04")
    print("=" * 70)
    
    # Find device
    hidraw = find_hidraw_device()
    if not hidraw:
        print("ERROR: ZAC-009 device not found")
        return 1
    
    print(f"Found device: {hidraw}")
    
    # Initialize transport and client
    transport = HidrawTransport(hidraw)
    client = Client(transport)
    
    try:
        # Step 1: Check metadata
        print("\n[Step 1] Checking active preset and metadata...")
        
        # Read version (group 9, index 4)
        version = client.read_version()
        if version != b'MLPH-EV1.03':
            print(f"ERROR: Unexpected firmware version: {version!r}")
            return 1
        print(f"✓ Firmware version: MLPH-EV1.03")
        
        # Read G0 (group 9, index 2)
        g0 = client.read_block(9, 2, slot=0)
        mode = g0[0]
        if mode != 0x04:
            print(f"ERROR: Device not in mode 04, current mode: 0x{mode:02X}")
            return 1
        print(f"✓ Current mode: 0x{mode:02X}")
        
        # Step 2: Backup
        print("\n[Step 2] Backing up G0 and Bank 04...")
        backup, backup_blocks, g0_data = backup_bank04(client)
        
        # Save backup
        backup_file = f"backup-h8-test-{datetime.now().strftime('%Y%m%d-%H%M%S')}.json"
        with open(backup_file, 'w') as f:
            json.dump(backup, f, indent=2)
        
        print(f"✓ Backup saved to {backup_file}")
        print(f"  Bank 04 SHA256: {backup['bank04_sha256']}")
        print(f"  G0 SHA256: {backup['g0_sha256']}")
        
        # Show current H8 r33
        h8_block = bytes.fromhex(backup_blocks[H8_BLOCK])
        h8_r33 = h8_block[R33_OFFSET:R33_OFFSET+8]
        print(f"  Current H8 r33: {h8_r33.hex()}")
        
        # Step 3: Write r33
        print("\n[Step 3] Writing r33 H8 = 64 00 00 00 00 00 00 00...")
        print("WARNING: This will modify device memory. Type 'yes' to continue:")
        confirm = input("> ")
        if confirm.lower() != 'yes':
            print("Aborted by user")
            return 0
        
        response = write_r33_block(client, H8_BLOCK, H8_ROUTING_LEFT_ONLY)
        
        # Step 4: Verify
        print("\n[Step 4] Verifying ACK, checksum, echo...")
        print("✓ Already verified in write_r33_block()")
        
        # Step 5: Read back and verify
        print("\n[Step 5] Reading back Bank 04 and verifying changes...")
        read_and_verify(client, backup_blocks, H8_BLOCK, H8_ROUTING_LEFT_ONLY)
        
        # Step 6: Wait for user test
        print("\n[Step 6] Testing Bluetooth 1000 Hz...")
        print("\nPlease test with Bluetooth source:")
        print("  1. Play 1000 Hz tone, Left channel only")
        print("  2. Check if H8 outputs sound")
        print("  3. Press Enter when ready for next test...")
        input("> ")
        
        # Step 7: Test Right only
        print("\n[Step 7] Testing Right only routing...")
        print("Writing r33 H8 = 00 64 00 00 00 00 00 00...")
        print("Type 'yes' to continue:")
        confirm = input("> ")
        if confirm.lower() != 'yes':
            print("Skipping Right only test")
        else:
            write_r33_block(client, H8_BLOCK, H8_ROUTING_RIGHT_ONLY)
            read_and_verify(client, backup_blocks, H8_BLOCK, H8_ROUTING_RIGHT_ONLY)
            
            print("\nPlease test with Bluetooth source:")
            print("  1. Play 1000 Hz tone, Right channel only")
            print("  2. Check if H8 outputs sound")
            print("  3. Press Enter when done...")
            input("> ")
        
        # Step 8: Rollback
        print("\n[Step 8] Rolling back to original state...")
        original_h8_r33 = h8_r33
        print(f"Rolling back H8 r33 to: {original_h8_r33.hex()}")
        print("Type 'yes' to continue:")
        confirm = input("> ")
        if confirm.lower() != 'yes':
            print("WARNING: Rollback aborted. Device state modified.")
            print("To manually rollback, use the backup file:")
            print(f"  {backup_file}")
            return 1
        
        write_r33_block(client, H8_BLOCK, original_h8_r33)
        read_and_verify(client, backup_blocks, H8_BLOCK, original_h8_r33)
        
        # Final verification
        print("\n[Final] Verifying Bank 04 integrity...")
        final_blocks = []
        for block_idx in range(NUM_BLOCKS):
            final_block = client.read_block(4, block_idx, slot=0)
            final_blocks.append(final_block)
        
        final_bank = b''.join(final_blocks)
        final_sha = sha256_bytes(final_bank)
        
        if final_sha == backup['bank04_sha256']:
            print("✓ Bank 04 SHA256 matches original - rollback successful")
        else:
            print("ERROR: Bank 04 SHA256 mismatch after rollback!")
            print(f"  Expected: {backup['bank04_sha256']}")
            print(f"  Got:      {final_sha}")
            return 1
        
        print("\n" + "=" * 70)
        print("Test completed successfully!")
        print("=" * 70)
        
        return 0
        
    finally:
        transport.close()


if __name__ == '__main__':
    sys.exit(main())
