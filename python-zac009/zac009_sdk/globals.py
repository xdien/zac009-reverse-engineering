"""Globals G0/G1/G2 (3 x 8 bytes) decode/encode with RMW preservation."""
import struct
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import ParamValue, default_parameter_map, require_write_permission, validate_range

G0_SIZE = G1_SIZE = G2_SIZE = 8
GLOBALS_SIZE = 24


@dataclass(frozen=True)
class G0State:
    raw: bytes
    mode: ParamValue
    unknown1: ParamValue
    flags: ParamValue
    field3: ParamValue
    reserved4_7: bytes

    def to_dict(self):
        return {'raw': self.raw.hex(), 'mode': self.mode.to_dict(),
                'unknown1': self.unknown1.to_dict(), 'flags': self.flags.to_dict(),
                'field3': self.field3.to_dict(), 'reserved4_7': self.reserved4_7.hex()}


@dataclass(frozen=True)
class G1State:
    raw: bytes
    level: ParamValue
    unknown2: ParamValue
    unknown3_4: bytes
    unknown5: ParamValue
    gate: ParamValue
    unknown7: ParamValue

    def to_dict(self):
        return {'raw': self.raw.hex(), 'level': self.level.to_dict(),
                'unknown2': self.unknown2.to_dict(), 'unknown3_4': self.unknown3_4.hex(),
                'unknown5': self.unknown5.to_dict(), 'gate': self.gate.to_dict(),
                'unknown7': self.unknown7.to_dict()}


@dataclass(frozen=True)
class G2State:
    raw: bytes

    def to_dict(self):
        return {'raw': self.raw.hex()}


def _u16(data, offset):
    return struct.unpack_from('<H', data, offset)[0]


def _check8(data, name):
    if not isinstance(data, (bytes, bytearray)) or len(data) != 8:
        raise ValidationError(f'{name} must be exactly 8 bytes')
    return bytes(data)


def decode_g0(data, pmap=None):
    data = _check8(data, 'G0')
    pmap = pmap or default_parameter_map()
    m = {fid: pmap.meta(fid) for fid in ('G0.mode', 'G0.unknown1', 'G0.flags', 'G0.field3')}
    return G0State(
        raw=data,
        mode=ParamValue(raw=data[0], physical=int(data[0]), display=str(data[0]),
                        confidence=m['G0.mode'].confidence, unit=None, hypothesis=m['G0.mode'].hypothesis),
        unknown1=ParamValue(raw=data[1], physical=None, display=f'0x{data[1]:02x}',
                            confidence=m['G0.unknown1'].confidence, unit=None, hypothesis=m['G0.unknown1'].hypothesis),
        flags=ParamValue(raw=data[2], physical=None, display=f'0x{data[2]:02x}',
                         confidence=m['G0.flags'].confidence, unit='bitmap', hypothesis=m['G0.flags'].hypothesis),
        field3=ParamValue(raw=data[3], physical=None, display=f'0x{data[3]:02x}',
                          confidence=m['G0.field3'].confidence, unit=None, hypothesis=m['G0.field3'].hypothesis),
        reserved4_7=data[4:8],
    )


def decode_g1(data, pmap=None):
    data = _check8(data, 'G1')
    pmap = pmap or default_parameter_map()
    m = {fid: pmap.meta(fid) for fid in ('G1.level', 'G1.unknown2', 'G1.unknown5',
                                         'G1.gate', 'G1.unknown7')}
    level_raw = _u16(data, 0)
    return G1State(
        raw=data,
        level=ParamValue(raw=level_raw, physical=float(level_raw),
                         display=str(level_raw), confidence=m['G1.level'].confidence,
                         unit='panel level', hypothesis=m['G1.level'].hypothesis),
        unknown2=ParamValue(raw=data[2], physical=None, display=f'0x{data[2]:02x}',
                            confidence=m['G1.unknown2'].confidence, unit=None, hypothesis=m['G1.unknown2'].hypothesis),
        unknown3_4=data[3:5],
        unknown5=ParamValue(raw=data[5], physical=None, display=f'0x{data[5]:02x}',
                            confidence=m['G1.unknown5'].confidence, unit=None, hypothesis=m['G1.unknown5'].hypothesis),
        gate=ParamValue(raw=data[6], physical=bool(data[6]), display='1' if data[6] else '0',
                        confidence=m['G1.gate'].confidence, unit=None, hypothesis=m['G1.gate'].hypothesis),
        unknown7=ParamValue(raw=data[7], physical=None, display=f'0x{data[7]:02x}',
                            confidence=m['G1.unknown7'].confidence, unit=None, hypothesis=m['G1.unknown7'].hypothesis),
    )


def decode_g2(data, pmap=None):
    data = _check8(data, 'G2')
    pmap = pmap or default_parameter_map()
    meta = pmap.meta('G2.raw')
    return G2State(raw=data)


def decode_globals(raw24, pmap=None):
    if not isinstance(raw24, (bytes, bytearray)) or len(raw24) != GLOBALS_SIZE:
        raise ValidationError('globals blob must be exactly 24 bytes (G0+G1+G2)')
    raw24 = bytes(raw24)
    pmap = pmap or default_parameter_map()
    return {'G0': decode_g0(raw24[0:8], pmap), 'G1': decode_g1(raw24[8:16], pmap),
            'G2': decode_g2(raw24[16:24], pmap)}


def patch_g0(old, field, value):
    old = _check8(old, 'G0')
    pmap = default_parameter_map()
    field_map = {'mode': ('G0.mode', 0, '<B'), 'flags': ('G0.flags', 2, '<B'),
                 'field3': ('G0.field3', 3, '<B')}
    if field not in field_map:
        raise ValidationError(f'unknown G0 field: {field}')
    meta_id, offset, fmt = field_map[field]
    meta = pmap.meta(meta_id)
    validate_range(meta, value)
    out = bytearray(old)
    struct.pack_into(fmt, out, offset, value)
    return bytes(out)


def patch_g1(old, field, value):
    old = _check8(old, 'G1')
    pmap = default_parameter_map()
    field_map = {'level': ('G1.level', 0, '<H'), 'gate': ('G1.gate', 6, '<B')}
    if field not in field_map:
        raise ValidationError(f'unknown G1 field: {field}')
    meta_id, offset, fmt = field_map[field]
    meta = pmap.meta(meta_id)
    validate_range(meta, value)
    out = bytearray(old)
    struct.pack_into(fmt, out, offset, value)
    return bytes(out)


def patch_g2(old, new_bytes):
    old = _check8(old, 'G2')
    if not isinstance(new_bytes, (bytes, bytearray)) or len(new_bytes) != 8:
        raise ValidationError('G2 replacement must be exactly 8 bytes')
    return bytes(new_bytes)


class G0Control:
    def __init__(self, data, *, experimental=False, risk_acknowledged=False):
        self.raw = _check8(data, 'G0')
        self.experimental = experimental
        self.risk_acknowledged = risk_acknowledged

    def read(self):
        return decode_g0(self.raw)

    def set(self, field, value, *, experimental=None, risk_acknowledged=None):
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        meta_id = {'mode': 'G0.mode', 'flags': 'G0.flags', 'field3': 'G0.field3'}[field]
        require_write_permission(default_parameter_map().meta(meta_id),
                                 experimental=exp, risk_acknowledged=risk)
        return patch_g0(self.raw, field, value)


class G1Control:
    def __init__(self, data, *, experimental=False, risk_acknowledged=False):
        self.raw = _check8(data, 'G1')
        self.experimental = experimental
        self.risk_acknowledged = risk_acknowledged

    def read(self):
        return decode_g1(self.raw)

    def set(self, field, value, *, experimental=None, risk_acknowledged=None):
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        meta_id = {'level': 'G1.level', 'gate': 'G1.gate'}[field]
        require_write_permission(default_parameter_map().meta(meta_id),
                                 experimental=exp, risk_acknowledged=risk)
        return patch_g1(self.raw, field, value)


class G2Control:
    def __init__(self, data, *, experimental=False, risk_acknowledged=False):
        self.raw = _check8(data, 'G2')
        self.experimental = experimental
        self.risk_acknowledged = risk_acknowledged

    def read(self):
        return decode_g2(self.raw)

    def set_raw(self, new_bytes, *, experimental=None, risk_acknowledged=None):
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        require_write_permission(default_parameter_map().meta('G2.raw'),
                                 experimental=exp, risk_acknowledged=risk)
        return patch_g2(self.raw, new_bytes)
