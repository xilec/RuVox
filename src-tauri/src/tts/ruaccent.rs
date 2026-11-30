//! Optional RUAccent neural accentuation component.
//!
//! TeraTTSv2 can stress Russian text with the RUAccent ONNX pipeline instead of
//! the built-in dictionary. The models are optional and large, so they ship as
//! a separate on-demand component installed next to the TeraTTS bundle:
//!
//! ```text
//! <voices root>/ruaccent-nn/
//! ├── installed.json      {"variant":"int8"}
//! └── int8/ …             the variant directory the engine loads
//! ```
//!
//! Two variants are published: `int8` (recommended, ~150 MB) and `fp32`
//! (~500 MB, the same pipeline without quantisation). Only one is installed at
//! a time. The `teratts` engine reads `installed.json`, falls back to a
//! directory probe, and silently keeps the dictionary when the component is
//! missing or unreadable ([`installed_variant`] mirrors that detection so the
//! inventory never advertises what the synthesis path would reject).
//!
//! Downloads go through the shared [`bundle_download`] path: the release
//! manifest is fetched and validated first (format version, component name,
//! requested variant), every file is streamed into a staging directory and
//! sha256-verified, and only then is the variant directory swapped into place.
//! A failed or interrupted download leaves the previous variant untouched.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tts::TtsError;
use crate::tts::bundle_download::{self, BundleFile};
use crate::tts::model_lifecycle;
use crate::tts::supervisor::Emitter;

/// Component id: the manifest's `component` field, the directory name under
/// the voices root and the `engine` field of the shared bundle download events.
pub const COMPONENT: &str = "ruaccent-nn";

/// Base URL of the GitHub release that hosts the component files. The release
/// may not exist yet — a 404 surfaces as a typed `bundle_download_failed`
/// error, never a half-installed component.
pub const RELEASE_BASE_URL: &str =
    "https://github.com/xilec/RuVox/releases/download/ruaccent-nn-v1";

/// Manifest format this build understands.
pub const FORMAT_VERSION: u32 = 1;

/// File recording the installed variant for the engine: `{"variant":"int8"}`.
pub const INSTALLED_RECORD: &str = "installed.json";

/// A published component variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// Quantised weights, the recommended default.
    Int8,
    /// Full-precision weights, the higher-quality alternative.
    Fp32,
}

impl Variant {
    /// Both variants, in the order the inventory offers them.
    pub const ALL: [Variant; 2] = [Variant::Int8, Variant::Fp32];

    /// Variant id as it appears in the manifest, the record and the IPC.
    pub fn as_str(self) -> &'static str {
        match self {
            Variant::Int8 => "int8",
            Variant::Fp32 => "fp32",
        }
    }

    /// Parse a variant id. An unknown id is an error rather than a fallback:
    /// silently downloading a different variant than the user picked would
    /// replace the installed one with weights nobody asked for.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "int8" => Ok(Variant::Int8),
            "fp32" => Ok(Variant::Fp32),
            other => Err(format!(
                "unknown accentuation variant \"{other}\" (expected int8 or fp32)"
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

/// The release manifest. Only the fields the downloader needs are read; the
/// upstream revision and per-variant totals are informational.
#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    format_version: u32,
    component: String,
    #[serde(default)]
    variants: Vec<VariantManifest>,
}

#[derive(Debug, Clone, Deserialize)]
struct VariantManifest {
    id: String,
    #[serde(default)]
    files: Vec<FileManifest>,
}

#[derive(Debug, Clone, Deserialize)]
struct FileManifest {
    path: String,
    asset: String,
    size: u64,
    sha256: String,
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("invalid component manifest JSON: {e}"))
}

/// Files of `variant`, after the format, component and variant checks. All of
/// them run before a single byte is written, so a manifest published for a
/// newer app (or for another asset) cannot half-install the component.
fn variant_files(manifest: &Manifest, variant: Variant) -> Result<Vec<BundleFile>, String> {
    if manifest.format_version != FORMAT_VERSION {
        return Err(format!(
            "unsupported component format {} (expected {FORMAT_VERSION})",
            manifest.format_version
        ));
    }
    if manifest.component != COMPONENT {
        return Err(format!(
            "manifest describes component \"{}\" instead of \"{COMPONENT}\"",
            manifest.component
        ));
    }
    let entry = manifest
        .variants
        .iter()
        .find(|candidate| candidate.id == variant.as_str())
        .ok_or_else(|| format!("manifest has no \"{}\" variant", variant.as_str()))?;
    if entry.files.is_empty() {
        return Err(format!("manifest variant \"{}\" lists no files", entry.id));
    }
    Ok(entry
        .files
        .iter()
        .map(|file| BundleFile {
            path: file.path.clone(),
            asset: file.asset.clone(),
            size: file.size,
            sha256: file.sha256.clone(),
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Installed state
// ---------------------------------------------------------------------------

/// `installed.json` as written by [`download`].
#[derive(Debug, Deserialize, Serialize)]
struct InstalledRecord {
    variant: String,
}

/// Installed component as the model inventory reports it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ComponentStatus {
    /// A fully installed variant the engine can load.
    pub installed: bool,
    /// Installed variant id (`int8` / `fp32`); `None` when missing.
    pub variant: Option<String>,
    /// Bytes on disk: the variant directory plus the record. Non-zero with
    /// `installed: false` means a leftover a delete action should clean up.
    pub bytes: u64,
}

fn variant_dir(root: &Path, variant: Variant) -> PathBuf {
    root.join(variant.as_str())
}

/// Whether `variant` is complete enough for the engine to load: the same probe
/// the TeraTTS engine uses (`teratts::engine::detect_variant`), so the
/// inventory never reports a component the synthesis path would silently skip.
fn variant_ready(root: &Path, variant: Variant) -> bool {
    dir_ready(&variant_dir(root, variant))
}

/// Whether `dir` carries the file the engine probes before loading a variant.
fn dir_ready(dir: &Path) -> bool {
    dir.join("nn_omograph/tokenizer.json").is_file()
}

fn recorded_variant(root: &Path) -> Option<String> {
    let bytes = std::fs::read(root.join(INSTALLED_RECORD)).ok()?;
    serde_json::from_slice::<InstalledRecord>(&bytes)
        .ok()
        .map(|record| record.variant)
}

/// Variant the engine would load, mirroring its own detection: a recorded
/// variant wins when its directory is complete, otherwise the directories are
/// probed in variant order. `None` means the dictionary mode.
pub fn installed_variant(root: &Path) -> Option<Variant> {
    match recorded_variant(root).as_deref() {
        Some("int8") => variant_ready(root, Variant::Int8).then_some(Variant::Int8),
        Some("fp32") => variant_ready(root, Variant::Fp32).then_some(Variant::Fp32),
        _ => Variant::ALL
            .into_iter()
            .find(|variant| variant_ready(root, *variant)),
    }
}

/// Installed state for the model inventory.
pub fn status(root: &Path) -> ComponentStatus {
    let variant = installed_variant(root);
    ComponentStatus {
        installed: variant.is_some(),
        variant: variant.map(|variant| variant.as_str().to_string()),
        bytes: model_lifecycle::dir_size(root),
    }
}

// ---------------------------------------------------------------------------
// Download / install
// ---------------------------------------------------------------------------

/// Download `variant` from `base_url` and install it into `root`.
///
/// `base_url` is a parameter (production passes [`RELEASE_BASE_URL`]) so tests
/// can serve a fixture release from a local HTTP listener. The download is
/// staged next to `root`, verified through the shared downloader, and only
/// then renamed into place; the previously installed variant is dropped after
/// the new one is recorded, so an interrupted download keeps the previous
/// variant (a kill between the two renames is healed by [`recover_retired`]).
pub async fn download(
    root: &Path,
    variant: Variant,
    base_url: &str,
    emitter: &Emitter,
) -> Result<(), TtsError> {
    // Self-heal a commit that was killed between the two renames: the
    // previous variant sits in `<variant>.retired` while the record still
    // points at it.
    recover_retired(root, variant).await?;
    let staging = model_lifecycle::staging_dir(root);
    remove_dir_if_present(&staging).await?;

    let outcome = bundle_download::download(
        &staging,
        COMPONENT,
        base_url,
        |bytes| {
            let manifest = parse_manifest(bytes)?;
            variant_files(&manifest, variant)
        },
        emitter,
    )
    .await;

    if let Err(error) = outcome {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(error);
    }

    // The downloader keeps the fetched manifest next to the files; the variant
    // directory only carries what the engine loads, so drop it.
    let _ = tokio::fs::remove_file(staging.join("manifest.json")).await;

    if let Err(error) = commit(root, &staging, variant).await {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(error);
    }
    Ok(())
}

/// Swap the verified staging directory in as `root/<variant>`, record it, and
/// remove the other variant.
async fn commit(root: &Path, staging: &Path, variant: Variant) -> Result<(), TtsError> {
    tokio::fs::create_dir_all(root)
        .await
        .map_err(TtsError::Ipc)?;
    recover_retired(root, variant).await?;
    let destination = variant_dir(root, variant);
    let retired = root.join(format!("{}.retired", variant.as_str()));
    remove_dir_if_present(&retired).await?;

    // Refuse to replace a working variant with one the engine cannot load:
    // the probe file is what `teratts::engine::detect_variant` checks, and
    // the other variants are dropped below.
    if !dir_ready(staging) {
        return Err(TtsError::Ipc(std::io::Error::other(
            "accent component is missing nn_omograph/tokenizer.json",
        )));
    }

    // A re-download of the same variant replaces its directory; renaming onto
    // a non-empty directory is not allowed.
    let replaced = destination.exists();
    if replaced {
        tokio::fs::rename(&destination, &retired)
            .await
            .map_err(TtsError::Ipc)?;
    }
    if let Err(error) = tokio::fs::rename(staging, &destination).await {
        if replaced {
            let _ = tokio::fs::rename(&retired, &destination).await;
        }
        return Err(TtsError::Ipc(error));
    }

    // Record before deleting the previous variant: until the record is
    // written, the old variant is the one the engine loads.
    let recorded = write_installed(root, variant);
    if replaced {
        let _ = tokio::fs::remove_dir_all(&retired).await;
    }
    recorded.map_err(TtsError::Ipc)?;

    for other in Variant::ALL {
        if other != variant {
            remove_dir_if_present(&variant_dir(root, other)).await?;
        }
    }
    Ok(())
}

/// Write `installed.json` through a `.partial` sibling so a crash mid-write
/// never leaves a torn record for the engine to parse.
fn write_installed(root: &Path, variant: Variant) -> std::io::Result<()> {
    let record = InstalledRecord {
        variant: variant.as_str().to_string(),
    };
    let bytes = serde_json::to_vec(&record).map_err(std::io::Error::other)?;
    let temporary = root.join(format!("{INSTALLED_RECORD}.partial"));
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, root.join(INSTALLED_RECORD))
}

/// Remove the whole component — both variant directories, `installed.json`
/// and any staging leftover — and report the reclaimed bytes.
pub async fn delete(root: &Path) -> Result<u64, TtsError> {
    if root.file_name().and_then(|name| name.to_str()) != Some(COMPONENT) {
        return Err(TtsError::Ipc(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "refusing to delete a directory that is not the accent component",
        )));
    }
    remove_dir_if_present(&model_lifecycle::staging_dir(root)).await?;
    model_lifecycle::remove_dir(root).await
}

/// Restore `<variant>.retired` when a crashed commit left the destination
/// missing; otherwise the engine falls back to the dictionary while the
/// previous variant is still on disk.
async fn recover_retired(root: &Path, variant: Variant) -> Result<(), TtsError> {
    let destination = variant_dir(root, variant);
    let retired = root.join(format!("{}.retired", variant.as_str()));
    if !destination.exists() && retired.exists() {
        tokio::fs::rename(&retired, &destination)
            .await
            .map_err(TtsError::Ipc)?;
    }
    Ok(())
}

async fn remove_dir_if_present(path: &Path) -> Result<(), TtsError> {
    match tokio::fs::remove_dir_all(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(TtsError::Ipc(error)),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::io::{Read as _, Write as _};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    const TOKENIZER: &[u8] = br#"{"tokenizer":"fixture"}"#;
    const VOCAB: &[u8] = b"\xd0\xb0\n\xd0\xb1\n";

    fn emitter() -> Emitter {
        Arc::new(|_, _| {})
    }

    fn sha256_bytes(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(bytes))
    }

    /// One fixture file: bundle-relative path and its bytes.
    type FixtureFile = (&'static str, &'static [u8]);
    /// One fixture variant: variant id and its files.
    type FixtureVariant<'a> = (&'a str, &'a [FixtureFile]);

    fn fixture_files() -> Vec<FixtureFile> {
        vec![
            ("nn_omograph/tokenizer.json", TOKENIZER),
            ("nn_accent/vocab.txt", VOCAB),
        ]
    }

    /// Build a manifest the way `teratts/export/export_ruaccent_nn.py` does.
    fn manifest_bytes(
        format_version: u32,
        component: &str,
        variants: &[FixtureVariant<'_>],
    ) -> Vec<u8> {
        let variants: Vec<serde_json::Value> = variants
            .iter()
            .map(|(id, files)| {
                let files: Vec<serde_json::Value> = files
                    .iter()
                    .map(|(path, body)| {
                        json!({
                            "path": path,
                            "asset": format!("{id}__{}", path.replace('/', "__")),
                            "size": body.len(),
                            "sha256": sha256_bytes(body),
                        })
                    })
                    .collect();
                json!({ "id": id, "size": 0, "files": files })
            })
            .collect();
        serde_json::to_vec(&json!({
            "format_version": format_version,
            "component": component,
            "variants": variants,
        }))
        .expect("fixture manifest serializes")
    }

    fn fixture_manifest() -> Vec<u8> {
        manifest_bytes(
            FORMAT_VERSION,
            COMPONENT,
            &[("int8", fixture_files().as_slice())],
        )
    }

    fn write_variant(root: &Path, variant: Variant) {
        let dir = variant_dir(root, variant).join("nn_omograph");
        std::fs::create_dir_all(&dir).expect("create variant directory");
        std::fs::write(dir.join("tokenizer.json"), TOKENIZER).expect("write tokenizer probe");
    }

    // --- manifest parsing ---

    #[test]
    fn manifest_maps_the_requested_variant_files_for_the_downloader() {
        let files = variant_files(&parse_manifest(&fixture_manifest()).unwrap(), Variant::Int8)
            .expect("int8 variant resolves");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "nn_omograph/tokenizer.json");
        assert_eq!(files[0].asset, "int8__nn_omograph__tokenizer.json");
        assert_eq!(files[0].size, TOKENIZER.len() as u64);
        assert_eq!(files[0].sha256, sha256_bytes(TOKENIZER));
    }

    /// Excerpt of the real `ruaccent-nn-v1` manifest produced by
    /// `teratts/export/export_ruaccent_nn.py` with `--snapshot`: two int8
    /// entries copied verbatim. The generated 650 MB payload tree is never a
    /// test dependency — the mapping and the verification rules are what the
    /// downloader relies on.
    const REAL_MANIFEST_EXCERPT: &str = r#"{
      "format_version": 1,
      "component": "ruaccent-nn",
      "upstream_repo": "TigreGotico/stressonnx-models",
      "upstream_revision": "cb1594ddf81928e678a3a7ee7a22415e6e3a218f",
      "created_at_utc": "2026-11-30T00:00:00Z",
      "variants": [
        {"id": "int8", "size": 144301530, "files": [
          {"path": "NOTICE.txt", "asset": "int8__NOTICE.txt", "size": 499,
           "sha256": "fb3d3114eb3576e1adb564c0dfe8305b10f10abb02e46a10bf562025dc1fcb10"},
          {"path": "dictionary/accents_nn.json.gz",
           "asset": "int8__dictionary__accents_nn.json.gz", "size": 845996,
           "sha256": "8395664000b80c1afe09bfea3650945b0933482b8e3dee5bb9d429eb18c44935"}
        ]},
        {"id": "fp32", "size": 500611517, "files": [
          {"path": "NOTICE.txt", "asset": "fp32__NOTICE.txt", "size": 499,
           "sha256": "fb3d3114eb3576e1adb564c0dfe8305b10f10abb02e46a10bf562025dc1fcb10"}
        ]}
      ]
    }"#;

    #[test]
    fn real_release_manifest_entries_map_verbatim() {
        let manifest = parse_manifest(REAL_MANIFEST_EXCERPT.as_bytes()).expect("excerpt parses");
        let int8 = variant_files(&manifest, Variant::Int8).expect("int8 variant");
        assert_eq!(int8.len(), 2);
        assert_eq!(int8[1].path, "dictionary/accents_nn.json.gz");
        assert_eq!(int8[1].asset, "int8__dictionary__accents_nn.json.gz");
        assert_eq!(int8[1].size, 845_996);
        assert_eq!(
            int8[1].sha256,
            "8395664000b80c1afe09bfea3650945b0933482b8e3dee5bb9d429eb18c44935"
        );
        let fp32 = variant_files(&manifest, Variant::Fp32).expect("fp32 variant");
        assert_eq!(fp32.len(), 1);
        assert_eq!(fp32[0].asset, "fp32__NOTICE.txt");
    }

    #[test]
    fn manifest_rejects_a_wrong_format_version() {
        let bytes = manifest_bytes(
            FORMAT_VERSION + 1,
            COMPONENT,
            &[("int8", fixture_files().as_slice())],
        );
        let error = variant_files(&parse_manifest(&bytes).unwrap(), Variant::Int8)
            .expect_err("newer format is rejected");
        assert!(error.contains("unsupported component format 2"), "{error}");
    }

    #[test]
    fn manifest_rejects_another_component() {
        let bytes = manifest_bytes(
            FORMAT_VERSION,
            "teratts",
            &[("int8", fixture_files().as_slice())],
        );
        let error = variant_files(&parse_manifest(&bytes).unwrap(), Variant::Int8)
            .expect_err("foreign component is rejected");
        assert!(error.contains("teratts"), "{error}");
    }

    #[test]
    fn manifest_rejects_an_unknown_variant() {
        let manifest = parse_manifest(&fixture_manifest()).unwrap();
        let error = variant_files(&manifest, Variant::Fp32)
            .expect_err("only int8 is published in the fixture");
        assert!(error.contains("\"fp32\""), "{error}");
    }

    #[test]
    fn manifest_rejects_a_variant_without_files_and_invalid_json() {
        let empty = manifest_bytes(FORMAT_VERSION, COMPONENT, &[("int8", &[])]);
        let error = variant_files(&parse_manifest(&empty).unwrap(), Variant::Int8)
            .expect_err("empty variant is rejected");
        assert!(error.contains("lists no files"), "{error}");

        let error = parse_manifest(b"{not json").expect_err("malformed JSON is rejected");
        assert!(error.contains("invalid component manifest JSON"), "{error}");
    }

    /// The size/hash checks run per file against the bytes on disk; a manifest
    /// whose entry no longer matches must be re-downloaded, not trusted.
    #[tokio::test]
    async fn parsed_entries_are_verified_against_size_and_hash_on_disk() {
        let files =
            variant_files(&parse_manifest(&fixture_manifest()).unwrap(), Variant::Int8).unwrap();
        let entry = &files[0];
        let dir = tempfile::TempDir::new().unwrap();
        let dest = dir.path().join(&entry.path);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();

        tokio::fs::write(&dest, TOKENIZER).await.unwrap();
        assert!(bundle_download::file_is_valid(&dest, entry).await);

        tokio::fs::write(&dest, b"short").await.unwrap();
        assert!(
            !bundle_download::file_is_valid(&dest, entry).await,
            "size mismatch must invalidate the file"
        );

        let mut same_size_wrong_hash = TOKENIZER.to_vec();
        same_size_wrong_hash[0] = b'X';
        tokio::fs::write(&dest, same_size_wrong_hash).await.unwrap();
        assert!(
            !bundle_download::file_is_valid(&dest, entry).await,
            "hash mismatch must invalidate the file"
        );
    }

    // --- state ---

    #[test]
    fn status_reports_a_missing_component() {
        let dir = tempfile::TempDir::new().unwrap();
        assert_eq!(
            status(dir.path()),
            ComponentStatus {
                installed: false,
                variant: None,
                bytes: 0,
            }
        );
        assert_eq!(installed_variant(dir.path()), None);
    }

    #[test]
    fn status_prefers_the_recorded_variant_and_falls_back_to_the_directory_probe() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);

        // No record yet: the probe finds the only complete variant, exactly
        // like the engine's own detection.
        write_variant(&root, Variant::Int8);
        assert_eq!(installed_variant(&root), Some(Variant::Int8));
        let probed = status(&root);
        assert!(probed.installed);
        assert_eq!(probed.variant.as_deref(), Some("int8"));
        assert!(probed.bytes >= TOKENIZER.len() as u64);

        // Both variants present: the record decides.
        write_variant(&root, Variant::Fp32);
        std::fs::write(root.join(INSTALLED_RECORD), br#"{"variant":"fp32"}"#).unwrap();
        assert_eq!(installed_variant(&root), Some(Variant::Fp32));

        // A record pointing at a missing directory is not installed: the
        // engine follows the record and would fall back to the dictionary.
        std::fs::remove_dir_all(variant_dir(&root, Variant::Fp32)).unwrap();
        std::fs::write(root.join(INSTALLED_RECORD), br#"{"variant":"fp32"}"#).unwrap();
        assert_eq!(installed_variant(&root), None);
        assert!(!status(&root).installed);
    }

    // --- download / install / delete ---

    /// Minimal HTTP fixture: serves a fixed path → body map until dropped.
    struct FixtureServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl FixtureServer {
        fn start(routes: BTreeMap<String, Vec<u8>>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture server");
            let address = listener.local_addr().expect("fixture address");
            let stop = Arc::new(AtomicBool::new(false));
            let stop_in_thread = Arc::clone(&stop);
            let handle = std::thread::spawn(move || {
                loop {
                    let Ok((mut stream, _)) = listener.accept() else {
                        break;
                    };
                    if stop_in_thread.load(Ordering::SeqCst) {
                        break;
                    }
                    let Some(path) = read_request_path(&mut stream) else {
                        continue;
                    };
                    let (status, body) = match routes.get(&path) {
                        Some(body) => ("200 OK", body.as_slice()),
                        None => ("404 Not Found", b"not found".as_slice()),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(body);
                    let _ = stream.flush();
                }
            });
            Self {
                base_url: format!("http://{address}"),
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for FixtureServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            // Wake the blocking accept() so the thread observes the flag.
            if let Some(address) = self.base_url.strip_prefix("http://") {
                let _ = TcpStream::connect(address);
            }
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn read_request_path(stream: &mut TcpStream) -> Option<String> {
        let mut request = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let read = stream.read(&mut chunk).ok()?;
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let head = String::from_utf8_lossy(&request).into_owned();
        head.split_whitespace().nth(1).map(str::to_string)
    }

    /// Release routes for `variants`, with the manifest at `/manifest.json`.
    fn release_routes(
        variants: &[FixtureVariant<'_>],
        manifest: Vec<u8>,
    ) -> BTreeMap<String, Vec<u8>> {
        let mut routes = BTreeMap::new();
        routes.insert("/manifest.json".to_string(), manifest);
        for (id, files) in variants {
            for (path, body) in files.iter() {
                routes.insert(format!("/{id}__{}", path.replace('/', "__")), body.to_vec());
            }
        }
        routes
    }

    #[tokio::test]
    async fn download_installs_the_variant_and_records_it() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);
        let files = fixture_files();
        let server = FixtureServer::start(release_routes(
            &[("int8", files.as_slice())],
            fixture_manifest(),
        ));

        download(&root, Variant::Int8, &server.base_url, &emitter())
            .await
            .expect("int8 downloads and installs");

        assert_eq!(installed_variant(&root), Some(Variant::Int8));
        assert_eq!(
            std::fs::read(root.join("int8/nn_omograph/tokenizer.json")).unwrap(),
            TOKENIZER
        );
        let record: InstalledRecord =
            serde_json::from_slice(&std::fs::read(root.join(INSTALLED_RECORD)).unwrap()).unwrap();
        assert_eq!(record.variant, "int8");
        assert!(
            !root.join("int8/manifest.json").exists(),
            "the fetched manifest is a download artefact, not a component file"
        );
        assert!(!model_lifecycle::staging_dir(&root).exists());
    }

    #[tokio::test]
    async fn downloading_the_other_variant_replaces_the_installed_one() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);
        let int8 = fixture_files();
        let fp32 = fixture_files();
        let server = FixtureServer::start(release_routes(
            &[("int8", int8.as_slice()), ("fp32", fp32.as_slice())],
            manifest_bytes(
                FORMAT_VERSION,
                COMPONENT,
                &[("int8", int8.as_slice()), ("fp32", fp32.as_slice())],
            ),
        ));

        download(&root, Variant::Int8, &server.base_url, &emitter())
            .await
            .expect("int8 installs");
        download(&root, Variant::Fp32, &server.base_url, &emitter())
            .await
            .expect("fp32 replaces int8");

        assert_eq!(installed_variant(&root), Some(Variant::Fp32));
        assert!(!variant_dir(&root, Variant::Int8).exists());
        let record: InstalledRecord =
            serde_json::from_slice(&std::fs::read(root.join(INSTALLED_RECORD)).unwrap()).unwrap();
        assert_eq!(record.variant, "fp32");
    }

    #[tokio::test]
    async fn checksum_mismatch_leaves_the_previous_variant_installed() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);
        let files = fixture_files();
        let server = FixtureServer::start(release_routes(
            &[("int8", files.as_slice())],
            fixture_manifest(),
        ));
        download(&root, Variant::Int8, &server.base_url, &emitter())
            .await
            .expect("int8 installs");

        // A second release whose manifest promises the fixture bytes but
        // serves different ones: the files fail verification.
        let mut routes = BTreeMap::new();
        routes.insert(
            "/manifest.json".to_string(),
            manifest_bytes(FORMAT_VERSION, COMPONENT, &[("fp32", files.as_slice())]),
        );
        for (path, _) in &files {
            routes.insert(
                format!("/fp32__{}", path.replace('/', "__")),
                b"corrupted".to_vec(),
            );
        }
        let broken = FixtureServer::start(routes);
        let error = download(&root, Variant::Fp32, &broken.base_url, &emitter())
            .await
            .expect_err("corrupted payload is rejected");
        match error {
            TtsError::Ttsd { code, .. } => assert_eq!(code, "bundle_checksum_failed"),
            other => panic!("expected a typed checksum error, got {other:?}"),
        }

        assert_eq!(installed_variant(&root), Some(Variant::Int8));
        assert!(!variant_dir(&root, Variant::Fp32).exists());
        assert!(!model_lifecycle::staging_dir(&root).exists());
    }

    #[tokio::test]
    async fn a_rejected_manifest_installs_nothing() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);
        let files = fixture_files();
        let server = FixtureServer::start(release_routes(
            &[("int8", files.as_slice())],
            manifest_bytes(FORMAT_VERSION + 1, COMPONENT, &[("int8", files.as_slice())]),
        ));

        let error = download(&root, Variant::Int8, &server.base_url, &emitter())
            .await
            .expect_err("newer format is rejected before any file is kept");
        match error {
            TtsError::Ttsd { code, .. } => assert_eq!(code, "bundle_manifest_invalid"),
            other => panic!("expected a typed manifest error, got {other:?}"),
        }
        assert!(!root.exists());
        assert!(!model_lifecycle::staging_dir(&root).exists());
    }

    #[tokio::test]
    async fn delete_removes_both_variants_the_record_and_staging() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);
        write_variant(&root, Variant::Int8);
        write_variant(&root, Variant::Fp32);
        std::fs::write(root.join(INSTALLED_RECORD), br#"{"variant":"int8"}"#).unwrap();
        let staging = model_lifecycle::staging_dir(&root);
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("leftover"), b"x").unwrap();

        let freed = delete(&root).await.expect("component is deleted");
        assert!(freed >= 2 * TOKENIZER.len() as u64);
        assert!(!root.exists());
        assert!(!staging.exists());
        assert!(!status(&root).installed);

        assert_eq!(delete(&root).await.unwrap(), 0);
    }

    #[test]
    fn variant_parse_accepts_only_the_published_ids() {
        assert_eq!(Variant::parse("int8").unwrap(), Variant::Int8);
        assert_eq!(Variant::parse("fp32").unwrap(), Variant::Fp32);
        assert!(Variant::parse("int4").is_err());
        assert!(Variant::parse("").is_err());
    }

    /// The engine only loads a variant whose probe file exists; a manifest
    /// missing it must not replace the working variant.
    #[tokio::test]
    async fn commit_keeps_the_working_variant_when_staging_lacks_the_probe() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);
        write_variant(&root, Variant::Int8);
        let staging = model_lifecycle::staging_dir(&root);
        std::fs::create_dir_all(staging.join("nn_omograph")).unwrap();

        let error = commit(&root, &staging, Variant::Fp32)
            .await
            .expect_err("a staging dir without the probe is rejected");
        assert!(error.to_string().contains("nn_omograph/tokenizer.json"));
        assert_eq!(installed_variant(&root), Some(Variant::Int8));
        assert!(!variant_dir(&root, Variant::Fp32).exists());
    }

    #[tokio::test]
    async fn a_killed_commit_is_healed_from_the_retired_copy() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path().join(COMPONENT);
        write_variant(&root, Variant::Int8);
        std::fs::write(root.join(INSTALLED_RECORD), br#"{"variant":"int8"}"#).unwrap();
        std::fs::rename(variant_dir(&root, Variant::Int8), root.join("int8.retired")).unwrap();
        assert!(!status(&root).installed);

        recover_retired(&root, Variant::Int8).await.unwrap();
        assert_eq!(installed_variant(&root), Some(Variant::Int8));
        assert!(!root.join("int8.retired").exists());
    }

    #[tokio::test]
    async fn delete_refuses_a_directory_that_is_not_the_component() {
        let dir = tempfile::TempDir::new().unwrap();
        let voices = dir.path().join("voices");
        std::fs::create_dir_all(&voices).unwrap();

        let error = delete(&voices)
            .await
            .expect_err("foreign directory is kept");
        assert!(error.to_string().contains("not the accent component"));
        assert!(voices.exists());
    }
}
