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
from .peq import PEQBlock, decode_band, patch_record, patch_block, gain_raw_to_db, gain_db_to_raw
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
    'PEQBlock', 'decode_band', 'patch_record', 'patch_block', 'gain_raw_to_db', 'gain_db_to_raw',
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
