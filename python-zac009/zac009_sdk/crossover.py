"""Crossover r32 (offset 0x100): HPF/LPF frequency, type, slope candidate."""
import struct
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import ParamValue, UNVERIFIED_PEER, default_parameter_map, require_write_permission, validate_range

R32_OFFSET = 256
R32_RECORD = 32
RECORD_SIZE = 8
TYPE_CANDIDATES = {0: 'Linkwitz-Riley', 1: 'Bessel', 2: 'Butterworth'}
SLOPE_NOTE = '0..6 enum candidate; DCP maps 7->6; exact dB/oct labels unverified-peer'
HYPOTHESIS = ('DCP680 r32 layout [u16 freq][u8 type 0..2][u8 slope] x2; '
              'type names and slope dB/oct mapping are hypotheses, not proven for ZAC-009')


def _type_value(raw, side, pmap):
    meta = pmap.meta(f'r32.{side}_type')
    candidate = TYPE_CANDIDATES.get(raw, 'unknown')
    return ParamValue(raw=raw, physical=candidate,
                      display=f'{raw} ({candidate})',
                      confidence=meta.confidence, unit=None, hypothesis=meta.hypothesis)


def _slope_value(raw, side, pmap):
    meta = pmap.meta(f'r32.{side}_slope')
    return ParamValue(raw=raw, physical=None, display=f'{raw} (slope enum)',
                      confidence=meta.confidence, unit=None, hypothesis=meta.hypothesis)


def _freq_value(raw, side, pmap):
    meta = pmap.meta(f'r32.{side}_freq')
    return ParamValue(raw=raw, physical=float(raw), display=f'{raw} Hz',
                      confidence=meta.confidence, unit='Hz', hypothesis=meta.hypothesis)


@dataclass(frozen=True)
class CrossoverState:
    record: bytes
    hpf_freq: ParamValue
    hpf_type: ParamValue
    hpf_slope: ParamValue
    lpf_freq: ParamValue
    lpf_type: ParamValue
    lpf_slope: ParamValue

    def to_dict(self):
        return {'record': self.record.hex(), **{name: getattr(self, name).to_dict()
                for name in ('hpf_freq', 'hpf_type', 'hpf_slope',
                             'lpf_freq', 'lpf_type', 'lpf_slope')}}


def decode_r32(block_or_record, pmap=None):
    pmap = pmap or default_parameter_map()
    if not isinstance(block_or_record, (bytes, bytearray)):
        raise ValidationError('crossover input must be bytes')
    data = bytes(block_or_record)
    if len(data) == 296:
        data = data[R32_OFFSET:R32_OFFSET + 8]
    elif len(data) != RECORD_SIZE:
        raise ValidationError('expected r32 record (8 bytes) or Bank04 block (296 bytes)')
    hpf_freq, hpf_type, hpf_slope, lpf_freq, lpf_type, lpf_slope = struct.unpack('<HBBHBB', data)
    return CrossoverState(
        record=data,
        hpf_freq=_freq_value(hpf_freq, 'hpf', pmap),
        hpf_type=_type_value(hpf_type, 'hpf', pmap),
        hpf_slope=_slope_value(hpf_slope, 'hpf', pmap),
        lpf_freq=_freq_value(lpf_freq, 'lpf', pmap),
        lpf_type=_type_value(lpf_type, 'lpf', pmap),
        lpf_slope=_slope_value(lpf_slope, 'lpf', pmap),
    )


_FIELD_TO_META = {
    'hpf_freq': ('r32.hpf_freq', '<H', 0),
    'hpf_type': ('r32.hpf_type', '<B', 2),
    'hpf_slope': ('r32.hpf_slope', '<B', 3),
    'lpf_freq': ('r32.lpf_freq', '<H', 4),
    'lpf_type': ('r32.lpf_type', '<B', 6),
    'lpf_slope': ('r32.lpf_slope', '<B', 7),
}


def patch_r32(old_record, field, value):
    """Pure encoder: patch one crossover field, preserving all other bytes."""
    if not isinstance(old_record, (bytes, bytearray)) or len(old_record) != RECORD_SIZE:
        raise ValidationError('r32 record must be exactly 8 bytes')
    if field not in _FIELD_TO_META:
        raise ValidationError(f'unknown crossover field: {field}')
    meta_id, fmt, offset = _FIELD_TO_META[field]
    meta = default_parameter_map().meta(meta_id)
    validate_range(meta, value)
    out = bytearray(old_record)
    struct.pack_into(fmt, out, offset, value)
    return bytes(out)


class CrossoverControl:
    def __init__(self, block_or_record, *, experimental=False, risk_acknowledged=False, pmap=None):
        self.pmap = pmap or default_parameter_map()
        data = bytes(block_or_record)
        if len(data) == 296:
            self._block = data
            self._record = data[R32_OFFSET:R32_OFFSET + 8]
        elif len(data) == RECORD_SIZE:
            self._block = None
            self._record = data
        else:
            raise ValidationError('expected r32 record (8 bytes) or Bank04 block (296 bytes)')
        self.experimental = experimental
        self.risk_acknowledged = risk_acknowledged

    def read(self):
        return decode_r32(self._record, self.pmap)

    def set(self, field, value, *, experimental=None, risk_acknowledged=None):
        if field not in _FIELD_TO_META:
            raise ValidationError(f'unknown crossover field: {field}')
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        meta = self.pmap.meta(_FIELD_TO_META[field][0])
        require_write_permission(meta, experimental=exp, risk_acknowledged=risk)
        new_record = patch_r32(self._record, field, value)
        if self._block is not None:
            return self._block[:R32_OFFSET] + new_record + self._block[R32_OFFSET + 8:]
        return new_record

    def set_hpf_freq(self, value, **kw):
        return self.set('hpf_freq', value, **kw)

    def set_hpf_type(self, value, **kw):
        return self.set('hpf_type', value, **kw)

    def set_hpf_slope(self, value, **kw):
        return self.set('hpf_slope', value, **kw)

    def set_lpf_freq(self, value, **kw):
        return self.set('lpf_freq', value, **kw)

    def set_lpf_type(self, value, **kw):
        return self.set('lpf_type', value, **kw)

    def set_lpf_slope(self, value, **kw):
        return self.set('lpf_slope', value, **kw)
