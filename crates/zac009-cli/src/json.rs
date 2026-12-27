//! Minimal dependency-free JSON value, builder helpers and deterministic
//! encoder used for every CLI stdout document.

use std::fmt::Write as _;

/// Owned JSON value preserving insertion order for objects.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u64),
    Float(f64),
    Str(String),
    Array(Vec<Self>),
    Object(Vec<(String, Self)>),
}

impl Json {
    /// Construct an object from owned key/value pairs.
    #[must_use]
    pub const fn object(entries: Vec<(String, Self)>) -> Self {
        Self::Object(entries)
    }

    /// Construct an array.
    #[must_use]
    pub const fn array(entries: Vec<Self>) -> Self {
        Self::Array(entries)
    }

    /// Insert or replace a key on an object value.
    pub fn insert(&mut self, key: impl Into<String>, value: Self) {
        let key = key.into();
        if let Self::Object(entries) = self {
            if let Some(existing) = entries.iter_mut().find(|(name, _)| *name == key) {
                existing.1 = value;
            } else {
                entries.push((key, value));
            }
        }
    }

    /// Render compact or pretty-printed JSON without a trailing newline.
    #[must_use]
    pub fn render(&self, pretty: bool) -> String {
        let mut out = String::new();
        write_value(self, &mut out, pretty, 0);
        out
    }

    /// Convert a finite `f64` to a JSON number; non-finite becomes `null`.
    #[must_use]
    pub fn number(value: f64) -> Self {
        if value.is_finite() {
            Self::Float(value)
        } else {
            Self::Null
        }
    }
}

/// Construct a JSON object from literal string keys.
#[must_use]
pub fn obj<const N: usize>(entries: [(&str, Json); N]) -> Json {
    Json::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// Construct a JSON array from owned values.
#[must_use]
pub fn arr(entries: Vec<Json>) -> Json {
    Json::Array(entries)
}

impl From<&str> for Json {
    fn from(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

impl From<String> for Json {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl From<bool> for Json {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<u8> for Json {
    fn from(value: u8) -> Self {
        Self::Uint(u64::from(value))
    }
}

impl From<u16> for Json {
    fn from(value: u16) -> Self {
        Self::Uint(u64::from(value))
    }
}

impl From<u32> for Json {
    fn from(value: u32) -> Self {
        Self::Uint(u64::from(value))
    }
}

impl From<u64> for Json {
    fn from(value: u64) -> Self {
        Self::Uint(value)
    }
}

impl From<usize> for Json {
    fn from(value: usize) -> Self {
        Self::Uint(u64::try_from(value).unwrap_or(u64::MAX))
    }
}

impl From<i32> for Json {
    fn from(value: i32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<i64> for Json {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<f64> for Json {
    fn from(value: f64) -> Self {
        Self::number(value)
    }
}

impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

fn write_value(value: &Json, out: &mut String, pretty: bool, indent: usize) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Json::Int(value) => {
            let _ = write!(out, "{value}");
        }
        Json::Uint(value) => {
            let _ = write!(out, "{value}");
        }
        Json::Float(value) => {
            if value.is_finite() {
                // Debug formatting keeps a decimal point and emits valid JSON
                // number syntax for finite f64 values.
                let _ = write!(out, "{value:?}");
            } else {
                out.push_str("null");
            }
        }
        Json::Str(text) => write_string(text, out),
        Json::Array(entries) => {
            if entries.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (index, entry) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, indent + 1);
                }
                write_value(entry, out, pretty, indent + 1);
            }
            if pretty {
                out.push('\n');
                push_indent(out, indent);
            }
            out.push(']');
        }
        Json::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (index, (key, entry)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, indent + 1);
                }
                write_string(key, out);
                if pretty {
                    out.push_str(": ");
                } else {
                    out.push(':');
                }
                write_value(entry, out, pretty, indent + 1);
            }
            if pretty {
                out.push('\n');
                push_indent(out, indent);
            }
            out.push('}');
        }
    }
}

fn push_indent(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_compact_and_pretty_json() {
        let value = obj([
            ("ok", true.into()),
            ("null", Json::Null),
            ("text", "a\"b\n".into()),
            ("list", arr(vec![1_u8.into(), 2_u8.into()])),
            ("frac", 1.5.into()),
        ]);
        let compact = value.render(false);
        assert_eq!(
            compact,
            "{\"ok\":true,\"null\":null,\"text\":\"a\\\"b\\n\",\"list\":[1,2],\"frac\":1.5}"
        );
        let pretty = value.render(true);
        assert!(pretty.contains("\n  \"ok\": true,"));
        assert!(pretty.ends_with("\n}"));
    }

    #[test]
    fn non_finite_numbers_render_null() {
        assert_eq!(Json::from(f64::NAN).render(false), "null");
        assert_eq!(Json::from(f64::INFINITY).render(false), "null");
        assert_eq!(Json::from(0.0_f64).render(false), "0.0");
    }
}
