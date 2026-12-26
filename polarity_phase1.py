#!/usr/bin/env python3
"""ZAC-009 binary-polarity runtime experiment (single candidate, gated).

Scope
-----
Candidate: Bank04 block 2 (operator-targeted as H3), record 0x1F (r31),
payload byte 1 / absolute block offset 0xF9.  DCP680 host static analysis maps
this byte to binary Pol+ (0) / Pol- (1); ZAC-009 runtime semantics remain a
HYPOTHESIS until an oscilloscope measurement confirms inversion.

This tool prepares and, only after fresh per-write approval, performs ONE
single-byte change on block 2:
    r31 0100580200000006 -> 0101580200000006
Nothing else is configurable: no byte selector, no value selector, no scan.
No writes happen without both --execute and the exact TTY-typed phrase.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SDK_DIR = ROOT / 'python-zac009'
if str(SDK_DIR) not in sys.path:
    sys.path.insert(0, str(SDK_DIR))

import time_alignment_phase2 as ta  # noqa: E402
from zac009.frame import Frame, encode_frame  # noqa: E402

BANK04_GROUP = 4
TARGET_BLOCK = 2
R31_RECORD = 0x1F
R31_OFFSET = 0xF8
R31_SIZE = 8
TARGET_BYTE_INDEX = 1
TARGET_ABS_OFFSET = R31_OFFSET + TARGET_BYTE_INDEX  # 0xF9
WRITE_VALUE = 0x01
BASELINE_BLOCK_SHA256 = 'b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f'
BASELINE_R31_HEX = '0100580200000006'
EXPECTED_AFTER_R31_HEX = '0101580200000006'
EXPECTED_AFTER_BLOCK_SHA256 = '3b0499a7edfdb96de9a9848b1a55d7eb181e53be363e3f3a20230ef8516d3a2a'
EXPECTED_AFTER_R31_SHA256 = '2329a92ef875a6e5635676ffcbf16c6e6ece7976c7b95ea35414afa73dce12fa'
PERSISTED_VERIFIED = False


class PolarityToolError(RuntimeError):
    pass


def r31_of(block: bytes) -> bytes:
    return bytes(block[R31_OFFSET:R31_OFFSET + R31_SIZE])


def frame_hex(payload: bytes) -> str:
    request = Frame(0xA1, 1, 0, BANK04_GROUP, TARGET_BLOCK, R31_RECORD,
                    b'\0\0', payload)
    return encode_frame(request).hex(' ')


def load_verified_backup(path: Path):
    backup = ta.load_backup(path)
    if backup.block_index != TARGET_BLOCK:
        raise PolarityToolError(
            f'backup block {backup.block_index} is not target block {TARGET_BLOCK}')
    if backup.block_sha256 != BASELINE_BLOCK_SHA256:
        raise PolarityToolError('backup block SHA does not match verified H3 baseline')
    if backup.r31_record.hex() != BASELINE_R31_HEX:
        raise PolarityToolError('backup r31 does not match verified H3 baseline')
    return backup


def baseline_mismatch(expected: bytes, fresh: bytes, stage: str):
    diffs = ta.byte_diffs(expected, fresh)
    return {
        'status': 'REFUSED_BASELINE_MISMATCH',
        'stage': stage,
        'block': TARGET_BLOCK,
        'sent': False,
        'written': False,
        'write_attempted': False,
        'writes_sent': 0,
        'stop': True,
        'diff_count': len(diffs),
        'diffs': diffs,
        'persisted_verified': PERSISTED_VERIFIED,
    }


def build_write_plan(fresh: bytes, backup):
    if fresh != backup.block:
        return baseline_mismatch(backup.block, fresh, 'pre_write')
    if fresh[TARGET_ABS_OFFSET] != 0:
        return {
            'status': 'REFUSED_UNEXPECTED_VALUE',
            'block': TARGET_BLOCK,
            'offset': TARGET_ABS_OFFSET,
            'observed': f'{fresh[TARGET_ABS_OFFSET]:02x}',
            'writes_sent': 0,
            'write_attempted': False,
            'written': False,
            'stop': True,
            'persisted_verified': PERSISTED_VERIFIED,
        }
    new_record = bytearray(r31_of(fresh))
    new_record[TARGET_BYTE_INDEX] = WRITE_VALUE
    new_record = bytes(new_record)
    after = bytearray(fresh)
    after[TARGET_ABS_OFFSET] = WRITE_VALUE
    after = bytes(after)
    if ta.sha256_bytes(after) != EXPECTED_AFTER_BLOCK_SHA256:
        raise PolarityToolError('internal expected block SHA invariant failed')
    return {
        'status': 'planned',
        'action': 'polarity_write',
        'dry_run': None,
        'block': TARGET_BLOCK,
        'group': BANK04_GROUP,
        'record': '0x1F',
        'record_index': R31_RECORD,
        'target_byte_index': TARGET_BYTE_INDEX,
        'target_abs_offset': TARGET_ABS_OFFSET,
        'target_abs_offset_hex': f'0x{TARGET_ABS_OFFSET:X}',
        'old_block_sha256': ta.sha256_bytes(fresh),
        'old_r31_hex': r31_of(fresh).hex(),
        'new_r31_hex': new_record.hex(),
        'new_r31_sha256': ta.sha256_bytes(new_record),
        'payload_hex': new_record.hex(),
        'frame_hex': frame_hex(new_record),
        'changed_offsets': [TARGET_ABS_OFFSET],
        'expected_block_sha256': ta.sha256_bytes(after),
        'expected_block_bytes': after,
        'persisted_verified': PERSISTED_VERIFIED,
        'confirmation_phrase': (
            'CONFIRM POLARITY WRITE block=2 record=0x1F r31[1]=1'),
        'restore_command': (
            'python3 polarity_phase1.py restore '
            '--backup <verified-backup-dir> --execute'),
        'restore_confirmation_phrase': (
            'CONFIRM POLARITY RESTORE block=2 record=0x1F '
            'r31=0100580200000006'),
    }


def print_approval(plan: dict, out=sys.stdout):
    out.write('--- OPERATOR APPROVAL REQUIRED (single byte, H3 block 2) ---\n')
    out.write(f"Block: {plan['block']}  Record: 0x1F  Byte index: 1  "
              f"Abs offset: 0xF9 (0xFE is NOT part of this experiment)\n")
    out.write(f"Old r31: {plan['old_r31_hex']}\n")
    out.write(f"New r31: {plan['new_r31_hex']}\n")
    out.write(f"Payload: {plan['payload_hex']}\n")
    out.write(f"USB A1 frame: {plan['frame_hex']}\n")
    out.write(f"Changed block offsets: {plan['changed_offsets']}\n")
    out.write(f"Expected block SHA-256: {plan['expected_block_sha256']}\n")
    out.write('persisted_verified: False\n')
    out.write(f"Type exactly: {plan['confirmation_phrase']}\n")
    out.flush()


def approve_plan(plan: dict, *, input_fn=input, out=sys.stdout) -> bool:
    print_approval(plan, out)
    if input_fn is input and not getattr(sys.stdin, 'isatty', lambda: False)():
        out.write('Non-interactive stdin refused; nothing sent.\n')
        return False
    try:
        typed = input_fn('> ')
    except EOFError:
        out.write('No confirmation input (EOF); nothing sent.\n')
        return False
    if typed != plan['confirmation_phrase']:
        out.write('Confirmation phrase mismatch; nothing sent.\n')
        return False
    return True


def execute_write(client, backup, *, execute=False, approve=None):
    ta.verify_version(client)
    fresh = ta.read_block_checked(client, TARGET_BLOCK)
    plan = build_write_plan(fresh, backup)
    if plan['status'] != 'planned':
        return plan
    result = {k: v for k, v in plan.items() if k != 'expected_block_bytes'}
    result.update({
        'dry_run': not execute,
        'writes_sent': 0,
        'write_attempted': False,
        'written': False,
        'readback_verified': False,
        'persisted_verified': PERSISTED_VERIFIED,
        'status': 'dry_run',
    })
    if not execute:
        return result
    if approve is None:
        raise PolarityToolError('execute requires an explicit approval callable')
    if approve(result) is not True:
        result.update({'status': 'not_approved', 'stop': True})
        return result

    result['write_attempted'] = True
    try:
        ack = client.write_record(BANK04_GROUP, TARGET_BLOCK, R31_RECORD,
                                  bytes.fromhex(plan['payload_hex']),
                                  experimental=True)
    except Exception as exc:
        result.update({
            'status': 'write_failed',
            'stop': True,
            'writes_sent': 1,
            'error_type': type(exc).__name__,
            'error': str(exc),
            'restoration_status': 'RESTORE_REQUIRED_OR_INSPECT',
            'persisted_verified': PERSISTED_VERIFIED,
        })
        return result
    result['writes_sent'] = 1
    result['ack'] = ack

    try:
        readback = ta.read_block_checked(client, TARGET_BLOCK)
    except Exception as exc:
        result.update({
            'status': 'readback_failed',
            'stop': True,
            'error_type': type(exc).__name__,
            'error': str(exc),
            'restoration_status': 'RESTORE_REQUIRED',
            'persisted_verified': PERSISTED_VERIFIED,
        })
        return result

    result['readback_block_sha256'] = ta.sha256_bytes(readback)
    result['readback_r31_hex'] = r31_of(readback).hex()
    if readback != plan['expected_block_bytes']:
        result.update({
            'status': 'READBACK_MISMATCH',
            'stop': True,
            'diff_count': len(ta.byte_diffs(plan['expected_block_bytes'], readback)),
            'diffs': ta.byte_diffs(plan['expected_block_bytes'], readback),
            'restoration_status': 'RESTORE_REQUIRED',
            'persisted_verified': PERSISTED_VERIFIED,
        })
        return result
    result.update({
        'status': 'verified',
        'written': True,
        'readback_verified': True,
        'persisted_verified': PERSISTED_VERIFIED,
    })
    return result


def build_restore_plan(fresh: bytes, backup):
    if fresh == backup.block:
        return {
            'status': 'ALREADY_ORIGINAL',
            'block': TARGET_BLOCK,
            'block_sha256': ta.sha256_bytes(fresh),
            'r31_hex': r31_of(fresh).hex(),
            'writes_sent': 0,
            'write_attempted': False,
            'written': False,
            'stop': False,
            'persisted_verified': PERSISTED_VERIFIED,
        }
    diffs = ta.byte_diffs(backup.block, fresh)
    only_target = (
        len(diffs) == 1
        and diffs[0].get('offset') == TARGET_ABS_OFFSET
        and fresh[TARGET_ABS_OFFSET] == WRITE_VALUE
    )
    if not only_target:
        return baseline_mismatch(backup.block, fresh, 'pre_restore')
    payload = backup.r31_record
    return {
        'status': 'planned',
        'action': 'polarity_restore',
        'block': TARGET_BLOCK,
        'record': '0x1F',
        'old_r31_hex': r31_of(fresh).hex(),
        'new_r31_hex': payload.hex(),
        'payload_hex': payload.hex(),
        'frame_hex': frame_hex(payload),
        'changed_offsets': [TARGET_ABS_OFFSET],
        'expected_block_sha256': backup.block_sha256,
        'expected_block_bytes': backup.block,
        'persisted_verified': PERSISTED_VERIFIED,
        'confirmation_phrase': (
            'CONFIRM POLARITY RESTORE block=2 record=0x1F '
            'r31=0100580200000006'),
    }


def execute_restore(client, backup, *, execute=False, approve=None):
    ta.verify_version(client)
    fresh = ta.read_block_checked(client, TARGET_BLOCK)
    plan = build_restore_plan(fresh, backup)
    if plan['status'] != 'planned':
        return plan
    result = {k: v for k, v in plan.items() if k != 'expected_block_bytes'}
    result.update({
        'dry_run': not execute,
        'writes_sent': 0,
        'write_attempted': False,
        'written': False,
        'readback_verified': False,
        'persisted_verified': PERSISTED_VERIFIED,
        'status': 'dry_run',
    })
    if not execute:
        return result
    if approve is None:
        raise PolarityToolError('execute requires an explicit approval callable')
    if approve(result) is not True:
        result.update({'status': 'not_approved', 'stop': True})
        return result
    result['write_attempted'] = True
    try:
        ack = client.write_record(BANK04_GROUP, TARGET_BLOCK, R31_RECORD,
                                  bytes.fromhex(plan['payload_hex']),
                                  experimental=True)
    except Exception as exc:
        result.update({
            'status': 'write_failed',
            'stop': True,
            'writes_sent': 1,
            'error_type': type(exc).__name__,
            'error': str(exc),
            'restoration_status': 'INSPECT_AND_RETRY_RESTORE',
            'persisted_verified': PERSISTED_VERIFIED,
        })
        return result
    result['writes_sent'] = 1
    result['ack'] = ack
    try:
        readback = ta.read_block_checked(client, TARGET_BLOCK)
    except Exception as exc:
        result.update({
            'status': 'readback_failed',
            'stop': True,
            'error_type': type(exc).__name__,
            'error': str(exc),
            'restoration_status': 'RESTORE_READBACK_REQUIRED',
            'persisted_verified': PERSISTED_VERIFIED,
        })
        return result
    result['readback_block_sha256'] = ta.sha256_bytes(readback)
    result['readback_r31_hex'] = r31_of(readback).hex()
    if readback != backup.block:
        result.update({
            'status': 'READBACK_MISMATCH',
            'stop': True,
            'diff_count': len(ta.byte_diffs(backup.block, readback)),
            'diffs': ta.byte_diffs(backup.block, readback),
            'persisted_verified': PERSISTED_VERIFIED,
        })
        return result
    result.update({
        'status': 'RESTORED_VERIFIED',
        'written': True,
        'readback_verified': True,
        'persisted_verified': PERSISTED_VERIFIED,
    })
    return result


def build_parser():
    p = argparse.ArgumentParser(
        description='ZAC-009 polarity experiment — ONE byte r31[1] on Bank04 block 2; '
                    'dry-run default; H3 only; no candidate scanning.')
    sub = p.add_subparsers(dest='command', required=True)
    for name in ('write', 'restore'):
        sp = sub.add_parser(name)
        sp.add_argument('--backup', type=Path, required=True)
        sp.add_argument('--execute', action='store_true',
                        help='send the one approved A1 write (requires exact TTY phrase)')
        sp.add_argument('--serial', default=None)
        sp.add_argument('--address', type=int, default=1)
        sp.add_argument('--timeout', type=float, default=1.0)
    return p


def main(argv=None):
    args = build_parser().parse_args(argv)
    try:
        backup = load_verified_backup(args.backup)
        client, resource = ta.open_client(serial=args.serial, address=args.address,
                                          timeout=args.timeout)
        try:
            if args.command == 'write':
                approve = None
                if args.execute:
                    approve = lambda plan: approve_plan(plan)
                result = execute_write(client, backup, execute=args.execute,
                                       approve=approve)
            else:
                approve = None
                if args.execute:
                    approve = lambda plan: approve_plan(plan)
                result = execute_restore(client, backup, execute=args.execute,
                                         approve=approve)
        finally:
            close = getattr(resource, 'close', None)
            if close is not None:
                close()
        print(json.dumps(result, indent=2, sort_keys=True))
        return 0 if result.get('status') not in {
            'REFUSED_BASELINE_MISMATCH', 'REFUSED_UNEXPECTED_VALUE',
            'not_approved', 'write_failed', 'readback_failed',
            'READBACK_MISMATCH'
        } else 2
    except Exception as exc:
        print(json.dumps({'status': 'ERROR', 'error_type': type(exc).__name__,
                          'error': str(exc)}, indent=2, sort_keys=True))
        return 2


if __name__ == '__main__':
    raise SystemExit(main())
