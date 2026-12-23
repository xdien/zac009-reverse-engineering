#!/usr/bin/env python3
"""Offline-only corroboration. Reads local evidence files and prints; no device/network imports or writes."""
import csv
from hashlib import sha256
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
HERE = Path(__file__).resolve().parent
BASE = 0x08000000
flash = (ROOT / 'input/flash_64k.bin').read_bytes()
listing = (ROOT / 'verified-run/evidence/listing.tsv').read_bytes()
rows = {int(r['address'], 16): r for r in csv.DictReader(listing.decode().splitlines(), delimiter='\t')}
spec = json.loads((HERE / 'read_queries.json').read_text())


def need(test, label):
    if not test:
        raise ValueError(label)


def raw(va, count):
    need(BASE <= va <= va + count <= BASE + len(flash), f'flash bounds {va:08X}')
    return flash[va - BASE:va - BASE + count]


def value(va, count=2):
    return int.from_bytes(raw(va, count), 'little')


def sx(n, bits):
    return (n ^ (1 << (bits - 1))) - (1 << (bits - 1))


def jump(va):
    op = value(va)
    if op & 0xf800 == 0xe000:
        return va + 4 + 2 * sx(op & 0x7ff, 11)
    if op & 0xf000 == 0xd000 and (op >> 8 & 0xf) < 0xe:
        return va + 4 + 2 * sx(op & 0xff, 8)
    raise ValueError(f'not a short Thumb branch: {va:08X}')


def ins(va, text):
    got = rows[va]['instruction']
    need(got == text, f'{va:08X}: {got!r} != {text!r}')


def tbb(va, reg, index):
    need(value(va) == 0xe8df and value(va + 2) == 0xf000 | reg, f'TBB at {va:08X}')
    return va + 4 + 2 * value(va + 4 + index, 1)


def verify_queries():
    need(len(flash) == 65536 and sha256(flash).hexdigest() == spec['firmware_sha256'], 'firmware digest')
    need(sha256(listing).hexdigest() == spec['listing_sha256'], 'listing digest')
    need(spec['hardware_access_this_run'] is False and spec['live_commands_sent'] == 0, 'scope')
    h = spec['header']
    need(h['sync_0_3_hex'] == '777777ee' and h['group_7_hex'] == '09' and
         h['request_type_4_hex'] == 'a2' and h['reply_type_4_hex'] == '53' and
         h['offline_canonical_request_payload_bytes'] == 0 and h['echo_offsets_inclusive'] == [5, 11] and
         h['length_field_offsets'] == [12, 13] and h['payload_offset'] == 14 and
         h['report_bytes'] == 64 and h['on_wire_report_id'] is None, 'header spec')
    ins(0x080061b2, 'movs r1,#0x0')
    ins(0x08007e52, 'cmp r0,r4')
    need(value(0x08007e74, 4) == 0x20000227, 'collector address source')
    need(value(0x08008430, 4) == value(0x080098e4, 4) == 0x20000592, 'TX base')
    echo_reads = [0x080097dc, 0x080097e0, 0x080097e4, 0x080097e8, 0x080097ec, 0x080097f0, 0x080097f4]
    for n, (pc, reg) in enumerate(zip(echo_reads, (0, 0, 1, 2, 3, 6, 12)), 5):
        wide = '.w' if reg == 12 else ''
        ins(pc, f'ldrb{wide} r{reg},[r5,#0x{n:x}]')
        ins(pc + (4 if wide else 2), f'strb{wide} r{reg},[r4,#0x{n:x}]')
    ins(0x08009806, 'cmp r4,#0xa2')
    ins(0x0800980e, 'bl 0x0800802c')
    ins(0x08008056, 'cmp r1,#0x9')
    ins(0x0800803c, 'mov.w r11,#0x53')
    ins(0x0800853e, 'strb.w r11,[r5,#0x4]')
    ins(0x08008546, 'b.w 0x0800982c')
    ins(0x0800988a, 'cbz r0,0x080098a0')
    ins(0x080098a6, 'adds r0,#0x10')
    ins(0x080098ac, 'b.w 0x08009fdc')
    need([q['opcode_hex'] for q in spec['queries']] == ['02','04','05','06','15','34','40'], 'bounded inventory')
    for q in spec['queries']:
        op = int(q['opcode_hex'], 16)
        p = [int(v, 16) for v in q['dispatch_path']]
        n = q['reply_payload_bytes']
        if op in (2, 4, 5, 6):
            need(p[0] == 0x08008068 and tbb(p[0], 4, op) == p[1] and jump(p[1]) == p[2], 'first TBB routing')
        elif op in (0x15, 0x34):
            expected = {0x15: (0x0800805c, 0x0800805e), 0x34: (0x08008528, 0x0800852a)}
            test, branch = expected[op]
            need(value(test) == 0x2c00 | op and p[0] == branch and jump(p[0]) == p[1] and jump(p[1]) == p[2], 'direct routing')
        else:
            need(value(0x0800852c) == 0x2c40 and p[0] == 0x08008530 and jump(p[0]) == p[1], '40 routing')
        body = p[-1]
        literal = int(q['literal_va'], 16)
        cp, ns, ex = (int(q[key], 16) for key in ('copy_xref','length_store_xref','arm_exit_xref'))
        addend = q.get('literal_addend', 0)
        src = value(literal, 4) + addend
        need(src == int(q['source_va'], 16), 'literal provenance')
        lp = body if n == 1 else body + 2
        ldr = value(lp)
        need(ldr & 0xf800 == 0x4800 and ((lp + 4) & ~3) + 4 * (ldr & 0xff) == literal, 'raw literal LDR')
        if n == 1:
            ins(0x08008044, 'mov.w r8,#0x1')
            ins(cp, 'ldrb r0,[r0,#0x0]')
            ins(ns, 'strh.w r8,[r5,#0xc]')
        else:
            limit = int(q['length_cmp_xref'], 16)
            need(value(limit) == 0x2800 | n and value(limit + 2) >> 8 == 0xd3 and jump(limit + 2) <= cp, 'raw byte loop bound')
            need(value(ns) == 0x81a8, 'raw STRH r0,[r5,#12]')
            ins(cp, f'ldrb r2,[r2,#0x{addend:x}]' if addend else 'ldrb r2,[r1,r0]')
        need(jump(ex) == 0x0800853e, 'arm tail')
        stores = []
        for pc, row in rows.items():
            if body <= pc <= ex:
                op_text = row['instruction']
                need(not op_text.startswith(('bl ', 'blx', 'bx', 'pop', 'tbb')), f'unexpected arm edge at {pc:08X}')
                if op_text.startswith('b'):
                    dst = jump(pc)
                    need(dst == 0x0800853e if pc == ex else body <= dst <= ex, 'arm edge')
                if op_text.startswith('str'):
                    stores.append(pc)
                    need(re.search(r'200005[a-f][0-9]:WRITE|2000059e:WRITE', row['references']), f'non-TX write: {pc:08X}')
        need(stores == [cp + 2, ns], 'exact arm stores')
        need(n + 16 == q['reply_frame_bytes'] and (n + 79) // 64 == q['reply_usb_reports'], 'frame/report lengths')
        print(f'PASS A2/09/{op:02X}: ' + ' -> '.join(f'{x:08X}' for x in p) +
              f'; 53/{n} bytes from {src:08X}; {q["reply_usb_reports"]} HID report(s)')
    need(raw(0x08008000, 11) == b'MLPH-EV1.03', 'literal version')
    need(value(0x0800a0b4, 4) == 0x40010800 and value(0x0800a0b8, 4) == 0x30d40, 'PA8 timeout provenance')
    for pc, text in ((0x08009ff8,'mov.w r9,#0x100'), (0x0800a03e,'cmp r0,#0x30'),
                     (0x0800a0ac,'cmp r0,#0x30'), (0x0800a022,'bl 0x080066a4'),
                     (0x0800a034,'b.w 0x080066a8'), (0x0800a090,'bl 0x080066a4'),
                     (0x0800a0a2,'b.w 0x080066a8'), (0x08007e5c,'strb r6,[r2,#0x8]')):
        ins(pc, text)
    print('PASS common USB: echo offsets 5..11, source 0, EP2 timeout PA8 clear/set and collector activity flag')


def verify_snapshot():
    export = ROOT / 'python-zac009/export-01'
    m = json.loads((export / 'manifest.json').read_text())
    agg = (export / 'all-banks.bin').read_bytes()
    need(m['slot'] == 0 and len(agg) == 4400 and sha256(agg).hexdigest() == m['aggregate']['sha256'], 'aggregate')
    need(bytes.fromhex(m['version']['hex']) == raw(0x08008000, 11) and m['version']['status'] == 'ok', 'past version observation')
    need(set(m['banks']) == {'03', '04'}, 'bank scope')
    for group, bank_va, stride, count in (('03',0x20000806,0x120,5), ('04',0x20000da6,0x128,10)):
        info = m['banks'][group]
        data = (export / info['file']).read_bytes()
        need(count == len(info['blocks']) and len(data) == stride * count and sha256(data).hexdigest() == info['sha256'], 'bank')
        for i, b in enumerate(info['blocks']):
            a = b['packed_aggregate_offset']
            block = data[i*stride:i*stride+stride]
            need(b['status'] == 'ok' and b['index'] == i and b['live_ram_address'] == bank_va + i*stride and
                 block == agg[a:a+stride] and sha256(block).hexdigest() == b['sha256'], 'block')
            if group == '04':
                tpl = value(0x0800799c + 4*i, 4)
                need(tpl == 0x0800c58e + i*stride, 'fallback source pointer')
                r31, r33 = block[0xf8:0x100], block[0x108:0x110]
                print(f'04/{i} VA={bank_va+i*stride:08X}: r31={r31.hex()} r33={r33.hex()} | '
                      f'flash r31={raw(tpl+0xf8,8).hex()} r33={raw(tpl+0x108,8).hex()}')
    print('PASS export-01: 15 block hashes/addresses, 4400 aggregate bytes, historical version, 10 fallback pointers; no group 09')


def verify_diagnostics():
    for pc, text in ((0x08006bee,'cmp r0,#0xba'), (0x08006c00,'cmp r0,#0xbb'),
                     (0x08006c12,'cmp r0,#0xbc'), (0x08006e4a,'movs r1,#0x0'),
                     (0x08006e4e,'bl 0x080073f8'), (0x08006f5c,'strb r6,[r5,#0xe]'),
                     (0x0800a0e4,'mov.w r1,#0x200'), (0x0800c324,'mov.w r1,#0x100'),
                     (0x080089f6,'strb.w r9,[r7,#0xe]'), (0x08008a3e,'strb r6,[r7,#0xe]'),
                     (0x080099ae,'movs r7,#0x0'), (0x08009c82,'tst r0,#0x30'),
                     (0x080066a4,'str r1,[r0,#0x14]'), (0x080066a8,'str r1,[r0,#0x10]')):
        ins(pc, text)
    pb9_start = 0x0800a0ec
    targets = [tbb(pb9_start, 6, i) for i in range(6)]
    need(targets == [0x0800a0f6,0x0800a0fc,0x0800a102,0x0800a108,0x0800a10e,0x0800a114], 'PB9 TBB')
    for i, pc in enumerate(targets + [0x0800a11a]):
        ins(pc, 'bl 0x080066a8' if i == 2 else 'bl 0x080066a4')
    for pc in (0x08006bf0, 0x08006c02, 0x08006c14):
        need(jump(pc) in (0x08006bf0,0x08006cf0), 'EEPROM marker join')
    for va, exp in ((0x0800a160,0x40010c00), (0x0800c450,0x40010c00),
                    (0x08008fac,0x40010c00), (0x08008fb0,0x40011000),
                    (0x08008fb4,0x40010800), (0x08008a5c,0x200019d8),
                    (0x0800ad3c,0x20000238), (0x080099fc,0x20000da6)):
        need(value(va,4) == exp, f'diagnostic literal {va:08X}')
    print('PASS diagnostic anchors: PB9 TBB, PB8 input xref, startup marker branches, slot 0, gate restore, dirty mask and USART2 bank base')


if __name__ == '__main__':
    verify_queries()
    verify_snapshot()
    verify_diagnostics()
    print('PASS all offline gates; 0 live commands, 0 device accesses')
