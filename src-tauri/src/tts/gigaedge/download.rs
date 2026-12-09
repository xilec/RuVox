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

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(format_version: u32) -> Vec<u8> {
        serde_json::json!({
            "format_version": format_version,
            "bundle_version": 1,
            "model_id": "tts.oss.1.0.0",
            "model_version": "2026-12",
            "upstream_repo": "ai-sage/GigaEdge-Models",
            "upstream_revision": "d73a095e41605a0c943b3058d37b63e62c77fb5f",
            "opset": 16,
            "sample_rate": 24000,
            "created_at_utc": "2026-12-01T00:00:00Z",
            "voices": [{"id": "voice_1", "speaker": 0}],
            "files": [{
                "path": "models/decoder.onnx",
                "asset": "models__decoder.onnx",
                "size": 3,
                "sha256": "abc"
            }]
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn maps_manifest_files_to_release_assets() {
        let files = manifest_files(&manifest(1)).expect("valid manifest");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "models/decoder.onnx");
        assert_eq!(files[0].asset, "models__decoder.onnx");
        assert_eq!(files[0].size, 3);
        assert_eq!(files[0].sha256, "abc");
    }

    #[test]
    fn rejects_a_newer_format_version_before_fetching_files() {
        let err = manifest_files(&manifest(2)).expect_err("format 2 is not supported");
        assert!(err.contains("unsupported bundle format 2"), "{err}");
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(manifest_files(b"not json").is_err());
    }
}
