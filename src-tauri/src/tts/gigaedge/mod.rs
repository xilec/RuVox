//! GigaEdge TTS engine: in-process ONNX inference through the `gigaedge` crate.

use std::path::Path;

use tracing::debug;

pub mod download;
pub mod engine;

pub use engine::GigaEdgeEngine;

/// Voice ids shipped by the installed bundle, in manifest order.
///
/// Feeds the Settings voice selector. A missing, unreadable or incompatible
/// manifest yields an empty list instead of an error: the availability probe
/// already carries the coded reason the engine is unusable, and a catalogue
/// read must never turn into a Settings load failure.
pub fn voices(bundle_dir: &Path) -> Vec<String> {
    match gigaedge::bundle::Manifest::load(bundle_dir) {
        Ok(manifest) => manifest.voices.into_iter().map(|voice| voice.id).collect(),
        Err(error) => {
            debug!(%error, "no GigaEdge voice catalogue");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::write_gigaedge_manifest;

    #[test]
    fn reports_manifest_voices_in_order() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        write_gigaedge_manifest(
            dir.path(),
            gigaedge::bundle::FORMAT_VERSION,
            &[("voice_1", 0), ("voice_2", 1)],
            &[],
        );

        assert_eq!(voices(dir.path()), vec!["voice_1", "voice_2"]);
    }

    #[test]
    fn missing_bundle_yields_an_empty_catalogue() {
        let dir = tempfile::TempDir::new().expect("tempdir");

        assert!(voices(dir.path()).is_empty());
    }

    #[test]
    fn incompatible_manifest_yields_an_empty_catalogue() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        write_gigaedge_manifest(
            dir.path(),
            gigaedge::bundle::FORMAT_VERSION + 1,
            &[("voice_1", 0)],
            &[],
        );

        assert!(voices(dir.path()).is_empty());
    }
}
