//! Shared bundle-manifest verification.
//!
//! Every in-process engine ships a model bundle described by a `manifest.json`:
//! a layout version plus a size and sha256 per file. The contract (G11)
//! requires `load` to verify the bundle before a session opens and to report a
//! missing, corrupt or incompatible bundle as distinct errors. The rule is
//! shared; the manifest schema is not — each engine keeps its own struct and
//! extra fields (`asset`, `voices`, `sample_rate`, `model_id`) and calls
//! [`check_format_version`] and [`verify_files`].

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// One file a manifest lists: the bytes a verified bundle must contain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedFile {
    /// Bundle-relative path.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// Lowercase hex sha256.
    pub sha256: String,
}

impl ListedFile {
    /// Builds a listing from one manifest entry's fields.
    pub fn new(path: impl Into<String>, size: u64, sha256: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            size,
            sha256: sha256.into(),
        }
    }
}

/// Rejects a manifest written for a layout version this build does not read.
pub fn check_format_version(found: u32, expected: u32) -> Result<()> {
    if found != expected {
        return Err(Error::BundleIncompatible { found, expected });
    }
    Ok(())
}

/// Verifies every listed file: size first (cheap), then the checksum.
///
/// A malformed `sha256` string is corrupt before any file is hashed, so a
/// manifest cannot smuggle a value that can never match.
pub fn verify_files(root: &Path, files: &[ListedFile]) -> Result<()> {
    for file in files {
        verify_file(root, file)?;
    }
    Ok(())
}

fn verify_file(root: &Path, file: &ListedFile) -> Result<()> {
    let path = root.join(&file.path);
    let meta = fs::metadata(&path)
        .map_err(|error| Error::BundleCorrupt(format!("missing {}: {error}", file.path)))?;
    if meta.len() != file.size {
        return Err(Error::BundleCorrupt(format!(
            "{}: size {} != manifest {}",
            file.path,
            meta.len(),
            file.size
        )));
    }
    if file.sha256.len() != 64 || !file.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::BundleCorrupt(format!(
            "{}: malformed sha256 in manifest",
            file.path
        )));
    }
    let actual = sha256_file(&path)?;
    if actual != file.sha256.to_ascii_lowercase() {
        return Err(Error::BundleCorrupt(format!(
            "{}: sha256 {actual} != manifest {}",
            file.path, file.sha256
        )));
    }
    Ok(())
}

/// Streaming sha256 of a file, lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).map_err(|error| {
        Error::BundleCorrupt(format!("cannot open {}: {error}", path.display()))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            Error::BundleCorrupt(format!("cannot read {}: {error}", path.display()))
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Writes `bytes` to `path` atomically: a uniquely named partial file in the
/// same directory is written, then renamed over the target.
///
/// Two writers can race — the application backfills a manifest from its warmup
/// and from a user action at the same time on the first run after an upgrade —
/// so the partial name carries the process id and a counter: the loser's
/// rename overwrites the winner's file instead of failing on a vanished temp
/// file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    static WRITE_SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let partial = partial_path(path, seq);
    fs::write(&partial, bytes).map_err(|error| {
        Error::BundleCorrupt(format!("cannot write {}: {error}", partial.display()))
    })?;
    fs::rename(&partial, path).map_err(|error| {
        let _ = fs::remove_file(&partial);
        Error::BundleCorrupt(format!("cannot rename {}: {error}", partial.display()))
    })
}

/// `<path>.partial.<pid>.<seq>` next to the target, so the rename stays on one
/// file system.
fn partial_path(path: &Path, seq: u64) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(format!(".partial.{}.{seq}", std::process::id()));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_file(dir: &Path, name: &str, contents: &[u8]) -> ListedFile {
        let path = dir.join(name);
        fs::write(&path, contents).expect("write file");
        ListedFile::new(
            name,
            contents.len() as u64,
            sha256_file(&path).expect("hash"),
        )
    }

    #[test]
    fn verifies_matching_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = write_file(dir.path(), "a.bin", b"hello");
        verify_files(dir.path(), &[file]).expect("verified");
    }

    #[test]
    fn rejects_a_truncated_file_before_hashing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = write_file(dir.path(), "a.bin", b"hello");
        fs::write(dir.path().join("a.bin"), b"hell").expect("truncate");
        let error = verify_files(dir.path(), &[file]).unwrap_err();
        assert!(
            error.to_string().contains("size 4 != manifest 5"),
            "{error}"
        );
    }

    #[test]
    fn rejects_a_corrupted_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = write_file(dir.path(), "a.bin", b"hello");
        fs::write(dir.path().join("a.bin"), b"world").expect("rewrite");
        let error = verify_files(dir.path(), &[file]).unwrap_err();
        assert!(error.to_string().contains("sha256"), "{error}");
    }

    #[test]
    fn rejects_a_malformed_sha256() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = write_file(dir.path(), "a.bin", b"hello");
        let malformed = ListedFile::new("a.bin", 5, "not-a-hash");
        let error = verify_files(dir.path(), &[malformed]).unwrap_err();
        assert!(error.to_string().contains("malformed sha256"), "{error}");
        // The well-formed listing itself still passes.
        verify_files(dir.path(), &[file]).expect("verified");
    }

    #[test]
    fn rejects_a_missing_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = ListedFile::new("missing.bin", 5, "0".repeat(64));
        let error = verify_files(dir.path(), &[file]).unwrap_err();
        assert!(error.to_string().contains("missing.bin"), "{error}");
    }

    #[test]
    fn format_version_gate_is_shared() {
        check_format_version(1, 1).expect("same version");
        let error = check_format_version(2, 1).unwrap_err();
        assert!(matches!(
            error,
            Error::BundleIncompatible {
                found: 2,
                expected: 1
            }
        ));
    }

    #[test]
    fn atomic_write_replaces_the_target() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("manifest.json");
        write_atomic(&path, b"first").expect("write");
        write_atomic(&path, b"second").expect("rewrite");
        assert_eq!(fs::read(&path).expect("read"), b"second");
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".partial."))
            .collect();
        assert!(leftovers.is_empty(), "partial files must not survive");
    }

    #[test]
    fn concurrent_atomic_writes_leave_one_valid_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("manifest.json");
        let handles: Vec<_> = (0..4)
            .map(|worker| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let bytes = format!("worker {worker}");
                    write_atomic(&path, bytes.as_bytes())
                })
            })
            .collect();
        for handle in handles {
            handle.join().expect("join").expect("write");
        }
        let written = fs::read_to_string(&path).expect("read");
        assert!(
            (0..4).any(|worker| written == format!("worker {worker}")),
            "one whole write must win, got {written:?}"
        );
    }

    #[test]
    fn atomic_write_reports_a_missing_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("nope").join("manifest.json");
        let error = write_atomic(&path, b"bytes").unwrap_err();
        assert!(matches!(error, Error::BundleCorrupt(_)), "{error:?}");
    }
    #[test]
    fn an_uppercase_sha256_is_accepted() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = write_file(dir.path(), "a.bin", b"hello");
        let uppercase = ListedFile::new("a.bin", 5, file.sha256.to_uppercase());
        verify_files(dir.path(), &[uppercase]).expect("hex is case-insensitive");
    }

    #[test]
    fn a_failed_rename_leaves_no_partial_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("manifest.json");
        // A directory at the target makes the final rename fail.
        fs::create_dir(&path).expect("target directory");
        let error = write_atomic(&path, b"bytes").unwrap_err();
        assert!(matches!(error, Error::BundleCorrupt(_)), "{error:?}");
        let names: Vec<String> = fs::read_dir(dir.path())
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![String::from("manifest.json")],
            "no partial may survive"
        );
    }
}
