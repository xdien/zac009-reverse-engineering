"""Routing matrix r33 (offset 0x108): 8 lanes per output block, 10 outputs."""
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import ParamValue, default_parameter_map, require_write_permission, validate_range

R33_OFFSET = 264
R33_RECORD = 33
BLOCK_SIZE = 296
BANK_BLOCKS = 10
LANES = 8
LEFT_LANES = (0, 2, 4, 6)   # hypothesis: even lanes = Left
RIGHT_LANES = (1, 3, 5, 7)  # hypothesis: odd lanes = Right
WEIGHT_FULL = 0x64          # 100 in observed data
HYPOTHESIS = ('lane bytes observed 0x00/0x64; 0x64=100% weight candidate; '
              'Left=even lanes 0,2,4,6 / Right=odd lanes 1,3,5,7 is an unverified hypothesis')


def decode_lane(record8, lane, pmap=None):
    if not isinstance(record8, (bytes, bytearray)) or len(record8) != 8:
        raise ValidationError('r33 record must be exactly 8 bytes')
    if type(lane) is not int or not 0 <= lane < LANES:
        raise ValidationError('lane index must be 0..7')
    pmap = pmap or default_parameter_map()
    meta = pmap.meta('r33.lane')
    raw = bytes(record8)[lane]
    if 0 <= raw <= 100:
        physical = float(raw)
        display = f'{raw}%'
    else:
        physical = None
        display = f'{raw} (outside 0..100 candidate)'
    return ParamValue(raw=raw, physical=physical, display=display,
                      confidence=meta.confidence, unit='% (candidate)', hypothesis=meta.hypothesis)


@dataclass(frozen=True)
class RoutingRow:
    output: int
    record: bytes
    lanes: tuple

    def to_dict(self):
        return {'output': self.output, 'record': self.record.hex(),
                'lanes': [lane.to_dict() for lane in self.lanes]}


def decode_r33(record8, output=None, pmap=None):
    if not isinstance(record8, (bytes, bytearray)) or len(record8) != 8:
        raise ValidationError('r33 record must be exactly 8 bytes')
    pmap = pmap or default_parameter_map()
    record8 = bytes(record8)
    return RoutingRow(output=output, record=record8,
                      lanes=tuple(decode_lane(record8, i, pmap) for i in range(LANES)))


def patch_r33(old_record, lane, value):
    """Pure encoder: patch one lane of r33, preserving the other seven bytes."""
    if not isinstance(old_record, (bytes, bytearray)) or len(old_record) != 8:
        raise ValidationError('r33 record must be exactly 8 bytes')
    if type(lane) is not int or not 0 <= lane < LANES:
        raise ValidationError('lane index must be 0..7')
    meta = default_parameter_map().meta('r33.lane')
    validate_range(meta, value)
    out = bytearray(old_record)
    out[lane] = value
    return bytes(out)


def route_pattern(mode):
    """Return the 8-byte r33 candidate pattern for left/right/none routing."""
    if mode == 'left':
        return bytes(WEIGHT_FULL if i in LEFT_LANES else 0 for i in range(LANES))
    if mode == 'right':
        return bytes(WEIGHT_FULL if i in RIGHT_LANES else 0 for i in range(LANES))
    if mode == 'none':
        return bytes(LANES)
    raise ValidationError("route mode must be 'left', 'right' or 'none'")


def lane_side(lane):
    """Return the parity hypothesis label for one lane (never a verified fact)."""
    if type(lane) is not int or not 0 <= lane < LANES:
        raise ValidationError('lane index must be 0..7')
    return 'left-hypothesis' if lane in LEFT_LANES else 'right-hypothesis'


@dataclass(frozen=True)
class RoutingMatrix:
    """10 output blocks; each block's r33 is an 8-lane row."""
    records: tuple
    experimental: bool = False
    risk_acknowledged: bool = False
    pmap: object = None

    def __init__(self, source, *, experimental=False, risk_acknowledged=False, pmap=None):
        if pmap is None:
            pmap = default_parameter_map()
        if isinstance(source, (bytes, bytearray)):
            data = bytes(source)
            if len(data) == BANK_BLOCKS * BLOCK_SIZE:
                records = tuple(data[b * BLOCK_SIZE + R33_OFFSET:b * BLOCK_SIZE + R33_OFFSET + 8]
                                for b in range(BANK_BLOCKS))
            else:
                raise ValidationError('RoutingMatrix from bytes requires a 2960-byte Bank04')
        else:
            records = tuple(bytes(r) for r in source)
            if len(records) != BANK_BLOCKS or any(len(r) != 8 for r in records):
                raise ValidationError('RoutingMatrix needs 10 records of 8 bytes')
        object.__setattr__(self, 'records', records)
        object.__setattr__(self, 'experimental', bool(experimental))
        object.__setattr__(self, 'risk_acknowledged', bool(risk_acknowledged))
        object.__setattr__(self, 'pmap', pmap)

    def row(self, output):
        if type(output) is not int or not 0 <= output < BANK_BLOCKS:
            raise ValidationError('output index must be 0..9')
        return decode_r33(self.records[output], output, self.pmap)

    def lane(self, output, lane):
        if type(output) is not int or not 0 <= output < BANK_BLOCKS:
            raise ValidationError('output index must be 0..9')
        return decode_lane(self.records[output], lane, self.pmap)

    def rows(self):
        return [self.row(i) for i in range(BANK_BLOCKS)]

    def set_lane(self, output, lane, value, *, experimental=None, risk_acknowledged=None):
        if type(output) is not int or not 0 <= output < BANK_BLOCKS:
            raise ValidationError('output index must be 0..9')
        if type(lane) is not int or not 0 <= lane < LANES:
            raise ValidationError('lane index must be 0..7')
        exp = self.experimental if experimental is None else experimental
        risk = self.risk_acknowledged if risk_acknowledged is None else risk_acknowledged
        meta = self.pmap.meta('r33.lane')
        require_write_permission(meta, experimental=exp, risk_acknowledged=risk)
        validate_range(meta, value)
        records = list(self.records)
        records[output] = patch_r33(records[output], lane, value)
        return RoutingMatrix(tuple(records), experimental=exp, risk_acknowledged=risk, pmap=self.pmap)

    def apply_to_bank(self, bank_bytes):
        """Return a copy of a 2960-byte Bank04 with these routing rows applied."""
        if not isinstance(bank_bytes, (bytes, bytearray)) or len(bank_bytes) != BANK_BLOCKS * BLOCK_SIZE:
            raise ValidationError('Bank04 must be exactly 2960 bytes')
        out = bytearray(bank_bytes)
        for b, record in enumerate(self.records):
            start = b * BLOCK_SIZE + R33_OFFSET
            out[start:start + 8] = record
        return bytes(out)
