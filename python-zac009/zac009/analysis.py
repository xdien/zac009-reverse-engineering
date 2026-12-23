"""Offline validation and opaque 8-byte record comparison."""
import json
import struct
from pathlib import Path

from .client import APP_VERSION, BANKS
from .export import FIRMWARE_SHA256, sha256


def _require(condition, message):
    if not condition:
        raise ValueError(message)


def _firmware(path):
    if path is None:
        return None
    with Path(path).open('rb') as stream:
        data = stream.read(65537)
    _require(len(data) == 65536 and sha256(data) == FIRMWARE_SHA256,
             'firmware must match the pinned original flash_64k.bin')
    return data


def _file(root, meta, name, max_size):
    _require(meta['file'] == name, f'unexpected file name for {name}')
    with (root / name).open('rb') as stream:
        blob = stream.read(max_size + 1)
    _require(len(blob) <= max_size and meta['size'] == len(blob) and meta['sha256'] == sha256(blob),
             f'{name}: size or SHA-256 mismatch')
    return blob


def _static_block(ref, bank, index):
    ptr = bank.default_ptrs[index]
    va, = struct.unpack_from('<I', ref, ptr)
    start = va - 0x08000000
    _require(0 <= start <= len(ref) - bank.size, 'invalid static default pointer')
    static = ref[start:start + bank.size]
    return static, {'address': f'0x{va:08X}',
                    'pointer_address': f'0x{0x08000000+ptr:08X}',
                    'role': 'selector-77 fallback template; not proof of live startup bytes',
                    'sha256': sha256(static)}


def analyze_export(directory, *, firmware=None, include_unobserved_templates=False):
    """Validate and return opaque slices; optionally retain separate missing-block templates."""
    root = Path(directory)
    ref = _firmware(firmware)
    try:
        return _analyze(root, ref, include_unobserved_templates)
    except (KeyError, TypeError, AttributeError) as exc:
        raise ValueError('malformed export manifest') from exc


def _analyze(root, ref, include_unobserved_templates):
    with (root / 'manifest.json').open('rb') as stream:
        content = stream.read(131073)
    _require(len(content) <= 131072, 'manifest too large')
    doc = json.loads(content)
    _require(doc['schema'] == 'zac009-banks-v1' and doc['slot'] == 0 and
             set(doc['banks']) == {f'{g:02x}' for g in BANKS}, 'not a slot-0 ZAC009 bank export')
    total_size = sum(b.count * b.size for b in BANKS.values())
    agg = _file(root, doc['aggregate'], 'all-banks.bin', total_size)
    version = doc['version']
    verified = version['status'] == 'ok' and version['hex'] == APP_VERSION.hex()
    _require(verified or version['status'] == 'failed', 'invalid version status')
    result = {'schema': 'zac009-records-v1', 'source': doc['source'],
              'manifest_sha256': sha256(content), 'version': version,
              'static_firmware_sha256': FIRMWARE_SHA256 if ref else None,
              'interpretation': 'Opaque 8-byte slices. Semantic candidates are not verified; none assigned.',
              'banks': {}}
    cursor, logical = 0, 0
    stopped = not verified
    for group, bank in BANKS.items():
        key = f'{group:02x}'
        meta = doc['banks'][key]
        target_size = bank.size * bank.count
        raw = _file(root, meta, f'bank-{key}.bin', target_size)
        _require(raw == agg[cursor:cursor+len(raw)], f'group {key}: aggregate mismatch')
        _require(meta['expected_size'] == target_size and meta['complete'] is (len(raw) == target_size) and
                 len(meta['blocks']) == bank.count, f'group {key}: inconsistent metadata')
        rows, packed = [], 0
        for i, row in enumerate(meta['blocks']):
            offset = i * bank.size
            _require((row['index'], row['bank_offset'], row['logical_offset'], row['live_ram_address'],
                      row['expected_size']) == (i, offset, logical + offset, bank.live_base + offset, bank.size),
                     f'group {key}: invalid logical positions')
            status = row['status']
            if status != 'ok':
                _require(status == ('not_attempted' if stopped else 'failed') and
                         row['actual_size'] == 0 and all(row[k] is None for k in
                         ('packed_bank_offset', 'packed_aggregate_offset', 'sha256')),
                         f'group {key} index {i}: inconsistent failure status')
                stopped = True
                entry = dict(row)
                if ref is not None and include_unobserved_templates:
                    static, provenance = _static_block(ref, bank, i)
                    entry['static_reference'] = {**provenance, 'matches_block': None}
                    entry['template_block_hex'] = static.hex()
                rows.append(entry)
                continue
            _require(not stopped and row['actual_size'] == bank.size and row['packed_bank_offset'] == packed and
                     row['packed_aggregate_offset'] == cursor + packed, f'group {key} index {i}: invalid packed offsets')
            block = raw[packed:packed + bank.size]
            _require(len(block) == bank.size and row['sha256'] == sha256(block), f'group {key} index {i}: block hash/size mismatch')
            packed += bank.size
            if ref is not None:
                static, provenance = _static_block(ref, bank, i)
            records = []
            for j in range(0, bank.size, 8):
                value = block[j:j + 8]
                record = {'record': j // 8, 'block_offset': j, 'bank_offset': offset + j,
                          'logical_offset': logical + offset + j, 'hex': value.hex()}
                if ref is not None:
                    expected = static[j:j + 8]
                    record.update(default_hex=expected.hex(), matches_static_default=value == expected,
                                  differing_byte_offsets=[k for k, (a, b) in enumerate(zip(value, expected)) if a != b])
                records.append(record)
            entry = {**row, 'records': records}
            if ref is not None:
                entry['static_reference'] = {**provenance, 'matches_block': block == static}
            rows.append(entry)
        _require(packed == len(raw), f'group {key}: unindexed bytes')
        result['banks'][key] = {'blocks': rows, 'complete': meta['complete']}
        cursor += len(raw)
        logical += target_size
    _require(cursor == len(agg) and doc['aggregate']['expected_size'] == logical and
             doc['aggregate']['complete'] is (len(agg) == total_size) and
             doc['complete'] is (not stopped), 'inconsistent aggregate/completeness')
    result['complete'] = doc['complete']
    return result
