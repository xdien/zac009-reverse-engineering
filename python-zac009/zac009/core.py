"""Spec-facing ZAC009 Core SDK v0.1 facade (lazy, offline-first).

This module is the single public entry point for the high-level ZAC-009
surface required by the Core SDK v0.1 spec.  It composes the existing
``zac009`` (frame/client) and ``zac009_sdk`` (codecs, SafetyLayer, preset)
packages and never modifies their legacy metadata/confidence values.

Import contract
---------------
``zac009_sdk`` imports ``zac009`` (one-way: ``zac009_sdk`` -> ``zac009``).
This module therefore lives behind the lazy ``__getattr__`` in
``zac009/__init__.py``: a plain ``import zac009`` does not import
``zac009_sdk``, and ``zac009/client.py`` never imports this module.

Public API (evaluated offline with ``ZAC009.mock()``)
-----------------------------------------------------
    from zac009 import ZAC009

    with ZAC009.mock() as dsp:          # in-memory MockDsp; no hardware I/O
        dsp.version                     # 'MLPH-EV1.03' (A2/09/04 verified)
        dsp.info()
        dsp.status()
        dsp.read_globals()
        dsp.read_globals_raw()
        dsp.master_volume()             # G1[0..1], TEST-009 window raw 48..66
        dsp.backup()                    # BackupSnapshot (read-only)

        ch = dsp.channel(8)             # public H1..H10 / 1..10 -> block 0..9
        ch.channel_id                   # 'H8'
        ch.block                        # 7  (internal 0..9)
        ch.read()
        ch.get_enabled()
        ch.get_polarity()
        ch.get_gain()
        ch.get_crossover()
        ch.get_routing()
        ch.get_eq(19)                   # EQ band 0..30
        ch.set_enabled(False)           # dry-run by default: no write frame
        ch.set_polarity(True)           # dry-run: 0=Normal, 1=Reverse (H3 verified)
        ch.set_gain(-6.0)
        ch.set_crossover(hpf_hz=60, lpf_hz=16000)
        ch.set_routing([0, 2])
        ch.set_eq(19, gain_db=-3.0)

        dsp.source.read_raw()           # 8 raw G0 bytes (A2/09/02)
        dsp.source.get_status()         # source label is UNKNOWN (read-only)

Indexing convention (single normalization point)
------------------------------------------------
public   : channel 1..10 or 'H1'..'H10'   -> internal Bank04 block 0..9 (n-1)
           (so public 10 is H10 -> block 9; public 8 is H8 -> block 7)
rejected : 0, 11+, 'H0', 'H11', bools, floats, non-int/str;
           internal block index 10 (and >= 10) is rejected everywhere
internal : routing lane 0..7, EQ band/record 0..30, record 0..36

``normalize_channel`` is the only converter between the public channel
number and the internal block index; the CLI and the Python path must both
go through it.

Write safety
------------
Every mutating method is a read-modify-write of the freshly read 8-byte
record: only the target field bytes change, every other byte (EQ on/preset,
time alignment, filter codes, EQ pad +6..7, r34..r36) is copied from the
current record.  Writes are:

  * dry-run by default (``dry_run=True`` returns the planned byte diff and
    never calls ``SafetyLayer.write_record``);
  * real only with ``dry_run=False`` AND ``confirm=True`` AND the
    ``SafetyLayer`` Experimental Mode gates (``experimental=True`` and
    ``risk_acknowledged=True`` on the ``ZAC009`` instance);
  * validated before serialization (strict 8-byte payload, verified runtime
    windows only, ``validate_write_target``: group 4 / block 0..9 / slot 0,
    ``validate_payload_policy``: r33 only ``0x00``/``0x64``);
  * checked by SafetyLayer backup + baseline assert + readback + byte diff;
  * ``persisted_verified`` stays ``False``: slot 0 may flush to EEPROM
    asynchronously, so RAM readback does not prove persistence.

No factory-reset, firmware-update, mode-switch or source-switch path exists
in this module.  Evidence levels are the spec vocabulary
(VERIFIED_STATIC / VERIFIED_RUNTIME / INFERRED / UNKNOWN) and never upgrade
a legacy ``zac009_sdk`` label.
"""
import math

from .client import APP_VERSION
from zac009_sdk.errors import (ExperimentalGateError, SafetyViolation, TransportError,
                               ValidationError)
from zac009_sdk.output import R31_OFFSET, R31_RECORD, patch_r31
from zac009_sdk.crossover import R32_OFFSET, R32_RECORD, patch_r32
from zac009_sdk.routing import LANES, R33_OFFSET, R33_RECORD, WEIGHT_FULL
from zac009_sdk.peq import (NUM_BANDS, PEQBand, PEQBandUpdate, PEQSettings,
                            bandwidth_oct_to_raw as _peq_bandwidth_oct_to_raw,
                            bandwidth_raw_to_oct as _peq_bandwidth_raw_to_oct,
                            decode_band, freq_hz_to_raw as _peq_freq_hz_to_raw,
                            freq_raw_to_hz as _peq_freq_raw_to_hz,
                            gain_db_to_raw as _peq_gain_db_to_raw,
                            gain_raw_to_db as _peq_gain_raw_to_db,
                            patch_record,
                            PEQ_FREQ_TRANSPORT_MIN, PEQ_FREQ_TRANSPORT_MAX,
                            PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ,
                            PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
                            PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ,
                            PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ,
                            PEQ_FREQ_VERIFIED_HARDWARE_SCOPE,
                            PEQ_FREQ_FUNCTIONAL_CLASSIFICATION,
                            PEQ_FREQ_ENCODING_CLASSIFICATION,
                            PEQ_GAIN_RAW_MIN, PEQ_GAIN_RAW_MAX,
                            PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES,
                            PEQ_GAIN_FUNCTIONAL_CLASSIFICATION,
                            PEQ_GAIN_ENCODING_CLASSIFICATION,
                            PEQ_BANDWIDTH_RAW_MIN, PEQ_BANDWIDTH_RAW_MAX,
                            PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES,
                            PEQ_BANDWIDTH_FUNCTIONAL_CLASSIFICATION,
                            PEQ_BANDWIDTH_ENCODING_CLASSIFICATION,
                            PEQ_BANDWIDTH_ENCODING_STATUS,
                            PEQ_VERIFIED_CHANNEL, PEQ_VERIFIED_BLOCK, PEQ_VERIFIED_RECORD,
                            PEQ_RUNTIME_VERIFIED_SCOPE, PEQ_R31_6_CLASSIFICATION,
                            PEQ_R31_6_NOTE,
                            PEQ_FREQ_EVIDENCE, PEQ_GAIN_EVIDENCE, PEQ_BANDWIDTH_EVIDENCE,
                            PEQ_EVIDENCE)
from zac009_sdk.peq_response import (DEFAULT_SAMPLE_RATE_HZ, PEQ_RESPONSE_MODEL,
                                     PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_ASSUMPTIONS,
                                     bandwidth_oct_to_q, peq_band_response_db,
                                     peq_response_db, peq_response_delta_db)
from zac009_sdk.preset import sha256
from zac009_sdk.safety import (SafetyLayer, validate_payload_policy,
                               validate_write_target)

CORE_VERSION = '0.1'

BANK04_GROUP = 4
BLOCK_COUNT = 10
BLOCK_SIZE = 296
RECORD_SIZE = 8
RECORDS_PER_BLOCK = 37  # 0..36 (0x00..0x24)
GLOBALS_SIZE = 24       # G0 + G1 + G2
EQ_BANDS = NUM_BANDS    # 31 PEQ bands, EQ records 0..30

R31_GAIN_REFERENCE_RAW = 600
# TEST-006 (H8, raw 480..600, deviation < 0.1 dB): the only verified gain window.
R31_GAIN_RAW_MIN = 480
R31_GAIN_RAW_MAX = 600

# TEST-009 (G1[0..1] on H8, raw 48..66, raw 66 = 0 dB reference).
G1_MASTER_VOLUME_RAW_MIN = 48
G1_MASTER_VOLUME_RAW_MAX = 66
G1_MASTER_VOLUME_REFERENCE_RAW = 66

R32_FREQ_MIN = 1
R32_FREQ_MAX = 20000

R33_LANE_ON = WEIGHT_FULL          # 0x64
R33_LANE_OFF = 0x00
R33_VERIFIED_LANE_VALUES = (R33_LANE_OFF, R33_LANE_ON)

EQ_FREQ_MIN = PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ      # 20 Hz static candidate
EQ_FREQ_MAX = PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ      # 20000 Hz static candidate
EQ_FREQ_TRANSPORT_MIN = PEQ_FREQ_TRANSPORT_MIN      # 0x0000 u16 wire only
EQ_FREQ_TRANSPORT_MAX = PEQ_FREQ_TRANSPORT_MAX      # 0xFFFF u16 wire only
EQ_FREQ_VERIFIED_VALUES_HZ = PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ  # H3 r17: 775, 1250 only
EQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ = PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ
EQ_FREQ_VERIFIED_HARDWARE_SCOPE = PEQ_FREQ_VERIFIED_HARDWARE_SCOPE
EQ_VERIFIED_HARDWARE_SCOPE = PEQ_FREQ_VERIFIED_HARDWARE_SCOPE
EQ_GAIN_RAW_MIN = PEQ_GAIN_RAW_MIN
EQ_GAIN_RAW_MAX = PEQ_GAIN_RAW_MAX                 # software sanity range only
EQ_GAIN_VERIFIED_RAW_VALUES = PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES  # H3 r17: 540, 593
EQ_BANDWIDTH_RAW_MIN = PEQ_BANDWIDTH_RAW_MIN       # software sanity range (0.05 Oct)
EQ_BANDWIDTH_RAW_MAX = PEQ_BANDWIDTH_RAW_MAX       # software sanity range (10.05 Oct)
EQ_BANDWIDTH_VERIFIED_RAW_VALUES = PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES  # 112, 224
EQ_FUNCTIONAL_CLASSIFICATION = 'VERIFIED_RUNTIME'
EQ_ENCODING_CLASSIFICATION = 'INFERRED'
EQ_VERIFIED_CHANNEL = PEQ_VERIFIED_CHANNEL
EQ_VERIFIED_BLOCK = PEQ_VERIFIED_BLOCK
EQ_VERIFIED_RECORD = PEQ_VERIFIED_RECORD
EQ_VERIFIED_SCOPE_NOTE = PEQ_RUNTIME_VERIFIED_SCOPE
EQ_BANDWIDTH_ENCODING_STATUS = PEQ_BANDWIDTH_ENCODING_STATUS
EQ_R31_6_CLASSIFICATION = PEQ_R31_6_CLASSIFICATION
EQ_R31_6_NOTE = PEQ_R31_6_NOTE

# Phase 2 runtime evidence (2026-12-26): functional delay on H3 is
# VERIFIED_RUNTIME for the tested raw values; the numerical encoding remains
# INFERRED and the internal sample rate, maximum supported delay and EEPROM
# persistence are NOT independently verified.
TIME_ALIGNMENT_SAMPLE_RATE_HZ = 48000
TIME_ALIGNMENT_SECONDS_PER_UNIT = 1.0 / TIME_ALIGNMENT_SAMPLE_RATE_HZ
TIME_ALIGNMENT_UNIT_US = 1_000_000.0 / TIME_ALIGNMENT_SAMPLE_RATE_HZ
TIME_ALIGNMENT_RAW_MIN = 0
TIME_ALIGNMENT_RAW_MAX = 0xFFFF          # u16 transport only, NOT a safe write window
TIME_ALIGNMENT_VERIFIED_RAW_VALUES = (0, 5, 10, 20)  # H3 bench-tested safe values
TIME_ALIGNMENT_VERIFIED_CHANNEL = 'H3'
TIME_ALIGNMENT_CLASSIFICATION = 'VERIFIED_RUNTIME'
TIME_ALIGNMENT_ENCODING_CLASSIFICATION = 'INFERRED'

# Polarity runtime evidence (2026-12-26): r31[1] (block offset 0xF9) binary
# polarity on H3 verified via A/B/A write/restore plus operator waveform
# observation. Encoding 0=Normal, 1=Reverse applies only to tested H3 values;
# other values, other outputs and continuous phase/degrees remain UNKNOWN.
POLARITY_VERIFIED_CHANNEL = 'H3'
POLARITY_VERIFIED_RAW_VALUES = (0x00, 0x01)
POLARITY_CLASSIFICATION = 'VERIFIED_RUNTIME'
POLARITY_NORMAL_RAW = 0x00
POLARITY_REVERSE_RAW = 0x01

PERSISTENCE_NOTE = (
    'slot=0 writes may be flushed to EEPROM asynchronously by the firmware; '
    'the write is NOT RAM-only, and a RAM readback does not prove persistence. '
    'Power loss before the EEPROM flush may lose the change.')

# ---------------------------------------------------------------------------
# Evidence vocabulary (spec section 2) and curated field matrix.
# It never upgrades a legacy zac009_sdk label: legacy untouched fields stay
# unverified-peer / unverified-data; a field is labelled with spec vocabulary
# only where firmware static analysis or a hardware test (TEST-001..009)
# backs the exact listed condition/limit.
# ---------------------------------------------------------------------------
VERIFIED_STATIC = 'VERIFIED_STATIC'
VERIFIED_RUNTIME = 'VERIFIED_RUNTIME'
INFERRED = 'INFERRED'
UNKNOWN = 'UNKNOWN'
EVIDENCE_LEVELS = (VERIFIED_STATIC, VERIFIED_RUNTIME, INFERRED, UNKNOWN)

FIELD_EVIDENCE = {
    'output.enable': (
        VERIFIED_RUNTIME,
        'TEST-008A M1/M2 on H8: r31+0 0x00 -> output silent, 0x01 -> audio restored; '
        'values other than 0x00/0x01 and other outputs UNKNOWN'),
    'output.gain': (
        VERIFIED_RUNTIME,
        'TEST-006 on H8: r31+2..3 u16 LE, gain_db = (raw - 600) / 10, raw 480..600 '
        'measured deviation < 0.1 dB, raw 600 = 0 dB reference; raw > 600, raw < 480 '
        'and other outputs UNKNOWN'),
    'output.polarity': (
        VERIFIED_RUNTIME,
        'H3 A/B/A runtime validation (2026-12-26), Bank04 block 2, record 0x1F, '
        'r31[1] at block offset 0xF9: raw 0 -> 1 write ACK 0x51/readback verified '
        '(block SHA 3b0499a7edfdb96de9a9848b1a55d7eb181e53be363e3f3a20230ef8516d3a2a), '
        'then restore 0 readback verified (block SHA '
        'b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f), H1 block 0 '
        'unchanged; operator reported waveform inversion, 1 kHz sine burst H1/H3 '
        'simultaneous with opposite polarity, and no additional delay observable at '
        'current oscilloscope resolution. Encoding 0=Normal, 1=Reverse verified on H3 '
        'only; other values, other outputs and continuous phase/degree are UNKNOWN; '
        'no quantitative phase/amplitude measurement claimed'),
    'output.time_alignment': (
        VERIFIED_RUNTIME,
        'Time Alignment functionality VERIFIED_RUNTIME on H3, Bank04 block 2, record '
        '0x1F, r31[4:6] u16 LE, for tested raw values 0/5/10/20: writes/readbacks '
        'byte-verified; raw 20 sine-burst H3 lagged H1 by ~2 divisions at 200 us/div '
        '(~400 us); after restore raw 0 H1/H3 appeared simultaneous within scope '
        'resolution; A/B/A causal waveform validation reported; no significant gain '
        'change or distortion. Independent burst repeatability remains pending. '
        'Numerical encoding is separate and INFERRED (raw/48000), internal DSP sample '
        'rate NOT independently verified, maximum supported delay UNKNOWN, EEPROM '
        'persistence NOT verified; other outputs/values UNKNOWN; other bytes preserved'),
    'output.time_alignment.encoding': (
        INFERRED,
        'Provisional numerical encoding delay_seconds = raw / 48000 (20.833 us/unit); '
        'raw 5/10/20 observed horizontal shifts are consistent with this fit (raw 20 '
        'burst ~400 us versus predicted 416.67 us at coarse 2-division scope reading); '
        'independent burst repeatability, multi-frequency replication and the internal '
        'DSP sample rate are NOT independently verified; other encodings not excluded'),
    'output.time_alignment.max_delay': (
        UNKNOWN,
        'Maximum supported delay/raw is not established; u16 raw 0..65535 is only the '
        'transport range and is NOT treated as a verified safe write window; default '
        'writes accept only H3-tested safe values 0/5/10/20 unless explicitly overridden'),
    'output.time_alignment.persistence': (
        UNKNOWN,
        'EEPROM persistence is NOT verified: ACK and RAM readback do not prove it; '
        'EEPROM flush is asynchronous and power-cycle/persistence testing is pending '
        '(persisted_verified=false)'),
    'output.eq_on': (
        UNKNOWN,
        'r31+6: DCP680 peer EQ on/off label; ZAC semantics UNKNOWN. TEST-011 showed no '
        'observable amplitude change when toggling r31[6] 0->1->0 at tested points; '
        'r31[6] is NOT implemented or claimed as an EQ bypass/enable; preserved '
        'byte-for-byte by RMW'),
    'output.eq_preset': (
        UNKNOWN,
        'r31+7: DCP680 peer EQ preset index candidate; ZAC observed 0x06 unverified; '
        'preserved byte-for-byte by RMW'),
    'master_volume': (
        VERIFIED_RUNTIME,
        'TEST-009 on H8: G1[0..1] u16 LE, reference raw 66 = 0 dB; measured 60 -> -5.92 dB, '
        '54 -> -12.04 dB, 48 -> -17.68 dB; raw - 66 is an approximation (absolute deviation '
        '0.00 / +0.08 / -0.04 / +0.32 dB at raw 66 / 60 / 54 / 48; per-step slope deviation '
        '<= 0.06 dB/step); whole range, raw < 48, raw > 66 and effect on all outputs UNKNOWN'),
    'crossover.hpf_freq': (
        VERIFIED_RUNTIME,
        'TEST-002 on H8: r32+0..1 HPF frequency in Hz (write 60 -> 1000 Hz read back '
        'byte-exact at 0x100..0x101; restored to 60 Hz byte-exact in TEST-004 step 1); '
        'user-reported TEST-003 baseline at HPF 1000 Hz shows 250/500 Hz at the 160 mV '
        'noise floor vs 275/329 mV at 1000/2000 Hz; only 60 Hz and 1000 Hz tested'),
    'crossover.lpf_freq': (
        VERIFIED_RUNTIME,
        'TEST-001 on H8: r32+4..5 LPF frequency in Hz (raw 16000 -> 100 read back at '
        '0x104..0x105, user-reported bass-only output, restore byte-exact; only 16000 Hz '
        'and 100 Hz tested)'),
    'crossover.hpf_filter_code': (
        INFERRED,
        'TEST-003 on H8 (r32+3 0x01 -> 0x03 with HPF 1000 Hz, readback diff 0x103 only): '
        'user-reported follow-up in the TEST-004 handoff (2026-12-23T11:33Z, not in the '
        'committed test-003-report) reports a steeper transition, ~7.5 dB lower at 750 Hz '
        'after noise-floor estimation; nominal dB/oct, filter family and order UNKNOWN; '
        'preserved byte-for-byte by RMW'),
    'crossover.hpf_type_code': (
        UNKNOWN,
        'r32+2: DCP680 type enum candidate only; not consumed/proven on ZAC; '
        'preserved byte-for-byte by RMW'),
    'crossover.lpf_type_code': (
        UNKNOWN,
        'r32+6: DCP680 type enum candidate only; not consumed/proven on ZAC; '
        'preserved byte-for-byte by RMW'),
    'crossover.lpf_filter_code': (
        UNKNOWN,
        'r32+7: DCP680 mode-dependent slope enum; the mode selector is not in the '
        '8-byte record; preserved byte-for-byte by RMW'),
    'routing.lanes': (
        VERIFIED_RUNTIME,
        'TEST-004/TEST-005 on H8: r33 8 lanes written with 0x00/0x64, record-confined '
        'readback diff, baseline SHA restored (TEST-005 T5); only 0x00/0x64 are '
        'conservative API values'),
    'routing.lane_semantics': (
        INFERRED,
        'mode 0x04 listening: H1/H3 Left, H2/H4/H10 Right, H5..H8 both, H9 sub band; '
        '4 co-phased lanes ~+12 dB (TEST-005); not independently measured'),
    'eq.freq': (
        VERIFIED_RUNTIME,
        'TEST-013 on H3 Bank04 block2 record r17 (0x11), fixed gain raw540/bandwidth '
        'raw112: moving frequency raw 775<->1250 moved the selective PEQ center from 775 '
        'to 1250 Hz; B-A1 normalized +1.8277@500, +3.1482@775, -3.1482@1250, '
        '-1.4876@2000 dB; nominal prediction RMS residual 0.2882 dB; A2-A1 max 0.1066 dB; '
        'S4-S0 max 0.1028 dB. Frequency-shift functionality VERIFIED_RUNTIME on H3 r17 '
        'for tested values 775/1250 Hz ONLY; numerical raw-Hz encoding INFERRED; u16 '
        'transport range 0..65535 is NOT a hardware operating range; documented/static ISO '
        'candidate 20..20000 Hz is not all runtime-verified; all 310 bands/channels NOT '
        'independently verified; persisted_verified=false'),
    'eq.freq.encoding': (
        INFERRED,
        'Raw u16 LE interpreted as frequency in Hz is INFERRED (static layout, observed '
        'ISO ladder and TEST-013 center shift support it; not a full-range numerical '
        'calibration). u16 transport range 0..65535 is encoding/transport only, NOT a '
        'hardware operating range; static/documented ISO candidate 20..20000 Hz is not '
        'all runtime-verified'),
    'eq.freq.hardware_operating_range': (
        VERIFIED_RUNTIME,
        'Verified hardware operating values are ONLY 775 and 1250 Hz on H3 Bank04 block2 '
        'r17 (TEST-013 conditions); not a continuous/full operating range; all 310 '
        'bands/channels are NOT independently verified; static candidate 20..20000 Hz and '
        'u16 range 0..65535 are not verified hardware ranges'),
    'eq.gain': (
        VERIFIED_RUNTIME,
        'TEST-010/012/013 on H3 Bank04 block2 record r17: functional PEQ gain effect '
        'VERIFIED_RUNTIME for tested raw values 593 and 540 only (center attenuation '
        '-5.1068 dB at 775 Hz vs nominal -5.3 dB for raw 593->540; raw 540 held fixed in '
        'TEST-012/013); numerical encoding raw*0.1-60 dB (raw 600 ~= 0 dB) is INFERRED; '
        'only one 11-point sweep, not a full calibration; software range raw 0..1200 is '
        'not a verified hardware range; other bands/channels not independently verified; '
        'persisted_verified=false'),
    'eq.gain.encoding': (
        INFERRED,
        'Gain encoding db = raw*0.1 - 60.0 dB and inverse raw = round((db+60)/0.1); '
        'raw 600 ~= 0 dB candidate. Runtime-supported only for tested raw 593/540 on H3 '
        'r17; not a full calibration and software range raw 0..1200 is not a verified '
        'hardware operating range'),
    'eq.bandwidth': (
        VERIFIED_RUNTIME,
        'TEST-012 on H3 Bank04 block2 record r17, fixed gain540/freq775: bandwidth raw '
        '112<->224 increased attenuation at 500 and 1250 Hz; B-A1 normalized -1.8659 dB@500, '
        '0.0000@775, -1.8748 dB@1250; A1=A2. Functional bandwidth effect VERIFIED_RUNTIME '
        'on H3 r17 for tested raw values 112/224 only; octave-bandwidth candidate '
        'raw*0.01+0.05 Oct (112->1.17 Oct, 224->2.29 Oct) is INFERRED/HYPOTHESIS strongly '
        'supported (nominal RMS residual 0.0882 dB); direct Q=raw/100 contradicted '
        '(RMS 2.9070 dB, opposite direction); exact formula/full range not calibrated; '
        'all 310 bands/channels not independently verified; persisted_verified=false'),
    'eq.bandwidth.encoding': (
        INFERRED,
        'Octave-bandwidth candidate oct = raw*0.01 + 0.05 (raw 112 -> 1.17 Oct, raw 224 '
        '-> 2.29 Oct) strongly supported HYPOTHESIS on H3 r17; direct Q=raw/100 is '
        'contradicted (RMS 2.9070 dB vs 0.0882 dB octave model); exact formula, absolute Q '
        'and full range are not calibrated'),
    'eq.q': (
        VERIFIED_RUNTIME,
        'Alias of eq.bandwidth: functional bandwidth effect VERIFIED_RUNTIME on H3 r17 '
        'for tested raw 112/224 only; octave-bandwidth candidate oct = raw*0.01 + 0.05 '
        '(INFERRED/HYPOTHESIS strongly supported); direct Q=raw/100 contradicted; all 310 '
        'bands/channels not independently verified; persisted_verified=false'),
    'eq.unknown_pad': (
        UNKNOWN,
        'r00..r30+6..7 unknown; preserved byte-for-byte by RMW'),
    'r34': (
        UNKNOWN,
        'r34 opaque at the MCU (no consumer/clamp/scale); peer candidate names only; '
        'preserved byte-for-byte by RMW'),
    'r35': (
        UNKNOWN,
        'r35 opaque at the MCU (no consumer/clamp/scale); peer candidate names only; '
        'preserved byte-for-byte by RMW'),
    'r36': (
        UNKNOWN,
        'r36 8-byte name string candidate (zero in observed exports); preserved '
        'byte-for-byte by RMW'),
    'source.g0_0': (
        UNKNOWN,
        'G0[0] is the leading Input Source / mode candidate: factory default 0x04 in '
        'app_restore_settings (VERIFIED_STATIC), observed 0x02 with Bluetooth connected '
        'and 0x04 with Bluetooth off on one bench unit; the official source value table '
        'is UNKNOWN - do not name 0x02/0x04 as Bluetooth/RCA'),
    'source.g0_flags': (
        VERIFIED_STATIC,
        'G0[2] flags byte (not a fixed config value): bit0 set after restore, bit1 '
        'mirrors DSP peer status (status & 0x30) in the USART2 IRQ'),
    'globals.g0_unknown': (
        UNKNOWN,
        'G0[1], G0[3], G0[4..7]: no verified meaning or MCU consumer; preserved '
        'byte-for-byte by RMW and never written by core v0.1'),
    'globals.g1_unknown': (
        UNKNOWN,
        'G1[2], G1[3..4], G1[5], G1[7]: no verified meaning or MCU consumer; preserved '
        'byte-for-byte by RMW and never written by core v0.1'),
    'globals.g1_gate': (
        VERIFIED_STATIC,
        'G1[6] gate byte: while 0 the USART2 serializer forces G1 byte0 to 0 (mute); '
        'never write it'),
    'globals.g2': (
        UNKNOWN,
        'G2 has no MCU consumer; 8 bytes are data-based only'),
}


def evidence_of(field):
    """Return ``{'field', 'level', 'basis'}`` for a field in FIELD_EVIDENCE."""
    try:
        level, basis = FIELD_EVIDENCE[field]
    except KeyError as exc:
        raise ValidationError(f'unknown evidence field: {field!r}') from exc
    return {'field': field, 'level': level, 'basis': basis}


def _ev(field):
    level, basis = FIELD_EVIDENCE[field]
    return {'evidence': level, 'basis': basis}


# ---------------------------------------------------------------------------
# Normalization (single choke point for public -> internal indices)
# ---------------------------------------------------------------------------
def normalize_channel(index):
    """Translate public channel index to ``(internal_block, channel_id)``.

    Public form is ``1..10`` or ``'H1'..'H10'`` (case-insensitive) -> internal
    Bank04 block ``0..9`` (``n - 1``).  ``0``, ``10`` as an internal block,
    ``11+``, ``'H0'``, ``'H11'``, bools and floats are rejected.
    """
    if isinstance(index, bool):
        raise ValidationError('channel index must be 1..10 or "H1".."H10", not bool')
    if isinstance(index, int):
        number = index
    elif isinstance(index, str):
        text = index.strip().upper()
        if text.startswith('H'):
            text = text[1:]
        if not (text.isascii() and text.isdigit()):
            raise ValidationError(
                f'channel index {index!r} is not a public channel id (1..10 or "H1".."H10")')
        number = int(text)
    else:
        raise ValidationError(
            f'channel index must be 1..10 or "H1".."H10", got {type(index).__name__}')
    if not 1 <= number <= 10:
        raise ValidationError(
            f'channel index {index!r} outside public range H1..H10 (1..10); '
            'internal block index 0..9 is not a public channel id and block >= 10 is rejected')
    return number - 1, f'H{number}'


def normalize_lanes(lanes):
    """Validate a routing lane set (lane indices 0..7) and return a sorted tuple."""
    if lanes is None or isinstance(lanes, (str, bytes, bytearray, dict)):
        raise ValidationError('lanes must be an iterable of lane indices 0..7 (e.g. [0, 2])')
    try:
        items = list(lanes)
    except TypeError as exc:
        raise ValidationError('lanes must be an iterable of lane indices 0..7') from exc
    out = []
    for lane in items:
        if isinstance(lane, bool) or not isinstance(lane, int) or not 0 <= lane < LANES:
            raise ValidationError(f'route lane {lane!r} outside 0..7')
        if lane in out:
            raise ValidationError(f'duplicate route lane {lane}')
        out.append(lane)
    return tuple(sorted(out))


def _require_number(value, name):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValidationError(f'{name} must be a number, got {type(value).__name__}')
    if isinstance(value, float) and not math.isfinite(value):
        raise ValidationError(f'{name} must be finite, got {value!r}')
    return value


def _require_int_hz(value, name, low, high):
    if isinstance(value, bool) or not isinstance(value, int):
        raise ValidationError(f'{name} must be an integer frequency in Hz, got {type(value).__name__}')
    if not low <= value <= high:
        raise ValidationError(f'{name} = {value} Hz outside {low}..{high} Hz')
    return value


def raw_to_gain_db(raw):
    """TEST-006 output gain law: ``gain_db = (raw - 600) / 10`` (raw 480..600)."""
    return round((raw - R31_GAIN_REFERENCE_RAW) / 10.0, 2)


def gain_db_to_raw(gain_db):
    """Encode output gain dB to the verified raw window (480..600, i.e. 0..-12 dB)."""
    _require_number(gain_db, 'gain_db')
    raw = int(round(R31_GAIN_REFERENCE_RAW + gain_db * 10.0))
    if not R31_GAIN_RAW_MIN <= raw <= R31_GAIN_RAW_MAX:
        raise ValidationError(
            f'output gain {gain_db} dB -> raw {raw} outside the verified runtime window '
            f'raw {R31_GAIN_RAW_MIN}..{R31_GAIN_RAW_MAX} (-12.0..0.0 dB, TEST-006 on H8); '
            'out-of-window values are UNVERIFIED and rejected by core v0.1')
    return raw


def eq_gain_db_to_raw(gain_db):
    """PEQ band gain codec: ``raw = round((gain_db + 60) / 0.1)`` (INFERRED).

    raw 540 -> -6.0 dB, raw 593 -> -0.7 dB; only those tested raw values are
    runtime-supported on H3 r17.  Software sanity range raw 0..1200 is not a
    verified hardware window.
    """
    _require_number(gain_db, 'gain_db')
    raw = _peq_gain_db_to_raw(gain_db)
    if not EQ_GAIN_RAW_MIN <= raw <= EQ_GAIN_RAW_MAX:
        raise ValidationError(
            f'PEQ gain {gain_db} dB -> raw {raw} outside {EQ_GAIN_RAW_MIN}..{EQ_GAIN_RAW_MAX}')
    return raw


def eq_gain_raw_to_db(raw):
    """PEQ band gain decode: ``db = raw*0.1 - 60.0`` (INFERRED)."""
    return _peq_gain_raw_to_db(raw)


def eq_freq_raw_to_hz(raw):
    """Decode PEQ frequency raw u16 as Hz (INFERRED; transport 0..65535 only)."""
    return _peq_freq_raw_to_hz(raw)


def eq_freq_hz_to_raw(hz):
    """Encode PEQ frequency Hz (static candidate 20..20000; runtime-tested 775/1250)."""
    hz = _require_int_hz(hz, 'freq_hz', EQ_FREQ_MIN, EQ_FREQ_MAX)
    return _peq_freq_hz_to_raw(hz)


def eq_bandwidth_raw_to_oct(raw):
    """Decode PEQ bandwidth raw as octaves: ``raw*0.01 + 0.05`` (INFERRED/HYPOTHESIS)."""
    return _peq_bandwidth_raw_to_oct(raw)


def bandwidth_oct_to_raw(bandwidth_oct):
    """PEQ bandwidth codec candidate: ``raw = round((oct - 0.05) * 100)``.

    raw 112 -> 1.17 Oct, raw 224 -> 2.29 Oct.  The octave model is
    INFERRED/HYPOTHESIS strongly supported; direct Q=raw/100 is contradicted.
    """
    _require_number(bandwidth_oct, 'bandwidth_oct')
    return _peq_bandwidth_oct_to_raw(bandwidth_oct)


def _time_raw(raw):
    if isinstance(raw, bool) or not isinstance(raw, int):
        raise ValidationError(f'time alignment raw must be an int (u16), got {raw!r}')
    if not TIME_ALIGNMENT_RAW_MIN <= raw <= TIME_ALIGNMENT_RAW_MAX:
        raise ValidationError(
            f'time alignment raw {raw} outside u16 transport range '
            f'{TIME_ALIGNMENT_RAW_MIN}..{TIME_ALIGNMENT_RAW_MAX}; maximum supported '
            'delay is not independently verified')
    return raw


def time_raw_is_verified_safe(raw):
    """Whether ``raw`` is in the H3 bench-tested safe write set (0/5/10/20)."""
    return _time_raw(raw) in TIME_ALIGNMENT_VERIFIED_RAW_VALUES


def time_raw_to_seconds(raw):
    """Inferred delay seconds for r31[4:6] raw: ``raw / 48000``.

    This conversion covers the u16 transport range only and does NOT make a
    value a safe write; the encoding is INFERRED and the internal DSP sample
    rate is not independently verified.
    """
    return _time_raw(raw) / TIME_ALIGNMENT_SAMPLE_RATE_HZ


def time_raw_to_ms(raw):
    """Provisional delay milliseconds for r31[4:6] raw (20.833 us per unit)."""
    return time_raw_to_seconds(raw) * 1000.0


def time_seconds_to_raw(delay_seconds):
    """Nearest u16 raw for a non-negative delay under the provisional 48 kHz fit."""
    _require_number(delay_seconds, 'delay_seconds')
    if delay_seconds < 0:
        raise ValidationError(f'delay_seconds must be >= 0, got {delay_seconds!r}')
    max_seconds = TIME_ALIGNMENT_RAW_MAX / TIME_ALIGNMENT_SAMPLE_RATE_HZ
    if delay_seconds > max_seconds:
        raise ValidationError(
            f'delay_seconds {delay_seconds!r} exceeds provisional u16 transport ceiling '
            f'{max_seconds}; maximum supported delay is not independently verified')
    return _time_raw(int(round(delay_seconds * TIME_ALIGNMENT_SAMPLE_RATE_HZ)))


def time_ms_to_raw(delay_ms):
    """Nearest u16 raw for a non-negative delay in milliseconds (provisional fit)."""
    _require_number(delay_ms, 'delay_ms')
    if delay_ms < 0:
        raise ValidationError(f'delay_ms must be >= 0, got {delay_ms!r}')
    return time_seconds_to_raw(delay_ms / 1000.0)


def _eq_band_index(band):
    if isinstance(band, bool) or not isinstance(band, int) or not 0 <= band < EQ_BANDS:
        raise ValidationError(f'EQ band {band!r} outside 0..30')
    return band


def _u16(data, offset):
    return int.from_bytes(data[offset:offset + 2], 'little')


# ---------------------------------------------------------------------------
# Spec-facing decoders (pure functions over raw bytes)
# ---------------------------------------------------------------------------
def _decode_enabled(r31):
    raw = r31[0]
    enabled = True if raw == 1 else False if raw == 0 else None
    return {'raw': raw, 'enabled': enabled, **_ev('output.enable'),
            'note': 'only 0x00/0x01 verified on H8 (TEST-008A); other values UNKNOWN'}


def _decode_polarity(r31):
    raw = r31[1]
    if raw == POLARITY_NORMAL_RAW:
        inverted = False
        label = 'Normal'
    elif raw == POLARITY_REVERSE_RAW:
        inverted = True
        label = 'Reverse'
    else:
        inverted = None
        label = 'UNKNOWN'
    return {
        'raw': raw,
        'inverted': inverted,
        'label': label,
        'encoding': '0 = Normal, 1 = Reverse',
        'classification': POLARITY_CLASSIFICATION,
        'functional_classification': POLARITY_CLASSIFICATION,
        'verified_scope': {
            'channel': POLARITY_VERIFIED_CHANNEL,
            'tested_raw_values': list(POLARITY_VERIFIED_RAW_VALUES),
        },
        'other_values_verified': False,
        'other_outputs_verified': False,
        'persistence_verified': False,
        **_ev('output.polarity'),
        'note': (
            'r31[1] (block offset 0xF9) functional polarity inversion VERIFIED_RUNTIME '
            'on H3 for raw 0x00 (Normal) and 0x01 (Reverse) only; other values, other '
            'outputs, continuous phase/degrees and EEPROM persistence are UNKNOWN; '
            'no quantitative phase or amplitude measurement claimed'),
    }


def _decode_gain(r31):
    raw = _u16(r31, 2)
    in_window = R31_GAIN_RAW_MIN <= raw <= R31_GAIN_RAW_MAX
    return {
        'raw': raw,
        'gain_db': raw_to_gain_db(raw),
        'gain_db_formula': '(raw - 600) / 10',
        'reference_raw': R31_GAIN_REFERENCE_RAW,
        'verified_window': {
            'raw_min': R31_GAIN_RAW_MIN, 'raw_max': R31_GAIN_RAW_MAX,
            'gain_db_min': -12.0, 'gain_db_max': 0.0, 'output': 'H8 only',
            'test': 'TEST-006',
        },
        'in_verified_window': in_window,
        **_ev('output.gain'),
        'note': 'raw > 600, raw < 480 and other outputs are UNKNOWN',
    }


def _decode_time_alignment(r31):
    raw = _u16(r31, 4)
    delay_ms = time_raw_to_ms(raw)
    return {
        'raw': raw,
        'delay_seconds': time_raw_to_seconds(raw),
        'delay_ms': delay_ms,
        'delay_us': delay_ms * 1000.0,
        'display': f'{delay_ms:.4f} ms',
        'units_per_second': TIME_ALIGNMENT_SAMPLE_RATE_HZ,
        'unit_us': TIME_ALIGNMENT_UNIT_US,
        'provisional_sample_rate_hz': TIME_ALIGNMENT_SAMPLE_RATE_HZ,
        'classification': TIME_ALIGNMENT_CLASSIFICATION,
        'functional_classification': TIME_ALIGNMENT_CLASSIFICATION,
        'encoding_classification': TIME_ALIGNMENT_ENCODING_CLASSIFICATION,
        'verified_scope': {
            'channel': TIME_ALIGNMENT_VERIFIED_CHANNEL,
            'tested_raw_values': list(TIME_ALIGNMENT_VERIFIED_RAW_VALUES),
            'independent_burst_repeatability': False,
        },
        'encoding_provisional': 'delay_seconds = raw / 48000',
        'sample_rate_verified': False,
        'max_supported_verified': False,
        'persistence_verified': False,
        'burst_repeatability_verified': False,
        'encoding_evidence': {'evidence': TIME_ALIGNMENT_ENCODING_CLASSIFICATION,
                              'basis': FIELD_EVIDENCE['output.time_alignment.encoding'][1]},
        'max_delay_evidence': {'evidence': FIELD_EVIDENCE['output.time_alignment.max_delay'][0],
                               'basis': FIELD_EVIDENCE['output.time_alignment.max_delay'][1]},
        'persistence_evidence': {'evidence': FIELD_EVIDENCE['output.time_alignment.persistence'][0],
                                 'basis': FIELD_EVIDENCE['output.time_alignment.persistence'][1]},
        **_ev('output.time_alignment'),
        'note': ('functional Time Alignment verified on H3 for tested raw 0/5/10/20; '
                 'raw/48000 numerical encoding is INFERRED; internal DSP sample rate, '
                 'maximum supported delay and EEPROM persistence are NOT independently '
                 'verified; independent burst repeatability remains pending'),
    }


def _decode_crossover(r32):
    hpf = _u16(r32, 0)
    lpf = _u16(r32, 4)

    def freq(raw, field):
        return {'raw': raw, 'hz': raw, 'unit': 'Hz', **_ev(field),
                'note': 'field order + Hz unit bench-verified on H8 only; finite set of values tested'}

    return {
        'record_hex': r32.hex(),
        'hpf_freq': freq(hpf, 'crossover.hpf_freq'),
        'lpf_freq': freq(lpf, 'crossover.lpf_freq'),
        'hpf_type_code': {'raw': r32[2], 'label': None, **_ev('crossover.hpf_type_code')},
        'hpf_filter_code': {'raw': r32[3], 'label': None, **_ev('crossover.hpf_filter_code')},
        'lpf_type_code': {'raw': r32[6], 'label': None, **_ev('crossover.lpf_type_code')},
        'lpf_filter_code': {'raw': r32[7], 'label': None, **_ev('crossover.lpf_filter_code')},
        'no_slope_db_claim': True,
        'filter_code_bytes_preserved_by_rmw': True,
    }


def _decode_routing(r33):
    lanes = list(r33)
    return {
        'record_hex': r33.hex(),
        'lanes': lanes,
        'active_lanes': [i for i, value in enumerate(lanes) if value == R33_LANE_ON],
        'off_lanes': [i for i, value in enumerate(lanes) if value == R33_LANE_OFF],
        'outside_verified_values': [
            {'lane': i, 'raw': value} for i, value in enumerate(lanes)
            if value not in R33_VERIFIED_LANE_VALUES],
        'verified_values': {'off': R33_LANE_OFF, 'on': R33_LANE_ON},
        **_ev('routing.lanes'),
        'lane_semantics': _ev('routing.lane_semantics'),
    }


def _decode_eq_band(record, index):
    freq_raw = _u16(record, 0)
    gain_raw = _u16(record, 2)
    bw_raw = _u16(record, 4)
    gain_db = round(_peq_gain_raw_to_db(gain_raw), 2)
    octaves = round(_peq_bandwidth_raw_to_oct(bw_raw), 2)
    return {
        'band': index,
        'record_hex': record.hex(),
        'freq': {
            'raw': freq_raw,
            'hz_candidate': freq_raw,
            'hz': freq_raw,
            'encoding_candidate': 'raw u16 LE interpreted as Hz (INFERRED)',
            'functional_classification': EQ_FUNCTIONAL_CLASSIFICATION,
            'encoding_classification': EQ_ENCODING_CLASSIFICATION,
            'verified_scope': {
                'channel': EQ_VERIFIED_CHANNEL, 'block': EQ_VERIFIED_BLOCK,
                'record': EQ_VERIFIED_RECORD,
                'tested_raw_values_hz': list(EQ_FREQ_VERIFIED_VALUES_HZ),
                'test': 'TEST-013', 'note': EQ_VERIFIED_HARDWARE_SCOPE,
            },
            'transport_range': {
                'min': EQ_FREQ_TRANSPORT_MIN, 'max': EQ_FREQ_TRANSPORT_MAX,
                'note': 'u16 wire field only; NOT a hardware operating range',
            },
            'static_candidate_range_hz': {
                'min': EQ_FREQ_MIN, 'max': EQ_FREQ_MAX,
                'note': 'documented/static ISO candidate; not all runtime-verified',
            },
            'all_bands_verified': False,
            'persistence_verified': False,
            'encoding_evidence': {'evidence': FIELD_EVIDENCE['eq.freq.encoding'][0],
                                  'basis': FIELD_EVIDENCE['eq.freq.encoding'][1]},
            **_ev('eq.freq'),
        },
        'gain': {
            'raw': gain_raw,
            'gain_db_candidate': gain_db,
            'gain_db_formula_candidate': 'raw * 0.1 - 60.0',
            'functional_classification': EQ_FUNCTIONAL_CLASSIFICATION,
            'encoding_classification': EQ_ENCODING_CLASSIFICATION,
            'verified_scope': {
                'channel': EQ_VERIFIED_CHANNEL, 'block': EQ_VERIFIED_BLOCK,
                'record': EQ_VERIFIED_RECORD,
                'tested_raw_values': list(EQ_GAIN_VERIFIED_RAW_VALUES),
                'test': 'TEST-010/012/013', 'note': EQ_VERIFIED_SCOPE_NOTE,
            },
            'software_range_raw': {'min': EQ_GAIN_RAW_MIN, 'max': EQ_GAIN_RAW_MAX,
                                   'note': 'software sanity only; not a verified hardware window'},
            'all_bands_verified': False,
            'persistence_verified': False,
            'encoding_evidence': {'evidence': FIELD_EVIDENCE['eq.gain.encoding'][0],
                                  'basis': FIELD_EVIDENCE['eq.gain.encoding'][1]},
            **_ev('eq.gain'),
        },
        'bandwidth': {
            'raw': bw_raw,
            'octaves_candidate': octaves,
            'octaves_formula_candidate': 'raw * 0.01 + 0.05',
            'encoding_status': EQ_BANDWIDTH_ENCODING_STATUS,
            'functional_classification': EQ_FUNCTIONAL_CLASSIFICATION,
            'encoding_classification': EQ_ENCODING_CLASSIFICATION,
            'verified_scope': {
                'channel': EQ_VERIFIED_CHANNEL, 'block': EQ_VERIFIED_BLOCK,
                'record': EQ_VERIFIED_RECORD,
                'tested_raw_values': list(EQ_BANDWIDTH_VERIFIED_RAW_VALUES),
                'test': 'TEST-012', 'note': EQ_VERIFIED_SCOPE_NOTE,
            },
            'direct_q_raw_over_100_contradicted': True,
            'all_bands_verified': False,
            'persistence_verified': False,
            'encoding_evidence': {'evidence': FIELD_EVIDENCE['eq.bandwidth.encoding'][0],
                                  'basis': FIELD_EVIDENCE['eq.bandwidth.encoding'][1]},
            **_ev('eq.bandwidth'),
        },
        'reserved_hex': record[6:8].hex(),
        'reserved': _ev('eq.unknown_pad'),
        'r31_6_classification': EQ_R31_6_CLASSIFICATION,
        'r31_6_is_eq_bypass': False,
        'all_bands_verified': False,
        'persistence_verified': False,
    }


def _decode_master_volume(g1):
    raw = _u16(g1, 0)
    in_window = G1_MASTER_VOLUME_RAW_MIN <= raw <= G1_MASTER_VOLUME_RAW_MAX
    return {
        'raw': raw,
        'gain_db': raw - G1_MASTER_VOLUME_REFERENCE_RAW,
        'gain_db_formula': 'raw - 66',
        'reference_raw': G1_MASTER_VOLUME_REFERENCE_RAW,
        'reference_gain_db': 0.0,
        'verified_window': {
            'raw_min': G1_MASTER_VOLUME_RAW_MIN, 'raw_max': G1_MASTER_VOLUME_RAW_MAX,
            'output': 'H8 only', 'test': 'TEST-009',
            'step_note': ('per-step slope about -1 dB/raw, deviation <= 0.06 dB/step; '
                          'absolute deviation from raw - 66 is up to 0.32 dB at raw 48 '
                          'over the 4 measured points only'),
        },
        'in_verified_window': in_window,
        **_ev('master_volume'),
        'note': ('whole-range law, raw < 48, raw > 66 and whether all outputs follow are '
                 'UNKNOWN (raw 42 was written but not measured; bench stopped at the 26 mV '
                 'noise floor; measurements at H8 only)'),
    }


def _decode_globals(raw24):
    g0, g1, g2 = raw24[0:8], raw24[8:16], raw24[16:24]
    return {
        'raw_hex': raw24.hex(),
        'G0': {
            'raw_hex': g0.hex(),
            'source_or_mode_byte': {'raw': g0[0], 'label': 'UNKNOWN', **_ev('source.g0_0')},
            'unknown1': {'raw': g0[1], **_ev('globals.g0_unknown')},
            'flags': {
                'raw': g0[2],
                'boot_ready_bit0': bool(g0[2] & 0x01),
                'peer_status_bit1': bool(g0[2] & 0x02),
                **_ev('source.g0_flags'),
            },
            'field3': {'raw': g0[3], **_ev('globals.g0_unknown')},
            'reserved4_7_hex': {'hex': g0[4:8].hex(), **_ev('globals.g0_unknown')},
        },
        'G1': {
            'raw_hex': g1.hex(),
            'master_volume': _decode_master_volume(g1),
            'unknown2': {'raw': g1[2], **_ev('globals.g1_unknown')},
            'unknown3_4_hex': {'hex': g1[3:5].hex(), **_ev('globals.g1_unknown')},
            'unknown5': {'raw': g1[5], **_ev('globals.g1_unknown')},
            'gate': {'raw': g1[6], 'open': g1[6] != 0, **_ev('globals.g1_gate')},
            'unknown7': {'raw': g1[7], **_ev('globals.g1_unknown')},
        },
        'G2': {'raw_hex': g2.hex(), **_ev('globals.g2')},
    }


def _decode_source_status(g0):
    return {
        'raw_hex': g0.hex(),
        'source_byte': {'raw': g0[0], 'label': 'UNKNOWN', 'name': None,
                        **_ev('source.g0_0')},
        'flags': {
            'raw': g0[2],
            'boot_ready_bit0': bool(g0[2] & 0x01),
            'peer_status_bit1': bool(g0[2] & 0x02),
            **_ev('source.g0_flags'),
        },
        'unknown_bytes': {'byte1': g0[1], 'byte3': g0[3], 'reserved4_7_hex': g0[4:8].hex(),
                          **_ev('globals.g0_unknown')},
        'read_only': True,
        'switch_api': False,
        'note': ('read-only in core v0.1: no source-switching API for unverified source values; '
                 '0x02/0x04 are bench observations, never official source names'),
        'pending_hardware_validation': [
            'map every G0[0] value to a physical input (RCA / Bluetooth / other)',
            'capture the USART2 frame sent to the peer DSP on a source change',
            'confirm the G0[0] <-> Bank 03 relationship',
            'confirm any source priority / auto-switch mechanism',
        ],
    }


# ---------------------------------------------------------------------------
# Facade objects
# ---------------------------------------------------------------------------
class SourceAccess:
    """Read-only Input Source accessor (``dsp.source``).

    Only ``read_raw()`` and ``get_status()`` exist: source switching is not
    verified for any value, so no write/switch path is exposed.
    """

    def __init__(self, dsp):
        self._dsp = dsp

    def read_raw(self):
        """Return the raw 8-byte G0 global block (A2/09/02). Read-only."""
        return self._dsp.read_globals_raw()[0:8]

    def get_status(self):
        """Return the decoded G0 source view; the source label is always UNKNOWN."""
        return _decode_source_status(self.read_raw())

    def __repr__(self):
        return f'SourceAccess(dsp={self._dsp!r})'


class Channel:
    """High-level per-output facade bound to one internal Bank04 block (0..9)."""

    def __init__(self, dsp, index):
        if not isinstance(dsp, ZAC009):
            raise ValidationError('Channel must be created by ZAC009.channel(...)')
        block, channel_id = normalize_channel(index)
        self._dsp = dsp
        self.block = block
        self.channel_id = channel_id
        self.number = block + 1

    # -- read helpers ----------------------------------------------------
    def _read_block(self):
        return self._dsp._read_block(self.block)

    def read(self):
        """Decode the current Bank04 block into spec-facing dicts (read-only)."""
        block = self._read_block()
        r31 = block[R31_OFFSET:R31_OFFSET + RECORD_SIZE]
        r32 = block[R32_OFFSET:R32_OFFSET + RECORD_SIZE]
        r33 = block[R33_OFFSET:R33_OFFSET + RECORD_SIZE]
        return {
            'channel': self.channel_id,
            'block': self.block,
            'block_size': len(block),
            'block_sha256': sha256(block),
            'enabled': _decode_enabled(r31),
            'polarity': _decode_polarity(r31),
            'gain': _decode_gain(r31),
            'time_alignment': _decode_time_alignment(r31),
            'crossover': _decode_crossover(r32),
            'routing': _decode_routing(r33),
            'record_hex': {
                'r31': r31.hex(), 'r32': r32.hex(), 'r33': r33.hex(),
                'r34': block[0x110:0x118].hex(), 'r35': block[0x118:0x120].hex(),
                'r36': block[0x120:0x128].hex(),
            },
        }

    def get_enabled(self):
        block = self._read_block()
        return _decode_enabled(block[R31_OFFSET:R31_OFFSET + RECORD_SIZE])

    def get_polarity(self):
        """Read/decode r31+1 (0xF9): 0=Normal, 1=Reverse verified on H3 only."""
        block = self._read_block()
        return _decode_polarity(block[R31_OFFSET:R31_OFFSET + RECORD_SIZE])

    def get_gain(self):
        block = self._read_block()
        return _decode_gain(block[R31_OFFSET:R31_OFFSET + RECORD_SIZE])

    def get_time_alignment(self):
        """Read/decode r31[4:6]: functional delay VERIFIED_RUNTIME on H3;
        numerical encoding INFERRED; limits/persistence unverified."""
        block = self._read_block()
        return _decode_time_alignment(block[R31_OFFSET:R31_OFFSET + RECORD_SIZE])

    def get_crossover(self):
        block = self._read_block()
        return _decode_crossover(block[R32_OFFSET:R32_OFFSET + RECORD_SIZE])

    def get_routing(self):
        block = self._read_block()
        return _decode_routing(block[R33_OFFSET:R33_OFFSET + RECORD_SIZE])

    def get_eq(self, band):
        index = _eq_band_index(band)
        block = self._read_block()
        record = block[index * RECORD_SIZE:(index + 1) * RECORD_SIZE]
        return _decode_eq_band(record, index)

    def get_eq_typed(self, band):
        """Typed PEQ read: return :class:`PEQBand` preserving pad bytes +6..+7."""
        index = _eq_band_index(band)
        block = self._read_block()
        record = block[index * RECORD_SIZE:(index + 1) * RECORD_SIZE]
        return decode_band(record, index)

    # -- write machinery (RMW + dry-run + safety gates) -------------------
    def _plan_and_write(self, record_index, new_record, *, dry_run, confirm, note,
                        evidence, basis, old_block=None):
        """Validate, build the byte diff and only then (maybe) call SafetyLayer.

        The ``dry_run`` branch returns before ``SafetyLayer.write_record`` is
        ever referenced, so a dry run is structurally incapable of writing.
        """
        new_record = bytes(new_record)
        if len(new_record) != RECORD_SIZE:
            raise ValidationError(f'record payload must be exactly {RECORD_SIZE} bytes, '
                                  f'got {len(new_record)}')
        # Validate target + value policy BEFORE any I/O.
        validate_write_target(BANK04_GROUP, self.block, record_index, new_record)
        validate_payload_policy(record_index, new_record)

        block = self._read_block() if old_block is None else bytes(old_block)
        if len(block) != BLOCK_SIZE:
            raise ValidationError(f'expected a {BLOCK_SIZE}-byte Bank04 block, got {len(block)}')
        start = record_index * RECORD_SIZE
        old_record = block[start:start + RECORD_SIZE]
        diff = [
            {'offset': start + i, 'record': record_index, 'record_offset': i,
             'old': f'{old:02x}', 'new': f'{new:02x}'}
            for i, (old, new) in enumerate(zip(old_record, new_record)) if old != new
        ]
        base = {
            'channel': self.channel_id,
            'block': self.block,
            'record': record_index,
            'old_record_hex': old_record.hex(),
            'new_record_hex': new_record.hex(),
            'diff': diff,
            'changed_bytes': len(diff),
            'block_sha256_before': sha256(block),
            'evidence': evidence,
            'basis': basis,
            'note': note,
            'persisted_verified': False,
            'persistence_note': PERSISTENCE_NOTE,
        }
        if dry_run:
            return {**base, 'dry_run': True, 'written': False, 'status': 'dry_run'}
        if confirm is not True:
            raise SafetyViolation(
                'real write requires dry_run=False AND confirm=True (CLI: explicit --apply '
                '+ confirmation); no write frame was sent')
        result = self._dsp._safety.write_record(
            block=self.block, record=record_index, payload=new_record,
            expected_old_record=old_record, note=note or 'zac009.core write')
        out = dict(result)
        out.update({
            'dry_run': False,
            'written': True,
            'channel': self.channel_id,
            'record_diff': diff,
            'changed_bytes': len(diff),
            'evidence': evidence,
            'basis': basis,
        })
        return out

    def set_enabled(self, enabled, *, dry_run=True, confirm=False):
        """Set r31+0 output enable/mute: True -> 0x01 enabled, False -> 0x00 muted."""
        if not isinstance(enabled, bool):
            raise ValidationError(
                'set_enabled expects a bool: True -> 0x01 (enabled), False -> 0x00 (muted/disabled)')
        block = self._read_block()
        old_record = block[R31_OFFSET:R31_OFFSET + RECORD_SIZE]
        new_record = patch_r31(old_record, 'enable', int(enabled))
        result = self._plan_and_write(
            R31_RECORD, new_record, dry_run=dry_run, confirm=confirm, old_block=block,
            note=f'r31+0 output enable -> {int(enabled)} (TEST-008A)',
            evidence=VERIFIED_RUNTIME, basis=FIELD_EVIDENCE['output.enable'][1])
        result['enabled'] = enabled
        return result

    def set_polarity(self, inverted, *, dry_run=True, confirm=False):
        """Set r31+1 (0xF9) polarity: False -> 0x00 Normal, True -> 0x01 Reverse.

        Verified functional inversion on H3 only for raw 0/1; other values and
        outputs are UNKNOWN. Read-modify-write preserves all unrelated bytes.
        Dry-run by default; only the single r31[1] byte changes.
        """
        if not isinstance(inverted, bool):
            raise ValidationError(
                'set_polarity expects a bool: False -> 0x00 Normal, True -> 0x01 Reverse')
        raw = POLARITY_REVERSE_RAW if inverted else POLARITY_NORMAL_RAW
        label = 'Reverse' if inverted else 'Normal'
        block = self._read_block()
        old_record = block[R31_OFFSET:R31_OFFSET + RECORD_SIZE]
        old_raw = old_record[1]
        new_record = patch_r31(old_record, 'polarity', raw)
        result = self._plan_and_write(
            R31_RECORD, new_record, dry_run=dry_run, confirm=confirm, old_block=block,
            note=(f'r31+1 polarity {old_raw} -> {raw} ({label}); H3 '
                  f'{POLARITY_CLASSIFICATION} for raw 0/1 only; all other bytes preserved'),
            evidence=POLARITY_CLASSIFICATION, basis=FIELD_EVIDENCE['output.polarity'][1])
        result.update({
            'polarity_raw': raw,
            'inverted': inverted,
            'polarity_label': label,
            'classification': POLARITY_CLASSIFICATION,
            'verified_scope': {
                'channel': POLARITY_VERIFIED_CHANNEL,
                'tested_raw_values': list(POLARITY_VERIFIED_RAW_VALUES),
            },
            'other_values_verified': False,
            'other_outputs_verified': False,
            'persistence_verified': False,
        })
        return result

    def set_gain(self, gain_db, *, dry_run=True, confirm=False):
        """Set r31+2..3 output gain in dB (verified window -12.0..0.0 dB / raw 480..600)."""
        raw = gain_db_to_raw(gain_db)
        block = self._read_block()
        old_record = block[R31_OFFSET:R31_OFFSET + RECORD_SIZE]
        new_record = patch_r31(old_record, 'level', raw)
        result = self._plan_and_write(
            R31_RECORD, new_record, dry_run=dry_run, confirm=confirm, old_block=block,
            note=f'r31+2..3 output gain {gain_db} dB -> raw {raw} (TEST-006)',
            evidence=VERIFIED_RUNTIME, basis=FIELD_EVIDENCE['output.gain'][1])
        result['gain_db'] = raw_to_gain_db(raw)
        result['gain_raw'] = raw
        return result

    def set_time_alignment(self, *, raw=None, delay_ms=None, delay_seconds=None,
                           dry_run=True, confirm=False, allow_unverified=False):
        """Patch r31[4:6] time-alignment raw (inferred ``delay = raw / 48000 s``).

        Provide exactly one of ``raw`` (u16 0..65535), ``delay_ms`` or
        ``delay_seconds``. Default writes are restricted to the H3-tested safe
        values ``0/5/10/20``; the u16 transport range is NOT a safe write
        window. Pass ``allow_unverified=True`` to override explicitly. The
        functional delay is VERIFIED_RUNTIME on H3; the numerical encoding,
        sample rate, max delay and EEPROM persistence are not verified. Dry-run
        by default; only the two r31[4:6] bytes change.
        """
        choices = sum(value is not None for value in (raw, delay_ms, delay_seconds))
        if choices != 1:
            raise ValidationError(
                'set_time_alignment needs exactly one of raw, delay_ms or delay_seconds')
        if raw is not None:
            raw_value = _time_raw(raw)
        elif delay_ms is not None:
            raw_value = time_ms_to_raw(delay_ms)
        else:
            raw_value = time_seconds_to_raw(delay_seconds)
        safe_verified = raw_value in TIME_ALIGNMENT_VERIFIED_RAW_VALUES
        if not safe_verified and not allow_unverified:
            raise ValidationError(
                f'time-alignment raw {raw_value} is not a verified safe write value; '
                f'allowed H3-tested values are {TIME_ALIGNMENT_VERIFIED_RAW_VALUES}; '
                'u16 0..65535 is transport range only, not a safe hardware range; '
                'pass allow_unverified=True explicitly to override')
        block = self._read_block()
        old_record = block[R31_OFFSET:R31_OFFSET + RECORD_SIZE]
        old_raw = _u16(old_record, 4)
        new_record = patch_r31(old_record, 'time', raw_value)
        delay_ms_value = time_raw_to_ms(raw_value)
        note = (
            f'r31[4:6] time alignment raw {old_raw} -> {raw_value} '
            f'({delay_ms_value:.4f} ms inferred raw/48000; functional '
            f'{TIME_ALIGNMENT_CLASSIFICATION} H3 tested values; encoding '
            f'{TIME_ALIGNMENT_ENCODING_CLASSIFICATION}; sample rate/max delay/'
            f'persistence NOT independently verified)')
        result = self._plan_and_write(
            R31_RECORD, new_record, dry_run=dry_run, confirm=confirm, old_block=block,
            note=note, evidence=FIELD_EVIDENCE['output.time_alignment'][0],
            basis=FIELD_EVIDENCE['output.time_alignment'][1])
        result.update({
            'time_raw': raw_value,
            'delay_seconds': time_raw_to_seconds(raw_value),
            'delay_ms': delay_ms_value,
            'delay_us': delay_ms_value * 1000.0,
            'classification': TIME_ALIGNMENT_CLASSIFICATION,
            'encoding_classification': TIME_ALIGNMENT_ENCODING_CLASSIFICATION,
            'safe_verified_value': safe_verified,
            'verified_safe_raw_values': list(TIME_ALIGNMENT_VERIFIED_RAW_VALUES),
            'sample_rate_verified': False,
            'max_supported_verified': False,
            'persistence_verified': False,
        })
        return result

    def set_crossover(self, *, hpf_hz=None, lpf_hz=None, dry_run=True, confirm=False):
        """Patch r32 HPF/LPF frequency words; filter-code bytes are preserved by RMW."""
        if hpf_hz is None and lpf_hz is None:
            raise ValidationError('set_crossover needs hpf_hz and/or lpf_hz')
        if hpf_hz is not None:
            _require_int_hz(hpf_hz, 'hpf_hz', R32_FREQ_MIN, R32_FREQ_MAX)
        if lpf_hz is not None:
            _require_int_hz(lpf_hz, 'lpf_hz', R32_FREQ_MIN, R32_FREQ_MAX)
        block = self._read_block()
        old_record = block[R32_OFFSET:R32_OFFSET + RECORD_SIZE]
        new_record = old_record
        if hpf_hz is not None:
            new_record = patch_r32(new_record, 'hpf_freq', hpf_hz)
        if lpf_hz is not None:
            new_record = patch_r32(new_record, 'lpf_freq', lpf_hz)
        note = ('r32 frequency patch; filter-code bytes +2/+3/+6/+7 preserved byte-for-byte; '
                'no dB/oct slope claim (TEST-001/TEST-002)')
        basis_parts = []
        if hpf_hz is not None:
            basis_parts.append('HPF: ' + FIELD_EVIDENCE['crossover.hpf_freq'][1])
        if lpf_hz is not None:
            basis_parts.append('LPF: ' + FIELD_EVIDENCE['crossover.lpf_freq'][1])
        result = self._plan_and_write(
            R32_RECORD, new_record, dry_run=dry_run, confirm=confirm, old_block=block,
            note=note, evidence=VERIFIED_RUNTIME, basis=' | '.join(basis_parts))
        if hpf_hz is not None:
            result['hpf_hz'] = hpf_hz
        if lpf_hz is not None:
            result['lpf_hz'] = lpf_hz
        return result

    def set_routing(self, lanes, *, dry_run=True, confirm=False):
        """Set the complete r33 lane set: listed lanes 0x64 (on), others 0x00 (off)."""
        selected = normalize_lanes(lanes)
        new_record = bytes(R33_LANE_ON if i in selected else R33_LANE_OFF
                           for i in range(LANES))
        result = self._plan_and_write(
            R33_RECORD, new_record, dry_run=dry_run, confirm=confirm,
            note=f'r33 routing matrix lanes={list(selected)} (TEST-004/TEST-005)',
            evidence=VERIFIED_RUNTIME, basis=FIELD_EVIDENCE['routing.lanes'][1])
        result['active_lanes'] = list(selected)
        result['lanes'] = list(new_record)
        return result

    def _apply_eq_patches(self, index, patches, *, dry_run, confirm, source):
        if not patches:
            raise ValidationError('PEQ patch requires at least one field')
        block = self._read_block()
        start = index * RECORD_SIZE
        old_record = block[start:start + RECORD_SIZE]
        new_record = old_record
        for field, raw in patches:
            new_record = patch_record(new_record, field, raw)
        note = (f'PEQ band {index} patch {[f for f, _ in patches]} ({source}); '
                'unknown bytes +6..7 and all unrelated records preserved byte-for-byte; '
                'functional effect VERIFIED_RUNTIME only on H3 r17 tested values; '
                'numerical encoding INFERRED; r31[6] NOT an EQ bypass')
        field_evidence = {'freq': 'eq.freq', 'gain': 'eq.gain', 'q': 'eq.bandwidth'}
        basis = ' | '.join(
            f'{field}: {FIELD_EVIDENCE[field_evidence[field]][1]}'
            for field, _ in patches)
        result = self._plan_and_write(
            index, new_record, dry_run=dry_run, confirm=confirm, old_block=block,
            note=note, evidence=VERIFIED_RUNTIME, basis=basis)
        result.update({
            'band': index,
            'patched_fields': [field for field, _ in patches],
            'functional_classification': VERIFIED_RUNTIME,
            'encoding_classification': INFERRED,
            'encoding_status': (EQ_BANDWIDTH_ENCODING_STATUS if 'q' in
                                [field for field, _ in patches] else None),
            'verified_scope': {
                'channel': EQ_VERIFIED_CHANNEL, 'block': EQ_VERIFIED_BLOCK,
                'record': EQ_VERIFIED_RECORD,
                'tested_values': {
                    'freq_hz': list(EQ_FREQ_VERIFIED_VALUES_HZ),
                    'gain_raw': list(EQ_GAIN_VERIFIED_RAW_VALUES),
                    'bandwidth_raw': list(EQ_BANDWIDTH_VERIFIED_RAW_VALUES),
                },
                'note': EQ_VERIFIED_SCOPE_NOTE,
            },
            'r31_6_classification': EQ_R31_6_CLASSIFICATION,
            'r31_6_is_eq_bypass': False,
            'all_bands_verified': False,
            'persistence_verified': False,
        })
        return result

    def set_eq(self, band, *, freq_hz=None, gain_db=None, bandwidth_oct=None,
               dry_run=True, confirm=False):
        """Patch one PEQ band (EQ record 0..30); +6..7 unknown bytes preserved by RMW.

        Field functionality is VERIFIED_RUNTIME on H3 r17 only for the tested
        values; numerical encodings are INFERRED.  r31[6] is not touched and is
        never treated as an EQ bypass/enable.  Dry-run by default.
        """
        index = _eq_band_index(band)
        if freq_hz is None and gain_db is None and bandwidth_oct is None:
            raise ValidationError('set_eq needs freq_hz, gain_db and/or bandwidth_oct')
        patches = []
        if freq_hz is not None:
            patches.append(('freq', eq_freq_hz_to_raw(
                _require_int_hz(freq_hz, 'freq_hz', EQ_FREQ_MIN, EQ_FREQ_MAX))))
        if gain_db is not None:
            patches.append(('gain', eq_gain_db_to_raw(gain_db)))
        if bandwidth_oct is not None:
            patches.append(('q', bandwidth_oct_to_raw(bandwidth_oct)))
        return self._apply_eq_patches(index, patches, dry_run=dry_run, confirm=confirm,
                                      source='set_eq')

    def set_eq_typed(self, band, update, *, dry_run=True, confirm=False):
        """Typed PEQ write via :class:`PEQSettings` or :class:`PEQBandUpdate`.

        Routes through :meth:`_plan_and_write` (SafetyLayer RMW, dry-run default,
        explicit ``dry_run=False, confirm=True`` plus Experimental Mode gates).
        Only the requested field bytes change; unknown +6..7 and unrelated
        records are preserved byte-for-byte.
        """
        if not isinstance(update, (PEQSettings, PEQBandUpdate)):
            raise ValidationError('set_eq_typed expects PEQSettings or PEQBandUpdate')
        index = _eq_band_index(band)
        patches = update.to_patches()
        result = self._apply_eq_patches(index, patches, dry_run=dry_run,
                                        confirm=confirm, source='set_eq_typed')
        result['typed_update'] = type(update).__name__
        result['typed_update_fields'] = update.to_dict()
        return result

    def __repr__(self):
        return f'Channel({self.channel_id}, block={self.block})'


class ZAC009:
    """High-level, safety-gated ZAC-009 facade (Core SDK v0.1).

    Use :meth:`connect` for a real USB HID device or :meth:`mock` for the
    in-memory protocol simulator (no hardware access).
    """

    def __init__(self, transport, *, address=None, experimental=False,
                 risk_acknowledged=False, expected_version=APP_VERSION,
                 resource=None, mock_device=None):
        if transport is None:
            raise ValidationError('a transport implementing the DspTransport protocol is required')
        self._transport = transport
        self._resource = resource
        self._mock_device = mock_device
        self._safety = SafetyLayer(
            transport, experimental=experimental, risk_acknowledged=risk_acknowledged,
            expected_version=expected_version, address=address)
        self._address = address if address is not None else getattr(transport, 'address', None)
        self._verified_version = None
        self._closed = False
        self._source = SourceAccess(self)

    # -- construction ----------------------------------------------------
    @classmethod
    def connect(cls, *, serial=None, address=1, timeout=1.0, experimental=False,
                risk_acknowledged=False):
        """Open the real USB HID device (VID/PID 0483:5750) and wrap it.

        This is the only entry point that touches hardware; it is never called
        by the offline test suite.
        """
        from .hidraw import Hidraw
        from .client import Client
        from zac009_sdk.transport import HidrawTransport
        hid = Hidraw(serial=serial)
        try:
            client = Client(hid, address=address, timeout=timeout)
            transport = HidrawTransport(client)
        except Exception:
            hid.close()
            raise
        return cls(transport, address=address, experimental=experimental,
                   risk_acknowledged=risk_acknowledged, resource=hid)

    @classmethod
    def mock(cls, device=None, *, bank04=None, globals_raw=None, address=1, timeout=1.0,
             experimental=False, risk_acknowledged=False):
        """Build a facade over the in-memory MockDsp (no USB/HID/serial I/O)."""
        from zac009_sdk.mock_dsp import MockDsp, MockTransport
        if device is None:
            device = MockDsp(bank04=bank04, globals_raw=globals_raw)
        transport = MockTransport(device, address=address, timeout=timeout)
        return cls(transport, address=address, experimental=experimental,
                   risk_acknowledged=risk_acknowledged, mock_device=device)

    # -- lifecycle -------------------------------------------------------
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()
        return False

    def close(self):
        if self._closed:
            return
        self._closed = True
        if self._transport is not None and hasattr(self._transport, 'reset_session'):
            # MockTransport: drop any queued replies so a reopened session is clean.
            self._transport.reset_session()
        resource = self._resource
        if resource is not None:
            closer = getattr(resource, 'close', None)
            if callable(closer):
                closer()

    # -- properties ------------------------------------------------------
    @property
    def version(self):
        """Verified runtime app version as ASCII text (``MLPH-EV1.03``)."""
        raw = self._safety.read_version()
        self._verified_version = raw
        return raw.decode('ascii')

    @property
    def version_bytes(self):
        raw = self._safety.read_version()
        self._verified_version = raw
        return raw

    @property
    def address(self):
        return self._address

    @property
    def transport(self):
        return self._transport

    @property
    def safety(self):
        """Underlying SafetyLayer (backup / rollback / recovery_plan access)."""
        return self._safety

    @property
    def experimental(self):
        return bool(self._safety.experimental)

    @property
    def risk_acknowledged(self):
        return bool(self._safety.risk_acknowledged)

    @property
    def mock_device(self):
        return self._mock_device

    @property
    def source(self):
        """Read-only Input Source accessor (``read_raw()`` / ``get_status()``)."""
        return self._source

    # -- session helpers -------------------------------------------------
    def _ensure_verified(self):
        if self._verified_version is None:
            self._verified_version = self._safety.read_version()
        return self._verified_version

    def _read_block(self, block):
        if isinstance(block, bool) or not isinstance(block, int) or not 0 <= block < BLOCK_COUNT:
            raise ValidationError(f'internal block index outside 0..9: {block!r}')
        self._ensure_verified()
        data = self._transport.read_block(BANK04_GROUP, block)
        if not isinstance(data, (bytes, bytearray)) or len(data) != BLOCK_SIZE:
            raise ValidationError(f'device returned an invalid Bank04 block size for block {block}')
        return bytes(data)

    # -- read API --------------------------------------------------------
    def read_globals_raw(self):
        """Read the 24 raw bytes G0+G1+G2 (A2/09/02, A2/09/05, A2/09/06)."""
        self._ensure_verified()
        result = self._transport.read_globals()
        if not isinstance(result, dict):
            raise TransportError('globals read returned an unexpected value')
        if result.get('status') != 'ok':
            raise TransportError(f'globals read failed: {result}')
        raw = result.get('raw')
        if raw is None:
            try:
                raw = bytes(result['G0']) + bytes(result['G1']) + bytes(result['G2'])
            except (KeyError, TypeError) as exc:
                raise TransportError('globals read did not return G0/G1/G2') from exc
        raw = bytes(raw)
        if len(raw) != GLOBALS_SIZE:
            raise ValidationError(f'globals blob must be {GLOBALS_SIZE} bytes, got {len(raw)}')
        return raw

    def read_globals(self):
        """Decode G0/G1/G2 with spec evidence labels (read-only)."""
        return _decode_globals(self.read_globals_raw())

    def master_volume(self):
        """Decode G1[0..1] Master Volume (TEST-009 window raw 48..66 on H8 only)."""
        raw24 = self.read_globals_raw()
        return _decode_master_volume(raw24[8:16])

    def backup(self, *, label='core-backup'):
        """Read-only full Bank04 + globals snapshot via the SafetyLayer."""
        return self._safety.backup(label=label)

    def info(self):
        """Device/session metadata dict (reads the verified app version)."""
        version = self.version
        return {
            'core_version': CORE_VERSION,
            'app_version': APP_VERSION.decode('ascii'),
            'version': version,
            'address': self._address,
            'transport': type(self._transport).__name__,
            'mock': self._mock_device is not None,
            'experimental': self.experimental,
            'risk_acknowledged': self.risk_acknowledged,
            'writes_enabled': bool(self.experimental and self.risk_acknowledged),
            'writes_default': 'dry-run (no write frame) unless dry_run=False and confirm=True',
            'indexing': {
                'public_channel': 'H1..H10 or 1..10',
                'internal_block': '0..9 (public channel minus 1)',
                'routing_lane': '0..7',
                'eq_band': '0..30',
                'record': '0..36',
            },
            'block_geometry': {'group': BANK04_GROUP, 'blocks': BLOCK_COUNT,
                               'block_size': BLOCK_SIZE,
                               'records_per_block': RECORDS_PER_BLOCK},
            'not_available_in_core_v0_1': [
                'factory reset', 'firmware update', 'source switching', 'mode switching',
                'Bank03 write', 'global (G0/G1/G2) write',
            ],
        }

    def status(self):
        """Read-only status summary: version, globals, master volume, source view."""
        raw24 = self.read_globals_raw()
        globals_view = _decode_globals(raw24)
        return {
            'version': self.version,
            'globals': globals_view,
            'master_volume': globals_view['G1']['master_volume'],
            'source': _decode_source_status(raw24[0:8]),
        }

    def channel(self, index):
        """Return the Channel facade for public channel ``1..10`` or ``'H1'..'H10'``."""
        return Channel(self, index)

    def __repr__(self):
        return (f'ZAC009(address={self._address!r}, transport={type(self._transport).__name__}, '
                f'experimental={self.experimental}, risk_acknowledged={self.risk_acknowledged})')


__all__ = [
    'CORE_VERSION', 'EVIDENCE_LEVELS', 'FIELD_EVIDENCE',
    'VERIFIED_STATIC', 'VERIFIED_RUNTIME', 'INFERRED', 'UNKNOWN',
    'ZAC009', 'Channel', 'SourceAccess', 'evidence_of',
    'normalize_channel', 'normalize_lanes',
    'gain_db_to_raw', 'raw_to_gain_db',
    'eq_gain_db_to_raw', 'eq_gain_raw_to_db', 'eq_freq_raw_to_hz', 'eq_freq_hz_to_raw',
    'eq_bandwidth_raw_to_oct', 'bandwidth_oct_to_raw',
    'EQ_FREQ_MIN', 'EQ_FREQ_MAX', 'EQ_FREQ_TRANSPORT_MIN', 'EQ_FREQ_TRANSPORT_MAX',
    'EQ_FREQ_VERIFIED_VALUES_HZ', 'EQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ',
    'EQ_FREQ_VERIFIED_HARDWARE_SCOPE', 'EQ_GAIN_RAW_MIN', 'EQ_GAIN_RAW_MAX',
    'EQ_GAIN_VERIFIED_RAW_VALUES', 'EQ_BANDWIDTH_RAW_MIN', 'EQ_BANDWIDTH_RAW_MAX',
    'EQ_BANDWIDTH_VERIFIED_RAW_VALUES', 'EQ_FUNCTIONAL_CLASSIFICATION',
    'EQ_ENCODING_CLASSIFICATION', 'EQ_VERIFIED_CHANNEL', 'EQ_VERIFIED_BLOCK',
    'EQ_VERIFIED_RECORD', 'EQ_VERIFIED_SCOPE_NOTE', 'EQ_BANDWIDTH_ENCODING_STATUS',
    'EQ_R31_6_CLASSIFICATION', 'EQ_R31_6_NOTE', 'PEQBand', 'PEQSettings', 'PEQBandUpdate',
    'PEQ_FREQ_EVIDENCE', 'PEQ_GAIN_EVIDENCE', 'PEQ_BANDWIDTH_EVIDENCE', 'PEQ_EVIDENCE',
    'DEFAULT_SAMPLE_RATE_HZ', 'PEQ_RESPONSE_MODEL', 'PEQ_RESPONSE_CLASSIFICATION',
    'PEQ_RESPONSE_ASSUMPTIONS', 'bandwidth_oct_to_q', 'peq_band_response_db',
    'peq_response_db', 'peq_response_delta_db',
    'TIME_ALIGNMENT_SAMPLE_RATE_HZ', 'TIME_ALIGNMENT_SECONDS_PER_UNIT',
    'TIME_ALIGNMENT_UNIT_US', 'TIME_ALIGNMENT_RAW_MIN', 'TIME_ALIGNMENT_RAW_MAX',
    'TIME_ALIGNMENT_VERIFIED_RAW_VALUES', 'TIME_ALIGNMENT_VERIFIED_CHANNEL',
    'TIME_ALIGNMENT_CLASSIFICATION', 'TIME_ALIGNMENT_ENCODING_CLASSIFICATION',
    'time_raw_is_verified_safe', 'time_raw_to_seconds', 'time_raw_to_ms',
    'time_seconds_to_raw', 'time_ms_to_raw',
    'ExperimentalGateError', 'SafetyViolation', 'TransportError', 'ValidationError',
]
