//! `RUVOX_DATA_DIR` isolation tests.
//!
//! A dedicated test binary keeps the environment mutation away from the lib
//! tests, which resolve the default per-user roots concurrently.

use ruvox_tauri_lib::paths;
use ruvox_tauri_lib::storage::schema::UIConfig;
use ruvox_tauri_lib::storage::service::StorageService;

/// One override moves config, storage, bundles, logs and previews into the
/// same fresh root; with the variable unset the platform roots are restored.
#[test]
fn data_dir_override_moves_every_user_root() {
    let temp = tempfile::TempDir::new().expect("isolated data dir");
    let root = temp.path().to_path_buf();

    // SAFETY: this binary runs a single test, so nothing reads the roots while
    // the override is set, and it is removed before the test returns.
    unsafe { std::env::set_var("RUVOX_DATA_DIR", &root) };

    assert_eq!(paths::data_root(), Some(root.clone()));
    assert_eq!(paths::config_root(), Some(root.clone()));
    assert_eq!(paths::voices_root(), Some(root.join("voices")));
    assert_eq!(
        paths::dictionary_path(),
        Some(root.join("user_dictionary.toml"))
    );
    assert_eq!(paths::log_root(), Some(root.join("logs")));
    assert_eq!(paths::preview_root(), Some(root.join("preview")));
    assert_eq!(paths::legacy_cache_root(), None);

    // The production storage consumer must actually resolve through the
    // override: history/audio live in the root and config.json is written
    // there, not in the developer's real config directory.
    let storage = StorageService::new().expect("storage with data-dir override");
    assert_eq!(storage.data_dir(), root.as_path());
    storage
        .save_config(&UIConfig::default())
        .expect("config save under the override");
    assert!(
        root.join("audio").is_dir(),
        "audio dir not created under override"
    );
    assert!(
        root.join("config.json").is_file(),
        "config.json not written under override"
    );

    unsafe { std::env::remove_var("RUVOX_DATA_DIR") };

    assert_ne!(paths::data_root(), Some(root.clone()));
    assert_eq!(paths::log_root(), None);
    assert_eq!(paths::preview_root(), None);
    assert!(paths::voices_root().unwrap().ends_with("voices"));
}
