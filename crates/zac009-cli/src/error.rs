//! Stable CLI exit codes and structured error envelope.

use crate::json::{Json, obj};

/// Successful command execution (including negative diff/validation results).
pub const EXIT_OK: u8 = 0;
/// Negative result: `diff` found differences or `validate-preset` is invalid.
pub const EXIT_NEGATIVE: u8 = 1;
/// Usage / argument error.
pub const EXIT_USAGE: u8 = 2;
/// Protocol, transport, session, I/O or snapshot decode/encode error.
pub const EXIT_PROTOCOL: u8 = 3;
/// Safety, policy, confirmation, stale-plan or readback refusal.
pub const EXIT_POLICY: u8 = 4;
/// Unsupported transport or feature (for example `--transport usb`).
pub const EXIT_UNSUPPORTED: u8 = 5;

/// Structured error rendered as JSON on stdout with a nonzero exit code.
///
/// Error envelopes carry a transport discriminator that reflects whether an
/// in-memory simulator session actually ran:
/// - `simulated: false`, `transport: "none"` for usage errors (`--transport`
///   argument errors, unknown options/commands), unsupported `--transport usb`
///   (which exits before any transport exists; `requested_transport: "usb"`
///   stays in `error`), offline-command errors and pre-session fixture/snapshot
///   load errors.
/// - `simulated: true`, `transport: "simulator"` for errors from in-memory
///   simulator session/protocol/plan/apply/scenario operations.
#[derive(Debug, Clone)]
pub struct CliError {
    pub exit: u8,
    pub code: String,
    pub message: String,
    pub details: Option<Json>,
    pub simulated: bool,
    pub transport: &'static str,
}

impl CliError {
    fn new(exit: u8, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            exit,
            code: code.into(),
            message: message.into(),
            details: None,
            simulated: false,
            transport: "none",
        }
    }

    /// Build a usage/argument error (exit 2).
    pub fn usage(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(EXIT_USAGE, code, message)
    }

    /// Build a protocol/transport/session/I/O/snapshot error (exit 3).
    pub fn protocol(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(EXIT_PROTOCOL, code, message)
    }

    /// Build a safety/policy/confirmation/readback refusal (exit 4).
    pub fn policy(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(EXIT_POLICY, code, message)
    }

    /// Build an unsupported transport/feature error (exit 5).
    pub fn unsupported(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(EXIT_UNSUPPORTED, code, message)
    }

    /// Mark this error as originating from an in-memory simulator session, so
    /// the envelope reports `simulated: true`, `transport: "simulator"`.
    #[must_use]
    pub fn in_simulator(mut self) -> Self {
        self.simulated = true;
        self.transport = "simulator";
        self
    }

    /// Attach one detail key/value to the structured `error` object.
    #[must_use]
    pub fn with_detail(mut self, key: &str, value: Json) -> Self {
        let object = self.details.get_or_insert_with(|| obj([]));
        object.insert(key, value);
        self
    }

    /// Render the error envelope.
    #[must_use]
    pub fn to_json(&self) -> Json {
        let mut error_entries = vec![
            ("code".to_owned(), Json::from(self.code.as_str())),
            ("message".to_owned(), Json::from(self.message.as_str())),
            ("exit_code".to_owned(), Json::from(self.exit)),
        ];
        if let Some(Json::Object(details)) = &self.details {
            for (key, value) in details {
                if !error_entries.iter().any(|(name, _)| name == key) {
                    error_entries.push((key.clone(), value.clone()));
                }
            }
        }
        obj([
            ("ok", false.into()),
            ("simulated", self.simulated.into()),
            ("transport", self.transport.into()),
            ("error", Json::Object(error_entries)),
        ])
    }
}
