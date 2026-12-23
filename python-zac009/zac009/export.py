"""Lossless export of validated payloads; failed reads never become zero data."""
import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path

from .client import APP_VERSION, BANKS
from .frame import ProtocolError

FIRMWARE_SHA256 = '97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386'
LISTING_SHA256 = '1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819'
EVIDENCE = {'listing': 'verified-run/evidence/listing.tsv', 'listing_sha256': LISTING_SHA256,
            'flash_64k_sha256': FIRMWARE_SHA256,
            'dispatch_echo': '0x080097DA–0x0800980E',
            'hid_tx': '0x080098A0–0x080098AC, 0x08009FDC–0x0800A0B0',
            'version': '0x08008068, 0x0800825E, 0x080085E8–0x080085FC, 0x08008000'}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def json_text(data):
    return json.dumps(data, indent=2, sort_keys=True, ensure_ascii=False) + '\n'


def file_metadata(name, data):
    return {'file': name, 'size': len(data), 'sha256': sha256(data)}


def _failure(exc):
    return {'status': 'failed', 'error_type': type(exc).__name__, 'error': str(exc)}


def export_banks(client, destination, *, source='caller-supplied transport', device=None):
    """New directory only; one version request and at most 15 slot-0 queries.

    Stops at first failed query. Non-attempted blocks are recorded separately.
    Files pack only successful blocks, with logical and packed offsets in JSON.
    """
    root = Path(destination)
    root.mkdir()
    manifest = {'schema': 'zac009-banks-v1', 'source': source, 'device': device,
                'utc_started': datetime.now(timezone.utc).isoformat(), 'address': client.address,
                'slot': 0, 'firmware_evidence': dict(EVIDENCE), 'banks': {}}
    stopped = False
    try:
        payload = client.read_version()
        if payload != APP_VERSION:
            raise ProtocolError('unexpected app version payload')
        manifest['version'] = {'status': 'ok', 'ascii': payload.decode('ascii'), 'hex': payload.hex()}
    except (OSError, ProtocolError) as exc:
        manifest['version'] = _failure(exc)
        stopped = True
    aggregate = bytearray()
    logical_base = 0
    for group, bank in BANKS.items():
        block_rows, raw = [], bytearray()
        for index in range(bank.count):
            offset = index * bank.size
            row = {'index': index, 'bank_offset': offset, 'logical_offset': logical_base + offset,
                   'live_ram_address': bank.live_base + offset, 'expected_size': bank.size,
                   'packed_bank_offset': None, 'packed_aggregate_offset': None,
                   'actual_size': 0, 'sha256': None}
            if stopped:
                row.update(status='not_attempted', reason='stopped at prior failure')
            else:
                try:
                    block = client.read_block(group, index)
                    if not isinstance(block, bytes) or len(block) != bank.size:
                        raise ProtocolError('client returned invalid block payload')
                except (OSError, ProtocolError) as exc:
                    row.update(_failure(exc))
                    stopped = True
                else:
                    row.update(status='ok', actual_size=len(block), sha256=sha256(block),
                               packed_bank_offset=len(raw), packed_aggregate_offset=len(aggregate))
                    raw.extend(block)
                    aggregate.extend(block)
            block_rows.append(row)
        name = f'bank-{group:02x}.bin'
        (root / name).write_bytes(raw)
        expected_size = bank.count * bank.size
        manifest['banks'][f'{group:02x}'] = {**file_metadata(name, raw), 'expected_size': expected_size,
                                             'complete': len(raw) == expected_size, 'blocks': block_rows,
                                             'static_read_evidence': bank.evidence}
        logical_base += expected_size
    (root / 'all-banks.bin').write_bytes(aggregate)
    manifest['complete'] = not stopped
    manifest['aggregate'] = {**file_metadata('all-banks.bin', aggregate), 'expected_size': logical_base,
                             'complete': len(aggregate) == logical_base}
    (root / 'manifest.json').write_text(json_text(manifest), encoding='utf-8')
    return manifest
