//! Typed request builders for the verified MLPH-EV1.03 operation surface.
//!
//! Every builder validates its inputs before producing a [`Frame`]. Nothing
//! here performs I/O; callers own transport, session gating and write safety.

use std::fmt;

use crate::{
    ALLOWED_SLOT, APP_VERSION_LEN, BANK3_COUNT, BANK3_GROUP, BANK3_SIZE, BANK4_COUNT, BANK4_GROUP,
    BANK4_SIZE, BLOCK_READ_SELECTOR, Frame, GLOBAL_PAYLOAD_SIZE, GLOBALS_GROUP, HID_REPORT_SIZE,
    ProtocolError, QUERY_KIND, RECORD_INDEX_MAX, RECORD_SIZE, ROUTING_LANE_COUNT, ROUTING_RECORD,
    VERSION_INDEX, WRITE_KIND,
};

/// A typed request-construction or parameter-validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestError {
    /// Logical device address does not fit in one wire byte.
    InvalidAddress { address: u16 },
    /// Only the live preset slot (`0x00`) is accepted.
    InvalidSlot { slot: u8 },
    /// Group is not allowed for this operation.
    InvalidGroup { group: u8 },
    /// Block index is outside the group's allowlist.
    InvalidBlock { group: u8, block: u8 },
    /// Record index is outside `0x00..=0x24`.
    InvalidRecord { record: u8 },
    /// Payload length does not match the operation's fixed size.
    InvalidPayloadLength { expected: usize, actual: usize },
    /// Global read index is not one of G0 (`0x02`), G1 (`0x05`) or G2 (`0x06`).
    InvalidGlobalIndex { index: u8 },
    /// Routing lane value is outside the conservative `{0x00, 0x64}` set.
    InvalidRoutingLane { lane: usize, value: u8 },
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAddress { address } => {
                write!(
                    f,
                    "logical address must be one byte (0..=255), got {address}"
                )
            }
            Self::InvalidSlot { slot } => {
                write!(f, "only slot 0 (live preset) is supported, got {slot}")
            }
            Self::InvalidGroup { group } => write!(f, "unsupported group 0x{group:02X}"),
            Self::InvalidBlock { group, block } => {
                write!(
                    f,
                    "block index {block} outside group 0x{group:02X} allowlist"
                )
            }
            Self::InvalidRecord { record } => {
                write!(f, "record 0x{record:02X} outside 0x00..=0x24")
            }
            Self::InvalidPayloadLength { expected, actual } => {
                write!(f, "payload must be exactly {expected} bytes, got {actual}")
            }
            Self::InvalidGlobalIndex { index } => {
                write!(
                    f,
                    "global index must be 2 (G0), 5 (G1) or 6 (G2), got {index}"
                )
            }
            Self::InvalidRoutingLane { lane, value } => write!(
                f,
                "routing lane {lane} value 0x{value:02X} not in conservative set {{0x00, 0x64}}"
            ),
        }
    }
}

impl std::error::Error for RequestError {}

fn validate_address(address: u16) -> Result<u8, RequestError> {
    u8::try_from(address).map_err(|_| RequestError::InvalidAddress { address })
}

fn validate_slot(slot: u8) -> Result<(), RequestError> {
    if slot == ALLOWED_SLOT {
        Ok(())
    } else {
        Err(RequestError::InvalidSlot { slot })
    }
}

fn validate_record_group(group: u8) -> Result<(), RequestError> {
    if group == BANK4_GROUP {
        Ok(())
    } else {
        Err(RequestError::InvalidGroup { group })
    }
}

fn validate_record_block(block: u8) -> Result<(), RequestError> {
    if block < BANK4_COUNT {
        Ok(())
    } else {
        Err(RequestError::InvalidBlock {
            group: BANK4_GROUP,
            block,
        })
    }
}

/// Verified globals indexes (`G0`, `G1`, `G2`) addressed via `A2/09/<index>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalIndex {
    G0,
    G1,
    G2,
}

impl GlobalIndex {
    /// Construct from the wire index byte, accepting only `2`, `5` or `6`.
    ///
    /// # Errors
    ///
    /// Returns [`RequestError::InvalidGlobalIndex`] for any other value.
    pub fn from_wire_byte(index: u8) -> Result<Self, RequestError> {
        match index {
            0x02 => Ok(Self::G0),
            0x05 => Ok(Self::G1),
            0x06 => Ok(Self::G2),
            _ => Err(RequestError::InvalidGlobalIndex { index }),
        }
    }

    /// Wire index byte (`0x02`, `0x05` or `0x06`).
    #[must_use]
    pub const fn wire_byte(self) -> u8 {
        match self {
            Self::G0 => 0x02,
            Self::G1 => 0x05,
            Self::G2 => 0x06,
        }
    }
}

/// Bank groups that support block reads (`03` diagnostic, `04` live Bank04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankGroup {
    Bank3,
    Bank4,
}

impl BankGroup {
    /// Construct from the wire group byte, accepting only `0x03` or `0x04`.
    ///
    /// # Errors
    ///
    /// Returns [`RequestError::InvalidGroup`] for any other value.
    pub fn from_wire_byte(group: u8) -> Result<Self, RequestError> {
        match group {
            BANK3_GROUP => Ok(Self::Bank3),
            BANK4_GROUP => Ok(Self::Bank4),
            _ => Err(RequestError::InvalidGroup { group }),
        }
    }

    /// Wire group byte (`0x03` or `0x04`).
    #[must_use]
    pub const fn wire_byte(self) -> u8 {
        match self {
            Self::Bank3 => BANK3_GROUP,
            Self::Bank4 => BANK4_GROUP,
        }
    }

    /// Number of allowed blocks in this group (5 or 10).
    #[must_use]
    pub const fn block_count(self) -> u8 {
        match self {
            Self::Bank3 => BANK3_COUNT,
            Self::Bank4 => BANK4_COUNT,
        }
    }

    /// Expected payload size for one block of this group (288 or 296 bytes).
    #[must_use]
    pub const fn block_size(self) -> usize {
        match self {
            Self::Bank3 => BANK3_SIZE,
            Self::Bank4 => BANK4_SIZE,
        }
    }
}

/// Version read: `A2` slot 0 group 9 index 4 selector 0, 11-byte reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRead {
    address: u8,
}

impl VersionRead {
    /// Build a version read for a logical device address byte.
    ///
    /// # Errors
    ///
    /// Returns [`RequestError::InvalidAddress`] when `address` exceeds one byte.
    pub fn new(address: u16) -> Result<Self, RequestError> {
        Ok(Self {
            address: validate_address(address)?,
        })
    }

    /// Logical device address byte used on the wire.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Expected reply payload length (`MLPH-EV1.03` length).
    #[must_use]
    pub const fn expected_payload_len(&self) -> usize {
        APP_VERSION_LEN
    }

    /// Response-matching key `(address, slot, group, index, selector, echo)`.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
        [
            self.address,
            ALLOWED_SLOT,
            GLOBALS_GROUP,
            VERSION_INDEX,
            0,
            0,
            0,
        ]
    }

    /// Build the wire [`Frame`].
    #[must_use]
    pub fn frame(&self) -> Frame {
        Frame {
            kind: QUERY_KIND,
            address: self.address,
            slot: ALLOWED_SLOT,
            group: GLOBALS_GROUP,
            index: VERSION_INDEX,
            selector: 0,
            echo: [0, 0],
            payload: Vec::new(),
        }
    }

    /// Encode into zero-padded 64-byte HID reports.
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError`] if the frame cannot be encoded.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        self.frame().encode_reports()
    }
}

/// Global read (`G0`/`G1`/`G2`): `A2` slot 0 group 9 index 2/5/6 selector 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalRead {
    address: u8,
    index: GlobalIndex,
}

impl GlobalRead {
    /// Build a global read for a logical address and raw global index byte.
    ///
    /// # Errors
    ///
    /// Returns [`RequestError::InvalidAddress`] when `address` exceeds one byte,
    /// or [`RequestError::InvalidGlobalIndex`] unless `index` is `2`, `5` or `6`.
    pub fn new(address: u16, index: u8) -> Result<Self, RequestError> {
        Ok(Self {
            address: validate_address(address)?,
            index: GlobalIndex::from_wire_byte(index)?,
        })
    }

    /// Logical device address byte used on the wire.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Validated global index.
    #[must_use]
    pub const fn index(&self) -> GlobalIndex {
        self.index
    }

    /// Expected reply payload length (always 8 bytes).
    #[must_use]
    pub const fn expected_payload_len(&self) -> usize {
        GLOBAL_PAYLOAD_SIZE
    }

    /// Response-matching key `(address, slot, group, index, selector, echo)`.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
        [
            self.address,
            ALLOWED_SLOT,
            GLOBALS_GROUP,
            self.index.wire_byte(),
            0,
            0,
            0,
        ]
    }

    /// Build the wire [`Frame`].
    #[must_use]
    pub fn frame(&self) -> Frame {
        Frame {
            kind: QUERY_KIND,
            address: self.address,
            slot: ALLOWED_SLOT,
            group: GLOBALS_GROUP,
            index: self.index.wire_byte(),
            selector: 0,
            echo: [0, 0],
            payload: Vec::new(),
        }
    }

    /// Encode into zero-padded 64-byte HID reports.
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError`] if the frame cannot be encoded.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        self.frame().encode_reports()
    }
}

/// Block read: `A2` slot 0 group 3/4 allowed block selector `0x77`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRead {
    address: u8,
    group: BankGroup,
    block: u8,
}

impl BlockRead {
    /// Build a block read for a logical address, slot, group and block index.
    ///
    /// # Errors
    ///
    /// Returns [`RequestError::InvalidAddress`], [`RequestError::InvalidSlot`],
    /// [`RequestError::InvalidGroup`] or [`RequestError::InvalidBlock`] when
    /// the corresponding input is outside the verified allowlist.
    pub fn new(address: u16, slot: u8, group: u8, block: u8) -> Result<Self, RequestError> {
        let address = validate_address(address)?;
        validate_slot(slot)?;
        let group = BankGroup::from_wire_byte(group)?;
        if block >= group.block_count() {
            return Err(RequestError::InvalidBlock {
                group: group.wire_byte(),
                block,
            });
        }
        Ok(Self {
            address,
            group,
            block,
        })
    }

    /// Logical device address byte used on the wire.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Validated bank group.
    #[must_use]
    pub const fn group(&self) -> BankGroup {
        self.group
    }

    /// Validated block index.
    #[must_use]
    pub const fn block(&self) -> u8 {
        self.block
    }

    /// Expected reply payload length for the selected bank group.
    #[must_use]
    pub const fn expected_payload_len(&self) -> usize {
        self.group.block_size()
    }

    /// Response-matching key `(address, slot, group, index, selector, echo)`.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
        [
            self.address,
            ALLOWED_SLOT,
            self.group.wire_byte(),
            self.block,
            BLOCK_READ_SELECTOR,
            0,
            0,
        ]
    }

    /// Build the wire [`Frame`].
    #[must_use]
    pub fn frame(&self) -> Frame {
        Frame {
            kind: QUERY_KIND,
            address: self.address,
            slot: ALLOWED_SLOT,
            group: self.group.wire_byte(),
            index: self.block,
            selector: BLOCK_READ_SELECTOR,
            echo: [0, 0],
            payload: Vec::new(),
        }
    }

    /// Encode into zero-padded 64-byte HID reports.
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError`] if the frame cannot be encoded.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        self.frame().encode_reports()
    }
}

/// Single 8-byte record write: `A1` slot 0 group 4 block 0..=9 record 0..=0x24.
///
/// This is a low-level request builder; write gating, experiments, RMW and
/// readback belong to the safety/session layer. Byte values are not promoted
/// to verified hardware ranges here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordWrite {
    address: u8,
    block: u8,
    record: u8,
    payload: [u8; RECORD_SIZE],
}

impl RecordWrite {
    /// Build a single-record write request.
    ///
    /// # Errors
    ///
    /// Returns a typed [`RequestError`] when the address, slot, group, block,
    /// record or payload length is outside the verified allowlist.
    pub fn new(
        address: u16,
        slot: u8,
        group: u8,
        block: u8,
        record: u8,
        payload: &[u8],
    ) -> Result<Self, RequestError> {
        let address = validate_address(address)?;
        validate_slot(slot)?;
        validate_record_group(group)?;
        validate_record_block(block)?;
        if record > RECORD_INDEX_MAX {
            return Err(RequestError::InvalidRecord { record });
        }
        if payload.len() != RECORD_SIZE {
            return Err(RequestError::InvalidPayloadLength {
                expected: RECORD_SIZE,
                actual: payload.len(),
            });
        }
        let actual = payload.len();
        let Ok(payload) = <[u8; RECORD_SIZE]>::try_from(payload) else {
            return Err(RequestError::InvalidPayloadLength {
                expected: RECORD_SIZE,
                actual,
            });
        };
        Ok(Self {
            address,
            block,
            record,
            payload,
        })
    }

    /// Logical device address byte used on the wire.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Bank04 block index (`0..=9`).
    #[must_use]
    pub const fn block(&self) -> u8 {
        self.block
    }

    /// Record index (`0x00..=0x24`).
    #[must_use]
    pub const fn record(&self) -> u8 {
        self.record
    }

    /// Exact 8-byte record payload.
    #[must_use]
    pub const fn payload(&self) -> &[u8; RECORD_SIZE] {
        &self.payload
    }

    /// Response-matching key `(address, slot, group, index, selector, echo)`.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
        [
            self.address,
            ALLOWED_SLOT,
            BANK4_GROUP,
            self.block,
            self.record,
            0,
            0,
        ]
    }

    /// Build the wire [`Frame`].
    #[must_use]
    pub fn frame(&self) -> Frame {
        Frame {
            kind: WRITE_KIND,
            address: self.address,
            slot: ALLOWED_SLOT,
            group: BANK4_GROUP,
            index: self.block,
            selector: self.record,
            echo: [0, 0],
            payload: self.payload.to_vec(),
        }
    }

    /// Encode into zero-padded 64-byte HID reports.
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError`] if the frame cannot be encoded.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        self.frame().encode_reports()
    }

    /// Validate an ACK report against this request's response key.
    ///
    /// # Errors
    ///
    /// Returns a [`ProtocolError`] when the report is malformed, rejected
    /// (`0x52`) or does not acknowledge this request.
    pub fn validate_ack(&self, report: &[u8]) -> Result<crate::Ack, ProtocolError> {
        crate::validate_ack(report, self.response_key())
    }
}

/// Conservative routing-matrix (`r33`) write: `A1` group 4 record `0x21`.
///
/// Lane values are restricted to the runtime-observed conservative set
/// `{0x00, 0x64}`; speculative lane values and semantic lane claims are not
/// exposed by this API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingWrite {
    address: u8,
    block: u8,
    lanes: [u8; ROUTING_LANE_COUNT],
}

impl RoutingWrite {
    /// Build a conservative `r33` routing write.
    ///
    /// # Errors
    ///
    /// Returns a typed [`RequestError`] for an invalid address/slot/group/block,
    /// a lane payload that is not 8 bytes, or any lane outside `{0x00, 0x64}`.
    pub fn conservative(
        address: u16,
        slot: u8,
        group: u8,
        block: u8,
        lanes: &[u8],
    ) -> Result<Self, RequestError> {
        let address = validate_address(address)?;
        validate_slot(slot)?;
        validate_record_group(group)?;
        validate_record_block(block)?;
        if lanes.len() != ROUTING_LANE_COUNT {
            return Err(RequestError::InvalidPayloadLength {
                expected: ROUTING_LANE_COUNT,
                actual: lanes.len(),
            });
        }
        for (lane, value) in lanes.iter().enumerate() {
            if !matches!(*value, 0x00 | 0x64) {
                return Err(RequestError::InvalidRoutingLane {
                    lane,
                    value: *value,
                });
            }
        }
        let actual = lanes.len();
        let Ok(lanes) = <[u8; ROUTING_LANE_COUNT]>::try_from(lanes) else {
            return Err(RequestError::InvalidPayloadLength {
                expected: ROUTING_LANE_COUNT,
                actual,
            });
        };
        Ok(Self {
            address,
            block,
            lanes,
        })
    }

    /// Logical device address byte used on the wire.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Bank04 block index (`0..=9`).
    #[must_use]
    pub const fn block(&self) -> u8 {
        self.block
    }

    /// Record selector (always `0x21` / r33).
    #[must_use]
    pub const fn record(&self) -> u8 {
        ROUTING_RECORD
    }

    /// Exact 8 conservative lane bytes.
    #[must_use]
    pub const fn lanes(&self) -> &[u8; ROUTING_LANE_COUNT] {
        &self.lanes
    }

    /// Response-matching key `(address, slot, group, index, selector, echo)`.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
        [
            self.address,
            ALLOWED_SLOT,
            BANK4_GROUP,
            self.block,
            ROUTING_RECORD,
            0,
            0,
        ]
    }

    /// Build the wire [`Frame`].
    #[must_use]
    pub fn frame(&self) -> Frame {
        Frame {
            kind: WRITE_KIND,
            address: self.address,
            slot: ALLOWED_SLOT,
            group: BANK4_GROUP,
            index: self.block,
            selector: ROUTING_RECORD,
            echo: [0, 0],
            payload: self.lanes.to_vec(),
        }
    }

    /// Encode into zero-padded 64-byte HID reports.
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError`] if the frame cannot be encoded.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        self.frame().encode_reports()
    }

    /// Validate an ACK report against this request's response key.
    ///
    /// # Errors
    ///
    /// Returns a [`ProtocolError`] when the report is malformed, rejected
    /// (`0x52`) or does not acknowledge this request.
    pub fn validate_ack(&self, report: &[u8]) -> Result<crate::Ack, ProtocolError> {
        crate::validate_ack(report, self.response_key())
    }
}

/// Read-only request variants for session read response validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadRequest {
    Version(VersionRead),
    Global(GlobalRead),
    Block(BlockRead),
}

impl ReadRequest {
    /// Response-matching key `(address, slot, group, index, selector, echo)`.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
        match self {
            Self::Version(request) => request.response_key(),
            Self::Global(request) => request.response_key(),
            Self::Block(request) => request.response_key(),
        }
    }

    /// Expected reply payload length for this request.
    #[must_use]
    pub const fn expected_payload_len(&self) -> usize {
        match self {
            Self::Version(request) => request.expected_payload_len(),
            Self::Global(request) => request.expected_payload_len(),
            Self::Block(request) => request.expected_payload_len(),
        }
    }

    /// Build the wire [`Frame`].
    #[must_use]
    pub fn frame(&self) -> Frame {
        match self {
            Self::Version(request) => request.frame(),
            Self::Global(request) => request.frame(),
            Self::Block(request) => request.frame(),
        }
    }

    /// Encode into zero-padded 64-byte HID reports.
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError`] if the frame cannot be encoded.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        self.frame().encode_reports()
    }
}

impl From<VersionRead> for ReadRequest {
    fn from(value: VersionRead) -> Self {
        Self::Version(value)
    }
}

impl From<GlobalRead> for ReadRequest {
    fn from(value: GlobalRead) -> Self {
        Self::Global(value)
    }
}

impl From<BlockRead> for ReadRequest {
    fn from(value: BlockRead) -> Self {
        Self::Block(value)
    }
}

/// Any typed request on the verified operation surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    VersionRead(VersionRead),
    GlobalRead(GlobalRead),
    BlockRead(BlockRead),
    RecordWrite(RecordWrite),
    RoutingWrite(RoutingWrite),
}

impl Request {
    /// Response-matching key `(address, slot, group, index, selector, echo)`.
    #[must_use]
    pub const fn response_key(&self) -> [u8; 7] {
        match self {
            Self::VersionRead(request) => request.response_key(),
            Self::GlobalRead(request) => request.response_key(),
            Self::BlockRead(request) => request.response_key(),
            Self::RecordWrite(request) => request.response_key(),
            Self::RoutingWrite(request) => request.response_key(),
        }
    }

    /// Build the wire [`Frame`].
    #[must_use]
    pub fn frame(&self) -> Frame {
        match self {
            Self::VersionRead(request) => request.frame(),
            Self::GlobalRead(request) => request.frame(),
            Self::BlockRead(request) => request.frame(),
            Self::RecordWrite(request) => request.frame(),
            Self::RoutingWrite(request) => request.frame(),
        }
    }

    /// Encode into zero-padded 64-byte HID reports.
    ///
    /// # Errors
    ///
    /// Propagates [`ProtocolError`] if the frame cannot be encoded.
    pub fn encode_reports(&self) -> Result<Vec<[u8; HID_REPORT_SIZE]>, ProtocolError> {
        self.frame().encode_reports()
    }

    /// Whether this request is a write/control frame (`A1`).
    #[must_use]
    pub const fn is_write(&self) -> bool {
        matches!(self, Self::RecordWrite(_) | Self::RoutingWrite(_))
    }

    /// Validate an ACK report against this request's response key.
    ///
    /// Only successful (`0x51`) acknowledgements are accepted; an ACK is a
    /// transport/MCU acknowledgement and is not proof of DSP application,
    /// RAM readback, audio effect or EEPROM persistence.
    ///
    /// # Errors
    ///
    /// Returns a [`ProtocolError`] when the report is malformed, rejected
    /// (`0x52`) or does not acknowledge this request.
    pub fn validate_ack(&self, report: &[u8]) -> Result<crate::Ack, ProtocolError> {
        crate::validate_ack(report, self.response_key())
    }
}

impl From<VersionRead> for Request {
    fn from(value: VersionRead) -> Self {
        Self::VersionRead(value)
    }
}

impl From<GlobalRead> for Request {
    fn from(value: GlobalRead) -> Self {
        Self::GlobalRead(value)
    }
}

impl From<BlockRead> for Request {
    fn from(value: BlockRead) -> Self {
        Self::BlockRead(value)
    }
}

impl From<RecordWrite> for Request {
    fn from(value: RecordWrite) -> Self {
        Self::RecordWrite(value)
    }
}

impl From<RoutingWrite> for Request {
    fn from(value: RoutingWrite) -> Self {
        Self::RoutingWrite(value)
    }
}
