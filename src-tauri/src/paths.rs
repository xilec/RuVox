//! Per-user data root resolution.
//!
//! Layout (change `xdg-data-config-layout`, issue #222): history and audio
//! live under the **data root**, `config.json` under the **config root**.
//! Windows keeps both in the identifier dir; Linux follows XDG — data under
//! `XDG_DATA_HOME`, config under `XDG_CONFIG_HOME` — so cache cleaners cannot
//! destroy user history via the old `~/.cache/ruvox/` location.
//!
//! Windows layout note: the NSIS per-user installer puts the program into
//! `%LOCALAPPDATA%\<productName>` (`RuVox`), and the uninstaller's
//! "Delete the application data" checkbox removes
//! `%APPDATA%\<identifier>` and `%LOCALAPPDATA%\<identifier>`. Keeping app
//! data under the identifier dir keeps it out of the install dir and
//! makes the checkbox work with no NSIS customization (change
//! `2026-08-19-windows-data-dir`, issue #200).

use std::path::PathBuf;

/// Per-run data-root override for E2E tests (`RUVOX_DATA_DIR`).
///
/// All per-user state resolves through [`data_root`]: config, history, audio,
/// model bundles, logs and previews move together into the fresh directory an
/// E2E run provides. Unset (the normal case) every path stays exactly where it
/// was; this is not a new layer to configure, just one override at the source.
pub(crate) fn env_data_root() -> Option<PathBuf> {
    std::env::var_os("RUVOX_DATA_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Directory holding rotated log files under the E2E override. `None` means
/// the caller should use Tauri's platform log dir.
pub fn log_root() -> Option<PathBuf> {
    env_data_root().map(|root| root.join("logs"))
}

/// The actual directory holding ephemeral pronunciation previews under the
/// E2E override. `None` means the caller should use `<app cache>/preview`;
/// the startup sweep, the preview command and the mpv player all share this
/// one directory (callers must not append another `preview` segment).
pub fn preview_root() -> Option<PathBuf> {
    env_data_root().map(|root| root.join("preview"))
}

/// App data dir name on Windows — MUST equal `identifier` in
/// `tauri.conf.json`; the NSIS uninstaller deletes exactly this dir.
#[cfg(any(windows, test))]
const WINDOWS_DATA_DIR_NAME: &str = "com.ruvox.app";

/// Root for `history.json` and `audio/` (the per-user data root).
pub fn data_root() -> Option<PathBuf> {
    if let Some(root) = env_data_root() {
        return Some(root);
    }
    #[cfg(windows)]
    {
        Some(dirs::data_local_dir()?.join(WINDOWS_DATA_DIR_NAME))
    }
    #[cfg(not(windows))]
    {
        Some(dirs::data_local_dir()?.join("ruvox"))
    }
}

/// Root for `config.json`.
///
/// On Windows this is deliberately the same directory as [`data_root`]:
/// splitting config into Roaming would buy nothing (no cache-cleaner hazard)
/// and would touch the NSIS uninstaller contract.
pub fn config_root() -> Option<PathBuf> {
    if env_data_root().is_some() {
        return data_root();
    }
    #[cfg(windows)]
    {
        data_root()
    }
    #[cfg(not(windows))]
    {
        Some(dirs::config_dir()?.join("ruvox"))
    }
}

/// Legacy single-root layout (`~/.cache/ruvox/`) that builds before
/// `xdg-data-config-layout` used on Linux. `None` on Windows, which never had
/// a volatile-cache layout to migrate away from.
pub fn legacy_cache_root() -> Option<PathBuf> {
    // An isolated E2E profile must never inherit the real user's history:
    // migration would pull old data into the fresh run's directory.
    if env_data_root().is_some() {
        return None;
    }
    #[cfg(windows)]
    {
        None
    }
    #[cfg(not(windows))]
    {
        Some(dirs::cache_dir()?.join("ruvox"))
    }
}

/// Root for TTS model downloads (silero-native, TeraTTSv2 and GigaEdge bundles).
pub fn voices_root() -> Option<PathBuf> {
    Some(data_root()?.join("voices"))
}

/// User dictionary file (change `user-dictionary`): config root, alongside
/// `config.json` — user-authored knowledge, not generated data, so it must
/// survive cache cleanup and ride along with config backups.
pub fn dictionary_path() -> Option<PathBuf> {
    Some(config_root()?.join("user_dictionary.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The NSIS uninstaller's data-deletion checkbox targets the bundle
    /// identifier dir; pinning the constant to `tauri.conf.json` keeps the
    /// two from drifting apart.
    #[test]
    fn windows_data_dir_matches_bundle_identifier() {
        let conf = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json"))
            .expect("tauri.conf.json readable");
        let json: serde_json::Value = serde_json::from_str(&conf).expect("tauri.conf.json parses");
        assert_eq!(
            json["identifier"].as_str().unwrap(),
            WINDOWS_DATA_DIR_NAME,
            "tauri.conf.json identifier changed — update WINDOWS_DATA_DIR_NAME"
        );
    }

    #[test]
    #[cfg(not(windows))]
    fn unix_roots_keep_the_ruvox_dir_name() {
        // Guards against an accidental rename of the long-standing Linux
        // locations (~/.local/share/ruvox, ~/.config/ruvox,
        // ~/.local/share/ruvox/voices) — existing installs depend on them.
        assert!(data_root().unwrap().ends_with("ruvox"));
        assert!(config_root().unwrap().ends_with("ruvox"));
        let voices = voices_root().unwrap();
        assert!(voices.ends_with("voices"));
        assert!(voices.parent().unwrap().ends_with("ruvox"));
    }

    #[test]
    #[cfg(not(windows))]
    fn unix_data_and_config_roots_are_distinct_xdg_trees() {
        // The whole point of #222: config must not live next to volatile
        // data anymore, and neither may regress into ~/.cache.
        let data = data_root().unwrap();
        let config = config_root().unwrap();
        assert_ne!(data, config);
        assert!(!data.starts_with(dirs::cache_dir().expect("cache dir resolvable on linux")));
        assert!(!config.starts_with(dirs::cache_dir().expect("cache dir resolvable on linux")));
        // The legacy path still resolves for the migration source.
        assert!(
            legacy_cache_root()
                .expect("legacy cache root resolvable on linux")
                .ends_with("ruvox")
        );
    }

    #[test]
    fn dictionary_lives_in_config_root_under_its_own_name() {
        let dict = dictionary_path().expect("dictionary path resolvable");
        assert_eq!(dict.file_name().unwrap(), "user_dictionary.toml");
        assert_eq!(dict.parent(), config_root().as_deref());
    }
}
