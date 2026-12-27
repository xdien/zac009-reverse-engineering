"""31-band PEQ helpers for Bank04 r00..r30 (8 bytes per band).

Evidence status (kept deliberately narrow):

* Frequency-shift functionality is ``VERIFIED_RUNTIME`` on **H3 Bank04 block 2
  record r17 only** for tested raw values ``775`` and ``1250`` Hz (TEST-013).
  The numerical raw-u16-as-Hz encoding is ``INFERRED``.  The u16 transport
  range ``0..65535`` is NOT a hardware operating range, and the documented /
  static ISO candidate ``20..20000`` Hz is not all runtime-verified.
* Gain functionality is ``VERIFIED_RUNTIME`` on H3 r17 for tested raw values
  ``593`` and ``540`` (TEST-010/012/013); the numerical encoding
  ``db = raw*0.1 - 60.0`` (raw 600 ~= 0 dB) is ``INFERRED`` and is not a full
  calibration.
* Bandwidth functionality is ``VERIFIED_RUNTIME`` on H3 r17 for tested raw
  values ``112`` and ``224`` (TEST-012).  The octave-bandwidth candidate
  ``oct = raw*0.01 + 0.05`` (raw 112 -> 1.17 Oct, raw 224 -> 2.29 Oct) is an
  ``INFERRED``/``HYPOTHESIS`` strongly supported by the nominal model; direct
  ``Q = raw/100`` is contradicted.  Exact formula and full range are not
  calibrated.
* ``r31[6]`` is NOT an EQ bypass/enable; its semantics are ``UNKNOWN``
  (TEST-011 showed no observable amplitude effect at tested points).
* All 310 bands/channels are NOT independently verified and
  ``persisted_verified`` remains ``False`` for every write.
"""
import math
import struct
from dataclasses import dataclass

from .errors import ValidationError
from .metadata import (ParamValue, default_parameter_map, require_write_permission,
                       validate_range)

BLOCK_SIZE = 296
RECORD_SIZE = 8
NUM_BANDS = 31
EQ_AREA_SIZE = NUM_BANDS * RECORD_SIZE  # 248 = 0xF8

# Gain encoding: INFERRED candidate db = raw*0.1 - 60.0 (600 ~= 0 dB).
GAIN_OFFSET_DB = 60.0
GAIN_STEP_DB = 0.1

# Bandwidth encoding: INFERRED/HYPOTHESIS octave-bandwidth candidate
# oct = raw*0.01 + 0.05 (raw 112 -> 1.17 Oct, raw 224 -> 2.29 Oct).
BANDWIDTH_STEP_OCT = 0.01
BANDWIDTH_OFFSET_OCT = 0.05

# Shared runtime-evidence scope (TEST-010/012/013).
PEQ_VERIFIED_CHANNEL = 'H3'
PEQ_VERIFIED_BLOCK = 2
PEQ_VERIFIED_RECORD = 17
PEQ_RUNTIME_VERIFIED_SCOPE = (
    'H3 Bank04 block2 record r17 only; all 310 bands/channels are NOT independently '
    'verified; persisted_verified=false')

PEQ_FUNCTIONAL_CLASSIFICATION = 'VERIFIED_RUNTIME'
PEQ_ENCODING_CLASSIFICATION = 'INFERRED'
PEQ_BANDWIDTH_ENCODING_STATUS = 'HYPOTHESIS_STRONGLY_SUPPORTED'

# --- Frequency -----------------------------------------------------------------
# Four distinct concepts, deliberately kept separate:
#   1. verified functionality: runtime-supported on H3 r17 at {775, 1250} Hz only
#   2. inferred numerical encoding: raw u16 LE interpreted as Hz
#   3. transport range: u16 wire field 0..65535 (NOT a hardware operating range)
#   4. documented/static candidate range: ISO/peer 20..20000 Hz (not all verified)
PEQ_FREQ_TRANSPORT_MIN = 0
PEQ_FREQ_TRANSPORT_MAX = 0xFFFF
PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ = 20
PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ = 20000
PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ = (775, 1250)
PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ = PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ
PEQ_FREQ_VERIFIED_HARDWARE_SCOPE = (
    'only raw 775 and 1250 Hz on H3 Bank04 block2 r17 (TEST-013); NOT a continuous '
    'or full operating range; all 310 bands/channels not independently verified')
PEQ_FREQ_FUNCTIONAL_CLASSIFICATION = PEQ_FUNCTIONAL_CLASSIFICATION
PEQ_FREQ_ENCODING_CLASSIFICATION = PEQ_ENCODING_CLASSIFICATION
PEQ_FREQ_FUNCTIONAL_EVIDENCE = (
    'TEST-013: at H3 r17 fixed gain raw540/bandwidth raw112, frequency raw 775<->1250 '
    'moved the selective PEQ center from 775 to 1250 Hz; B-A1 normalized +1.8277@500, '
    '+3.1482@775, -3.1482@1250, -1.4876@2000 dB; RMS residual 0.2882 dB against nominal '
    'standard-peaking predictions; A2-A1 max 0.1066 dB; S4-S0 max 0.1028 dB. '
    'Frequency-shift functionality VERIFIED_RUNTIME on H3 r17 for tested values '
    '775/1250 Hz only')
PEQ_FREQ_ENCODING_EVIDENCE = (
    'Numerical encoding of the frequency word as raw u16 LE Hz is INFERRED (layout/fields '
    'static and observed ladder/TEST-013 behavior support it; not a full-range numerical '
    'calibration). Runtime-tested hardware values are 775/1250 Hz only on H3 Bank04 block2 '
    'r17. Transport range u16 0..65535 is NOT a hardware operating range; documented/static '
    'ISO candidate 20..20000 Hz is not all runtime-verified.')

# --- Gain ----------------------------------------------------------------------
PEQ_GAIN_TRANSPORT_MIN = 0
PEQ_GAIN_TRANSPORT_MAX = 0xFFFF
# Software sanity range only (matches legacy metadata); not a verified hardware window.
PEQ_GAIN_RAW_MIN = 0
PEQ_GAIN_RAW_MAX = 1200
PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES = (540, 593)
PEQ_GAIN_VERIFIED_HARDWARE_OPERATING_RAW_VALUES = PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES
PEQ_GAIN_FUNCTIONAL_CLASSIFICATION = PEQ_FUNCTIONAL_CLASSIFICATION
PEQ_GAIN_ENCODING_CLASSIFICATION = PEQ_ENCODING_CLASSIFICATION
PEQ_GAIN_FUNCTIONAL_EVIDENCE = (
    'TEST-010/012/013: functional PEQ gain effect VERIFIED_RUNTIME on H3 r17 for tested '
    'raw values 593 and 540 only (center attenuation -5.1068 dB at 775 Hz vs nominal -5.3 dB '
    'for raw 593->540; raw 540 held fixed in TEST-012/013); one 11-point sweep only, not a '
    'full calibration')
PEQ_GAIN_ENCODING_EVIDENCE = (
    'Gain encoding db = raw*0.1 - 60.0 dB (inverse raw = round((db+60)/0.1); raw 600 ~= 0 dB) '
    'is INFERRED; only tested values {540, 593} are runtime-supported on H3 r17; software '
    'range raw 0..1200 is not a verified hardware range.')

# --- Bandwidth -----------------------------------------------------------------
PEQ_BANDWIDTH_TRANSPORT_MIN = 0
PEQ_BANDWIDTH_TRANSPORT_MAX = 0xFFFF
# Software sanity range only (raw*0.01+0.05 -> 0.05..10.05 Oct at raw 0..1000).
PEQ_BANDWIDTH_RAW_MIN = 0
PEQ_BANDWIDTH_RAW_MAX = 1000
PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES = (112, 224)
PEQ_BANDWIDTH_VERIFIED_HARDWARE_OPERATING_RAW_VALUES = PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES
PEQ_BANDWIDTH_FUNCTIONAL_CLASSIFICATION = PEQ_FUNCTIONAL_CLASSIFICATION
PEQ_BANDWIDTH_ENCODING_CLASSIFICATION = PEQ_ENCODING_CLASSIFICATION
PEQ_BANDWIDTH_FUNCTIONAL_EVIDENCE = (
    'TEST-012: at H3 r17 fixed gain540/freq775, bandwidth raw 112<->224 increased attenuation '
    'at 500 and 1250 Hz (B-A1 normalized -1.8659 dB@500, 0.0000@775, -1.8748 dB@1250; A1=A2); '
    'functional bandwidth effect VERIFIED_RUNTIME on H3 r17 for tested raw values 112/224 only')
PEQ_BANDWIDTH_ENCODING_EVIDENCE = (
    'Octave-bandwidth candidate oct = raw*0.01 + 0.05 (raw 112 -> 1.17 Oct, raw 224 -> 2.29 Oct) '
    'is INFERRED/HYPOTHESIS strongly supported (nominal RMS residual 0.0882 dB); direct '
    'Q=raw/100 is contradicted (RMS 2.9070 dB, opposite direction); exact formula and full '
    'range are not calibrated.')

# r31[6] is explicitly NOT an EQ bypass/enable.
PEQ_R31_6_CLASSIFICATION = 'UNKNOWN'
PEQ_R31_6_NOTE = (
    'r31[6] is NOT an EQ bypass/enable: TEST-011 showed no observable amplitude change at '
    'tested points; semantics remain UNKNOWN (preserved by RMW)')

# Evidence metadata for the PEQ fields (read-only descriptive data).
PEQ_FREQ_EVIDENCE = {
    'functional_classification': PEQ_FREQ_FUNCTIONAL_CLASSIFICATION,
    'encoding_classification': PEQ_FREQ_ENCODING_CLASSIFICATION,
    'functional_basis': PEQ_FREQ_FUNCTIONAL_EVIDENCE,
    'encoding_basis': PEQ_FREQ_ENCODING_EVIDENCE,
    'transport_range': {'min': PEQ_FREQ_TRANSPORT_MIN, 'max': PEQ_FREQ_TRANSPORT_MAX,
                        'note': 'u16 wire field; NOT a hardware operating range'},
    'static_candidate_range_hz': {'min': PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ,
                                  'max': PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
                                  'note': 'documented/static ISO candidate; not all runtime-verified'},
    'verified_hardware_operating_values_hz': PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ,
    'verified_hardware_scope': PEQ_FREQ_VERIFIED_HARDWARE_SCOPE,
    'all_bands_verified': False,
    'persistence_verified': False,
}
PEQ_GAIN_EVIDENCE = {
    'functional_classification': PEQ_GAIN_FUNCTIONAL_CLASSIFICATION,
    'encoding_classification': PEQ_GAIN_ENCODING_CLASSIFICATION,
    'functional_basis': PEQ_GAIN_FUNCTIONAL_EVIDENCE,
    'encoding_basis': PEQ_GAIN_ENCODING_EVIDENCE,
    'encoding': 'db = raw*0.1 - 60.0',
    'software_range_raw': {'min': PEQ_GAIN_RAW_MIN, 'max': PEQ_GAIN_RAW_MAX},
    'verified_hardware_operating_values_raw': PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES,
    'verified_hardware_scope': PEQ_RUNTIME_VERIFIED_SCOPE,
    'all_bands_verified': False,
    'persistence_verified': False,
}
PEQ_BANDWIDTH_EVIDENCE = {
    'functional_classification': PEQ_BANDWIDTH_FUNCTIONAL_CLASSIFICATION,
    'encoding_classification': PEQ_BANDWIDTH_ENCODING_CLASSIFICATION,
    'encoding_status': PEQ_BANDWIDTH_ENCODING_STATUS,
    'functional_basis': PEQ_BANDWIDTH_FUNCTIONAL_EVIDENCE,
    'encoding_basis': PEQ_BANDWIDTH_ENCODING_EVIDENCE,
    'encoding': 'oct = raw*0.01 + 0.05',
    'software_range_raw': {'min': PEQ_BANDWIDTH_RAW_MIN, 'max': PEQ_BANDWIDTH_RAW_MAX},
    'verified_hardware_operating_values_raw': PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES,
    'verified_hardware_scope': PEQ_RUNTIME_VERIFIED_SCOPE,
    'direct_q_raw_over_100_contradicted': True,
    'all_bands_verified': False,
    'persistence_verified': False,
}
PEQ_EVIDENCE = {
    'eq.freq': PEQ_FREQ_EVIDENCE,
    'eq.gain': PEQ_GAIN_EVIDENCE,
    'eq.bandwidth': PEQ_BANDWIDTH_EVIDENCE,
    'eq.q': PEQ_BANDWIDTH_EVIDENCE,
}


def _require_int(value, name, low, high):
    if type(value) is not int:
        raise ValidationError(f'{name} must be an integer, got {type(value).__name__}')
    if not low <= value <= high:
        raise ValidationError(f'{name} {value} outside {low}..{high}')
    return value


def _require_number(value, name):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValidationError(f'{name} must be a number, got {type(value).__name__}')
    if isinstance(value, float) and not math.isfinite(value):
        raise ValidationError(f'{name} must be finite, got {value!r}')
    return value


def gain_raw_to_db(raw):
    """INFERRED gain encoding: ``db = raw*0.1 - 60.0`` (600 -> 0.0 dB).

    Runtime-supported on H3 r17 only for tested raw 593/540; not a full calibration.
    Accepts the u16 transport range; the software sanity range is raw 0..1200.
    """
    _require_int(raw, 'PEQ gain raw', PEQ_GAIN_TRANSPORT_MIN, PEQ_GAIN_TRANSPORT_MAX)
    return round(raw * GAIN_STEP_DB - GAIN_OFFSET_DB, 4)


def gain_db_to_raw(db):
    """Inverse of the INFERRED gain candidate, rounded to the 0.1 dB raw step."""
    _require_number(db, 'gain_db')
    raw = int(round((db + GAIN_OFFSET_DB) / GAIN_STEP_DB))
    if not PEQ_GAIN_TRANSPORT_MIN <= raw <= PEQ_GAIN_TRANSPORT_MAX:
        raise ValidationError(f'gain {db} dB maps outside u16 raw range')
    return raw


def freq_raw_to_hz(raw):
    """Decode the u16 frequency word as Hz (INFERRED encoding).

    The u16 transport range 0..65535 is accepted for decoding only; it is NOT a
    hardware operating range and does not imply a safe write value.
    """
    return _require_int(raw, 'PEQ frequency raw', PEQ_FREQ_TRANSPORT_MIN,
                        PEQ_FREQ_TRANSPORT_MAX)


def freq_hz_to_raw(hz):
    """Encode Hz to the raw u16 transport word (identity; INFERRED encoding).

    Accepts the u16 transport range 0..65535 only.  Write APIs separately limit
    values to the documented/static candidate 20..20000 Hz; runtime-verified
    hardware values are only 775/1250 Hz on H3 r17.
    """
    return _require_int(hz, 'PEQ frequency Hz', PEQ_FREQ_TRANSPORT_MIN,
                        PEQ_FREQ_TRANSPORT_MAX)


def bandwidth_raw_to_oct(raw):
    """INFERRED/HYPOTHESIS octave-bandwidth candidate: ``oct = raw*0.01 + 0.05``.

    raw 112 -> 1.17 Oct, raw 224 -> 2.29 Oct.  Not a calibrated formula; direct
    ``Q = raw/100`` is contradicted by TEST-012.
    """
    _require_int(raw, 'PEQ bandwidth raw', PEQ_BANDWIDTH_TRANSPORT_MIN,
                 PEQ_BANDWIDTH_TRANSPORT_MAX)
    return round(raw * BANDWIDTH_STEP_OCT + BANDWIDTH_OFFSET_OCT, 4)


def bandwidth_oct_to_raw(octaves):
    """Inverse of the octave-bandwidth candidate, rounded to the raw integer step."""
    _require_number(octaves, 'bandwidth_oct')
    raw = int(round((octaves - BANDWIDTH_OFFSET_OCT) / BANDWIDTH_STEP_OCT))
    if not PEQ_BANDWIDTH_RAW_MIN <= raw <= PEQ_BANDWIDTH_RAW_MAX:
        raise ValidationError(
            f'bandwidth {octaves} oct -> raw {raw} outside software sanity range '
            f'{PEQ_BANDWIDTH_RAW_MIN}..{PEQ_BANDWIDTH_RAW_MAX} '
            f'({PEQ_BANDWIDTH_RAW_MIN * BANDWIDTH_STEP_OCT + BANDWIDTH_OFFSET_OCT:.2f}..'
            f'{PEQ_BANDWIDTH_RAW_MAX * BANDWIDTH_STEP_OCT + BANDWIDTH_OFFSET_OCT:.2f} Oct); '
            'oct = raw*0.01 + 0.05 is an INFERRED/HYPOTHESIS candidate, not a calibrated range')
    return raw


def _require_freq_candidate(hz):
    if type(hz) is not int:
        raise ValidationError(
            f'PEQ frequency must be an integer in Hz, got {type(hz).__name__}')
    if not PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ <= hz <= PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ:
        raise ValidationError(
            f'PEQ frequency {hz} Hz outside documented/static candidate '
            f'{PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ}..{PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ} Hz '
            '(not all runtime-verified; runtime-verified values are only 775/1250 Hz '
            'on H3 r17; u16 transport 0..65535 is not a hardware operating range)')
    return hz


def _require_gain_candidate(db):
    raw = gain_db_to_raw(db)
    if not PEQ_GAIN_RAW_MIN <= raw <= PEQ_GAIN_RAW_MAX:
        raise ValidationError(
            f'PEQ gain {db} dB -> raw {raw} outside software sanity range '
            f'{PEQ_GAIN_RAW_MIN}..{PEQ_GAIN_RAW_MAX}')
    return raw


@dataclass(frozen=True)
class PEQBand:
    """Typed decode of one 8-byte PEQ band record (raw bytes never changed).

    ``record`` retains the original bytes including the unknown pad/reserved
    bytes ``+6..+7`` (``pad``/``reserved``).  ``freq``/``gain``/``bandwidth``
    are :class:`ParamValue` objects carrying the legacy confidence plus the
    evidence-supported physical interpretation (encoding is INFERRED).
    """

    index: int
    record: bytes
    freq: ParamValue
    gain: ParamValue
    bandwidth: ParamValue
    pad: bytes

    @property
    def q(self):
        """Backward-compatible alias; the field is octave bandwidth."""
        return self.bandwidth

    @property
    def reserved(self):
        """Alias for the preserved unknown bytes +6..+7."""
        return self.pad

    @property
    def freq_hz(self):
        return self.freq.raw

    @property
    def gain_db(self):
        return self.gain.physical

    @property
    def bandwidth_oct(self):
        return self.bandwidth.physical

    def to_dict(self):
        return {
            'index': self.index,
            'record': self.record.hex(),
            'freq': self.freq.to_dict(),
            'gain': self.gain.to_dict(),
            'bandwidth': self.bandwidth.to_dict(),
            'q': self.bandwidth.to_dict(),
            'pad': self.pad.hex(),
            'reserved': self.pad.hex(),
            'evidence': {
                'eq.freq': PEQ_FREQ_EVIDENCE,
                'eq.gain': PEQ_GAIN_EVIDENCE,
                'eq.bandwidth': PEQ_BANDWIDTH_EVIDENCE,
            },
        }


@dataclass(frozen=True)
class PEQSettings:
    """Complete typed physical settings for one PEQ band (all three fields)."""

    freq_hz: int
    gain_db: float
    bandwidth_oct: float

    def __post_init__(self):
        _require_freq_candidate(self.freq_hz)
        _require_gain_candidate(self.gain_db)
        bandwidth_oct_to_raw(self.bandwidth_oct)
        object.__setattr__(self, 'gain_db', float(self.gain_db))
        object.__setattr__(self, 'bandwidth_oct', float(self.bandwidth_oct))

    @classmethod
    def from_band(cls, band):
        if not isinstance(band, PEQBand):
            raise ValidationError('PEQSettings.from_band expects a PEQBand')
        return cls(freq_hz=band.freq.raw, gain_db=band.gain.physical,
                   bandwidth_oct=band.bandwidth.physical)

    def to_patches(self):
        """Return ordered ``(field, raw)`` patches for all three fields."""
        return [
            ('freq', freq_hz_to_raw(self.freq_hz)),
            ('gain', gain_db_to_raw(self.gain_db)),
            ('q', bandwidth_oct_to_raw(self.bandwidth_oct)),
        ]

    def to_dict(self):
        return {
            'freq_hz': self.freq_hz,
            'gain_db': self.gain_db,
            'bandwidth_oct': self.bandwidth_oct,
            'raw': {field: raw for field, raw in self.to_patches()},
            'evidence': {
                'functional_classification': PEQ_FUNCTIONAL_CLASSIFICATION,
                'encoding_classification': PEQ_ENCODING_CLASSIFICATION,
                'scope': PEQ_RUNTIME_VERIFIED_SCOPE,
            },
        }


@dataclass(frozen=True)
class PEQBandUpdate:
    """Typed partial update for one PEQ band (at least one field required)."""

    freq_hz: int | None = None
    gain_db: float | None = None
    bandwidth_oct: float | None = None

    def __post_init__(self):
        if self.freq_hz is None and self.gain_db is None and self.bandwidth_oct is None:
            raise ValidationError(
                'PEQBandUpdate requires at least one of freq_hz, gain_db, bandwidth_oct')
        if self.freq_hz is not None:
            _require_freq_candidate(self.freq_hz)
        if self.gain_db is not None:
            _require_gain_candidate(self.gain_db)
            object.__setattr__(self, 'gain_db', float(self.gain_db))
        if self.bandwidth_oct is not None:
            bandwidth_oct_to_raw(self.bandwidth_oct)
            object.__setattr__(self, 'bandwidth_oct', float(self.bandwidth_oct))

    def to_patches(self):
        patches = []
        if self.freq_hz is not None:
            patches.append(('freq', freq_hz_to_raw(self.freq_hz)))
        if self.gain_db is not None:
            patches.append(('gain', gain_db_to_raw(self.gain_db)))
        if self.bandwidth_oct is not None:
            patches.append(('q', bandwidth_oct_to_raw(self.bandwidth_oct)))
        return patches

    def to_dict(self):
        return {
            'freq_hz': self.freq_hz,
            'gain_db': self.gain_db,
            'bandwidth_oct': self.bandwidth_oct,
            'raw': {field: raw for field, raw in self.to_patches()},
            'evidence': {
                'functional_classification': PEQ_FUNCTIONAL_CLASSIFICATION,
                'encoding_classification': PEQ_ENCODING_CLASSIFICATION,
                'scope': PEQ_RUNTIME_VERIFIED_SCOPE,
            },
        }


def _decode_gain_value(raw, pmap):
    meta = pmap.meta('eq.gain')
    db = gain_raw_to_db(raw)
    return ParamValue(raw=raw, physical=db, display=f'{db:.1f} dB',
                      confidence=meta.confidence, unit='dB', hypothesis=meta.hypothesis)


def _decode_bandwidth_value(raw, pmap):
    meta = pmap.meta('eq.bandwidth')
    octaves = bandwidth_raw_to_oct(raw)
    return ParamValue(raw=raw, physical=octaves, display=f'{octaves:.2f} Oct',
                      confidence=meta.confidence, unit='Oct', hypothesis=meta.hypothesis)


def decode_band(record, index=None, pmap=None):
    """Decode one 8-byte PEQ record without changing the raw bytes."""
    if not isinstance(record, (bytes, bytearray)) or len(record) != RECORD_SIZE:
        raise ValidationError('PEQ record must be exactly 8 bytes')
    record = bytes(record)
    pmap = pmap or default_parameter_map()
    freq_raw, gain_raw, bw_raw, pad0, pad1 = struct.unpack('<HHHBB', record)
    freq_meta = pmap.meta('eq.freq')
    freq_val = ParamValue(raw=freq_raw, physical=freq_raw, display=f'{freq_raw} Hz',
                          confidence=freq_meta.confidence, unit='Hz',
                          hypothesis=freq_meta.hypothesis)
    return PEQBand(index=index, record=record, freq=freq_val,
                   gain=_decode_gain_value(gain_raw, pmap),
                   bandwidth=_decode_bandwidth_value(bw_raw, pmap),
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
        field_id = _FIELD_IDS.get(field)
        if field_id is None:
            raise ValidationError(f'unknown PEQ field: {field}')
        meta = self.pmap.meta(field_id)
        require_write_permission(meta, experimental=exp, risk_acknowledged=risk)
        validate_range(meta, value)
        offset = index * RECORD_SIZE
        new_record = patch_record(self.block[offset:offset + 8], field, value)
        return self.block[:offset] + new_record + self.block[offset + 8:]


_FIELD_IDS = {
    'freq': 'eq.freq',
    'gain': 'eq.gain',
    'q': 'eq.q',
    'bandwidth': 'eq.bandwidth',
}


def patch_record(old, field, value):
    """Pure encoder: patch one field in an 8-byte record and preserve the rest.

    This function performs no I/O and never grants write permission; callers
    must still pass the Experimental Mode / Safety Layer gate before using the
    result on a device.
    """
    if not isinstance(old, (bytes, bytearray)) or len(old) != RECORD_SIZE:
        raise ValidationError('PEQ record must be exactly 8 bytes')
    old = bytes(old)
    field_id = _FIELD_IDS.get(field)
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
