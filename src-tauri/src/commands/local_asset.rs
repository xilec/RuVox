//! Local document assets (text-display spec): prepare a per-entry folder of
//! source snapshot + referenced images, and serve images back to the viewer.
//!
//! The webview only ever sends an entry id and the authored URL. All path
//! decisions are made here, so invoke arguments cannot become a file reader.

use std::collections::HashSet;
use std::path::{Component, Path};
use std::sync::Arc;

use base64::Engine as _;
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;
use crate::storage::schema::{AssetManifest, AssetRecord, EntryAssets, ImportAssetMode};
use crate::storage::service::StorageService;

use super::{CmdResult, CommandError, MAX_IMAGE_BYTES};

fn invalid_path() -> CommandError {
    CommandError::internal("image.local_invalid_path", vec![])
}

/// Whether a URL names a local resource (not http(s), data:, blob:, etc.).
pub(crate) fn is_local_ref(url: &str) -> bool {
    if url.is_empty() || url.starts_with("//") {
        return false;
    }
    let scheme = url.split_once(':').map(|(prefix, _)| prefix);
    scheme.is_none_or(|s| {
        !s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            || !s
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// Turn a document URL into a filesystem path: drop angle brackets, query
/// and fragment, and decode percent escapes. Editors emit all three forms.
fn normalize_ref(url: &str) -> String {
    let mut value = url.trim();
    if value.len() >= 2 && value.starts_with('<') && value.ends_with('>') {
        value = &value[1..value.len() - 1];
    }
    value = value.split(['?', '#']).next().unwrap_or(value);
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &value[i + 1..i + 3];
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                decoded.push(byte);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// Collect local image URLs from Markdown `![alt](url)` and HTML `src="url"`
/// markup, de-duplicated in document order. A Markdown title after whitespace
/// is not part of the URL.
pub(crate) fn image_refs(text: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let mut seen = HashSet::new();
    let bytes = text.as_bytes();

    for (i, _) in text.char_indices() {
        if bytes[i..].starts_with(b"](") {
            let before = &text[..i];
            if let Some(open) = before.rfind("![")
                && !before[open + 2..].contains(']')
            {
                let rest = &text[i + 2..];
                if let Some(end) = rest.find(')') {
                    let raw = rest[..end].trim();
                    let url = if raw.starts_with('<') {
                        raw.split_once('>')
                            .map(|(inner, _)| &inner[1..])
                            .unwrap_or(raw)
                    } else {
                        raw.split_whitespace().next().unwrap_or_default()
                    }
                    .trim_matches(|c| c == '\'' || c == '"');
                    if is_local_ref(url) && seen.insert(url.to_string()) {
                        refs.push(url.to_string());
                    }
                }
            }
        }
        if bytes[i..].starts_with(b"src") {
            let Some(rest) = text[i + 3..].trim_start().strip_prefix('=') else {
                continue;
            };
            let rest = rest.trim_start();
            let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'');
            let url = if let Some(quote) = quote {
                let after = &rest[quote.len_utf8()..];
                after.find(quote).map(|end| &after[..end])
            } else {
                let end = rest
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(rest.len());
                Some(rest[..end].trim_start_matches('<').trim_end_matches('>'))
            };
            if let Some(url) = url
                && is_local_ref(url)
                && seen.insert(url.to_string())
            {
                refs.push(url.to_string());
            }
        }
    }
    refs
}

pub(crate) fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => Some("image/png"),
        Ok(image::ImageFormat::Jpeg) => Some("image/jpeg"),
        Ok(image::ImageFormat::Gif) => Some("image/gif"),
        Ok(image::ImageFormat::WebP) => Some("image/webp"),
        _ => None,
    }
}

fn extension(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "png",
    }
}

fn data_uri(bytes: Vec<u8>) -> CmdResult<String> {
    let mime = sniff_mime(&bytes)
        .ok_or_else(|| CommandError::internal("image.local_not_image", vec![]))?;
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn read_image_file(path: &Path) -> CmdResult<String> {
    let len = std::fs::metadata(path)
        .map_err(|e| {
            CommandError::internal("image.local_read_failed", vec![]).with_message(e.to_string())
        })?
        .len();
    if len > MAX_IMAGE_BYTES as u64 {
        return Err(CommandError::internal(
            "image.too_large",
            vec![len.to_string(), MAX_IMAGE_BYTES.to_string()],
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| {
        CommandError::internal("image.local_read_failed", vec![]).with_message(e.to_string())
    })?;
    data_uri(bytes)
}

/// Resolve one authored URL against the source file's directory for
/// absolute-mode reads. Ordinary components only, canonical containment,
/// symlink escape rejected.
pub(crate) fn absolute_image_uri(source_path: &str, relative_path: &str) -> CmdResult<String> {
    let source = Path::new(source_path);
    if !source.is_absolute() || !source.is_file() {
        return Err(invalid_path());
    }
    let base_dir = source
        .canonicalize()
        .map_err(|_| invalid_path())?
        .parent()
        .ok_or_else(invalid_path)?
        .to_path_buf();
    let relative = Path::new(relative_path);
    if relative_path.is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(invalid_path());
    }
    let target = base_dir.join(relative);
    let canonical = target.canonicalize().map_err(|_| {
        CommandError::internal("image.local_not_found", vec![relative_path.to_string()])
    })?;
    if !canonical.starts_with(&base_dir) || !canonical.is_file() {
        return Err(invalid_path());
    }
    read_image_file(&canonical)
}

/// Try a hardlink first (best-effort space saving), then a byte copy. The
/// recorded method and fallback flag make the outcome visible in parameters.
fn link_or_copy(source: &Path, target: &Path, mode: ImportAssetMode) -> CmdResult<(String, bool)> {
    if mode == ImportAssetMode::Hardlink && std::fs::hard_link(source, target).is_ok() {
        return Ok(("hardlink".to_string(), false));
    }
    std::fs::copy(source, target).map_err(|e| {
        CommandError::internal("image.local_prepare_failed", vec![]).with_message(e.to_string())
    })?;
    Ok(("copy".to_string(), mode == ImportAssetMode::Hardlink))
}

/// Prepare the per-entry folder. Returns the metadata written onto the entry.
pub(crate) fn prepare_assets(
    data_dir: &Path,
    entry_id: Uuid,
    text: &str,
    source_path: &str,
    mode: ImportAssetMode,
) -> CmdResult<EntryAssets> {
    if mode == ImportAssetMode::Absolute {
        return Ok(EntryAssets {
            mode,
            source_path: source_path.to_string(),
            asset_dir: None,
            fallback_count: 0,
        });
    }
    let source = Path::new(source_path);
    if !source.is_absolute() || !source.is_file() {
        return Err(invalid_path());
    }
    let dir = data_dir.join("sources").join(entry_id.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| {
        CommandError::internal("image.local_prepare_failed", vec![]).with_message(e.to_string())
    })?;
    std::fs::write(dir.join("source.md"), text.as_bytes()).map_err(|e| {
        CommandError::internal("image.local_prepare_failed", vec![]).with_message(e.to_string())
    })?;

    let base_dir = source.parent().unwrap_or(Path::new("/"));
    let mut manifest = AssetManifest {
        version: 1,
        images: Default::default(),
    };
    let mut fallback_count = 0;
    for (i, url) in image_refs(text).into_iter().enumerate() {
        let url = normalize_ref(&url);
        let relative = Path::new(&url);
        if relative.is_absolute()
            || relative.components().any(|c| {
                !matches!(
                    c,
                    Component::Normal(_) | Component::CurDir | Component::ParentDir
                )
            })
        {
            continue;
        }
        let origin = base_dir.join(relative);
        let Ok(canonical) = origin.canonicalize() else {
            continue;
        };
        if !canonical.is_file() {
            continue;
        }
        let Ok(len) = std::fs::metadata(&canonical).map(|m| m.len()) else {
            continue;
        };
        if len > MAX_IMAGE_BYTES as u64 {
            continue;
        }
        let Ok(bytes) = std::fs::read(&canonical) else {
            continue;
        };
        let Some(mime) = sniff_mime(&bytes) else {
            continue;
        };
        let name = format!("asset-{i}.{}", extension(mime));
        let (method, fallback) = link_or_copy(&canonical, &dir.join(&name), mode)?;
        if fallback {
            fallback_count += 1;
        }
        manifest.images.insert(
            url,
            AssetRecord {
                file: name,
                method,
                fallback,
            },
        );
    }
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| {
        CommandError::internal("image.local_prepare_failed", vec![]).with_message(e.to_string())
    })?;
    std::fs::write(dir.join("manifest.json"), manifest_json).map_err(|e| {
        CommandError::internal("image.local_prepare_failed", vec![]).with_message(e.to_string())
    })?;
    Ok(EntryAssets {
        mode,
        source_path: source_path.to_string(),
        asset_dir: Some(entry_id.to_string()),
        fallback_count,
    })
}

/// Resolve an image for an entry through its stored asset metadata.
pub(crate) fn read_entry_image(storage: &StorageService, id: &str, url: &str) -> CmdResult<String> {
    let uuid = Uuid::parse_str(id).map_err(|_| invalid_path())?;
    let entry = storage
        .get_entry(&uuid)
        .ok_or_else(|| CommandError::internal("image.local_not_found", vec![id.to_string()]))?;
    let normalized = normalize_ref(url);
    match entry.asset_mode {
        Some(ImportAssetMode::Absolute) => absolute_image_uri(
            entry.source_path.as_deref().unwrap_or_default(),
            &normalized,
        ),
        Some(_) => {
            let dir = entry.asset_dir.as_deref().ok_or_else(invalid_path)?;
            let folder = storage.data_dir().join("sources").join(dir);
            let raw = std::fs::read_to_string(folder.join("manifest.json")).map_err(|e| {
                CommandError::internal("image.local_read_failed", vec![])
                    .with_message(e.to_string())
            })?;
            let manifest: AssetManifest = serde_json::from_str(&raw).map_err(|e| {
                CommandError::internal("image.local_read_failed", vec![])
                    .with_message(e.to_string())
            })?;
            let record = manifest
                .images
                .get(url)
                .or_else(|| manifest.images.get(&normalized))
                .ok_or_else(|| {
                    CommandError::internal("image.local_not_found", vec![url.to_string()])
                })?;
            if !record
                .file
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                || Path::new(&record.file).file_name().is_none()
            {
                return Err(invalid_path());
            }
            read_image_file(&folder.join(&record.file))
        }
        None => Err(invalid_path()),
    }
}

/// Serve one image to the viewer, off the async runtime.
#[tauri::command]
pub async fn read_local_image(
    state: State<'_, AppState>,
    id: String,
    url: String,
) -> CmdResult<String> {
    let storage = Arc::clone(&state.storage);
    tokio::task::spawn_blocking(move || read_entry_image(&storage, &id, &url))
        .await
        .map_err(|e| {
            CommandError::internal("image.local_read_failed", vec![]).with_message(e.to_string())
        })?
}

#[cfg(test)]
#[path = "local_asset_tests.rs"]
mod tests;
