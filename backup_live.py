#!/usr/bin/env python3
"""Read-only USB HID backup for ZAC-009. No write, no apply, no save, no firmware update."""
import os, sys, struct, time, json, hashlib
from pathlib import Path

REPORT = 64
VID, PID = 0x0483, 0x5750
SERIAL = "497521743638"

def xor_checksum(data: bytes) -> int:
    x = 0
    for b in data:
        x ^= b
    return x

def build_frame(type_byte, address, group, opcode, selector, payload=b""):
    length = len(payload)
    frame = bytearray(14 + length + 2)
    frame[0:4] = b'\x77\x77\x77\xEE'
    frame[4] = type_byte
    frame[5] = address
    frame[6] = 0
    frame[7] = group
    frame[8] = opcode
    frame[9] = selector
    frame[10] = 0
    frame[11] = 0
    struct.pack_into('<H', frame, 12, length)
    frame[14:14+length] = payload
    cs = xor_checksum(frame[4:14+length])
    frame[14+length] = cs
    frame[15+length] = 0xAA
    return bytes(frame)

def frame_to_reports(frame: bytes):
    reports = []
    for i in range(0, len(frame), REPORT):
        chunk = frame[i:i+REPORT]
        reports.append(chunk.ljust(REPORT, b'\x00'))
    return reports

def read_response(fd, timeout=2.0):
    """Read all HID reports for a complete frame.
    
    hidraw returns one 64-byte report per read(). We read the first report,
    parse the length from header, then read remaining reports.
    """
    import select, math
    buf = b""
    
    # Wait for first report
    ready, _, _ = select.select([fd], [], [], timeout)
    if not ready:
        return buf
    
    first_report = os.read(fd, 64)
    if len(first_report) < 16:
        return first_report
    
    # Verify header
    if first_report[:4] != b'\x77\x77\x77\xEE':
        return first_report
    
    buf += first_report
    
    # Parse length from header to know total frame size
    length = struct.unpack_from('<H', buf, 12)[0]
    frame_size = 14 + length + 2  # header + payload + checksum + AA
    total_reports = math.ceil(frame_size / 64)
    
    # Read remaining reports
    for _ in range(total_reports - 1):
        ready, _, _ = select.select([fd], [], [], timeout)
        if ready:
            report = os.read(fd, 64)
            buf += report
    
    # Extract complete frame
    if len(buf) >= frame_size:
        print(f"DEBUG: Read {len(buf)} bytes, frame_size={frame_size}, reports={total_reports}")
        return buf[:frame_size]
    
    print(f"DEBUG: Incomplete frame - read {len(buf)} bytes, need {frame_size}, got {total_reports-1} more reports")
    return buf

def find_frames(buf):
    frames = []
    i = 0
    while i + 16 <= len(buf):
        # Find sync header
        if buf[i:i+4] == b'\x77\x77\x77\xEE':
            # Read length from header to find exact frame end
            if i + 14 <= len(buf):
                length = struct.unpack_from('<H', buf, i + 12)[0]
                frame_end = i + 14 + length + 2  # header + payload + checksum + AA
                if frame_end <= len(buf):
                    frames.append(buf[i:frame_end])
                    i = frame_end
                    continue
        i += 1
    return frames

def parse_frame(frame):
    if len(frame) < 16 or frame[-1] != 0xAA:
        return None
    type_b = frame[4]
    address = frame[5]
    group = frame[7]
    opcode = frame[8]
    selector = frame[9]
    length = struct.unpack_from('<H', frame, 12)[0]
    payload = frame[14:14+length]
    cs_expected = xor_checksum(frame[4:14+length])
    cs_actual = frame[14+length]
    return {
        "type": f"{type_b:02X}", "address": address, "group": group,
        "opcode": opcode, "selector": selector, "length": length,
        "payload_hex": payload.hex(" "), "checksum_ok": cs_expected == cs_actual,
        "frame_hex": frame.hex(" "),
    }

def find_hid_node():
    base = Path("/sys/class/hidraw")
    for d in sorted(base.glob("hidraw*")):
        uevent = d / "device" / "uevent"
        if uevent.exists():
            text = uevent.read_text()
            if f"HID_UNIQ={SERIAL}" in text:
                return Path("/dev") / d.name
    return None

def query(fd, frame_bytes, timeout=2.0):
    for rpt in frame_to_reports(frame_bytes):
        os.write(fd, rpt)
    # Wait for firmware to prepare all reports
    time.sleep(0.5)
    raw = read_response(fd, timeout)
    frames = find_frames(raw)
    return [parse_frame(f) for f in frames if parse_frame(f) is not None]

def main():
    node = find_hid_node()
    if node is None:
        print(f"ERROR: HID device serial {SERIAL} not found", file=sys.stderr)
        sys.exit(1)
    print(f"Using {node}")

    ts = time.strftime("%Y%m%d-%H%M%S")
    outdir = Path(__file__).parent / f"backup-{ts}"
    outdir.mkdir(exist_ok=True)
    print(f"Output dir: {outdir}")

    fd = os.open(str(node), os.O_RDWR)
    try:
        results = {}
        queries = [
            ("version", build_frame(0xA2, 0x01, 0x09, 0x04, 0x00)),
            ("global_02", build_frame(0xA2, 0x01, 0x09, 0x02, 0x00)),
            ("global_05", build_frame(0xA2, 0x01, 0x09, 0x05, 0x00)),
            ("global_06", build_frame(0xA2, 0x01, 0x09, 0x06, 0x00)),
            ("logical_addr", build_frame(0xA2, 0x01, 0x09, 0x15, 0x00)),
            ("preset_meta", build_frame(0xA2, 0x01, 0x09, 0x34, 0x00)),
            ("resend_r31", build_frame(0xA2, 0x01, 0x09, 0x40, 0x00)),
        ]
        for name, frame in queries:
            reps = query(fd, frame)
            results[name] = reps
            print(f"  {name}: {len(reps)} frame(s)")
            for r in reps:
                print(f"    {r['type']} addr={r['address']} grp={r['group']} op={r['opcode']:02X} sel={r['selector']:02X} len={r['length']} cs_ok={r['checksum_ok']}")
            time.sleep(0.1)

        # Bank read: A2/03 group=03 selector=77 blocks 0..4
        # A2/04 group=04 selector=77 blocks 0..9
        # byte7=group, byte8=block_index, byte9=selector(0x77), payload empty
        for grp, blocks in [(0x03, 5), (0x04, 10)]:
            for blk in range(blocks):
                frame = build_frame(0xA2, 0x01, grp, blk, 0x77)
                reps = query(fd, frame, timeout=3.0)
                results[f"bank_{grp:02X}_block_{blk}"] = reps
                print(f"  bank {grp:02X} block {blk}: {len(reps)} frame(s)")
                time.sleep(0.1)

        # Save
        manifest = {
            "timestamp": ts,
            "hid_node": str(node),
            "serial": SERIAL,
            "vid_pid": f"{VID:04X}:{PID:04X}",
            "queries": {},
        }
        all_bytes = b""
        for name, reps in results.items():
            if reps:
                manifest["queries"][name] = {
                    "frame_count": len(reps),
                    "frames": reps,
                    "payload_bytes": reps[0]["payload_hex"] if reps else "",
                    "length": reps[0]["length"] if reps else 0,
                }
                for r in reps:
                    all_bytes += bytes.fromhex(r["frame_hex"].replace(" ", ""))

        (outdir / "manifest.json").write_text(json.dumps(manifest, indent=2))
        (outdir / "raw.bin").write_bytes(all_bytes)
        sha = hashlib.sha256(all_bytes).hexdigest()
        print(f"\nRaw backup: {outdir / 'raw.bin'} ({len(all_bytes)} bytes)")
        print(f"SHA-256: {sha}")
        manifest["sha256"] = sha
        (outdir / "manifest.json").write_text(json.dumps(manifest, indent=2))
        print(f"Manifest: {outdir / 'manifest.json'}")
    finally:
        os.close(fd)

if __name__ == "__main__":
    main()
