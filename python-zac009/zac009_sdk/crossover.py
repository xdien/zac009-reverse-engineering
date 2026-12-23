"""Crossover r32 (offset 0x100): HPF/LPF frequency, type, slope candidate.

DCP680 static Task-5 layout & labels (verified-static on DCP680; ZAC
semantics/labels remain unverified-peer):
  [0:2] u16 HPF Hz   [2] u8 type   [3] u8 HPF slope
  [4:6] u16 LPF Hz   [6] u8 type   [7] u8 LPF slope
  type: 0=Link_Ril (Linkwitz-Riley), 1=Bessel, 2=Butter_W (Butterworth)
  HPF slope (formatter 0x478080): 0=6dB/Oct, 1=12dB/Oct
  LPF slope (formatter 0x478180) depends on mode field obj+0x840:
    mode0: 0..6 = 12/18/24/30/36/42/48 dB/Oct, 7=OFF
    mode1: 0=12dB/Oct, 1=24dB/Oct
  The mode field is NOT in the 8-byte record, so the ZAC LPF slope label is
  undetermined.

DCP sanitize FUN_0043f870 (candidate helper only, never auto-applied):
  hpf_freq < 1000 -> 1000 ; lpf_freq < hpf_freq (strict) -> 20000 ;
  hpf_slope == 7 -> 6 (HPF only). No type clamp, no LPF slope clamp.
"""
import struct
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import ParamValue, default_parameter_map, require_write_permission, validate_range

R32_OFFSET = 256
R32_RECORD = 32
RECORD_SIZE = 8

TYPE_CANDIDATES = {0: 'Link_Ril', 1: 'Bessel', 2: 'Butter_W'}
TYPE_HUMAN_NAMES = {0: 'Linkwitz-Riley', 1: 'Bessel', 2: 'Butterworth'}
HPF_SLOPE_CANDIDATES = {0: '6dB/Oct', 1: '12dB/Oct'}
LPF_SLOPE_MODE0_CANDIDATES = {
    0: '12dB/Oct', 1: '18dB/Oct', 2: '24dB/Oct', 3: '30dB/Oct',
    4: '36dB/Oct', 5: '42dB/Oct', 6: '48dB/Oct', 7: 'OFF',
}
LPF_SLOPE_MODE1_CANDIDATES = {0: '12dB/Oct', 1: '24dB/Oct'}

SLOPE_NOTE = ('DCP680 candidate: HPF slope 0=6dB/Oct,1=12dB/Oct; LPF slope is '
              'mode-dependent (mode0 0..6=12..48dB/Oct,7=OFF; mode1 0/1=12/24dB/Oct) '
              'but mode obj+0x840 is absent from the 8-byte record; ZAC unverified-peer')
HYPOTHESIS = ('DCP680 r32 layout [u16 freq][u8 type][u8 slope] x2; '
              'type labels and slope dB/oct mapping are DCP static candidates, '
              'not proven for ZAC-009')


def type_label(raw):
    return TYPE_CANDIDATES.get(raw)


def hpf_slope_label(raw):
    return HPF_SLOPE_CANDIDATES.get(raw)


def lpf_slope_label(raw, mode):
    """DCP680 candidate label; requires mode (obj+0x840, not in r32 bytes)."""
    if mode == 0:
        return LPF_SLOPE_MODE0_CANDIDATES.get(raw)
    if mode == 1:
        return LPF_SLOPE_MODE1_CANDIDATES.get(raw)
    return None


def _type_value(raw, side, pmap):
    meta = pmap.meta(f'r32.{side}_type')
    candidate = TYPE_CANDIDATES.get(raw)
    return ParamValue(raw=raw, physical=candidate,
                      display=f'{raw} ({candidate})' if candidate else f'{raw} (unknown)',
                      confidence=meta.confidence, unit=None, hypothesis=meta.hypothesis)


def _hpf_slope_value(raw, pmap):
    meta = pmap.meta('r32.hpf_slope')
    candidate = HPF_SLOPE_CANDIDATES.get(raw)
    return ParamValue(raw=raw, physical=candidate,
                      display=f'{raw} ({candidate})' if candidate else f'{raw} (unknown)',
                      confidence=meta.confidence, unit=None, hypothesis=meta.hypothesis)


def _lpf_slope_value(raw, pmap):
    meta = pmap.meta('r32.lpf_slope')
    # Mode obj+0x840 is absent from the 8-byte record: do not assign a mode-specific label.
    return ParamValue(raw=raw, physical=None,
                      display=f'{raw} (slope enum; LPF mode unknown)',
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
        hpf_slope=_hpf_slope_value(hpf_slope, pmap),
        lpf_freq=_freq_value(lpf_freq, 'lpf', pmap),
        lpf_type=_type_value(lpf_type, 'lpf', pmap),
        lpf_slope=_lpf_slope_value(lpf_slope, pmap),
    )


_FIELD_TO_META = {
    'hpf_freq': ('r32.hpf_freq', '<H', 0),
    'hpf_type': ('r32.hpf_type', '<B', 2),
    'hpf_slope': ('r32.hpf_slope', '<B', 3),
    'lpf_freq': ('r32.lpf_freq', '<H', 4),
    'lpf_type': ('r32.lpf_type', '<B', 6),
    'lpf_slope': ('r32.lpf_slope', '<B', 7),
}
_FIELD_ALIASES = {'hpf_oct': 'hpf_slope', 'lpf_oct': 'lpf_slope'}


def patch_r32(old_record, field, value):
    """Pure encoder: patch one crossover field, preserving all other bytes.

    Validates the software sanity range only; it does NOT apply DCP680
    sanitize/clamp rules. Use :func:`dcp_sanitize_candidate` explicitly for
    the DCP candidate sanitize behavior.
    """
    if not isinstance(old_record, (bytes, bytearray)) or len(old_record) != RECORD_SIZE:
        raise ValidationError('r32 record must be exactly 8 bytes')
    field = _FIELD_ALIASES.get(field, field)
    if field not in _FIELD_TO_META:
        raise ValidationError(f'unknown crossover field: {field}')
    meta_id, fmt, offset = _FIELD_TO_META[field]
    meta = default_parameter_map().meta(meta_id)
    validate_range(meta, value)
    out = bytearray(old_record)
    struct.pack_into(fmt, out, offset, value)
    return bytes(out)


def dcp_sanitize_candidate(block_or_record):
    """Apply DCP680 FUN_0043f870 candidate sanitize rules (never auto-applied).

    Rules (DCP680 static; verified-static on DCP, unverified for ZAC):
      * hpf_freq < 1000 -> 1000
      * lpf_freq < hpf_freq (strict) -> 20000
      * hpf_slope == 7 -> 6 (HPF only)
    Does NOT clamp type, LPF slope (7=OFF is valid), or LPF freq on equality.
    Accepts an 8-byte r32 record or a 296-byte Bank04 block; preserves all
    other bytes.
    """
    if not isinstance(block_or_record, (bytes, bytearray)):
        raise ValidationError('crossover input must be bytes')
    data = bytes(block_or_record)
    if len(data) == 296:
        record = data[R32_OFFSET:R32_OFFSET + 8]
        wrapped = True
    elif len(data) == RECORD_SIZE:
        record = data
        wrapped = False
    else:
        raise ValidationError('expected r32 record (8 bytes) or Bank04 block (296 bytes)')
    hpf_freq, hpf_type, hpf_slope, lpf_freq, lpf_type, lpf_slope = struct.unpack('<HBBHBB', record)
    if hpf_freq < 1000:
        hpf_freq = 1000
    if lpf_freq < hpf_freq:
        lpf_freq = 20000
    if hpf_slope == 7:
        hpf_slope = 6
    sanitized = struct.pack('<HBBHBB', hpf_freq, hpf_type, hpf_slope,
                            lpf_freq, lpf_type, lpf_slope)
    if wrapped:
        return data[:R32_OFFSET] + sanitized + data[R32_OFFSET + 8:]
    return sanitized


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
        field = _FIELD_ALIASES.get(field, field)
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
