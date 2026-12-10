//! `manifest.json` — the voice bundle integrity record.
//!
//! The shared contract (G11) requires `load` to verify the manifest and every
//! listed file before opening a session, and to report a missing, corrupt or
//! incompatible bundle as distinct errors. A Piper voice arrives as two
//! downloaded files, so the manifest is written next to them when the
//! downloader finishes ([`Manifest::build`] + [`Manifest::write`]) and
//! backfilled for installs that predate the format.
//!
//! The format version is read before the rest of the manifest: a manifest from
//! a newer exporter may carry fields this crate cannot parse, and "the layout
//! changed" is a different repair than "the JSON is broken".

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use tts_engine::Error;

/// Bundle layout version this crate reads.
pub const FORMAT_VERSION: u32 = 1;

/// Manifest file name inside a voice bundle directory.
pub const MANIFEST_FILE: &str = "manifest.json";

/// A manifest written before the field existed is version 1.
fn default_format_version() -> u32 {
    FORMAT_VERSION
}

/// The version slice of `manifest.json`, read before the full manifest.
#[derive(Debug, Deserialize)]
struct ManifestHeader {
    #[serde(default = "default_format_version")]
    format_version: u32,
}

/// Integrity record of one voice bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Layout version; a manifest written before the field existed is version 1.
    #[serde(default = "default_format_version")]
    pub format_version: u32,
    /// Voice this bundle renders, matching its directory name.
    pub model_id: String,
    /// Every file the bundle needs, with its size and checksum.
    pub files: Vec<ManifestFile>,
}

/// One file listed by the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    /// Path relative to the bundle directory.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// Lowercase hex sha256 of the file.
    pub sha256: String,
}

impl Manifest {
    /// Path of the manifest inside `bundle_dir`.
    pub fn path_in(bundle_dir: &Path) -> PathBuf {
        bundle_dir.join(MANIFEST_FILE)
    }

    /// Whether `bundle_dir` already carries a manifest.
    pub fn is_installed(bundle_dir: &Path) -> bool {
        Self::path_in(bundle_dir).is_file()
    }

    /// Read and parse `manifest.json` from the bundle directory.
    ///
    /// A directory without a manifest is not installed; a manifest that is not
    /// JSON, or names no files, is corrupt; an unsupported layout version is
    /// incompatible.
    pub fn load(bundle_dir: &Path) -> Result<Self, Error> {
        let path = Self::path_in(bundle_dir);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(Error::BundleNotInstalled(bundle_dir.to_path_buf()));
            }
            Err(error) => {
                return Err(Error::BundleCorrupt(format!(
                    "cannot read {}: {error}",
                    path.display()
                )));
            }
        };
        Self::parse(&bytes)
    }

    /// Parse manifest bytes without touching the file system.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let header: ManifestHeader = serde_json::from_slice(bytes)
            .map_err(|e| Error::BundleCorrupt(format!("malformed manifest.json: {e}")))?;
        if header.format_version != FORMAT_VERSION {
            return Err(Error::BundleIncompatible {
                found: header.format_version,
                expected: FORMAT_VERSION,
            });
        }
        let manifest: Self = serde_json::from_slice(bytes)
            .map_err(|e| Error::BundleCorrupt(format!("malformed manifest.json: {e}")))?;
        if manifest.files.is_empty() {
            return Err(Error::BundleCorrupt(
                "manifest.json lists no files".to_string(),
            ));
        }
        Ok(manifest)
    }

    /// Hash `files` (paths relative to `bundle_dir`) and build their manifest.
    pub fn build(model_id: &str, bundle_dir: &Path, files: &[String]) -> Result<Self, Error> {
        let mut entries = Vec::with_capacity(files.len());
        for file in files {
            let path = bundle_dir.join(file);
            let metadata = std::fs::metadata(&path).map_err(|e| {
                Error::BundleCorrupt(format!("cannot stat {}: {e}", path.display()))
            })?;
            entries.push(ManifestFile {
                path: file.clone(),
                size: metadata.len(),
                sha256: sha256_file(&path)?,
            });
        }
        Ok(Self {
            format_version: FORMAT_VERSION,
            model_id: model_id.to_string(),
            files: entries,
        })
    }

    /// Verify every listed file against its recorded size and sha256.
    pub fn verify(&self, bundle_dir: &Path) -> Result<(), Error> {
        for entry in &self.files {
            let path = bundle_dir.join(&entry.path);
            let metadata = std::fs::metadata(&path).map_err(|e| {
                Error::BundleCorrupt(format!("cannot stat {}: {e}", path.display()))
            })?;
            if metadata.len() != entry.size {
                return Err(Error::BundleCorrupt(format!(
                    "size mismatch for {}: expected {}, got {}",
                    entry.path,
                    entry.size,
                    metadata.len()
                )));
            }
            let actual = sha256_file(&path)?;
            if !actual.eq_ignore_ascii_case(&entry.sha256) {
                return Err(Error::BundleCorrupt(format!(
                    "sha256 mismatch for {}",
                    entry.path
                )));
            }
        }
        Ok(())
    }

    /// Write the manifest into `bundle_dir`, atomically.
    ///
    /// The downloader calls this once both voice files are in place, so a
    /// crashed download never leaves a manifest describing files that are not
    /// there.
    pub fn write(&self, bundle_dir: &Path) -> Result<(), Error> {
        let path = Self::path_in(bundle_dir);
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|e| Error::BundleCorrupt(format!("cannot encode manifest.json: {e}")))?;
        // The backfill can race with a concurrent load (warmup plus a user
        // action on the first run after an upgrade), so the partial file
        // carries a unique suffix: the loser's rename then overwrites the
        // winner's manifest instead of failing on a vanished temp file.
        static WRITE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = WRITE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let partial = path.with_extension(format!("json.partial.{}.{seq}", std::process::id()));
        std::fs::write(&partial, &bytes).map_err(|e| {
            Error::BundleCorrupt(format!("cannot write {}: {e}", partial.display()))
        })?;
        std::fs::rename(&partial, &path).map_err(|e| {
            let _ = std::fs::remove_file(&partial);
            Error::BundleCorrupt(format!("cannot rename {}: {e}", partial.display()))
        })
    }
}

/// Lowercase hex sha256 of one file.
pub fn sha256_file(path: &Path) -> Result<String, Error> {
    let file = File::open(path)
        .map_err(|e| Error::BundleCorrupt(format!("cannot open {}: {e}", path.display())))?;
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", path.display())))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_manifest(dir: &Path, json: &str) {
        std::fs::write(dir.join(MANIFEST_FILE), json).expect("write manifest");
    }

    #[test]
    fn missing_directory_is_not_installed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope");
        assert!(matches!(
            Manifest::load(&missing),
            Err(Error::BundleNotInstalled(path)) if path == missing
        ));
    }

    #[test]
    fn unparseable_manifest_is_corrupt() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_manifest(dir.path(), "{ not a manifest");
        assert!(matches!(
            Manifest::load(dir.path()),
            Err(Error::BundleCorrupt(_))
        ));
    }

    #[test]
    fn unsupported_version_is_incompatible_before_files_are_required() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_manifest(
            dir.path(),
            &format!(
                "{{\"format_version\":{},\"model_id\":\"x\",\"files\":[]}}",
                u32::MAX
            ),
        );
        assert!(matches!(
            Manifest::load(dir.path()),
            Err(Error::BundleIncompatible { found, expected })
                if found == u32::MAX && expected == FORMAT_VERSION
        ));
    }

    #[test]
    fn manifest_without_files_is_corrupt() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_manifest(
            dir.path(),
            "{\"format_version\":1,\"model_id\":\"x\",\"files\":[]}",
        );
        assert!(matches!(
            Manifest::load(dir.path()),
            Err(Error::BundleCorrupt(_))
        ));
    }

    #[test]
    fn legacy_manifest_without_version_is_version_one() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_manifest(
            dir.path(),
            "{\"model_id\":\"x\",\"files\":[{\"path\":\"a\",\"size\":1,\"sha256\":\"0\"}]}",
        );
        let manifest = Manifest::load(dir.path()).expect("legacy manifest parses");
        assert_eq!(manifest.format_version, FORMAT_VERSION);
    }

    #[test]
    fn build_then_verify_round_trips_and_detects_edits() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("voice.onnx"), b"model bytes").expect("write model");
        let manifest =
            Manifest::build("ruslan", dir.path(), &["voice.onnx".to_string()]).expect("build");
        manifest.write(dir.path()).expect("write");
        let loaded = Manifest::load(dir.path()).expect("load");
        assert_eq!(loaded, manifest);
        loaded.verify(dir.path()).expect("verify");

        std::fs::write(dir.path().join("voice.onnx"), b"model bytez").expect("rewrite model");
        assert!(matches!(
            loaded.verify(dir.path()),
            Err(Error::BundleCorrupt(_))
        ));
    }

    #[test]
    fn concurrent_writes_leave_one_valid_manifest() {
        // The backfill can run from the warmup and from a user action at the
        // same time; a fixed partial name made the loser's rename fail.
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("voice.onnx"), b"model bytes").expect("write model");
        let manifest =
            Manifest::build("ruslan", dir.path(), &["voice.onnx".to_string()]).expect("build");
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let dir = dir.path().to_path_buf();
                let manifest = manifest.clone();
                std::thread::spawn(move || manifest.write(&dir))
            })
            .collect();
        for handle in handles {
            handle.join().expect("join").expect("write");
        }
        Manifest::load(dir.path())
            .expect("one manifest survives")
            .verify(dir.path())
            .expect("verifies");
    }
}
