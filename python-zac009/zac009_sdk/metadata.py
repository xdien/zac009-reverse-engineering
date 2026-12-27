"""Parameter metadata loaded from ``parameter-map.json``.

The map is the single evidence source.  Nothing in this module upgrades the
confidence of a field: every value is tagged with one of the four normalised
levels below, and untouched fields are read-only by default.
"""
import json
from dataclasses import dataclass
from pathlib import Path

VERIFIED_STATIC = 'verified-static'
VERIFIED_DYNAMIC_OFFLINE = 'verified-dynamic-offline'
UNVERIFIED_DATA = 'unverified-data'
UNVERIFIED_PEER = 'unverified-peer'
CONFIDENCE_LEVELS = (VERIFIED_STATIC, VERIFIED_DYNAMIC_OFFLINE,
                     UNVERIFIED_DATA, UNVERIFIED_PEER)

DEFAULT_MAP_PATH = Path(__file__).resolve().parents[2] / 'parameter-map.json'


def normalize_confidence(value):
    """Map free-form evidence strings from the map to a normalised level.

    Unknown strings are conservatively treated as ``unverified-data``.
    """
    if value is None:
        return UNVERIFIED_DATA
    text = str(value).strip().lower()
    if 'unverified-peer' in text or 'unverified_peer' in text:
        return UNVERIFIED_PEER
    if 'unverified-data' in text or 'unverified_data' in text:
        return UNVERIFIED_DATA
    if 'verified-dynamic-offline' in text:
        return VERIFIED_DYNAMIC_OFFLINE
    if 'verified-static' in text or text == 'verified':
        return VERIFIED_STATIC
    return UNVERIFIED_DATA


@dataclass(frozen=True)
class ParamValue:
    """Raw wire value separated from physical and display interpretations."""

    raw: object
    physical: object
    display: str
    confidence: str
    hypothesis: str = ''
    unit: str | None = None

    def __post_init__(self):
        if self.confidence not in CONFIDENCE_LEVELS:
            raise ValueError(f'invalid confidence: {self.confidence!r}')

    def to_dict(self):
        return {
            'raw': self.raw,
            'physical': self.physical,
            'display': self.display,
            'confidence': self.confidence,
            'hypothesis': self.hypothesis,
            'unit': self.unit,
        }


@dataclass(frozen=True)
class ParamMeta:
    """Static descriptor for one parameter field."""

    id: str
    offset: int
    size: int
    type: str
    unit: str | None
    confidence: str
    evidence: tuple = ()
    evidence_raw: str = ''
    default: object = None
    range: tuple | None = None
    hypothesis: str = ''
    layout_confidence: str = VERIFIED_STATIC
    default_read_only: bool = True
    experimental_required: bool = True
    risk_ack_required: bool = True
    source: str = 'parameter-map.json'

    def __post_init__(self):
        if self.confidence not in CONFIDENCE_LEVELS:
            raise ValueError(f'invalid confidence: {self.confidence!r}')
        if self.layout_confidence not in CONFIDENCE_LEVELS:
            raise ValueError(f'invalid layout confidence: {self.layout_confidence!r}')

    @property
    def verified(self):
        return self.confidence in (VERIFIED_STATIC, VERIFIED_DYNAMIC_OFFLINE)

    def as_dict(self):
        return {
            'id': self.id,
            'offset': self.offset,
            'size': self.size,
            'type': self.type,
            'unit': self.unit,
            'confidence': self.confidence,
            'evidence': list(self.evidence),
            'evidence_raw': self.evidence_raw,
            'default': self.default,
            'range': list(self.range) if self.range else None,
            'hypothesis': self.hypothesis,
            'layout_confidence': self.layout_confidence,
            'default_read_only': self.default_read_only,
            'experimental_required': self.experimental_required,
            'risk_ack_required': self.risk_ack_required,
            'source': self.source,
        }


def _tuple(value):
    if value is None:
        return ()
    if isinstance(value, (list, tuple)):
        return tuple(value)
    return (value,)


# Field definitions whose offsets are fixed by the verified 296-byte layout.
# `record_confidence` below is mapped onto parameter-map.json records when a
# record exists; explicit semantic overrides are marked next to the field.
_FIELD_DEFS = {
    # Bank04 r00..r30: 31 EQ bands, 8 bytes each.
    'eq.freq': dict(offset=0, size=2, type='u16', unit='Hz',
                    default=1000, range=(20, 20000),
                    confidence=UNVERIFIED_PEER,
                    hypothesis='raw u16 LE interpreted as frequency in Hz (INFERRED numeric '
                               'encoding); functional frequency-shift VERIFIED_RUNTIME only on '
                               'H3 Bank04 block2 r17 at tested raw values 775/1250 Hz (TEST-013); '
                               'u16 transport range 0..65535 is NOT a hardware operating range; '
                               'documented/static ISO candidate 20..20000 Hz is not all '
                               'runtime-verified; all 310 bands/channels not independently verified'),
    'eq.gain': dict(offset=2, size=2, type='u16', unit='0.1 dB raw',
                    default=600, range=(0, 1200),
                    confidence=UNVERIFIED_PEER,
                    hypothesis='gain_db = raw*0.1 - 60.0 dB (INFERRED; raw 600 ~= 0 dB); '
                               'functional gain effect VERIFIED_RUNTIME only on H3 r17 at tested '
                               'raw values 593/540 (TEST-010/012/013); software sanity range '
                               'raw 0..1200 is not a full calibration'),
    'eq.q': dict(offset=4, size=2, type='u16', unit='Oct candidate',
                 default=52, range=(0, 1000),
                 confidence=UNVERIFIED_DATA,
                 hypothesis='octave-bandwidth candidate oct = raw*0.01 + 0.05 '
                            '(raw 112 -> 1.17 Oct, raw 224 -> 2.29 Oct; INFERRED/HYPOTHESIS '
                            'strongly supported TEST-012; direct Q=raw/100 contradicted); '
                            'functional bandwidth effect VERIFIED_RUNTIME only on H3 r17 at '
                            'tested raw values 112/224; exact formula/full range not calibrated'),
    # r31 at 0xF8 — layout/semantics from DCP680 static (Task 5); ZAC unverified-peer
    'r31.enable': dict(offset=0, size=1, type='u8', unit=None, default=1,
                       range=(0, 1), confidence=UNVERIFIED_PEER,
                       hypothesis='DCP680 Enable/On-Off (getter 0x4b1760, setter 0x4afa30, '
                                  'formatter 0x4b4750: 1=On, 0=OFF; UI 0xbf4+ch -> 0x4c4aa0); '
                                  'ZAC unverified-peer (schema candidate only)'),
    'r31.polarity': dict(offset=1, size=1, type='u8', unit='enum 0=Pol+/1=Pol- candidate', default=0,
                         range=(0, 1), confidence=UNVERIFIED_PEER,
                         hypothesis='DCP680 POL polarity byte1 (getter 0x4b17a0, setter 0x4afa80, '
                                    'formatter 0x4b4620: 0=Pol+, 1=Pol-; UI 0xbfe+ch -> 0x4c4e30); '
                                    'NOT byte6. ZAC unverified-peer (observed byte1=0)'),
    'r31.level': dict(offset=2, size=2, type='u16', unit='panel-level (raw/10 candidate)', default=600,
                      range=(0, 65535), confidence=UNVERIFIED_PEER,
                      hypothesis='panel display = raw/10 (600 -> 60.0); '
                                 'DCP gain candidate raw*0.1-60 dB (getter 0x4b17?/formatter 0x4b4510); '
                                 'ZAC physical unit unverified-peer'),
    'r31.time': dict(offset=4, size=2, type='u16', unit='raw (0.1 ms candidate)', default=0,
                     range=(0, 65535), confidence=UNVERIFIED_PEER,
                     hypothesis='DCP680 time formatter 0x4b4830 verified-static: raw<100 -> raw*0.1 ms; '
                                'raw>=100 -> (raw-100)+10.0 ms (raw-90); UI clamp [0,960] candidate; '
                                'ZAC unverified-peer'),
    'r31.eq_on': dict(offset=6, size=1, type='u8', unit='enum 0=OFF/1=On candidate', default=0,
                      range=(0, 1), confidence=UNVERIFIED_PEER,
                      hypothesis='DCP680 EQ on/off byte6 (getter 0x4afbb0, setter 0x4afaf0; propagates '
                                 '31 EQ band objects). NOT polarity. ZAC semantics UNKNOWN: TEST-011 '
                                 'showed no observable amplitude effect at tested points; NOT an EQ '
                                 'bypass/enable and never exposed as one by Core SDK; preserved by RMW'),
    'r31.eq_preset': dict(offset=7, size=1, type='u8', unit='preset index candidate', default=6,
                          confidence=UNVERIFIED_PEER,
                          hypothesis='DCP680 EQ preset index byte7 (getter 0x4b17e0, setters 0x4afcc0/'
                                     '0x4afe20, table 0x4afe70; DCP default 0, writable). ZAC observed 6 is '
                                     'a candidate preset index, unverified-peer; not a constant'),
    # r32 at 0x100 — DCP680 static enum/sanitize candidate; ZAC unverified-peer
    'r32.hpf_freq': dict(offset=0, size=2, type='u16', unit='Hz', default=20,
                         range=(1, 20000), confidence=UNVERIFIED_PEER,
                         hypothesis='HPF cutoff Hz (DCP getter 0x4794b0); DCP sanitize 0x43f870 '
                                    'HPF<1000 -> 1000 is DCP-only and NOT applied to ZAC'),
    'r32.hpf_type': dict(offset=2, size=1, type='u8', unit='enum 0..2 candidate', default=0,
                         range=(0, 2), confidence=UNVERIFIED_PEER,
                         hypothesis='DCP680 enum 0=Link_Ril (Linkwitz-Riley), 1=Bessel, 2=Butter_W '
                                    '(Butterworth), formatter 0x477ee0; ZAC unverified-peer'),
    'r32.hpf_slope': dict(offset=3, size=1, type='u8', unit='enum 0..1 candidate (HPF)', default=1,
                          range=(0, 6), confidence=UNVERIFIED_PEER,
                          hypothesis='DCP680 HPF slope formatter 0x478080: 0=6dB/Oct, 1=12dB/Oct; '
                                     'sanitize 0x43f870 clamps HPF slope 7->6 only (DCP-only). '
                                     'ZAC unverified-peer'),
    'r32.lpf_freq': dict(offset=4, size=2, type='u16', unit='Hz', default=20000,
                         range=(1, 20000), confidence=UNVERIFIED_PEER,
                         hypothesis='LPF cutoff Hz (DCP getter 0x4794b0); DCP sanitize sets 20000 if '
                                    'lpf_freq < hpf_freq (strict <, not <=); DCP-only, not applied to ZAC'),
    'r32.lpf_type': dict(offset=6, size=1, type='u8', unit='enum 0..2 candidate', default=1,
                         range=(0, 2), confidence=UNVERIFIED_PEER,
                         hypothesis='DCP680 enum 0=Link_Ril, 1=Bessel, 2=Butter_W (formatter 0x477ee0); '
                                    'ZAC unverified-peer'),
    'r32.lpf_slope': dict(offset=7, size=1, type='u8', unit='enum mode-dependent candidate (LPF)', default=1,
                          range=(0, 7), confidence=UNVERIFIED_PEER,
                          hypothesis='DCP680 LPF slope formatter 0x478180 depends on mode field obj+0x840 '
                                     '(mode0: 0..6=12..48dB/Oct, 7=OFF; mode1: 0/1=12/24dB/Oct). Mode is not '
                                     'in the 8-byte r32 record, so ZAC LPF slope label cannot be determined. '
                                     'DCP sanitize does not clamp LPF slope 7 (OFF valid). ZAC unverified-peer'),
    # r33 at 0x108 (8 lanes per output block)
    'r33.lane': dict(offset=0, size=1, type='u8', unit='weight percent candidate',
                     default=0, range=(0, 100), confidence=UNVERIFIED_DATA,
                     hypothesis='observed 0x00/0x64; 0x64=100% weight candidate; '
                                'Left=even lanes 0,2,4,6 / Right=odd 1,3,5,7 is a hypothesis'),
    # r34/r35/r36: diagnostic only, never audio control in Phase 2
    'r34.id': dict(offset=0, size=2, type='u16', unit=None, default=1,
                   confidence=UNVERIFIED_DATA, hypothesis='unknown (delay/phase candidate)'),
    'r34.c56': dict(offset=2, size=2, type='u16', unit=None, default=56,
                    confidence=UNVERIFIED_DATA, hypothesis='unknown constant candidate'),
    'r34.c500': dict(offset=4, size=2, type='u16', unit=None, default=500,
                     confidence=UNVERIFIED_DATA, hypothesis='unknown constant candidate'),
    'r34.flag': dict(offset=6, size=1, type='u8', unit=None, default=1,
                     confidence=UNVERIFIED_DATA, hypothesis='unknown flag candidate'),
    'r34.pad': dict(offset=7, size=1, type='u8', unit=None, default=0,
                    confidence=UNVERIFIED_DATA, hypothesis='padding/preserved'),
    'r35.c420': dict(offset=0, size=2, type='u16', unit=None, default=420,
                     confidence=UNVERIFIED_DATA, hypothesis='unknown (form B uses 0)'),
    'r35.c56': dict(offset=2, size=2, type='u16', unit=None, default=56,
                    confidence=UNVERIFIED_DATA, hypothesis='unknown (form B uses 0)'),
    'r35.c500': dict(offset=4, size=2, type='u16', unit=None, default=500,
                     confidence=UNVERIFIED_DATA, hypothesis='unknown (form B uses 1)'),
    'r35.flag': dict(offset=6, size=1, type='u8', unit=None, default=0,
                     confidence=UNVERIFIED_DATA, hypothesis='unknown'),
    'r35.dd': dict(offset=7, size=1, type='u8', unit=None, default=0,
                   confidence=UNVERIFIED_DATA, hypothesis='observed 0/1; unknown'),
    'r36.name': dict(offset=0, size=8, type='char[8]', unit=None,
                     default=b'\0' * 8, confidence=UNVERIFIED_DATA,
                     hypothesis='8-byte name string; zero in mode04 H8; encoding unverified-data'),
    # Globals G0/G1/G2 (each 8 bytes)
    'G0.mode': dict(offset=0, size=1, type='u8', unit=None, default=4,
                    range=(0, 5), confidence=VERIFIED_STATIC,
                    hypothesis='active preset/mode index; panel clamp 1..3, A1 0x02 no clamp'),
    'G0.unknown1': dict(offset=1, size=1, type='u8', unit=None, default=0,
                        confidence=UNVERIFIED_DATA, hypothesis='unknown; always 0 observed'),
    'G0.flags': dict(offset=2, size=1, type='u8', unit='bitmap', default=1,
                     confidence=VERIFIED_STATIC,
                     hypothesis='bit0 boot/ready; bit1 DSP peer status (status&0x30)'),
    'G0.field3': dict(offset=3, size=1, type='u8', unit=None, default=0,
                      confidence=UNVERIFIED_DATA, hypothesis='unknown; A1/A2 0x23 routes to it'),
    'G0.reserved4_7': dict(offset=4, size=4, type='bytes', unit=None, default=b'\0' * 4,
                           confidence=UNVERIFIED_DATA, hypothesis='unknown; RMW preserve'),
    'G1.level': dict(offset=0, size=2, type='u16', unit='panel level (default 60, max 66)',
                     default=60, range=(0, 66), confidence=UNVERIFIED_PEER,
                     hypothesis='panel ±1 clamp 0..66; physical unit unverified-peer'),
    'G1.unknown2': dict(offset=2, size=1, type='u8', unit=None, default=25,
                        confidence=UNVERIFIED_DATA, hypothesis='unknown (observed 25)'),
    'G1.unknown3_4': dict(offset=3, size=2, type='bytes', unit=None, default=b'\0\0',
                          confidence=UNVERIFIED_DATA, hypothesis='unknown; RMW preserve'),
    'G1.unknown5': dict(offset=5, size=1, type='u8', unit=None, default=50,
                        confidence=UNVERIFIED_DATA, hypothesis='unknown (observed 50)'),
    'G1.gate': dict(offset=6, size=1, type='u8', unit=None, default=1,
                    range=(0, 1), confidence=VERIFIED_STATIC,
                    hypothesis='gate pulse / serializer gate'),
    'G1.unknown7': dict(offset=7, size=1, type='u8', unit=None, default=0,
                        confidence=UNVERIFIED_DATA, hypothesis='unknown'),
    'G2.raw': dict(offset=0, size=8, type='bytes', unit=None,
                   default=bytes.fromhex('06 0c 0f 12 16 17 00 00'),
                   confidence=UNVERIFIED_DATA, hypothesis='unknown 8-byte G2 block; RMW preserve'),
}

_RECORD_FOR_FIELD = {
    'eq.freq': 'r00..r30', 'eq.gain': 'r00..r30', 'eq.q': 'r00..r30',
    'r31.enable': 'r31', 'r31.polarity': 'r31', 'r31.level': 'r31',
    'r31.time': 'r31', 'r31.eq_on': 'r31', 'r31.eq_preset': 'r31',
    'r32.hpf_freq': 'r32', 'r32.hpf_type': 'r32', 'r32.hpf_slope': 'r32',
    'r32.lpf_freq': 'r32', 'r32.lpf_type': 'r32', 'r32.lpf_slope': 'r32',
    'r33.lane': 'r33',
    'r34.id': 'r34', 'r34.c56': 'r34', 'r34.c500': 'r34', 'r34.flag': 'r34', 'r34.pad': 'r34',
    'r35.c420': 'r35', 'r35.c56': 'r35', 'r35.c500': 'r35', 'r35.flag': 'r35', 'r35.dd': 'r35',
    'r36.name': 'r36',
    'G0.mode': 'G0', 'G0.unknown1': 'G0', 'G0.flags': 'G0', 'G0.field3': 'G0',
    'G0.reserved4_7': 'G0',
    'G1.level': 'G1', 'G1.unknown2': 'G1', 'G1.unknown3_4': 'G1', 'G1.unknown5': 'G1',
    'G1.gate': 'G1', 'G1.unknown7': 'G1',
    'G2.raw': 'G2',
}


_FIELD_ALIASES = {
    # Deprecated Phase-2 names from before Task-5 r31 layout correction.
    'r31.pad1': 'r31.polarity',
    'r31.flag6': 'r31.eq_on',
    'r31.ver7': 'r31.eq_preset',
    # The u16 field at r00..r30+4 is octave bandwidth, not direct Q.
    'eq.bandwidth': 'eq.q',
}


class ParameterMap:
    """Loads and exposes metadata from ``parameter-map.json``."""

    def __init__(self, path=None, data=None):
        if data is None:
            self.path = Path(path) if path is not None else DEFAULT_MAP_PATH
            try:
                self.data = json.loads(self.path.read_text(encoding='utf-8'))
            except FileNotFoundError as exc:
                raise FileNotFoundError(f'parameter map not found: {self.path}') from exc
        else:
            self.path = None
            self.data = data
        self.meta_data = self.data.get('meta', {})
        self._raw_records = self._index_records()

    def _index_records(self):
        out = {}
        for rec in self.data.get('bank04', {}).get('records', []):
            if 'id' in rec:
                out[rec['id']] = rec
        for name, group in self.data.get('globals', {}).items():
            if isinstance(group, dict) and name != 'blob50':
                out[name] = group
        return out

    def _evidence_for(self, field_id):
        record_id = _RECORD_FOR_FIELD.get(field_id)
        if field_id.startswith('G'):
            group_name, _, leaf = field_id.partition('.')
            group = self.data.get('globals', {}).get(group_name, {})
            for field in group.get('fields', []):
                if field.get('id') == field_id:
                    evidence = _tuple(field.get('evidence')) or _tuple(group.get('evidence'))
                    if not evidence:
                        evidence = (f'parameter-map.json globals.{group_name} ({leaf}); '
                                    f'confidence={field.get("confidence", "unverified-data")}',)
                    return evidence, str(field.get('confidence', '')), record_id
            return (), '', record_id
        rec = self._raw_records.get(record_id)
        if rec is None:
            return (), '', record_id
        evidence = _tuple(rec.get('evidence'))
        raw_conf = rec.get('confidence', rec.get('semantic_confidence', ''))
        return evidence, str(raw_conf), record_id

    def meta(self, field_id):
        """Return a :class:`ParamMeta` for a field id."""
        field_id = _FIELD_ALIASES.get(field_id, field_id)
        if field_id not in _FIELD_DEFS:
            raise KeyError(f'unknown parameter field: {field_id}')
        definition = _FIELD_DEFS[field_id]
        evidence, evidence_raw, _ = self._evidence_for(field_id)
        confidence = definition.get('confidence', UNVERIFIED_DATA)
        if confidence not in CONFIDENCE_LEVELS:
            confidence = normalize_confidence(confidence)
        evidence = tuple(evidence) or (f'{field_id}: see parameter-map.json',)
        if evidence_raw:
            evidence = evidence + (f'parameter-map confidence: {evidence_raw}',)
        range_value = definition.get('range')
        default = definition.get('default')
        if field_id == 'eq.q':
            default = 52
        return ParamMeta(
            id=field_id,
            offset=definition['offset'],
            size=definition['size'],
            type=definition['type'],
            unit=definition.get('unit'),
            confidence=confidence,
            evidence=evidence,
            evidence_raw=evidence_raw,
            default=default,
            range=range_value,
            hypothesis=definition.get('hypothesis', ''),
            layout_confidence=VERIFIED_STATIC,
            default_read_only=True,
            experimental_required=True,
            risk_ack_required=(confidence != VERIFIED_STATIC),
            source='parameter-map.json',
        )

    def metadata(self, field_id):
        return self.meta(field_id)

    def confidence(self, field_id):
        return self.meta(field_id).confidence

    def normalized_confidence_levels(self):
        return list(CONFIDENCE_LEVELS)

    def as_dict(self):
        return {fid: self.meta(fid).as_dict() for fid in sorted(_FIELD_DEFS)}


# Compatibility alias for callers that use the "spec" name.
ParamSpec = ParamMeta


_DEFAULT_MAP = None


def default_parameter_map():
    global _DEFAULT_MAP
    if _DEFAULT_MAP is None:
        _DEFAULT_MAP = ParameterMap()
    return _DEFAULT_MAP


def require_write_permission(meta, *, experimental=False, risk_acknowledged=False):
    """Enforce the default read-only / Experimental Mode policy.

    Returns normally only when the caller explicitly opened Experimental Mode
    and acknowledged risk for every unverified parameter.
    """
    from .errors import ExperimentalGateError
    if not meta.default_read_only:
        raise ExperimentalGateError(f'{meta.id}: default_read_only is expected to be true')
    if not experimental:
        raise ExperimentalGateError(
            f'{meta.id}: read-only by default; pass experimental=True after review')
    if meta.risk_ack_required and not risk_acknowledged:
        raise ExperimentalGateError(
            f'{meta.id}: confidence={meta.confidence}; explicit risk_acknowledged=True required')
    return True


def validate_range(meta, value):
    """Validate an integer raw value against the software sanity range."""
    from .errors import ValidationError
    if type(value) is not int:
        raise ValidationError(f'{meta.id}: integer raw value required, got {type(value).__name__}')
    if meta.range is not None:
        low, high = meta.range
        if not low <= value <= high:
            raise ValidationError(f'{meta.id}: value {value} outside {low}..{high}')
    elif not 0 <= value <= (2 ** (8 * meta.size) - 1):
        raise ValidationError(f'{meta.id}: value {value} outside 0..{2 ** (8 * meta.size) - 1}')
    return value
