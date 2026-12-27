#![allow(dead_code, clippy::all, clippy::pedantic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use zac009_protocol::BankGroup;
use zac009_simulator::DEFAULT_GLOBALS;
use zac009_transport::DeviceIdentity;

pub const IDENTITY_SERIAL: &str = "ZAC009-SIMULATOR";
pub const FIRMWARE: &str = "MLPH-EV1.03";

static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

/// Minimal JSON AST used by integration tests (no third-party dependencies).
#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn get(&self, key: &str) -> Option<&J> {
        match self {
            J::Obj(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn at(&self, index: usize) -> Option<&J> {
        match self {
            J::Arr(items) => items.get(index),
            _ => None,
        }
    }

    pub fn has_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn is_null(&self) -> bool {
        matches!(self, J::Null)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            J::Str(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            J::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            J::Num(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_usize(&self) -> Option<usize> {
        self.as_f64().and_then(|value| {
            if value.is_finite() && value >= 0.0 && value.fract() == 0.0 {
                usize::try_from(value as u64).ok()
            } else {
                None
            }
        })
    }

    pub fn as_arr(&self) -> Option<&[J]> {
        match self {
            J::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&[(String, J)]> {
        match self {
            J::Obj(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn str_at(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(J::as_str)
    }

    pub fn bool_at(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(J::as_bool)
    }

    pub fn usize_at(&self, key: &str) -> Option<usize> {
        self.get(key).and_then(J::as_usize)
    }

    pub fn arr_at(&self, key: &str) -> Option<&[J]> {
        self.get(key).and_then(J::as_arr)
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!(
                "expected {:?} at byte {}, got {:?}",
                byte as char,
                self.pos,
                self.bytes.get(self.pos).copied().map(|b| b as char)
            ))
        }
    }

    fn parse_value(&mut self) -> Result<J, String> {
        match self
            .peek()
            .ok_or_else(|| "unexpected end of JSON".to_owned())?
        {
            b'n' => {
                self.literal("null")?;
                Ok(J::Null)
            }
            b't' => {
                self.literal("true")?;
                Ok(J::Bool(true))
            }
            b'f' => {
                self.literal("false")?;
                Ok(J::Bool(false))
            }
            b'"' => self.parse_string().map(J::Str),
            b'[' => self.parse_array(),
            b'{' => self.parse_object(),
            b'-' | b'0'..=b'9' => self.parse_number(),
            other => Err(format!(
                "unexpected byte {:?} at {}",
                other as char, self.pos
            )),
        }
    }

    fn literal(&mut self, text: &str) -> Result<(), String> {
        self.skip_ws();
        if self.bytes[self.pos..].starts_with(text.as_bytes()) {
            self.pos += text.len();
            Ok(())
        } else {
            Err(format!("expected literal {text} at {}", self.pos))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        while let Some(&byte) = self.bytes.get(self.pos) {
            self.pos += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let escape = *self
                        .bytes
                        .get(self.pos)
                        .ok_or_else(|| "truncated escape".to_owned())?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self
                                .bytes
                                .get(self.pos..self.pos + 4)
                                .ok_or_else(|| "truncated unicode escape".to_owned())?;
                            let text = std::str::from_utf8(hex).map_err(|e| e.to_string())?;
                            let code = u32::from_str_radix(text, 16).map_err(|e| e.to_string())?;
                            self.pos += 4;
                            out.push(
                                char::from_u32(code)
                                    .ok_or_else(|| "invalid codepoint".to_owned())?,
                            );
                        }
                        other => return Err(format!("unsupported escape {other:?}")),
                    }
                }
                other => {
                    // Preserve UTF-8 sequences by consuming bytes from the input.
                    let start = self.pos - 1;
                    let mut end = self.pos;
                    while end < self.bytes.len() && self.bytes[end] & 0xC0 == 0x80 {
                        end += 1;
                        self.pos = end;
                    }
                    let slice = &self.bytes[start..end];
                    let text = std::str::from_utf8(slice).map_err(|e| e.to_string())?;
                    if start == self.pos - 1 && other < 0x80 {
                        out.push(other as char);
                    } else {
                        out.push_str(text);
                    }
                }
            }
        }
        Err("unterminated string".to_owned())
    }

    fn parse_number(&mut self) -> Result<J, String> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
        let value = text
            .parse::<f64>()
            .map_err(|e| format!("invalid number {text:?}: {e}"))?;
        Ok(J::Num(value))
    }

    fn parse_array(&mut self) -> Result<J, String> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(J::Arr(items));
        }
        loop {
            items.push(self.parse_value()?);
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(J::Arr(items));
                }
                other => {
                    return Err(format!(
                        "expected ',' or ']' in array at {}, got {:?}",
                        self.pos, other
                    ));
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<J, String> {
        self.expect(b'{')?;
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(J::Obj(entries));
        }
        loop {
            let key = self.parse_string()?;
            self.expect(b':')?;
            let value = self.parse_value()?;
            entries.push((key, value));
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(J::Obj(entries));
                }
                other => {
                    return Err(format!(
                        "expected ',' or '}}' in object at {}, got {:?}",
                        self.pos, other
                    ));
                }
            }
        }
    }
}

pub fn parse_json(input: &str) -> J {
    let mut parser = Parser::new(input);
    let value = parser.parse_value().unwrap_or_else(|error| {
        panic!("invalid JSON: {error}\ninput: {input}");
    });
    parser.skip_ws();
    assert_eq!(
        parser.pos,
        parser.bytes.len(),
        "trailing bytes in JSON output: {}",
        &input[parser.pos..]
    );
    value
}

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let counter = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "zac009-cli-test-{}-{counter}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    pub fn path_str(&self, name: &str) -> String {
        self.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub struct CliOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub json: J,
}

pub fn cli(args: &[&str]) -> CliOutput {
    let output = Command::new(env!("CARGO_BIN_EXE_zac009"))
        .args(args)
        .output()
        .expect("spawn zac009");
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(output.stdout).expect("stdout UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr UTF-8");
    let json = parse_json(&stdout);
    CliOutput {
        code,
        stdout,
        stderr,
        json,
    }
}

pub fn cli_ok(args: &[&str]) -> CliOutput {
    let output = cli(args);
    assert_eq!(output.code, 0, "command {args:?} failed: {}", output.stdout);
    assert_eq!(output.json.bool_at("ok"), Some(true));
    assert_eq!(output.json.bool_at("simulated"), Some(true));
    assert_eq!(output.json.str_at("transport"), Some("simulator"));
    output
}

pub fn cli_err(args: &[&str], expected_code: i32) -> CliOutput {
    let output = cli(args);
    assert_eq!(
        output.code, expected_code,
        "command {args:?} returned wrong exit code: {}",
        output.stdout
    );
    assert_eq!(output.json.bool_at("ok"), Some(false));
    assert!(output.json.get("error").is_some(), "missing error object");
    output
}

/// Assert the pre-transport/usage/offline error discriminator.
pub fn assert_no_transport_error_discriminator(json: &J) {
    assert_eq!(json.bool_at("simulated"), Some(false));
    assert_eq!(json.str_at("transport"), Some("none"));
}

/// Assert the in-memory simulator session error discriminator.
pub fn assert_simulator_error_discriminator(json: &J) {
    assert_eq!(json.bool_at("simulated"), Some(true));
    assert_eq!(json.str_at("transport"), Some("simulator"));
}

pub fn fixture_path(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("python-zac009")
        .join("export-01")
        .join(file)
}

pub fn fixture_bank4() -> Vec<u8> {
    fs::read(fixture_path("bank-04.bin")).expect("read fixture bank-04.bin")
}

pub fn fixture_bank3() -> Vec<u8> {
    fs::read(fixture_path("bank-03.bin")).expect("read fixture bank-03.bin")
}

pub fn simulator_identity() -> DeviceIdentity {
    DeviceIdentity {
        vendor_id: Some(0x0483),
        product_id: Some(0x5750),
        serial: Some(IDENTITY_SERIAL.to_owned()),
        firmware: Some(FIRMWARE.to_owned()),
    }
}

pub fn fixture_block_snapshot(block: u8) -> zac009_core::BlockSnapshot {
    let bytes = fixture_bank4();
    let start = usize::from(block) * 296;
    let slice = bytes[start..start + 296].to_vec();
    zac009_core::BlockSnapshot::new(
        1,
        simulator_identity(),
        FIRMWARE,
        BankGroup::Bank4,
        block,
        slice,
        None,
    )
    .expect("block snapshot")
}

pub fn modified_block_snapshot(
    block: u8,
    record: u8,
    record_bytes: [u8; 8],
) -> zac009_core::BlockSnapshot {
    let bytes = fixture_bank4();
    let start = usize::from(block) * 296;
    let mut slice = bytes[start..start + 296].to_vec();
    let offset = usize::from(record) * 8;
    slice[offset..offset + 8].copy_from_slice(&record_bytes);
    zac009_core::BlockSnapshot::new(
        1,
        simulator_identity(),
        FIRMWARE,
        BankGroup::Bank4,
        block,
        slice,
        None,
    )
    .expect("block snapshot")
}

pub fn fixture_device_snapshot_with_change(
    block: u8,
    record: u8,
    record_bytes: [u8; 8],
) -> zac009_core::DeviceSnapshot {
    let mut blocks = Vec::new();
    for index in 0_u8..10 {
        if index == block {
            let bytes = fixture_bank4();
            let start = usize::from(block) * 296;
            let mut slice = bytes[start..start + 296].to_vec();
            let offset = usize::from(record) * 8;
            slice[offset..offset + 8].copy_from_slice(&record_bytes);
            blocks.push(
                zac009_core::BlockSnapshot::new(
                    1,
                    simulator_identity(),
                    FIRMWARE,
                    BankGroup::Bank4,
                    block,
                    slice,
                    None,
                )
                .expect("modified block snapshot"),
            );
        } else {
            blocks.push(fixture_block_snapshot(index));
        }
    }
    let mut globals = [0_u8; 24];
    globals.copy_from_slice(&DEFAULT_GLOBALS);
    zac009_core::DeviceSnapshot::new(
        1,
        simulator_identity(),
        FIRMWARE,
        None,
        Some(globals),
        blocks,
    )
    .expect("device snapshot")
}

pub fn write_snapshot(path: &Path, snapshot: &zac009_core::DeviceSnapshot) -> Vec<u8> {
    let encoded = snapshot.encode().expect("encode device snapshot");
    fs::write(path, &encoded).expect("write snapshot");
    encoded
}

pub fn write_block_snapshot(path: &Path, snapshot: &zac009_core::BlockSnapshot) -> Vec<u8> {
    let encoded = snapshot.encode().expect("encode block snapshot");
    fs::write(path, &encoded).expect("write snapshot");
    encoded
}

pub fn assert_a1_log_count(path: &Path, expected: usize) {
    let text = fs::read_to_string(path).unwrap_or_default();
    let count = text
        .lines()
        .filter(|line| line.contains("\"kind\": \"0xa1\""))
        .count();
    assert_eq!(count, expected, "unexpected A1 frame count in log:\n{text}");
}
