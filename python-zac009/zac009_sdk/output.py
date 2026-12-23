"""Output r31 (offset 0xF8) helpers: enable, level, time, flag6."""
import struct
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import ParamValue, default_parameter_map, require_write_permission, validate_range
from .time_alignment import decode_time

R31_OFFSET = 248
R31_RECORD = 31
RECORD_SIZE = 8


@dataclass(frozen=True)
class OutputLevel:
    raw: int
    physical: float
    display: str
    gain_db_hypothesis: float
    gain_display_hypothesis: str
    confidence: str
    hypothesis: str

    def to_param_value(self):
        return ParamValue(raw=self.raw, physical=self.physical, display=self.display,
                          confidence=self.confidence, unit='panel level', hypothesis=self.hypothesis)

    def to_dict(self):
        return {'raw': self.raw, 'physical': self.physical, 'display': self.display,
                'gain_db_hypothesis': self.gain_db_hypothesis,
                'gain_display_hypothesis': self.gain_display_hypothesis,
                'confidence': self.confidence, 'hypothesis': self.hypothesis}


@dataclass(frozen=True)
class OutputState:
    record: bytes
    enable: ParamValue
    level: OutputLevel
    time: ParamValue
    flag6: ParamValue
    ver7: ParamValue
    pad1: bytes

    def to_dict(self):
        return {'record': self.record.hex(), 'enable': self.enable.to_dict(),
                'level': self.level.to_dict(), 'time': self.time.to_dict(),
                'flag6': self.flag6.to_dict(), 'ver7': self.ver7.to_dict(),
                'pad1': self.pad1.hex()}


def make_output_level(raw, pmap=None):
    pmap = pmap or default_parameter_map()
    meta = pmap.meta('r31.level')
    panel = round(raw / 10.0, 2)
    gain_db = round(raw * 0.1 - 60.0, 2)
    return OutputLevel(
        raw=raw,
        physical=panel,
        display=f'{panel:.1f}',
        gain_db_hypothesis=gain_db,
        gain_display_hypothesis=f'{gain_db:.1f} dB',
        confidence=meta.confidence,
        hypothesis=meta.hypothesis,
    )


def _decode_record(block_or_record, pmap):
    if not isinstance(block_or_record, (bytes, bytearray)):
        raise ValidationError('output input must be bytes')
    data = bytes(block_or_record)
    if len(data) == 296:
        data = data[R31_OFFSET:R31_OFFSET + 8]
    elif len(data) != RECORD_SIZE:
        raise ValidationError('expected r31 record (8 bytes) or Bank04 block (296 bytes)')
    enable_raw = data[0]
    pad1 = data[1:2]
    level_raw = struct.unpack_from('<H', data, 2)[0]
    time_raw = struct.unpack_from('<H', data, 4)[0]
    flag6_raw = data[6]
    ver7_raw = data[7]
    enable_meta = pmap.meta('r31.enable')
    flag_meta = pmap.meta('r31.flag6')
    ver_meta = pmap.meta('r31.ver7')
    return OutputState(
        record=data,
        enable=ParamValue(raw=enable_raw, physical=bool(enable_raw), display='on' if enable_raw else 'off',
                          confidence=enable_meta.confidence, unit=None, hypothesis=enable_meta.hypothesis),
        level=make_output_level(level_raw, pmap),
        time=decode_time(time_raw),
        flag6=ParamValue(raw=flag6_raw, physical=None, display=f'flag6={flag6_raw}',
                         confidence=flag_meta.confidence, unit=None, hypothesis=flag_meta.hypothesis),
        ver7=ParamValue(raw=ver7_raw, physical=None, display=str(ver7_raw),
                        confidence=ver_meta.confidence, unit=None, hypothesis=ver_meta.hypothesis),
        pad1=pad1,
    )


def decode_output(block_or_record, pmap=None):
    return _decode_record(block_or_record, pmap or default_parameter_map())


def patch_r31(old_record, field, value):
    """Pure encoder: patch one r31 field, preserving all other bytes."""
    if not isinstance(old_record, (bytes, bytearray)) or len(old_record) != RECORD_SIZE:
        raise ValidationError('r31 record must be exactly 8 bytes')
    pmap = default_parameter_map()
    field_map = {
        'enable': 'r31.enable',
        'level': 'r31.level',
        'time': 'r31.time',
        'flag6': 'r31.flag6',
    }
    field_id = field_map.get(field)
    if field_id is None:
        raise ValidationError(f'unknown r31 field: {field}')
    meta = pmap.meta(field_id)
    validate_range(meta, value)
    out = bytearray(old_record)
    if meta.size == 1:
        out[meta.offset] = value
    else:
        struct.pack_into('<H', out, meta.offset, value)
    return bytes(out)


class OutputControl:
    """Read/encode r31; patching is gated behind Experimental Mode."""

    def __init__(self, block_or_record, *, experimental=False, risk_acknowledged=False, pmap=None):
        self.pmap = pmap or default_parameter_map()
        data = bytes(block_or_record)
        if len(data) == 296:
            self._block = data
            self._record = data[R31_OFFSET:R31_OFFSET + 8]
        elif len(data) == RECORD_SIZE:
            self._block = None
            self._record = data
        else:
            raise ValidationError('expected r31 record (8 bytes) or Bank04 block (296 bytes)')
        self.experimental = experimental
        self.risk_acknowledged = risk_acknowledged

    def read(self):
        return decode_output(self._record, self.pmap)

    def _patch(self, field, value, experimental, risk_acknowledged):
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        field_id = {'enable': 'r31.enable', 'level': 'r31.level',
                    'time': 'r31.time', 'flag6': 'r31.flag6'}[field]
        meta = self.pmap.meta(field_id)
        require_write_permission(meta, experimental=exp, risk_acknowledged=risk)
        new_record = patch_r31(self._record, field, value)
        if self._block is not None:
            return self._block[:R31_OFFSET] + new_record + self._block[R31_OFFSET + 8:]
        return new_record

    def set_enable(self, value, *, experimental=None, risk_acknowledged=None):
        if type(value) is bool:
            value = int(value)
        return self._patch('enable', value, experimental, risk_acknowledged)

    def set_level(self, raw, *, experimental=None, risk_acknowledged=None):
        return self._patch('level', raw, experimental, risk_acknowledged)

    def set_level_db_candidate(self, db, *, experimental=None, risk_acknowledged=None):
        raw = int(round((db + 60.0) * 10.0))
        return self._patch('level', raw, experimental, risk_acknowledged)

    def set_time_raw(self, raw, *, experimental=None, risk_acknowledged=None):
        return self._patch('time', raw, experimental, risk_acknowledged)

    def set_flag6(self, value, *, experimental=None, risk_acknowledged=None):
        return self._patch('flag6', value, experimental, risk_acknowledged)
