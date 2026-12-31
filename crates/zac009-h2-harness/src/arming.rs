//! Explicit test-only arming gate.
//!
//! The harness refuses to emit any `A1` write frame unless the caller
//! supplies the single-run arming token ([`ARM_TOKEN`]). This token is a
//! *test* arming concept for the offline emulator only: it is **not** owner
//! authorization for H2 on real hardware (which remains `NOT_REQUESTED`
//! and would require a separate, explicit authorization recorded in
//! `docs/architecture/q2-h2-write-validation-plan.md`).

/// The exact test-only arming token required to run the offline harness.
pub const ARM_TOKEN: &str = "OFFLINE-EMULATOR-H2-VALIDATION";

/// Arming state for one harness run. Default is *disarmed* (fail-closed).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HarnessArming {
    armed: bool,
    label: Option<String>,
}

impl HarnessArming {
    /// Disarmed state (the default). The harness refuses to run.
    #[must_use]
    pub const fn disarmed() -> Self {
        Self {
            armed: false,
            label: None,
        }
    }

    /// Grant the test-only arming token for this single run.
    ///
    /// Only the exact [`ARM_TOKEN`] arms the harness; any other value
    /// leaves it disarmed.
    #[must_use]
    pub fn grant_from_token(token: Option<&str>) -> Self {
        match token {
            Some(value) if value == ARM_TOKEN => Self::grant_test_token(),
            _ => Self::disarmed(),
        }
    }

    /// Arm for the offline emulator suite (tests / binary `--arm` flag).
    #[must_use]
    pub fn grant_test_token() -> Self {
        Self {
            armed: true,
            label: Some("offline-emulator-test-only".to_owned()),
        }
    }

    /// Whether this run is armed.
    #[must_use]
    pub const fn is_armed(&self) -> bool {
        self.armed
    }

    /// Arming label recorded in evidence (`null` when disarmed).
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_wrong_tokens_stay_disarmed() {
        assert!(!HarnessArming::default().is_armed());
        assert!(!HarnessArming::disarmed().is_armed());
        assert!(!HarnessArming::grant_from_token(None).is_armed());
        assert!(!HarnessArming::grant_from_token(Some("")).is_armed());
        assert!(!HarnessArming::grant_from_token(Some("H2")).is_armed());
        assert!(
            !HarnessArming::grant_from_token(Some("offline-emulator-h2-validation")).is_armed()
        );
    }

    #[test]
    fn exact_token_arms_test_only() {
        let arming = HarnessArming::grant_from_token(Some(ARM_TOKEN));
        assert!(arming.is_armed());
        assert_eq!(arming.label(), Some("offline-emulator-test-only"));
    }
}
