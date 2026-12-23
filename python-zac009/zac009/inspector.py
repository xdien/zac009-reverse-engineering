"""Offline inspection of validated ZAC009 exports; no device or transport calls."""
from collections import Counter

from .analysis import analyze_export

LISTING = 'verified-run/evidence/listing.tsv'
LISTING_SHA256 = '1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819'
EVIDENCE = {
    'read03': '08008082–080080D2; base literal 08008438 → 20000806, stride 0x120',
    'read04': '080081E8–08008244; base literal 08008450 → 20000DA6, stride 0x128',
    'fallback': '03: 08008100–0800811A, literals 0800843C/40; 04: 08008286–0800831C, literals 08008454–08008478',
    'eq_shape': 'Target 04 records 0–30: repeated 31-value frequency-like grid in both banks’ fallback bytes; compare 04 runtime slot-by-slot, not by sorted rank. No EQ parameter arithmetic established at the MCU.',
    'xo_shape': 'Target 04 record 32, also 03 fallback record 32: paired 4-byte shapes, values overlapping the EQ grid; different short codes are adjacent.',
    'route_shape': 'Target 04 record 33: compare fallback one-hot-like 0x64 positions and captured 0x00/0x64 positions across output indices.',
    'serial04': '08009986–0800999A loads 8 bytes at 20000DA6 + 0x128*i + 8*r; 080099BE–080099CA emits each at frame byte 12+k unchanged.',
    'serial03': '080098FC–08009906 excludes groups 01/02/03 before any TX, even when A1/A2 call the serializer for 03.',
    'serial_tail': '0800990E–08009966 and 080099CC–080099E8: 24 bytes total, payload at offsets 12–19; bytes 20/21 repeat block/record, 22 is 8-bit XOR of bytes 4–21, 23 = AA.',
    'usart2': '08009A4C–08009A68 → 08009E64–08009E6A; literal 08009A6C = 40004400, DR at 40004404, TC poll mask 0x40; 0800618A–08006196 is a busy wait.',
    'bulk': '080089E0–08008A54: header flag at 200001C1 = 1; save/zero global 200019E6; send 09/0/1, 09/0/0, then 04 i=0..9/r=0..35; restore global byte, resend 09/0/1, clear header flag.',
    'r36': '0800A3F4–0800A414 copies into the selected record before testing r=0x24 and skipping direct send/resend bookkeeping in that branch. 080084C4, 0800A430 and 08008A24 loops stop before 36. Full block read/storage includes it.',
    'r31_local': '0800AB58–0800AB92, 0800AC28–0800AC32: u16le at block+0xFA increment only below 600, decrement only above 0. 0800AC74–0800AC90: zero-extended input byte ×10, store at +0xFA then send r31. 0800B334–0800B360: paired write/send for indices 4/5.',
    'r31_read': '0800ADAC–0800ADB8: unsigned /10, low byte to USART1 (08009A70); 0800B04A–0800B060: paired-control readback splits quotient from index 4 into two bytes. Not a USART2 payload transformation.',
    'r31_probe': '08008E94–08008E9A sends 04/0/31 at startup, before bulk, waiting for response status 200001C0; USART2 RX 08009C30 handles peer response and a 0x5A marker. Probe does not establish acoustic role.',
    'r31_side': '0800A968–0800A9AE stores a separate 0x32-byte table at 200019A6 and triggers r31 sends for indices 0–5 (0800A98A/0800A9D4); EEPROM reload at 08006E04–08006E10. The serializer still sources the same 8 bytes in bank 04, not that table.',
    'globals': '0800999C–080099B8: 09 payload from 200019D8+8*r; r1 byte +0 forced zero iff global +0x0E is zero; r0 mirrors +0 to 200001D7. 0800A602–0800A62A and 0800A0C0–0800A154 handle source-like global mode, PB9 set in case 2 at 0800A102, clear on other branches.',
    'consumers': '0800A430/0800A46C/0800A4B0 (bank 04 dispatch); 080084C4 (bank 04 apply); 0800C2EA (deferred serializer); 080073F8 (record/block persistence and load); 0800739C calls bulk after preset load. Read-only slot-0 bank fetch does not apply.',
}

# The names describe hypotheses, not a DSP schema. The integer views are lossless
# projections of bytes; +6 on EQ and r32 byte pairs deliberately stay as bytes.
def _spec(name, offset, size, encoding, confidence, evidence):
    return dict(name=name, offset=offset, size=size, encoding=encoding,
                semantic_confidence=confidence, evidence=evidence)

EQ = ('EQ-like', 'medium', ['eq_shape'], [
    _spec('frequency_code_candidate', 0, 2, 'u16le', 'medium', ['eq_shape']),
    _spec('gain_code_candidate', 2, 2, 'u16le', 'medium', ['eq_shape']),
    _spec('Q_or_bandwidth_code_candidate', 4, 2, 'u16le', 'low', ['eq_shape']),
    _spec('unknown_tail', 6, 2, 'bytes', 'unknown', ['eq_shape']),
])
SPECIAL = {
    31: ('output level/control-like', 'medium', ['r31_local', 'r31_read', 'r31_probe', 'r31_side'], [
        _spec('unknown_toggle_candidate', 0, 1, 'u8', 'low', ['r31_probe']),
        _spec('unknown_byte_1', 1, 1, 'u8', 'unknown', ['serial04']),
        _spec('adjustable_control_code', 2, 2, 'u16le', 'high', ['r31_local', 'r31_read']),
        _spec('unknown_middle', 4, 2, 'bytes', 'unknown', ['serial04']),
        _spec('unknown_toggle_candidate_6', 6, 1, 'u8', 'low', ['serial04']),
        _spec('unknown_byte_7', 7, 1, 'u8', 'unknown', ['serial04']),
    ]),
    32: ('crossover-like pair', 'medium', ['xo_shape'], [
        _spec('lower_edge_code_candidate', 0, 2, 'u16le', 'medium', ['xo_shape']),
        _spec('lower_edge_aux_bytes', 2, 2, 'bytes', 'unknown', ['xo_shape']),
        _spec('upper_edge_code_candidate', 4, 2, 'u16le', 'medium', ['xo_shape']),
        _spec('upper_edge_aux_bytes', 6, 2, 'bytes', 'unknown', ['xo_shape']),
    ]),
    33: ('routing/mixing-like vector', 'medium', ['route_shape'], [
        _spec('lane_%d' % i, i, 1, 'u8', 'low', ['route_shape']) for i in range(8)
    ]),
    36: ('stored tail, no send in traced paths', 'high', ['r36'], []),
}
OPAQUE = ('unidentified', 'unknown', [], [])


def _decode(raw, specs, forwarded, template=None):
    fields = []
    for spec in specs:
        offset, size = spec['offset'], spec['size']
        encoded = raw[offset:offset+size] if raw is not None else None
        ref = template[offset:offset+size] if template is not None else None
        def value(data):
            if data is None:
                return None
            return data.hex() if spec['encoding'] == 'bytes' else int.from_bytes(data, 'little')
        field = {**spec, 'runtime_hex': encoded.hex() if encoded is not None else None,
                 'template_hex': ref.hex() if ref is not None else None,
                 'runtime_value': value(encoded), 'template_value': value(ref),
                 'usart2_frame_offset': 12 + offset if forwarded else None}
        fields.append(field)
    return fields


def _inspect_bank(group, bank):
    blocks = []
    for block in bank['blocks']:
        observed = block['status'] == 'ok'
        originals = block.get('records', [])
        missing_template = bytes.fromhex(block.get('template_block_hex', ''))
        static = block.get('static_reference')
        records = []
        for i, offset in enumerate(range(0, block['expected_size'], 8)):
            record = originals[i] if observed else {}
            raw = bytes.fromhex(record['hex']) if observed else None
            template = (bytes.fromhex(record['default_hex']) if 'default_hex' in record else
                        missing_template[offset:offset+8] or None)
            forwarded = group == '04' and i < 36
            label, confidence, evidence, fields = (OPAQUE if group != '04' else
                EQ if i < 31 else SPECIAL.get(i, OPAQUE))
            records.append(dict(record=i, block_offset=offset,
                bank_offset=block['bank_offset']+offset, logical_offset=block['logical_offset']+offset,
                packed_bank_offset=block['packed_bank_offset']+offset if observed else None,
                packed_aggregate_offset=block['packed_aggregate_offset']+offset if observed else None,
                ram_address=f"0x{block['live_ram_address']+offset:08X}",
                template_address=f"0x{int(static['address'], 16)+offset:08X}" if static else None,
                runtime_hex=record.get('hex'), template_hex=template.hex() if template is not None else None,
                differing_byte_offsets=record.get('differing_byte_offsets'),
                role=label, semantic_confidence=confidence, evidence=evidence or [
                    'read03' if group == '03' else 'serial04'],
                fields=_decode(raw, fields, forwarded, template),
                usart2={'path': 'verbatim' if forwarded else 'not_sent_by_traced_paths',
                        'confidence': 'high',
                        'evidence': ['serial04', 'bulk'] if forwarded else
                                    ['serial03'] if group == '03' else ['r36'],
                        'predicted_payload_hex_if_applied': raw.hex() if raw is not None and forwarded else None,
                        'payload_frame_offset': 12 if forwarded else None}))
        row = {key: v for key, v in block.items() if key not in ('records', 'template_block_hex')}
        diffs = [r['differing_byte_offsets'] for r in records] if observed and static else None
        row.update(records=records,
                   runtime_zero_bytes=(sum(bytes.fromhex(r['runtime_hex']).count(0) for r in records)
                                       if observed else None),
                   differing_records=sum(bool(x) for x in diffs) if diffs is not None else None,
                   differing_bytes=sum(map(len, diffs)) if diffs is not None else None)
        blocks.append(row)
    return {'complete': bank['complete'], 'blocks': blocks}


def _stats(banks):
    rows03, rows04 = (banks[g]['blocks'] for g in ('03', '04'))
    eq = [r for b in rows04 for r in b['records'][:31]]
    compared = [r for r in eq if r['differing_byte_offsets'] is not None]
    def counts(i, key):
        return dict(sorted(Counter(r['fields'][i][key] for r in eq
                                  if r['fields'][i][key] is not None).items()))
    return {
        'observed_blocks': {g: sum(b['status'] == 'ok' for b in v['blocks']) for g, v in banks.items()},
        'bank03_observed_bytes': sum(b['actual_size'] for b in rows03),
        'bank03_observed_zero_bytes': sum(b['runtime_zero_bytes'] for b in rows03 if b['status'] == 'ok'),
        'eq_runtime_counts': {EQ[3][i]['name']: counts(i, 'runtime_value') for i in range(4)},
        'eq_template_counts': {EQ[3][i]['name']: counts(i, 'template_value') for i in range(4)},
        'eq_slot_comparisons': len(compared),
        'frequency_slot_differences': [dict(output=b['index'], record=r['record'],
            runtime=r['fields'][0]['runtime_value'], template=r['fields'][0]['template_value'])
            for b in rows04 for r in b['records'][:31] if r['differing_byte_offsets'] is not None
            and r['fields'][0]['runtime_value'] != r['fields'][0]['template_value']],
        'observed_verbatim_records': sum(r['usart2']['predicted_payload_hex_if_applied'] is not None
                                        for b in rows04 for r in b['records']),
    }


def inspect_export(directory, *, firmware=None):
    validated = analyze_export(directory, firmware=firmware, include_unobserved_templates=True)
    banks = {g: _inspect_bank(g, b) for g, b in validated['banks'].items()}
    return {**{k: v for k, v in validated.items() if k not in ('banks', 'schema', 'interpretation')},
            'schema': 'zac009-dsp-inspector-v1', 'banks': banks, 'summary': _stats(banks),
            'confidence': {'high': 'direct byte observation or traced behavior (not acoustic interpretation)',
                           'medium': 'target-specific structural or behavioral inference',
                           'low': 'plausible candidate, not identified', 'unknown': 'unidentified'},
            'scope': 'Runtime data is read from the validated slot-0 export only. Templates are independent; null means unobserved/unavailable, not zero. USART2 payloads are static predictions, not captures. Output indices are logical, not connector labels. No acoustic units, polarity or enums assigned.',
            'evidence': {'listing': LISTING, 'listing_sha256': LISTING_SHA256, 'anchors': EVIDENCE}}


def format_inspection(result):
    s = result['summary']
    lines = ['ZAC009 DSP — offline inspection', result['scope'],
             f"Export complete: {result['complete']}; manifest SHA-256: {result['manifest_sha256']}",
             f"Version: {result['version']['status']} / {result['version'].get('ascii')}; pinned flash SHA-256: {result['static_firmware_sha256'] or 'not supplied'}",
             'Confidence: ' + '; '.join(f'{k} = {v}' for k, v in result['confidence'].items()),
             'Columns: record (decimal), block offset (hex), runtime / fallback, predicted transport, interpretation. Field values use the same runtime / fallback order.', '',
             f"Bank 03 observed zero bytes: {s['bank03_observed_zero_bytes']}/{s['bank03_observed_bytes']} (unobserved blocks not counted)",
             f"04 verbatim USART2 payload predictions: {s['observed_verbatim_records']}; EQ comparisons: {s['eq_slot_comparisons']}; differing frequency slots: {len(s['frequency_slot_differences'])}"]
    def display(value):
        return '—' if value is None else str(value)
    for group, bank in result['banks'].items():
        lines += ['', f'Bank {group} ({s["observed_blocks"][group]}/{len(bank["blocks"])} observed)']
        for b in bank['blocks']:
            ref = (b.get('static_reference') or {}).get('address')
            lines.append(f"  Index {b['index']} [{b['status']}] RAM 0x{b['live_ram_address']:08X}, fallback {display(ref)}, differing records/bytes {display(b['differing_records'])}/{display(b['differing_bytes'])}")
            if b['status'] != 'ok' and not ref:
                continue
            for r in b['records']:
                tx = 'TX=runtime' if r['usart2']['predicted_payload_hex_if_applied'] is not None else 'TX=—'
                lines.append(f"    {r['record']:02d} +0x{r['block_offset']:03X} {display(r['runtime_hex']):>16} / {display(r['template_hex']):<16} {tx}  {r['role']} [{r['semantic_confidence']}]")
                if r['fields']:
                    lines.append('       ' + ' '.join(f"+{f['offset']}:{f['name']}={display(f['runtime_value'])}/{display(f['template_value'])}" for f in r['fields']))
    lines.extend(['', f'Evidence: {LISTING} (SHA-256 {LISTING_SHA256})'])
    lines.extend(f'  {key}: {value}' for key, value in EVIDENCE.items())
    return '\n'.join(lines) + '\n'
