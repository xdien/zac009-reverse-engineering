//! Pure byte-buffer WAV (RIFF/WAVE) parser for offline measurement import.
//!
//! No filesystem, device or networking access is performed: callers supply
//! the bytes. Supported formats are integer PCM 16/24/32-bit and 32-bit IEEE
//! float, mono or multichannel (up to [`MAX_WAV_CHANNELS`] channels). Samples
//! are returned interleaved (frame-major, channel-minor). Integer PCM is
//! normalized by `2^(bits-1)` to `[-1, 1)`; float samples are preserved as-is
//! (never clamped) and must be finite. Compressed/unsupported formats return
//! explicit errors. Imported levels are raw/uncalibrated, never SPL.

use std::fmt;

/// Maximum WAV byte length accepted (16 MiB).
pub const MAX_WAV_BYTES: usize = 16 * 1024 * 1024;
/// Maximum channels accepted.
pub const MAX_WAV_CHANNELS: u16 = 64;
/// Maximum decoded frames accepted.
pub const MAX_WAV_FRAMES: usize = 8_000_000;

/// Supported WAV sample encodings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavEncoding {
    /// Integer PCM (16/24/32-bit little-endian signed).
    PcmInteger,
    /// 32-bit IEEE floating-point (`format_tag = 3`, `bits = 32`).
    IeeeFloat32,
}

/// Non-fatal import warnings (no clamping occurs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavWarning {
    /// Float WAV samples with `|sample| > 1.0` were preserved unchanged.
    FloatSamplesOutsideUnitRange {
        /// Number of samples outside `[-1, 1]`.
        count: usize,
    },
    /// Unknown RIFF chunks were skipped.
    UnknownChunksSkipped {
        /// Number of unknown chunks skipped.
        count: usize,
    },
}

/// Typed WAV import validation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavError {
    /// Input exceeds [`MAX_WAV_BYTES`].
    InputTooLarge {
        /// Actual byte length.
        size: usize,
        /// Maximum accepted byte length.
        max: usize,
    },
    /// File is too short at the given offset.
    Truncated {
        /// Byte offset where more data was needed.
        offset: usize,
        /// Required byte count.
        needed: usize,
        /// Available byte count.
        available: usize,
    },
    /// Missing `RIFF`/`WAVE` header markers.
    InvalidRiffHeader,
    /// Declared RIFF size does not describe the exact byte length.
    InvalidRiffSize {
        /// Declared RIFF payload size (`file_len - 8`).
        declared: u32,
        /// Actual byte length.
        actual: usize,
    },
    /// A chunk lists a length extending beyond the file.
    ChunkTruncated {
        /// Four-character chunk tag (lossy ASCII rendering).
        chunk: String,
        /// Data offset of the chunk payload.
        offset: usize,
        /// Declared payload size.
        size: usize,
        /// Remaining bytes from `offset` to EOF.
        remaining: usize,
    },
    /// Required `fmt ` or `data` chunk is absent.
    MissingChunk {
        /// Missing chunk name.
        chunk: &'static str,
    },
    /// Duplicate `fmt ` or `data` chunk.
    DuplicateChunk {
        /// Duplicated chunk name.
        chunk: &'static str,
    },
    /// `fmt ` chunk shorter than 16 bytes.
    InvalidFmtSize {
        /// Declared `fmt ` chunk size.
        size: usize,
    },
    /// WAV format tag is compressed or otherwise unsupported.
    UnsupportedFormat {
        /// WAV format tag.
        format_tag: u16,
    },
    /// Bit depth is unsupported for the format tag.
    UnsupportedBitDepth {
        /// WAV format tag.
        format_tag: u16,
        /// Bits per sample.
        bits_per_sample: u16,
    },
    /// Channel count is zero or above [`MAX_WAV_CHANNELS`].
    InvalidChannelCount {
        /// Declared channel count.
        channels: u16,
    },
    /// Sample rate is zero.
    InvalidSampleRate {
        /// Declared sample rate.
        sample_rate: u32,
    },
    /// `block_align` does not equal `channels * bytes_per_sample`.
    InvalidBlockAlign {
        /// Declared block align.
        block_align: u16,
        /// Expected value.
        expected: usize,
    },
    /// `byte_rate` does not equal `sample_rate * block_align`.
    InvalidByteRate {
        /// Declared byte rate.
        byte_rate: u32,
        /// Expected value.
        expected: u64,
    },
    /// Data chunk byte length is not a multiple of `block_align`.
    InvalidDataLength {
        /// Declared data byte length.
        data_len: usize,
        /// Block align in bytes.
        block_align: u16,
    },
    /// Data chunk contains zero frames.
    EmptyData,
    /// Frame count exceeds [`MAX_WAV_FRAMES`].
    TooManyFrames {
        /// Declared/derived frame count.
        frames: usize,
        /// Maximum accepted frame count.
        max: usize,
    },
    /// A float sample was NaN or infinite.
    NonFiniteSample {
        /// Interleaved sample index (0-based).
        sample_index: usize,
    },
}

impl fmt::Display for WavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge { size, max } => {
                write!(f, "WAV input {size} bytes exceeds limit {max}")
            }
            Self::Truncated {
                offset,
                needed,
                available,
            } => write!(
                f,
                "truncated WAV at offset {offset}: need {needed} bytes, {available} available"
            ),
            Self::InvalidRiffHeader => write!(f, "not a RIFF/WAVE file"),
            Self::InvalidRiffSize { declared, actual } => write!(
                f,
                "RIFF size {declared} does not match file length {actual} (expected {} bytes)",
                u64::from(*declared) + 8
            ),
            Self::ChunkTruncated {
                chunk,
                offset,
                size,
                remaining,
            } => write!(
                f,
                "WAV chunk {chunk} at {offset} declares {size} bytes, only {remaining} remain"
            ),
            Self::MissingChunk { chunk } => write!(f, "missing WAV {chunk} chunk"),
            Self::DuplicateChunk { chunk } => write!(f, "duplicate WAV {chunk} chunk"),
            Self::InvalidFmtSize { size } => {
                write!(f, "fmt chunk too short: {size} bytes, need at least 16")
            }
            Self::UnsupportedFormat { format_tag } => {
                write!(
                    f,
                    "unsupported WAV format tag {format_tag} (compressed/unknown)"
                )
            }
            Self::UnsupportedBitDepth {
                format_tag,
                bits_per_sample,
            } => write!(
                f,
                "unsupported WAV bit depth {bits_per_sample} for format tag {format_tag}"
            ),
            Self::InvalidChannelCount { channels } => {
                write!(f, "invalid WAV channel count {channels}")
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "invalid WAV sample rate {sample_rate}")
            }
            Self::InvalidBlockAlign {
                block_align,
                expected,
            } => write!(
                f,
                "invalid WAV block align {block_align}, expected {expected}"
            ),
            Self::InvalidByteRate {
                byte_rate,
                expected,
            } => write!(f, "invalid WAV byte rate {byte_rate}, expected {expected}"),
            Self::InvalidDataLength {
                data_len,
                block_align,
            } => write!(
                f,
                "WAV data length {data_len} is not a multiple of block align {block_align}"
            ),
            Self::EmptyData => write!(f, "WAV data chunk contains no frames"),
            Self::TooManyFrames { frames, max } => {
                write!(f, "WAV frame count {frames} exceeds limit {max}")
            }
            Self::NonFiniteSample { sample_index } => {
                write!(f, "WAV float sample {sample_index} is NaN or infinite")
            }
        }
    }
}

impl std::error::Error for WavError {}

/// Decoded WAV measurement block.
#[derive(Debug, Clone, PartialEq)]
pub struct WavFile {
    /// Sample encoding.
    pub encoding: WavEncoding,
    /// Sample rate in Hz.
    pub sample_rate_hz: u32,
    /// Channel count (1 = mono, 2 = stereo, ...).
    pub channels: u16,
    /// Bits per sample (16/24/32 PCM or 32 float).
    pub bits_per_sample: u16,
    /// Number of sample frames (including all channels).
    pub frames: usize,
    /// Interleaved samples: frame-major, channel-minor.
    ///
    /// Integer PCM is normalized to `[-1, 1)`; float samples are preserved
    /// unchanged (never clamped).
    pub samples: Vec<f64>,
    /// Non-fatal warnings.
    pub warnings: Vec<WavWarning>,
    /// Always `false`: samples are raw/normalized PCM or float sample units,
    /// never a calibrated SPL measurement.
    pub calibrated_spl: bool,
}

impl WavFile {
    /// Number of sample frames.
    #[must_use]
    pub const fn frame_count(&self) -> usize {
        self.frames
    }

    /// Extract one channel (0-based) as a contiguous sample vector.
    ///
    /// Returns `None` if `channel >= self.channels`.
    #[must_use]
    pub fn channel(&self, channel: usize) -> Option<Vec<f64>> {
        if channel >= usize::from(self.channels) {
            return None;
        }
        let stride = usize::from(self.channels);
        Some(
            self.samples
                .iter()
                .skip(channel)
                .step_by(stride)
                .copied()
                .collect(),
        )
    }

    /// Maximum absolute sample value (`0.0` for empty data).
    #[must_use]
    pub fn peak_abs(&self) -> f64 {
        self.samples
            .iter()
            .map(|value| value.abs())
            .fold(0.0, f64::max)
    }
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

struct FmtSpec {
    encoding: WavEncoding,
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    block_align: u16,
}

fn parse_fmt_chunk(data: &[u8]) -> Result<FmtSpec, WavError> {
    if data.len() < 16 {
        return Err(WavError::InvalidFmtSize { size: data.len() });
    }
    let format_tag = read_u16_le(data, 0).ok_or(WavError::InvalidFmtSize { size: data.len() })?;
    let channels = read_u16_le(data, 2).ok_or(WavError::InvalidFmtSize { size: data.len() })?;
    let sample_rate = read_u32_le(data, 4).ok_or(WavError::InvalidFmtSize { size: data.len() })?;
    let byte_rate = read_u32_le(data, 8).ok_or(WavError::InvalidFmtSize { size: data.len() })?;
    let block_align = read_u16_le(data, 12).ok_or(WavError::InvalidFmtSize { size: data.len() })?;
    let bits_per_sample =
        read_u16_le(data, 14).ok_or(WavError::InvalidFmtSize { size: data.len() })?;

    if channels == 0 || channels > MAX_WAV_CHANNELS {
        return Err(WavError::InvalidChannelCount { channels });
    }
    if sample_rate == 0 {
        return Err(WavError::InvalidSampleRate { sample_rate });
    }
    let encoding = match format_tag {
        1 => WavEncoding::PcmInteger,
        3 => WavEncoding::IeeeFloat32,
        other => return Err(WavError::UnsupportedFormat { format_tag: other }),
    };
    let supported_depth = match encoding {
        WavEncoding::PcmInteger => matches!(bits_per_sample, 16 | 24 | 32),
        WavEncoding::IeeeFloat32 => bits_per_sample == 32,
    };
    if !supported_depth {
        return Err(WavError::UnsupportedBitDepth {
            format_tag,
            bits_per_sample,
        });
    }
    let bytes_per_sample = usize::from(bits_per_sample / 8);
    let expected_block_align = usize::from(channels) * bytes_per_sample;
    if usize::from(block_align) != expected_block_align {
        return Err(WavError::InvalidBlockAlign {
            block_align,
            expected: expected_block_align,
        });
    }
    let expected_byte_rate = u64::from(sample_rate) * u64::from(block_align);
    if u64::from(byte_rate) != expected_byte_rate {
        return Err(WavError::InvalidByteRate {
            byte_rate,
            expected: expected_byte_rate,
        });
    }
    Ok(FmtSpec {
        encoding,
        channels,
        sample_rate,
        bits_per_sample,
        block_align,
    })
}

fn chunk_name(id: &[u8]) -> String {
    id.iter()
        .map(|byte| {
            if byte.is_ascii_graphic() {
                char::from(*byte)
            } else {
                '?'
            }
        })
        .collect()
}

fn decode_pcm_sample(
    bytes: &[u8],
    bits_per_sample: u16,
    sample_index: usize,
) -> Result<f64, WavError> {
    let bytes_per_sample = usize::from(bits_per_sample / 8);
    let start = sample_index
        .checked_mul(bytes_per_sample)
        .ok_or(WavError::NonFiniteSample { sample_index })?;
    let slice = bytes
        .get(start..start + bytes_per_sample)
        .ok_or(WavError::Truncated {
            offset: start,
            needed: bytes_per_sample,
            available: bytes.len().saturating_sub(start),
        })?;
    match bits_per_sample {
        16 => {
            let array: [u8; 2] = slice.try_into().map_err(|_| WavError::Truncated {
                offset: start,
                needed: 2,
                available: slice.len(),
            })?;
            Ok(f64::from(i16::from_le_bytes(array)) / 32_768.0)
        }
        24 => {
            let array: [u8; 3] = slice.try_into().map_err(|_| WavError::Truncated {
                offset: start,
                needed: 3,
                available: slice.len(),
            })?;
            let sign = if array[2] & 0x80 != 0 { 0xFF } else { 0x00 };
            let raw = i32::from_le_bytes([array[0], array[1], array[2], sign]);
            Ok(f64::from(raw) / 8_388_608.0)
        }
        32 => {
            let array: [u8; 4] = slice.try_into().map_err(|_| WavError::Truncated {
                offset: start,
                needed: 4,
                available: slice.len(),
            })?;
            Ok(f64::from(i32::from_le_bytes(array)) / 2_147_483_648.0)
        }
        _ => Err(WavError::UnsupportedBitDepth {
            format_tag: 1,
            bits_per_sample,
        }),
    }
}

/// Parse a WAV byte buffer into normalized/deinterleaved-ready samples.
///
/// Validation covers RIFF/WAVE markers, exact RIFF size, chunk bounds and
/// word-aligned padding, `fmt ` consistency (format tag, bit depth, channels,
/// block align, byte rate), data alignment, frame limits and finite float
/// samples. Unsupported/compressed formats and malformed/truncated input
/// return typed [`WavError`] values; no panics or silent clamping occur.
pub fn parse_wav(bytes: &[u8]) -> Result<WavFile, WavError> {
    if bytes.len() > MAX_WAV_BYTES {
        return Err(WavError::InputTooLarge {
            size: bytes.len(),
            max: MAX_WAV_BYTES,
        });
    }
    if bytes.len() < 12 {
        return Err(WavError::Truncated {
            offset: 0,
            needed: 12,
            available: bytes.len(),
        });
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(WavError::InvalidRiffHeader);
    }
    let declared = read_u32_le(bytes, 4).ok_or(WavError::Truncated {
        offset: 4,
        needed: 4,
        available: bytes.len().saturating_sub(4),
    })?;
    let declared_total = u64::from(declared) + 8;
    if declared < 4 || declared_total != bytes.len() as u64 {
        return Err(WavError::InvalidRiffSize {
            declared,
            actual: bytes.len(),
        });
    }

    let mut fmt: Option<FmtSpec> = None;
    let mut data_range: Option<(usize, usize)> = None;
    let mut unknown_chunks = 0usize;
    let mut offset = 12usize;
    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        if remaining < 8 {
            return Err(WavError::Truncated {
                offset,
                needed: 8,
                available: remaining,
            });
        }
        let id = &bytes[offset..offset + 4];
        let size_u32 = read_u32_le(bytes, offset + 4).ok_or(WavError::Truncated {
            offset: offset + 4,
            needed: 4,
            available: bytes.len().saturating_sub(offset + 4),
        })?;
        let size = size_u32 as usize;
        let data_start = offset + 8;
        let data_end = data_start
            .checked_add(size)
            .ok_or(WavError::ChunkTruncated {
                chunk: chunk_name(id),
                offset: data_start,
                size,
                remaining: bytes.len().saturating_sub(data_start),
            })?;
        if data_end > bytes.len() {
            return Err(WavError::ChunkTruncated {
                chunk: chunk_name(id),
                offset: data_start,
                size,
                remaining: bytes.len().saturating_sub(data_start),
            });
        }
        let payload = &bytes[data_start..data_end];
        if id == b"fmt " {
            if fmt.is_some() {
                return Err(WavError::DuplicateChunk { chunk: "fmt " });
            }
            fmt = Some(parse_fmt_chunk(payload)?);
        } else if id == b"data" {
            if data_range.is_some() {
                return Err(WavError::DuplicateChunk { chunk: "data" });
            }
            data_range = Some((data_start, size));
        } else {
            unknown_chunks += 1;
        }
        let pad = size & 1;
        let next = data_end.checked_add(pad).ok_or(WavError::ChunkTruncated {
            chunk: chunk_name(id),
            offset: data_start,
            size,
            remaining: bytes.len().saturating_sub(data_start),
        })?;
        if next > bytes.len() {
            return Err(WavError::Truncated {
                offset: data_end,
                needed: pad,
                available: bytes.len().saturating_sub(data_end),
            });
        }
        offset = next;
    }

    let fmt = fmt.ok_or(WavError::MissingChunk { chunk: "fmt " })?;
    let (data_start, data_len) = data_range.ok_or(WavError::MissingChunk { chunk: "data" })?;
    if data_len % usize::from(fmt.block_align) != 0 {
        return Err(WavError::InvalidDataLength {
            data_len,
            block_align: fmt.block_align,
        });
    }
    let frames = data_len / usize::from(fmt.block_align);
    if frames == 0 {
        return Err(WavError::EmptyData);
    }
    if frames > MAX_WAV_FRAMES {
        return Err(WavError::TooManyFrames {
            frames,
            max: MAX_WAV_FRAMES,
        });
    }
    let total_samples =
        frames
            .checked_mul(usize::from(fmt.channels))
            .ok_or(WavError::TooManyFrames {
                frames,
                max: MAX_WAV_FRAMES,
            })?;
    let data = &bytes[data_start..data_start + data_len];
    let bytes_per_sample = usize::from(fmt.bits_per_sample / 8);
    let expected_bytes =
        total_samples
            .checked_mul(bytes_per_sample)
            .ok_or(WavError::InvalidDataLength {
                data_len,
                block_align: fmt.block_align,
            })?;
    if expected_bytes != data_len {
        return Err(WavError::InvalidDataLength {
            data_len,
            block_align: fmt.block_align,
        });
    }

    let mut samples = Vec::with_capacity(total_samples);
    let mut out_of_range_float = 0usize;
    for sample_index in 0..total_samples {
        let value = match fmt.encoding {
            WavEncoding::PcmInteger => decode_pcm_sample(data, fmt.bits_per_sample, sample_index)?,
            WavEncoding::IeeeFloat32 => {
                let start = sample_index * 4;
                let slice = data.get(start..start + 4).ok_or(WavError::Truncated {
                    offset: start,
                    needed: 4,
                    available: data.len().saturating_sub(start),
                })?;
                let array: [u8; 4] = slice.try_into().map_err(|_| WavError::Truncated {
                    offset: start,
                    needed: 4,
                    available: slice.len(),
                })?;
                let value = f64::from(f32::from_le_bytes(array));
                if !value.is_finite() {
                    return Err(WavError::NonFiniteSample { sample_index });
                }
                if value.abs() > 1.0 {
                    out_of_range_float += 1;
                }
                value
            }
        };
        samples.push(value);
    }

    let mut warnings = Vec::new();
    if out_of_range_float > 0 {
        warnings.push(WavWarning::FloatSamplesOutsideUnitRange {
            count: out_of_range_float,
        });
    }
    if unknown_chunks > 0 {
        warnings.push(WavWarning::UnknownChunksSkipped {
            count: unknown_chunks,
        });
    }
    Ok(WavFile {
        encoding: fmt.encoding,
        sample_rate_hz: fmt.sample_rate,
        channels: fmt.channels,
        bits_per_sample: fmt.bits_per_sample,
        frames,
        samples,
        warnings,
        calibrated_spl: false,
    })
}
