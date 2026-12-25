#!/usr/bin/env python3
"""ZAC-009 Time Alignment Phase 2 preparation tool (offline-first, gated writes).

Scope
-----
Runtime candidate: Bank04 ``r31[4:6]`` (record selector ``0x1F``, 8 bytes at
block offset ``0xF8..0xFF``; delay candidate = payload bytes 4..5, uint16
little-endian).  ``r31[4:6]`` remains HYPOTHESIS/UNKNOWN until physical
measurement: this tool never promotes it to VERIFIED_RUNTIME.

Safety invariants
-----------------
* ``prepare`` and ``analyze`` never touch hardware and never send a frame.
* ``backup`` is read-only (A2/09/04 version check + A2/04 block reads) and
  double-reads the full 296-byte block before saving binary + JSON evidence.
* ``write`` / ``restore`` are DRY-RUN by default: no A1 frame is ever sent
  without both ``--execute`` and an exact per-write operator confirmation
  phrase typed at an interactive prompt.  There is no ``--yes`` / non-interactive
  bypass.
* Every write re-reads the whole 296-byte block immediately before building
  the 8-byte payload; only r31 bytes 4..5 may change.  The live block must
  equal the expected state derived from the verified backup.
* After an approved write the full 296-byte block is read back and compared
  byte-for-byte against the expected post-write block.  Any difference STOPS
  the sequence (no retry, no automatic rollback write); the operator must run
  the explicit ``restore`` command.
* ``persisted_verified`` is always False: the EEPROM flush is asynchronous.
* No hardware is opened unless a live subcommand is invoked; tests use
  ``ZAC009.mock`` / in-memory transports only.

Wire write used: ``A1/04/<block>/0x1F`` slot 0, N=8, 8-byte payload, ACK
(0x51) verified by ``zac009.client.Client``, then full-block readback.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import math
import struct
import sys
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SDK_DIR = ROOT / 'python-zac009'
if str(SDK_DIR) not in sys.path:
    sys.path.insert(0, str(SDK_DIR))

from zac009 import APP_VERSION, ZAC009  # noqa: E402
from zac009.client import Client  # noqa: E402
from zac009_sdk.output import R31_OFFSET, R31_RECORD  # noqa: E402
from zac009_sdk.time_alignment import patch_r31_time  # noqa: E402

TOOL_VERSION = '1.0'
SCHEMA_BACKUP = 'zac009-time-alignment-phase2-backup-v1'
SCHEMA_RUN = 'zac009-time-alignment-phase2-run-v1'

BANK04_GROUP = 4
BLOCK_COUNT = 10
BLOCK_SIZE = 296
RECORD_SIZE = 8
R31_RECORD_INDEX = R31_RECORD  # 0x1F
R31_OFFSET_BYTES = R31_OFFSET  # 0xF8 (248)
R31_SIZE = 8
R31_TIME_OFFSET = 4  # r31[4:6] = payload bytes 4..5, little-endian u16
R31_TIME_ABS_OFFSETS = (R31_OFFSET_BYTES + 4, R31_OFFSET_BYTES + 5)  # 252, 253
APP_VERSION_ASCII = 'MLPH-EV1.03'

TEST_RAWS = (0, 10, 20, 50, 100, 110)
PERSISTED_VERIFIED = False
PERSISTENCE_NOTE = (
    'slot=0 writes update RAM/active preset immediately; the EEPROM flush is '
    'asynchronous. RAM readback does not prove persistence; power loss before '
    'the flush may lose the change. persisted_verified is always False.')
CANDIDATE_STATUS = 'HYPOTHESIS/UNKNOWN'
CANDIDATE_NOTE = (
    'Bank04 r31[4:6] remains HYPOTHESIS/UNKNOWN until physical measurement; '
    'the host formatter is only a hypothesis and is not asserted equal to the '
    'DSP unit.')

# ---------------------------------------------------------------------------
# WAV signal definition (deterministic, documented for the measurement sheet)
# ---------------------------------------------------------------------------
WAV_SAMPLE_RATE = 48000
WAV_CHANNELS = 1
WAV_SAMPLE_WIDTH_BYTES = 2
WAV_TONE_HZ = 1000.0
WAV_BURST_MS = 20.0
WAV_INTERVAL_MS = 500.0  # exact start-to-start repetition interval
WAV_LEAD_IN_MS = 100.0
WAV_TAIL_MS = 100.0
WAV_BURST_COUNT = 12
WAV_AMPLITUDE_FS = 0.25  # peak amplitude, -12.04 dBFS, no clipping
WAV_FADE_MS = 1.0
WAV_SPEC = {
    'sample_rate_hz': WAV_SAMPLE_RATE,
    'channels': WAV_CHANNELS,
    'sample_width_bytes': WAV_SAMPLE_WIDTH_BYTES,
    'encoding': 'PCM signed 16-bit little-endian',
    'tone_frequency_hz': WAV_TONE_HZ,
    'burst_duration_ms': WAV_BURST_MS,
    'burst_repetition_interval_ms': WAV_INTERVAL_MS,
    'burst_count': WAV_BURST_COUNT,
    'lead_in_ms': WAV_LEAD_IN_MS,
    'tail_ms': WAV_TAIL_MS,
    'peak_amplitude_fs': WAV_AMPLITUDE_FS,
    'peak_dbfs': round(20.0 * math.log10(WAV_AMPLITUDE_FS), 2),
    'fade_ms': WAV_FADE_MS,
    'sample_count': (int(WAV_SAMPLE_RATE * WAV_LEAD_IN_MS // 1000)
                     + (WAV_BURST_COUNT - 1) * int(WAV_SAMPLE_RATE * WAV_INTERVAL_MS // 1000)
                     + int(WAV_SAMPLE_RATE * WAV_BURST_MS // 1000)
                     + int(WAV_SAMPLE_RATE * WAV_TAIL_MS // 1000)),
}

# ---------------------------------------------------------------------------
# Worksheet definition
# ---------------------------------------------------------------------------
WORKSHEET_FIELDS = [
    'step',
    'row_type',
    'raw_value',
    'payload_bytes_r31',
    'predicted_h1_ms',
    'predicted_h2_ms',
    'predicted_h3_ms',
    'baseline_channel_delay_ms',
    'measured_relative_delay_ms',
    'baseline_corrected_delay_ms',
    'readback_verification',
    'restoration_status',
    'notes',
    'baseline_corrected_formula',
    'measurement_instruction',
]
BASELINE_CORRECTED_FORMULA = (
    'baseline_corrected_delay_ms = measured_relative_delay_ms - baseline_channel_delay_ms')
MEASUREMENT_INSTRUCTION = (
    'Two probes (reference + modified RCA line-level outputs, identical source routed to both, '
    'matching EQ/crossover/polarity); trigger on the reference burst leading edge; capture >=3 '
    'bursts per raw setting; measure relative delay and subtract the pre-write baseline delay.')
PREDICTION_H3_DEFAULT = 'FIT_REQUIRED'


def iso_utc_now():
    """UTC wall clock with millisecond precision."""
    return datetime.now(timezone.utc).isoformat(timespec='milliseconds').replace('+00:00', 'Z')


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(bytes(data)).hexdigest()


# ---------------------------------------------------------------------------
# Pure encode / hypothesis helpers
# ---------------------------------------------------------------------------
def validate_raw(raw) -> int:
    if type(raw) is not int or not 0 <= raw <= 0xFFFF:
        raise ValueError('raw value must be an integer 0..65535')
    return raw


def raw_le_bytes(raw: int) -> bytes:
    return validate_raw(raw).to_bytes(2, 'little')


def h1_delay_ms(raw: int) -> float:
    """H1: DCP680 host display formatter (peer hypothesis only).

    raw < 100 -> raw * 0.1 ms; raw >= 100 -> (raw - 100) + 10.0 ms = raw - 90 ms.
    """
    raw = validate_raw(raw)
    if raw < 100:
        return round(raw * 0.1, 4)
    return float(raw - 90)


def h2_delay_ms(raw: int) -> float:
    """H2: raw/48000 seconds interpreted as ms (hypothesis only)."""
    raw = validate_raw(raw)
    return raw / 48.0


def r31_record_of(block: bytes) -> bytes:
    if not isinstance(block, (bytes, bytearray)) or len(block) != BLOCK_SIZE:
        raise ValueError(f'Bank04 block must be exactly {BLOCK_SIZE} bytes')
    return bytes(block[R31_OFFSET_BYTES:R31_OFFSET_BYTES + R31_SIZE])


def build_payload_and_block(fresh_block: bytes, raw: int):
    """Build the 8-byte payload and expected post-write block from a fresh read.

    Only r31 bytes 4..5 change.  Returns ``(payload, expected_block, old_record)``.
    """
    fresh_block = bytes(fresh_block)
    old_record = r31_record_of(fresh_block)
    new_record = patch_r31_time(old_record, raw)
    if len(new_record) != R31_SIZE:
        raise ValueError('patched r31 record must be 8 bytes')
    # Defensive invariant: only bytes 4..5 of the record may differ.
    for index, (old_byte, new_byte) in enumerate(zip(old_record, new_record)):
        if index in (4, 5):
            continue
        if old_byte != new_byte:
            raise ValueError(f'payload preservation violated at r31 byte {index}')
    expected_block = (fresh_block[:R31_OFFSET_BYTES] + new_record
                      + fresh_block[R31_OFFSET_BYTES + R31_SIZE:])
    return new_record, expected_block, old_record


def expected_block_after(baseline_block: bytes, previous_raw):
    """Expected live block: baseline, with only r31[4:6] set to previous_raw."""
    baseline_block = bytes(baseline_block)
    if previous_raw is None:
        return baseline_block
    old_record = r31_record_of(baseline_block)
    new_record = patch_r31_time(old_record, previous_raw)
    return (baseline_block[:R31_OFFSET_BYTES] + new_record
            + baseline_block[R31_OFFSET_BYTES + R31_SIZE:])


def byte_diffs(expected: bytes, actual: bytes):
    """Exact byte diff list between two byte strings (length-safe)."""
    diffs = []
    expected = bytes(expected)
    actual = bytes(actual)
    if len(expected) != len(actual):
        diffs.append({'kind': 'length_mismatch', 'expected_len': len(expected),
                      'actual_len': len(actual)})
    for offset, (old, new) in enumerate(zip(expected, actual)):
        if old != new:
            diffs.append({
                'offset': offset,
                'old': f'{old:02x}',
                'new': f'{new:02x}',
                'record': offset // RECORD_SIZE,
                'record_offset': offset % RECORD_SIZE,
            })
    return diffs


# ---------------------------------------------------------------------------
# Backup manifest helpers
# ---------------------------------------------------------------------------
class ToolError(RuntimeError):
    """Base error for tool refusals."""


class VersionMismatchError(ToolError):
    pass


class BackupIntegrityError(ToolError):
    pass


class BaselineMismatchError(ToolError):
    pass


@dataclass(frozen=True)
class Backup:
    directory: Path
    manifest: dict
    block: bytes
    r31_record: bytes

    @property
    def block_index(self) -> int:
        return int(self.manifest['block'])

    @property
    def block_sha256(self) -> str:
        return self.manifest['block_sha256']

    @property
    def r31_sha256(self) -> str:
        return self.manifest['r31_record_sha256']


def verify_version(client) -> bytes:
    """Read A2/09/04 through the client and require MLPH-EV1.03."""
    version = client.read_version()
    if not isinstance(version, (bytes, bytearray)):
        raise VersionMismatchError('read_version returned a non-bytes value')
    version = bytes(version)
    if version != APP_VERSION or version.decode('ascii', 'replace') != APP_VERSION_ASCII:
        raise VersionMismatchError(
            f'unsupported firmware version {version.hex()} '
            f'({version.decode("ascii", "replace")!r}); expected {APP_VERSION_ASCII}')
    return version


def validate_block_index(block) -> int:
    if type(block) is not int or not 0 <= block < BLOCK_COUNT:
        raise ToolError(f'block index must be an integer 0..9, got {block!r}')
    return block


def read_block_checked(client, block: int) -> bytes:
    """Read one complete 296-byte Bank04 block through the SDK client."""
    block = validate_block_index(block)
    data = client.read_block(BANK04_GROUP, block)
    if not isinstance(data, (bytes, bytearray)) or len(data) != BLOCK_SIZE:
        raise ToolError(
            f'block {block} read returned '
            f'{len(data) if isinstance(data, (bytes, bytearray)) else type(data).__name__} '
            f'bytes; expected {BLOCK_SIZE}')
    return bytes(data)


def create_backup(client, block: int, out_dir, *, now_fn=iso_utc_now) -> Backup:
    """Read version, double-read the full block, save binary + JSON manifest."""
    block = validate_block_index(block)
    version = verify_version(client)
    first = read_block_checked(client, block)
    second = read_block_checked(client, block)
    if first != second:
        raise BackupIntegrityError(
            f'full-block readback mismatch during backup ({len(byte_diffs(first, second))} '
            'byte diffs); backup aborted')
    r31 = r31_record_of(first)
    out_dir = Path(out_dir)
    if out_dir.exists():
        raise ToolError(f'refusing to overwrite existing backup directory: {out_dir}')
    out_dir.mkdir(parents=True)
    block_name = f'block-04-b{block:02d}.bin'
    r31_name = f'r31-0x1F-b{block:02d}.bin'
    (out_dir / block_name).write_bytes(first)
    (out_dir / r31_name).write_bytes(r31)
    manifest = {
        'schema': SCHEMA_BACKUP,
        'tool_version': TOOL_VERSION,
        'created_utc': now_fn(),
        'firmware_version_ascii': version.decode('ascii'),
        'firmware_version_hex': version.hex(),
        'firmware_version_verified': True,
        'block': block,
        'group': BANK04_GROUP,
        'record': '0x1F',
        'record_index': R31_RECORD_INDEX,
        'r31_offset': R31_OFFSET_BYTES,
        'r31_offset_hex': f'0x{R31_OFFSET_BYTES:X}',
        'block_size': BLOCK_SIZE,
        'r31_record_size': R31_SIZE,
        'block_bin': block_name,
        'r31_bin': r31_name,
        'block_sha256': sha256_bytes(first),
        'r31_record_hex': r31.hex(),
        'r31_record_sha256': sha256_bytes(r31),
        'r31_time_raw_original': int.from_bytes(r31[4:6], 'little'),
        'r31_time_raw_original_hex': r31[4:6].hex(),
        'readback_reads': 2,
        'readback_verified': True,
        'candidate_status': CANDIDATE_STATUS,
        'candidate_note': CANDIDATE_NOTE,
    }
    (out_dir / 'manifest.json').write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    return Backup(out_dir, manifest, first, r31)


def load_backup(directory) -> Backup:
    """Load a backup directory and verify all manifest invariants."""
    directory = Path(directory)
    manifest_path = directory / 'manifest.json'
    if not manifest_path.is_file():
        raise BackupIntegrityError(f'backup manifest missing: {manifest_path}')
    try:
        manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    except (OSError, ValueError) as exc:
        raise BackupIntegrityError(f'backup manifest unreadable: {exc}') from exc
    if not isinstance(manifest, dict) or manifest.get('schema') != SCHEMA_BACKUP:
        raise BackupIntegrityError('backup manifest schema mismatch')
    if manifest.get('firmware_version_ascii') != APP_VERSION_ASCII:
        raise BackupIntegrityError(
            f'backup firmware version {manifest.get("firmware_version_ascii")!r} '
            f'is not {APP_VERSION_ASCII}')
    block = validate_block_index(manifest.get('block'))
    block_path = directory / str(manifest.get('block_bin', ''))
    r31_path = directory / str(manifest.get('r31_bin', ''))
    if not block_path.is_file() or not r31_path.is_file():
        raise BackupIntegrityError('backup binary files are missing')
    block_bytes = block_path.read_bytes()
    r31_bytes = r31_path.read_bytes()
    if len(block_bytes) != BLOCK_SIZE:
        raise BackupIntegrityError(f'backup block must be {BLOCK_SIZE} bytes')
    if len(r31_bytes) != R31_SIZE:
        raise BackupIntegrityError('backup r31 record must be 8 bytes')
    if sha256_bytes(block_bytes) != manifest.get('block_sha256'):
        raise BackupIntegrityError('backup block SHA-256 mismatch')
    if sha256_bytes(r31_bytes) != manifest.get('r31_record_sha256'):
        raise BackupIntegrityError('backup r31 SHA-256 mismatch')
    if r31_bytes != r31_record_of(block_bytes):
        raise BackupIntegrityError('backup r31 record does not match block bytes at 0xF8')
    if r31_bytes.hex() != manifest.get('r31_record_hex'):
        raise BackupIntegrityError('backup r31 hex does not match manifest')
    return Backup(directory, manifest, block_bytes, r31_bytes)


# ---------------------------------------------------------------------------
# Approval prompt (no non-interactive bypass anywhere)
# ---------------------------------------------------------------------------
def confirmation_phrase(plan: dict) -> str:
    if plan.get('action') == 'restore':
        return (f"CONFIRM RESTORE block={plan['block']} record=0x1F "
                f"r31={plan['new_r31_hex']}")
    return (f"CONFIRM WRITE block={plan['block']} record=0x1F "
            f"raw={plan['raw_value']}")


def format_approval_prompt(plan: dict) -> str:
    phrase = confirmation_phrase(plan)
    lines = [
        '--- OPERATOR APPROVAL REQUIRED (per-write, no bypass) ---',
        f"Action: {plan.get('action', 'write')}",
        f"Block: {plan['block']}   Record: 0x1F (r31, offset 0xF8..0xFF)",
        f"Old r31 bytes: {plan['old_r31_hex']}",
        f"New r31 bytes: {plan['new_r31_hex']}",
        f"Exact payload (8 bytes): {plan['payload_hex']}",
    ]
    if plan.get('action') == 'restore':
        lines.append(f"Restore original r31[4:6] raw: {plan.get('original_raw_value')}")
    else:
        lines.append(f"Raw value: {plan['raw_value']} (r31[4:6] LE bytes: {plan['raw_le_hex']})")
    lines.append(f"Changed block offsets: {plan.get('changed_offsets')}")
    lines.append('persisted_verified: False (EEPROM flush is asynchronous)')
    lines.append(f'Type exactly: {phrase}')
    return '\n'.join(lines) + '\n'


def prompt_for_approval(plan: dict, *, input_fn=input, out=sys.stdout) -> bool:
    """Print the plan and require the exact typed confirmation phrase.

    The real interactive prompt refuses a non-TTY stdin so a piped stream
    cannot act as a non-interactive bypass.  ``input_fn`` injection is used by
    the offline tests only.
    """
    out.write(format_approval_prompt(plan))
    out.flush()
    if input_fn is input and not getattr(sys.stdin, 'isatty', lambda: False)():
        out.write('Non-interactive stdin refused: the operator must type the exact phrase; '
                  'nothing sent.\n')
        return False
    try:
        typed = input_fn('> ')
    except EOFError:
        out.write('No confirmation input (EOF): write NOT approved; nothing sent.\n')
        return False
    if not isinstance(typed, str) or typed != confirmation_phrase(plan):
        out.write('Confirmation phrase mismatch: write NOT approved; nothing sent.\n')
        return False
    return True


# ---------------------------------------------------------------------------
# Write / restore engine (driven through zac009.client.Client directly)
# ---------------------------------------------------------------------------
def _plan_common(block, raw_value, old_record, new_record, before_block, after_block,
                 action='write'):
    return {
        'action': action,
        'block': block,
        'record': '0x1F',
        'record_index': R31_RECORD_INDEX,
        'r31_offset': R31_OFFSET_BYTES,
        'raw_value': raw_value,
        'raw_le_hex': new_record[4:6].hex(),
        'old_r31_hex': old_record.hex(),
        'new_r31_hex': new_record.hex(),
        'payload_hex': new_record.hex(),
        'old_payload_hex': old_record.hex(),
        'changed_offsets': [R31_OFFSET_BYTES + i for i in range(R31_SIZE)
                            if old_record[i] != new_record[i]],
        'block_sha256_before': sha256_bytes(before_block),
        'expected_block_sha256_after': sha256_bytes(after_block),
        'expected_block_hex': after_block.hex(),
        'persisted_verified': PERSISTED_VERIFIED,
        'persistence_note': PERSISTENCE_NOTE,
    }


def _refuse_baseline(expected_block: bytes, fresh_block: bytes, block: int, stage: str):
    diffs = byte_diffs(expected_block, fresh_block)
    return {
        'status': 'REFUSED_BASELINE_MISMATCH',
        'stage': stage,
        'block': block,
        'sent': False,
        'written': False,
        'write_attempted': False,
        'writes_sent': 0,
        'stop': True,
        'diff_count': len(diffs),
        'diffs': diffs,
        'persisted_verified': PERSISTED_VERIFIED,
    }


def perform_write(client, *, block: int, raw: int, expected_block: bytes,
                  execute: bool = False, approve=None, action='write'):
    """Plan (default) or execute one approved r31[4:6] write.

    ``expected_block`` is the full 296-byte block the live state must match.
    A fresh whole-block read is always taken before planning.  Real writes
    require ``execute=True`` AND ``approve(plan) is True``.  Never retries and
    never rolls back automatically.
    """
    validate_raw(raw)
    block = validate_block_index(block)
    verify_version(client)
    fresh = read_block_checked(client, block)
    if fresh != bytes(expected_block):
        return _refuse_baseline(  # fresh read vs expected state
            bytes(expected_block), fresh, block, 'pre_write')

    payload, after_block, old_record = build_payload_and_block(fresh, raw)
    plan = _plan_common(block, raw, old_record, payload, fresh, after_block,
                        action=('write' if action == 'write' else action))
    result = dict(plan)
    result.update({
        'dry_run': not execute,
        'written': False,
        'write_attempted': False,
        'writes_sent': 0,
        'stop': False,
        'ack': None,
        'readback_r31_hex': None,
        'readback_block_sha256': None,
        'readback_verified': False,
        'persisted_verified': PERSISTED_VERIFIED,
        'restoration_status': 'NOT_RESTORED_DRY_RUN' if not execute else 'PENDING',
        'status': 'dry_run',
    })
    if not execute:
        result['confirmation_phrase'] = confirmation_phrase(plan)
        return result

    if approve is None:
        raise ToolError('execute=True requires an explicit per-write approval callable; '
                        'no write was sent')
    approved = approve(plan)
    if approved is not True:
        result.update({
            'status': 'not_approved',
            'stop': True,
            'written': False,
            'write_attempted': False,
            'writes_sent': 0,
            'restoration_status': 'NOT_RESTORED',
        })
        return result

    # Exact wire write: A1/04/<block>/0x1F, slot 0, N=8, 8-byte payload.
    result['write_attempted'] = True
    try:
        ack = client.write_record(BANK04_GROUP, block, R31_RECORD_INDEX, payload,
                                  experimental=True)
    except Exception as exc:  # no retry; outcome may be unknown
        result.update({
            'status': 'write_failed',
            'stop': True,
            'error_type': type(exc).__name__,
            'error': str(exc),
            'writes_sent': 1,
            'restoration_status': 'RESTORE_REQUIRED_OR_INSPECT',
        })
        return result
    result['writes_sent'] = 1
    result['ack'] = ack

    # Full 296-byte readback verification (single read, no retry).
    try:
        readback = read_block_checked(client, block)
    except Exception as exc:
        result.update({
            'status': 'readback_failed',
            'stop': True,
            'error_type': type(exc).__name__,
            'error': str(exc),
            'restoration_status': 'RESTORE_REQUIRED',
        })
        return result

    result['readback_block_sha256'] = sha256_bytes(readback)
    result['readback_r31_hex'] = r31_record_of(readback).hex()
    diffs = byte_diffs(after_block, readback)
    if diffs:
        result.update({
            'status': 'READBACK_MISMATCH',
            'stop': True,
            'written': False,
            'readback_verified': False,
            'diff_count': len(diffs),
            'diffs': diffs,
            'restoration_status': 'RESTORE_REQUIRED',
            'required_action': ('STOP. No automatic retry or rollback was attempted. '
                                'Keep artifacts and run the explicit restore command.'),
        })
        return result

    result.update({
        'status': 'verified',
        'written': True,
        'readback_verified': True,
        'diff_count': 0,
        'diffs': [],
        'restoration_status': 'NOT_RESTORED',
        'persisted_verified': PERSISTED_VERIFIED,
    })
    return result


def run_sequence(client, backup: Backup, *, raws=TEST_RAWS, execute: bool = False,
                 approve=None, run_dir=None, now_fn=iso_utc_now):
    """Run the ordered raw-value sequence, stopping on any non-success.

    Returns a dict with ``results``, ``status``, ``stopped`` and ``stop_reason``.
    Dry-run (default) plans every raw against the unchanged baseline; real
    writes advance the expected state only after a fully verified readback.
    """
    raws = tuple(validate_raw(int(raw)) for raw in raws)
    if not raws:
        raise ToolError('at least one raw value is required')
    if execute and approve is None:
        raise ToolError('execute=True requires an explicit per-write approval callable; '
                        'no write was sent')
    block = backup.block_index
    baseline_block = bytes(backup.block)
    last_raw = None
    results = []
    stopped = False
    stop_reason = None
    run_dir_path = None
    if run_dir is not None:
        run_dir_path = Path(run_dir)
        run_dir_path.mkdir(parents=True, exist_ok=True)

    for index, raw in enumerate(raws):
        expected = expected_block_after(baseline_block, last_raw)
        try:
            result = perform_write(
                client, block=block, raw=raw, expected_block=expected,
                execute=execute, approve=approve)
        except ToolError as exc:
            result = {
                'status': 'REFUSED_BASELINE_MISMATCH' if isinstance(exc, BaselineMismatchError)
                          else 'tool_error',
                'raw_value': raw, 'block': block, 'sent': False, 'written': False,
                'writes_sent': 0, 'stop': True, 'error': str(exc),
            }
        result['step'] = index + 1
        result['timestamp_utc'] = now_fn()
        results.append(result)
        if run_dir_path is not None:
            (run_dir_path / f'step-{index + 1:02d}.json').write_text(
                json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
        status = result.get('status')
        if status == 'verified':
            last_raw = raw
            continue
        if status == 'dry_run':
            continue
        if status == 'not_approved':
            stopped = True
            stop_reason = f'operator did not approve write for raw={raw}'
            break
        if status == 'READBACK_MISMATCH':
            stopped = True
            stop_reason = (f'readback mismatch after writing raw={raw}; STOP; '
                           'no retry/rollback; run explicit restore')
            break
        stopped = True
        stop_reason = (f'step {index + 1} status={status}'
                       + (f" ({result.get('error')})" if result.get('error') else ''))
        break

    restoration_required = any(
        'RESTORE_REQUIRED' in str(item.get('restoration_status', '')) for item in results)
    summary = {
        'schema': SCHEMA_RUN,
        'tool_version': TOOL_VERSION,
        'created_utc': now_fn(),
        'block': block,
        'baseline_block_sha256': backup.block_sha256,
        'baseline_r31_hex': backup.r31_record.hex(),
        'execute': bool(execute),
        'raws': list(raws),
        'status': 'stopped' if stopped else ('executed' if execute else 'dry_run'),
        'stopped': stopped,
        'stop_reason': stop_reason,
        'writes_sent': sum(int(r.get('writes_sent', 0)) for r in results),
        'verified_writes': sum(1 for r in results if r.get('status') == 'verified'),
        'restoration_status': 'RESTORE_REQUIRED' if restoration_required else 'NOT_RESTORED',
        'restore_command': (f'python3 time_alignment_phase2.py restore --backup '
                            f'{backup.directory}'),
        'restoration_note': ('No automatic restore/rollback was performed; the operator must '
                             'run the explicit restore command after the sequence.'),
        'candidate_status': CANDIDATE_STATUS,
        'persisted_verified': PERSISTED_VERIFIED,
        'persistence_note': PERSISTENCE_NOTE,
        'results': results,
    }
    if run_dir_path is not None:
        (run_dir_path / 'sequence.json').write_text(
            json.dumps(summary, indent=2, sort_keys=True) + '\n', encoding='utf-8')
        with (run_dir_path / 'writes.jsonl').open('w', encoding='utf-8') as handle:
            for result in results:
                handle.write(json.dumps(result, sort_keys=True) + '\n')
    return summary


def restore_backup(client, backup: Backup, *, execute: bool = False, approve=None):
    """Explicit restoration: write the saved original 8-byte r31 record back.

    Dry-run by default; a real restore needs ``execute=True`` and an explicit
    approval callable returning True.  Verifies the complete 296-byte block
    equals the original backup afterwards.
    """
    block = backup.block_index
    verify_version(client)
    baseline_block = bytes(backup.block)
    target_r31 = bytes(backup.r31_record)
    fresh = read_block_checked(client, block)

    # Only r31[4:6] may differ from the baseline; any other change is unexpected.
    diffs = byte_diffs(baseline_block, fresh)
    unexpected = [d for d in diffs
                  if d.get('kind') == 'length_mismatch'
                  or d.get('offset') not in R31_TIME_ABS_OFFSETS]
    if unexpected:
        result = _refuse_baseline(baseline_block, fresh, block, 'restore_precheck')
        result.update({
            'status': 'REFUSED_UNEXPECTED_STATE',
            'unexpected_diff_count': len(unexpected),
            'unexpected_diffs': unexpected,
            'required_action': ('STOP. Block differs from the backup outside r31[4:6]; '
                                'do not write blindly; inspect offline.'),
        })
        return result

    if fresh == baseline_block:
        return {
            'action': 'restore',
            'status': 'already_restored',
            'block': block,
            'record': '0x1F',
            'written': False,
            'write_attempted': False,
            'writes_sent': 0,
            'stop': False,
            'diff_count': 0,
            'block_sha256': backup.block_sha256,
            'restoration_status': 'ALREADY_EQUALS_BACKUP',
            'persisted_verified': PERSISTED_VERIFIED,
        }

    old_record = r31_record_of(fresh)
    new_record = target_r31
    after_block = (fresh[:R31_OFFSET_BYTES] + new_record
                   + fresh[R31_OFFSET_BYTES + R31_SIZE:])
    plan = _plan_common(block, int.from_bytes(target_r31[4:6], 'little'),
                        old_record, new_record, fresh, after_block, action='restore')
    plan['original_raw_value'] = int.from_bytes(target_r31[4:6], 'little')
    result = dict(plan)
    result.update({
        'dry_run': not execute,
        'written': False,
        'write_attempted': False,
        'writes_sent': 0,
        'stop': False,
        'ack': None,
        'readback_r31_hex': None,
        'readback_block_sha256': None,
        'readback_verified': False,
        'persisted_verified': PERSISTED_VERIFIED,
        'restoration_status': 'DRY_RUN' if not execute else 'PENDING',
        'status': 'dry_run' if not execute else 'pending',
    })
    if not execute:
        result['confirmation_phrase'] = confirmation_phrase(plan)
        return result
    if approve is None:
        raise ToolError('execute=True requires an explicit per-restore approval callable; '
                        'no write was sent')
    if approve(plan) is not True:
        result.update({
            'status': 'not_approved',
            'restoration_status': 'NOT_APPROVED',
            'stop': True,
            'written': False,
            'write_attempted': False,
            'writes_sent': 0,
        })
        return result

    result['write_attempted'] = True
    try:
        ack = client.write_record(BANK04_GROUP, block, R31_RECORD_INDEX, new_record,
                                  experimental=True)
    except Exception as exc:
        result.update({
            'status': 'restore_write_failed',
            'restoration_status': 'FAILED',
            'stop': True,
            'error_type': type(exc).__name__,
            'error': str(exc),
            'writes_sent': 1,
        })
        return result
    result['writes_sent'] = 1
    result['ack'] = ack
    try:
        readback = read_block_checked(client, block)
    except Exception as exc:
        result.update({
            'status': 'restore_readback_failed',
            'restoration_status': 'FAILED',
            'stop': True,
            'error_type': type(exc).__name__,
            'error': str(exc),
        })
        return result

    result['readback_block_sha256'] = sha256_bytes(readback)
    result['readback_r31_hex'] = r31_record_of(readback).hex()
    diffs_after = byte_diffs(baseline_block, readback)
    result['diff_count'] = len(diffs_after)
    result['diffs'] = diffs_after
    if diffs_after:
        result.update({
            'status': 'RESTORE_READBACK_MISMATCH',
            'restoration_status': 'FAILED',
            'stop': True,
            'written': False,
            'readback_verified': False,
            'required_action': ('STOP. Restore readback does not equal the original backup; '
                                'no retry attempted; inspect offline.'),
        })
        return result
    result.update({
        'status': 'restored_verified',
        'restoration_status': 'RESTORED_VERIFIED',
        'written': True,
        'readback_verified': True,
        'diff_count': 0,
        'diffs': [],
        'readback_block_equals_backup': True,
        'persisted_verified': PERSISTED_VERIFIED,
    })
    return result


# ---------------------------------------------------------------------------
# WAV + worksheet generators (prepare)
# ---------------------------------------------------------------------------
def generate_wav_bytes() -> bytes:
    """Deterministically synthesize the 500 ms burst-interval test WAV."""
    sr = WAV_SAMPLE_RATE
    period = int(sr * WAV_INTERVAL_MS // 1000)
    burst_len = int(sr * WAV_BURST_MS // 1000)
    lead_in = int(sr * WAV_LEAD_IN_MS // 1000)
    tail = int(sr * WAV_TAIL_MS // 1000)
    fade = int(sr * WAV_FADE_MS // 1000)
    total = lead_in + (WAV_BURST_COUNT - 1) * period + burst_len + tail
    amplitude = int(round(WAV_AMPLITUDE_FS * 32767))
    pcm = bytearray(total * 2)
    for burst_index in range(WAV_BURST_COUNT):
        start = lead_in + burst_index * period
        for i in range(burst_len):
            env = 1.0
            if fade > 0 and i < fade:
                env = 0.5 * (1.0 - math.cos(math.pi * i / fade))
            elif fade > 0 and i >= burst_len - fade:
                env = 0.5 * (1.0 - math.cos(math.pi * (burst_len - 1 - i) / fade))
            value = int(round(amplitude * env * math.sin(2.0 * math.pi * WAV_TONE_HZ * i / sr)))
            struct.pack_into('<h', pcm, (start + i) * 2, value)
    data_size = len(pcm)
    header = struct.pack(
        '<4sI4s4sIHHIIHH4sI',
        b'RIFF', 36 + data_size, b'WAVE',
        b'fmt ', 16, 1, WAV_CHANNELS, sr, sr * WAV_CHANNELS * WAV_SAMPLE_WIDTH_BYTES,
        WAV_CHANNELS * WAV_SAMPLE_WIDTH_BYTES, 16,
        b'data', data_size)
    return header + bytes(pcm)


def write_wav(path) -> dict:
    path = Path(path)
    data = generate_wav_bytes()
    path.parent.mkdir(parents=True, exist_ok=True)
    changed = (not path.is_file()) or path.read_bytes() != data
    if changed:
        path.write_bytes(data)
    return {
        'path': str(path),
        'bytes': len(data),
        'sha256': sha256_bytes(data),
        'changed': changed,
        'spec': dict(WAV_SPEC),
    }


def worksheet_rows():
    """Deterministic worksheet rows (six raw values + baseline/restore rows)."""
    def row(step, row_type, raw_text, payload_text, h1, h2, notes):
        return {
            'step': step,
            'row_type': row_type,
            'raw_value': raw_text,
            'payload_bytes_r31': payload_text,
            'predicted_h1_ms': h1,
            'predicted_h2_ms': h2,
            'predicted_h3_ms': PREDICTION_H3_DEFAULT,
            'baseline_channel_delay_ms': '',
            'measured_relative_delay_ms': '',
            'baseline_corrected_delay_ms': '',
            'readback_verification': 'PENDING (NOT EXECUTED)',
            'restoration_status': 'PENDING (NOT EXECUTED)',
            'notes': notes,
            'baseline_corrected_formula': BASELINE_CORRECTED_FORMULA,
            'measurement_instruction': MEASUREMENT_INSTRUCTION,
        }

    rows = []
    rows.append(row(
        '1', 'baseline_pre', 'ORIGINAL_BACKUP_RAW', 'from_backup_manifest (8 bytes)', '', '',
        'Measure the reference-vs-test relative delay BEFORE any write; fill baseline_channel_delay_ms. '
        'Raw value comes from backup manifest r31_time_raw_original.'))
    for offset, raw in enumerate(TEST_RAWS):
        le = raw_le_bytes(raw).hex(' ')
        payload_text = f'r31[0:4] + {le} + r31[6:8] (from fresh read / backup manifest)'
        notes = ('Approved write only; tool records exact payload, ACK and full-block readback in '
                 'step JSON. H3 = FIT_REQUIRED until measured. NOT EXECUTED.')
        if raw == TEST_RAWS[0]:
            notes += ' raw=0 baseline-in-sequence measurement.'
        rows.append(row(str(offset + 2), 'test', str(raw), payload_text,
                        f'{h1_delay_ms(raw):.4f}', f'{h2_delay_ms(raw):.4f}', notes))
    rows.append(row(
        '8', 'restore', 'ORIGINAL_BACKUP_RAW', 'original r31 8-byte record from backup manifest',
        '', '',
        'Explicit restore command only (never automatic): re-write the saved original r31 record, '
        'verify complete block equals backup, then re-measure the post-restore baseline.'))
    rows.append(row(
        '9', 'baseline_post', 'ORIGINAL_BACKUP_RAW', 'no write (readback verification only)',
        '', '',
        'Re-measure reference-vs-test relative delay AFTER restore; must match baseline_pre; '
        'record restoration_status = RESTORED_VERIFIED from restore output.'))
    return rows


def write_worksheet(path) -> dict:
    path = Path(path)
    rows = worksheet_rows()
    buffer = io.StringIO()
    writer = csv.DictWriter(buffer, fieldnames=WORKSHEET_FIELDS, lineterminator='\n')
    writer.writeheader()
    for item in rows:
        writer.writerow(item)
    data = buffer.getvalue().encode('utf-8')
    path.parent.mkdir(parents=True, exist_ok=True)
    changed = (not path.is_file()) or path.read_bytes() != data
    if changed:
        path.write_bytes(data)
    return {'path': str(path), 'rows': len(rows), 'sha256': sha256_bytes(data),
            'changed': changed}


# ---------------------------------------------------------------------------
# Measurement analysis helper (fits linear/other models, residuals vs H1/H2)
# ---------------------------------------------------------------------------
def _solve_linear_system(matrix, rhs):
    n = len(rhs)
    a = [list(map(float, row)) + [float(rhs[i])] for i, row in enumerate(matrix)]
    for col in range(n):
        pivot = max(range(col, n), key=lambda r: abs(a[r][col]))
        if abs(a[pivot][col]) < 1e-12:
            raise ValueError('singular normal-equation matrix; need distinct raw values')
        if pivot != col:
            a[col], a[pivot] = a[pivot], a[col]
        div = a[col][col]
        a[col] = [value / div for value in a[col]]
        for r in range(n):
            if r != col and a[r][col] != 0.0:
                factor = a[r][col]
                a[r] = [a[r][k] - factor * a[col][k] for k in range(n + 1)]
    return [a[i][n] for i in range(n)]


def polyfit(xs, ys, degree):
    """Least-squares polynomial fit; returns coefficients lowest-degree first."""
    if len(xs) != len(ys):
        raise ValueError('xs and ys must have the same length')
    if len(xs) < degree + 1:
        raise ValueError(f'need at least {degree + 1} points for degree-{degree} fit')
    size = degree + 1
    matrix = [[sum(x ** (i + j) for x in xs) for j in range(size)] for i in range(size)]
    rhs = [sum(y * (x ** i) for x, y in zip(xs, ys)) for i in range(size)]
    coeffs = _solve_linear_system(matrix, rhs)
    return [round(c, 12) for c in coeffs]


def _fit_stats(xs, ys, predictor):
    predictions = [predictor(x) for x in xs]
    residuals = [y - p for y, p in zip(ys, predictions)]
    rmse = math.sqrt(sum(r * r for r in residuals) / len(residuals))
    max_abs = max(abs(r) for r in residuals)
    return {
        'predictions_ms': [round(p, 9) for p in predictions],
        'residuals_ms': [round(r, 9) for r in residuals],
        'rmse_ms': round(rmse, 9),
        'max_abs_residual_ms': round(max_abs, 9),
    }


def polynomial_stats(xs, ys, degree):
    coeffs = polyfit(xs, ys, degree)
    if degree == 1:
        a0, a1 = coeffs
        predictor = lambda x: a0 + a1 * x  # noqa: E731
    else:
        predictor = lambda x: sum(c * (x ** i) for i, c in enumerate(coeffs))  # noqa: E731
    stats = _fit_stats(xs, ys, predictor)
    return {
        'model': f'polynomial_degree_{degree}',
        'coefficients_low_to_high': coeffs,
        'slope_ms_per_raw': coeffs[1] if degree >= 1 else None,
        'intercept_ms': coeffs[0],
        **stats,
    }


def analyze_measurements(points):
    """Fit models to measured (raw, delay_ms) points and report residual vs H1/H2.

    ``points`` is a list of dicts with numeric ``raw_value`` and ``measured_ms``.
    Baseline correction: when both ``measured_relative_delay_ms`` and
    ``baseline_channel_delay_ms`` are present the corrected value
    ``measured - baseline`` is used; otherwise ``measured_ms`` is used as-is.
    """
    cleaned = []
    for point in points:
        raw = int(point['raw_value'])
        validate_raw(raw)
        measured = float(point['measured_ms'])
        if not math.isfinite(measured):
            raise ValueError('measured delay must be finite')
        cleaned.append({'raw_value': raw, 'measured_ms': measured,
                        'baseline_corrected_ms': point.get('baseline_corrected_ms', measured)})
    if not cleaned:
        raise ValueError('no measured points to analyze')
    cleaned.sort(key=lambda item: item['raw_value'])
    xs = [item['raw_value'] for item in cleaned]
    ys = [item['baseline_corrected_ms'] for item in cleaned]

    h1 = _fit_stats(xs, ys, h1_delay_ms)
    h2 = _fit_stats(xs, ys, h2_delay_ms)
    result = {
        'n_points': len(cleaned),
        'points': cleaned,
        'h1': {
            'model': 'DCP680 display formatter: raw<100 -> raw*0.1 ms; raw>=100 -> raw-90 ms',
            'status': 'HYPOTHESIS (host formatter only; not asserted equal to DSP unit)',
            **h1,
        },
        'h2': {
            'model': 'raw / 48000 seconds expressed in ms (raw / 48)',
            'status': 'HYPOTHESIS',
            **h2,
        },
        'h3': {
            'model': 'other linear/nonlinear encoding',
            'status': 'FIT_REQUIRED',
        },
        'note': ('Residuals are measured_ms - prediction_ms. H1/H2 are host-side '
                 'hypotheses; do not assert host unit equals DSP unit. Evaluate the '
                 'measured relative delay, not the predicted value.'),
    }
    if len(cleaned) >= 2:
        result['linear_fit'] = polynomial_stats(xs, ys, 1)
    if len(cleaned) >= 3:
        try:
            result['quadratic_fit'] = polynomial_stats(xs, ys, 2)
        except ValueError as exc:
            result['quadratic_fit'] = {'model': 'polynomial_degree_2', 'error': str(exc)}

    candidates = {}
    for name in ('h1', 'h2', 'linear_fit', 'quadratic_fit'):
        if name in result and 'rmse_ms' in result[name]:
            candidates[name] = result[name]['rmse_ms']
    if candidates:
        result['best_by_rmse'] = min(candidates, key=lambda key: candidates[key])
    return result


def parse_worksheet_measurements(path):
    """Read measured rows from a filled worksheet CSV."""
    points = []
    skipped = []
    with Path(path).open(newline='', encoding='utf-8') as handle:
        reader = csv.DictReader(handle)
        if reader.fieldnames is None:
            raise ValueError('worksheet CSV has no header row')
        for line_no, row in enumerate(reader, start=2):
            raw_text = (row.get('raw_value') or '').strip()
            measured_text = (row.get('measured_relative_delay_ms') or '').strip()
            if not raw_text or not measured_text:
                skipped.append({'line': line_no, 'reason': 'missing raw_value or measured value'})
                continue
            try:
                raw = int(raw_text, 10)
                measured = float(measured_text)
            except ValueError:
                skipped.append({'line': line_no, 'reason': 'non-numeric raw_value or measured value'})
                continue
            baseline_text = (row.get('baseline_channel_delay_ms') or '').strip()
            baseline = None
            if baseline_text:
                try:
                    baseline = float(baseline_text)
                except ValueError:
                    baseline = None
            corrected = measured - baseline if baseline is not None else measured
            points.append({
                'raw_value': raw,
                'measured_ms': corrected,
                'measured_relative_delay_ms': measured,
                'baseline_channel_delay_ms': baseline,
                'baseline_corrected_ms': corrected,
                'row_type': row.get('row_type', ''),
            })
    if not points:
        raise ValueError('no measured rows with numeric raw_value and measured value')
    return points, skipped


# ---------------------------------------------------------------------------
# Live/mock client opening (never called by prepare/analyze or offline tests)
# ---------------------------------------------------------------------------
def open_client(*, serial=None, address=1, timeout=1.0, mock_bank04=None):
    """Return ``(client, resource)``; ``resource`` has ``close()``.

    Live path uses the SDK ``ZAC009.connect`` (dynamic hidraw discovery via
    serial, no hardcoded device path) and extracts its ``Client``.
    ``mock_bank04`` builds an in-memory MockDsp/MockTransport and wraps it in
    the same ``zac009.client.Client`` (no hardware access).
    """
    if mock_bank04 is not None:
        from zac009_sdk.mock_dsp import MockDsp, MockTransport
        data = Path(mock_bank04).read_bytes()
        if len(data) != BLOCK_COUNT * BLOCK_SIZE:
            raise ToolError(f'mock bank04 must be {BLOCK_COUNT * BLOCK_SIZE} bytes')
        device = MockDsp(bank04=data)
        transport = MockTransport(device, address=address, timeout=timeout)
        client = Client(transport, address=address, timeout=timeout)
        return client, transport

    dsp = ZAC009.connect(serial=serial, address=address, timeout=timeout)
    transport = dsp.transport
    client = getattr(transport, 'client', None)
    if client is None:
        dsp.close()
        raise ToolError('ZAC009 transport does not expose a Client')
    return client, dsp


def _parse_raws(text):
    if text is None:
        return TEST_RAWS
    items = []
    for part in str(text).split(','):
        part = part.strip()
        if not part:
            continue
        try:
            value = int(part, 10)
        except ValueError as exc:
            raise ToolError(f'invalid raw value: {part!r}') from exc
        items.append(validate_raw(value))
    if not items:
        raise ToolError('no raw values given')
    return tuple(items)


def _default_worksheet_path():
    return ROOT / 'python-zac009' / 'docs' / 'time-alignment-measurement-worksheet.csv'


def _default_wav_path():
    return (ROOT / 'python-zac009' / 'docs' / 'examples' / 'time-alignment'
            / 'ta_bursts_500ms.wav')


def build_parser():
    parser = argparse.ArgumentParser(
        description='ZAC-009 Time Alignment Phase 2 preparation tool (dry-run default; '
                    'r31[4:6] is HYPOTHESIS/UNKNOWN, NOT EXECUTED until operator approval).')
    sub = parser.add_subparsers(dest='command', required=True)

    prepare = sub.add_parser('prepare', help='generate test WAV and measurement worksheet (offline)')
    prepare.add_argument('--wav', type=Path, default=_default_wav_path())
    prepare.add_argument('--worksheet', type=Path, default=_default_worksheet_path())

    backup = sub.add_parser('backup', help='read-only backup of r31 + full Bank04 block')
    backup.add_argument('--block', type=int, required=True)
    backup.add_argument('--out', type=Path, required=True)
    backup.add_argument('--serial', default=None)
    backup.add_argument('--address', type=int, default=1)
    backup.add_argument('--timeout', type=float, default=1.0)
    backup.add_argument('--mock-bank04', type=Path, default=None,
                        help='offline in-memory mock state (2960-byte bank-04.bin)')

    write = sub.add_parser('write', help='write r31[4:6] raw candidates (DRY-RUN default)')
    write.add_argument('--backup', type=Path, required=True)
    write.add_argument('--raws', default=','.join(str(r) for r in TEST_RAWS))
    write.add_argument('--execute', action='store_true',
                       help='enable real writes; each write still requires the exact typed phrase')
    write.add_argument('--run-dir', type=Path, default=None)
    write.add_argument('--serial', default=None)
    write.add_argument('--address', type=int, default=1)
    write.add_argument('--timeout', type=float, default=1.0)
    write.add_argument('--mock-bank04', type=Path, default=None)

    restore = sub.add_parser('restore', help='explicitly restore saved original r31 record')
    restore.add_argument('--backup', type=Path, required=True)
    restore.add_argument('--execute', action='store_true',
                         help='enable the real restore write; still requires typed phrase')
    restore.add_argument('--run-dir', type=Path, default=None)
    restore.add_argument('--serial', default=None)
    restore.add_argument('--address', type=int, default=1)
    restore.add_argument('--timeout', type=float, default=1.0)
    restore.add_argument('--mock-bank04', type=Path, default=None)

    analyze = sub.add_parser('analyze', help='fit models and residuals vs H1/H2 (offline)')
    analyze.add_argument('--csv', type=Path, required=True)
    analyze.add_argument('--out', type=Path, default=None)

    return parser


def main(argv=None, *, input_fn=input, out=sys.stdout, client_factory=None,
         now_fn=iso_utc_now):
    parser = build_parser()
    args = parser.parse_args(argv)
    out_writer = lambda *parts: print(*parts, file=out)  # noqa: E731

    if args.command == 'prepare':
        wav_info = write_wav(args.wav)
        ws_info = write_worksheet(args.worksheet)
        out_writer(json.dumps({'command': 'prepare', 'wav': wav_info, 'worksheet': ws_info},
                              indent=2, sort_keys=True))
        return 0

    if args.command == 'analyze':
        points, skipped = parse_worksheet_measurements(args.csv)
        result = analyze_measurements(points)
        result['source_csv'] = str(args.csv)
        result['skipped_rows'] = skipped
        text = json.dumps(result, indent=2, sort_keys=True) + '\n'
        if args.out is not None:
            args.out.parent.mkdir(parents=True, exist_ok=True)
            args.out.write_text(text, encoding='utf-8')
        out.write(text)
        return 0

    # Hardware/mock commands: build client through the injected factory when
    # provided (tests), otherwise through open_client.
    factory = client_factory or (lambda **kw: open_client(**kw))
    client, resource = factory(serial=getattr(args, 'serial', None),
                               address=getattr(args, 'address', 1),
                               timeout=getattr(args, 'timeout', 1.0),
                               mock_bank04=getattr(args, 'mock_bank04', None))
    try:
        if args.command == 'backup':
            backup = create_backup(client, args.block, args.out, now_fn=now_fn)
            out_writer(json.dumps({'command': 'backup', 'manifest': backup.manifest,
                                   'backup_dir': str(backup.directory)},
                                  indent=2, sort_keys=True))
            return 0

        if args.command == 'write':
            backup = load_backup(args.backup)
            verify_version(client)
            live = read_block_checked(client, backup.block_index)
            if live != backup.block:
                diffs = byte_diffs(backup.block, live)
                out_writer(json.dumps({
                    'command': 'write', 'status': 'REFUSED_BASELINE_MISMATCH',
                    'backup_dir': str(args.backup), 'block': backup.block_index,
                    'diff_count': len(diffs), 'diffs': diffs[:20],
                    'written': False, 'writes_sent': 0,
                    'message': 'live block differs from the verified backup; nothing sent',
                }, indent=2, sort_keys=True))
                return 2
            approve = (lambda plan: prompt_for_approval(plan, input_fn=input_fn, out=out))
            summary = run_sequence(
                client, backup, raws=_parse_raws(args.raws), execute=args.execute,
                approve=approve if args.execute else None, run_dir=args.run_dir,
                now_fn=now_fn)
            out_writer(json.dumps({'command': 'write', **summary}, indent=2, sort_keys=True))
            if summary['stopped']:
                return 2
            if args.execute and summary['verified_writes'] != len(summary['raws']):
                return 2
            return 0

        if args.command == 'restore':
            backup = load_backup(args.backup)
            approve = (lambda plan: prompt_for_approval(plan, input_fn=input_fn, out=out))
            result = restore_backup(client, backup, execute=args.execute,
                                    approve=approve if args.execute else None)
            result['timestamp_utc'] = now_fn()
            if args.run_dir is not None:
                args.run_dir.mkdir(parents=True, exist_ok=True)
                (args.run_dir / 'restore.json').write_text(
                    json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
            out_writer(json.dumps({'command': 'restore', **result}, indent=2, sort_keys=True))
            if result.get('status') in ('restored_verified', 'already_restored', 'dry_run'):
                return 0
            return 2

        raise ToolError(f'unknown command: {args.command}')
    except ToolError as exc:
        out_writer(json.dumps({'command': args.command, 'status': 'error',
                               'error_type': type(exc).__name__, 'error': str(exc)},
                              indent=2, sort_keys=True))
        return 1
    finally:
        closer = getattr(resource, 'close', None)
        if callable(closer):
            closer()


if __name__ == '__main__':
    sys.exit(main())
