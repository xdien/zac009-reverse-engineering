//! Local immutable block/device snapshots with deterministic binary encoding.
//!
//! Snapshots carry raw block bytes plus identity/version metadata. They never
//! invent a device mode: `mode` is an explicit `Option<u8>` and session
//! captures always leave it as `None` because no verified mode mapping exists.
//! A portable JSON schema remains a later task; the binary encoding here is
//! deterministic, length-bounded and integrity-checked with SHA-256.

use std::fmt;

use zac009_protocol::{BankGroup, RECORD_INDEX_MAX, RECORD_SIZE};
use zac009_transport::DeviceIdentity;

use crate::sha256::{hex_encode, sha256};

/// Magic prefix for a single block snapshot encoding.
pub const BLOCK_SNAPSHOT_MAGIC: &[u8; 8] = b"ZACBLK01";
/// Magic prefix for a device snapshot encoding.
pub const DEVICE_SNAPSHOT_MAGIC: &[u8; 8] = b"ZACDEV01";
/// Snapshot binary format version.
pub const SNAPSHOT_FORMAT_VERSION: u8 = 1;
/// Upper bound on decoded metadata strings.
pub const MAX_SNAPSHOT_STRING_BYTES: usize = 1024;
/// Upper bound on block snapshots inside a device snapshot.
pub const MAX_DEVICE_SNAPSHOT_BLOCKS: usize = 64;
/// Size of the combined G0+G1+G2 global snapshot payload.
pub const SNAPSHOT_GLOBALS_SIZE: usize = 24;

/// Snapshot construction or decoding failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotError {
    /// Magic prefix does not match the expected snapshot kind.
    InvalidMagic,
    /// Snapshot format version is not supported.
    UnsupportedFormatVersion(u8),
    /// Encoded input ended before a required field.
    Truncated,
    /// Encoded input contains unread trailing bytes.
    TrailingBytes,
    /// Trailing SHA-256 integrity value does not match the body.
    ChecksumMismatch,
    /// A metadata string is not valid UTF-8.
    InvalidUtf8,
    /// An optional/presence tag was neither `0` nor `1`.
    InvalidTag(u8),
    /// A metadata string exceeds [`MAX_SNAPSHOT_STRING_BYTES`].
    StringTooLong,
    /// Too many blocks were supplied for one device snapshot.
    TooManyBlocks {
        /// Supplied block count.
        count: usize,
    },
    /// Bank group byte is not `0x03` or `0x04`.
    InvalidGroup {
        /// Rejected group byte.
        group: u8,
    },
    /// Block index is outside the group allowlist.
    InvalidBlock {
        /// Group byte.
        group: u8,
        /// Rejected block index.
        block: u8,
    },
    /// Block byte length does not match the group geometry.
    InvalidBlockSize {
        /// Expected byte length.
        expected: usize,
        /// Actual byte length.
        actual: usize,
    },
    /// Record index is outside the block geometry or `0x00..=0x24`.
    InvalidRecord {
        /// Rejected record index.
        record: u8,
    },
    /// A device snapshot contains a block with different identity/version
    /// metadata.
    InconsistentBlockMetadata {
        /// Offending block index.
        block: u8,
    },
    /// A device snapshot contains the same `(group, block)` twice.
    DuplicateBlock {
        /// Group byte.
        group: u8,
        /// Block index.
        block: u8,
    },
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => f.write_str("snapshot magic mismatch"),
            Self::UnsupportedFormatVersion(version) => {
                write!(f, "unsupported snapshot format version {version}")
            }
            Self::Truncated => f.write_str("snapshot data truncated"),
            Self::TrailingBytes => f.write_str("snapshot has trailing bytes"),
            Self::ChecksumMismatch => f.write_str("snapshot integrity checksum mismatch"),
            Self::InvalidUtf8 => f.write_str("snapshot metadata is not valid UTF-8"),
            Self::InvalidTag(tag) => write!(f, "invalid snapshot optional tag {tag}"),
            Self::StringTooLong => write!(
                f,
                "snapshot metadata string exceeds {MAX_SNAPSHOT_STRING_BYTES} bytes"
            ),
            Self::TooManyBlocks { count } => write!(
                f,
                "device snapshot has {count} blocks, limit is {MAX_DEVICE_SNAPSHOT_BLOCKS}"
            ),
            Self::InvalidGroup { group } => write!(f, "invalid snapshot bank group 0x{group:02X}"),
            Self::InvalidBlock { group, block } => {
                write!(f, "block {block} outside group 0x{group:02X} allowlist")
            }
            Self::InvalidBlockSize { expected, actual } => {
                write!(f, "snapshot block must be {expected} bytes, got {actual}")
            }
            Self::InvalidRecord { record } => {
                write!(f, "snapshot record 0x{record:02X} is out of range")
            }
            Self::InconsistentBlockMetadata { block } => write!(
                f,
                "device snapshot block {block} metadata does not match the snapshot header"
            ),
            Self::DuplicateBlock { group, block } => {
                write!(
                    f,
                    "device snapshot repeats group 0x{group:02X} block {block}"
                )
            }
        }
    }
}

impl std::error::Error for SnapshotError {}

fn validate_metadata_string(value: &str) -> Result<(), SnapshotError> {
    if value.len() > MAX_SNAPSHOT_STRING_BYTES {
        Err(SnapshotError::StringTooLong)
    } else {
        Ok(())
    }
}

fn validate_device_strings(device: &DeviceIdentity) -> Result<(), SnapshotError> {
    if let Some(serial) = &device.serial {
        validate_metadata_string(serial)?;
    }
    if let Some(firmware) = &device.firmware {
        validate_metadata_string(firmware)?;
    }
    Ok(())
}

struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.position)
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], SnapshotError> {
        let end = self
            .position
            .checked_add(length)
            .ok_or(SnapshotError::Truncated)?;
        if end > self.data.len() {
            return Err(SnapshotError::Truncated);
        }
        let slice = &self.data[self.position..end];
        self.position = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, SnapshotError> {
        Ok(self.take(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, SnapshotError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn read_bool_tag(&mut self) -> Result<bool, SnapshotError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(SnapshotError::InvalidTag(other)),
        }
    }

    fn read_string(&mut self) -> Result<String, SnapshotError> {
        let length = usize::from(self.read_u16()?);
        if length > MAX_SNAPSHOT_STRING_BYTES {
            return Err(SnapshotError::StringTooLong);
        }
        let bytes = self.take(length)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| SnapshotError::InvalidUtf8)
    }

    fn read_optional_string(&mut self) -> Result<Option<String>, SnapshotError> {
        if self.read_bool_tag()? {
            self.read_string().map(Some)
        } else {
            Ok(None)
        }
    }

    fn finish(self) -> Result<(), SnapshotError> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(SnapshotError::TrailingBytes)
        }
    }
}

fn push_string(out: &mut Vec<u8>, value: &str) -> Result<(), SnapshotError> {
    validate_metadata_string(value)?;
    let length = u16::try_from(value.len()).map_err(|_| SnapshotError::StringTooLong)?;
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

fn push_optional_string(out: &mut Vec<u8>, value: Option<&str>) -> Result<(), SnapshotError> {
    if let Some(text) = value {
        out.push(1);
        push_string(out, text)
    } else {
        out.push(0);
        Ok(())
    }
}

fn push_device_identity(out: &mut Vec<u8>, device: &DeviceIdentity) -> Result<(), SnapshotError> {
    validate_device_strings(device)?;
    for value in [device.vendor_id, device.product_id] {
        match value {
            Some(raw) => {
                out.push(1);
                out.extend_from_slice(&raw.to_le_bytes());
            }
            None => out.push(0),
        }
    }
    push_optional_string(out, device.serial.as_deref())?;
    push_optional_string(out, device.firmware.as_deref())
}

fn read_optional_u16(reader: &mut Reader<'_>) -> Result<Option<u16>, SnapshotError> {
    if reader.read_bool_tag()? {
        Ok(Some(reader.read_u16()?))
    } else {
        Ok(None)
    }
}

fn read_device_identity(reader: &mut Reader<'_>) -> Result<DeviceIdentity, SnapshotError> {
    let vendor_id = read_optional_u16(reader)?;
    let product_id = read_optional_u16(reader)?;
    let serial = reader.read_optional_string()?;
    let firmware = reader.read_optional_string()?;
    Ok(DeviceIdentity {
        vendor_id,
        product_id,
        serial,
        firmware,
    })
}

fn push_optional_mode(out: &mut Vec<u8>, mode: Option<u8>) {
    match mode {
        Some(value) => {
            out.push(1);
            out.push(value);
        }
        None => out.push(0),
    }
}

fn read_optional_mode(reader: &mut Reader<'_>) -> Result<Option<u8>, SnapshotError> {
    if reader.read_bool_tag()? {
        Ok(Some(reader.read_u8()?))
    } else {
        Ok(None)
    }
}

/// Immutable snapshot of one raw bank block plus identity/version metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSnapshot {
    address: u8,
    device: DeviceIdentity,
    firmware_version: String,
    group: BankGroup,
    block: u8,
    bytes: Vec<u8>,
    mode: Option<u8>,
    sha256: [u8; 32],
}

impl BlockSnapshot {
    /// Construct a validated block snapshot.
    ///
    /// `mode` is stored verbatim as `Option<u8>`; `None` means unknown and is
    /// never guessed from block or global bytes.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError`] for an invalid block index/size or oversized
    /// metadata strings.
    pub fn new(
        address: u8,
        device: DeviceIdentity,
        firmware_version: impl Into<String>,
        group: BankGroup,
        block: u8,
        bytes: impl Into<Vec<u8>>,
        mode: Option<u8>,
    ) -> Result<Self, SnapshotError> {
        let firmware_version = firmware_version.into();
        validate_metadata_string(&firmware_version)?;
        validate_device_strings(&device)?;
        if block >= group.block_count() {
            return Err(SnapshotError::InvalidBlock {
                group: group.wire_byte(),
                block,
            });
        }
        let bytes = bytes.into();
        let expected = group.block_size();
        if bytes.len() != expected {
            return Err(SnapshotError::InvalidBlockSize {
                expected,
                actual: bytes.len(),
            });
        }
        let sha256 = sha256(&bytes);
        Ok(Self {
            address,
            device,
            firmware_version,
            group,
            block,
            bytes,
            mode,
            sha256,
        })
    }

    /// Logical device address byte.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Device identity metadata.
    #[must_use]
    pub const fn device(&self) -> &DeviceIdentity {
        &self.device
    }

    /// Verified firmware version string metadata.
    #[must_use]
    pub fn firmware_version(&self) -> &str {
        &self.firmware_version
    }

    /// Bank group (`Bank3` diagnostic or `Bank4` live).
    #[must_use]
    pub const fn group(&self) -> BankGroup {
        self.group
    }

    /// Block index inside the group.
    #[must_use]
    pub const fn block(&self) -> u8 {
        self.block
    }

    /// Raw block bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Explicit mode metadata; `None` means unknown (never invented).
    #[must_use]
    pub const fn mode(&self) -> Option<u8> {
        self.mode
    }

    /// SHA-256 of the raw block bytes.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// Lowercase hexadecimal SHA-256 of the raw block bytes.
    #[must_use]
    pub fn sha256_hex(&self) -> String {
        hex_encode(&self.sha256)
    }

    /// Extract one 8-byte record from this snapshot.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError::InvalidRecord`] when the record is outside
    /// `0x00..=0x24` or outside this block's byte geometry.
    pub fn record(&self, record: u8) -> Result<[u8; RECORD_SIZE], SnapshotError> {
        if record > RECORD_INDEX_MAX {
            return Err(SnapshotError::InvalidRecord { record });
        }
        let start = usize::from(record) * RECORD_SIZE;
        let end = start + RECORD_SIZE;
        if end > self.bytes.len() {
            return Err(SnapshotError::InvalidRecord { record });
        }
        let mut out = [0_u8; RECORD_SIZE];
        out.copy_from_slice(&self.bytes[start..end]);
        Ok(out)
    }

    fn encode_body(&self) -> Result<Vec<u8>, SnapshotError> {
        let mut out = Vec::new();
        out.extend_from_slice(BLOCK_SNAPSHOT_MAGIC);
        out.push(SNAPSHOT_FORMAT_VERSION);
        out.push(self.address);
        out.push(self.group.wire_byte());
        out.push(self.block);
        push_optional_mode(&mut out, self.mode);
        push_string(&mut out, &self.firmware_version)?;
        push_device_identity(&mut out, &self.device)?;
        let length =
            u16::try_from(self.bytes.len()).map_err(|_| SnapshotError::InvalidBlockSize {
                expected: self.group.block_size(),
                actual: self.bytes.len(),
            })?;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&self.bytes);
        Ok(out)
    }

    /// Deterministically encode the snapshot with a SHA-256 trailer.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError`] if metadata cannot be represented.
    pub fn encode(&self) -> Result<Vec<u8>, SnapshotError> {
        let mut body = self.encode_body()?;
        let checksum = sha256(&body);
        body.extend_from_slice(&checksum);
        Ok(body)
    }

    /// Decode and integrity-check a deterministic block snapshot encoding.
    ///
    /// # Errors
    ///
    /// Returns a typed [`SnapshotError`] for bad magic/version/checksum,
    /// truncated/trailing data, invalid geometry or invalid metadata.
    pub fn decode(data: &[u8]) -> Result<Self, SnapshotError> {
        let (body, expected_checksum) = split_checksum(data)?;
        let mut reader = Reader::new(body);
        if reader.take(BLOCK_SNAPSHOT_MAGIC.len())? != BLOCK_SNAPSHOT_MAGIC {
            return Err(SnapshotError::InvalidMagic);
        }
        let version = reader.read_u8()?;
        if version != SNAPSHOT_FORMAT_VERSION {
            return Err(SnapshotError::UnsupportedFormatVersion(version));
        }
        let address = reader.read_u8()?;
        let group_byte = reader.read_u8()?;
        let group = BankGroup::from_wire_byte(group_byte)
            .map_err(|_| SnapshotError::InvalidGroup { group: group_byte })?;
        let block = reader.read_u8()?;
        let mode = read_optional_mode(&mut reader)?;
        let firmware_version = reader.read_string()?;
        let device = read_device_identity(&mut reader)?;
        let byte_length = usize::from(reader.read_u16()?);
        let bytes = reader.take(byte_length)?.to_vec();
        reader.finish()?;
        let snapshot = Self::new(address, device, firmware_version, group, block, bytes, mode)?;
        let checksum = sha256(&snapshot.encode_body()?);
        if checksum.as_slice() != expected_checksum {
            return Err(SnapshotError::ChecksumMismatch);
        }
        Ok(snapshot)
    }
}

fn split_checksum(data: &[u8]) -> Result<(&[u8], &[u8]), SnapshotError> {
    if data.len() < 32 {
        return Err(SnapshotError::Truncated);
    }
    let split = data.len() - 32;
    let (body, checksum) = data.split_at(split);
    let expected = sha256(body);
    if checksum != expected {
        return Err(SnapshotError::ChecksumMismatch);
    }
    Ok((body, checksum))
}

/// Immutable local snapshot of device metadata, optional raw globals and
/// any captured block snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSnapshot {
    address: u8,
    device: DeviceIdentity,
    firmware_version: String,
    mode: Option<u8>,
    globals: Option<[u8; SNAPSHOT_GLOBALS_SIZE]>,
    blocks: Vec<BlockSnapshot>,
    sha256: [u8; 32],
}

impl DeviceSnapshot {
    /// Construct a validated device snapshot.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError`] when metadata strings are oversized, too many
    /// blocks are supplied, blocks are duplicated or a block's metadata does
    /// not match the snapshot header.
    pub fn new(
        address: u8,
        device: DeviceIdentity,
        firmware_version: impl Into<String>,
        mode: Option<u8>,
        globals: Option<[u8; SNAPSHOT_GLOBALS_SIZE]>,
        blocks: Vec<BlockSnapshot>,
    ) -> Result<Self, SnapshotError> {
        let firmware_version = firmware_version.into();
        validate_metadata_string(&firmware_version)?;
        validate_device_strings(&device)?;
        if blocks.len() > MAX_DEVICE_SNAPSHOT_BLOCKS {
            return Err(SnapshotError::TooManyBlocks {
                count: blocks.len(),
            });
        }
        for (index, block) in blocks.iter().enumerate() {
            if block.address() != address
                || block.device() != &device
                || block.firmware_version() != firmware_version
            {
                return Err(SnapshotError::InconsistentBlockMetadata {
                    block: block.block(),
                });
            }
            if blocks[..index]
                .iter()
                .any(|earlier| earlier.group() == block.group() && earlier.block() == block.block())
            {
                return Err(SnapshotError::DuplicateBlock {
                    group: block.group().wire_byte(),
                    block: block.block(),
                });
            }
        }
        let mut snapshot = Self {
            address,
            device,
            firmware_version,
            mode,
            globals,
            blocks,
            sha256: [0_u8; 32],
        };
        let body = snapshot.encode_body()?;
        snapshot.sha256 = sha256(&body);
        Ok(snapshot)
    }

    /// Logical device address byte.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Device identity metadata.
    #[must_use]
    pub const fn device(&self) -> &DeviceIdentity {
        &self.device
    }

    /// Verified firmware version string metadata.
    #[must_use]
    pub fn firmware_version(&self) -> &str {
        &self.firmware_version
    }

    /// Explicit mode metadata; `None` means unknown (never invented).
    #[must_use]
    pub const fn mode(&self) -> Option<u8> {
        self.mode
    }

    /// Raw combined G0+G1+G2 bytes when captured.
    #[must_use]
    pub const fn globals(&self) -> Option<&[u8; SNAPSHOT_GLOBALS_SIZE]> {
        self.globals.as_ref()
    }

    /// Captured blocks in deterministic insertion order.
    #[must_use]
    pub fn blocks(&self) -> &[BlockSnapshot] {
        &self.blocks
    }

    /// Find a captured Bank04 block by index.
    #[must_use]
    pub fn bank4_block(&self, block: u8) -> Option<&BlockSnapshot> {
        self.blocks
            .iter()
            .find(|candidate| candidate.group() == BankGroup::Bank4 && candidate.block() == block)
    }

    /// SHA-256 of the deterministic snapshot body.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// Lowercase hexadecimal SHA-256 of the snapshot body.
    #[must_use]
    pub fn sha256_hex(&self) -> String {
        hex_encode(&self.sha256)
    }

    fn encode_body(&self) -> Result<Vec<u8>, SnapshotError> {
        let mut out = Vec::new();
        out.extend_from_slice(DEVICE_SNAPSHOT_MAGIC);
        out.push(SNAPSHOT_FORMAT_VERSION);
        out.push(self.address);
        push_optional_mode(&mut out, self.mode);
        push_string(&mut out, &self.firmware_version)?;
        push_device_identity(&mut out, &self.device)?;
        match &self.globals {
            Some(globals) => {
                out.push(1);
                out.extend_from_slice(globals);
            }
            None => out.push(0),
        }
        let block_count =
            u16::try_from(self.blocks.len()).map_err(|_| SnapshotError::TooManyBlocks {
                count: self.blocks.len(),
            })?;
        out.extend_from_slice(&block_count.to_le_bytes());
        for block in &self.blocks {
            let encoded = block.encode()?;
            let length = u16::try_from(encoded.len()).map_err(|_| SnapshotError::Truncated)?;
            out.extend_from_slice(&length.to_le_bytes());
            out.extend_from_slice(&encoded);
        }
        Ok(out)
    }

    /// Deterministically encode the device snapshot with a SHA-256 trailer.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError`] if metadata cannot be represented.
    pub fn encode(&self) -> Result<Vec<u8>, SnapshotError> {
        let mut body = self.encode_body()?;
        let checksum = sha256(&body);
        body.extend_from_slice(&checksum);
        Ok(body)
    }

    /// Decode and integrity-check a deterministic device snapshot encoding.
    ///
    /// # Errors
    ///
    /// Returns a typed [`SnapshotError`] for bad magic/version/checksum,
    /// truncated/trailing data or invalid metadata/blocks.
    pub fn decode(data: &[u8]) -> Result<Self, SnapshotError> {
        let (body, expected_checksum) = split_checksum(data)?;
        let mut reader = Reader::new(body);
        if reader.take(DEVICE_SNAPSHOT_MAGIC.len())? != DEVICE_SNAPSHOT_MAGIC {
            return Err(SnapshotError::InvalidMagic);
        }
        let version = reader.read_u8()?;
        if version != SNAPSHOT_FORMAT_VERSION {
            return Err(SnapshotError::UnsupportedFormatVersion(version));
        }
        let address = reader.read_u8()?;
        let mode = read_optional_mode(&mut reader)?;
        let firmware_version = reader.read_string()?;
        let device = read_device_identity(&mut reader)?;
        let globals = if reader.read_bool_tag()? {
            let bytes = reader.take(SNAPSHOT_GLOBALS_SIZE)?;
            let mut globals = [0_u8; SNAPSHOT_GLOBALS_SIZE];
            globals.copy_from_slice(bytes);
            Some(globals)
        } else {
            None
        };
        let block_count = usize::from(reader.read_u16()?);
        if block_count > MAX_DEVICE_SNAPSHOT_BLOCKS {
            return Err(SnapshotError::TooManyBlocks { count: block_count });
        }
        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            let length = usize::from(reader.read_u16()?);
            let encoded = reader.take(length)?;
            blocks.push(BlockSnapshot::decode(encoded)?);
        }
        reader.finish()?;
        let snapshot = Self::new(address, device, firmware_version, mode, globals, blocks)?;
        let checksum = sha256(&snapshot.encode_body()?);
        if checksum.as_slice() != expected_checksum {
            return Err(SnapshotError::ChecksumMismatch);
        }
        Ok(snapshot)
    }
}
