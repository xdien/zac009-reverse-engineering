#!/usr/bin/env python3
"""TEST-004 preparation + lane 0 activation only.
1) Backup G0/G1/G2 and all 10 Bank04 blocks.
2) Restore H8 r32 to full-range baseline 3C 00 00 01 80 3E 00 01 (if filtered state).
3) Verify r33 baseline, r31/r34/r35 unchanged, G0/G1/G2 unchanged.
4) Write only r33 lane0 = 64 00 00 00 00 00 00 00, readback, verify only r33 bytes changed.
5) Stop; no lane1, no rollback. Single attempt per write; no retry.
"""
import hashlib
import json
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

from zac009.frame import Frame, OVERHEAD, ProtocolError, REPORT_SIZE, Reassembler, SYNC, encode_frame, encode_reports, xor8
from zac009.hidraw import Hidraw

SERIAL = '497521743638'
EXPECTED_VERSION = b'MLPH-EV1.03'
GROUP, BLOCK, SLOT = 4, 7, 0
R32_RECORD, R33_RECORD = 0x20, 0x21
TIMEOUT = 3.0

# Before TEST-004: after TEST-003 rollback (HPF 1000 Hz, filter code 01, LPF 16000 Hz).
TEST003_BLOCK_SHA = '84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb'
TEST003_R32 = bytes.fromhex('e8 03 00 01 80 3e 00 01'.replace(' ', ''))
# TEST-004 full-range baseline.
BASELINE_BLOCK_SHA = 'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4'
BASELINE_R32 = bytes.fromhex('3c 00 00 01 80 3e 00 01'.replace(' ', ''))
BASELINE_BLOCK_FILE = Path('/home/xdien/workspaces/dsp-zac009/test-001-backup-20261223T103127Z/bank04_block7_before.bin')
BASELINE_R33 = bytes.fromhex('64 64 64 64 64 64 64 64'.replace(' ', ''))
LANE0_R33 = bytes.fromhex('64 00 00 00 00 00 00 00'.replace(' ', ''))
EXPECTED_R31 = bytes.fromhex('01 00 58 02 00 00 00 06'.replace(' ', ''))
EXPECTED_R34 = bytes.fromhex('04 00 38 00 f4 01 01 00'.replace(' ', ''))
EXPECTED_R35 = bytes.fromhex('a4 01 38 00 f4 01 00 01'.replace(' ', ''))
GLOBALS = (0x02, 0x05, 0x06)


def read_request(dev, request, expected, timeout=TIMEOUT):
    assert request.kind == 0xA2 and not request.payload
    (report,) = encode_reports(request)
    deadline = time.monotonic() + timeout
    dev.write_report(report, deadline)
    rx = Reassembler(expected, expected_payload=expected)
    reports = []
    count = (expected + OVERHEAD + REPORT_SIZE - 1) // REPORT_SIZE
    for report_index in range(count):
        incoming = dev.read_report(deadline)
        reports.append(incoming)
        if report_index == 0 and isinstance(incoming, bytes) and len(incoming) == REPORT_SIZE and incoming[:4] == SYNC:
            if incoming[4] != 0x53:
                raise ProtocolError(f'unexpected response type 0x{incoming[4]:02x}')
            if incoming[5:12] != request.response_key:
                raise ProtocolError('response header/echo mismatch')
        res = rx.feed(incoming)
        if res is not None:
            break
    return rx.finish(), reports


def read_globals(dev):
    out = {}
    for idx in GLOBALS:
        f, _ = read_request(dev, Frame(0xA2, 1, 0, 9, idx), 8)
        out[f'{idx:02x}'] = f.payload.hex(' ').upper()
    return out


def read_block(dev, block):
    f, reports = read_request(dev, Frame(0xA2, 1, 0, 4, block, 0x77), 296)
    return f.payload, reports


def write_once(dev, req, prefix, out):
    tx_raw = encode_frame(req)
    tx_reports = encode_reports(req)
    if len(tx_reports) != 1:
        raise SystemExit(f'{prefix}: write frame not one report')
    tx_report = tx_reports[0]
    (out / f'{prefix}_tx_frame.bin').write_bytes(tx_raw)
    (out / f'{prefix}_tx_report.bin').write_bytes(tx_report)
    print(f'{prefix.upper()}_TX_FRAME', tx_raw.hex(' ').upper())
    print(f'{prefix.upper()}_TX_REPORT', tx_report.hex(' ').upper())

    ack_raw = None
    err = None
    deadline = time.monotonic() + TIMEOUT
    try:
        dev.write_report(tx_report, deadline)
        ack_raw = dev.read_report(deadline)
    except Exception as exc:  # one attempt only; never retry
        err = f'{type(exc).__name__}: {exc}'
    if ack_raw is not None:
        (out / f'{prefix}_rx_ack_report.bin').write_bytes(ack_raw)
        print(f'{prefix.upper()}_RX_ACK_REPORT', ack_raw.hex(' ').upper())
    if err or ack_raw is None:
        raise SystemExit(f'{prefix}: WRITE_EXCEPTION_NO_RETRY: {err}')
    if len(ack_raw) != REPORT_SIZE:
        raise SystemExit(f'{prefix}: ACK length {len(ack_raw)} != 64')
    if ack_raw[:4] != SYNC:
        raise SystemExit(f'{prefix}: ACK missing SYNC')
    if ack_raw[4] != 0x51:
        raise SystemExit(f'{prefix}: ACK type 0x{ack_raw[4]:02x}, expected 0x51')
    if ack_raw[5:12] != req.response_key:
        raise SystemExit(f'{prefix}: ACK echo mismatch')
    if int.from_bytes(ack_raw[12:14], 'little') != 0:
        raise SystemExit(f'{prefix}: ACK payload length not 0')
    if ack_raw[15] != 0xAA:
        raise SystemExit(f'{prefix}: ACK missing AA')
    if xor8(ack_raw[4:14]) != ack_raw[14]:
        raise SystemExit(f'{prefix}: ACK XOR mismatch')
    if any(ack_raw[16:]):
        raise SystemExit(f'{prefix}: ACK nonzero padding')
    info = {
        'type': '0x51 ACK',
        'ack_frame_16b': ack_raw[:16].hex(' ').upper(),
        'ack_xor': f'0x{ack_raw[14]:02x}',
        'ack_echo': ack_raw[5:12].hex(' ').upper(),
        'padding_zero': True,
    }
    print(f'{prefix.upper()}_ACK_OK', json.dumps(info))
    return tx_raw, tx_report, ack_raw, info


def diff_list(a, b):
    return [(i, a[i], b[i]) for i in range(len(a)) if a[i] != b[i]]


def main():
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path.cwd() / f'test-004-backup-{stamp}'
    out.mkdir(exist_ok=False)
    baseline_file = BASELINE_BLOCK_FILE.read_bytes()
    if len(baseline_file) != 296 or hashlib.sha256(baseline_file).hexdigest() != BASELINE_BLOCK_SHA:
        raise SystemExit('baseline block7 file missing or corrupt')

    summary = {'stamp_utc': stamp, 'test': 'TEST-004 prep + lane0'}
    with Hidraw(serial=SERIAL) as dev:
        summary['device'] = str(dev.device)
        ver, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 4), len(EXPECTED_VERSION))
        if ver.payload != EXPECTED_VERSION:
            raise SystemExit(f'version mismatch: {ver.payload!r}')
        summary['version'] = ver.payload.decode()
        print('VERSION', ver.payload.decode())

        globals_before = read_globals(dev)
        print('GLOBALS_BEFORE', json.dumps(globals_before))
        (out / 'version.txt').write_bytes(ver.payload + b'\n')
        (out / 'globals_before.json').write_text(json.dumps(globals_before, indent=2) + '\n')

        # Backup entire Bank04 (blocks 0..9).
        blocks = []
        block_shas = {}
        for b in range(10):
            data, reports = read_block(dev, b)
            blocks.append(data)
            block_shas[str(b)] = hashlib.sha256(data).hexdigest()
            (out / f'bank04_block_{b}.bin').write_bytes(data)
            print(f'BANK04_BLOCK_{b}', 'LEN', len(data), 'SHA256', block_shas[str(b)])
        bank_all = b''.join(blocks)
        bank_sha = hashlib.sha256(bank_all).hexdigest()
        (out / 'bank04_all_2960.bin').write_bytes(bank_all)
        (out / 'bank04_manifest.json').write_text(json.dumps({
            'stamp_utc': stamp, 'blocks': 10, 'block_size': 296,
            'total_len': len(bank_all), 'total_sha256': bank_sha, 'block_sha256': block_shas,
        }, indent=2) + '\n')
        summary['bank04_backup'] = {'dir': str(out), 'sha256': bank_sha, 'block_sha256': block_shas}
        print('BANK04_ALL_SHA256', bank_sha)

        block7 = blocks[7]
        block7_sha = block_shas['7']
        r31 = block7[0xF8:0x100]
        r32 = block7[0x100:0x108]
        r33 = block7[0x108:0x110]
        r34 = block7[0x110:0x118]
        r35 = block7[0x118:0x120]
        print('BEFORE_R31', r31.hex(' ').upper())
        print('BEFORE_R32', r32.hex(' ').upper())
        print('BEFORE_R33', r33.hex(' ').upper())
        print('BEFORE_R34', r34.hex(' ').upper())
        print('BEFORE_R35', r35.hex(' ').upper())
        if r31 != EXPECTED_R31 or r34 != EXPECTED_R34 or r35 != EXPECTED_R35:
            raise SystemExit('r31/r34/r35 do not match baseline; stopping before any write')
        if r33 != BASELINE_R33:
            raise SystemExit(f'r33 is not baseline before prep: {r33.hex(" ")}')

        # Restore r32 to full-range baseline if needed.
        if block7_sha == BASELINE_BLOCK_SHA and r32 == BASELINE_R32:
            restore = {'needed': False, 'reason': 'already full-range baseline'}
            print('RESTORE_R32_SKIPPED_ALREADY_BASELINE')
        elif block7_sha == TEST003_BLOCK_SHA and r32 == TEST003_R32:
            req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R32_RECORD, b'\0\0', BASELINE_R32)
            tx_raw, tx_report, ack_raw, ack_info = write_once(dev, req, 'restore_r32', out)
            after_restore, restore_reports = read_block(dev, 7)
            (out / 'bank04_block7_after_r32_restore.bin').write_bytes(after_restore)
            (out / 'restore_r32_readback_reports.bin').write_bytes(b''.join(restore_reports))
            after_restore_sha = hashlib.sha256(after_restore).hexdigest()
            diffs = diff_list(block7, after_restore)
            got = {(i, a, b) for i, a, b in diffs}
            expected = {(0x100, 0xE8, 0x3C), (0x101, 0x03, 0x00)}
            print('R32_RESTORE_AFTER_SHA256', after_restore_sha)
            print('R32_RESTORE_DIFF_COUNT', len(diffs))
            print('R32_RESTORE_DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
            if after_restore_sha != BASELINE_BLOCK_SHA or after_restore != baseline_file or got != expected:
                raise SystemExit('r32 restore verify failed; stopping before lane0 write')
            globals_restore = read_globals(dev)
            (out / 'globals_after_r32_restore.json').write_text(json.dumps(globals_restore, indent=2) + '\n')
            if globals_restore != globals_before:
                raise SystemExit(f'G0/G1/G2 changed after r32 restore: {globals_restore}')
            restore = {
                'needed': True, 'payload': BASELINE_R32.hex(' ').upper(),
                'tx_frame': tx_raw.hex(' ').upper(), 'tx_report_64': tx_report.hex(' ').upper(),
                'ack': ack_info, 'ack_report_64': ack_raw.hex(' ').upper(),
                'before_sha256': block7_sha, 'after_sha256': after_restore_sha,
                'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
                'matches_baseline_file': True, 'globals_unchanged': True,
            }
            block7 = after_restore
            block7_sha = after_restore_sha
            print('R32_RESTORED_AND_VERIFIED_BASELINE')
        else:
            raise SystemExit(f'unexpected current state: sha={block7_sha}, r32={r32.hex(" ")}; stopping')
        summary['restore_r32'] = restore

        # Re-verify baseline records before lane0 write.
        r31 = block7[0xF8:0x100]
        r32 = block7[0x100:0x108]
        r33 = block7[0x108:0x110]
        r34 = block7[0x110:0x118]
        r35 = block7[0x118:0x120]
        if block7_sha != BASELINE_BLOCK_SHA or block7 != baseline_file:
            raise SystemExit('block7 is not byte-identical to full-range baseline before lane0')
        if r33 != BASELINE_R33:
            raise SystemExit(f'r33 not baseline before lane0: {r33.hex(" ")}')
        if r31 != EXPECTED_R31 or r32 != BASELINE_R32 or r34 != EXPECTED_R34 or r35 != EXPECTED_R35:
            raise SystemExit('r31/r32/r34/r35 not baseline before lane0')
        summary['full_range_baseline_verified'] = {
            'block7_sha256': block7_sha,
            'r31': r31.hex(' ').upper(), 'r32': r32.hex(' ').upper(), 'r33': r33.hex(' ').upper(),
            'r34': r34.hex(' ').upper(), 'r35': r35.hex(' ').upper(),
        }
        print('FULL_RANGE_BASELINE_VERIFIED', block7_sha)

        # Activate ONLY r33 lane 0.
        lane_req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R33_RECORD, b'\0\0', LANE0_R33)
        tx_raw, tx_report, ack_raw, ack_info = write_once(dev, lane_req, 'lane0_r33', out)
        block7_after, lane_reports = read_block(dev, 7)
        (out / 'bank04_block7_lane0.bin').write_bytes(block7_after)
        (out / 'lane0_readback_reports.bin').write_bytes(b''.join(lane_reports))
        lane_sha = hashlib.sha256(block7_after).hexdigest()
        diffs = diff_list(block7, block7_after)
        expected_offsets = set(range(0x109, 0x110))
        got_offsets = {i for i, _, _ in diffs}
        only_r33_changed = got_offsets == expected_offsets
        r33_after = block7_after[0x108:0x110]
        globals_after = read_globals(dev)
        (out / 'globals_after_lane0.json').write_text(json.dumps(globals_after, indent=2) + '\n')
        print('LANE0_BLOCK7_AFTER_SHA256', lane_sha)
        print('LANE0_DIFF_COUNT', len(diffs))
        print('LANE0_DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('LANE0_R31_AFTER', block7_after[0xF8:0x100].hex(' ').upper())
        print('LANE0_R32_AFTER', block7_after[0x100:0x108].hex(' ').upper())
        print('LANE0_R33_AFTER', r33_after.hex(' ').upper())
        print('LANE0_R34_AFTER', block7_after[0x110:0x118].hex(' ').upper())
        print('LANE0_R35_AFTER', block7_after[0x118:0x120].hex(' ').upper())
        print('GLOBALS_AFTER_LANE0', json.dumps(globals_after))
        other_records_unchanged = (
            block7_after[0xF8:0x100] == EXPECTED_R31 and
            block7_after[0x100:0x108] == BASELINE_R32 and
            block7_after[0x110:0x118] == EXPECTED_R34 and
            block7_after[0x118:0x120] == EXPECTED_R35
        )
        globals_unchanged = globals_after == globals_before
        ok = only_r33_changed and r33_after == LANE0_R33 and other_records_unchanged and globals_unchanged
        summary['lane0'] = {
            'payload': LANE0_R33.hex(' ').upper(),
            'tx_frame': tx_raw.hex(' ').upper(), 'tx_report_64': tx_report.hex(' ').upper(),
            'ack': ack_info, 'ack_report_64': ack_raw.hex(' ').upper(),
            'block7_sha256_before': block7_sha, 'block7_sha256_after': lane_sha,
            'r33_after': r33_after.hex(' ').upper(),
            'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
            'only_r33_offsets_changed': only_r33_changed,
            'other_records_unchanged': other_records_unchanged,
            'globals_unchanged': globals_unchanged,
            'g0_g1_g2_before': globals_before,
            'g0_g1_g2_after': globals_after,
        }
        # Prepare rollback r33 only; do not execute.
        rollback_req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R33_RECORD, b'\0\0', BASELINE_R33)
        rollback_plan = {
            'status': 'NOT_EXECUTED_AWAITING_EXPLICIT_CONFIRMATION',
            'payload': BASELINE_R33.hex(' ').upper(),
            'tx_frame': encode_frame(rollback_req).hex(' ').upper(),
            'tx_report_64': encode_reports(rollback_req)[0].hex(' ').upper(),
            'expected_after_sha256': BASELINE_BLOCK_SHA,
        }
        (out / 'rollback_plan_lane0.json').write_text(json.dumps(rollback_plan, indent=2) + '\n')
        print('ROLLBACK_LANE0_PREPARED_NOT_EXECUTED', rollback_plan['tx_frame'])
        summary['rollback_lane0_prepared'] = rollback_plan
        summary['status'] = 'READY_FOR_MANUAL_LANE0_TEST' if ok else 'LANE0_VERIFY_FAILED'
        (out / 'test-004-summary.json').write_text(json.dumps(summary, indent=2) + '\n')
        print('SUMMARY_JSON', json.dumps(summary, ensure_ascii=False))
        return 0 if ok else 4


if __name__ == '__main__':
    try:
        sys.exit(main())
    except SystemExit:
        raise
    except Exception as exc:
        print('FATAL_NO_RETRY', type(exc).__name__, str(exc))
        sys.exit(10)
