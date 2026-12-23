"""Exception hierarchy for the ZAC-009 DSP SDK.

All SDK failures derive from :class:`SDKError` so callers can distinguish
policy/validation failures from transport failures.
"""


class SDKError(Exception):
    """Base class for ZAC-009 SDK errors."""


class ReadOnlyParameterError(SDKError, PermissionError):
    """A parameter is read-only in the current mode."""


class ExperimentalGateError(SDKError, PermissionError):
    """Experimental Mode / explicit risk acknowledgement is missing."""


class ValidationError(SDKError, ValueError):
    """A raw value, record, block or payload failed validation."""


class SafetyViolation(SDKError, ValueError):
    """The Safety Layer refused an operation before any I/O."""


class TransportError(SDKError, OSError):
    """The transport failed (including disconnect)."""


class FaultedSessionError(SDKError):
    """A prior failure left the session state unknown; no blind retry."""


class BackupMismatchError(SDKError):
    """Baseline on the device no longer matches the expected snapshot."""


class UnexpectedDiffError(SDKError):
    """Readback after a write differed outside the expected bytes."""


class RecoveryRequiredError(SDKError):
    """Rollback/recovery failed; manual recovery is required."""


class Bank03ControlError(SafetyViolation):
    """Bank 03 is not part of the audio-control API."""
