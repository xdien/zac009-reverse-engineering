"""DCP680-derived time-delay hypothesis for r31[4:6].

DCP680 formatter FUN_004b4830 (offline static Task-5; verified-static on DCP):
  raw < 100  -> raw * 0.1 ms
  raw >= 100 -> (raw - 100) + 10.0 ms  ==  raw - 90.0 ms
  %0.1fms.  Boundary: 99 -> 9.9 ms, 100 -> 10.0 ms, 101 -> 11.0 ms,
  420 -> 330.0 ms (continuous, no gap/overlap).
DCP680 UI step handlers clamp raw to [0, 0x3c0] = [0, 960] (candidate only;
setter 0x4af9d0 has no clamp, and no ms->raw text parser was found).
This is a hypothesis/candidate for ZAC-009 r31[4:6]; not live-verified.
"""
import math

from .errors import ValidationError
from .metadata import ParamValue, UNVERIFIED_PEER

SPEED_OF_SOUND_M_S_20C = 343.0
CM_PER_MS = SPEED_OF_SOUND_M_S_20C / 10.0  # 34.3 cm per ms at 343 m/s
UI_MAX_RAW = 0x3C0  # 960: DCP680 UI clamp candidate (setter itself has no clamp)
MAX_UI_MS = 870.0   # decode_ms(960) = 870.0 ms candidate
HYPOTHESIS = ('DCP680 time formatter verified-static: raw<100 -> raw*0.1 ms; '
              'raw>=100 -> (raw-100)+10.0 ms = raw-90 ms; UI clamp [0,960] candidate; '
              'no ms->raw parser found; not live-verified for ZAC-009')
DISTANCE_HYPOTHESIS = ('1 ms of air propagation = 34.3 cm assuming 343 m/s at 20 C; '
                       'environmental/speed-of-sound hypothesis only')


def clamp_ui_raw_candidate(raw):
    """Clamp raw to the DCP680 UI candidate range [0, 960].

    This is a helper only; decode_time()/patch_r31_time() do NOT auto-clamp.
    """
    if type(raw) is not int:
        raise ValidationError('time raw must be an integer')
    return max(0, min(raw, UI_MAX_RAW))


def decode_ms(raw):
    """Decode raw u16 to milliseconds using the DCP680 hypothesis."""
    if type(raw) is not int or not 0 <= raw <= 0xFFFF:
        raise ValidationError('time raw must be an integer 0..65535')
    if raw < 100:
        return round(raw * 0.1, 4)
    return float(raw - 90)


def encode_raw(ms):
    """Encode milliseconds to raw u16 using the inverse hypothesis."""
    if (type(ms) not in (int, float) or not math.isfinite(ms) or ms < 0):
        raise ValidationError('time in ms must be a non-negative finite number')
    if ms < 10.0:
        raw = int(round(ms * 10.0))
        if not 0 <= raw <= 99:
            raise ValidationError('sub-10 ms value rounds outside raw 0..99')
        return raw
    raw = int(round(ms + 90.0))
    if not 100 <= raw <= 0xFFFF:
        raise ValidationError('time value outside raw 100..65535 range')
    return raw


def decode_time(raw):
    ms = decode_ms(raw)
    return ParamValue(raw=raw, physical=ms, display=f'{ms:.1f} ms',
                      confidence=UNVERIFIED_PEER, unit='ms', hypothesis=HYPOTHESIS)


def encode_time(ms):
    raw = encode_raw(ms)
    return decode_time(raw)


def ms_to_cm(ms):
    if type(ms) not in (int, float) or not math.isfinite(ms) or ms < 0:
        raise ValidationError('ms must be non-negative')
    return round(ms * CM_PER_MS, 4)


def cm_to_ms(cm):
    if type(cm) not in (int, float) or not math.isfinite(cm) or cm < 0:
        raise ValidationError('cm must be non-negative')
    return round(cm / CM_PER_MS, 4)


def patch_r31_time(old_record, raw):
    """Patch r31[4:6] in an 8-byte r31 record, preserving every other byte."""
    if not isinstance(old_record, (bytes, bytearray)) or len(old_record) != 8:
        raise ValidationError('r31 record must be exactly 8 bytes')
    if type(raw) is not int or not 0 <= raw <= 0xFFFF:
        raise ValidationError('time raw must be an integer 0..65535')
    out = bytearray(old_record)
    out[4:6] = raw.to_bytes(2, 'little')
    return bytes(out)
