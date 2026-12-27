"""ZAC-009 DSP Parameter SDK (offline-first, safety-gated).

See package README.md and workspace docs:
  * sdk-architecture.md
  * experimental-test-plan.md
  * gui-architecture.md
"""
from .errors import (SDKError, ReadOnlyParameterError, ExperimentalGateError, ValidationError,
                     SafetyViolation, TransportError, FaultedSessionError, BackupMismatchError,
                     UnexpectedDiffError, RecoveryRequiredError, Bank03ControlError)
from .metadata import (ParamValue, ParamMeta, ParamSpec, ParameterMap, default_parameter_map,
                       normalize_confidence, VERIFIED_STATIC, VERIFIED_DYNAMIC_OFFLINE,
                       UNVERIFIED_DATA, UNVERIFIED_PEER, CONFIDENCE_LEVELS)
from .peq import (PEQBlock, PEQBand, PEQSettings, PEQBandUpdate, decode_band,
                  patch_record, patch_block, gain_raw_to_db, gain_db_to_raw,
                  freq_raw_to_hz, freq_hz_to_raw,
                  bandwidth_raw_to_oct, bandwidth_oct_to_raw,
                  PEQ_FREQ_TRANSPORT_MIN, PEQ_FREQ_TRANSPORT_MAX,
                  PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ, PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
                  PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ,
                  PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ,
                  PEQ_FREQ_FUNCTIONAL_CLASSIFICATION, PEQ_FREQ_ENCODING_CLASSIFICATION,
                  PEQ_FREQ_FUNCTIONAL_EVIDENCE, PEQ_FREQ_ENCODING_EVIDENCE,
                  PEQ_GAIN_RAW_MIN, PEQ_GAIN_RAW_MAX,
                  PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES,
                  PEQ_GAIN_FUNCTIONAL_CLASSIFICATION, PEQ_GAIN_ENCODING_CLASSIFICATION,
                  PEQ_GAIN_FUNCTIONAL_EVIDENCE, PEQ_GAIN_ENCODING_EVIDENCE,
                  PEQ_BANDWIDTH_RAW_MIN, PEQ_BANDWIDTH_RAW_MAX,
                  PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES,
                  PEQ_BANDWIDTH_FUNCTIONAL_CLASSIFICATION,
                  PEQ_BANDWIDTH_ENCODING_CLASSIFICATION,
                  PEQ_BANDWIDTH_ENCODING_STATUS,
                  PEQ_BANDWIDTH_FUNCTIONAL_EVIDENCE, PEQ_BANDWIDTH_ENCODING_EVIDENCE,
                  PEQ_FUNCTIONAL_CLASSIFICATION, PEQ_ENCODING_CLASSIFICATION,
                  PEQ_VERIFIED_CHANNEL, PEQ_VERIFIED_BLOCK, PEQ_VERIFIED_RECORD,
                  PEQ_RUNTIME_VERIFIED_SCOPE, PEQ_R31_6_CLASSIFICATION, PEQ_R31_6_NOTE,
                  PEQ_FREQ_EVIDENCE, PEQ_GAIN_EVIDENCE, PEQ_BANDWIDTH_EVIDENCE,
                  PEQ_EVIDENCE)
from .peq_response import (DEFAULT_SAMPLE_RATE_HZ, PEQ_RESPONSE_MODEL,
                           PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_ASSUMPTIONS,
                           bandwidth_oct_to_q, peq_band_response_db,
                           peq_response_db, peq_response_delta_db)
from .output import (OutputControl, decode_output, patch_r31, OutputLevel, OutputState,
                     POLARITY_LABELS, EQ_ON_LABELS)
from .routing import RoutingMatrix, decode_r33, decode_lane, patch_r33, route_pattern
from .crossover import (CrossoverControl, decode_r32, patch_r32, TYPE_CANDIDATES,
                        TYPE_HUMAN_NAMES, HPF_SLOPE_CANDIDATES,
                        LPF_SLOPE_MODE0_CANDIDATES, LPF_SLOPE_MODE1_CANDIDATES,
                        type_label, hpf_slope_label, lpf_slope_label,
                        dcp_sanitize_candidate)
from .time_alignment import (decode_ms, encode_raw, decode_time, encode_time, ms_to_cm,
                             cm_to_ms, patch_r31_time, clamp_ui_raw_candidate,
                             UI_MAX_RAW, MAX_UI_MS)
from .globals import (decode_g0, decode_g1, decode_g2, decode_globals, patch_g0, patch_g1,
                      patch_g2, G0Control, G1Control, G2Control)
from . import preset
from .transport import HidrawTransport, DspTransport, ReportTransport
from .safety import (SafetyLayer, BackupSnapshot, validate_write_target, validate_payload_policy,
                     diagnostic_read_bank03_raw, verify_backup_integrity)
from .experiments import build_plan, validate_plan, REQUIRED_SECTIONS


def __getattr__(name):
    # Lazy import so `python3 -m zac009_sdk.mock_dsp` does not double-import.
    if name in ('MockDsp', 'MockTransport'):
        from . import mock_dsp
        return getattr(mock_dsp, name)
    raise AttributeError(f'module {__name__!r} has no attribute {name!r}')

__all__ = [
    'SDKError', 'ReadOnlyParameterError', 'ExperimentalGateError', 'ValidationError',
    'SafetyViolation', 'TransportError', 'FaultedSessionError', 'BackupMismatchError',
    'UnexpectedDiffError', 'RecoveryRequiredError', 'Bank03ControlError',
    'ParamValue', 'ParamMeta', 'ParamSpec', 'ParameterMap', 'default_parameter_map', 'normalize_confidence',
    'VERIFIED_STATIC', 'VERIFIED_DYNAMIC_OFFLINE', 'UNVERIFIED_DATA', 'UNVERIFIED_PEER',
    'CONFIDENCE_LEVELS',
    'PEQBlock', 'PEQBand', 'PEQSettings', 'PEQBandUpdate', 'decode_band',
    'patch_record', 'patch_block', 'gain_raw_to_db', 'gain_db_to_raw',
    'freq_raw_to_hz', 'freq_hz_to_raw', 'bandwidth_raw_to_oct', 'bandwidth_oct_to_raw',
    'PEQ_FREQ_TRANSPORT_MIN', 'PEQ_FREQ_TRANSPORT_MAX',
    'PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ', 'PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ',
    'PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ',
    'PEQ_FREQ_VERIFIED_HARDWARE_OPERATING_VALUES_HZ',
    'PEQ_FREQ_FUNCTIONAL_CLASSIFICATION', 'PEQ_FREQ_ENCODING_CLASSIFICATION',
    'PEQ_FREQ_FUNCTIONAL_EVIDENCE', 'PEQ_FREQ_ENCODING_EVIDENCE',
    'PEQ_GAIN_RAW_MIN', 'PEQ_GAIN_RAW_MAX', 'PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES',
    'PEQ_GAIN_FUNCTIONAL_CLASSIFICATION', 'PEQ_GAIN_ENCODING_CLASSIFICATION',
    'PEQ_GAIN_FUNCTIONAL_EVIDENCE', 'PEQ_GAIN_ENCODING_EVIDENCE',
    'PEQ_BANDWIDTH_RAW_MIN', 'PEQ_BANDWIDTH_RAW_MAX',
    'PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES',
    'PEQ_BANDWIDTH_FUNCTIONAL_CLASSIFICATION', 'PEQ_BANDWIDTH_ENCODING_CLASSIFICATION',
    'PEQ_BANDWIDTH_ENCODING_STATUS',
    'PEQ_BANDWIDTH_FUNCTIONAL_EVIDENCE', 'PEQ_BANDWIDTH_ENCODING_EVIDENCE',
    'PEQ_FUNCTIONAL_CLASSIFICATION', 'PEQ_ENCODING_CLASSIFICATION',
    'PEQ_VERIFIED_CHANNEL', 'PEQ_VERIFIED_BLOCK', 'PEQ_VERIFIED_RECORD',
    'PEQ_RUNTIME_VERIFIED_SCOPE', 'PEQ_R31_6_CLASSIFICATION', 'PEQ_R31_6_NOTE',
    'PEQ_FREQ_EVIDENCE', 'PEQ_GAIN_EVIDENCE', 'PEQ_BANDWIDTH_EVIDENCE', 'PEQ_EVIDENCE',
    'DEFAULT_SAMPLE_RATE_HZ', 'PEQ_RESPONSE_MODEL', 'PEQ_RESPONSE_CLASSIFICATION',
    'PEQ_RESPONSE_ASSUMPTIONS', 'bandwidth_oct_to_q', 'peq_band_response_db',
    'peq_response_db', 'peq_response_delta_db',
    'OutputControl', 'decode_output', 'patch_r31', 'OutputLevel', 'OutputState',
    'POLARITY_LABELS', 'EQ_ON_LABELS',
    'RoutingMatrix', 'decode_r33', 'decode_lane', 'patch_r33', 'route_pattern',
    'CrossoverControl', 'decode_r32', 'patch_r32', 'TYPE_CANDIDATES',
    'TYPE_HUMAN_NAMES', 'HPF_SLOPE_CANDIDATES', 'LPF_SLOPE_MODE0_CANDIDATES',
    'LPF_SLOPE_MODE1_CANDIDATES', 'type_label', 'hpf_slope_label', 'lpf_slope_label',
    'dcp_sanitize_candidate',
    'decode_ms', 'encode_raw', 'decode_time', 'encode_time', 'ms_to_cm', 'cm_to_ms',
    'patch_r31_time', 'clamp_ui_raw_candidate', 'UI_MAX_RAW', 'MAX_UI_MS',
    'decode_g0', 'decode_g1', 'decode_g2', 'decode_globals', 'patch_g0', 'patch_g1',
    'patch_g2', 'G0Control', 'G1Control', 'G2Control',
    'preset', 'HidrawTransport', 'DspTransport', 'ReportTransport',
    'MockDsp', 'MockTransport',
    'SafetyLayer', 'BackupSnapshot', 'validate_write_target', 'validate_payload_policy',
    'diagnostic_read_bank03_raw', 'verify_backup_integrity',
    'build_plan', 'validate_plan', 'REQUIRED_SECTIONS',
]
