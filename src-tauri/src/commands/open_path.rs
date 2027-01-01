//! File-manager commands: open a folder and reveal a file in the system file
//! manager. Split out of `mod.rs` along the domain seam like `export.rs`.
//!
//! The Tauri opener plugin's `reveal_item_in_dir` is a blocking command that
//! calls `zbus::blocking::Connection::session()` on Linux; with zbus' `tokio`
//! feature that panics with `Cannot start a runtime from within a runtime`
//! when invoked from our tokio runtime, leaving the button silent. These
//! commands do the D-Bus call with the async zbus API directly on Linux
//! (FileManager1.ShowFolders / ShowItems) and fall back to the opener plugin
//! on a blocking thread for openers that do not speak D-Bus.

use std::path::{Path, PathBuf};

use super::*;

/// Error code reported when the folder could not be opened.
const OPEN_FOLDER_FAILED: &str = "open.folder_failed";
/// Error code reported when the file could not be revealed.
const REVEAL_FAILED: &str = "open.reveal_failed";

/// Linux `org.freedesktop.FileManager1` proxy: the standard interface file
/// managers implement for opening folders and revealing items (Dolphin,
/// Nautilus, Thunar, Nemo, ...).
#[cfg(target_os = "linux")]
#[zbus::proxy(
    interface = "org.freedesktop.FileManager1",
    default_service = "org.freedesktop.FileManager1",
    default_path = "/org/freedesktop/FileManager1",
    gen_blocking = false
)]
trait FileManager1 {
    #[zbus(name = "ShowFolders")]
    async fn show_folders(&self, uris: Vec<&str>, startup_id: &str) -> zbus::Result<()>;

    #[zbus(name = "ShowItems")]
    async fn show_items(&self, uris: Vec<&str>, startup_id: &str) -> zbus::Result<()>;
}

/// Convert an absolute path to a `file://` URI for D-Bus.
#[cfg(any(target_os = "linux", test))]
fn file_uri(path: &Path) -> CmdResult<String> {
    tauri::Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|_| {
            CommandError::internal(OPEN_FOLDER_FAILED, vec![]).with_message(format!(
                "path cannot be converted to a file URI: {}",
                path.display()
            ))
        })
}

/// Verify `path` is absolute and exists, classifying failures as `not_found`.
/// Both commands reject empty, relative or vanished paths before any desktop
/// call, so the frontend gets a typed error for a stale path rather than a
/// silent file-manager no-op.
fn existing_path(path: &str, code: &str) -> CmdResult<PathBuf> {
    let path = PathBuf::from(path);
    if path.as_os_str().is_empty() {
        return Err(CommandError::not_found(code, vec![]).with_message("empty path"));
    }
    if !path.is_absolute() {
        return Err(CommandError::not_found(code, vec![])
            .with_message(format!("path must be absolute: {}", path.display())));
    }
    std::fs::metadata(&path).map_err(|e| {
        CommandError::not_found(code, vec![]).with_message(format!("{}: {e}", path.display()))
    })?;
    Ok(path)
}

/// Run the path check on a blocking thread.
async fn checked_path(path: String, code: &'static str) -> CmdResult<PathBuf> {
    tokio::task::spawn_blocking(move || existing_path(&path, code))
        .await
        .map_err(|e| {
            CommandError::internal(code, vec![])
                .with_message(format!("path check task failed: {e}"))
        })?
}

/// Open `path` with the opener plugin on a blocking thread. The opener
/// spawns a launcher, so it must stay off the async runtime's workers.
async fn open_via_opener(path: PathBuf, code: &'static str) -> CmdResult<()> {
    tokio::task::spawn_blocking(move || tauri_plugin_opener::open_path(&path, None::<&str>))
        .await
        .map_err(|e| {
            CommandError::internal(code, vec![]).with_message(format!("opener task failed: {e}"))
        })?
        .map_err(|e| CommandError::internal(code, vec![]).with_message(e.to_string()))
}

/// Open a folder in the OS file manager.
///
/// On Linux the folder is opened with `FileManager1.ShowFolders` over the async
/// zbus API; when no manager answers, falls back to the opener plugin on a
/// blocking thread. The path must exist: an unreadable folder (for example a
/// fresh profile whose `history.json` has not been written yet) fails with
/// `not_found`/`open.folder_failed` instead of a file-manager error.
#[tauri::command]
pub async fn open_folder(path: String) -> CmdResult<()> {
    let path = checked_path(path, OPEN_FOLDER_FAILED).await?;
    #[cfg(target_os = "linux")]
    match show_via_filemanager1(&path, false).await {
        Ok(()) => return Ok(()),
        Err(e) => debug!(%e, "FileManager1.ShowFolders failed; falling back to opener"),
    }
    open_via_opener(path, OPEN_FOLDER_FAILED).await
}

/// Reveal a file (or folder) in the OS file manager with the item selected.
///
/// On Linux the item is selected with `FileManager1.ShowItems` over the async
/// zbus API; when no manager answers, falls back to opening the containing
/// folder with the opener plugin. The path must exist.
#[tauri::command]
pub async fn reveal_path(path: String) -> CmdResult<()> {
    let path = checked_path(path, REVEAL_FAILED).await?;
    #[cfg(target_os = "linux")]
    match show_via_filemanager1(&path, true).await {
        Ok(()) => return Ok(()),
        Err(e) => debug!(%e, "FileManager1.ShowItems failed; falling back to opener"),
    }
    #[cfg(target_os = "linux")]
    {
        // `reveal_item_in_dir` uses a blocking D-Bus connection that panics
        // inside our tokio runtime, so the fallback opens the containing
        // folder instead (the same behavior the plugin's portal fallback had).
        let open_target = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or(path);
        open_via_opener(open_target, REVEAL_FAILED).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        tokio::task::spawn_blocking(move || tauri_plugin_opener::reveal_item_in_dir(&path))
            .await
            .map_err(|e| {
                CommandError::internal(REVEAL_FAILED, vec![])
                    .with_message(format!("reveal task failed: {e}"))
            })?
            .map_err(|e| CommandError::internal(REVEAL_FAILED, vec![]).with_message(e.to_string()))
    }
}

/// Open or reveal `path` through `org.freedesktop.FileManager1`. `reveal`
/// picks `ShowItems` (parent folder, item selected) over `ShowFolders` (the
/// folder itself).
#[cfg(target_os = "linux")]
async fn show_via_filemanager1(path: &Path, reveal: bool) -> zbus::Result<()> {
    let uri = file_uri(path).map_err(|e| zbus::Error::Failure(e.to_string()))?;
    let conn = zbus::Connection::session().await?;
    let proxy = FileManager1Proxy::new(&conn).await?;
    if reveal {
        proxy.show_items(vec![uri.as_str()], "").await
    } else {
        proxy.show_folders(vec![uri.as_str()], "").await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uri_encodes_spaces_and_cyrillic() {
        let path = Path::new("/tmp/папка с логами").to_path_buf();
        let uri = file_uri(&path).unwrap();
        assert!(uri.starts_with("file:///"), "{uri}");
        assert!(uri.contains("%20"), "{uri}");
        assert!(!uri.contains(' '), "{uri}");
    }

    #[test]
    fn existing_path_rejects_empty_relative_and_missing_paths() {
        let empty = existing_path("", OPEN_FOLDER_FAILED).unwrap_err();
        assert_eq!(
            serde_json::to_value(&empty).unwrap(),
            json!({
                "type": "not_found",
                "code": "open.folder_failed",
                "message": "empty path"
            })
        );
        let relative = existing_path("report.txt", REVEAL_FAILED).unwrap_err();
        let wire = serde_json::to_value(&relative).unwrap();
        assert_eq!(wire["type"], "not_found");
        assert_eq!(wire["code"], "open.reveal_failed");
        assert!(
            wire["message"]
                .as_str()
                .unwrap()
                .contains("path must be absolute")
        );
        let missing = existing_path("/definitely/not/here/ruvox", REVEAL_FAILED).unwrap_err();
        let wire = serde_json::to_value(&missing).unwrap();
        assert_eq!(wire["type"], "not_found");
        assert_eq!(wire["code"], "open.reveal_failed");
        assert!(
            wire["message"]
                .as_str()
                .unwrap()
                .contains("/definitely/not/here/ruvox")
        );
    }

    #[test]
    fn existing_path_accepts_existing_dir_and_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.json");
        std::fs::write(&file, b"[]").unwrap();
        assert!(existing_path(dir.path().to_str().unwrap(), OPEN_FOLDER_FAILED).is_ok());
        assert!(existing_path(file.to_str().unwrap(), REVEAL_FAILED).is_ok());
    }

    /// Both commands travel the real IPC path and reject a missing path with a
    /// typed error before any desktop/D-Bus call, pinning their registration
    /// in `invoke_handler!` too.
    #[tokio::test(flavor = "multi_thread")]
    async fn folder_and_reveal_commands_over_ipc_reject_a_missing_path() {
        let t = crate::test_support::build_test_app();
        let webview = tauri::WebviewWindowBuilder::new(&t.app, "main", Default::default())
            .build()
            .expect("mock webview window");

        for (cmd, expected_code) in [
            ("open_folder", "open.folder_failed"),
            ("reveal_path", "open.reveal_failed"),
        ] {
            let res = tauri::test::get_ipc_response(
                &webview,
                tauri::webview::InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: if cfg!(any(windows, target_os = "android")) {
                        "http://tauri.localhost"
                    } else {
                        "tauri://localhost"
                    }
                    .parse()
                    .unwrap(),
                    body: tauri::ipc::InvokeBody::Json(
                        json!({ "path": "/definitely/not/here/ruvox" }),
                    ),
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.to_string(),
                },
            );
            let err = res.expect_err("missing path must fail");
            assert_eq!(err["type"], "not_found", "{cmd}");
            assert_eq!(err["code"], expected_code, "{cmd}");
        }
    }
}
