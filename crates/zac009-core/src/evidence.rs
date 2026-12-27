//! Evidence classification and conservative field/parameter metadata.
//!
//! The vocabulary matches ADR-0003. Legacy Python `zac009_sdk` confidence
//! strings are preserved on their own axis and are never upgraded: only
//! `verified-static` maps to [`EvidenceClass::VerifiedStatic`], while
//! `unverified-peer`, `unverified-data` and the unused
//! `verified-dynamic-offline` map conservatively to [`EvidenceClass::Unknown`]
//! unless a specific field basis separately states `INFERRED` or
//! `VERIFIED_RUNTIME`.

use std::fmt;

use crate::error::CoreError;

/// Field evidence class from ADR-0003.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvidenceClass {
    /// Verified in firmware, dump, datasheet or peer code with a citation.
    VerifiedStatic,
    /// Observed on the physical reference unit for the documented scope only.
    VerifiedRuntime,
    /// Reproduced by an offline emulator/harness; not physical proof.
    OfflineEmulated,
    /// Engineering inference from evidence (legacy `HYPOTHESIS`).
    Inferred,
    /// Insufficient evidence; raw bytes are preserved, never auto-written.
    Unknown,
}

impl EvidenceClass {
    /// Stable uppercase label matching the manifest and ADR-0003.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedStatic => "VERIFIED_STATIC",
            Self::VerifiedRuntime => "VERIFIED_RUNTIME",
            Self::OfflineEmulated => "OFFLINE_EMULATED",
            Self::Inferred => "INFERRED",
            Self::Unknown => "UNKNOWN",
        }
    }
}

impl fmt::Display for EvidenceClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Core evidence levels in ADR-0003 order.
pub const EVIDENCE_LEVELS: [EvidenceClass; 5] = [
    EvidenceClass::VerifiedStatic,
    EvidenceClass::VerifiedRuntime,
    EvidenceClass::OfflineEmulated,
    EvidenceClass::Inferred,
    EvidenceClass::Unknown,
];

/// Auxiliary fixture marker. `SYNTHETIC` is deliberately not an
/// [`EvidenceClass`] and can never be promoted to a hardware evidence class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuxiliaryEvidenceMarker {
    /// Generated test stimulus/selftest data, not a device observation.
    Synthetic,
}

impl AuxiliaryEvidenceMarker {
    /// Stable marker string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Synthetic => "SYNTHETIC",
        }
    }
}

impl fmt::Display for AuxiliaryEvidenceMarker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Legacy `zac009_sdk.metadata` confidence strings, preserved verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LegacyConfidence {
    /// `verified-static`
    VerifiedStatic,
    /// `verified-dynamic-offline` (unused in the reference map)
    VerifiedDynamicOffline,
    /// `unverified-data`
    UnverifiedData,
    /// `unverified-peer`
    UnverifiedPeer,
}

impl LegacyConfidence {
    /// Legacy string value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedStatic => "verified-static",
            Self::VerifiedDynamicOffline => "verified-dynamic-offline",
            Self::UnverifiedData => "unverified-data",
            Self::UnverifiedPeer => "unverified-peer",
        }
    }

    /// Conservative core evidence mapping. Never promotes `unverified-*` or
    /// `verified-dynamic-offline` to a verified class.
    pub const fn conservative_core_class(self) -> EvidenceClass {
        match self {
            Self::VerifiedStatic => EvidenceClass::VerifiedStatic,
            Self::VerifiedDynamicOffline | Self::UnverifiedData | Self::UnverifiedPeer => {
                EvidenceClass::Unknown
            }
        }
    }
}

/// Normalize a free-form legacy confidence string with the same precedence as
/// `zac009_sdk.metadata.normalize_confidence`.
pub fn normalize_legacy_confidence(value: Option<&str>) -> LegacyConfidence {
    let Some(text) = value else {
        return LegacyConfidence::UnverifiedData;
    };
    let lower = text.trim().to_ascii_lowercase();
    if lower.contains("unverified-peer") || lower.contains("unverified_peer") {
        LegacyConfidence::UnverifiedPeer
    } else if lower.contains("unverified-data") || lower.contains("unverified_data") {
        LegacyConfidence::UnverifiedData
    } else if lower.contains("verified-dynamic-offline") {
        LegacyConfidence::VerifiedDynamicOffline
    } else if lower.contains("verified-static") || lower == "verified" {
        LegacyConfidence::VerifiedStatic
    } else {
        LegacyConfidence::UnverifiedData
    }
}

/// Inclusive integer range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntRange {
    /// Inclusive minimum.
    pub min: u32,
    /// Inclusive maximum.
    pub max: u32,
}

impl IntRange {
    /// Construct an inclusive range.
    pub const fn new(min: u32, max: u32) -> Self {
        Self { min, max }
    }

    /// Whether `value` lies inside the inclusive range.
    pub const fn contains(self, value: u32) -> bool {
        value >= self.min && value <= self.max
    }
}

/// One evidence claim with its citation/basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evidence {
    /// ADR-0003 evidence class.
    pub class: EvidenceClass,
    /// Citation/basis text.
    pub basis: &'static str,
}

/// Explicit tested scope for a runtime-verified field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestedScope {
    /// Channel label tested (for example `H3`, `H8`), if applicable.
    pub channel: Option<&'static str>,
    /// Internal Bank04 block tested, if applicable.
    pub block: Option<u8>,
    /// Record index tested, if applicable.
    pub record: Option<u8>,
    /// Discrete runtime-tested raw values.
    pub tested_values: &'static [u32],
    /// Runtime-measured continuous raw window, if applicable.
    pub tested_range: Option<IntRange>,
    /// Scope note, including limits and unknowns.
    pub note: &'static str,
}

impl TestedScope {
    const fn values(
        channel: Option<&'static str>,
        block: Option<u8>,
        record: Option<u8>,
        tested_values: &'static [u32],
        note: &'static str,
    ) -> Self {
        Self {
            channel,
            block,
            record,
            tested_values,
            tested_range: None,
            note,
        }
    }

    const fn range(
        channel: Option<&'static str>,
        tested_range: IntRange,
        note: &'static str,
    ) -> Self {
        Self {
            channel,
            block: None,
            record: None,
            tested_values: &[],
            tested_range: Some(tested_range),
            note,
        }
    }
}

/// Evidence metadata for one `FIELD_EVIDENCE` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldEvidence {
    /// Evidence key mirroring Python `FIELD_EVIDENCE`.
    pub field: &'static str,
    /// Functional evidence class.
    pub class: EvidenceClass,
    /// Citation/basis text.
    pub basis: &'static str,
    /// Separate numerical-encoding evidence class, when tracked.
    pub encoding: Option<EvidenceClass>,
    /// Encoding status label, for example `HYPOTHESIS_STRONGLY_SUPPORTED`.
    pub encoding_status: Option<&'static str>,
    /// Tested scope for runtime-verified values.
    pub scope: Option<TestedScope>,
    /// Wire/transport representable range (not a safe operating range).
    pub transport_range: Option<IntRange>,
    /// Documented/static candidate range (not all runtime-verified).
    pub candidate_range: Option<IntRange>,
    /// Software sanity range (not a verified hardware window).
    pub software_range: Option<IntRange>,
    /// Whether every band/channel is independently verified.
    pub all_bands_verified: Option<bool>,
    /// Whether EEPROM persistence is verified.
    pub persistence_verified: Option<bool>,
}

impl FieldEvidence {
    const fn new(field: &'static str, class: EvidenceClass, basis: &'static str) -> Self {
        Self {
            field,
            class,
            basis,
            encoding: None,
            encoding_status: None,
            scope: None,
            transport_range: None,
            candidate_range: None,
            software_range: None,
            all_bands_verified: None,
            persistence_verified: None,
        }
    }

    const fn scope(mut self, scope: TestedScope) -> Self {
        self.scope = Some(scope);
        self
    }

    const fn encoding(mut self, class: EvidenceClass) -> Self {
        self.encoding = Some(class);
        self
    }

    const fn encoding_status(mut self, status: &'static str) -> Self {
        self.encoding_status = Some(status);
        self
    }

    const fn transport_range(mut self, min: u32, max: u32) -> Self {
        self.transport_range = Some(IntRange::new(min, max));
        self
    }

    const fn candidate_range(mut self, min: u32, max: u32) -> Self {
        self.candidate_range = Some(IntRange::new(min, max));
        self
    }

    const fn software_range(mut self, min: u32, max: u32) -> Self {
        self.software_range = Some(IntRange::new(min, max));
        self
    }

    const fn all_bands_verified(mut self, value: bool) -> Self {
        self.all_bands_verified = Some(value);
        self
    }

    const fn persistence_verified(mut self, value: bool) -> Self {
        self.persistence_verified = Some(value);
        self
    }
}

// Shared scope constants mirrored from the Python reference.

/// PEQ runtime-verified channel (public H3).
pub const PEQ_VERIFIED_CHANNEL: &str = "H3";
/// PEQ runtime-verified internal Bank04 block.
pub const PEQ_VERIFIED_BLOCK: u8 = 2;
/// PEQ runtime-verified band/record index.
pub const PEQ_VERIFIED_RECORD: u8 = 17;
/// Shared runtime scope note.
pub const PEQ_RUNTIME_VERIFIED_SCOPE: &str = "H3 Bank04 block2 record r17 only; all 310 \
banks/channels are NOT independently verified; persisted_verified=false";
/// Runtime-tested PEQ frequency raw/Hz values.
pub const PEQ_FREQ_RUNTIME_VERIFIED_VALUES_HZ: [u32; 2] = [775, 1250];
/// Runtime-tested PEQ gain raw values.
pub const PEQ_GAIN_RUNTIME_VERIFIED_RAW_VALUES: [u32; 2] = [540, 593];
/// Runtime-tested PEQ bandwidth raw values.
pub const PEQ_BANDWIDTH_RUNTIME_VERIFIED_RAW_VALUES: [u32; 2] = [112, 224];
/// `r31[6]` is UNKNOWN, not an EQ bypass/enable.
pub const PEQ_R31_6_CLASSIFICATION: EvidenceClass = EvidenceClass::Unknown;
/// `r31[6]` explanatory note.
pub const PEQ_R31_6_NOTE: &str = "r31[6] is NOT an EQ bypass/enable: TEST-011 showed no \
observable amplitude change at tested points; semantics remain UNKNOWN (preserved by RMW)";
/// Bandwidth encoding status.
pub const PEQ_BANDWIDTH_ENCODING_STATUS: &str = "HYPOTHESIS_STRONGLY_SUPPORTED";

const fn scope_values(
    channel: Option<&'static str>,
    block: Option<u8>,
    record: Option<u8>,
    tested_values: &'static [u32],
    note: &'static str,
) -> TestedScope {
    TestedScope::values(channel, block, record, tested_values, note)
}

const fn scope_range(
    channel: Option<&'static str>,
    min: u32,
    max: u32,
    note: &'static str,
) -> TestedScope {
    TestedScope::range(channel, IntRange::new(min, max), note)
}

/// Curated field evidence matrix mirroring `zac009.core.FIELD_EVIDENCE`.
pub const FIELD_EVIDENCE: &[FieldEvidence] = &[
    FieldEvidence::new(
        "output.enable",
        EvidenceClass::VerifiedRuntime,
        "TEST-008A M1/M2 on H8: r31+0 0x00 -> output silent, 0x01 -> audio restored; values \
other than 0x00/0x01 and other outputs UNKNOWN",
    )
    .scope(scope_values(
        Some("H8"),
        Some(7),
        Some(31),
        &[0, 1],
        "only H8 TEST-008A values 0x00/0x01; other values and outputs UNKNOWN",
    )),
    FieldEvidence::new(
        "output.gain",
        EvidenceClass::VerifiedRuntime,
        "TEST-006 on H8: r31+2..3 u16 LE, gain_db = (raw - 600) / 10, raw 480..600 measured \
deviation < 0.1 dB, raw 600 = 0 dB reference; raw > 600, raw < 480 and other outputs UNKNOWN",
    )
    .scope(scope_range(
        Some("H8"),
        480,
        600,
        "raw 480..600 window measured on H8 only; raw < 480, raw > 600 and other outputs UNKNOWN",
    )),
    FieldEvidence::new(
        "output.polarity",
        EvidenceClass::VerifiedRuntime,
        "H3 A/B/A runtime validation (2026-12-26), Bank04 block 2, record 0x1F, r31[1] at block \
offset 0xF9: raw 0 -> 1 write ACK 0x51/readback verified, then restore 0 readback verified; \
operator reported waveform inversion; encoding 0=Normal, 1=Reverse verified on H3 only; other \
values, other outputs and continuous phase/degree are UNKNOWN; no quantitative phase/amplitude \
measurement claimed",
    )
    .scope(scope_values(
        Some("H3"),
        Some(2),
        Some(31),
        &[0, 1],
        "r31[1] functional inversion verified on H3 block 2 record 0x1F for raw 0/1 only",
    )),
    FieldEvidence::new(
        "output.time_alignment",
        EvidenceClass::VerifiedRuntime,
        "Time Alignment functionality VERIFIED_RUNTIME on H3, Bank04 block 2, record 0x1F, \
r31[4:6] u16 LE, for tested raw values 0/5/10/20: writes/readbacks byte-verified; raw 20 \
sine-burst H3 lagged H1 by ~400 us; after restore raw 0 appeared simultaneous within scope \
resolution; no significant gain change or distortion; independent burst repeatability remains \
pending; numerical encoding is separate and INFERRED (raw/48000); sample rate, maximum delay \
and EEPROM persistence NOT verified; other outputs/values UNKNOWN; other bytes preserved",
    )
    .scope(scope_values(
        Some("H3"),
        Some(2),
        Some(31),
        &[0, 5, 10, 20],
        "functional delay verified on H3 block 2 record 0x1F for raw 0/5/10/20 only; \
independent burst repeatability pending; persistence not verified",
    )),
    FieldEvidence::new(
        "output.time_alignment.encoding",
        EvidenceClass::Inferred,
        "Provisional numerical encoding delay_seconds = raw / 48000 (20.833 us/unit); raw \
5/10/20 observed horizontal shifts are consistent with this fit; internal DSP sample rate, \
independent burst repeatability and multi-frequency replication are NOT independently verified; \
other encodings not excluded",
    ),
    FieldEvidence::new(
        "output.time_alignment.max_delay",
        EvidenceClass::Unknown,
        "Maximum supported delay/raw is not established; u16 raw 0..65535 is only the transport \
range and is NOT a verified safe write window; default writes accept only H3-tested safe values \
0/5/10/20 unless explicitly overridden",
    ),
    FieldEvidence::new(
        "output.time_alignment.persistence",
        EvidenceClass::Unknown,
        "EEPROM persistence is NOT verified: ACK and RAM readback do not prove it; EEPROM flush \
is asynchronous and power-cycle/persistence testing is pending (persisted_verified=false)",
    ),
    FieldEvidence::new(
        "output.eq_on",
        EvidenceClass::Unknown,
        "r31+6: DCP680 peer EQ on/off label; ZAC semantics UNKNOWN. TEST-011 showed no \
observable amplitude change when toggling r31[6] 0->1->0 at tested points; r31[6] is NOT \
implemented or claimed as an EQ bypass/enable; preserved byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "output.eq_preset",
        EvidenceClass::Unknown,
        "r31+7: DCP680 peer EQ preset index candidate; ZAC observed 0x06 unverified; preserved \
byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "master_volume",
        EvidenceClass::VerifiedRuntime,
        "TEST-009 on H8: G1[0..1] u16 LE, reference raw 66 = 0 dB; measured 60 -> -5.92 dB, \
54 -> -12.04 dB, 48 -> -17.68 dB; raw - 66 is an approximation (absolute deviation 0.00 / \
+0.08 / -0.04 / +0.32 dB at raw 66 / 60 / 54 / 48; per-step slope deviation <= 0.06 dB/step); \
whole range, raw < 48, raw > 66 and effect on all outputs UNKNOWN",
    )
    .scope(scope_range(
        Some("H8"),
        48,
        66,
        "G1[0..1] window raw 48..66 measured on H8 in TEST-009 only; whole range and other outputs \
UNKNOWN",
    )),
    FieldEvidence::new(
        "crossover.hpf_freq",
        EvidenceClass::VerifiedRuntime,
        "TEST-002 on H8: r32+0..1 HPF frequency in Hz (write 60 -> 1000 Hz read back byte-exact \
at 0x100..0x101; restored to 60 Hz byte-exact in TEST-004 step 1); only 60 Hz and 1000 Hz tested",
    )
    .scope(scope_values(
        Some("H8"),
        Some(7),
        Some(32),
        &[60, 1000],
        "only 60 Hz and 1000 Hz tested on H8",
    )),
    FieldEvidence::new(
        "crossover.lpf_freq",
        EvidenceClass::VerifiedRuntime,
        "TEST-001 on H8: r32+4..5 LPF frequency in Hz (raw 16000 -> 100 read back at \
0x104..0x105, user-reported bass-only output, restore byte-exact; only 16000 Hz and 100 Hz \
tested)",
    )
    .scope(scope_values(
        Some("H8"),
        Some(7),
        Some(32),
        &[100, 16_000],
        "only 16000 Hz and 100 Hz tested on H8",
    )),
    FieldEvidence::new(
        "crossover.hpf_filter_code",
        EvidenceClass::Inferred,
        "TEST-003 on H8 (r32+3 0x01 -> 0x03 with HPF 1000 Hz, readback diff 0x103 only): \
user-reported follow-up reports a steeper transition, ~7.5 dB lower at 750 Hz after \
noise-floor estimation; nominal dB/oct, filter family and order UNKNOWN; preserved \
byte-for-byte by RMW",
    )
    .scope(scope_values(
        Some("H8"),
        Some(7),
        Some(32),
        &[1, 3],
        "only 0x01 -> 0x03 transition observed; nominal dB/oct, family and order UNKNOWN",
    )),
    FieldEvidence::new(
        "crossover.hpf_type_code",
        EvidenceClass::Unknown,
        "r32+2: DCP680 type enum candidate only; not consumed/proven on ZAC; preserved \
byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "crossover.lpf_type_code",
        EvidenceClass::Unknown,
        "r32+6: DCP680 type enum candidate only; not consumed/proven on ZAC; preserved \
byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "crossover.lpf_filter_code",
        EvidenceClass::Unknown,
        "r32+7: DCP680 mode-dependent slope enum; the mode selector is not in the 8-byte \
record; preserved byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "routing.lanes",
        EvidenceClass::VerifiedRuntime,
        "TEST-004/TEST-005 on H8: r33 8 lanes written with 0x00/0x64, record-confined readback \
diff, baseline SHA restored (TEST-005 T5); only 0x00/0x64 are conservative API values",
    )
    .scope(scope_values(
        Some("H8"),
        Some(7),
        Some(33),
        &[0, 100],
        "writes/readbacks on H8 verified only for 0x00/0x64; other lane values UNKNOWN/unsupported",
    )),
    FieldEvidence::new(
        "routing.lane_semantics",
        EvidenceClass::Inferred,
        "mode 0x04 listening: H1/H3 Left, H2/H4/H10 Right, H5..H8 both, H9 sub band; 4 \
co-phased lanes ~+12 dB (TEST-005); not independently measured; even=Left/odd=Right is an \
unverified hypothesis",
    ),
    FieldEvidence::new(
        "eq.freq",
        EvidenceClass::VerifiedRuntime,
        "TEST-013 on H3 Bank04 block2 record r17 (0x11), fixed gain raw540/bandwidth raw112: \
moving frequency raw 775<->1250 moved the selective PEQ center from 775 to 1250 Hz; B-A1 \
normalized +1.8277@500, +3.1482@775, -3.1482@1250, -1.4876@2000 dB; nominal prediction RMS \
residual 0.2882 dB; A2-A1 max 0.1066 dB; S4-S0 max 0.1028 dB. Frequency-shift functionality \
VERIFIED_RUNTIME on H3 r17 for tested values 775/1250 Hz ONLY; numerical raw-Hz encoding \
INFERRED; u16 transport range 0..65535 is NOT a hardware operating range; documented/static ISO \
candidate 20..20000 Hz is not all runtime-verified; all 310 bands/channels NOT independently \
verified; persisted_verified=false",
    )
    .encoding(EvidenceClass::Inferred)
    .scope(scope_values(
        Some("H3"),
        Some(2),
        Some(17),
        &[775, 1250],
        "tested 775/1250 Hz only on H3 block2 r17; u16 0..65535 is transport only; static \
candidate 20..20000 Hz is not all runtime-verified; all 310 bands/channels not verified",
    ))
    .transport_range(0, 65_535)
    .candidate_range(20, 20_000)
    .all_bands_verified(false)
    .persistence_verified(false),
    FieldEvidence::new(
        "eq.freq.encoding",
        EvidenceClass::Inferred,
        "Raw u16 LE interpreted as frequency in Hz is INFERRED (static layout, observed ISO \
ladder and TEST-013 center shift support it; not a full-range numerical calibration). u16 \
transport range 0..65535 is encoding/transport only, NOT a hardware operating range; \
static/documented ISO candidate 20..20000 Hz is not all runtime-verified",
    )
    .transport_range(0, 65_535)
    .candidate_range(20, 20_000),
    FieldEvidence::new(
        "eq.freq.hardware_operating_range",
        EvidenceClass::VerifiedRuntime,
        "Verified hardware operating values are ONLY 775 and 1250 Hz on H3 Bank04 block2 r17 \
(TEST-013 conditions); not a continuous/full operating range; all 310 bands/channels are NOT \
independently verified; static candidate 20..20000 Hz and u16 range 0..65535 are not verified \
hardware ranges",
    )
    .scope(scope_values(
        Some("H3"),
        Some(2),
        Some(17),
        &[775, 1250],
        "only 775 and 1250 Hz on H3 block2 r17; not a continuous operating range",
    )),
    FieldEvidence::new(
        "eq.gain",
        EvidenceClass::VerifiedRuntime,
        "TEST-010/012/013 on H3 Bank04 block2 record r17: functional PEQ gain effect \
VERIFIED_RUNTIME for tested raw values 593 and 540 only (center attenuation -5.1068 dB at \
775 Hz vs nominal -5.3 dB for raw 593->540); numerical encoding raw*0.1-60 dB (raw 600 ~= 0 dB) \
is INFERRED; only one 11-point sweep, not a full calibration; software range raw 0..1200 is \
not a verified hardware range; other bands/channels not independently verified; \
persisted_verified=false",
    )
    .encoding(EvidenceClass::Inferred)
    .scope(scope_values(
        Some("H3"),
        Some(2),
        Some(17),
        &[540, 593],
        "tested raw 540/593 only on H3 block2 r17; software range raw 0..1200 is not a verified \
hardware range",
    ))
    .transport_range(0, 65_535)
    .software_range(0, 1200)
    .all_bands_verified(false)
    .persistence_verified(false),
    FieldEvidence::new(
        "eq.gain.encoding",
        EvidenceClass::Inferred,
        "Gain encoding db = raw*0.1 - 60.0 dB and inverse raw = round((db+60)/0.1); raw 600 ~= \
0 dB candidate. Runtime-supported only for tested raw 593/540 on H3 r17; not a full calibration \
and software range raw 0..1200 is not a verified hardware operating range",
    )
    .transport_range(0, 65_535)
    .software_range(0, 1200),
    FieldEvidence::new(
        "eq.bandwidth",
        EvidenceClass::VerifiedRuntime,
        "TEST-012 on H3 Bank04 block2 record r17, fixed gain540/freq775: bandwidth raw \
112<->224 increased attenuation at 500 and 1250 Hz; B-A1 normalized -1.8659 dB@500, \
0.0000@775, -1.8748 dB@1250; A1=A2. Functional bandwidth effect VERIFIED_RUNTIME on H3 r17 for \
tested raw values 112/224 only; octave-bandwidth candidate raw*0.01+0.05 Oct (112->1.17 Oct, \
224->2.29 Oct) is INFERRED/HYPOTHESIS strongly supported (nominal RMS residual 0.0882 dB); \
direct Q=raw/100 contradicted (RMS 2.9070 dB, opposite direction); exact formula/full range \
not calibrated; all 310 bands/channels not independently verified; persisted_verified=false",
    )
    .encoding(EvidenceClass::Inferred)
    .encoding_status(PEQ_BANDWIDTH_ENCODING_STATUS)
    .scope(scope_values(
        Some("H3"),
        Some(2),
        Some(17),
        &[112, 224],
        "tested raw 112/224 only on H3 block2 r17; direct Q=raw/100 contradicted; software \
range raw 0..1000 is not a verified hardware window",
    ))
    .transport_range(0, 65_535)
    .software_range(0, 1000)
    .all_bands_verified(false)
    .persistence_verified(false),
    FieldEvidence::new(
        "eq.bandwidth.encoding",
        EvidenceClass::Inferred,
        "Octave-bandwidth candidate oct = raw*0.01 + 0.05 (raw 112 -> 1.17 Oct, raw 224 -> \
2.29 Oct) strongly supported HYPOTHESIS on H3 r17; direct Q=raw/100 is contradicted (RMS \
2.9070 dB vs 0.0882 dB octave model); exact formula, absolute Q and full range are not \
calibrated",
    )
    .encoding_status(PEQ_BANDWIDTH_ENCODING_STATUS)
    .transport_range(0, 65_535)
    .software_range(0, 1000),
    FieldEvidence::new(
        "eq.q",
        EvidenceClass::VerifiedRuntime,
        "Alias of eq.bandwidth: functional bandwidth effect VERIFIED_RUNTIME on H3 r17 for \
tested raw 112/224 only; octave-bandwidth candidate oct = raw*0.01 + 0.05 \
(INFERRED/HYPOTHESIS strongly supported); direct Q=raw/100 contradicted; all 310 \
bands/channels not independently verified; persisted_verified=false",
    )
    .encoding(EvidenceClass::Inferred)
    .encoding_status(PEQ_BANDWIDTH_ENCODING_STATUS)
    .scope(scope_values(
        Some("H3"),
        Some(2),
        Some(17),
        &[112, 224],
        "alias of eq.bandwidth; tested raw 112/224 only on H3 block2 r17",
    ))
    .transport_range(0, 65_535)
    .software_range(0, 1000)
    .all_bands_verified(false)
    .persistence_verified(false),
    FieldEvidence::new(
        "eq.unknown_pad",
        EvidenceClass::Unknown,
        "r00..r30+6..7 unknown; preserved byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "r34",
        EvidenceClass::Unknown,
        "r34 opaque at the MCU (no consumer/clamp/scale); peer candidate names only; preserved \
byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "r35",
        EvidenceClass::Unknown,
        "r35 opaque at the MCU (no consumer/clamp/scale); peer candidate names only; preserved \
byte-for-byte by RMW",
    ),
    FieldEvidence::new(
        "r36",
        EvidenceClass::Unknown,
        "r36 8-byte name string candidate (zero in observed exports); preserved byte-for-byte \
by RMW",
    ),
    FieldEvidence::new(
        "source.g0_0",
        EvidenceClass::Unknown,
        "G0[0] is the leading Input Source / mode candidate: factory default 0x04 in \
app_restore_settings (VERIFIED_STATIC), observed 0x02 with Bluetooth connected and 0x04 with \
Bluetooth off on one bench unit; the official source value table is UNKNOWN - do not name \
0x02/0x04 as Bluetooth/RCA",
    ),
    FieldEvidence::new(
        "source.g0_flags",
        EvidenceClass::VerifiedStatic,
        "G0[2] flags byte (not a fixed config value): bit0 set after restore, bit1 mirrors DSP \
peer status (status & 0x30) in the USART2 IRQ",
    ),
    FieldEvidence::new(
        "globals.g0_unknown",
        EvidenceClass::Unknown,
        "G0[1], G0[3], G0[4..7]: no verified meaning or MCU consumer; preserved byte-for-byte \
by RMW and never written by core v0.1",
    ),
    FieldEvidence::new(
        "globals.g1_unknown",
        EvidenceClass::Unknown,
        "G1[2], G1[3..4], G1[5], G1[7]: no verified meaning or MCU consumer; preserved \
byte-for-byte by RMW and never written by core v0.1",
    ),
    FieldEvidence::new(
        "globals.g1_gate",
        EvidenceClass::VerifiedStatic,
        "G1[6] gate byte: while 0 the USART2 serializer forces G1 byte0 to 0 (mute); never \
write it",
    ),
    FieldEvidence::new(
        "globals.g2",
        EvidenceClass::Unknown,
        "G2 has no MCU consumer; 8 bytes are data-based only",
    ),
    FieldEvidence::new(
        "limiter",
        EvidenceClass::Unknown,
        "r34/r35 opaque at the MCU (no consumer/clamp/scale); TEST-014/015 established only \
conditional negative observations under narrow tested conditions; limiter semantics and \
parameters remain UNKNOWN; no limiter write/enable API exists",
    ),
    FieldEvidence::new(
        "limiter.enable",
        EvidenceClass::Unknown,
        "No limiter activation/enable bit is established; r34/r35 candidate fields are not \
proven limiter controls; no write or toggle is exposed",
    ),
];

/// Look up a `FIELD_EVIDENCE` entry by exact key.
pub fn field_evidence(field: &str) -> Option<&'static FieldEvidence> {
    FIELD_EVIDENCE.iter().find(|entry| entry.field == field)
}

/// Look up a `FIELD_EVIDENCE` entry or return an unknown-field error.
pub fn evidence_of(field: &str) -> Result<&'static FieldEvidence, CoreError> {
    field_evidence(field).ok_or_else(|| CoreError::UnknownField(field.to_owned()))
}

/// Parameter wire representation type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterType {
    /// One-byte unsigned integer.
    U8,
    /// Two-byte little-endian unsigned integer.
    U16,
    /// Fixed byte string (length in bytes).
    Bytes(usize),
}

/// Default raw value from the Python parameter map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterDefault {
    /// One-byte default.
    U8(u8),
    /// Two-byte default.
    U16(u16),
    /// Fixed byte-string default.
    Bytes(&'static [u8]),
}

/// Conservative write support classification for a typed field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteSupport {
    /// Typed decode and validated patch helper exist (still policy-gated by
    /// callers; `default_read_only` remains true).
    GatedCodec,
    /// Decode/raw inspection only; no patch helper accepts this field.
    DecodeOnly,
    /// Opaque/unknown record not exposed as a control.
    Unsupported,
}

/// Conservative parameter metadata mirroring `parameter-map.json` /
/// `zac009_sdk.metadata._FIELD_DEFS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParameterMeta {
    /// Canonical field id.
    pub id: &'static str,
    /// Byte offset within the record/global block.
    pub offset: usize,
    /// Field byte size.
    pub size: usize,
    /// Wire representation type.
    pub param_type: ParameterType,
    /// Legacy unit label, if any.
    pub unit: Option<&'static str>,
    /// Legacy confidence string (never upgraded).
    pub legacy_confidence: LegacyConfidence,
    /// Legacy software sanity range, if defined.
    pub range: Option<(u32, u32)>,
    /// Legacy default raw value.
    pub default_raw: ParameterDefault,
    /// Legacy hypothesis text.
    pub hypothesis: &'static str,
    /// Always true in the reference map.
    pub default_read_only: bool,
    /// Always true in the reference map.
    pub experimental_required: bool,
    /// Requires explicit risk acknowledgment when legacy confidence is not
    /// `verified-static`.
    pub risk_ack_required: bool,
    /// Conservative write support in this crate.
    pub write_support: WriteSupport,
}

const fn meta(
    id: &'static str,
    offset: usize,
    size: usize,
    param_type: ParameterType,
    unit: Option<&'static str>,
    legacy_confidence: LegacyConfidence,
    range: Option<(u32, u32)>,
    default_raw: ParameterDefault,
    hypothesis: &'static str,
    write_support: WriteSupport,
) -> ParameterMeta {
    let risk_ack_required = match legacy_confidence {
        LegacyConfidence::VerifiedStatic => false,
        LegacyConfidence::VerifiedDynamicOffline
        | LegacyConfidence::UnverifiedData
        | LegacyConfidence::UnverifiedPeer => true,
    };
    ParameterMeta {
        id,
        offset,
        size,
        param_type,
        unit,
        legacy_confidence,
        range,
        default_raw,
        hypothesis,
        default_read_only: true,
        experimental_required: true,
        risk_ack_required,
        write_support,
    }
}

const ZERO8: &[u8] = &[0, 0, 0, 0, 0, 0, 0, 0];
const ZERO4: &[u8] = &[0, 0, 0, 0];
const ZERO2: &[u8] = &[0, 0];
const G2_DEFAULT: &[u8] = &[0x06, 0x0C, 0x0F, 0x12, 0x16, 0x17, 0x00, 0x00];

/// Parameter metadata table mirroring the Python reference `_FIELD_DEFS`.
pub const PARAMETER_METAS: &[ParameterMeta] = &[
    meta(
        "eq.freq",
        0,
        2,
        ParameterType::U16,
        Some("Hz"),
        LegacyConfidence::UnverifiedPeer,
        Some((20, 20_000)),
        ParameterDefault::U16(1000),
        "raw u16 LE interpreted as frequency in Hz (INFERRED numeric encoding); functional \
frequency-shift VERIFIED_RUNTIME only on H3 Bank04 block2 r17 at tested raw values 775/1250 Hz \
(TEST-013); u16 transport range 0..65535 is NOT a hardware operating range; documented/static \
ISO candidate 20..20000 Hz is not all runtime-verified; all 310 bands/channels not independently \
verified",
        WriteSupport::GatedCodec,
    ),
    meta(
        "eq.gain",
        2,
        2,
        ParameterType::U16,
        Some("0.1 dB raw"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 1200)),
        ParameterDefault::U16(600),
        "gain_db = raw*0.1 - 60.0 dB (INFERRED; raw 600 ~= 0 dB); functional gain effect \
VERIFIED_RUNTIME only on H3 r17 at tested raw values 593/540 (TEST-010/012/013); software \
sanity range raw 0..1200 is not a full calibration",
        WriteSupport::GatedCodec,
    ),
    meta(
        "eq.q",
        4,
        2,
        ParameterType::U16,
        Some("Oct candidate"),
        LegacyConfidence::UnverifiedData,
        Some((0, 1000)),
        ParameterDefault::U16(52),
        "octave-bandwidth candidate oct = raw*0.01 + 0.05 (raw 112 -> 1.17 Oct, raw 224 -> \
2.29 Oct; INFERRED/HYPOTHESIS strongly supported TEST-012; direct Q=raw/100 contradicted); \
functional bandwidth effect VERIFIED_RUNTIME only on H3 r17 at tested raw values 112/224; \
exact formula/full range not calibrated",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r31.enable",
        0,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedPeer,
        Some((0, 1)),
        ParameterDefault::U8(1),
        "DCP680 Enable/On-Off (getter 0x4b1760, setter 0x4afa30, formatter 0x4b4750: 1=On, \
0=OFF; UI 0xbf4+ch -> 0x4c4aa0); ZAC unverified-peer (schema candidate only)",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r31.polarity",
        1,
        1,
        ParameterType::U8,
        Some("enum 0=Pol+/1=Pol- candidate"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 1)),
        ParameterDefault::U8(0),
        "DCP680 POL polarity byte1 (getter 0x4b17a0, setter 0x4afa80, formatter 0x4b4620: \
0=Pol+, 1=Pol-; UI 0xbfe+ch -> 0x4c4e30); NOT byte6. ZAC unverified-peer (observed byte1=0)",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r31.level",
        2,
        2,
        ParameterType::U16,
        Some("panel-level (raw/10 candidate)"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 65_535)),
        ParameterDefault::U16(600),
        "panel display = raw/10 (600 -> 60.0); DCP gain candidate raw*0.1-60 dB (getter \
0x4b17?/formatter 0x4b4510); ZAC physical unit unverified-peer",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r31.time",
        4,
        2,
        ParameterType::U16,
        Some("raw (0.1 ms candidate)"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 65_535)),
        ParameterDefault::U16(0),
        "DCP680 time formatter 0x4b4830 verified-static: raw<100 -> raw*0.1 ms; raw>=100 -> \
(raw-100)+10.0 ms (raw-90); UI clamp [0,960] candidate; ZAC unverified-peer",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r31.eq_on",
        6,
        1,
        ParameterType::U8,
        Some("enum 0=OFF/1=On candidate"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 1)),
        ParameterDefault::U8(0),
        "DCP680 EQ on/off byte6 (getter 0x4afbb0, setter 0x4afaf0; propagates 31 EQ band \
objects). NOT polarity. ZAC semantics UNKNOWN: TEST-011 showed no observable amplitude effect \
at tested points; NOT an EQ bypass/enable and never exposed as one by Core SDK; preserved by RMW",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "r31.eq_preset",
        7,
        1,
        ParameterType::U8,
        Some("preset index candidate"),
        LegacyConfidence::UnverifiedPeer,
        None,
        ParameterDefault::U8(6),
        "DCP680 EQ preset index byte7 (getter 0x4b17e0, setters 0x4afcc0/0x4afe20, table \
0x4afe70; DCP default 0, writable). ZAC observed 6 is a candidate preset index, unverified-peer; \
not a constant",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "r32.hpf_freq",
        0,
        2,
        ParameterType::U16,
        Some("Hz"),
        LegacyConfidence::UnverifiedPeer,
        Some((1, 20_000)),
        ParameterDefault::U16(20),
        "HPF cutoff Hz (DCP getter 0x4794b0); DCP sanitize 0x43f870 HPF<1000 -> 1000 is DCP-only \
and NOT applied to ZAC",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r32.hpf_type",
        2,
        1,
        ParameterType::U8,
        Some("enum 0..2 candidate"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 2)),
        ParameterDefault::U8(0),
        "DCP680 enum 0=Link_Ril (Linkwitz-Riley), 1=Bessel, 2=Butter_W (Butterworth), formatter \
0x477ee0; ZAC unverified-peer",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "r32.hpf_slope",
        3,
        1,
        ParameterType::U8,
        Some("enum 0..1 candidate (HPF)"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 6)),
        ParameterDefault::U8(1),
        "DCP680 HPF slope formatter 0x478080: 0=6dB/Oct, 1=12dB/Oct; sanitize 0x43f870 clamps \
HPF slope 7->6 only (DCP-only). ZAC unverified-peer",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "r32.lpf_freq",
        4,
        2,
        ParameterType::U16,
        Some("Hz"),
        LegacyConfidence::UnverifiedPeer,
        Some((1, 20_000)),
        ParameterDefault::U16(20_000),
        "LPF cutoff Hz (DCP getter 0x4794b0); DCP sanitize sets 20000 if lpf_freq < hpf_freq \
(strict <, not <=); DCP-only, not applied to ZAC",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r32.lpf_type",
        6,
        1,
        ParameterType::U8,
        Some("enum 0..2 candidate"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 2)),
        ParameterDefault::U8(1),
        "DCP680 enum 0=Link_Ril, 1=Bessel, 2=Butter_W (formatter 0x477ee0); ZAC unverified-peer",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "r32.lpf_slope",
        7,
        1,
        ParameterType::U8,
        Some("enum mode-dependent candidate (LPF)"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 7)),
        ParameterDefault::U8(1),
        "DCP680 LPF slope formatter 0x478180 depends on mode field obj+0x840 (mode0: \
0..6=12..48dB/Oct, 7=OFF; mode1: 0/1=12/24dB/Oct). Mode is not in the 8-byte r32 record, so ZAC \
LPF slope label cannot be determined. DCP sanitize does not clamp LPF slope 7 (OFF valid). ZAC \
unverified-peer",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "r33.lane",
        0,
        1,
        ParameterType::U8,
        Some("weight percent candidate"),
        LegacyConfidence::UnverifiedData,
        Some((0, 100)),
        ParameterDefault::U8(0),
        "observed 0x00/0x64; 0x64=100% weight candidate; Left=even lanes 0,2,4,6 / Right=odd \
1,3,5,7 is a hypothesis",
        WriteSupport::GatedCodec,
    ),
    meta(
        "r34.id",
        0,
        2,
        ParameterType::U16,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U16(1),
        "unknown (delay/phase candidate)",
        WriteSupport::Unsupported,
    ),
    meta(
        "r34.c56",
        2,
        2,
        ParameterType::U16,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U16(56),
        "unknown constant candidate",
        WriteSupport::Unsupported,
    ),
    meta(
        "r34.c500",
        4,
        2,
        ParameterType::U16,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U16(500),
        "unknown constant candidate",
        WriteSupport::Unsupported,
    ),
    meta(
        "r34.flag",
        6,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(1),
        "unknown flag candidate",
        WriteSupport::Unsupported,
    ),
    meta(
        "r34.pad",
        7,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(0),
        "padding/preserved",
        WriteSupport::Unsupported,
    ),
    meta(
        "r35.c420",
        0,
        2,
        ParameterType::U16,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U16(420),
        "unknown (form B uses 0)",
        WriteSupport::Unsupported,
    ),
    meta(
        "r35.c56",
        2,
        2,
        ParameterType::U16,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U16(56),
        "unknown (form B uses 0)",
        WriteSupport::Unsupported,
    ),
    meta(
        "r35.c500",
        4,
        2,
        ParameterType::U16,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U16(500),
        "unknown (form B uses 1)",
        WriteSupport::Unsupported,
    ),
    meta(
        "r35.flag",
        6,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(0),
        "unknown",
        WriteSupport::Unsupported,
    ),
    meta(
        "r35.dd",
        7,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(0),
        "observed 0/1; unknown",
        WriteSupport::Unsupported,
    ),
    meta(
        "r36.name",
        0,
        8,
        ParameterType::Bytes(8),
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::Bytes(ZERO8),
        "8-byte name string; zero in mode04 H8; encoding unverified-data",
        WriteSupport::Unsupported,
    ),
    meta(
        "G0.mode",
        0,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::VerifiedStatic,
        Some((0, 5)),
        ParameterDefault::U8(4),
        "active preset/mode index; panel clamp 1..3, A1 0x02 no clamp",
        WriteSupport::GatedCodec,
    ),
    meta(
        "G0.unknown1",
        1,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(0),
        "unknown; always 0 observed",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "G0.flags",
        2,
        1,
        ParameterType::U8,
        Some("bitmap"),
        LegacyConfidence::VerifiedStatic,
        None,
        ParameterDefault::U8(1),
        "bit0 boot/ready; bit1 DSP peer status (status&0x30)",
        WriteSupport::GatedCodec,
    ),
    meta(
        "G0.field3",
        3,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(0),
        "unknown; A1/A2 0x23 routes to it",
        WriteSupport::GatedCodec,
    ),
    meta(
        "G0.reserved4_7",
        4,
        4,
        ParameterType::Bytes(4),
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::Bytes(ZERO4),
        "unknown; RMW preserve",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "G1.level",
        0,
        2,
        ParameterType::U16,
        Some("panel level (default 60, max 66)"),
        LegacyConfidence::UnverifiedPeer,
        Some((0, 66)),
        ParameterDefault::U16(60),
        "panel +/-1 clamp 0..66; physical unit unverified-peer",
        WriteSupport::GatedCodec,
    ),
    meta(
        "G1.unknown2",
        2,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(25),
        "unknown (observed 25)",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "G1.unknown3_4",
        3,
        2,
        ParameterType::Bytes(2),
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::Bytes(ZERO2),
        "unknown; RMW preserve",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "G1.unknown5",
        5,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(50),
        "unknown (observed 50)",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "G1.gate",
        6,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::VerifiedStatic,
        Some((0, 1)),
        ParameterDefault::U8(1),
        "gate pulse / serializer gate",
        WriteSupport::GatedCodec,
    ),
    meta(
        "G1.unknown7",
        7,
        1,
        ParameterType::U8,
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::U8(0),
        "unknown",
        WriteSupport::DecodeOnly,
    ),
    meta(
        "G2.raw",
        0,
        8,
        ParameterType::Bytes(8),
        None,
        LegacyConfidence::UnverifiedData,
        None,
        ParameterDefault::Bytes(G2_DEFAULT),
        "unknown 8-byte G2 block; RMW preserve",
        WriteSupport::GatedCodec,
    ),
];

/// Resolve deprecated Python field aliases to canonical ids.
pub fn canonical_parameter_id(field_id: &str) -> &str {
    match field_id {
        "r31.pad1" => "r31.polarity",
        "r31.flag6" => "r31.eq_on",
        "r31.ver7" => "r31.eq_preset",
        "eq.bandwidth" => "eq.q",
        other => other,
    }
}

/// Look up conservative parameter metadata by field id or legacy alias.
pub fn parameter_meta(field_id: &str) -> Option<&'static ParameterMeta> {
    let canonical = canonical_parameter_id(field_id);
    PARAMETER_METAS.iter().find(|entry| entry.id == canonical)
}

/// A control/field that stays UNKNOWN or unsupported for ZAC-009.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedControl {
    /// Stable control identifier.
    pub id: &'static str,
    /// Wire location description.
    pub location: &'static str,
    /// Evidence classification (always Unknown for these entries).
    pub evidence: Evidence,
    /// Reason and RMW behavior.
    pub reason: &'static str,
}

/// Unknown/unsupported controls that must not gain DCP680 semantics.
pub const UNSUPPORTED_CONTROLS: &[UnsupportedControl] = &[
    UnsupportedControl {
        id: "r31.eq_on",
        location: "Bank04 r31 byte 6 (block offset 0xF8+6)",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "output.eq_on",
        },
        reason: PEQ_R31_6_NOTE,
    },
    UnsupportedControl {
        id: "r31.eq_preset",
        location: "Bank04 r31 byte 7 (block offset 0xF8+7)",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "output.eq_preset",
        },
        reason: "DCP680 preset index candidate only; ZAC observed 0x06 unverified; preserved \
byte-for-byte by RMW, never exposed as a control",
    },
    UnsupportedControl {
        id: "r34",
        location: "Bank04 record r34",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "r34",
        },
        reason: "opaque at the MCU (no consumer/clamp/scale); peer candidate names only; \
preserved byte-for-byte by RMW",
    },
    UnsupportedControl {
        id: "r35",
        location: "Bank04 record r35",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "r35",
        },
        reason: "opaque at the MCU (no consumer/clamp/scale); peer candidate names only; \
preserved byte-for-byte by RMW",
    },
    UnsupportedControl {
        id: "r36",
        location: "Bank04 record r36",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "r36",
        },
        reason: "8-byte name-string candidate only; preserved byte-for-byte by RMW",
    },
    UnsupportedControl {
        id: "limiter",
        location: "r34/r35 candidate records (ZAC MCU has no proven consumer)",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "limiter",
        },
        reason: "limiter semantics/parameters are UNKNOWN; no limiter write/enable API exists",
    },
    UnsupportedControl {
        id: "limiter.enable",
        location: "no proven enable bit",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "limiter.enable",
        },
        reason: "no limiter activation/enable bit is established; never auto-written or toggled",
    },
    UnsupportedControl {
        id: "eq.unknown_pad",
        location: "Bank04 r00..r30 bytes +6..+7",
        evidence: Evidence {
            class: EvidenceClass::Unknown,
            basis: "eq.unknown_pad",
        },
        reason: "unknown pad bytes; preserved byte-for-byte by RMW",
    },
];

/// Opaque/unsupported Bank04 record ids (`r34`, `r35`, `r36`).
pub const UNKNOWN_RECORD_IDS: [u8; 3] = [34, 35, 36];

/// Look up an explicitly unsupported control entry.
pub fn unsupported_control(id: &str) -> Option<&'static UnsupportedControl> {
    UNSUPPORTED_CONTROLS.iter().find(|entry| entry.id == id)
}

/// No limiter control (including any limiter enable/toggle) is supported.
pub const LIMITER_SUPPORTED: bool = false;
