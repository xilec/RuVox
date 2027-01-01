//! Development variant marker (`RUVOX_VARIANT`).
//!
//! A dev variant is one of several concurrent test builds started by
//! `scripts/dev-variant.sh`: it gets its own data root (`RUVOX_DATA_DIR`),
//! its own Vite port and its own Tauri identifier. This module owns the
//! process-level marks the backend adds on top of that isolation: the window
//! title suffix, the rotated log file name and the updater opt-out. A normal
//! run (the variable is unset) behaves exactly as before.

use std::ffi::OsStr;

/// Env var carrying the variant name. Set by the dev-variant launcher.
pub const VARIANT_ENV: &str = "RUVOX_VARIANT";

/// Env var carrying the branch or worktree label the variant runs from.
pub const CONTEXT_ENV: &str = "RUVOX_VARIANT_CONTEXT";

/// Env var that turns the self-updater off in a dev variant. Any non-empty
/// value except `0` disables it.
pub const DISABLE_UPDATER_ENV: &str = "RUVOX_DISABLE_UPDATER";

const MAX_VARIANT_CHARS: usize = 40;
const MAX_CONTEXT_CHARS: usize = 60;

fn sanitize_label(raw: Option<&str>, max_chars: usize, extra: &[char]) -> Option<String> {
    let raw = raw?;
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || extra.contains(&c) {
                c
            } else {
                '-'
            }
        })
        .take(max_chars)
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '-' || extra.contains(&c));
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Sanitize a raw variant name for use in a log file name: keep ASCII
/// alphanumerics, `-` and `_`, replace everything else with a hyphen, trim
/// hyphens from both ends and cap the length. A dot is deliberately excluded:
/// `tauri-plugin-log` builds the file path with `with_extension("log")`, so a
/// dot would truncate the name. Returns `None` when nothing usable remains so
/// an empty/whitespace value stays a normal run.
pub(crate) fn sanitize_variant(raw: Option<&str>) -> Option<String> {
    sanitize_label(raw, MAX_VARIANT_CHARS, &[])
}

/// Sanitize a branch or worktree label for the window title: like the variant
/// name but also keeps `/` and `.` so `feat/foo` and `v1.2` stay readable.
pub(crate) fn sanitize_context(raw: Option<&str>) -> Option<String> {
    sanitize_label(raw, MAX_CONTEXT_CHARS, &['/', '.'])
}

/// Main-window title for a dev variant: `RuVox — <variant> · <context>`, or
/// `RuVox — <variant>` without a branch/worktree label. Returns `None` for a
/// normal run so the configured title stays untouched.
pub fn window_title_from(variant: Option<&str>, context: Option<&str>) -> Option<String> {
    let variant = sanitize_variant(variant)?;
    Some(match sanitize_context(context) {
        Some(context) => format!("RuVox — {variant} · {context}"),
        None => format!("RuVox — {variant}"),
    })
}

pub fn window_title() -> Option<String> {
    let variant = std::env::var(VARIANT_ENV).ok();
    let context = std::env::var(CONTEXT_ENV).ok();
    window_title_from(variant.as_deref(), context.as_deref())
}

/// The current variant name, or `None` when running normally.
pub fn current_variant() -> Option<String> {
    let raw = std::env::var(VARIANT_ENV).ok();
    sanitize_variant(raw.as_deref())
}

/// Log file name for the variant (`RuVox-<variant>`), `None` for a normal run.
pub fn log_file_name_from(variant: Option<&str>) -> Option<String> {
    sanitize_variant(variant).map(|variant| format!("RuVox-{variant}"))
}

pub fn log_file_name() -> Option<String> {
    let raw = std::env::var(VARIANT_ENV).ok();
    log_file_name_from(raw.as_deref())
}

/// Whether a raw `RUVOX_DISABLE_UPDATER` value disables the updater.
pub(crate) fn updater_disabled_from(raw: Option<&OsStr>) -> bool {
    let Some(raw) = raw else { return false };
    let value = raw.to_string_lossy();
    let value = value.trim();
    !value.is_empty() && value != "0"
}

pub fn updater_disabled() -> bool {
    let raw = std::env::var_os(DISABLE_UPDATER_ENV);
    updater_disabled_from(raw.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_run_keeps_the_default_log_file() {
        assert_eq!(log_file_name_from(None), None);
        assert_eq!(log_file_name_from(Some("")), None);
        assert_eq!(log_file_name_from(Some("   ")), None);
    }

    #[test]
    fn named_variant_prefixes_the_log_file() {
        assert_eq!(
            log_file_name_from(Some("agent-foo")),
            Some("RuVox-agent-foo".to_string())
        );
    }

    #[test]
    fn sanitize_variant_neutralises_paths_and_whitespace() {
        assert_eq!(
            sanitize_variant(Some(" agent foo/../bar ")),
            Some("agent-foo----bar".to_string())
        );
        assert_eq!(sanitize_variant(Some("---")), None);
        assert_eq!(
            sanitize_variant(Some(&"x".repeat(80))).unwrap().len(),
            MAX_VARIANT_CHARS
        );
    }

    #[test]
    fn variant_names_never_carry_a_dot_into_the_log_path() {
        assert_eq!(
            log_file_name_from(Some("agent.foo")),
            Some("RuVox-agent-foo".to_string())
        );
        assert_eq!(
            sanitize_context(Some("feat/dev-run-variants")),
            Some("feat/dev-run-variants".to_string())
        );
    }

    #[test]
    fn window_title_marks_the_variant_and_context() {
        assert_eq!(window_title_from(None, None), None);
        assert_eq!(
            window_title_from(Some("demo"), None),
            Some("RuVox — demo".to_string())
        );
        assert_eq!(
            window_title_from(Some("demo"), Some("feat/dev-run-variants")),
            Some("RuVox — demo · feat/dev-run-variants".to_string())
        );
        assert_eq!(
            window_title_from(Some("demo"), Some("  ")),
            Some("RuVox — demo".to_string())
        );
    }

    #[test]
    fn updater_opt_out_accepts_any_nonzero_value() {
        assert!(!updater_disabled_from(None));
        assert!(!updater_disabled_from(Some(OsStr::new(""))));
        assert!(!updater_disabled_from(Some(OsStr::new("0"))));
        assert!(updater_disabled_from(Some(OsStr::new("1"))));
        assert!(updater_disabled_from(Some(OsStr::new("yes"))));
    }
}
