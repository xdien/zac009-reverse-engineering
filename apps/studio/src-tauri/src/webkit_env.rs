//! Targeted WebKitGTK safe-environment re-exec for the AppImage on
//! Wayland + NVIDIA proprietary driver hosts.
//!
//! Known upstream crash: WebKitGTK's `SkiaGPUWorker` thread SIGSEGVs
//! (and earlier SIGABRT/SIGTRAP watchdog terminations) on Wayland with the
//! NVIDIA proprietary driver, surfacing as `WebProcess didn't exit as
//! expected` and a crash on ordinary UI navigation. The widely reported
//! workaround is to set both `WEBKIT_DISABLE_DMABUF_RENDERER=1` and
//! `WEBKIT_DISABLE_COMPOSITING_MODE=1` *before* WebKitGTK initialises.
//! This crate forbids `unsafe` (in edition 2024, mutating the process
//! environment is an unsafe operation),
//! so the variables can only be set for a fresh child process: re-exec the
//! current executable once, with the new environment, and propagate the
//! child's exit status.
//!
//! Gating is deliberately narrow — all four conditions must hold:
//! 1. Linux host detection comes from the caller (`cfg!(target_os = "linux")`).
//! 2. AppImage packaging: `APPIMAGE` or `APPDIR` present in the environment.
//! 3. Wayland session: `WAYLAND_DISPLAY` non-empty, or
//!    `XDG_SESSION_TYPE=wayland`.
//! 4. NVIDIA proprietary driver: `/proc/driver/nvidia/version` readable.
//!
//! Plus: not already re-exec'd (marker env), and any WebKit toggle the user
//! already set is respected (never overridden).
//! If any condition fails, startup proceeds exactly as before with no
//! environment change. If the re-exec itself fails, startup also proceeds
//! normally — the workaround must never brick the app.
//!
//! This is the *only* module in the crate allowed to spawn a process, and
//! it only ever spawns `std::env::current_exe()` (this binary itself) with
//! the original arguments. No shell, no network, no hardware access.

/// Marker set on the re-exec'd child so it never re-execs again.
pub const REEXEC_MARKER_ENV: &str = "ZAC_STUDIO_WEBKIT_SAFE_ENV_REEXEC";
/// WebKitGTK toggle: disable dmabuf renderer (NVIDIA/Wayland crash workaround).
pub const DMABUF_RENDERER_ENV: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
/// WebKitGTK toggle: disable compositing mode (NVIDIA/Wayland crash workaround).
pub const COMPOSITING_MODE_ENV: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";
/// Proprietary NVIDIA driver version file; present only with that driver.
pub const NVIDIA_VERSION_PATH: &str = "/proc/driver/nvidia/version";

/// Inputs for the pure re-exec decision. Keeping every probe injectable
/// (environment lookup + booleans) makes the decision unit-testable without
/// touching the real environment, filesystem, or GPU.
#[derive(Debug, Clone)]
pub struct WebkitEnvProbe {
    /// `cfg!(target_os = "linux")` at the call site.
    pub is_linux: bool,
    /// `APPIMAGE` env present and non-empty (AppImage runtime sets it).
    pub appimage_env: bool,
    /// `APPDIR` env present and non-empty (extracted `AppRun` sets it).
    pub appdir_env: bool,
    /// `WAYLAND_DISPLAY` present and non-empty.
    pub wayland_display: bool,
    /// `XDG_SESSION_TYPE` value, if any.
    pub xdg_session_type: Option<String>,
    /// `/proc/driver/nvidia/version` readable.
    pub nvidia_driver_present: bool,
    /// Marker env already set (this process is the re-exec'd child).
    pub already_reexeced: bool,
    /// User already set `WEBKIT_DISABLE_DMABUF_RENDERER` (any value).
    pub dmabuf_renderer_set: bool,
    /// User already set `WEBKIT_DISABLE_COMPOSITING_MODE` (any value).
    pub compositing_mode_set: bool,
}

/// Decision: the additional environment variables (name, value) to add for
/// the re-exec'd child, or empty when no re-exec should happen. Pure and
/// total — no I/O, no panics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebkitEnvDecision {
    /// `true` when the caller should re-exec itself with `env_additions`.
    pub reexec: bool,
    /// Variables to add (missing WebKit toggles plus the recursion marker).
    /// Empty iff `reexec` is false.
    pub env_additions: Vec<(&'static str, &'static str)>,
}

impl WebkitEnvDecision {
    fn none() -> Self {
        Self {
            reexec: false,
            env_additions: Vec::new(),
        }
    }
}

/// Pure decision.
///
/// Re-exec only on Linux + AppImage (`APPIMAGE` or `APPDIR`) + Wayland +
/// NVIDIA proprietary driver, unless already re-exec'd. User-provided
/// WebKit toggle values are respected; only missing ones are added (as
/// `1`), together with the recursion marker.
pub fn decide_webkit_env(probe: &WebkitEnvProbe) -> WebkitEnvDecision {
    if !probe.is_linux {
        return WebkitEnvDecision::none();
    }
    if !(probe.appimage_env || probe.appdir_env) {
        return WebkitEnvDecision::none();
    }
    let on_wayland = probe.wayland_display
        || probe
            .xdg_session_type
            .as_deref()
            .is_some_and(|value| value.eq_ignore_ascii_case("wayland"));
    if !on_wayland {
        return WebkitEnvDecision::none();
    }
    if !probe.nvidia_driver_present {
        return WebkitEnvDecision::none();
    }
    if probe.already_reexeced {
        return WebkitEnvDecision::none();
    }
    let mut additions = Vec::new();
    if !probe.dmabuf_renderer_set {
        additions.push((DMABUF_RENDERER_ENV, "1"));
    }
    if !probe.compositing_mode_set {
        additions.push((COMPOSITING_MODE_ENV, "1"));
    }
    additions.push((REEXEC_MARKER_ENV, "1"));
    WebkitEnvDecision {
        reexec: true,
        env_additions: additions,
    }
}

/// Snapshot the real process environment + NVIDIA probe into a
/// [`WebkitEnvProbe`]. Read-only: `std::env::var` and one metadata check.
#[cfg(target_os = "linux")]
pub fn probe_current_environment() -> WebkitEnvProbe {
    fn present(name: &str) -> bool {
        std::env::var_os(name).is_some_and(|value| !value.is_empty())
    }
    WebkitEnvProbe {
        is_linux: true,
        appimage_env: present("APPIMAGE"),
        appdir_env: present("APPDIR"),
        wayland_display: present("WAYLAND_DISPLAY"),
        xdg_session_type: std::env::var("XDG_SESSION_TYPE").ok(),
        // `Path::try_exists` (not `exists`) so permission/IO errors count
        // as "absent" rather than aborting startup.
        nvidia_driver_present: std::path::Path::new(NVIDIA_VERSION_PATH)
            .try_exists()
            .unwrap_or(false),
        already_reexeced: present(REEXEC_MARKER_ENV),
        dmabuf_renderer_set: std::env::var_os(DMABUF_RENDERER_ENV).is_some(),
        compositing_mode_set: std::env::var_os(COMPOSITING_MODE_ENV).is_some(),
    }
}

/// Probe used on non-Linux hosts: never triggers a re-exec.
#[cfg(not(target_os = "linux"))]
pub fn probe_current_environment() -> WebkitEnvProbe {
    WebkitEnvProbe {
        is_linux: false,
        appimage_env: false,
        appdir_env: false,
        wayland_display: false,
        xdg_session_type: None,
        nvidia_driver_present: false,
        already_reexeced: false,
        dmabuf_renderer_set: false,
        compositing_mode_set: false,
    }
}

/// Outcome of [`maybe_reexec_with_webkit_safe_env`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReexecOutcome {
    /// Condition not met (or this is already the re-exec'd child):
    /// continue startup in this process, unchanged.
    Proceed,
    /// Child ran and this process already exited with the child's status.
    /// Unreachable in practice (the function exits the process); kept so
    /// the type is exhaustive.
    Exited(i32),
}

/// If the pure decision says so, re-exec this binary with the added
/// environment and exit with the child's status. Must be called before
/// `tauri::Builder`/GTK/WebKit initialisation so WebKitGTK picks the
/// variables up in the child. On any failure (decision says no, exe path
/// unknown, spawn/wait error) returns [`ReexecOutcome::Proceed`] and logs
/// to stderr — startup is never bricked and nothing panics.
///
/// The child inherits the full parent environment plus only the additions
/// from the decision (user-set values therefore survive untouched), the
/// original arguments, and the current working directory.
pub fn maybe_reexec_with_webkit_safe_env() -> ReexecOutcome {
    let probe = probe_current_environment();
    let decision = decide_webkit_env(&probe);
    if !decision.reexec {
        return ReexecOutcome::Proceed;
    }
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            eprintln!(
                "ZAC Studio: cannot resolve current exe for WebKit safe-env \
                 re-exec ({error}); continuing without it"
            );
            return ReexecOutcome::Proceed;
        }
    };
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let mut command = std::process::Command::new(&exe);
    command.args(&args);
    for (name, value) in &decision.env_additions {
        command.env(name, value);
    }
    match command.status() {
        Ok(status) => {
            let code = status.code().unwrap_or(1);
            std::process::exit(code);
        }
        Err(error) => {
            eprintln!(
                "ZAC Studio: WebKit safe-env re-exec failed ({error}); \
                 continuing without it"
            );
            ReexecOutcome::Proceed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Baseline offence scene: Linux + AppImage + Wayland + NVIDIA, first run.
    fn offence_scene() -> WebkitEnvProbe {
        WebkitEnvProbe {
            is_linux: true,
            appimage_env: true,
            appdir_env: false,
            wayland_display: true,
            xdg_session_type: None,
            nvidia_driver_present: true,
            already_reexeced: false,
            dmabuf_renderer_set: false,
            compositing_mode_set: false,
        }
    }

    #[test]
    fn wayland_nvidia_appimage_returns_both_defaults_and_marker() {
        let decision = decide_webkit_env(&offence_scene());
        assert!(decision.reexec);
        assert_eq!(
            decision.env_additions,
            vec![
                ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
                ("WEBKIT_DISABLE_COMPOSITING_MODE", "1"),
                ("ZAC_STUDIO_WEBKIT_SAFE_ENV_REEXEC", "1"),
            ]
        );
    }

    #[test]
    fn appdir_alone_also_counts_as_appimage() {
        let mut probe = offence_scene();
        probe.appimage_env = false;
        probe.appdir_env = true;
        let decision = decide_webkit_env(&probe);
        assert!(decision.reexec);
        assert_eq!(decision.env_additions.len(), 3);
    }

    #[test]
    fn xdg_session_type_wayland_without_display_counts_as_wayland() {
        let mut probe = offence_scene();
        probe.wayland_display = false;
        probe.xdg_session_type = Some("wayland".to_string());
        assert!(decide_webkit_env(&probe).reexec);
    }

    #[test]
    fn x11_session_returns_none() {
        let mut probe = offence_scene();
        probe.wayland_display = false;
        probe.xdg_session_type = Some("x11".to_string());
        let decision = decide_webkit_env(&probe);
        assert!(!decision.reexec);
        assert!(decision.env_additions.is_empty());
    }

    #[test]
    fn no_wayland_signal_returns_none() {
        let mut probe = offence_scene();
        probe.wayland_display = false;
        probe.xdg_session_type = None;
        assert!(!decide_webkit_env(&probe).reexec);
    }

    #[test]
    fn no_nvidia_driver_returns_none() {
        let mut probe = offence_scene();
        probe.nvidia_driver_present = false;
        let decision = decide_webkit_env(&probe);
        assert!(!decision.reexec);
        assert!(decision.env_additions.is_empty());
    }

    #[test]
    fn non_appimage_returns_none() {
        let mut probe = offence_scene();
        probe.appimage_env = false;
        probe.appdir_env = false;
        assert!(!decide_webkit_env(&probe).reexec);
    }

    #[test]
    fn non_linux_returns_none() {
        let mut probe = offence_scene();
        probe.is_linux = false;
        assert!(!decide_webkit_env(&probe).reexec);
    }

    #[test]
    fn marker_prevents_recursion() {
        let mut probe = offence_scene();
        probe.already_reexeced = true;
        let decision = decide_webkit_env(&probe);
        assert!(!decision.reexec);
        assert!(decision.env_additions.is_empty());
    }

    #[test]
    fn user_set_dmabuf_value_is_respected_not_overridden() {
        let mut probe = offence_scene();
        probe.dmabuf_renderer_set = true;
        let decision = decide_webkit_env(&probe);
        assert!(decision.reexec);
        assert_eq!(
            decision.env_additions,
            vec![
                ("WEBKIT_DISABLE_COMPOSITING_MODE", "1"),
                ("ZAC_STUDIO_WEBKIT_SAFE_ENV_REEXEC", "1"),
            ]
        );
    }

    #[test]
    fn user_set_both_values_respected_marker_still_added() {
        let mut probe = offence_scene();
        probe.dmabuf_renderer_set = true;
        probe.compositing_mode_set = true;
        let decision = decide_webkit_env(&probe);
        // Values are already correct, but the child must still be marked
        // so it does not re-decide; only the marker is added.
        assert!(decision.reexec);
        assert_eq!(
            decision.env_additions,
            vec![("ZAC_STUDIO_WEBKIT_SAFE_ENV_REEXEC", "1")]
        );
    }
}
