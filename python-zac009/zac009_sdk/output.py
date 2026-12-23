"""Output r31 (offset 0xF8) helpers.

DCP680 static Task-5 layout (verified-static on DCP680; ZAC unverified-peer):
  +0     enable      u8   On/Off (1=On, 0=OFF)
  +1     polarity    u8   POL (0=Pol+, 1=Pol-)
  +2..3  level       u16  panel raw/10 candidate; gain raw*0.1-60 dB candidate
  +4..5  time        u16  DCP formatter raw<100 -> raw*0.1 ms; raw>=100 -> raw-90 ms
  +6     eq_on       u8   EQ on/off (1=On, 0=OFF); NOT polarity
  +7     eq_preset   u8   EQ preset index candidate (ZAC observed 6, DCP default 0)

The ZAC-009 semantics remain unverified-peer; nothing here is live-verified.
"""
import struct
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import ParamValue, default_parameter_map, require_write_permission, validate_range
from .time_alignment import decode_time, UI_MAX_RAW

R31_OFFSET = 248
R31_RECORD = 31
RECORD_SIZE = 8

POLARITY_LABELS = {0: 'Pol+', 1: 'Pol-'}
EQ_ON_LABELS = {0: 'EQ Off', 1: 'EQ On'}

_FIELD_IDS = {
    'enable': 'r31.enable',
    'polarity': 'r31.polarity',
    'level': 'r31.level',
    'time': 'r31.time',
    'eq_on': 'r31.eq_on',
    'eq_preset': 'r31.eq_preset',
    # Deprecated Phase-2 aliases (byte6 was mislabelled as polarity before Task 5).
    'flag6': 'r31.eq_on',
    'ver7': 'r31.eq_preset',
}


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
    polarity: ParamValue
    level: OutputLevel
    time: ParamValue
    eq_on: ParamValue
    eq_preset: ParamValue

    @property
    def flag6(self):
        """Deprecated alias: byte 6 is EQ on/off (NOT polarity)."""
        return self.eq_on

    @property
    def ver7(self):
        """Deprecated alias: byte 7 is EQ preset index candidate."""
        return self.eq_preset

    @property
    def pad1(self):
        """Deprecated alias for the old mislabelled byte 1; byte 1 is polarity."""
        return bytes([self.polarity.raw])

    def to_dict(self):
        return {'record': self.record.hex(), 'enable': self.enable.to_dict(),
                'polarity': self.polarity.to_dict(),
                'level': self.level.to_dict(), 'time': self.time.to_dict(),
                'eq_on': self.eq_on.to_dict(), 'eq_preset': self.eq_preset.to_dict()}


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


def _decode_polarity(raw, pmap):
    meta = pmap.meta('r31.polarity')
    label = POLARITY_LABELS.get(raw)
    physical = (raw == 1) if raw in POLARITY_LABELS else None
    return ParamValue(raw=raw, physical=physical,
                      display=label if label is not None else f'unknown({raw})',
                      confidence=meta.confidence, unit=None, hypothesis=meta.hypothesis)


def _decode_eq_on(raw, pmap):
    meta = pmap.meta('r31.eq_on')
    label = EQ_ON_LABELS.get(raw)
    physical = bool(raw) if raw in EQ_ON_LABELS else None
    return ParamValue(raw=raw, physical=physical,
                      display=label if label is not None else f'unknown({raw})',
                      confidence=meta.confidence, unit=None, hypothesis=meta.hypothesis)


def _decode_eq_preset(raw, pmap):
    meta = pmap.meta('r31.eq_preset')
    return ParamValue(raw=raw, physical=raw, display=str(raw),
                      confidence=meta.confidence, unit=None, hypothesis=meta.hypothesis)


def _decode_record(block_or_record, pmap):
    if not isinstance(block_or_record, (bytes, bytearray)):
        raise ValidationError('output input must be bytes')
    data = bytes(block_or_record)
    if len(data) == 296:
        data = data[R31_OFFSET:R31_OFFSET + 8]
    elif len(data) != RECORD_SIZE:
        raise ValidationError('expected r31 record (8 bytes) or Bank04 block (296 bytes)')
    enable_raw = data[0]
    polarity_raw = data[1]
    level_raw = struct.unpack_from('<H', data, 2)[0]
    time_raw = struct.unpack_from('<H', data, 4)[0]
    eq_on_raw = data[6]
    eq_preset_raw = data[7]
    enable_meta = pmap.meta('r31.enable')
    return OutputState(
        record=data,
        enable=ParamValue(raw=enable_raw, physical=bool(enable_raw), display='On' if enable_raw else 'OFF',
                          confidence=enable_meta.confidence, unit=None, hypothesis=enable_meta.hypothesis),
        polarity=_decode_polarity(polarity_raw, pmap),
        level=make_output_level(level_raw, pmap),
        time=decode_time(time_raw),
        eq_on=_decode_eq_on(eq_on_raw, pmap),
        eq_preset=_decode_eq_preset(eq_preset_raw, pmap),
    )


def decode_output(block_or_record, pmap=None):
    return _decode_record(block_or_record, pmap or default_parameter_map())


def patch_r31(old_record, field, value):
    """Pure encoder: patch one r31 field, preserving all other bytes."""
    if not isinstance(old_record, (bytes, bytearray)) or len(old_record) != RECORD_SIZE:
        raise ValidationError('r31 record must be exactly 8 bytes')
    pmap = default_parameter_map()
    field_id = _FIELD_IDS.get(field)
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
        field_id = _FIELD_IDS.get(field)
        if field_id is None:
            raise ValidationError(f'unknown r31 field: {field}')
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

    def set_polarity(self, value, *, experimental=None, risk_acknowledged=None):
        if type(value) is bool:
            value = int(value)
        return self._patch('polarity', value, experimental, risk_acknowledged)

    def set_level(self, raw, *, experimental=None, risk_acknowledged=None):
        return self._patch('level', raw, experimental, risk_acknowledged)

    def set_level_db_candidate(self, db, *, experimental=None, risk_acknowledged=None):
        raw = int(round((db + 60.0) * 10.0))
        return self._patch('level', raw, experimental, risk_acknowledged)

    def set_time_raw(self, raw, *, experimental=None, risk_acknowledged=None):
        return self._patch('time', raw, experimental, risk_acknowledged)

    def set_eq_on(self, value, *, experimental=None, risk_acknowledged=None):
        if type(value) is bool:
            value = int(value)
        return self._patch('eq_on', value, experimental, risk_acknowledged)

    def set_eq_preset(self, value, *, experimental=None, risk_acknowledged=None):
        return self._patch('eq_preset', value, experimental, risk_acknowledged)

    def set_flag6(self, value, *, experimental=None, risk_acknowledged=None):
        """Deprecated: byte 6 is EQ on/off, not polarity."""
        return self.set_eq_on(value, experimental=experimental,
                              risk_acknowledged=risk_acknowledged)

    def set_ver7(self, value, *, experimental=None, risk_acknowledged=None):
        """Deprecated alias for set_eq_preset."""
        return self.set_eq_preset(value, experimental=experimental,
                                  risk_acknowledged=risk_acknowledged)
