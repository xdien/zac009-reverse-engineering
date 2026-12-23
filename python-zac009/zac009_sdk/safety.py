"""Safety Layer: validation, backup, verified write, diff and rollback.

Policy highlights:
  * Only group 4 (Bank04), slot 0, blocks 0..9, records 0..0x24, 8-byte
    payloads are writable.  Group 3 / Bank03 has no audio-control API.
  * Writes require Experimental Mode + explicit risk acknowledgement.
  * A full Bank04 snapshot (plus globals metadata when available) is read
    before writing; the live baseline must still match that snapshot before
    any write frame is sent.
  * A ACK is verified by the transport (type 0x51, echo, length 0, XOR, AA);
    the record is read back and a binary diff must show only the expected
    record bytes changed.  Unexpected diffs trigger rollback or
    ``RecoveryRequiredError``.
  * No automatic retry after timeout/failure; the session is marked faulted.
  * The EEPROM flush is asynchronous: RAM readback does not prove persistence.
"""
from dataclasses import dataclass
from datetime import datetime, timezone

from zac009 import APP_VERSION

from . import preset as _preset
from .errors import (BackupMismatchError, Bank03ControlError, ExperimentalGateError,
                     FaultedSessionError, RecoveryRequiredError, SafetyViolation,
                     UnexpectedDiffError, ValidationError)

BLOCK_COUNT = 10
BLOCK_SIZE = 296
RECORD_SIZE = 8
RECORDS_PER_BLOCK = 37  # 0..0x24
R33_RECORD = 0x21
R33_CONSERVATIVE_VALUES = {0x00, 0x64}
R33_EXPERIMENTAL_RANGE = range(0, 101)

DIAGNOSTIC_BANK03_META = {
    'confidence': 'unverified-data',
    'evidence': [
        'bank03-analysis.md: group 3 layout/labels are unverified-data',
        'parameter-map.json: bank03.records, usart2 "not sent (group 3 disabled)"',
    ],
    'audio_control': False,
    'excluded_from_default_pipeline': True,
    'note': ('Raw diagnostic read only. Bank03 is NOT part of the audio-control API; '
             'no write API exists and Safety Layer rejects group 3 writes.'),
}


def validate_write_target(group, block, record, payload, *, slot=0):
    """Reject anything outside group 4 / block 0..9 / record 0..36 / 8 bytes."""
    if type(slot) is not int or slot != 0:
        raise SafetyViolation('only slot 0 (live preset) is allowed')
    if type(group) is not int:
        raise SafetyViolation('group must be an integer')
    if group == 3:
        raise Bank03ControlError('Bank03 (group 3) has no audio-control write API')
    if group != 4:
        raise SafetyViolation(f'only group 4 (Bank04) is writable; group {group} rejected')
    if type(block) is not int or not 0 <= block < BLOCK_COUNT:
        raise SafetyViolation(f'block index outside 0..9: {block!r}')
    if type(record) is not int or not 0 <= record <= 0x24:
        raise SafetyViolation(f'record index outside 0..0x24: {record!r}')
    if not isinstance(payload, (bytes, bytearray)) or len(payload) != RECORD_SIZE:
        raise SafetyViolation('payload must be exactly 8 bytes')
    return True


def validate_payload_policy(record, payload, *, allow_experimental_values=False):
    """Conservative value policy for r33; R33 0x32 only via experimental flag."""
    if not isinstance(payload, (bytes, bytearray)) or len(payload) != 8:
        raise SafetyViolation('payload must be exactly 8 bytes')
    if record == R33_RECORD:
        allowed = R33_EXPERIMENTAL_RANGE if allow_experimental_values else R33_CONSERVATIVE_VALUES
        for i, byte in enumerate(payload):
            if byte not in allowed:
                raise SafetyViolation(
                    f'r33 byte {i} = 0x{byte:02x} outside '
                    f'{"0..100 experimental" if allow_experimental_values else "0x00/0x64 conservative"} policy')
    return True


@dataclass(frozen=True)
class BackupSnapshot:
    bank04: bytes
    sha256: str
    block_sha256: tuple
    version: bytes
    globals_raw: bytes | None
    globals_status: dict
    mode: int | None
    metadata: dict

    def block(self, index):
        if type(index) is not int or not 0 <= index < BLOCK_COUNT:
            raise ValidationError('block index must be 0..9')
        return self.bank04[index * BLOCK_SIZE:(index + 1) * BLOCK_SIZE]

    def record(self, block, record):
        if type(record) is not int or not 0 <= record <= 0x24:
            raise ValidationError('record index must be 0..0x24')
        start = block * BLOCK_SIZE + record * RECORD_SIZE
        return self.bank04[start:start + RECORD_SIZE]

    def to_manifest(self):
        return {
            'schema': 'zac009-sdk-safety-backup-v1',
            'size': len(self.bank04),
            'sha256': self.sha256,
            'block_sha256': list(self.block_sha256),
            'version_ascii': self.version.decode('ascii', 'replace'),
            'version_hex': self.version.hex(),
            'globals_raw_hex': self.globals_raw.hex() if self.globals_raw is not None else None,
            'globals_status': self.globals_status,
            'mode': self.mode,
            'metadata': self.metadata,
        }


def verify_backup_integrity(backup):
    if not isinstance(backup, BackupSnapshot):
        raise ValidationError('backup must be a BackupSnapshot')
    if len(backup.bank04) != BLOCK_COUNT * BLOCK_SIZE:
        raise ValidationError('backup bank length is not 2960 bytes')
    if _preset.sha256(backup.bank04) != backup.sha256:
        raise BackupMismatchError('backup SHA-256 mismatch')
    for i in range(BLOCK_COUNT):
        if _preset.sha256(backup.block(i)) != backup.block_sha256[i]:
            raise BackupMismatchError(f'backup block {i} SHA-256 mismatch')
    return True


class SafetyLayer:
    def __init__(self, transport, *, experimental=False, risk_acknowledged=False,
                 allow_experimental_values=False, expected_version=APP_VERSION, address=None):
        self.transport = transport
        self.experimental = bool(experimental)
        self.risk_acknowledged = bool(risk_acknowledged)
        self.allow_experimental_values = bool(allow_experimental_values)
        self.expected_version = expected_version
        self.address = address
        self._faulted = False
        self._recovery_required = False
        self._last_error = None
        self.last_result = None

    # ---- status --------------------------------------------------------
    @property
    def faulted(self):
        return self._faulted

    @property
    def recovery_required(self):
        return self._recovery_required

    @property
    def last_error(self):
        return self._last_error

    def _require_gate(self, experimental=None, risk_acknowledged=None):
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        if not exp:
            raise ExperimentalGateError('Experimental Mode (experimental=True) is required for writes')
        if not risk:
            raise ExperimentalGateError('explicit risk acknowledgement (risk_acknowledged=True) is required for unverified writes')

    def _require_operable(self):
        if self._recovery_required:
            raise RecoveryRequiredError(
                'RECOVERY_REQUIRED: previous rollback failed; follow recovery_plan() and do not send blind writes')
        if self._faulted:
            raise FaultedSessionError(
                'session faulted; no retry; reopen/reset transport and read back/compare before writing')

    # ---- reads ---------------------------------------------------------
    def read_version(self):
        version = self.transport.read_version()
        if version != self.expected_version:
            raise SafetyViolation(f'unexpected firmware version: {version!r}')
        return version

    def _read_block_checked(self, block):
        if type(block) is not int or not 0 <= block < BLOCK_COUNT:
            raise SafetyViolation('block index outside 0..9')
        data = self.transport.read_block(4, block)
        if not isinstance(data, (bytes, bytearray)) or len(data) != BLOCK_SIZE:
            raise SafetyViolation(f'device returned invalid block size for block {block}')
        return bytes(data)

    def _read_full_bank(self):
        return b''.join(self._read_block_checked(i) for i in range(BLOCK_COUNT))

    def _read_globals_optional(self):
        if not hasattr(self.transport, 'read_globals'):
            return None, {'status': 'unavailable', 'reason': 'transport has no read_globals'}
        try:
            result = self.transport.read_globals()
        except Exception as exc:  # metadata is best-effort; never hide as success
            return None, {'status': 'failed', 'error_type': type(exc).__name__, 'error': str(exc)}
        if not isinstance(result, dict):
            return None, {'status': 'failed', 'error': 'unexpected read_globals return'}
        if result.get('status') != 'ok':
            return None, result
        parts = [result.get('G0'), result.get('G1'), result.get('G2')]
        if any(not isinstance(p, (bytes, bytearray)) or len(p) != 8 for p in parts):
            return None, {'status': 'failed', 'error': 'G0/G1/G2 must each be 8 bytes'}
        return b''.join(bytes(p) for p in parts), {'status': 'ok'}

    def backup(self, *, label='pre-write'):
        version = self.read_version()
        bank = self._read_full_bank()
        globals_raw, globals_status = self._read_globals_optional()
        mode = globals_raw[0] if globals_raw is not None else None
        metadata = {
            'label': label,
            'created_utc': datetime.now(timezone.utc).isoformat(),
            'address': self.address,
            'version_ascii': version.decode('ascii', 'replace'),
            'mode': mode,
        }
        backup = BackupSnapshot(
            bank04=bank,
            sha256=_preset.sha256(bank),
            block_sha256=tuple(_preset.sha256(bank[i * BLOCK_SIZE:(i + 1) * BLOCK_SIZE])
                               for i in range(BLOCK_COUNT)),
            version=version,
            globals_raw=globals_raw,
            globals_status=globals_status,
            mode=mode,
            metadata=metadata,
        )
        verify_backup_integrity(backup)
        return backup

    def assert_baseline(self, backup):
        """Require live version/bank/globals to still match the snapshot."""
        verify_backup_integrity(backup)
        version = self.read_version()
        if version != backup.version:
            raise BackupMismatchError('firmware version changed since backup')
        current_bank = self._read_full_bank()
        if current_bank != backup.bank04:
            diff = _preset.diff_banks(backup.bank04, current_bank)
            raise BackupMismatchError(f'live Bank04 no longer matches backup ({len(diff)} byte diffs)')
        if backup.globals_raw is not None:
            current_globals, status = self._read_globals_optional()
            if status.get('status') != 'ok' or current_globals != backup.globals_raw:
                raise BackupMismatchError('live G0/G1/G2 no longer matches backup')
        elif backup.mode is not None:
            raise BackupMismatchError('backup mode present without globals snapshot')
        return True

    # ---- writes --------------------------------------------------------
    def write_record(self, *, block, record, payload, backup=None, expected_old_record=None,
                     experimental=None, risk_acknowledged=None,
                     allow_experimental_values=None, note=''):
        """Write one 8-byte record with backup, baseline verification and diff."""
        self._require_gate(experimental, risk_acknowledged)
        self._require_operable()
        if not isinstance(payload, (bytes, bytearray)) or len(payload) != RECORD_SIZE:
            raise SafetyViolation('payload must be exactly 8 bytes')
        payload = bytes(payload)
        validate_write_target(4, block, record, payload)
        allow_exp = self.allow_experimental_values if allow_experimental_values is None else allow_experimental_values
        validate_payload_policy(record, payload, allow_experimental_values=allow_exp)

        active_backup = backup if backup is not None else self.backup(label='auto-before-write')
        verify_backup_integrity(active_backup)
        # Must re-read and compare live state; version/mode checks alone are not enough.
        self.assert_baseline(active_backup)

        old_block = active_backup.block(block)
        old_record = active_backup.record(block, record)
        if expected_old_record is not None:
            if not isinstance(expected_old_record, (bytes, bytearray)) or len(expected_old_record) != 8:
                raise ValidationError('expected_old_record must be exactly 8 bytes')
            if bytes(expected_old_record) != old_record:
                raise BackupMismatchError(
                    f'baseline record mismatch: expected {bytes(expected_old_record).hex()}, '
                    f'device has {old_record.hex()}')

        record_start = record * RECORD_SIZE
        expected_block = old_block[:record_start] + payload + old_block[record_start + RECORD_SIZE:]

        try:
            ack = self.transport.write_record(4, block, record, payload)
        except Exception as exc:
            self._faulted = True
            self._last_error = exc
            # No retry; the write outcome is unknown.
            raise

        try:
            readback = self._read_block_checked(block)
        except Exception as exc:
            self._faulted = True
            self._last_error = exc
            raise FaultedSessionError(
                f'ACK received but readback failed ({type(exc).__name__}: {exc}); state unknown') from exc

        if readback != expected_block:
            unexpected = self._compare_blocks(expected_block, readback)
            rolled_back, rollback_error = self._rollback_one_record(
                active_backup, block, record)
            result = {
                'status': 'unexpected_diff_rolled_back' if rolled_back else 'RECOVERY_REQUIRED',
                'block': block, 'record': record,
                'expected_record_hex': payload.hex(),
                'readback_record_hex': readback[record_start:record_start + 8].hex(),
                'unexpected_diffs': unexpected,
                'rolled_back': rolled_back,
                'rollback_error': rollback_error,
                'backup': active_backup.to_manifest(),
            }
            self.last_result = result
            if rolled_back:
                raise UnexpectedDiffError(
                    f'unexpected diff after write; rolled back to baseline: {unexpected[:4]}')
            self._recovery_required = True
            self._faulted = True
            raise RecoveryRequiredError(
                f'RECOVERY_REQUIRED: unexpected diff and rollback failed: {rollback_error}')

        block_diff = self._compare_blocks(old_block, readback)
        result = {
            'status': 'verified',
            'block': block,
            'record': record,
            'old_record_hex': old_record.hex(),
            'new_record_hex': payload.hex(),
            'readback_record_hex': readback[record_start:record_start + 8].hex(),
            'ack': ack,
            'diff': block_diff,
            'diff_within_expected_record': all(
                d['offset'] >= record_start and d['offset'] < record_start + RECORD_SIZE
                for d in block_diff),
            'block_sha256_before': _preset.sha256(old_block),
            'block_sha256_after': _preset.sha256(readback),
            'backup': active_backup.to_manifest(),
            'persisted_verified': False,
            'persistence_note': (
                'Write updates RAM/active preset immediately; EEPROM flush is asynchronous. '
                'Readback proves RAM only, not persistence. Power loss before flush may lose the change.'),
            'note': note,
        }
        self.last_result = result
        return result

    @staticmethod
    def _compare_blocks(old_block, new_block):
        diffs = []
        for offset, (a, b) in enumerate(zip(old_block, new_block)):
            if a != b:
                diffs.append({'offset': offset, 'old': f'{a:02x}', 'new': f'{b:02x}',
                              'record': offset // RECORD_SIZE, 'record_offset': offset % RECORD_SIZE})
        return diffs

    def _rollback_one_record(self, backup, block, record, *, expected_block=None):
        """Write back one record and verify the block readback.

        ``expected_block`` is the full block expected after this single record
        restore.  ``write_record``'s unexpected-diff path leaves it unset: the
        whole block must then match the backup (only this record may differ).
        ``rollback`` passes the block state with earlier records already
        restored, so several differing records inside one block can be
        restored one by one without a false "still differs" failure; the
        caller still verifies full diff-zero at the end.
        """
        record_start = record * RECORD_SIZE
        target = backup.block(block) if expected_block is None else expected_block
        target_record = backup.record(block, record)
        try:
            ack = self.transport.write_record(4, block, record, target_record)
            readback = self._read_block_checked(block)
        except Exception as exc:
            return False, f'{type(exc).__name__}: {exc}'
        if readback != target:
            diffs = self._compare_blocks(target, readback)
            return False, f'rollback readback still differs ({len(diffs)} bytes)'
        return True, {'ack': ack, 'block_sha256_after': _preset.sha256(readback)}

    def rollback(self, backup, *, blocks=None, experimental=None, risk_acknowledged=None):
        """Restore differing records from backup; verify diff zero."""
        self._require_gate(experimental, risk_acknowledged)
        if self._recovery_required:
            raise RecoveryRequiredError('RECOVERY_REQUIRED; see recovery_plan()')
        verify_backup_integrity(backup)
        live_version = self.read_version()
        if live_version != backup.version:
            raise BackupMismatchError(
                f'backup firmware version {backup.version!r} does not match live device '
                f'version {live_version!r}')
        block_list = list(range(BLOCK_COUNT)) if blocks is None else list(blocks)
        for b in block_list:
            if type(b) is not int or not 0 <= b < BLOCK_COUNT:
                raise SafetyViolation('block index outside 0..9')
        writes = []
        for block in block_list:
            try:
                current = self._read_block_checked(block)
            except Exception as exc:
                self._faulted = True
                raise FaultedSessionError(f'rollback read failed: {exc}') from exc
            target_block = backup.block(block)
            if current == target_block:
                continue
            working = bytearray(current)
            for record in range(RECORDS_PER_BLOCK):
                start = record * RECORD_SIZE
                current_record = bytes(working[start:start + RECORD_SIZE])
                target_record = target_block[start:start + RECORD_SIZE]
                if current_record == target_record:
                    continue
                expected_block = bytes(working[:start] + target_record +
                                       working[start + RECORD_SIZE:])
                ok, info = self._rollback_one_record(
                    backup, block, record, expected_block=expected_block)
                if not ok:
                    self._recovery_required = True
                    self._faulted = True
                    raise RecoveryRequiredError(
                        f'RECOVERY_REQUIRED: rollback failed at block {block} record {record}: {info}')
                working[start:start + RECORD_SIZE] = target_record
                writes.append({'block': block, 'record': record,
                               'from_hex': current_record.hex(),
                               'to_hex': target_record.hex()})
        # Final diff-zero verification across requested blocks (and full bank if all).
        final = self._read_full_bank() if blocks is None else b''.join(
            self._read_block_checked(b) for b in block_list)
        if blocks is None:
            diffs = _preset.diff_banks(backup.bank04, final)
        else:
            diffs = []
            for i, b in enumerate(block_list):
                diffs.extend(self._compare_blocks(backup.block(b), final[i * BLOCK_SIZE:(i + 1) * BLOCK_SIZE]))
        if diffs:
            self._recovery_required = True
            self._faulted = True
            raise RecoveryRequiredError(f'RECOVERY_REQUIRED: diff after rollback: {diffs[:4]}')
        result = {
            'status': 'restored',
            'blocks': block_list,
            'writes': writes,
            'diff_zero': True,
            'block_sha256': [_preset.sha256(backup.block(b)) for b in block_list],
            'persisted_verified': False,
            'persistence_note': 'Rollback restores RAM; EEPROM persistence is asynchronous and unverified.',
        }
        self.last_result = result
        return result

    def verify_diff_zero(self, backup, *, blocks=None):
        verify_backup_integrity(backup)
        self.read_version()
        if blocks is None:
            current = self._read_full_bank()
            return not _preset.diff_banks(backup.bank04, current)
        for b in blocks:
            if self._read_block_checked(b) != backup.block(b):
                return False
        return True

    def recovery_plan(self, backup=None):
        return {
            'status': 'RECOVERY_REQUIRED' if self._recovery_required else 'recovery_guidance',
            'faulted': self._faulted,
            'last_error': None if self._last_error is None else
                          f'{type(self._last_error).__name__}: {self._last_error}',
            'steps': [
                'No retry: do NOT send further write commands blindly; no automatic retry.',
                'Reopen/reset the transport session (e.g. MockTransport.reset_session or close/reopen hidraw).',
                'Verify A2/09/04 == MLPH-EV1.03 on the new session.',
                'Read all Bank04 blocks and diff against the backup snapshot.',
                'If only the intended record differs, use rollback(backup) to restore it; verify readback.',
                'If unexpected records/bytes differ or any read/ACK fails, stop and inspect offline.',
                'Remember EEPROM flush is asynchronous; RAM readback does not prove persistence.',
            ],
            'backup_sha256': backup.sha256 if backup is not None else None,
        }


def diagnostic_read_bank03_raw(transport, block=0):
    """Explicitly flagged diagnostic read of Bank03; never audio control."""
    if type(block) is not int or not 0 <= block < 5:
        raise ValidationError('Bank03 block index must be 0..4')
    version = transport.read_version()
    if version != APP_VERSION:
        raise SafetyViolation('unexpected firmware version before diagnostic read')
    data = transport.read_block(3, block)
    if not isinstance(data, (bytes, bytearray)) or len(data) != 288:
        raise SafetyViolation('invalid Bank03 block payload size')
    return {
        'diagnostic_only': True,
        'group': 3,
        'block': block,
        'size': 288,
        'data': bytes(data),
        'data_hex': bytes(data).hex(),
        **DIAGNOSTIC_BANK03_META,
    }
