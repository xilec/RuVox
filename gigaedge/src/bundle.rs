//! Bundle manifest: parsing, format-version gate, and per-file verification.
//!
//! The manifest is the root of trust for everything else: the loader verifies
//! every listed file (size, then sha256) before any ONNX session is opened, so
//! a truncated download or a partially copied bundle fails with a typed error
//! instead of a protobuf or ONNX Runtime crash. The downloader and the
//! availability probe reuse the same parser; the probe checks sizes only.

use std::fmt::Write;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// Manifest schema version this build understands.
pub const FORMAT_VERSION: u32 = 1;
/// File name of the manifest inside a bundle directory.
pub const MANIFEST_NAME: &str = "manifest.json";

/// One file listed in the manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFile {
    /// Bundle-relative path, e.g. `models/decoder.onnx`.
    pub path: String,
    /// Flat GitHub release asset name, e.g. `models__decoder.onnx`.
    pub asset: String,
    pub size: u64,
    /// Lowercase hex sha256.
    pub sha256: String,
}

/// One voice, mapped to a speaker row of the model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voice {
    /// Voice id used in the config and the IPC layer, e.g. `voice_2`.
    pub id: String,
    /// Speaker row in `speaker_ids`.
    pub speaker: i32,
}

/// Parsed `manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format_version: u32,
    pub bundle_version: u32,
    pub model_id: String,
    pub model_version: String,
    pub upstream_repo: String,
    pub upstream_revision: String,
    pub opset: u32,
    pub sample_rate: u32,
    pub created_at_utc: String,
    pub voices: Vec<Voice>,
    pub files: Vec<ManifestFile>,
}

impl Manifest {
    /// Read and parse `dir/manifest.json`, enforcing the format version.
    ///
    /// Does not touch the listed files — see [`Self::check_sizes`] and
    /// [`Bundle::load`].
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(MANIFEST_NAME);
        if !path.is_file() {
            return Err(Error::BundleNotInstalled(dir.to_path_buf()));
        }
        let bytes = fs::read(&path)
            .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", path.display())))?;
        let manifest: Self = serde_json::from_slice(&bytes)
            .map_err(|e| Error::BundleCorrupt(format!("{}: {e}", path.display())))?;
        if manifest.format_version != FORMAT_VERSION {
            return Err(Error::BundleIncompatible {
                found: manifest.format_version,
                expected: FORMAT_VERSION,
            });
        }
        Ok(manifest)
    }

    /// Stat-only check used by the availability probe: every listed file
    /// exists and has the recorded size. No hashing (~220 MB on the UI path).
    pub fn check_sizes(&self, dir: &Path) -> Result<()> {
        for file in &self.files {
            let path = dir.join(&file.path);
            let meta = fs::metadata(&path)
                .map_err(|e| Error::BundleCorrupt(format!("missing {}: {e}", file.path)))?;
            if meta.len() != file.size {
                return Err(Error::BundleCorrupt(format!(
                    "{}: size {} != manifest {}",
                    file.path,
                    meta.len(),
                    file.size
                )));
            }
        }
        Ok(())
    }

    /// Voice ids in manifest order.
    pub fn voice_ids(&self) -> Vec<&str> {
        self.voices.iter().map(|voice| voice.id.as_str()).collect()
    }

    /// Look a voice up by id.
    pub fn voice(&self, id: &str) -> Option<&Voice> {
        self.voices.iter().find(|voice| voice.id == id)
    }
}

/// A verified bundle directory plus its parsed manifest.
#[derive(Debug, Clone)]
pub struct Bundle {
    dir: PathBuf,
    manifest: Manifest,
    manifest_sha256: String,
}

impl Bundle {
    /// Parse the manifest and verify every listed file (size, then sha256).
    ///
    /// This is the expensive path and runs once per engine load, never on the
    /// UI thread and never in the availability probe.
    pub fn load(dir: &Path) -> Result<Self> {
        let manifest_path = dir.join(MANIFEST_NAME);
        let manifest = Manifest::load(dir)?;
        let manifest_sha256 = sha256_file(&manifest_path)?;
        let bundle = Self {
            dir: dir.to_path_buf(),
            manifest,
            manifest_sha256,
        };
        bundle.verify()?;
        Ok(bundle)
    }

    /// Verify every manifest entry: size first, then the checksum.
    fn verify(&self) -> Result<()> {
        for file in &self.manifest.files {
            let path = self.dir.join(&file.path);
            let meta = fs::metadata(&path)
                .map_err(|e| Error::BundleCorrupt(format!("missing {}: {e}", file.path)))?;
            if meta.len() != file.size {
                return Err(Error::BundleCorrupt(format!(
                    "{}: size {} != manifest {}",
                    file.path,
                    meta.len(),
                    file.size
                )));
            }
            let mut hasher = Sha256::new();
            let mut handle = fs::File::open(&path)
                .map_err(|e| Error::BundleCorrupt(format!("cannot open {}: {e}", file.path)))?;
            let mut buf = [0u8; 64 * 1024];
            loop {
                let read = handle
                    .read(&mut buf)
                    .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", file.path)))?;
                if read == 0 {
                    break;
                }
                hasher.update(&buf[..read]);
            }
            let digest = hex(&hasher.finalize());
            if digest != file.sha256 {
                return Err(Error::BundleCorrupt(format!(
                    "{}: sha256 {digest} != manifest {}",
                    file.path, file.sha256
                )));
            }
        }
        Ok(())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn manifest_sha256(&self) -> &str {
        &self.manifest_sha256
    }

    pub fn voice(&self, id: &str) -> Result<&Voice> {
        self.manifest.voice(id).ok_or_else(|| Error::VoiceUnknown {
            voice: id.to_string(),
            available: self.manifest.voice_ids().join(", "),
        })
    }
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    let mut handle = fs::File::open(path)
        .map_err(|e| Error::BundleCorrupt(format!("cannot open {}: {e}", path.display())))?;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = handle
            .read(&mut buf)
            .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", path.display())))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_bundle(dir: &Path, contents: &[(&str, &[u8])]) -> Manifest {
        let mut files = Vec::new();
        for (path, bytes) in contents {
            let full = dir.join(path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(&full, bytes).unwrap();
            files.push(ManifestFile {
                path: (*path).to_string(),
                asset: path.replace('/', "__"),
                size: bytes.len() as u64,
                sha256: {
                    let mut hasher = Sha256::new();
                    hasher.update(bytes);
                    hex(&hasher.finalize())
                },
            });
        }
        Manifest {
            format_version: FORMAT_VERSION,
            bundle_version: 1,
            model_id: "tts.oss.1.0.0".to_string(),
            model_version: "1.0.0".to_string(),
            upstream_repo: "ai-sage/GigaEdge-Models".to_string(),
            upstream_revision: "abc".to_string(),
            opset: 17,
            sample_rate: 24000,
            created_at_utc: "2026-12-01T00:00:00Z".to_string(),
            voices: vec![
                Voice {
                    id: "voice_1".to_string(),
                    speaker: 0,
                },
                Voice {
                    id: "voice_2".to_string(),
                    speaker: 1,
                },
            ],
            files,
        }
    }

    fn write_manifest(dir: &Path, manifest: &Manifest) {
        fs::write(
            dir.join(MANIFEST_NAME),
            serde_json::to_vec_pretty(manifest).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn valid_bundle_loads() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_bundle(
            tmp.path(),
            &[
                ("models/decoder.onnx", b"decoder"),
                ("text/ru/stress.dict", b"dict"),
            ],
        );
        write_manifest(tmp.path(), &manifest);
        let bundle = Bundle::load(tmp.path()).unwrap();
        assert_eq!(bundle.manifest().model_id, "tts.oss.1.0.0");
        assert_eq!(bundle.voice("voice_2").unwrap().speaker, 1);
    }

    #[test]
    fn corrupted_file_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_bundle(tmp.path(), &[("models/decoder.onnx", b"decoder")]);
        write_manifest(tmp.path(), &manifest);
        fs::write(tmp.path().join("models/decoder.onnx"), b"DECODER").unwrap();
        match Bundle::load(tmp.path()) {
            Err(Error::BundleCorrupt(message)) => assert!(message.contains("decoder.onnx")),
            other => panic!("expected BundleCorrupt, got {other:?}"),
        }
    }

    #[test]
    fn truncated_file_is_rejected_before_hashing() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_bundle(tmp.path(), &[("models/decoder.onnx", b"decoder")]);
        write_manifest(tmp.path(), &manifest);
        fs::write(tmp.path().join("models/decoder.onnx"), b"dec").unwrap();
        match Bundle::load(tmp.path()) {
            Err(Error::BundleCorrupt(message)) => assert!(message.contains("size")),
            other => panic!("expected BundleCorrupt, got {other:?}"),
        }
    }

    #[test]
    fn unsupported_format_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let mut manifest = write_bundle(tmp.path(), &[("models/decoder.onnx", b"decoder")]);
        manifest.format_version = FORMAT_VERSION + 1;
        write_manifest(tmp.path(), &manifest);
        match Bundle::load(tmp.path()) {
            Err(Error::BundleIncompatible { found, .. }) => assert_eq!(found, FORMAT_VERSION + 1),
            other => panic!("expected BundleIncompatible, got {other:?}"),
        }
    }

    #[test]
    fn missing_bundle_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        match Bundle::load(tmp.path()) {
            Err(Error::BundleNotInstalled(path)) => assert_eq!(path, tmp.path()),
            other => panic!("expected BundleNotInstalled, got {other:?}"),
        }
    }

    #[test]
    fn stat_check_does_not_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_bundle(tmp.path(), &[("models/decoder.onnx", b"decoder")]);
        write_manifest(tmp.path(), &manifest);
        manifest.check_sizes(tmp.path()).unwrap();
        fs::write(tmp.path().join("models/decoder.onnx"), b"broken").unwrap();
        assert!(manifest.check_sizes(tmp.path()).is_err());
    }
}
