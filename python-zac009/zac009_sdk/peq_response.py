"""Offline nominal PEQ frequency-response calculator.

This is an *offline prediction model*, not calibrated hardware fact.  It uses
the standard RBJ peaking-EQ biquad and the octave-bandwidth to Q mapping

    Q = sqrt(2**N) / (2**N - 1)

with ``fs = 48000.0`` Hz by default.  TEST-013's published nominal predictions
at 48 kHz use exactly this model.  The sample rate, filter topology, exact
bandwidth encoding and absolute Q remain INFERRED/nominal assumptions for
ZAC-009.
"""
import math
from collections.abc import Iterable

from .errors import ValidationError
from .peq import bandwidth_raw_to_oct

DEFAULT_SAMPLE_RATE_HZ = 48000.0
PEQ_RESPONSE_MODEL = (
    'RBJ peaking biquad with octave-bandwidth Q = sqrt(2**N)/(2**N - 1)')
PEQ_RESPONSE_CLASSIFICATION = 'INFERRED_NOMINAL_MODEL'
PEQ_RESPONSE_ASSUMPTIONS = (
    'Nominal/inferred model, not calibrated hardware fact: standard RBJ peaking EQ, '
    'octave-bandwidth Q = sqrt(2**N)/(2**N - 1), fs=48000 Hz assumed.  Tested PEQ '
    'runtime evidence is limited to H3 Bank04 block2 r17 (TEST-010/012/013).')


def _require_positive_finite(value, name):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValidationError(f'{name} must be a number, got {type(value).__name__}')
    if not math.isfinite(value):
        raise ValidationError(f'{name} must be finite, got {value!r}')
    if value <= 0:
        raise ValidationError(f'{name} must be > 0, got {value!r}')
    return float(value)


def _require_finite(value, name):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValidationError(f'{name} must be a number, got {type(value).__name__}')
    if not math.isfinite(value):
        raise ValidationError(f'{name} must be finite, got {value!r}')
    return float(value)


def bandwidth_oct_to_q(bandwidth_oct):
    """Map octave bandwidth N to Q: ``sqrt(2**N) / (2**N - 1)``.

    Nominal/inferred formula used by the standard peaking-EQ model.
    """
    bandwidth_oct = _require_positive_finite(bandwidth_oct, 'bandwidth_oct')
    if bandwidth_oct > 64:
        raise ValidationError(f'bandwidth_oct {bandwidth_oct} is too large for the model')
    oct_power = 2.0 ** bandwidth_oct
    return math.sqrt(oct_power) / (oct_power - 1.0)


def _resolve_q(bandwidth_oct, bandwidth_raw, q):
    provided = sum(value is not None for value in (bandwidth_oct, bandwidth_raw, q))
    if provided != 1:
        raise ValidationError(
            'provide exactly one of bandwidth_oct, bandwidth_raw or q')
    if q is not None:
        return _require_positive_finite(q, 'q')
    if bandwidth_raw is not None:
        if type(bandwidth_raw) is not int:
            raise ValidationError(
                f'bandwidth_raw must be an integer, got {type(bandwidth_raw).__name__}')
        bandwidth_oct = bandwidth_raw_to_oct(bandwidth_raw)
    return bandwidth_oct_to_q(bandwidth_oct)


def _validate_sample_rate(sample_rate_hz):
    sample_rate_hz = _require_positive_finite(sample_rate_hz, 'sample_rate_hz')
    return sample_rate_hz


def peq_band_response_db(freq_hz, *, center_hz, gain_db,
                         bandwidth_oct=None, bandwidth_raw=None, q=None,
                         sample_rate_hz=DEFAULT_SAMPLE_RATE_HZ):
    """Nominal RBJ peaking-EQ gain in dB at one frequency.

    Parameters are frequencies in Hz, gain in dB, and exactly one of
    ``bandwidth_oct`` (octaves), ``bandwidth_raw`` (u16 raw word using the
    INFERRED/HYPOTHESIS candidate ``oct = raw*0.01 + 0.05``) or ``q``.
    """
    fs = _validate_sample_rate(sample_rate_hz)
    freq_hz = _require_positive_finite(freq_hz, 'freq_hz')
    center_hz = _require_positive_finite(center_hz, 'center_hz')
    if freq_hz > fs / 2.0:
        raise ValidationError(f'freq_hz {freq_hz} exceeds Nyquist {fs / 2.0}')
    if center_hz >= fs / 2.0:
        raise ValidationError(f'center_hz {center_hz} must be below Nyquist {fs / 2.0}')
    gain_db = _require_finite(gain_db, 'gain_db')
    q_value = _resolve_q(bandwidth_oct, bandwidth_raw, q)

    amp = 10.0 ** (gain_db / 40.0)
    w0 = 2.0 * math.pi * center_hz / fs
    w = 2.0 * math.pi * freq_hz / fs
    alpha = math.sin(w0) / (2.0 * q_value)
    b0 = 1.0 + alpha * amp
    b1 = -2.0 * math.cos(w0)
    b2 = 1.0 - alpha * amp
    a0 = 1.0 + alpha / amp
    a1 = -2.0 * math.cos(w0)
    a2 = 1.0 - alpha / amp

    z1 = complex(math.cos(-w), math.sin(-w))
    z2 = z1 * z1
    numerator = b0 + b1 * z1 + b2 * z2
    denominator = a0 + a1 * z1 + a2 * z2
    magnitude = abs(numerator / denominator)
    if magnitude <= 0:
        return -math.inf
    return 20.0 * math.log10(magnitude)


def _is_scalar(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def peq_response_db(freqs, *, center_hz, gain_db,
                    bandwidth_oct=None, bandwidth_raw=None, q=None,
                    sample_rate_hz=DEFAULT_SAMPLE_RATE_HZ):
    """Nominal peaking-EQ response in dB for one frequency or a sequence.

    Returns a float for a scalar frequency and a list of floats for a sequence.
    """
    fs = _validate_sample_rate(sample_rate_hz)
    kwargs = dict(center_hz=center_hz, gain_db=gain_db, bandwidth_oct=bandwidth_oct,
                  bandwidth_raw=bandwidth_raw, q=q, sample_rate_hz=fs)
    if _is_scalar(freqs):
        return peq_band_response_db(freqs, **kwargs)
    if isinstance(freqs, (str, bytes, bytearray, dict)) or not isinstance(freqs, Iterable):
        raise ValidationError(
            'freqs must be a scalar frequency or an iterable of frequencies in Hz')
    out = []
    for freq in freqs:
        out.append(peq_band_response_db(freq, **kwargs))
    return out


def peq_response_delta_db(freqs, *, center_a_hz, center_b_hz, gain_db,
                          bandwidth_oct=None, bandwidth_raw=None, q=None,
                          sample_rate_hz=DEFAULT_SAMPLE_RATE_HZ):
    """Nominal B-minus-A response difference in dB (B response - A response).

    Useful for TEST-013 style frequency-shift predictions, e.g. center 775 ->
    1250 Hz at gain -6 dB and bandwidth raw 112 gives about
    ``[+1.907, +3.51, -3.51, -1.741]`` dB at 500/775/1250/2000 Hz.
    """
    fs = _validate_sample_rate(sample_rate_hz)
    common = dict(gain_db=gain_db, bandwidth_oct=bandwidth_oct,
                  bandwidth_raw=bandwidth_raw, q=q, sample_rate_hz=fs)
    if _is_scalar(freqs):
        a = peq_band_response_db(freqs, center_hz=center_a_hz, **common)
        b = peq_band_response_db(freqs, center_hz=center_b_hz, **common)
        return b - a
    a_curve = peq_response_db(freqs, center_hz=center_a_hz, **common)
    b_curve = peq_response_db(freqs, center_hz=center_b_hz, **common)
    return [b - a for a, b in zip(a_curve, b_curve)]
