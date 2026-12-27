#![allow(dead_code)]

pub fn from_hex(text: &str) -> Vec<u8> {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(cleaned.len() % 2 == 0, "odd hex length: {text}");
    (0..cleaned.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&cleaned[index..index + 2], 16).expect("valid hex"))
        .collect()
}

pub fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;

    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("writing to String cannot fail");
    }
    out
}

pub fn pattern_block(seed: u8) -> Vec<u8> {
    (0..296)
        .map(|index| {
            let value =
                (u16::try_from(index).expect("index fits") * 37 + u16::from(seed)).wrapping_add(11);
            u8::try_from(value & 0xFF).expect("masked to byte")
        })
        .collect()
}

pub fn diffs(before: &[u8], after: &[u8]) -> Vec<usize> {
    assert_eq!(before.len(), after.len());
    before
        .iter()
        .zip(after.iter())
        .enumerate()
        .filter_map(|(index, (a, b))| (a != b).then_some(index))
        .collect()
}
