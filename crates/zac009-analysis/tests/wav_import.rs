#![allow(
    clippy::assert_is_empty,
    clippy::cast_lossless,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::excessive_precision,
    clippy::float_cmp,
    clippy::needless_pass_by_value,
    clippy::too_many_lines,
    clippy::trivially_copy_pass_by_ref
)]

use zac009_analysis::{
    MAX_WAV_BYTES, MAX_WAV_CHANNELS, MAX_WAV_FRAMES, WavEncoding, WavError, WavWarning, parse_wav,
};

fn make_chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn assemble_riff(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    for chunk in chunks {
        body.extend_from_slice(chunk);
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn fmt_payload(
    format_tag: u16,
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    byte_rate: u32,
    block_align: u16,
) -> Vec<u8> {
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&format_tag.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&sample_rate.to_le_bytes());
    fmt.extend_from_slice(&byte_rate.to_le_bytes());
    fmt.extend_from_slice(&block_align.to_le_bytes());
    fmt.extend_from_slice(&bits_per_sample.to_le_bytes());
    fmt
}

fn valid_fmt(channels: u16, sample_rate: u32, bits: u16, format_tag: u16) -> Vec<u8> {
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    fmt_payload(
        format_tag,
        channels,
        sample_rate,
        bits,
        byte_rate,
        block_align,
    )
}

fn make_wav(format_tag: u16, channels: u16, sample_rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    assemble_riff(&[
        make_chunk(b"fmt ", &valid_fmt(channels, sample_rate, bits, format_tag)),
        make_chunk(b"data", data),
    ])
}

fn encode_i16(samples: &[i16]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn encode_i24(values: &[i32]) -> Vec<u8> {
    let mut out = Vec::new();
    for value in values {
        let bytes = value.to_le_bytes();
        out.extend_from_slice(&bytes[..3]);
    }
    out
}

fn encode_i32(samples: &[i32]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn encode_f32(samples: &[f32]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[test]
fn parses_16bit_mono_and_normalizes_signed_pcm() {
    let data = encode_i16(&[-32_768, 0, 16_384, 32_767]);
    let wav = make_wav(1, 1, 48_000, 16, &data);
    let parsed = parse_wav(&wav).expect("16-bit wav");
    assert_eq!(parsed.encoding, WavEncoding::PcmInteger);
    assert_eq!(parsed.sample_rate_hz, 48_000);
    assert_eq!(parsed.channels, 1);
    assert_eq!(parsed.bits_per_sample, 16);
    assert_eq!(parsed.frames, 4);
    assert_eq!(parsed.frame_count(), 4);
    assert!(!parsed.calibrated_spl);
    assert_eq!(parsed.samples.len(), 4);
    assert_eq!(parsed.samples[0], -1.0);
    assert_eq!(parsed.samples[1], 0.0);
    assert_eq!(parsed.samples[2], 0.5);
    assert_eq!(parsed.samples[3], 32_767.0 / 32_768.0);
    assert!(parsed.warnings.is_empty());
    assert_eq!(parsed.channel(0).expect("ch0"), parsed.samples);
    assert!(parsed.channel(1).is_none());
}

#[test]
fn parses_stereo_and_channel_extraction_is_frame_major() {
    let data = encode_i16(&[-32_768, 32_767, 16_384, -16_384]);
    let wav = make_wav(1, 2, 44_100, 16, &data);
    let parsed = parse_wav(&wav).expect("stereo wav");
    assert_eq!(parsed.channels, 2);
    assert_eq!(parsed.frames, 2);
    assert_eq!(parsed.samples.len(), 4);
    assert_eq!(parsed.samples[0], -1.0);
    assert_eq!(parsed.samples[2], 0.5);
    assert_eq!(parsed.channel(0).expect("ch0"), vec![-1.0, 0.5]);
    assert_eq!(
        parsed.channel(1).expect("ch1"),
        vec![32_767.0 / 32_768.0, -0.5]
    );
    assert!(parsed.channel(2).is_none());
    assert!(parsed.channel(usize::MAX).is_none());
}

#[test]
fn parses_24bit_and_32bit_pcm_with_sign_extension() {
    let data24 = encode_i24(&[-8_388_608, -1, 0, 1, 8_388_607]);
    let wav24 = make_wav(1, 1, 48_000, 24, &data24);
    let parsed24 = parse_wav(&wav24).expect("24-bit wav");
    assert_eq!(parsed24.bits_per_sample, 24);
    assert_eq!(parsed24.frames, 5);
    assert_eq!(parsed24.samples[0], -1.0);
    assert_eq!(parsed24.samples[1], -1.0 / 8_388_608.0);
    assert_eq!(parsed24.samples[2], 0.0);
    assert_eq!(parsed24.samples[3], 1.0 / 8_388_608.0);
    assert_eq!(parsed24.samples[4], 8_388_607.0 / 8_388_608.0);

    let data32 = encode_i32(&[i32::MIN, -1, 0, 1, i32::MAX]);
    let wav32 = make_wav(1, 1, 48_000, 32, &data32);
    let parsed32 = parse_wav(&wav32).expect("32-bit wav");
    assert_eq!(parsed32.bits_per_sample, 32);
    assert_eq!(parsed32.frames, 5);
    assert_eq!(parsed32.samples[0], -1.0);
    assert_eq!(parsed32.samples[1], -1.0 / 2_147_483_648.0);
    assert_eq!(parsed32.samples[2], 0.0);
    assert_eq!(parsed32.samples[3], 1.0 / 2_147_483_648.0);
    assert_eq!(parsed32.samples[4], 2_147_483_647.0 / 2_147_483_648.0);
}

#[test]
fn parses_float32_without_clamping_and_warns_outside_unit_range() {
    let data = encode_f32(&[0.25, -0.5, 1.5, -1.25, 1.0, -1.0]);
    let wav = make_wav(3, 1, 48_000, 32, &data);
    let parsed = parse_wav(&wav).expect("float wav");
    assert_eq!(parsed.encoding, WavEncoding::IeeeFloat32);
    assert_eq!(parsed.bits_per_sample, 32);
    assert_eq!(parsed.channels, 1);
    assert_eq!(parsed.frames, 6);
    assert_eq!(parsed.samples, vec![0.25, -0.5, 1.5, -1.25, 1.0, -1.0]);
    assert_eq!(
        parsed.warnings,
        vec![WavWarning::FloatSamplesOutsideUnitRange { count: 2 }]
    );
    assert_eq!(parsed.peak_abs(), 1.5);
}

#[test]
fn skips_unknown_chunks_and_allows_data_before_fmt_and_odd_padding() {
    let data = encode_i24(&[-1, 8_388_607]); // 6 bytes, even overall
    let fmt = valid_fmt(1, 48_000, 24, 1);
    let wav = assemble_riff(&[
        make_chunk(b"JUNK", &[1, 2, 3, 4, 5]), // odd size -> padded
        make_chunk(b"data", &data),
        make_chunk(b"fmt ", &fmt),
        make_chunk(b"LIST", b"abc"),
    ]);
    let parsed = parse_wav(&wav).expect("unknown chunks skipped");
    assert_eq!(parsed.frames, 2);
    assert_eq!(parsed.channels, 1);
    assert_eq!(parsed.samples[0], -1.0 / 8_388_608.0);
    assert_eq!(parsed.samples[1], 8_388_607.0 / 8_388_608.0);
    assert_eq!(
        parsed.warnings,
        vec![WavWarning::UnknownChunksSkipped { count: 2 }]
    );

    // 24-bit mono one-frame data is 3 bytes (odd) and requires a pad byte.
    let odd_data = encode_i24(&[-1]);
    let odd_wav = make_wav(1, 1, 48_000, 24, &odd_data);
    let parsed_odd = parse_wav(&odd_wav).expect("odd data padded");
    assert_eq!(parsed_odd.frames, 1);
    assert_eq!(parsed_odd.samples[0], -1.0 / 8_388_608.0);
}

#[test]
fn rejects_malformed_headers_sizes_and_truncation() {
    assert_eq!(
        parse_wav(&[]),
        Err(WavError::Truncated {
            offset: 0,
            needed: 12,
            available: 0
        })
    );
    assert!(parse_wav(&[0u8; 11]).is_err());
    let mut bad_header = make_wav(1, 1, 48_000, 16, &encode_i16(&[0]));
    bad_header[0..4].copy_from_slice(b"RIFX");
    assert_eq!(parse_wav(&bad_header), Err(WavError::InvalidRiffHeader));
    bad_header[0..4].copy_from_slice(b"RIFF");
    bad_header[8..12].copy_from_slice(b"AVI ");
    assert_eq!(parse_wav(&bad_header), Err(WavError::InvalidRiffHeader));

    let mut bad_size = make_wav(1, 1, 48_000, 16, &encode_i16(&[0]));
    let original_len = bad_size.len() as u32;
    bad_size[4..8].copy_from_slice(&(original_len - 1).to_le_bytes());
    assert_eq!(
        parse_wav(&bad_size),
        Err(WavError::InvalidRiffSize {
            declared: original_len - 1,
            actual: original_len as usize
        })
    );

    // RIFF size is exact, but trailing partial chunk header remains.
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    body.extend_from_slice(b"ab");
    let mut partial = Vec::new();
    partial.extend_from_slice(b"RIFF");
    partial.extend_from_slice(&(body.len() as u32).to_le_bytes());
    partial.extend_from_slice(&body);
    assert_eq!(
        parse_wav(&partial),
        Err(WavError::Truncated {
            offset: 12,
            needed: 8,
            available: 2
        })
    );

    // Chunk length extending past the file with exact RIFF size.
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    body.extend_from_slice(b"data");
    body.extend_from_slice(&100u32.to_le_bytes());
    body.extend_from_slice(&[0u8; 4]);
    let mut truncated_chunk = Vec::new();
    truncated_chunk.extend_from_slice(b"RIFF");
    truncated_chunk.extend_from_slice(&(body.len() as u32).to_le_bytes());
    truncated_chunk.extend_from_slice(&body);
    assert_eq!(
        parse_wav(&truncated_chunk),
        Err(WavError::ChunkTruncated {
            chunk: "data".to_owned(),
            offset: 20,
            size: 100,
            remaining: 4
        })
    );

    // Missing pad byte after an odd-sized chunk.
    let fmt = valid_fmt(1, 48_000, 24, 1);
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    body.extend_from_slice(&make_chunk(b"fmt ", &fmt));
    body.extend_from_slice(b"data");
    body.extend_from_slice(&3u32.to_le_bytes());
    body.extend_from_slice(&[0u8; 3]);
    let mut no_pad = Vec::new();
    no_pad.extend_from_slice(b"RIFF");
    no_pad.extend_from_slice(&(body.len() as u32).to_le_bytes());
    no_pad.extend_from_slice(&body);
    assert!(matches!(
        parse_wav(&no_pad),
        Err(WavError::Truncated {
            offset: 47,
            needed: 1,
            available: 0
        })
    ));
}

#[test]
fn rejects_missing_duplicate_and_invalid_fmt_chunks() {
    let data = encode_i16(&[1, 2]);
    let fmt = valid_fmt(1, 48_000, 16, 1);
    let only_data = assemble_riff(&[make_chunk(b"data", &data)]);
    assert_eq!(
        parse_wav(&only_data),
        Err(WavError::MissingChunk { chunk: "fmt " })
    );
    let only_fmt = assemble_riff(&[make_chunk(b"fmt ", &fmt)]);
    assert_eq!(
        parse_wav(&only_fmt),
        Err(WavError::MissingChunk { chunk: "data" })
    );
    let duplicate_fmt = assemble_riff(&[
        make_chunk(b"fmt ", &fmt),
        make_chunk(b"fmt ", &fmt),
        make_chunk(b"data", &data),
    ]);
    assert_eq!(
        parse_wav(&duplicate_fmt),
        Err(WavError::DuplicateChunk { chunk: "fmt " })
    );
    let duplicate_data = assemble_riff(&[
        make_chunk(b"fmt ", &fmt),
        make_chunk(b"data", &data),
        make_chunk(b"data", &data),
    ]);
    assert_eq!(
        parse_wav(&duplicate_data),
        Err(WavError::DuplicateChunk { chunk: "data" })
    );
    let short_fmt = assemble_riff(&[make_chunk(b"fmt ", &fmt[..14]), make_chunk(b"data", &data)]);
    assert_eq!(
        parse_wav(&short_fmt),
        Err(WavError::InvalidFmtSize { size: 14 })
    );

    for (tag, bits, expected) in [
        (6u16, 16u16, WavError::UnsupportedFormat { format_tag: 6 }),
        (7, 16, WavError::UnsupportedFormat { format_tag: 7 }),
        (
            0xFFFE,
            16,
            WavError::UnsupportedFormat { format_tag: 0xFFFE },
        ),
        (
            1,
            8,
            WavError::UnsupportedBitDepth {
                format_tag: 1,
                bits_per_sample: 8,
            },
        ),
        (
            1,
            20,
            WavError::UnsupportedBitDepth {
                format_tag: 1,
                bits_per_sample: 20,
            },
        ),
        (
            3,
            64,
            WavError::UnsupportedBitDepth {
                format_tag: 3,
                bits_per_sample: 64,
            },
        ),
    ] {
        let wav = assemble_riff(&[
            make_chunk(b"fmt ", &valid_fmt(1, 48_000, bits, tag)),
            make_chunk(b"data", &[0u8; 8]),
        ]);
        assert_eq!(parse_wav(&wav), Err(expected));
    }
}

#[test]
fn rejects_invalid_fmt_fields_and_data_lengths() {
    let data = encode_i16(&[1, 2]);
    let cases = [
        (
            fmt_payload(1, 0, 48_000, 16, 0, 0),
            WavError::InvalidChannelCount { channels: 0 },
        ),
        (
            fmt_payload(1, MAX_WAV_CHANNELS + 1, 48_000, 16, 0, 0),
            WavError::InvalidChannelCount {
                channels: MAX_WAV_CHANNELS + 1,
            },
        ),
        (
            fmt_payload(1, 1, 0, 16, 0, 2),
            WavError::InvalidSampleRate { sample_rate: 0 },
        ),
        (
            fmt_payload(1, 1, 48_000, 16, 96_000, 3),
            WavError::InvalidBlockAlign {
                block_align: 3,
                expected: 2,
            },
        ),
        (
            fmt_payload(1, 1, 48_000, 16, 96_001, 2),
            WavError::InvalidByteRate {
                byte_rate: 96_001,
                expected: 96_000,
            },
        ),
    ];
    for (fmt, expected) in cases {
        let wav = assemble_riff(&[make_chunk(b"fmt ", &fmt), make_chunk(b"data", &data)]);
        assert_eq!(parse_wav(&wav), Err(expected));
    }

    let bad_data_len = make_wav(1, 1, 48_000, 16, &[0u8; 3]);
    assert_eq!(
        parse_wav(&bad_data_len),
        Err(WavError::InvalidDataLength {
            data_len: 3,
            block_align: 2
        })
    );
    let empty_data = make_wav(1, 1, 48_000, 16, &[]);
    assert_eq!(parse_wav(&empty_data), Err(WavError::EmptyData));
}

#[test]
fn rejects_non_finite_float_samples_and_oversized_inputs() {
    let mut data = encode_f32(&[0.5, 0.0]);
    let nan = f32::NAN.to_le_bytes();
    let inf = f32::INFINITY.to_le_bytes();
    data[4..8].copy_from_slice(&nan);
    let wav_nan = make_wav(3, 1, 48_000, 32, &data);
    assert_eq!(
        parse_wav(&wav_nan),
        Err(WavError::NonFiniteSample { sample_index: 1 })
    );
    data[4..8].copy_from_slice(&inf);
    let wav_inf = make_wav(3, 1, 48_000, 32, &data);
    assert_eq!(
        parse_wav(&wav_inf),
        Err(WavError::NonFiniteSample { sample_index: 1 })
    );

    let too_large = vec![0u8; MAX_WAV_BYTES + 1];
    assert_eq!(
        parse_wav(&too_large),
        Err(WavError::InputTooLarge {
            size: MAX_WAV_BYTES + 1,
            max: MAX_WAV_BYTES
        })
    );

    // 16-bit mono data with more than MAX_WAV_FRAMES fits under the byte cap.
    let data_bytes = (MAX_WAV_FRAMES + 1) * 2;
    assert!(data_bytes + 64 < MAX_WAV_BYTES);
    let mut oversized_frames = Vec::with_capacity(data_bytes + 64);
    let fmt = valid_fmt(1, 48_000, 16, 1);
    let fmt_chunk = make_chunk(b"fmt ", &fmt);
    let data_len = data_bytes as u32;
    let riff_size = 4 + fmt_chunk.len() + 8 + data_bytes;
    oversized_frames.extend_from_slice(b"RIFF");
    oversized_frames.extend_from_slice(&(riff_size as u32).to_le_bytes());
    oversized_frames.extend_from_slice(b"WAVE");
    oversized_frames.extend_from_slice(&fmt_chunk);
    oversized_frames.extend_from_slice(b"data");
    oversized_frames.extend_from_slice(&data_len.to_le_bytes());
    oversized_frames.resize(oversized_frames.len() + data_bytes, 0);
    assert_eq!(
        parse_wav(&oversized_frames),
        Err(WavError::TooManyFrames {
            frames: MAX_WAV_FRAMES + 1,
            max: MAX_WAV_FRAMES
        })
    );
}
