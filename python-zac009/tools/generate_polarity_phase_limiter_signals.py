#!/usr/bin/env python3
"""Deterministic test-signal generator for ZAC-009 polarity/phase/limiter validation.

Offline only: writes WAV files and never opens a hardware device.
All signals are low-level line-level stimuli; see docs/hardware-validation-plan.md.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import struct
import wave
from pathlib import Path

SAMPLE_RATE = 48000
PCM_MAX = 32767
DEFAULT_OUT_DIR = (Path(__file__).resolve().parents[1] / 'docs' / 'examples'
                   / 'polarity-phase-limiter')

# Exact L1 input levels requested by the task, in order.
L1_STEPS_DBFS = (-40, -30, -24, -18, -12, -9, -6, -3)


def _pcm16(amplitude: float, phase: float) -> int:
    """Round a full-scale-normalized sample to signed 16-bit, clipped."""
    value = amplitude * math.sin(phase) * PCM_MAX
    return max(-PCM_MAX, min(PCM_MAX, int(round(value))))


def _write_stereo_wav(path: Path, frames: list[tuple[int, int]]) -> dict:
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = b''.join(struct.pack('<hh', left, right) for left, right in frames)
    with wave.open(str(path), 'wb') as wav:
        wav.setnchannels(2)
        wav.setsampwidth(2)
        wav.setframerate(SAMPLE_RATE)
        wav.writeframes(payload)
    return {
        'file': str(path),
        'sha256': hashlib.sha256(path.read_bytes()).hexdigest(),
        'payload_sha256': hashlib.sha256(payload).hexdigest(),
        'sample_rate': SAMPLE_RATE,
        'channels': 2,
        'sample_width_bytes': 2,
        'frames': len(frames),
        'duration_s': round(len(frames) / SAMPLE_RATE, 6),
        'peak_abs_sample': max((max(abs(a), abs(b)) for a, b in frames), default=0),
    }


def _stereo_tone(freq_hz: float, n_samples: int, amp_left: float, amp_right: float | None = None,
                 start_phase: float = 0.0) -> list[tuple[int, int]]:
    if amp_right is None:
        amp_right = amp_left
    out = []
    for i in range(n_samples):
        phase = start_phase + 2.0 * math.pi * freq_hz * i / SAMPLE_RATE
        out.append((_pcm16(amp_left, phase), _pcm16(amp_right, phase)))
    return out


def generate_p1_polarity(out_dir: Path) -> dict:
    """P1: two-second low-level stereo 1 kHz sine, identical L/R."""
    amp = 10 ** (-20.0 / 20.0)  # -20 dBFS
    frames = _stereo_tone(1000.0, int(2.0 * SAMPLE_RATE), amp)
    return _write_stereo_wav(out_dir / 'p1_polarity_1khz_stereo.wav', frames)


def _l1_frames() -> list[tuple[int, int]]:
    """L1: 1 kHz stepped amplitude, exact listed dBFS, 50 ms cosine transitions."""
    step_samples = int(1.5 * SAMPLE_RATE)
    ramp_samples = int(0.050 * SAMPLE_RATE)
    frames: list[tuple[int, int]] = []
    phase = 0.0
    for index, db in enumerate(L1_STEPS_DBFS):
        start_amp = 10 ** (L1_STEPS_DBFS[index - 1] / 20.0) if index else 0.0
        end_amp = 10 ** (db / 20.0)
        for i in range(step_samples + (ramp_samples if index < len(L1_STEPS_DBFS) - 1 else 0)):
            if index < len(L1_STEPS_DBFS) - 1 and i >= step_samples:
                frac = (i - step_samples) / ramp_samples
                env = 0.5 - 0.5 * math.cos(math.pi * frac)
                amp = start_amp + (end_amp - start_amp) * env
            elif index == 0:
                # Short 10 ms fade-in to avoid a click at file start.
                fade = min(i, int(0.010 * SAMPLE_RATE)) / max(1, int(0.010 * SAMPLE_RATE))
                amp = end_amp * fade
            else:
                amp = end_amp
            frames.append((_pcm16(amp, phase), _pcm16(amp, phase)))
            phase += 2.0 * math.pi * 1000.0 / SAMPLE_RATE
    return frames


def generate_l1_limiter_threshold(out_dir: Path) -> dict:
    return _write_stereo_wav(out_dir / 'l1_limiter_threshold_steps_1khz_stereo.wav', _l1_frames())


def _alternating_level_frames(cycles: int, low_dbfs: float, high_dbfs: float,
                              low_hold_s: float = 0.20, high_hold_s: float = 0.25,
                              ramp_s: float = 0.002) -> list[tuple[int, int]]:
    low = 10 ** (low_dbfs / 20.0)
    high = 10 ** (high_dbfs / 20.0)
    hold_low = int(low_hold_s * SAMPLE_RATE)
    hold_high = int(high_hold_s * SAMPLE_RATE)
    ramp = max(1, int(ramp_s * SAMPLE_RATE))
    frames: list[tuple[int, int]] = []
    phase = 0.0
    for _ in range(cycles):
        for target, hold, prev in ((low, hold_low, low), (high, hold_high, low)):
            # Ramp from the previous segment to target, then hold target.
            for i in range(ramp):
                frac = i / ramp
                env = 0.5 - 0.5 * math.cos(math.pi * frac)
                amp = prev + (target - prev) * env
                frames.append((_pcm16(amp, phase), _pcm16(amp, phase)))
                phase += 2.0 * math.pi * 1000.0 / SAMPLE_RATE
            for _i in range(hold):
                frames.append((_pcm16(target, phase), _pcm16(target, phase)))
                phase += 2.0 * math.pi * 1000.0 / SAMPLE_RATE
            prev = target
    return frames


def generate_l2_attack_release(out_dir: Path) -> dict:
    """L2: repeated 1 kHz low-level / higher-level segments for envelope timing."""
    frames = _alternating_level_frames(6, -26.0, -6.0, low_hold_s=0.20,
                                       high_hold_s=0.25, ramp_s=0.002)
    return _write_stereo_wav(out_dir / 'l2_limiter_attack_release_1khz_stereo.wav', frames)


def generate_l3_channel_independence(out_dir: Path) -> dict:
    """L3: identical stereo low/high bursts; modify only one channel's limiter."""
    frames = _alternating_level_frames(4, -26.0, -6.0, low_hold_s=0.25,
                                       high_hold_s=0.25, ramp_s=0.002)
    return _write_stereo_wav(out_dir / 'l3_limiter_channel_independence_1khz_stereo.wav', frames)


def generate_all(out_dir: Path) -> dict:
    """Generate P1, L1, L2, L3. P2 is intentionally not generated (not supported)."""
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    manifest = {
        'note': ('P2 continuous-phase signals are NOT generated: static analysis found no '
                 'continuous-phase host field or MCU support (see polarity-phase-analysis.md).'),
        'samples': {
            'P1': generate_p1_polarity(out_dir),
            'L1': generate_l1_limiter_threshold(out_dir),
            'L2': generate_l2_attack_release(out_dir),
            'L3': generate_l3_channel_independence(out_dir),
        },
        'l1_steps_dbfs': list(L1_STEPS_DBFS),
        'p2': {'status': 'DEFERRED_NOT_PREPARED',
               'reason': 'no statically supported continuous-phase control'},
    }
    manifest['files'] = sorted(p['file'] for p in manifest['samples'].values())
    return manifest


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out-dir', type=Path, default=DEFAULT_OUT_DIR)
    args = parser.parse_args(argv)
    manifest = generate_all(args.out_dir)
    print(json.dumps(manifest, indent=2, sort_keys=True))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
