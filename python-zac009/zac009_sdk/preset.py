"""Preset backup / export / import / diff / rollback helpers (no device I/O)."""
import base64
import hashlib
import json
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

from .errors import ValidationError

BLOCK_SIZE = 296
BLOCK_COUNT = 10
BANK_SIZE = BLOCK_SIZE * BLOCK_COUNT  # 2960
RECORD_SIZE = 8


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def _validate_bank(data, name='bank'):
    if not isinstance(data, (bytes, bytearray)) or len(data) != BANK_SIZE:
        raise ValidationError(f'{name} must be exactly {BANK_SIZE} bytes (10 x 296)')
    return bytes(data)


def export_preset(bank_bytes):
    """Validate and return raw preset bytes (no I/O)."""
    return _validate_bank(bank_bytes, 'preset')


def import_preset(data):
    """Validate imported preset bytes (2960 bytes, 10 blocks)."""
    return _validate_bank(data, 'imported preset')


def read_preset_file(path):
    return import_preset(Path(path).read_bytes())


def write_preset_file(path, bank_bytes, *, overwrite=False):
    data = export_preset(bank_bytes)
    target = Path(path)
    if target.exists() and not overwrite:
        raise FileExistsError(f'refusing to overwrite existing file: {target}')
    target.write_bytes(data)
    return target


@dataclass(frozen=True)
class PresetBackup:
    raw: bytes
    sha256: str
    block_sha256: tuple
    metadata: dict

    def to_manifest(self):
        return {
            'schema': 'zac009-sdk-preset-backup-v1',
            'size': len(self.raw),
            'sha256': self.sha256,
            'block_sha256': list(self.block_sha256),
            'block_size': BLOCK_SIZE,
            'blocks': BLOCK_COUNT,
            'metadata': self.metadata,
        }

    def to_dict(self):
        out = self.to_manifest()
        out['raw_base64'] = base64.b64encode(self.raw).decode('ascii')
        return out


def make_backup(bank_bytes, *, source='caller-supplied bytes', metadata=None):
    data = _validate_bank(bank_bytes)
    meta = {
        'created_utc': datetime.now(timezone.utc).isoformat(),
        'source': source,
    }
    if metadata:
        meta.update(metadata)
    block_hashes = tuple(sha256(data[i * BLOCK_SIZE:(i + 1) * BLOCK_SIZE])
                         for i in range(BLOCK_COUNT))
    return PresetBackup(raw=data, sha256=sha256(data),
                        block_sha256=block_hashes, metadata=meta)


def write_backup(directory, bank_bytes, *, name='bank-04', source='caller-supplied bytes', metadata=None):
    """Write `<name>.bin` and `<name>.json` into an existing directory."""
    backup = make_backup(bank_bytes, source=source, metadata=metadata)
    root = Path(directory)
    if not root.is_dir():
        raise FileNotFoundError(f'backup directory does not exist: {root}')
    bin_path = root / f'{name}.bin'
    json_path = root / f'{name}.json'
    if bin_path.exists() or json_path.exists():
        raise FileExistsError('backup file already exists')
    bin_path.write_bytes(backup.raw)
    json_path.write_text(json.dumps(backup.to_manifest(), indent=2, sort_keys=True) + '\n',
                         encoding='utf-8')
    return backup


def diff_banks(old, new):
    """Return one entry per changed byte with block/record/offset context."""
    old = _validate_bank(old, 'old bank')
    new = _validate_bank(new, 'new bank')
    changes = []
    for offset, (a, b) in enumerate(zip(old, new)):
        if a == b:
            continue
        block, within_block = divmod(offset, BLOCK_SIZE)
        record, within_record = divmod(within_block, RECORD_SIZE)
        rec_start = offset - within_record
        changes.append({
            'bank_offset': offset,
            'block': block,
            'block_offset': within_block,
            'record': record,
            'record_offset': within_record,
            'old_hex': f'{a:02x}',
            'new_hex': f'{b:02x}',
            'old_record_hex': old[rec_start:rec_start + RECORD_SIZE].hex(),
            'new_record_hex': new[rec_start:rec_start + RECORD_SIZE].hex(),
        })
    return changes


def diff_records(old, new):
    """Group the byte diff by (block, record)."""
    grouped = {}
    for change in diff_banks(old, new):
        key = (change['block'], change['record'])
        entry = grouped.setdefault(key, {
            'block': change['block'], 'record': change['record'],
            'byte_offsets': [], 'old_record_hex': change['old_record_hex'],
            'new_record_hex': change['new_record_hex'],
        })
        entry['byte_offsets'].append(change['record_offset'])
    return list(grouped.values())


def diff_blocks(old, new):
    old = _validate_bank(old, 'old bank')
    new = _validate_bank(new, 'new bank')
    rows = []
    for block in range(BLOCK_COUNT):
        a = old[block * BLOCK_SIZE:(block + 1) * BLOCK_SIZE]
        b = new[block * BLOCK_SIZE:(block + 1) * BLOCK_SIZE]
        if a != b:
            rows.append({'block': block, 'old_sha256': sha256(a), 'new_sha256': sha256(b)})
    return rows


def plan_rollback(current, backup):
    """Return record payloads needed to restore `current` to `backup`."""
    current = _validate_bank(current, 'current bank')
    backup = _validate_bank(backup, 'backup bank')
    plan = []
    for change in diff_records(current, backup):
        block, record = change['block'], change['record']
        start = block * BLOCK_SIZE + record * RECORD_SIZE
        plan.append({
            'block': block,
            'record': record,
            'current_payload': current[start:start + RECORD_SIZE],
            'target_payload': backup[start:start + RECORD_SIZE],
        })
    return plan


def restore_from_backup(current, backup):
    """Restore only changed records (circular) from backup without device I/O."""
    current = _validate_bank(current, 'current bank')
    backup = _validate_bank(backup, 'backup bank')
    out = bytearray(current)
    for change in plan_rollback(current, backup):
        block, record = change['block'], change['record']
        start = block * BLOCK_SIZE + record * RECORD_SIZE
        out[start:start + RECORD_SIZE] = change['target_payload']
    restored = bytes(out)
    if diff_banks(restored, backup):
        raise ValidationError('rollback did not restore backup bytes')
    return restored
