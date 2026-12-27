//! Dependency-free argument parsing helpers for the CLI.
//!
//! Global options (`--transport`, `--pretty`, `--json`, fixture selection and
//! `--log-output`) may appear before or after the command. Subcommand options
//! are parsed strictly: unknown/duplicate options and missing values are usage
//! errors (exit 2).

use std::path::PathBuf;

use crate::error::CliError;

/// Requested transport mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransportKind {
    /// Explicit in-memory simulator (default; no hardware access).
    #[default]
    Simulator,
    /// Real USB HID transport; unsupported in this phase (exit 5).
    Usb,
}

impl TransportKind {
    /// Stable lowercase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Simulator => "simulator",
            Self::Usb => "usb",
        }
    }
}

/// Parsed global options shared by every command.
#[derive(Debug, Clone, Default)]
pub struct GlobalOptions {
    pub transport: TransportKind,
    pub pretty: bool,
    pub json_compat: bool,
    pub fixture_dir: Option<PathBuf>,
    pub fixture_bank03: Option<PathBuf>,
    pub fixture_bank04: Option<PathBuf>,
    pub log_output: Option<PathBuf>,
    pub help: bool,
}

/// Parsed command line: global options, optional command, remaining tokens.
#[derive(Debug, Clone)]
pub struct ParsedCli {
    pub global: GlobalOptions,
    pub command: Option<String>,
    pub args: Vec<String>,
}

fn takes_value(name: &str) -> bool {
    matches!(
        name,
        "--transport" | "--fixture-dir" | "--fixture-bank03" | "--fixture-bank04" | "--log-output"
    )
}

fn is_global_flag(name: &str) -> bool {
    matches!(name, "--pretty" | "--json" | "--help" | "-h")
}

fn apply_global_value(
    global: &mut GlobalOptions,
    name: &str,
    value: String,
) -> Result<(), CliError> {
    match name {
        "--transport" => {
            global.transport = match value.as_str() {
                "simulator" => TransportKind::Simulator,
                "usb" => TransportKind::Usb,
                other => {
                    return Err(CliError::usage(
                        "invalid_transport",
                        format!("unsupported --transport value {other:?}; use simulator or usb"),
                    ));
                }
            };
        }
        "--fixture-dir" => global.fixture_dir = Some(PathBuf::from(value)),
        "--fixture-bank03" => global.fixture_bank03 = Some(PathBuf::from(value)),
        "--fixture-bank04" => global.fixture_bank04 = Some(PathBuf::from(value)),
        "--log-output" => global.log_output = Some(PathBuf::from(value)),
        _ => {
            return Err(CliError::usage(
                "unknown_option",
                format!("unknown global option {name}"),
            ));
        }
    }
    Ok(())
}

/// Parse CLI arguments (excluding `argv[0]`).
///
/// # Errors
///
/// Returns a usage error for malformed global options or missing values.
pub fn parse_cli(args: &[String]) -> Result<ParsedCli, CliError> {
    let mut global = GlobalOptions::default();
    let mut command: Option<String> = None;
    let mut remaining: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let token = &args[index];
        index += 1;
        if token == "--" {
            if let Some(cmd) = command.take() {
                remaining.extend(args[index..].iter().cloned());
                command = Some(cmd);
            } else {
                return Err(CliError::usage(
                    "missing_command",
                    "no command specified before --",
                ));
            }
            break;
        }
        let (name, inline_value) = match token.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
            _ => (token.as_str(), None),
        };
        if is_global_flag(name) {
            if inline_value.is_some() {
                return Err(CliError::usage(
                    "invalid_arguments",
                    format!("option {name} does not take a value"),
                ));
            }
            match name {
                "--pretty" => global.pretty = true,
                "--json" => global.json_compat = true,
                _ => global.help = true,
            }
            continue;
        }
        if takes_value(name) {
            let value = if let Some(value) = inline_value {
                value
            } else if index < args.len() {
                let value = args[index].clone();
                index += 1;
                value
            } else {
                return Err(CliError::usage(
                    "missing_argument",
                    format!("option {name} requires a value"),
                ));
            };
            apply_global_value(&mut global, name, value)?;
            continue;
        }
        if command.is_none() {
            if token.starts_with('-') {
                return Err(CliError::usage(
                    "unknown_option",
                    format!("unknown global option {token}"),
                ));
            }
            command = Some(token.clone());
        } else {
            remaining.push(token.clone());
        }
    }
    Ok(ParsedCli {
        global,
        command,
        args: remaining,
    })
}

/// Strict parser for one subcommand's tokens.
#[derive(Debug, Default)]
pub struct SubParser {
    positionals: Vec<String>,
    options: Vec<(String, Vec<String>)>,
    flags: Vec<String>,
}

impl SubParser {
    /// Parse `tokens` against the allowed value/flag option names.
    ///
    /// # Errors
    ///
    /// Returns a usage error for unknown, duplicate, valueless or unexpected
    /// inline values.
    pub fn parse(
        tokens: &[String],
        value_options: &[&str],
        flag_options: &[&str],
    ) -> Result<Self, CliError> {
        let mut parser = Self::default();
        let mut index = 0;
        let mut positional_only = false;
        while index < tokens.len() {
            let token = &tokens[index];
            index += 1;
            if positional_only {
                parser.positionals.push(token.clone());
                continue;
            }
            if token == "--" {
                positional_only = true;
                continue;
            }
            if !token.starts_with('-') || token == "-" {
                parser.positionals.push(token.clone());
                continue;
            }
            let (name, inline) = match token.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
                _ => (token.as_str(), None),
            };
            if value_options.contains(&name) {
                if parser.options.iter().any(|(existing, _)| existing == name) {
                    return Err(CliError::usage(
                        "duplicate_option",
                        format!("option {name} specified more than once"),
                    ));
                }
                let value = if let Some(value) = inline {
                    value
                } else if index < tokens.len() {
                    let value = tokens[index].clone();
                    index += 1;
                    value
                } else {
                    return Err(CliError::usage(
                        "missing_argument",
                        format!("option {name} requires a value"),
                    ));
                };
                parser.options.push((name.to_owned(), vec![value]));
            } else if flag_options.contains(&name) {
                if inline.is_some() {
                    return Err(CliError::usage(
                        "invalid_arguments",
                        format!("option {name} does not take a value"),
                    ));
                }
                if parser.flags.iter().any(|existing| existing == name) {
                    return Err(CliError::usage(
                        "duplicate_option",
                        format!("option {name} specified more than once"),
                    ));
                }
                parser.flags.push(name.to_owned());
            } else {
                return Err(CliError::usage(
                    "unknown_option",
                    format!("unknown option {token}"),
                ));
            }
        }
        Ok(parser)
    }

    /// Single value of `name`, if present.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(existing, _)| existing == name)
            .and_then(|(_, values)| values.first())
            .map(String::as_str)
    }

    /// Whether flag `name` was supplied.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|existing| existing == name)
    }

    /// Positional arguments in order.
    #[must_use]
    pub fn positionals(&self) -> &[String] {
        &self.positionals
    }

    /// Require exactly `expected` positionals.
    ///
    /// # Errors
    ///
    /// Returns a usage error when the count differs.
    pub fn expect_positionals(&self, expected: usize, usage: &str) -> Result<(), CliError> {
        if self.positionals.len() == expected {
            Ok(())
        } else {
            Err(CliError::usage(
                "invalid_arguments",
                format!(
                    "expected {expected} positional argument(s), got {}; usage: {usage}",
                    self.positionals.len()
                ),
            ))
        }
    }
}

/// Parse a byte argument (decimal or `0x` hex) and enforce an inclusive range.
///
/// # Errors
///
/// Returns `code` as a usage error for invalid/out-of-range values.
pub fn parse_bounded_u8(
    text: &str,
    code: &str,
    label: &str,
    min: u8,
    max: u8,
) -> Result<u8, CliError> {
    let trimmed = text.trim();
    let parsed = if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16)
    } else {
        trimmed.parse::<u32>()
    }
    .map_err(|_| {
        CliError::usage(
            code,
            format!("{label} value {text:?} is not a valid integer"),
        )
    })?;
    if parsed > u32::from(max) || parsed < u32::from(min) {
        return Err(CliError::usage(
            code,
            format!("{label} value {parsed} outside {min}..={max}"),
        ));
    }
    u8::try_from(parsed)
        .map_err(|_| CliError::usage(code, format!("{label} value {parsed} out of range")))
}

/// Parse a Bank04 block index `0..=9`.
///
/// # Errors
///
/// Returns a usage error for invalid/out-of-range values.
pub fn parse_block(text: &str) -> Result<u8, CliError> {
    parse_bounded_u8(text, "invalid_block", "block", 0, 9)
}

/// Parse a Bank04 record index `0..=36` (decimal, `0x` hex or `rN`).
///
/// # Errors
///
/// Returns a usage error for invalid/out-of-range values.
pub fn parse_record(text: &str) -> Result<u8, CliError> {
    let trimmed = text.trim();
    let normalized = trimmed
        .strip_prefix('r')
        .or_else(|| trimmed.strip_prefix('R'))
        .map_or(trimmed, str::trim);
    parse_bounded_u8(normalized, "invalid_record", "record", 0, 36)
}

/// Parse exactly 8 bytes from 16 hexadecimal characters (optional `0x`).
///
/// # Errors
///
/// Returns a usage error for malformed hex.
pub fn parse_record_hex(text: &str) -> Result<[u8; 8], CliError> {
    let trimmed = text.trim();
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex.len() != 16 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(CliError::usage(
            "invalid_hex",
            format!("record hex must be exactly 16 hexadecimal characters, got {text:?}"),
        ));
    }
    let mut out = [0_u8; 8];
    for (index, byte) in out.iter_mut().enumerate() {
        let start = index * 2;
        *byte = u8::from_str_radix(&hex[start..start + 2], 16).map_err(|_| {
            CliError::usage(
                "invalid_hex",
                format!("record hex contains invalid byte {text:?}"),
            )
        })?;
    }
    Ok(out)
}

/// Parse `--blocks` list (`all` or comma-separated decimal/hex block indices).
///
/// # Errors
///
/// Returns a usage error for empty, duplicate, invalid or out-of-range values.
pub fn parse_blocks_list(text: &str) -> Result<Vec<u8>, CliError> {
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("all") {
        return Ok((0_u8..10).collect());
    }
    let mut blocks = Vec::new();
    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(CliError::usage(
                "invalid_blocks",
                format!("empty entry in --blocks list {text:?}"),
            ));
        }
        let block = parse_bounded_u8(part, "invalid_blocks", "block", 0, 9)?;
        if blocks.contains(&block) {
            return Err(CliError::usage(
                "invalid_blocks",
                format!("duplicate block {block} in --blocks list"),
            ));
        }
        blocks.push(block);
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn parses_global_options_anywhere() {
        let parsed = parse_cli(&strings(&[
            "--pretty",
            "devices",
            "--transport",
            "usb",
            "--json",
        ]))
        .expect("parse");
        assert_eq!(parsed.command.as_deref(), Some("devices"));
        assert!(parsed.global.pretty);
        assert!(parsed.global.json_compat);
        assert_eq!(parsed.global.transport, TransportKind::Usb);
        assert_eq!(parsed.args, Vec::<String>::new());
    }

    #[test]
    fn rejects_unknown_global_and_bad_transport() {
        assert!(parse_cli(&strings(&["--bogus", "devices"])).is_err());
        assert!(parse_cli(&strings(&["--transport", "bluetooth", "devices"])).is_err());
    }

    #[test]
    fn parses_options_positionals_and_rejects_duplicates() {
        let parser = SubParser::parse(
            &strings(&["--output", "x", "extra", "--flag"]),
            &["--output"],
            &["--flag"],
        )
        .expect("parse");
        assert_eq!(parser.value("--output"), Some("x"));
        assert!(parser.has("--flag"));
        assert_eq!(parser.positionals(), ["extra"]);
        assert!(
            SubParser::parse(
                &strings(&["--output", "a", "--output", "b"]),
                &["--output"],
                &[]
            )
            .is_err()
        );
        assert!(SubParser::parse(&strings(&["--nope"]), &[], &[]).is_err());
    }

    #[test]
    fn parses_hex_and_blocks() {
        assert_eq!(
            parse_record_hex("0x0102030405060708").expect("hex"),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert!(parse_record_hex("0102").is_err());
        assert_eq!(parse_blocks_list("all").expect("all").len(), 10);
        assert_eq!(parse_blocks_list("2, 0").expect("list"), vec![2, 0]);
        assert!(parse_blocks_list("2,2").is_err());
        assert!(parse_blocks_list("10").is_err());
    }
}
