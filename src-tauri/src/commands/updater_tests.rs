use super::updater_supported_with_flags;

// `cargo test` runs on Linux CI (the windows-build job is compile-only),
// so the Windows branch is pinned by a cfg-gated test for Windows
// runners and by compilation everywhere else.
#[test]
fn dev_variant_opt_out_disables_the_updater_on_every_platform() {
    assert!(!updater_supported_with_flags(
        Some(std::ffi::OsString::from("/opt/RuVox.AppImage")),
        true
    ));
    assert!(!updater_supported_with_flags(None, true));
}

#[test]
#[cfg(target_os = "linux")]
fn appimage_env_presence_decides_on_linux() {
    assert!(updater_supported_with_flags(
        Some(std::ffi::OsString::from("/opt/RuVox.AppImage")),
        false
    ));
    assert!(!updater_supported_with_flags(None, false));
}

#[test]
#[cfg(target_os = "windows")]
fn updater_is_always_supported_on_windows() {
    assert!(updater_supported_with_flags(None, false));
    assert!(updater_supported_with_flags(
        Some(std::ffi::OsString::from("C:\\apps\\RuVox.exe")),
        false
    ));
}
