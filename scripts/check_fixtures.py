#!/usr/bin/env python3
"""Verify fixtures/manifest.json hashes, sizes and schema without hardware."""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "fixtures" / "manifest.json"
REQUIRED_COMMON = {
    "firmware_version",
    "mode",
    "block",
    "record",
    "raw_values",
    "test_ids",
    "provenance",
    "evidence_class",
    "limitations",
}


def fail(message: str) -> None:
    print(f"fixture-manifest ERROR: {message}", file=sys.stderr)
    raise SystemExit(1)


def parse_hex(text: str) -> bytes:
    compact = "".join(text.split())
    if len(compact) % 2:
        raise ValueError("odd hex length")
    return bytes.fromhex(compact)


def verify_file_entry(entry: dict, require_file: bool = True) -> None:
    path = entry.get("path")
    if not isinstance(path, str):
        fail(f"entry missing path: {entry!r}")
    if require_file:
        file_path = ROOT / path
        if not file_path.is_file():
            fail(f"missing fixture file: {path}")
        raw = file_path.read_bytes()
        if len(raw) != entry.get("size"):
            fail(f"size mismatch for {path}: {len(raw)} != {entry.get('size')}")
        digest = hashlib.sha256(raw).hexdigest()
        if digest != entry.get("sha256"):
            fail(f"sha256 mismatch for {path}: {digest} != {entry.get('sha256')}")


def verify_common(entry: dict, label: str) -> None:
    missing = REQUIRED_COMMON - set(entry)
    if missing:
        fail(f"{label} missing structured keys: {sorted(missing)}")


def verify_frame_hex(entry: dict, label: str) -> None:
    frame = entry.get("frame_hex")
    if not isinstance(frame, str):
        return
    try:
        raw = parse_hex(frame)
    except ValueError as exc:
        fail(f"{label} invalid frame_hex: {exc}")
    if len(raw) < 16:
        fail(f"{label} frame too short ({len(raw)} bytes)")
    if raw[0:4] == b"\x77\x77\x77\xee":
        payload_len = int.from_bytes(raw[12:14], "little")
        expected_len = 16 + payload_len
    elif raw[0:4] == b"\x5a\x5a\x5a\xee":
        payload_len = raw[11]
        expected_len = 16 + payload_len
    else:
        fail(f"{label} unexpected sync {raw[0:4].hex()}")
        return
    if len(raw) != expected_len:
        fail(f"{label} frame length {len(raw)} != {expected_len}")
    if raw[-1] != 0xAA:
        fail(f"{label} bad terminator 0x{raw[-1]:02x}")
    checksum = 0
    for byte in raw[4:-2]:
        checksum ^= byte
    if checksum != raw[-2]:
        fail(f"{label} checksum 0x{raw[-2]:02x} != computed 0x{checksum:02x}")


def main() -> None:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    if manifest.get("schema") != "zac009-fixture-manifest/1":
        fail(f"unexpected schema: {manifest.get('schema')!r}")
    if manifest.get("schema_version") != "1.0.0":
        fail(f"unexpected schema_version: {manifest.get('schema_version')!r}")
    if manifest.get("missing_expected_assets"):
        fail("missing_expected_assets is not empty")

    firmware = manifest.get("firmware") or {}
    verify_file_entry(firmware)

    for section in ("fixtures", "metadata_fixtures"):
        for entry in manifest.get(section, []):
            verify_file_entry(entry)
            verify_common(entry, f"{section}:{entry.get('path')}")
            verify_frame_hex(entry, f"{section}:{entry.get('path')}")

    for entry in manifest.get("protocol_fixtures", []):
        label = f"protocol:{entry.get('id')}"
        verify_common(entry, label)
        verify_frame_hex(entry, label)
        if "report_64_hex" in entry:
            try:
                report = parse_hex(entry["report_64_hex"])
            except ValueError as exc:
                fail(f"{label} invalid report_64_hex: {exc}")
            if len(report) != 64:
                fail(f"{label} report_64_hex is {len(report)} bytes, expected 64")

    print(
        "fixture-manifest OK:",
        len(manifest.get("fixtures", [])),
        "fixtures,",
        len(manifest.get("metadata_fixtures", [])),
        "metadata,",
        len(manifest.get("protocol_fixtures", [])),
        "protocol entries",
    )


if __name__ == "__main__":
    main()
