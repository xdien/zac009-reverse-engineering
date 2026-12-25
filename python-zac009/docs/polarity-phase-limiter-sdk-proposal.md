# ZAC-009 Polarity / Phase / Limiter — Proposed SDK Interfaces

**Status:** proposal only; no SDK code was modified. All candidate semantics are
`HYPOTHESIS` unless marked `VERIFIED_STATIC`; no candidate is `VERIFIED_RUNTIME`.
Default SDK behavior must remain read-only/dry-run with explicit operator
approval per write and complete-block readback verification.

## Model types (conceptual)

```python
class Confidence(Enum):
    VERIFIED_STATIC = "VERIFIED_STATIC"   # proof in host/MCU artifacts only
    VERIFIED_RUNTIME = "VERIFIED_RUNTIME" # physical measurement confirmed
    HYPOTHESIS = "HYPOTHESIS"
    UNKNOWN = "UNKNOWN"

@dataclass(frozen=True)
class FieldRef:
    block: int                 # Bank04 block 0..9
    record: int                # 0x1F=r31, 0x22=r34, 0x23=r35
    offset: int                # byte offset within 8-byte record
    width: int                 # 1 or 2 (u16 little-endian)
    confidence: Confidence
    evidence: str              # citation id/path

@dataclass(frozen=True)
class PolarityState:
    channel: int
    raw_value: int             # r31[1]; 0=normal, 1=inverted per DCP680 UI
    confidence: Confidence = Confidence.HYPOTHESIS   # PP-CAND-01

@dataclass(frozen=True)
class LimiterState:
    channel: int
    enabled: bool | None       # None = no known enable/disable bit
    threshold_raw: int | None  # candidate r35/r34 W0; units unknown
    attack_raw: int | None     # candidate W1; units unknown
    release_raw: int | None    # candidate W2; units unknown
    ratio_raw: int | None      # candidate r34 B6; units unknown
    confidence: Confidence = Confidence.HYPOTHESIS

@dataclass(frozen=True)
class ContinuousPhaseState:
    supported: Literal["UNKNOWN", "NOT_FOUND"] = "NOT_FOUND"
    confidence: Confidence = Confidence.UNKNOWN
```

## Read API (safe, default)

```python
class Zac009Client:
    def read_polarity(self, channel: int) -> PolarityState: ...
    def read_limiter(self, channel: int) -> LimiterState: ...
    def read_continuous_phase(self, channel: int) -> ContinuousPhaseState: ...
```

- Reads use existing full-block readback (`A2/04/<block>/0x77`, 296 bytes) and
  decode only documented offsets; no field is promoted without review.
- If firmware is not `MLPH-EV1.03`, return `UNKNOWN` with a reason rather than
  interpreting bytes.
- Include `FieldRef` and raw record bytes alongside decoded values; units on
  unknown fields stay `None`, never a guessed dB/ms/degree conversion.

## Write planning API (dry-run first)

```python
@dataclass(frozen=True)
class BytePatchPlan:
    block: int
    record: int
    payload: bytes            # complete 8-byte record after patch
    changes: list[tuple[int, int, int]]  # (offset, old, new)
    warnings: list[str]

def plan_polarity_write(self, channel: int, raw_value: int) -> BytePatchPlan: ...
def plan_limiter_write(self, channel: int, **raw_fields: int) -> BytePatchPlan: ...
```

- Planning performs a fresh whole-block read, creates an 8-byte payload that
  preserves all bytes except the requested candidate field, rejects values
  outside statically observed ranges and rejects baseline mismatch.
- No `plan_*` call sends a write.
- A separate explicit `execute_patch(plan, approval: OperatorApproval)` may
  exist only in an operator-approved validation tool, never as an automatic
  high-level setter. It must show block/record/old/new/payload, require the
  exact per-write approval phrase, send one `A1/04/<block>/<record>` write,
  read back the complete block, and stop on mismatch without auto-retry or
  auto-rollback.
- Restoration is an explicit separate command using the original backup bytes;
  default dry-run and per-write approval required.

## Non-goals / deliberately absent

- No continuous-phase setter: Track A found no statically supported mechanism
  (`PP-CAND-11`, `UNKNOWN`; PXE-DSP APP AV1.08 missing).
- No limiter enable/disable setter: Track B found no enable/disable bit.
- No unit conversion for limiter threshold/attack/release on ZAC until runtime
  measurement confirms semantics; DCP680 formatter units are host-only.
- No automatic hardware validation or silent EEPROM persistence claims; full
  block verification and explicit operator approval remain mandatory.
