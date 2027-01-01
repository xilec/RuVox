use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use parking_lot::{Mutex, RwLock};
use thiserror::Error;
use uuid::Uuid;

use crate::storage::eviction;
pub use crate::storage::eviction::{EvictStats, StartupCleanupStats, SweepStats};
use crate::storage::schema::{
    EntryAssets, EntryId, EntrySource, EntryStatus, HistoryFile, TextEntry, TextFormat, Timestamps,
    UIConfig, WordTimestamp,
};
use crate::storage::title::derive_title;

const HISTORY_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("entry not found: {0}")]
    NotFound(EntryId),
    #[error("per-user data dir unavailable (dirs resolution returned None)")]
    NoDataDir,
    #[error("per-user config dir unavailable (dirs resolution returned None)")]
    NoConfigDir,
}

pub type Result<T> = std::result::Result<T, StorageError>;

/// Outcome of a [`StorageService::migrate_wav_audio_to_opus`] sweep.
#[derive(Debug, Default, Clone, Copy)]
pub struct AudioMigrationStats {
    /// Entries whose `audio_path` still pointed at a `.wav`.
    pub considered: usize,
    /// Successfully transcoded → entry updated → source `.wav` removed.
    pub migrated: usize,
    /// Entry pointed at a `.wav` that was no longer on disk.
    pub skipped_missing: usize,
    /// Encode or persist step failed; the source `.wav` is left in place.
    pub failed: usize,
}

pub struct StorageService {
    /// Data root: holds `history.json` and `audio/`.
    data_dir: PathBuf,
    pub(super) audio_dir: PathBuf,
    history_path: PathBuf,
    config_path: PathBuf,
    pub(super) entries: Arc<RwLock<HashMap<EntryId, TextEntry>>>,
    /// Serialises config read-modify-write cycles. `load_config` and
    /// `save_config` are separate filesystem operations, so two writers that
    /// patch different fields would each persist a snapshot taken before the
    /// other's save (lost update, issue #365). `update_config_with` holds this
    /// for the whole cycle, `save_config` for its single write.
    config_update_lock: Mutex<()>,
}

impl StorageService {
    /// Construct using the default per-user roots (resolved per-OS by
    /// [`crate::paths::data_root`] / [`crate::paths::config_root`], e.g.
    /// `~/.local/share/ruvox/` + `~/.config/ruvox/` on Linux), migrating the
    /// legacy single-root layout first (see [`crate::storage::legacy_layout`]).
    pub fn new() -> Result<Self> {
        let data_dir = crate::paths::data_root().ok_or(StorageError::NoDataDir)?;
        let config_dir = crate::paths::config_root().ok_or(StorageError::NoConfigDir)?;
        super::legacy_layout::migrate_legacy_layout(&data_dir, &config_dir);
        Self::with_data_and_config_dirs(data_dir, config_dir)
    }

    /// Construct with history, audio, and config colocated under one root —
    /// the pre-XDG layout shape, kept for tests so existing fixtures stay
    /// meaningful. Production uses split roots via [`Self::new`].
    pub fn with_cache_dir(cache_dir: PathBuf) -> Result<Self> {
        Self::with_data_and_config_dirs(cache_dir.clone(), cache_dir)
    }

    /// Construct with explicit split roots: `data_dir` holds `history.json`
    /// and `audio/`, `config_dir` holds `config.json`.
    pub fn with_data_and_config_dirs(data_dir: PathBuf, config_dir: PathBuf) -> Result<Self> {
        let audio_dir = data_dir.join("audio");
        let history_path = data_dir.join("history.json");
        let config_path = config_dir.join("config.json");

        fs::create_dir_all(&audio_dir)?;
        fs::create_dir_all(&config_dir)?;

        let entries = Arc::new(RwLock::new(HashMap::new()));

        let service = Self {
            data_dir,
            audio_dir,
            history_path,
            config_path,
            entries,
            config_update_lock: Mutex::new(()),
        };

        service.load_history()?;
        Ok(service)
    }

    /// The per-user data root (`history.json` + `audio/`). Exposed to the UI
    /// via the `get_cache_dir` IPC command.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    // ── History persistence ────────────────────────────────────────────────

    fn load_history(&self) -> Result<()> {
        if !self.history_path.exists() {
            return Ok(());
        }

        let raw = match fs::read_to_string(&self.history_path) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("failed to read history.json: {e}");
                return Ok(());
            }
        };

        let history_file: HistoryFile = match serde_json::from_str(&raw) {
            Ok(h) => h,
            Err(e) => {
                tracing::warn!("history.json is corrupted ({e}), backing up and starting fresh");
                let bak = self.history_path.with_extension("json.bak");
                if let Err(re) = fs::rename(&self.history_path, &bak) {
                    tracing::error!("failed to back up corrupted history.json: {re}");
                }
                return Ok(());
            }
        };

        // Stub: just check version; real migration lives here when HISTORY_VERSION increments.
        if history_file.version > HISTORY_VERSION {
            tracing::warn!(
                "history.json version {} is newer than supported {}; loading anyway",
                history_file.version,
                HISTORY_VERSION
            );
        }

        let mut map = self.entries.write();
        let mut needs_save = false;

        for mut entry in history_file.entries {
            if self.validate_entry_status(&mut entry) {
                needs_save = true;
            }
            map.insert(entry.id, entry);
        }
        drop(map);

        if needs_save {
            self.save_history()?;
        }

        Ok(())
    }

    /// Message shown on entries whose synthesis died with the process.
    const INTERRUPTED_MESSAGE: &str = "Синтез прерван при закрытии приложения";
    /// A pending entry whose recording was deliberately removed already has
    /// an explanation; it is not an interrupted synthesis.
    const RECORDING_REMOVED_MESSAGE: &str = "Запись удалена из кэша — перегенерируйте";

    /// Returns true when the entry was modified (status fixed).
    /// A queued or running entry with no usable recording has no runner after
    /// a restart: the synthesis task lived only in the process that died. It
    /// becomes `error` with an explicit message instead of promising work in
    /// «В очереди» forever; the user can regenerate it.
    fn validate_entry_status(&self, entry: &mut TextEntry) -> bool {
        if let Some(ref audio_filename) = entry.audio_path.clone() {
            let audio_path = self.audio_dir.join(audio_filename);
            if audio_path.exists() {
                if entry.status != EntryStatus::Ready {
                    entry.status = EntryStatus::Ready;
                    return true;
                }
            } else {
                // File is gone — reset audio metadata.
                entry.audio_path = None;
                entry.timestamps_path = None;
                entry.duration_sec = None;
                entry.audio_generated_at = None;
                entry.generation = None;
                if matches!(entry.status, EntryStatus::Pending | EntryStatus::Processing)
                    && entry.error_message.is_none()
                {
                    entry.status = EntryStatus::Error;
                    entry.error_message = Some(Self::INTERRUPTED_MESSAGE.to_string());
                    return true;
                }
                if entry.status == EntryStatus::Ready {
                    entry.status = EntryStatus::Pending;
                    entry.error_message = Some(Self::RECORDING_REMOVED_MESSAGE.to_string());
                    return true;
                }
            }
        } else {
            match entry.status {
                // No synthesis task survives a restart; do not leave the card
                // waiting for a runner that no longer exists.
                EntryStatus::Pending | EntryStatus::Processing if entry.error_message.is_none() => {
                    entry.status = EntryStatus::Error;
                    entry.error_message = Some(Self::INTERRUPTED_MESSAGE.to_string());
                    return true;
                }
                // Already explained by eviction or a missing-file repair.
                EntryStatus::Pending | EntryStatus::Processing => {}
                // Ready but no audio_path — inconsistent state, reset.
                EntryStatus::Ready => {
                    entry.status = EntryStatus::Pending;
                    entry.error_message = Some(Self::RECORDING_REMOVED_MESSAGE.to_string());
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn save_history(&self) -> Result<()> {
        let map = self.entries.read();

        // Normalise runtime-only Playing status to Ready before persisting.
        let entries: Vec<TextEntry> = map
            .values()
            .map(|e| {
                let mut e = e.clone();
                if e.status == EntryStatus::Playing {
                    e.status = EntryStatus::Ready;
                }
                e
            })
            .collect();

        let history_file = HistoryFile {
            version: HISTORY_VERSION,
            entries,
        };

        let json = serde_json::to_string_pretty(&history_file)?;
        write_atomic(&self.history_path, json.as_bytes())?;
        Ok(())
    }

    // ── CRUD ───────────────────────────────────────────────────────────────

    /// Add a new entry with an auto-generated UUID. Persists history.
    pub fn add_entry(&self, original_text: String) -> Result<TextEntry> {
        self.add_entry_with_source(original_text, None, None, None, None)
    }

    /// Add a new entry with an explicit source format, sanitized HTML source
    /// (HTML ingestion path), the ingestion source annotation and the
    /// local-resource metadata prepared by ingestion. Persists history.
    pub fn add_entry_with_source(
        &self,
        original_text: String,
        format: Option<TextFormat>,
        html_source: Option<String>,
        source: Option<EntrySource>,
        assets: Option<EntryAssets>,
    ) -> Result<TextEntry> {
        // Strip the UTF-8 BOM if present (matches what the prior Qt-based build did,
        // keeping cached entries identical between the two implementations).
        let clean_text = original_text
            .strip_prefix('\u{feff}')
            .unwrap_or(&original_text)
            .to_string();
        let title = derive_title(&clean_text);

        let entry = TextEntry {
            id: Uuid::new_v4(),
            original_text: clean_text,
            normalized_text: None,
            status: EntryStatus::Pending,
            format,
            display_mode: None,
            html_source,
            source,
            source_path: assets.as_ref().map(|a| a.source_path.clone()),
            asset_mode: assets.as_ref().map(|a| a.mode),
            asset_dir: assets.as_ref().and_then(|a| a.asset_dir.clone()),
            asset_fallback_count: assets.as_ref().map_or(0, |a| a.fallback_count),
            title,
            note: None,
            important: false,
            created_at: Utc::now().naive_utc(),
            audio_path: None,
            timestamps_path: None,
            duration_sec: None,
            audio_generated_at: None,
            was_regenerated: false,
            generation_count: 0,
            generation: None,
            error_message: None,
        };

        self.entries.write().insert(entry.id, entry.clone());
        self.save_history()?;
        Ok(entry)
    }

    pub fn get_entry(&self, id: &EntryId) -> Option<TextEntry> {
        self.entries.read().get(id).cloned()
    }

    /// Display title for a known entry without cloning its full text.
    pub fn entry_display_title(&self, id: &EntryId) -> Option<String> {
        let entries = self.entries.read();
        entries
            .get(id)
            .map(|entry| crate::storage::title::display_title(Some(entry)))
    }

    /// Replace an existing entry. Saves history.
    pub fn update_entry(&self, entry: TextEntry) -> Result<()> {
        self.entries.write().insert(entry.id, entry);
        self.save_history()
    }

    /// Compare-and-set update of a single entry. Acquires the write lock,
    /// evaluates `predicate` against the current entry, and — only when it
    /// returns `true` — applies `mutate` and persists. The predicate check and
    /// the mutation run under one lock hold, so a concurrent read-decide-write
    /// (e.g. a synthesis completion vs. `cancel_entry`) cannot persist a stale
    /// clone over a transition that already applied (issue #179).
    ///
    /// Returns `true` when the entry existed and the predicate matched — the
    /// mutation was applied. Returns `false`, writing nothing, when the entry
    /// is absent or the predicate rejected it. Persistence is best-effort: the
    /// in-memory map is the source of truth, matching [`Self::update_entry`].
    pub fn update_entry_if<F, M>(&self, id: &EntryId, predicate: F, mutate: M) -> bool
    where
        F: FnOnce(&TextEntry) -> bool,
        M: FnOnce(&mut TextEntry),
    {
        let mut map = self.entries.write();
        let Some(entry) = map.get_mut(id) else {
            return false;
        };
        if !predicate(entry) {
            return false;
        }
        mutate(entry);
        // Drop the write guard before persisting: `save_history` re-acquires a
        // read lock on the same (non-reentrant) RwLock, so holding the write
        // guard here would deadlock. The in-memory mutation is already
        // committed, so the snapshot saved reflects it.
        drop(map);
        let _ = self.save_history();
        true
    }

    /// Delete entry and its audio + timestamps files.
    pub fn delete_entry(&self, id: &EntryId) -> Result<()> {
        let entry = {
            let map = self.entries.read();
            map.get(id).cloned()
        };

        if let Some(entry) = entry {
            if let Some(ref filename) = entry.audio_path {
                remove_file_if_exists(&self.audio_dir.join(filename));
            }
            if let Some(ref filename) = entry.timestamps_path {
                remove_file_if_exists(&self.audio_dir.join(filename));
            }
            if let Some(ref dir) = entry.asset_dir {
                // Only folders created by ingestion are named here; never
                // follow a path supplied from outside the entry record.
                let folder = self.data_dir.join("sources").join(dir);
                if folder.is_dir() {
                    let _ = fs::remove_dir_all(folder);
                }
            }
            self.entries.write().remove(id);
            self.save_history()?;
        }
        Ok(())
    }

    /// Delete only the audio + timestamps files; keeps the text entry as Pending.
    pub fn delete_audio(&self, id: &EntryId) -> Result<()> {
        let mut map = self.entries.write();
        let entry = map.get_mut(id).ok_or(StorageError::NotFound(*id))?;

        if let Some(ref filename) = entry.audio_path.take() {
            remove_file_if_exists(&self.audio_dir.join(filename));
        }
        if let Some(ref filename) = entry.timestamps_path.take() {
            remove_file_if_exists(&self.audio_dir.join(filename));
        }
        entry.status = EntryStatus::Pending;
        // Distinguish deliberate cache eviction from a synthesis that died:
        // startup validation must not relabel this entry as interrupted.
        entry.error_message = Some(Self::RECORDING_REMOVED_MESSAGE.to_string());
        entry.audio_generated_at = None;
        entry.duration_sec = None;
        // The snapshot describes the deleted audio; the count survives like
        // `was_regenerated` so it still pairs with regeneration.
        entry.generation = None;
        drop(map);

        self.save_history()
    }

    /// All entries sorted by `created_at`, newest first.
    pub fn get_all_entries(&self) -> Vec<TextEntry> {
        let mut entries: Vec<TextEntry> = self.entries.read().values().cloned().collect();
        entries.sort_by_key(|e| std::cmp::Reverse(e.created_at));
        entries
    }

    // ── Migration: legacy `.wav` → Ogg-Opus ────────────────────────────────

    /// Walk every entry whose `audio_path` still points at a `.wav` file and
    /// transcode it to Ogg-Opus in place: encode → update entry → delete the
    /// source `.wav`. Idempotent — already-`.opus` and missing files are
    /// skipped silently. Per-entry failures are logged but do not abort the
    /// walk; the returned [`AudioMigrationStats`] tells the caller how many
    /// items fell into each bucket.
    ///
    /// Blocking: encoding is CPU-bound — call this from a blocking context
    /// (e.g. `tokio::task::spawn_blocking`).
    pub fn migrate_wav_audio_to_opus(&self) -> AudioMigrationStats {
        let mut stats = AudioMigrationStats::default();

        let candidates: Vec<TextEntry> = self
            .entries
            .read()
            .values()
            .filter(|e| e.audio_path.as_deref().is_some_and(|p| p.ends_with(".wav")))
            .cloned()
            .collect();

        for entry in candidates {
            stats.considered += 1;
            let Some(wav_filename) = entry.audio_path.as_deref() else {
                continue;
            };
            let wav_path = self.audio_dir.join(wav_filename);
            if !wav_path.exists() {
                tracing::warn!(
                    "migration: entry {} has audio_path={wav_filename} but file is missing — skipping",
                    entry.id
                );
                stats.skipped_missing += 1;
                continue;
            }

            let opus_path = match crate::audio::replace_wav_with_opus(&wav_path) {
                Ok(p) => p,
                Err(e) => {
                    tracing::error!(
                        "migration: failed to encode {wav_filename} for entry {}: {e}",
                        entry.id
                    );
                    stats.failed += 1;
                    continue;
                }
            };

            let opus_filename = match opus_path.file_name().and_then(|n| n.to_str()) {
                Some(name) => name.to_string(),
                None => {
                    tracing::error!(
                        "migration: produced opus path {:?} has no usable filename",
                        opus_path
                    );
                    stats.failed += 1;
                    continue;
                }
            };

            let mut updated = entry.clone();
            updated.audio_path = Some(opus_filename.clone());
            if let Err(e) = self.update_entry(updated) {
                tracing::error!(
                    "migration: failed to persist updated audio_path for {}: {e}",
                    entry.id
                );
                stats.failed += 1;
                continue;
            }

            stats.migrated += 1;
            tracing::info!("migration: {} → {}", wav_filename, opus_filename);
        }

        stats
    }

    // ── Cache cleanup ──────────────────────────────────────────────────────
    //
    // Implementations live in [`crate::storage::eviction`]; the methods below
    // delegate so external callers keep using the `StorageService` surface.

    pub fn sweep_orphans(&self) -> Result<SweepStats> {
        eviction::sweep_orphans(self)
    }

    pub fn evict_to_size(&self, target_bytes: u64, delete_texts: bool) -> Result<EvictStats> {
        eviction::evict_to_size(self, target_bytes, delete_texts)
    }

    pub fn evict_all(&self, delete_texts: bool) -> Result<EvictStats> {
        eviction::evict_all(self, delete_texts)
    }

    pub fn run_startup_cleanup(&self, target_bytes: u64) -> Result<StartupCleanupStats> {
        eviction::run_startup_cleanup(self, target_bytes)
    }

    // ── Audio / Timestamps ─────────────────────────────────────────────────

    /// Write raw audio bytes. Returns the relative filename (for `TextEntry.audio_path`).
    /// On-disk format is Ogg-Opus (transcoded by `crate::audio` before this is called
    /// in production paths); the extension is fixed to `.opus`.
    pub fn save_audio(&self, id: &EntryId, audio_bytes: &[u8]) -> Result<String> {
        let filename = format!("{id}.opus");
        let path = self.audio_dir.join(&filename);
        fs::write(path, audio_bytes)?;
        Ok(filename)
    }

    /// Write word timestamps. Returns the relative filename (for `TextEntry.timestamps_path`).
    pub fn save_timestamps(&self, id: &EntryId, timestamps: &[WordTimestamp]) -> Result<String> {
        let filename = format!("{id}.timestamps.json");
        let path = self.audio_dir.join(&filename);
        let wrapper = Timestamps {
            words: timestamps.to_vec(),
        };
        let json = serde_json::to_string_pretty(&wrapper)?;
        write_atomic(&path, json.as_bytes())?;
        Ok(filename)
    }

    pub fn load_timestamps(&self, id: &EntryId) -> Result<Option<Vec<WordTimestamp>>> {
        let timestamps_path = {
            let map = self.entries.read();
            match map.get(id) {
                None => return Ok(None),
                Some(e) => e.timestamps_path.clone(),
            }
        };

        let Some(filename) = timestamps_path else {
            return Ok(None);
        };

        let path = self.audio_dir.join(&filename);
        if !path.exists() {
            return Ok(None);
        }

        let raw = fs::read_to_string(&path)?;
        let wrapper: Timestamps = serde_json::from_str(&raw)?;
        Ok(Some(wrapper.words))
    }

    /// Resolve the full path to the audio WAV file, if it exists on disk.
    pub fn get_audio_path(&self, id: &EntryId) -> Option<PathBuf> {
        let map = self.entries.read();
        let filename = map.get(id)?.audio_path.as_ref()?.clone();
        let full = self.audio_dir.join(filename);
        if full.exists() { Some(full) } else { None }
    }

    // ── Stats ──────────────────────────────────────────────────────────────

    /// Total size of all files in the audio directory, in bytes.
    pub fn get_cache_size(&self) -> Result<u64> {
        let mut total: u64 = 0;
        for entry in fs::read_dir(&self.audio_dir)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_file() {
                total += meta.len();
            }
        }
        Ok(total)
    }

    /// Number of audio files (`.wav` legacy + `.opus`) in the audio directory.
    pub fn get_audio_count(&self) -> Result<u32> {
        let mut count: u32 = 0;
        for entry in fs::read_dir(&self.audio_dir)? {
            let entry = entry?;
            match entry.path().extension().and_then(|e| e.to_str()) {
                Some("opus") | Some("wav") => count += 1,
                _ => {}
            }
        }
        Ok(count)
    }

    // ── Config ─────────────────────────────────────────────────────────────

    pub fn load_config(&self) -> Result<UIConfig> {
        if !self.config_path.exists() {
            return Ok(UIConfig::default());
        }
        let raw = match fs::read_to_string(&self.config_path) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("failed to read config.json: {e}");
                return Ok(UIConfig::default());
            }
        };
        let mut config: UIConfig = match serde_json::from_str(&raw) {
            Ok(config) => config,
            Err(e) => {
                tracing::warn!("config.json is corrupted ({e}), backing up and using defaults");
                let bak = self.config_path.with_extension("json.bak");
                if let Err(re) = fs::rename(&self.config_path, &bak) {
                    tracing::error!("failed to back up corrupted config.json: {re}");
                }
                return Ok(UIConfig::default());
            }
        };
        // Canonicalize the text-shaping modes and the reading typography so
        // configs written by earlier builds (legacy "skip", unknown width
        // values, out-of-range scales) resolve to values the pipeline and the
        // viewer understand.
        config.code_block_mode = UIConfig::canonical_code_block_mode(&config.code_block_mode);
        config.image_mode = UIConfig::canonical_image_mode(&config.image_mode);
        config.english_reading = UIConfig::canonical_english_reading(&config.english_reading);
        config.reading_width = UIConfig::canonical_reading_width(&config.reading_width).to_owned();
        config.reading_scale = UIConfig::clamp_reading_scale(config.reading_scale);
        config.import_asset_mode = UIConfig::canonical_import_asset_mode(&config.import_asset_mode);
        Ok(config)
    }

    /// Persist a whole configuration, replacing every field.
    ///
    /// Takes the same lock as [`Self::update_config_with`], so a full save
    /// cannot slip between another writer's load and persist. Prefer
    /// `update_config_with` whenever the new config is derived from the stored
    /// one: this call writes the caller's whole snapshot, so a field another
    /// writer changed after that snapshot was loaded is reverted.
    pub fn save_config(&self, config: &UIConfig) -> Result<()> {
        let _guard = self.config_update_lock.lock();
        self.write_config(config)
    }

    /// Read-modify-write the config under one lock and persist the result.
    ///
    /// The whole cycle — [`Self::load_config`], `mutate`, [`Self::write_config`]
    /// — runs under the config write lock, so concurrent writers patch the
    /// *current* config instead of persisting snapshots taken before each
    /// other's saves (lost update, issue #365). Returns the persisted config.
    pub fn update_config_with<F>(&self, mutate: F) -> Result<UIConfig>
    where
        F: FnOnce(&mut UIConfig),
    {
        let _guard = self.config_update_lock.lock();
        let mut config = self.load_config()?;
        mutate(&mut config);
        self.write_config(&config)?;
        Ok(config)
    }

    /// Write `config` atomically. The caller holds `config_update_lock`.
    fn write_config(&self, config: &UIConfig) -> Result<()> {
        let json = serde_json::to_string_pretty(config)?;
        write_atomic(&self.config_path, json.as_bytes())?;
        Ok(())
    }
}

// ── Helpers ────────────────────────────────────────────────────────────────

/// Write to `<path>.tmp` then atomically rename to `<path>`.
fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn remove_file_if_exists(path: &Path) {
    if path.exists()
        && let Err(e) = fs::remove_file(path)
    {
        tracing::warn!("failed to remove file {}: {e}", path.display());
    }
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::schema::{DisplayMode, GenerationParams};
    use crate::storage::test_util::{
        add_entry_at, make_service, update_entry_with, write_history, write_sine_wav,
        write_sine_wav_i16,
    };
    use tempfile::TempDir;

    #[test]
    fn new_creates_dirs() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().join("ruvox_test");
        StorageService::with_cache_dir(cache.clone()).unwrap();
        assert!(cache.exists());
        assert!(cache.join("audio").exists());
    }

    /// Fresh split roots must both be created on init (spec: "First launch
    /// creates both directory trees"), and each root must hold exactly its
    /// own kind of file: history + audio under the data root, config.json
    /// under the config root.
    #[test]
    fn split_roots_create_both_trees_with_disjoint_contents() {
        let dir = TempDir::new().unwrap();
        let data = dir.path().join("data");
        let config = dir.path().join("config");

        let svc = StorageService::with_data_and_config_dirs(data.clone(), config.clone()).unwrap();
        assert!(data.join("audio").exists(), "data root with audio/ created");
        assert!(config.exists(), "config root created");

        let entry = svc.add_entry("разделение".to_string()).unwrap();
        svc.save_audio(&entry.id, b"OggS").unwrap();
        let cfg = UIConfig {
            speaker: "xenia".to_string(),
            ..UIConfig::default()
        };
        svc.save_config(&cfg).unwrap();

        assert!(data.join("history.json").exists());
        assert!(
            data.join("audio")
                .join(format!("{}.opus", entry.id))
                .exists()
        );
        assert!(config.join("config.json").exists());
        assert!(
            !data.join("config.json").exists(),
            "config must not leak into the data root"
        );
        assert!(
            !config.join("history.json").exists(),
            "history must not leak into the config root"
        );

        // Reload through the same split roots keeps both sides readable.
        let svc2 = StorageService::with_data_and_config_dirs(data.clone(), config.clone()).unwrap();
        assert_eq!(
            svc2.get_entry(&entry.id).unwrap().original_text,
            "разделение"
        );
        assert_eq!(svc2.load_config().unwrap().speaker, "xenia");
    }

    #[test]
    fn add_and_get_entry_roundtrip() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("Привет мир".to_string()).unwrap();
        let fetched = svc.get_entry(&entry.id).unwrap();
        assert_eq!(fetched.original_text, "Привет мир");
        assert_eq!(fetched.status, EntryStatus::Pending);
    }

    #[test]
    fn add_entry_strips_bom() {
        let (svc, _dir) = make_service();
        let text_with_bom = "\u{feff}hello".to_string();
        let entry = svc.add_entry(text_with_bom).unwrap();
        assert_eq!(entry.original_text, "hello");
    }

    #[test]
    fn add_entry_seeds_title_from_the_first_usable_line() {
        let (svc, _dir) = make_service();
        let cases = [
            ("## Установка\n\nТекст", Some("Установка")),
            ("- Первый пункт\n- Второй", Some("Первый пункт")),
            ("1. Первый шаг", Some("Первый шаг")),
            ("обычный текст", Some("обычный текст")),
            ("   \n\t\n", None),
            ("#\n- ", None),
        ];
        for (text, expected) in cases {
            let entry = svc.add_entry(text.to_string()).unwrap();
            assert_eq!(
                entry.title.as_deref(),
                expected,
                "seeded title for {text:?}"
            );
            assert_eq!(entry.note, None);
        }
    }

    #[test]
    fn seeded_title_survives_reload() {
        let (svc, dir) = make_service();
        let entry = svc.add_entry("## Заголовок\nТекст".to_string()).unwrap();
        assert_eq!(entry.title.as_deref(), Some("Заголовок"));

        let svc2 = StorageService::with_cache_dir(dir.path().to_path_buf()).unwrap();
        let loaded = svc2.get_entry(&entry.id).unwrap();
        assert_eq!(loaded.title.as_deref(), Some("Заголовок"));
    }

    #[test]
    fn update_entry_persists() {
        let (svc, dir) = make_service();
        let mut entry = svc.add_entry("original".to_string()).unwrap();
        entry.normalized_text = Some("normalized".to_string());
        entry.status = EntryStatus::Ready;
        svc.update_entry(entry.clone()).unwrap();

        // Reload from disk.
        let svc2 = StorageService::with_cache_dir(dir.path().to_path_buf()).unwrap();
        let loaded = svc2.get_entry(&entry.id).unwrap();
        assert_eq!(loaded.normalized_text.as_deref(), Some("normalized"));
    }

    #[test]
    fn delete_entry_removes_entry_and_files() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("to delete".to_string()).unwrap();
        let id = entry.id;

        // Save a fake audio file.
        let audio_filename = svc.save_audio(&id, b"RIFF fake wav").unwrap();
        let audio_path = svc.data_dir().join("audio").join(&audio_filename);
        assert!(audio_path.exists());

        // Update entry with audio path.
        update_entry_with(&svc, &entry, |e| {
            e.audio_path = Some(audio_filename.clone());
            e.status = EntryStatus::Ready;
        });

        svc.delete_entry(&id).unwrap();

        assert!(svc.get_entry(&id).is_none());
        assert!(!audio_path.exists());
    }

    #[test]
    fn get_all_entries_newest_first() {
        let (svc, _dir) = make_service();
        let base = chrono::Local::now().naive_local();
        let e1 = add_entry_at(&svc, "first", base);
        let e2 = add_entry_at(&svc, "second", base + chrono::Duration::seconds(1));

        let all = svc.get_all_entries();
        assert_eq!(all.len(), 2);
        // Newest first.
        assert_eq!(all[0].id, e2.id);
        assert_eq!(all[1].id, e1.id);
    }

    #[test]
    fn save_and_get_audio_path() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("audio test".to_string()).unwrap();
        let id = entry.id;

        let filename = svc.save_audio(&id, b"OggS fake").unwrap();
        assert_eq!(filename, format!("{id}.opus"));

        update_entry_with(&svc, &entry, |e| e.audio_path = Some(filename));

        let path = svc.get_audio_path(&id).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn save_and_load_timestamps_roundtrip() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("timestamps test".to_string()).unwrap();
        let id = entry.id;

        let words = vec![
            WordTimestamp {
                word: "привет".to_string(),
                start: 0.0,
                end: 0.4,
                original_pos: (0, 6),
            },
            WordTimestamp {
                word: "мир".to_string(),
                start: 0.5,
                end: 0.9,
                original_pos: (7, 10),
            },
        ];

        let filename = svc.save_timestamps(&id, &words).unwrap();
        assert_eq!(filename, format!("{id}.timestamps.json"));

        update_entry_with(&svc, &entry, |e| e.timestamps_path = Some(filename));

        let loaded = svc.load_timestamps(&id).unwrap().unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].word, "привет");
        assert_eq!(loaded[1].original_pos, (7, 10));
    }

    #[test]
    fn load_history_json_from_disk() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();

        // Sample history.json in the on-disk format.
        let on_disk_json = r#"{
            "version": 1,
            "entries": [
                {
                    "id": "550e8400-e29b-41d4-a716-446655440000",
                    "original_text": "Вызови getUserData() через API",
                    "normalized_text": "Вызови гет юзер дата через эй пи ай",
                    "status": "ready",
                    "created_at": "2025-01-15T10:30:00.123456",
                    "audio_path": null,
                    "timestamps_path": null,
                    "duration_sec": null,
                    "audio_generated_at": null,
                    "was_regenerated": false,
                    "error_message": null
                }
            ]
        }"#;
        fs::write(cache.join("history.json"), on_disk_json).unwrap();

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let all = svc.get_all_entries();
        assert_eq!(all.len(), 1);
        assert_eq!(
            all[0].normalized_text.as_deref(),
            Some("Вызови гет юзер дата через эй пи ай")
        );
        // A history.json written before the field existed loads with the
        // display choice unset (the viewer renders the source format).
        assert!(all[0].display_mode.is_none());
        // status was "ready" but audio_path is null → validate_statuses resets to pending.
        assert_eq!(all[0].status, EntryStatus::Pending);
    }

    /// Write a one-entry history in the given persisted status; the entry has
    /// no recording, as after a crash mid-synthesis.
    fn write_ownerless_history(cache: &Path, status: &str) -> Uuid {
        let id: Uuid = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        let history = format!(
            r#"{{
                "version": 1,
                "entries": [
                    {{
                        "id": "{id}",
                        "original_text": "interrupted",
                        "status": "{status}",
                        "created_at": "2025-01-01T00:00:00.000000"
                    }}
                ]
            }}"#
        );
        fs::write(cache.join("history.json"), history).unwrap();
        id
    }

    fn assert_interrupted_error(svc: &StorageService, id: &Uuid) {
        let entry = svc.get_entry(id).unwrap();
        assert_eq!(entry.status, EntryStatus::Error);
        assert_eq!(
            entry.error_message.as_deref(),
            Some(StorageService::INTERRUPTED_MESSAGE)
        );
    }

    #[test]
    fn pending_entry_without_a_runner_becomes_error() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        let id = write_ownerless_history(&cache, "pending");

        let svc = StorageService::with_cache_dir(cache.clone()).unwrap();
        assert_interrupted_error(&svc, &id);
        // The repair is persisted; a second load sees the same state.
        drop(svc);
        let reloaded = StorageService::with_cache_dir(cache).unwrap();
        assert_interrupted_error(&reloaded, &id);
    }

    #[test]
    fn processing_entry_without_a_runner_becomes_error() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        let id = write_ownerless_history(&cache, "processing");

        let svc = StorageService::with_cache_dir(cache.clone()).unwrap();
        assert_interrupted_error(&svc, &id);
        drop(svc);
        let reloaded = StorageService::with_cache_dir(cache).unwrap();
        assert_interrupted_error(&reloaded, &id);
    }

    /// A queued regeneration whose old file was deleted is just as ownerless
    /// as one with no `audio_path` at all.
    #[test]
    fn pending_entry_with_a_missing_file_becomes_error() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        let history = r#"{
            "version": 1,
            "entries": [{
                "id": "00000000-0000-0000-0000-000000000004",
                "original_text": "interrupted",
                "status": "pending",
                "created_at": "2025-01-01T00:00:00.000000",
                "audio_path": "missing.wav"
            }]
        }"#;
        fs::write(cache.join("history.json"), history).unwrap();

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let id: Uuid = "00000000-0000-0000-0000-000000000004".parse().unwrap();
        let entry = svc.get_entry(&id).unwrap();
        assert_eq!(entry.status, EntryStatus::Error);
        assert_eq!(
            entry.error_message.as_deref(),
            Some(StorageService::INTERRUPTED_MESSAGE)
        );
        assert!(entry.audio_path.is_none());
    }

    /// A still-running regeneration whose previous recording exists stays
    /// playable: the crash message would make a valid recording unplayable.
    #[test]
    fn interrupted_regeneration_with_audio_stays_ready() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        let audio = "00000000-0000-0000-0000-000000000005.wav";
        fs::write(cache.join("audio").join(audio), b"existing recording").unwrap();
        let history = format!(
            r#"{{
                "version": 1,
                "entries": [{{
                    "id": "00000000-0000-0000-0000-000000000005",
                    "original_text": "interrupted",
                    "status": "processing",
                    "created_at": "2025-01-01T00:00:00.000000",
                    "audio_path": "{audio}"
                }}]
            }}"#
        );
        fs::write(cache.join("history.json"), history).unwrap();

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let id: Uuid = "00000000-0000-0000-0000-000000000005".parse().unwrap();
        let entry = svc.get_entry(&id).unwrap();
        assert_eq!(entry.status, EntryStatus::Ready);
        assert!(entry.error_message.is_none());
        assert_eq!(entry.audio_path.as_deref(), Some(audio));
    }

    /// Cache eviction deliberately leaves a `pending` entry with no audio;
    /// startup must keep its own explanation instead of inventing a crash.
    #[test]
    fn evicted_audio_does_not_become_an_interrupted_error() {
        let (svc, dir) = make_service();
        let entry = svc.add_entry("evicted".to_string()).unwrap();
        let id = entry.id;
        svc.save_audio(&id, b"RIFF data").unwrap();
        svc.delete_audio(&id).unwrap();
        assert_eq!(svc.get_entry(&id).unwrap().status, EntryStatus::Pending);
        drop(svc);

        let reloaded = StorageService::with_cache_dir(dir.path().to_path_buf()).unwrap();
        let entry = reloaded.get_entry(&id).unwrap();
        assert_eq!(entry.status, EntryStatus::Pending);
        assert_eq!(
            entry.error_message.as_deref(),
            Some(StorageService::RECORDING_REMOVED_MESSAGE)
        );
    }

    #[test]
    fn validate_statuses_resets_missing_audio() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();

        let missing_filename = "00000000-0000-0000-0000-000000000001.wav";
        let generation_json = serde_json::to_string(&GenerationParams {
            engine: "silero_native".to_string(),
            voice: "xenia".to_string(),
            sample_rate: Some(24000),
            model: None,
            app_version: "0.4.0".to_string(),
            code_block_mode: Some("read".to_string()),
            image_mode: Some("skip".to_string()),
            normalized_text_sha256: None,
            audio_codec: Some("Ogg Opus".to_string()),
            audio_bytes: Some(1000),
            timings: None,
        })
        .unwrap();
        let history_json = format!(
            r#"{{
                "version": 1,
                "entries": [
                    {{
                        "id": "00000000-0000-0000-0000-000000000001",
                        "original_text": "test",
                        "status": "ready",
                        "created_at": "2025-01-01T00:00:00.000000",
                        "audio_path": "{missing_filename}",
                        "generation_count": 1,
                        "generation": {generation_json}
                    }}
                ]
            }}"#
        );
        fs::write(cache.join("history.json"), history_json).unwrap();

        // Audio file does NOT exist on disk.
        let svc = StorageService::with_cache_dir(cache).unwrap();
        let id: Uuid = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        let entry = svc.get_entry(&id).unwrap();
        assert_eq!(entry.status, EntryStatus::Pending);
        assert!(entry.audio_path.is_none());
        // Snapshot cleared with the audio; the count survives.
        assert!(entry.generation.is_none());
        assert_eq!(entry.generation_count, 1);
    }

    #[test]
    fn corrupted_history_json_starts_fresh_with_backup() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();

        fs::write(cache.join("history.json"), b"this is not json!!!").unwrap();

        let svc = StorageService::with_cache_dir(cache.clone()).unwrap();
        // Should start with an empty store.
        assert_eq!(svc.get_all_entries().len(), 0);
        // Backup must exist.
        assert!(cache.join("history.json.bak").exists());
    }

    #[test]
    fn save_and_load_config() {
        let (svc, _dir) = make_service();

        // Non-default values (the defaults are aidar/24000): proves explicit
        // values survive the round-trip instead of being re-defaulted.
        let cfg = UIConfig {
            speaker: "xenia".to_string(),
            sample_rate: 48000,
            ..UIConfig::default()
        };
        svc.save_config(&cfg).unwrap();

        let loaded = svc.load_config().unwrap();
        assert_eq!(loaded.speaker, "xenia");
        assert_eq!(loaded.sample_rate, 48000);
    }

    /// Concurrent writers must not lose each other's fields: the config
    /// read-modify-write cycle runs under one lock, so a writer stalled inside
    /// its mutation blocks a later update until it persists (issue #365).
    #[test]
    fn update_config_with_serialises_concurrent_writers() {
        let (svc, _dir) = make_service();
        let svc = Arc::new(svc);
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();

        let slow = {
            let svc = Arc::clone(&svc);
            std::thread::spawn(move || {
                svc.update_config_with(|cfg| {
                    cfg.theme = "dark".to_owned();
                    // Stall inside the critical section: a writer that loaded
                    // the file now would write a snapshot from before this save.
                    entered_tx.send(()).unwrap();
                    std::thread::sleep(std::time::Duration::from_millis(50));
                })
                .unwrap()
            })
        };

        // The slow writer holds the lock; this update waits for it and then
        // starts from the persisted change instead of the stale snapshot.
        entered_rx.recv().unwrap();
        let second = svc.update_config_with(|cfg| cfg.speech_rate = 2.0).unwrap();
        slow.join().unwrap();

        assert_eq!(second.theme, "dark");
        let loaded = svc.load_config().unwrap();
        assert_eq!(loaded.theme, "dark");
        assert_eq!(loaded.speech_rate, 2.0);
    }

    #[test]
    fn load_config_returns_default_when_missing() {
        let (svc, _dir) = make_service();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.speaker, "aidar");
        assert_eq!(cfg.sample_rate, 24000);
        assert_eq!(cfg.code_block_mode, "brief");
        assert_eq!(cfg.image_mode, "describe");
        assert_eq!(cfg.english_reading, "auto");
        assert_eq!(cfg.reading_width, "narrow");
        assert_eq!(cfg.reading_scale, 100);
    }

    fn write_config_file(cache: &std::path::Path, json: &str) {
        fs::write(cache.join("config.json"), json).unwrap();
    }

    #[test]
    fn config_without_code_block_mode_key_defaults_to_brief() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"speaker": "xenia"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().code_block_mode, "brief");
    }

    #[test]
    fn persisted_read_code_block_mode_stays_read() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"code_block_mode": "read"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.code_block_mode, "read");
        svc.save_config(&cfg).unwrap();
        assert_eq!(svc.load_config().unwrap().code_block_mode, "read");
    }

    #[test]
    fn legacy_skip_code_block_mode_is_aliased_to_brief() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"code_block_mode": "skip"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().code_block_mode, "brief");
    }

    #[test]
    fn unknown_code_block_mode_falls_back_to_brief() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"code_block_mode": "loud"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().code_block_mode, "brief");
    }

    #[test]
    fn config_without_image_mode_key_defaults_to_describe() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"speaker": "xenia"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().image_mode, "describe");
    }

    #[test]
    fn persisted_image_mode_round_trips() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"image_mode": "describe_link"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.image_mode, "describe_link");
        svc.save_config(&cfg).unwrap();
        assert_eq!(svc.load_config().unwrap().image_mode, "describe_link");
    }

    #[test]
    fn unknown_image_mode_falls_back_to_describe() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"image_mode": "silent"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().image_mode, "describe");
    }

    #[test]
    fn config_without_english_reading_key_defaults_to_auto() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"speaker": "xenia"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().english_reading, "auto");
    }

    #[test]
    fn persisted_english_reading_round_trips() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"english_reading": "narrated"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.english_reading, "narrated");
        svc.save_config(&cfg).unwrap();
        assert_eq!(svc.load_config().unwrap().english_reading, "narrated");
    }

    #[test]
    fn unknown_english_reading_falls_back_to_auto() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"english_reading": "bilingual"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().english_reading, "auto");
    }

    #[test]
    fn config_without_reading_typography_keys_defaults() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"speaker": "xenia"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.reading_width, "narrow");
        assert_eq!(cfg.reading_scale, 100);
    }

    #[test]
    fn unknown_reading_width_falls_back_to_narrow() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"reading_width": "huge"}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        assert_eq!(svc.load_config().unwrap().reading_width, "narrow");
    }

    #[test]
    fn persisted_reading_typography_round_trips() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(&cache, r#"{"reading_width": "wide", "reading_scale": 150}"#);

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.reading_width, "wide");
        assert_eq!(cfg.reading_scale, 150);
        svc.save_config(&cfg).unwrap();
        let loaded = svc.load_config().unwrap();
        assert_eq!(loaded.reading_width, "wide");
        assert_eq!(loaded.reading_scale, 150);
    }

    #[test]
    fn reading_scale_clamps_on_load() {
        let cases = [(50, 80), (500, 200), (80, 80), (200, 200), (150, 150)];
        for (raw, expected) in cases {
            let dir = TempDir::new().unwrap();
            let cache = dir.path().to_path_buf();
            fs::create_dir_all(cache.join("audio")).unwrap();
            write_config_file(&cache, &format!(r#"{{"reading_scale": {raw}}}"#));

            let svc = StorageService::with_cache_dir(cache).unwrap();
            assert_eq!(
                svc.load_config().unwrap().reading_scale,
                expected,
                "reading_scale {raw} should clamp to {expected}"
            );
        }
    }

    #[test]
    fn config_with_legacy_read_operators_key_parses_and_drops() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        write_config_file(
            &cache,
            r#"{"speaker": "xenia", "read_operators": false, "code_block_mode": "read"}"#,
        );

        let svc = StorageService::with_cache_dir(cache.clone()).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.speaker, "xenia");
        assert_eq!(cfg.code_block_mode, "read");
        svc.save_config(&cfg).unwrap();
        let raw = fs::read_to_string(cache.join("config.json")).unwrap();
        assert!(!raw.contains("read_operators"));
    }

    /// A corrupted `config.json` must behave like a corrupted history: the
    /// original file is preserved as `config.json.bak` and defaults are used
    /// instead of erroring or silently resetting without a trace (#222).
    #[test]
    fn corrupted_config_json_backs_up_and_falls_back_to_defaults() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        fs::write(cache.join("config.json"), b"this is not json!!!").unwrap();

        let svc = StorageService::with_cache_dir(cache.clone()).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.speaker, "aidar");
        assert_eq!(cfg.sample_rate, 24000);

        let bak = fs::read_to_string(cache.join("config.json.bak")).expect("backup must exist");
        assert_eq!(bak, "this is not json!!!");
    }

    /// An `config.json` that exists but cannot be read at the IO level (here:
    /// the path is a directory) must yield defaults with a warning, not an
    /// error propagated to callers.
    #[test]
    fn unreadable_config_json_returns_defaults() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        fs::create_dir_all(cache.join("config.json")).unwrap();

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let cfg = svc.load_config().unwrap();
        assert_eq!(cfg.speaker, "aidar");
    }

    #[test]
    fn delete_audio_keeps_entry_as_pending() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("delete audio test".to_string()).unwrap();
        let id = entry.id;

        let audio_filename = svc.save_audio(&id, b"RIFF data").unwrap();
        let ts_filename = svc
            .save_timestamps(
                &id,
                &[WordTimestamp {
                    word: "тест".to_string(),
                    start: 0.0,
                    end: 0.5,
                    original_pos: (0, 4),
                }],
            )
            .unwrap();

        update_entry_with(&svc, &entry, |e| {
            e.audio_path = Some(audio_filename.clone());
            e.timestamps_path = Some(ts_filename.clone());
            e.status = EntryStatus::Ready;
            e.generation_count = 2;
            e.generation = Some(sample_generation());
        });

        svc.delete_audio(&id).unwrap();

        let remaining = svc.get_entry(&id).unwrap();
        assert_eq!(remaining.status, EntryStatus::Pending);
        assert!(remaining.audio_path.is_none());
        assert!(remaining.timestamps_path.is_none());
        // The snapshot describes the deleted audio; the count survives.
        assert!(remaining.generation.is_none());
        assert_eq!(remaining.generation_count, 2);
        assert!(!remaining.was_regenerated);

        // Files must be gone.
        let audio_path = svc.data_dir().join("audio").join(&audio_filename);
        let ts_path = svc.data_dir().join("audio").join(&ts_filename);
        assert!(!audio_path.exists());
        assert!(!ts_path.exists());
    }

    fn sample_generation() -> GenerationParams {
        GenerationParams {
            engine: "silero_native".to_string(),
            voice: "xenia".to_string(),
            sample_rate: Some(24000),
            model: None,
            app_version: "0.4.0".to_string(),
            code_block_mode: Some("read".to_string()),
            image_mode: Some("describe_link".to_string()),
            normalized_text_sha256: None,
            audio_codec: Some("Ogg Opus".to_string()),
            audio_bytes: Some(1000),
            timings: None,
        }
    }

    /// Snapshots written before `read_operators` was removed must keep
    /// parsing; re-saving drops the unknown field.
    #[test]
    fn legacy_generation_snapshot_with_read_operators_parses_and_drops() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        fs::create_dir_all(cache.join("audio")).unwrap();
        fs::write(
            cache.join("history.json"),
            r#"{
                "version": 1,
                "entries": [{
                    "id": "550e8400-e29b-41d4-a716-446655440000",
                    "original_text": "Тест",
                    "normalized_text": "Тест",
                    "status": "ready",
                    "created_at": "2026-02-15T11:46:51.504055",
                    "generation": {
                        "engine": "silero_native",
                        "voice": "xenia",
                        "sample_rate": 24000,
                        "app_version": "0.4.0",
                        "code_block_mode": "read",
                        "read_operators": true,
                        "audio_codec": "Ogg Opus",
                        "audio_bytes": 1000
                    }
                }]
            }"#,
        )
        .unwrap();

        let svc = StorageService::with_cache_dir(cache.clone()).unwrap();
        let entries = svc.get_all_entries();
        let snap = entries[0].generation.as_ref().expect("snapshot kept");
        assert_eq!(snap.code_block_mode.as_deref(), Some("read"));
        assert_eq!(snap.image_mode, None);
        assert_eq!(snap.engine, "silero_native");

        // Any entry rewrite persists the snapshot without the legacy field.
        let mut entry = entries[0].clone();
        entry.was_regenerated = true;
        svc.update_entry(entry).unwrap();
        let raw = fs::read_to_string(cache.join("history.json")).unwrap();
        assert!(!raw.contains("read_operators"));
        assert!(raw.contains("\"code_block_mode\": \"read\""));
    }

    #[test]
    fn get_cache_size_and_audio_count() {
        let (svc, _dir) = make_service();
        let e1 = svc.add_entry("a".to_string()).unwrap();
        let e2 = svc.add_entry("b".to_string()).unwrap();

        svc.save_audio(&e1.id, b"RIFF AAAA").unwrap();
        svc.save_audio(&e2.id, b"RIFF BBBB").unwrap();

        let count = svc.get_audio_count().unwrap();
        assert_eq!(count, 2);

        let size = svc.get_cache_size().unwrap();
        // history.json and timestamps may also be in the audio dir — we only need size > 0.
        assert!(size > 0);
    }

    /// Create an entry with a real (1 s, 48 kHz mono float) `.wav` on disk,
    /// run the migration, assert the entry now points at `.opus` and the
    /// source `.wav` is gone.
    #[test]
    fn migrate_wav_audio_to_opus_replaces_wav_in_history() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("legacy wav".to_string()).unwrap();
        let id = entry.id;

        // Write a valid 1-second WAV directly to the audio dir under the
        // legacy `.wav` filename so the migration finds something to encode.
        let wav_filename = format!("{id}.wav");
        let wav_path = svc.data_dir().join("audio").join(&wav_filename);
        write_sine_wav(&wav_path, 48_000, 440.0, 0.2);

        update_entry_with(&svc, &entry, |e| {
            e.audio_path = Some(wav_filename.clone());
            e.status = EntryStatus::Ready;
        });

        let stats = svc.migrate_wav_audio_to_opus();
        assert_eq!(stats.considered, 1);
        assert_eq!(stats.migrated, 1);
        assert_eq!(stats.failed, 0);

        let after = svc.get_entry(&id).unwrap();
        let new_filename = after.audio_path.expect("audio_path must remain set");
        assert!(new_filename.ends_with(".opus"), "got {new_filename}");
        assert!(svc.data_dir().join("audio").join(&new_filename).exists());
        assert!(!wav_path.exists(), "source .wav should be removed");
    }

    /// A legacy `.wav` produced by silero-native (mono 16-bit int PCM) must
    /// migrate to `.opus` too. Regression for #254: real silero-native
    /// history entries kept their `.wav` because the transcode rejected
    /// int16, and the migration sweep counted the same failure.
    #[test]
    fn migrate_silero_native_16bit_wav_to_opus() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("silero-native legacy".to_string()).unwrap();
        let id = entry.id;

        let wav_filename = format!("{id}.wav");
        let wav_path = svc.data_dir().join("audio").join(&wav_filename);
        write_sine_wav_i16(&wav_path, 24_000, 440.0, 0.2);

        update_entry_with(&svc, &entry, |e| {
            e.audio_path = Some(wav_filename.clone());
            e.status = EntryStatus::Ready;
        });

        let stats = svc.migrate_wav_audio_to_opus();
        assert_eq!(stats.considered, 1);
        assert_eq!(stats.migrated, 1);
        assert_eq!(stats.failed, 0);

        let after = svc.get_entry(&id).unwrap();
        let new_filename = after.audio_path.expect("audio_path must remain set");
        assert!(new_filename.ends_with(".opus"), "got {new_filename}");
        assert!(svc.data_dir().join("audio").join(&new_filename).exists());
        assert!(!wav_path.exists(), "source .wav should be removed");
    }

    /// The `Playing` status is runtime-only: persisting history while an
    /// entry plays must write `"ready"` to disk (see the `EntryStatus` doc).
    #[test]
    fn playing_status_is_never_persisted() {
        let (svc, dir) = make_service();
        let entry = svc.add_entry("playing test".to_string()).unwrap();
        let id = entry.id;

        let audio_filename = svc.save_audio(&id, b"OggS fake").unwrap();
        update_entry_with(&svc, &entry, |e| {
            e.audio_path = Some(audio_filename);
            e.status = EntryStatus::Playing;
        });

        let raw = fs::read_to_string(dir.path().join("history.json")).unwrap();
        let persisted: HistoryFile = serde_json::from_str(&raw).unwrap();
        assert_eq!(persisted.entries.len(), 1);
        assert_eq!(persisted.entries[0].status, EntryStatus::Ready);

        // On reload the entry comes back as Ready (its audio file exists).
        let svc2 = StorageService::with_cache_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(svc2.get_entry(&id).unwrap().status, EntryStatus::Ready);
    }

    /// An entry stuck in `processing` (the process died mid-synthesis) must
    /// become `error` on load with an explicit message: no runner survives
    /// the restart, and the corrected history is re-persisted.
    #[test]
    fn interrupted_synthesis_becomes_error() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        write_history(
            &cache,
            1,
            &[(
                "00000000-0000-0000-0000-000000000002",
                "interrupted",
                "processing",
            )],
        );

        let svc = StorageService::with_cache_dir(cache.clone()).unwrap();
        let id: Uuid = "00000000-0000-0000-0000-000000000002".parse().unwrap();
        let entry = svc.get_entry(&id).unwrap();
        assert_eq!(entry.status, EntryStatus::Error);
        assert_eq!(
            entry.error_message.as_deref(),
            Some(StorageService::INTERRUPTED_MESSAGE)
        );

        // The fix must be persisted back to disk.
        let raw = fs::read_to_string(cache.join("history.json")).unwrap();
        let persisted: HistoryFile = serde_json::from_str(&raw).unwrap();
        assert_eq!(persisted.entries[0].status, EntryStatus::Error);
    }

    /// A history file with a newer schema version is loaded anyway (the
    /// version check only logs a warning) — best-effort forward compatibility.
    #[test]
    fn newer_schema_version_loads_anyway() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().to_path_buf();
        write_history(
            &cache,
            99,
            &[(
                "00000000-0000-0000-0000-000000000003",
                "from the future",
                "pending",
            )],
        );

        let svc = StorageService::with_cache_dir(cache).unwrap();
        let all = svc.get_all_entries();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].original_text, "from the future");
        assert_eq!(all[0].status, EntryStatus::Error);
    }

    /// Cyrillic text must be written verbatim: UTF-8, no `\uXXXX` escapes,
    /// no BOM.
    #[test]
    fn history_writes_cyrillic_unescaped() {
        let (svc, dir) = make_service();
        svc.add_entry("Привет, мир!".to_string()).unwrap();

        let bytes = fs::read(dir.path().join("history.json")).unwrap();
        assert!(
            !bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
            "history.json must not start with a UTF-8 BOM"
        );
        let raw = String::from_utf8(bytes).unwrap();
        assert!(raw.contains("Привет, мир!"), "got: {raw}");
        assert!(!raw.contains("\\u"), "Cyrillic must not be escaped: {raw}");
    }

    /// A missing source `.wav` must be counted and skipped without aborting
    /// the sweep: the remaining entries still migrate.
    #[test]
    fn migrate_wav_audio_to_opus_skips_missing_and_continues() {
        let (svc, _dir) = make_service();

        // Entry A references a `.wav` that does not exist on disk.
        let missing = svc.add_entry("missing wav".to_string()).unwrap();
        update_entry_with(&svc, &missing, |e| {
            e.audio_path = Some(format!("{}.wav", missing.id));
            e.status = EntryStatus::Ready;
        });

        // Entry B has a real `.wav` to transcode.
        let real = svc.add_entry("real wav".to_string()).unwrap();
        let wav_filename = format!("{}.wav", real.id);
        let wav_path = svc.data_dir().join("audio").join(&wav_filename);
        write_sine_wav(&wav_path, 48_000, 440.0, 0.2);
        update_entry_with(&svc, &real, |e| {
            e.audio_path = Some(wav_filename);
            e.status = EntryStatus::Ready;
        });

        let stats = svc.migrate_wav_audio_to_opus();
        assert_eq!(stats.considered, 2);
        assert_eq!(stats.skipped_missing, 1);
        assert_eq!(stats.migrated, 1);
        assert_eq!(stats.failed, 0);

        let after_real = svc.get_entry(&real.id).unwrap();
        let new_filename = after_real.audio_path.expect("audio_path must remain set");
        assert!(new_filename.ends_with(".opus"), "got {new_filename}");

        // The skipped entry keeps its `.wav` reference untouched.
        let after_missing = svc.get_entry(&missing.id).unwrap();
        assert_eq!(
            after_missing.audio_path,
            Some(format!("{}.wav", missing.id))
        );
    }

    /// Loading timestamps for an entry without a timestamps file must return
    /// `None` without an error — for a null `timestamps_path`, a path whose
    /// file is gone, and an unknown entry id alike.
    #[test]
    fn load_timestamps_missing_file_returns_none() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("no timestamps".to_string()).unwrap();
        let id = entry.id;

        // No timestamps_path at all.
        assert!(svc.load_timestamps(&id).unwrap().is_none());

        // timestamps_path set, but the file does not exist.
        update_entry_with(&svc, &entry, |e| {
            e.timestamps_path = Some(format!("{id}.timestamps.json"));
        });
        assert!(svc.load_timestamps(&id).unwrap().is_none());

        // Unknown entry id.
        assert!(svc.load_timestamps(&Uuid::new_v4()).unwrap().is_none());
    }

    /// Re-running the migration after everything is already `.opus` must be
    /// a no-op (no entries considered, no files touched).
    #[test]
    fn migrate_wav_audio_to_opus_is_idempotent() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("already opus".to_string()).unwrap();
        let id = entry.id;
        update_entry_with(&svc, &entry, |e| {
            e.audio_path = Some(format!("{id}.opus"));
        });

        let stats = svc.migrate_wav_audio_to_opus();
        assert_eq!(stats.considered, 0);
        assert_eq!(stats.migrated, 0);
    }

    /// `update_entry_if` applies the mutation and persists when the predicate
    /// matches; the change survives a reload from disk (issue #179).
    #[test]
    fn update_entry_if_applies_when_predicate_matches() {
        let (svc, dir) = make_service();
        let entry = svc.add_entry("cas".to_string()).unwrap();
        let id = entry.id;

        let applied = svc.update_entry_if(
            &id,
            |e| e.status == EntryStatus::Pending,
            |e| {
                e.status = EntryStatus::Error;
                e.error_message = Some("boom".to_string());
            },
        );

        assert!(applied);
        assert_eq!(svc.get_entry(&id).unwrap().status, EntryStatus::Error);
        assert_eq!(
            svc.get_entry(&id).unwrap().error_message.as_deref(),
            Some("boom")
        );

        // Persisted: the change is visible after reconstructing the service.
        let svc2 = StorageService::with_cache_dir(dir.path().to_path_buf()).unwrap();
        let reloaded = svc2.get_entry(&id).unwrap();
        assert_eq!(reloaded.status, EntryStatus::Error);
        assert_eq!(reloaded.error_message.as_deref(), Some("boom"));
    }

    /// `update_entry_if` is a no-op and returns `false` when the predicate
    /// rejects the current state — the stored entry is untouched.
    #[test]
    fn update_entry_if_is_noop_when_predicate_rejects() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("cas reject".to_string()).unwrap();
        let id = entry.id;
        update_entry_with(&svc, &entry, |e| e.status = EntryStatus::Ready);

        let applied = svc.update_entry_if(
            &id,
            |e| e.status == EntryStatus::Pending,
            |e| e.status = EntryStatus::Error,
        );

        assert!(!applied);
        let stored = svc.get_entry(&id).unwrap();
        assert_eq!(stored.status, EntryStatus::Ready);
        assert!(stored.error_message.is_none());
    }

    /// `update_entry_if` returns `false` and writes nothing for an unknown id.
    #[test]
    fn update_entry_if_absent_id_is_noop() {
        let (svc, _dir) = make_service();
        let missing = Uuid::new_v4();
        let applied = svc.update_entry_if(&missing, |_| true, |e| e.status = EntryStatus::Error);
        assert!(!applied);
        assert!(svc.get_entry(&missing).is_none());
    }

    /// A display-mode mutation applied through the conditional update must
    /// not roll back fields written by a neighbouring path (issue #179).
    /// The old command read the whole entry, changed one field and persisted
    /// the stale clone, so a synthesis completion landing in between
    /// reverted `status` / `audio_path`.
    #[test]
    fn display_mode_update_preserves_fields_written_by_another_path() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("viewer".to_string()).unwrap();
        let id = entry.id;

        // The stale snapshot the old read-decide-write command would hold.
        let stale = svc.get_entry(&id).unwrap();
        assert_eq!(stale.status, EntryStatus::Pending);

        // A neighbouring path (synthesis completion) commits first.
        let applied = svc.update_entry_if(
            &id,
            |_| true,
            |e| {
                e.status = EntryStatus::Ready;
                e.audio_path = Some(format!("{id}.opus"));
            },
        );
        assert!(applied);

        // The display-mode write mutates the live entry under the same lock
        // instead of persisting the stale clone.
        let applied =
            svc.update_entry_if(&id, |_| true, |e| e.display_mode = Some(DisplayMode::Plain));
        assert!(applied);

        let stored = svc.get_entry(&id).unwrap();
        assert_eq!(stored.display_mode, Some(DisplayMode::Plain));
        assert_eq!(
            stored.status,
            EntryStatus::Ready,
            "the display-mode write must not roll back the parallel completion"
        );
        assert_eq!(stored.audio_path, Some(format!("{id}.opus")));
    }

    /// A legacy `.wav` at an off-list rate (Piper's 22050 Hz) must migrate to
    /// `.opus` rather than being left as an oversized `.wav` — regression
    /// guard for #206 (the migration previously logged "unsupported wav
    /// format" and skipped this entry).
    #[test]
    fn migrate_22050_wav_audio_to_opus() {
        let (svc, _dir) = make_service();
        let entry = svc.add_entry("legacy piper wav".to_string()).unwrap();
        let id = entry.id;

        let wav_filename = format!("{id}.wav");
        let wav_path = svc.data_dir().join("audio").join(&wav_filename);
        write_sine_wav(&wav_path, 22_050, 440.0, 0.2);

        update_entry_with(&svc, &entry, |e| {
            e.audio_path = Some(wav_filename.clone());
            e.status = EntryStatus::Ready;
        });

        let stats = svc.migrate_wav_audio_to_opus();
        assert_eq!(stats.considered, 1);
        assert_eq!(stats.migrated, 1);
        assert_eq!(stats.failed, 0);

        let after = svc.get_entry(&id).unwrap();
        let new_filename = after.audio_path.expect("audio_path must remain set");
        assert!(new_filename.ends_with(".opus"), "got {new_filename}");
        assert!(svc.data_dir().join("audio").join(&new_filename).exists());
        assert!(!wav_path.exists(), "source .wav should be removed");
    }
}
