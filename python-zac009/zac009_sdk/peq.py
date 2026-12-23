"""31-band PEQ helpers for Bank04 r00..r30 (8 bytes per band)."""
import struct
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import ParamValue, UNVERIFIED_PEER, UNVERIFIED_DATA, default_parameter_map, require_write_permission, validate_range

BLOCK_SIZE = 296
RECORD_SIZE = 8
NUM_BANDS = 31
EQ_AREA_SIZE = NUM_BANDS * RECORD_SIZE  # 248 = 0xF8
GAIN_OFFSET_DB = 60.0
GAIN_STEP_DB = 0.1


def gain_raw_to_db(raw):
    """DCP680 hypothesis: display = raw*0.1 - 60.0 dB (600 -> 0.0 dB)."""
    return round(raw * GAIN_STEP_DB - GAIN_OFFSET_DB, 4)


def gain_db_to_raw(db):
    """Inverse of the DCP680 gain hypothesis, rounded to the raw 0.1 dB step."""
    raw = int(round((db + GAIN_OFFSET_DB) / GAIN_STEP_DB))
    if not 0 <= raw <= 0xFFFF:
        raise ValidationError(f'gain {db} dB maps outside u16 raw range')
    return raw


@dataclass(frozen=True)
class PEQBand:
    index: int
    record: bytes
    freq: ParamValue
    gain: ParamValue
    q: ParamValue
    pad: bytes

    def to_dict(self):
        return {'index': self.index, 'record': self.record.hex(),
                'freq': self.freq.to_dict(), 'gain': self.gain.to_dict(),
                'q': self.q.to_dict(), 'pad': self.pad.hex()}


def _decode_gain_value(raw, pmap):
    meta = pmap.meta('eq.gain')
    db = gain_raw_to_db(raw)
    return ParamValue(raw=raw, physical=db, display=f'{db:.1f} dB',
                      confidence=meta.confidence, unit='dB', hypothesis=meta.hypothesis)


def decode_band(record, index=None, pmap=None):
    """Decode one 8-byte PEQ record without changing the raw bytes."""
    if not isinstance(record, (bytes, bytearray)) or len(record) != RECORD_SIZE:
        raise ValidationError('PEQ record must be exactly 8 bytes')
    record = bytes(record)
    pmap = pmap or default_parameter_map()
    freq_raw, gain_raw, q_raw, pad0, pad1 = struct.unpack('<HHHBB', record)
    freq_meta = pmap.meta('eq.freq')
    q_meta = pmap.meta('eq.q')
    freq_val = ParamValue(raw=freq_raw, physical=freq_raw, display=f'{freq_raw} Hz',
                          confidence=freq_meta.confidence, unit='Hz', hypothesis=freq_meta.hypothesis)
    q_val = ParamValue(raw=q_raw, physical=None, display=str(q_raw),
                       confidence=q_meta.confidence, unit=None, hypothesis=q_meta.hypothesis)
    return PEQBand(index=index, record=record, freq=freq_val,
                   gain=_decode_gain_value(gain_raw, pmap), q=q_val,
                   pad=bytes((pad0, pad1)))


@dataclass(frozen=True)
class PEQBlock:
    """One 296-byte Bank04 block, read-only by default."""
    block: bytes
    experimental: bool = False
    risk_acknowledged: bool = False
    pmap: object = None

    def __post_init__(self):
        if not isinstance(self.block, (bytes, bytearray)) or len(self.block) != BLOCK_SIZE:
            raise ValidationError(f'Bank04 block must be exactly {BLOCK_SIZE} bytes')
        object.__setattr__(self, 'block', bytes(self.block))
        if self.pmap is None:
            object.__setattr__(self, 'pmap', default_parameter_map())

    def read_band(self, index):
        if type(index) is not int or not 0 <= index < NUM_BANDS:
            raise ValidationError('band index must be 0..30')
        return decode_band(self.block[index * 8:index * 8 + 8], index, self.pmap)

    def read_all(self):
        return [self.read_band(i) for i in range(NUM_BANDS)]

    def record(self, index):
        if type(index) is not int or not 0 <= index < NUM_BANDS:
            raise ValidationError('band index must be 0..30')
        return self.block[index * 8:index * 8 + 8]

    def patch(self, index, field, value, *, experimental=None, risk_acknowledged=None):
        """Return a new 296-byte block with only the requested 2 bytes changed."""
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        if type(index) is not int or not 0 <= index < NUM_BANDS:
            raise ValidationError('band index must be 0..30')
        field_id = {'freq': 'eq.freq', 'gain': 'eq.gain', 'q': 'eq.q'}.get(field)
        if field_id is None:
            raise ValidationError(f'unknown PEQ field: {field}')
        meta = self.pmap.meta(field_id)
        require_write_permission(meta, experimental=exp, risk_acknowledged=risk)
        validate_range(meta, value)
        offset = index * RECORD_SIZE
        new_record = patch_record(self.block[offset:offset + 8], field, value)
        return self.block[:offset] + new_record + self.block[offset + 8:]


def patch_record(old, field, value):
    """Pure encoder: patch one field in an 8-byte record and preserve the rest.

    This function performs no I/O and never grants write permission; callers
    must still pass the Experimental Mode / Safety Layer gate before using the
    result on a device.
    """
    if not isinstance(old, (bytes, bytearray)) or len(old) != RECORD_SIZE:
        raise ValidationError('PEQ record must be exactly 8 bytes')
    old = bytes(old)
    field_id = {'freq': 'eq.freq', 'gain': 'eq.gain', 'q': 'eq.q'}.get(field)
    if field_id is None:
        raise ValidationError(f'unknown PEQ field: {field}')
    pmap = default_parameter_map()
    meta = pmap.meta(field_id)
    validate_range(meta, value)
    out = bytearray(old)
    struct.pack_into('<H', out, meta.offset, value)
    return bytes(out)


def patch_block(block, index, field, value):
    """Pure helper to patch one band in a 296-byte block (no I/O)."""
    if not isinstance(block, (bytes, bytearray)) or len(block) != BLOCK_SIZE:
        raise ValidationError(f'Bank04 block must be exactly {BLOCK_SIZE} bytes')
    if type(index) is not int or not 0 <= index < NUM_BANDS:
        raise ValidationError('band index must be 0..30')
    offset = index * RECORD_SIZE
    new_record = patch_record(block[offset:offset + 8], field, value)
    return bytes(block[:offset]) + new_record + bytes(block[offset + 8:])
