#!/usr/bin/env python3
"""
ZAC-009 Mode Switch Test Plan
Plan: https://hermes-agent.nousresearch.com

Plan:
1. Read G0 (A2 09 02) - verify current state
2. Send mode switch command (A1 09 02) - change mode 2 -> 4
3. Read G0 again - verify change
4. Prompt user to test outputs, then rollback if needed

Commands from static analysis:
- Mode switch: 77 77 77 EE A1 01 00 09 02 00 00 00 08 00 04 00 03 00 00 00 00 00 A4 AA
- Factory reset: 77 77 77 EE A1 01 00 09 60 00 00 00 00 00 C9 AA
"""

import os
import sys
import time
import fcntl
from functools import reduce
from operator import xor

# Find hidraw device dynamically
def find_hidraw():
    for dev in os.listdir('/sys/class/hidraw'):
        try:
            udev = os.popen(f'udevadm info -q all -n /dev/{dev} 2>/dev/null').read()
            if 'ID_VENDOR_ID=0483' in udev and 'ID_MODEL_ID=5750' in udev:
                return f'/dev/{dev}'
        except:
            pass
    return None

def build_frame(type_byte, addr, slot, group, opcode, selector, payload):
    """Build ZAC-009 HID frame with proper header, XOR checksum, and terminator."""
    # Header
    frame = bytearray([0x77, 0x77, 0x77, 0xEE])
    # Type, address, slot, group, opcode, selector
    frame.extend([type_byte, addr, slot, group, opcode, selector])
    # Reserved bytes (copied to reply)
    frame.extend([0x00, 0x00])
    # Payload length (uint16 LE)
    length = len(payload)
    frame.extend([length & 0xFF, (length >> 8) & 0xFF])
    # Payload
    frame.extend(payload)
    # XOR checksum over bytes [4, end of payload)
    checksum = reduce(xor, frame[4:])
    frame.append(checksum)
    # Terminator
    frame.append(0xAA)
    return bytes(frame)

def send_and_receive(fd, frame, timeout=2.0):
    """Send frame and wait for response."""
    # Pad to 64 bytes (HID report size)
    report = bytearray(64)
    report[:len(frame)] = frame
    
    # Write (no report ID)
    try:
        os.write(fd, bytes(report))
    except OSError as e:
        return None, f"Write error: {e}"
    
    # Read response with timeout
    import select
    ready, _, _ = select.select([fd], [], [], timeout)
    if not ready:
        return None, "Timeout waiting for response"
    
    try:
        resp = os.read(fd, 64)
    except OSError as e:
        return None, f"Read error: {e}"
    
    return resp, None

def validate_response(resp):
    """Validate response header, checksum, terminator."""
    if len(resp) < 16:
        return False, "Response too short"
    
    # Check header
    if resp[:4] != bytes([0x77, 0x77, 0x77, 0xEE]):
        return False, f"Bad header: {resp[:4].hex()}"
    
    # Check terminator
    length = resp[12] | (resp[13] << 8)
    terminator_pos = 14 + length + 1  # +1 for checksum
    if terminator_pos >= len(resp):
        return False, "Response truncated"
    if resp[terminator_pos] != 0xAA:
        return False, f"Bad terminator at {terminator_pos}: 0x{resp[terminator_pos]:02X}"
    
    # Verify checksum
    payload_end = 14 + length
    checksum = reduce(xor, resp[4:payload_end])
    if resp[payload_end] != checksum:
        return False, f"Checksum mismatch: expected 0x{checksum:02X}, got 0x{resp[payload_end]:02X}"
    
    return True, "OK"

def read_query(fd, group, opcode, selector=0x77, payload=b''):
    """Send A2 query and return response payload."""
    frame = build_frame(0xA2, 0x01, 0x00, group, opcode, selector, payload)
    resp, err = send_and_receive(fd, frame)
    if err:
        return None, err
    
    valid, msg = validate_response(resp)
    if not valid:
        return None, msg
    
    # Extract payload from response
    length = resp[12] | (resp[13] << 8)
    payload_data = resp[14:14+length]
    return payload_data, None

def write_command(fd, group, opcode, selector, payload):
    """Send A1 write command and return response."""
    frame = build_frame(0xA1, 0x01, 0x00, group, opcode, selector, payload)
    resp, err = send_and_receive(fd, frame)
    if err:
        return None, err
    
    valid, msg = validate_response(resp)
    if not valid:
        return None, msg
    
    return resp, None

def main():
    print("=== ZAC-009 Mode Switch Test ===\n")
    
    # Find device
    hidraw = find_hidraw()
    if not hidraw:
        print("ERROR: Cannot find HID device 0483:5750")
        sys.exit(1)
    print(f"Found device: {hidraw}")
    
    # Open device
    try:
        fd = os.open(hidraw, os.O_RDWR)
    except PermissionError:
        print(f"ERROR: Permission denied for {hidraw}. Try: sudo chmod 666 {hidraw}")
        sys.exit(1)
    
    try:
        # Step 1: Read current G0
        print("\n--- Step 1: Read current G0 (A2 09 02) ---")
        g0_data, err = read_query(fd, 0x09, 0x02)
        if err:
            print(f"ERROR: {err}")
            sys.exit(1)
        print(f"G0 data: {g0_data.hex(' ')}")
        print(f"  Mode (byte 0): 0x{g0_data[0]:02X} (expected 0x02)")
        print(f"  Byte 1: 0x{g0_data[1]:02X}")
        print(f"  Byte 2 (status): 0x{g0_data[2]:02X}")
        
        original_g0 = bytes(g0_data)
        
        # Step 2: Send mode switch command
        print("\n--- Step 2: Send mode switch (A1 09 02) ---")
        print("Changing mode from 0x02 to 0x04 (factory default)...")
        
        # Build new payload: only change byte 0 to 0x04
        new_payload = bytearray(g0_data)
        new_payload[0] = 0x04
        print(f"New payload: {bytes(new_payload).hex(' ')}")
        
        resp, err = write_command(fd, 0x09, 0x02, 0x00, bytes(new_payload))
        if err:
            print(f"ERROR: {err}")
            print("Rollback may not be needed - mode switch failed.")
            sys.exit(1)
        
        resp_type = resp[4]
        print(f"Response type: 0x{resp_type:02X}")
        if resp_type == 0x51:
            print("✓ ACK received (mode switch successful)")
        elif resp_type == 0x52:
            print("✗ Validation error - command rejected")
            sys.exit(1)
        else:
            print(f"? Unexpected response type: 0x{resp_type:02X}")
        
        # Wait for mode change to settle
        print("\nWaiting 1 second for mode change to settle...")
        time.sleep(1)
        
        # Step 3: Read G0 again
        print("\n--- Step 3: Verify G0 changed ---")
        g0_data_new, err = read_query(fd, 0x09, 0x02)
        if err:
            print(f"ERROR: {err}")
            sys.exit(1)
        print(f"G0 data: {g0_data_new.hex(' ')}")
        print(f"  Mode (byte 0): 0x{g0_data_new[0]:02X} (expected 0x04)")
        
        if g0_data_new[0] == 0x04:
            print("\n✓✓✓ Mode successfully changed to 0x04 (factory default)")
            print("\nPlease test all outputs (H1-H10) now.")
            print("If outputs work correctly, we're done!")
            print("If not, run rollback with: python3 mode_switch.py rollback")
        else:
            print(f"\n✗ Mode change failed. Got 0x{g0_data_new[0]:02X}, expected 0x04")
            sys.exit(1)
        
    finally:
        os.close(fd)

def rollback():
    """Rollback mode to original value."""
    print("\n=== Rollback Mode to 0x02 ===\n")
    
    hidraw = find_hidraw()
    if not hidraw:
        print("ERROR: Cannot find HID device")
        sys.exit(1)
    
    fd = os.open(hidraw, os.O_RDWR)
    try:
        # Read current G0
        g0_data, err = read_query(fd, 0x09, 0x02)
        if err:
            print(f"ERROR reading G0: {err}")
            sys.exit(1)
        
        print(f"Current G0: {g0_data.hex(' ')}")
        
        # Rollback to original
        original_payload = bytearray(g0_data)
        original_payload[0] = 0x02
        print(f"Rolling back to: {bytes(original_payload).hex(' ')}")
        
        resp, err = write_command(fd, 0x09, 0x02, 0x00, bytes(original_payload))
        if err:
            print(f"ERROR: {err}")
            sys.exit(1)
        
        resp_type = resp[4]
        if resp_type == 0x51:
            print("✓ Rollback successful")
        else:
            print(f"✗ Rollback failed with type 0x{resp_type:02X}")
            sys.exit(1)
        
        # Verify
        time.sleep(0.5)
        g0_verify, err = read_query(fd, 0x09, 0x02)
        if err:
            print(f"ERROR verifying: {err}")
            sys.exit(1)
        
        if g0_verify[0] == 0x02:
            print(f"✓ Mode restored to 0x02")
        else:
            print(f"✗ Verification failed: mode is 0x{g0_verify[0]:02X}")
            sys.exit(1)
    
    finally:
        os.close(fd)

if __name__ == '__main__':
    if len(sys.argv) > 1 and sys.argv[1] == 'rollback':
        rollback()
    else:
        main()
