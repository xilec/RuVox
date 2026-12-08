//! On-demand download of the GigaEdge model bundle.
//!
//! Supplies the release URL and the manifest parser the shared
//! [`crate::tts::bundle_download`] and the install command both use. The
//! GigaEdge manifest already has the generic shape (bundle path + flat release
//! asset + size + sha256), so the mapping is a field copy; the format version
//! is checked here before any file is fetched, so a bundle written for a newer
//! app cannot half-install.

use crate::tts::bundle_download::BundleFile;

/// Base URL of the GitHub Release that hosts the bundle files. The release may
/// not exist yet — a 404 surfaces as a typed `bundle_download_failed` error
/// (and a `bundle_download_finished { ok: false }` event), never a panic or a
/// half-installed bundle.
pub const BUNDLE_RELEASE_BASE_URL: &str =
    "https://github.com/xilec/RuVox/releases/download/gigaedge-models-v1";

/// Parse `manifest.json` into the generic file list, rejecting a format this
/// build does not understand before anything is persisted.
pub fn manifest_files(bytes: &[u8]) -> Result<Vec<BundleFile>, String> {
    let manifest: gigaedge::bundle::Manifest =
        serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if manifest.format_version != gigaedge::bundle::FORMAT_VERSION {
        return Err(format!(
            "unsupported bundle format {} (expected {})",
            manifest.format_version,
            gigaedge::bundle::FORMAT_VERSION
        ));
    }
    Ok(manifest
        .files
        .into_iter()
        .map(|file| BundleFile {
            path: file.path,
            asset: file.asset,
            size: file.size,
            sha256: file.sha256,
        })
        .collect())
}
