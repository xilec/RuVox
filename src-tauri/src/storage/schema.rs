use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type EntryId = Uuid;

/// Status of a text entry through the TTS pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryStatus {
    Pending,
    Processing,
    Ready,
    /// Currently playing. Runtime-only — must NOT be persisted to history.json;
    /// the storage layer normalizes Playing -> Ready before save.
    Playing,
    Error,
    /// Synthesis was cancelled by the user. Terminal until the entry is
    /// regenerated (which restarts the lifecycle at `pending`).
    Cancelled,
}

/// Source format of a text entry: the format the text was ingested as.
/// Written once at ingestion and immutable afterwards — the viewer's display
/// choice lives in [`DisplayMode`] / [`TextEntry::display_mode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextFormat {
    Plain,
    Markdown,
    Html,
}

/// Viewer display mode of a text entry: the rendered view of its source
/// format, or the verbatim original text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// Render the source format (markdown or HTML) in the viewer.
    Rendered,
    /// Show the original text as-is, markup included.
    Plain,
}

/// Where an entry's text came from. Set at ingestion; `None` for entries
/// created before the field existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntrySource {
    Clipboard,
    File,
    Url,
}

/// How local resources of an imported document are stored. Chosen in
/// Settings, frozen on the entry at import time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportAssetMode {
    /// Link resource files into the app's asset folder; copy on failure.
    Hardlink,
    /// Independent byte copies.
    Copy,
    /// Keep only the source path; resolve resources from the original file.
    Absolute,
}

impl ImportAssetMode {
    pub fn from_config(raw: &str) -> Self {
        match raw {
            "copy" => Self::Copy,
            "absolute" => Self::Absolute,
            _ => Self::Hardlink,
        }
    }

    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::Hardlink => "hardlink",
            Self::Copy => "copy",
            Self::Absolute => "absolute",
        }
    }
}

/// One resource recorded in an entry's `manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetRecord {
    pub file: String,
    pub method: String,
    pub fallback: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssetManifest {
    pub version: u32,
    #[serde(default)]
    pub images: std::collections::HashMap<String, AssetRecord>,
}

/// Asset metadata produced by ingestion and written onto the entry.
#[derive(Debug, Clone)]
pub struct EntryAssets {
    pub mode: ImportAssetMode,
    pub source_path: String,
    pub asset_dir: Option<String>,
    pub fallback_count: u32,
}

/// A text entry in the TTS queue.
///
/// Field names match the on-disk `history.json` format that originated in
/// the earlier PyQt RuVox implementation, so existing files round-trip
/// without migration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextEntry {
    pub id: EntryId,
    pub original_text: String,
    #[serde(default)]
    pub normalized_text: Option<String>,
    pub status: EntryStatus,
    /// Source format recorded at ingestion. Written once and never changed
    /// afterwards; `None` for entries from older builds and for ingestion
    /// paths that cannot classify their text (the tray clipboard read).
    #[serde(default)]
    pub format: Option<TextFormat>,
    /// Viewer display mode chosen by the user for this entry. `None` = never
    /// chosen; the viewer renders the source format (the default).
    #[serde(default)]
    pub display_mode: Option<DisplayMode>,
    /// Sanitized HTML kept for rendering in the viewer's HTML mode. Set only
    /// for HTML-ingested entries; their `original_text` holds the extracted
    /// plain text that the TTS pipeline consumed.
    #[serde(default)]
    pub html_source: Option<String>,
    /// Where the text came from (clipboard / file / URL). `None` for
    /// entries created before the field existed.
    #[serde(default)]
    pub source: Option<EntrySource>,
    /// Absolute path of the local file this entry was imported from. Resolves
    /// relative image references in the viewer; `None` for clipboard/URL and
    /// legacy entries. Immutable after ingestion.
    #[serde(default)]
    pub source_path: Option<String>,
    /// Import mode fixed at ingestion; `None` for entries without local assets.
    #[serde(default)]
    pub asset_mode: Option<ImportAssetMode>,
    /// Folder name under `data/sources/` holding the source snapshot and manifest.
    #[serde(default)]
    pub asset_dir: Option<String>,
    /// Resources that could not be hardlinked and were copied instead.
    #[serde(default)]
    pub asset_fallback_count: u32,
    /// Display title, seeded at ingestion from the first usable line of
    /// `original_text` and editable in the viewer header. `None` means no
    /// explicit title: the UI falls back to the same derivation, so legacy
    /// entries and freshly added ones render identically (issue #353).
    #[serde(default)]
    pub title: Option<String>,
    /// Free-form user note shown under the title. Plain text with newlines
    /// only; never part of the TTS input.
    #[serde(default)]
    pub note: Option<String>,
    /// User-marked important entry ("звёздочка"): pinned to its own block at
    /// the top of the queue (when the setting is on) and marked with a star
    /// on the card. Purely a view flag — synthesis and playback ignore it.
    #[serde(default)]
    pub important: bool,
    // Naive UTC timestamps (no TZ suffix), e.g. "2026-02-15T11:46:51.504055".
    // Callers treat these values as UTC.
    pub created_at: NaiveDateTime,
    #[serde(default)]
    pub audio_path: Option<String>,
    #[serde(default)]
    pub timestamps_path: Option<String>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
    #[serde(default)]
    pub audio_generated_at: Option<NaiveDateTime>,
    #[serde(default)]
    pub was_regenerated: bool,
    /// How many times audio was successfully baked for this entry (1 on the
    /// first synthesis, +1 per regenerate). Survives audio-only deletion and
    /// load-time audio validation, like `was_regenerated`.
    #[serde(default)]
    pub generation_count: u32,
    /// Snapshot of the synthesis parameters that produced the current audio.
    /// Refreshed on every regeneration; cleared together with the other audio
    /// metadata when the audio is deleted or missing. `None` for entries from
    /// older builds and for entries that never produced audio.
    #[serde(default)]
    pub generation: Option<GenerationParams>,
    #[serde(default)]
    pub error_message: Option<String>,
}

/// Identity of the model/voice that produced a generation, when the engine
/// can report it cheaply. Absent checksums mean "unknown", never guessed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelParams {
    /// e.g. the silero-native bundle `model_id` or the Piper voice model
    /// file name (`ru_RU-ruslan-medium.onnx`).
    pub name: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream_revision: Option<String>,
}

/// Wall-clock cost of one generation, measured by the command. Absent on
/// snapshots written by builds that did not measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationTimings {
    /// Time the engine and the command spent producing audio.
    pub synthesis_ms: u64,
    /// Time the command spent encoding and publishing the recording. `None`
    /// when the engine encoded while it synthesized, so there was no separate
    /// save pass; `Some(0)` would claim a measurement of nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saving_ms: Option<u64>,
    /// The two measured stages added up, so the dialog's rows agree with each
    /// other; it deliberately excludes snapshot bookkeeping.
    pub total_ms: u64,
}

/// Per-entry snapshot of the synthesis parameters, written when audio is
/// produced (see `ipc-commands` spec, "Generation Parameters Snapshot").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationParams {
    /// Engine that served the request: `"silero_native"` | `"piper"` |
    /// `"silero"` | `"teratts"` | `"gigaedge"`.
    pub engine: String,
    /// Engine-specific voice id actually used (`xenia`, `ruslan`, ...).
    pub voice: String,
    /// Actual output sample rate of the rendered audio; `None` when unknown.
    pub sample_rate: Option<u32>,
    #[serde(default)]
    pub model: Option<ModelParams>,
    pub app_version: String,
    /// Code block narration mode actually applied to this synthesis:
    /// `"brief"` | `"read"`.
    pub code_block_mode: Option<String>,

    /// Image narration mode actually applied to this synthesis:
    /// `"skip"` | `"describe"` | `"describe_link"`.
    pub image_mode: Option<String>,
    /// sha256 of the normalized text used for this audio.
    pub normalized_text_sha256: Option<String>,
    /// Codec of the stored file: `"Ogg Opus"`, or `"WAV"` (encode fallback).
    pub audio_codec: Option<String>,
    /// Size of the stored audio file in bytes.
    pub audio_bytes: Option<u64>,
    /// Measured cost of this generation; `None` on snapshots written before the
    /// measurement existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timings: Option<GenerationTimings>,
}

/// Top-level structure of `<data root>/history.json`
/// (root resolved per-OS by `crate::paths::data_root`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryFile {
    /// Schema version. Starts at 1.
    pub version: u32,
    pub entries: Vec<TextEntry>,
}

/// Word-level timestamp entry inside `{uuid}.timestamps.json`.
///
/// `original_pos` is a two-element tuple `[start, end]` — Unicode codepoint
/// offsets in `TextEntry.original_text` used for word highlighting in the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordTimestamp {
    pub word: String,
    pub start: f64,
    pub end: f64,
    pub original_pos: (usize, usize),
}

/// Top-level structure of `{uuid}.timestamps.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timestamps {
    pub words: Vec<WordTimestamp>,
}

/// Application configuration persisted to `<config root>/config.json`
/// (root resolved per-OS by `crate::paths::config_root`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UIConfig {
    #[serde(default = "UIConfig::default_speaker")]
    pub speaker: String,
    /// Sample rate is shared across engines. The global default is 24000 —
    /// the native Silero engine's own default; Piper ignores the field (its
    /// output rate is fixed by the voice model) and ttsd Silero supports
    /// 24000 natively.
    #[serde(default = "UIConfig::default_sample_rate")]
    pub sample_rate: u32,
    #[serde(default = "UIConfig::default_speech_rate")]
    pub speech_rate: f64,
    #[serde(default = "UIConfig::default_true")]
    pub notify_on_ready: bool,
    #[serde(default = "UIConfig::default_true")]
    pub notify_on_error: bool,
    #[serde(default = "UIConfig::default_text_format")]
    pub text_format: String,
    #[serde(default = "UIConfig::default_max_cache_size_mb")]
    pub max_cache_size_mb: u32,
    /// Code block narration: `"brief"` (default) | `"read"`. The legacy
    /// `"skip"` value and unknown strings canonicalize to `"brief"` on load
    /// and patch (see [`UIConfig::canonical_code_block_mode`]).
    #[serde(default = "UIConfig::default_code_block_mode")]
    pub code_block_mode: String,

    /// Image narration: `"skip"` | `"describe"` (default) | `"describe_link"`.
    /// Unknown strings canonicalize to `"describe"` on load and patch (see
    /// [`UIConfig::canonical_image_mode`]).
    #[serde(default = "UIConfig::default_image_mode")]
    pub image_mode: String,
    /// How English prose is read: `"auto"` (default) | `"native"` |
    /// `"narrated"`. Unknown strings canonicalize to `"auto"` on load and
    /// patch (see [`UIConfig::canonical_english_reading`]); the value is the
    /// listener's preference and is never rewritten by an engine switch.
    #[serde(default = "UIConfig::default_english_reading")]
    pub english_reading: String,
    /// Reading column width: `"narrow"` (default) | `"wide"`. Unknown
    /// strings canonicalize to `"narrow"` on load and patch (see
    /// [`UIConfig::canonical_reading_width`]).
    #[serde(default = "UIConfig::default_reading_width")]
    pub reading_width: String,
    /// Reading text scale in percent, default 100. Values outside
    /// [`UIConfig::READING_SCALE_MIN`]–[`UIConfig::READING_SCALE_MAX`] are
    /// clamped on load and patch (see [`UIConfig::clamp_reading_scale`]).
    #[serde(default = "UIConfig::default_reading_scale")]
    pub reading_scale: u32,
    #[serde(default = "UIConfig::default_theme")]
    pub theme: String,
    #[serde(default)]
    pub window_geometry: Option<[i32; 4]>,
    /// Show preview dialog before synthesis.
    #[serde(default = "UIConfig::default_true")]
    pub preview_dialog_enabled: bool,
    /// Hide the main window into the system tray instead of quitting when the
    /// user closes it, keeping the app (and any playback) running. Off by
    /// default: a close request quits the app.
    #[serde(default)]
    pub hide_to_tray_on_close: bool,
    /// Register the app with the OS media controls (MPRIS on Linux, SMTC on
    /// Windows) so headset play/pause buttons work. On by default; configs
    /// written before the field existed adopt the default on load.
    #[serde(default = "UIConfig::default_true")]
    pub media_keys_enabled: bool,
    /// Duplicate important entries into a block at the top of the queue so
    /// deferred recordings are visible immediately. On by default; turning it
    /// off keeps the star on the card in the single list.
    #[serde(default = "UIConfig::default_true")]
    pub important_entries_on_top: bool,
    /// Active TTS engine: `"silero"`, `"silero_native"`, `"teratts"`
    /// (default) or `"gigaedge"`. The legacy `"piper"` value can still be
    /// read from an old config for display/coercion, but is never selectable.
    /// The default applies to fresh configs and to configs written before the
    /// field existed; a persisted value is never migrated to a newer default.
    #[serde(default = "UIConfig::default_engine")]
    pub engine: String,
    /// Legacy Piper voice id (`"ruslan"` by default). Kept so old configs and
    /// history snapshots deserialize; no shipping engine reads this field.
    #[serde(default = "UIConfig::default_piper_voice")]
    pub piper_voice: String,
    /// Active TeraTTS voice id (`"ru_m5"` by default — see the installed
    /// bundle manifest; every id it lists is selectable, Russian or English).
    #[serde(default = "UIConfig::default_teratts_voice")]
    pub teratts_voice: String,
    /// Active GigaEdge voice id (`"voice_2"` by default — see the installed
    /// bundle manifest; every id it lists is selectable).
    #[serde(default = "UIConfig::default_gigaedge_voice")]
    pub gigaedge_voice: String,
    /// UI language: `"ru"` (default) | `"en"`.
    #[serde(default = "UIConfig::default_language")]
    pub language: String,
    /// How resources of imported files are stored: `hardlink` (default),
    /// `copy` or `absolute`. Canonicalized on load and patch.
    #[serde(default = "UIConfig::default_import_asset_mode")]
    pub import_asset_mode: String,
}

impl UIConfig {
    fn default_speaker() -> String {
        "aidar".to_string()
    }
    fn default_sample_rate() -> u32 {
        24000
    }
    fn default_engine() -> String {
        // Factory default, mirrored by `SETTINGS_DEFAULTS.engine` in
        // `src/dialogs/Settings.tsx` (the Reset path). Moving it must update
        // both copies.
        "teratts".to_string()
    }
    fn default_piper_voice() -> String {
        "ruslan".to_string()
    }
    fn default_teratts_voice() -> String {
        "ru_m5".to_string()
    }
    fn default_gigaedge_voice() -> String {
        "voice_2".to_string()
    }
    fn default_speech_rate() -> f64 {
        1.0
    }
    fn default_true() -> bool {
        true
    }
    fn default_text_format() -> String {
        "plain".to_string()
    }
    fn default_max_cache_size_mb() -> u32 {
        500
    }
    fn default_code_block_mode() -> String {
        "brief".to_string()
    }

    fn default_image_mode() -> String {
        "describe".to_string()
    }
    fn default_english_reading() -> String {
        "auto".to_string()
    }
    fn default_reading_width() -> String {
        Self::DEFAULT_READING_WIDTH.to_owned()
    }
    fn default_reading_scale() -> u32 {
        100
    }
    fn default_theme() -> String {
        "auto".to_string()
    }
    fn default_language() -> String {
        "ru".to_string()
    }
    fn default_import_asset_mode() -> String {
        ImportAssetMode::Hardlink.as_config_str().to_string()
    }

    /// Canonicalize a raw `code_block_mode` value: the legacy `"skip"` alias
    /// and unknown strings resolve to the default. The `CodeBlockMode` enum
    /// owns this mapping so config and pipeline cannot drift apart.
    pub fn canonical_code_block_mode(raw: &str) -> String {
        crate::pipeline::normalizers::code_blocks::CodeBlockMode::from_config(raw)
            .as_config_str()
            .to_string()
    }

    /// Canonicalize a raw `image_mode` value: unknown strings resolve to the
    /// default. The `ImageMode` enum owns this mapping so config and pipeline
    /// cannot drift apart.
    pub fn canonical_image_mode(raw: &str) -> String {
        crate::pipeline::normalizers::images::ImageMode::from_config(raw)
            .as_config_str()
            .to_string()
    }

    /// Canonicalize a raw `english_reading` value: unknown strings resolve to
    /// the default. The `EnglishReading` enum owns this mapping so config and
    /// pipeline cannot drift apart.
    pub fn canonical_english_reading(raw: &str) -> String {
        crate::pipeline::EnglishReading::from_config(raw)
            .as_config_str()
            .to_string()
    }

    /// Default reading column width.
    pub const DEFAULT_READING_WIDTH: &'static str = "narrow";

    /// Inclusive bounds of the reading scale percentage.
    pub const READING_SCALE_MIN: u32 = 80;
    pub const READING_SCALE_MAX: u32 = 200;

    /// Canonicalize a raw `reading_width` value: `"wide"` stays, any other
    /// value resolves to the default `"narrow"`. Returns a `'static` slice so
    /// validation does not allocate; callers that store the result copy it.
    pub fn canonical_reading_width(raw: &str) -> &'static str {
        if raw == "wide" {
            "wide"
        } else {
            Self::DEFAULT_READING_WIDTH
        }
    }

    /// Clamp a reading scale percentage to the supported range.
    pub fn clamp_reading_scale(percent: u32) -> u32 {
        percent.clamp(Self::READING_SCALE_MIN, Self::READING_SCALE_MAX)
    }

    /// Canonicalize the import-asset mode; unknown values fall back to hardlink.
    pub fn canonical_import_asset_mode(raw: &str) -> String {
        ImportAssetMode::from_config(raw)
            .as_config_str()
            .to_string()
    }
}

impl Default for UIConfig {
    fn default() -> Self {
        Self {
            speaker: Self::default_speaker(),
            sample_rate: Self::default_sample_rate(),
            speech_rate: Self::default_speech_rate(),
            notify_on_ready: true,
            notify_on_error: true,
            text_format: Self::default_text_format(),
            max_cache_size_mb: Self::default_max_cache_size_mb(),
            code_block_mode: Self::default_code_block_mode(),
            image_mode: Self::default_image_mode(),
            english_reading: Self::default_english_reading(),
            reading_width: Self::default_reading_width(),
            reading_scale: Self::default_reading_scale(),
            theme: Self::default_theme(),
            window_geometry: None,
            preview_dialog_enabled: true,
            hide_to_tray_on_close: false,
            media_keys_enabled: true,
            important_entries_on_top: true,
            engine: Self::default_engine(),
            piper_voice: Self::default_piper_voice(),
            teratts_voice: Self::default_teratts_voice(),
            gigaedge_voice: Self::default_gigaedge_voice(),
            language: Self::default_language(),
            import_asset_mode: Self::default_import_asset_mode(),
        }
    }
}

/// Partial UIConfig for the `update_config` Tauri command.
/// Omitted fields keep their current value.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UIConfigPatch {
    pub speaker: Option<String>,
    pub sample_rate: Option<u32>,
    pub speech_rate: Option<f64>,
    pub notify_on_ready: Option<bool>,
    pub notify_on_error: Option<bool>,
    pub text_format: Option<String>,
    pub max_cache_size_mb: Option<u32>,
    pub code_block_mode: Option<String>,
    pub image_mode: Option<String>,
    pub english_reading: Option<String>,
    pub reading_width: Option<String>,
    pub reading_scale: Option<u32>,
    pub theme: Option<String>,
    pub window_geometry: Option<Option<[i32; 4]>>,
    pub preview_dialog_enabled: Option<bool>,
    pub hide_to_tray_on_close: Option<bool>,
    pub media_keys_enabled: Option<bool>,
    pub important_entries_on_top: Option<bool>,
    pub engine: Option<String>,
    pub teratts_voice: Option<String>,
    pub gigaedge_voice: Option<String>,
    pub language: Option<String>,
    pub import_asset_mode: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_empty_history() {
        let h = HistoryFile {
            version: 1,
            entries: vec![],
        };
        let j = serde_json::to_string(&h).unwrap();
        let h2: HistoryFile = serde_json::from_str(&j).unwrap();
        assert_eq!(h.version, h2.version);
        assert_eq!(h.entries.len(), h2.entries.len());
    }

    #[test]
    fn deserialize_real_history_format() {
        // Format used by the on-disk history.json (carried over from the
        // earlier PyQt RuVox build; existing user files must keep parsing).
        let json = r#"{
            "version": 1,
            "entries": [
                {
                    "id": "550e8400-e29b-41d4-a716-446655440000",
                    "original_text": "Пример",
                    "normalized_text": "Пример",
                    "status": "ready",
                    "created_at": "2026-02-15T11:46:51.504055",
                    "audio_path": "550e8400-e29b-41d4-a716-446655440000.wav",
                    "timestamps_path": "550e8400-e29b-41d4-a716-446655440000.timestamps.json",
                    "duration_sec": 3.5,
                    "audio_generated_at": "2026-02-15T11:46:55.123456"
                }
            ]
        }"#;
        let h: HistoryFile = serde_json::from_str(json).expect("must parse on-disk format");
        assert_eq!(h.entries.len(), 1);
        assert_eq!(h.entries[0].status, EntryStatus::Ready);
        assert_eq!(h.entries[0].original_text, "Пример");
        assert_eq!(h.entries[0].duration_sec, Some(3.5));
        assert!(h.entries[0].audio_path.is_some());
    }

    #[test]
    fn timestamps_roundtrip() {
        let ts = Timestamps {
            words: vec![WordTimestamp {
                word: "привет".into(),
                start: 0.0,
                end: 0.5,
                original_pos: (0, 6),
            }],
        };
        let j = serde_json::to_string(&ts).unwrap();
        let ts2: Timestamps = serde_json::from_str(&j).unwrap();
        assert_eq!(ts.words.len(), ts2.words.len());
        assert_eq!(ts2.words[0].word, "привет");
        assert_eq!(ts2.words[0].original_pos, (0, 6));
    }

    #[test]
    fn config_default() {
        let c = UIConfig::default();
        assert_eq!(c.speaker, "aidar");
        assert_eq!(c.sample_rate, 24000);
        assert!((c.speech_rate - 1.0).abs() < f64::EPSILON);
        assert!(c.notify_on_ready);
        assert!(c.notify_on_error);
        assert_eq!(c.max_cache_size_mb, 500);
        assert!(!c.speaker.is_empty());
        assert_eq!(c.engine, "teratts");
        assert_eq!(c.piper_voice, "ruslan");
        assert_eq!(c.teratts_voice, "ru_m5");
        assert_eq!(c.gigaedge_voice, "voice_2");
        assert!(!c.hide_to_tray_on_close);
        assert!(c.media_keys_enabled);
        assert!(c.important_entries_on_top);
    }

    #[test]
    fn config_missing_hide_to_tray_flag_defaults_off() {
        // Configs written before the tray-on-close setting existed lack the
        // field; they must adopt the off default so closing still quits.
        let json = r#"{"speaker":"xenia","sample_rate":48000}"#;
        let c: UIConfig = serde_json::from_str(json).unwrap();
        assert!(!c.hide_to_tray_on_close);
    }

    #[test]
    fn config_missing_media_keys_flag_defaults_on() {
        // Configs written before the headset control setting existed must
        // adopt the enabled default, not lose the feature on upgrade.
        let json = r#"{"speaker":"xenia","sample_rate":48000}"#;
        let c: UIConfig = serde_json::from_str(json).unwrap();
        assert!(c.media_keys_enabled);
    }

    #[test]
    fn config_missing_important_on_top_flag_defaults_on() {
        // Configs written before the important-on-top setting existed must
        // adopt the enabled default, so the top block is there on upgrade.
        let json = r#"{"speaker":"xenia","sample_rate":48000}"#;
        let c: UIConfig = serde_json::from_str(json).unwrap();
        assert!(c.important_entries_on_top);
    }

    #[test]
    fn entry_missing_important_flag_defaults_false() {
        // History written before the star existed has no `important` key;
        // it must parse as an ordinary entry, not break the whole file.
        let json = r#"{"id":"11111111-1111-1111-1111-111111111111","original_text":"x","status":"ready","created_at":"2026-02-15T11:46:51.504055"}"#;
        let e: TextEntry = serde_json::from_str(json).unwrap();
        assert!(!e.important);
    }

    #[test]
    fn config_missing_engine_keys_defaults_to_teratts() {
        // Existing pre-#42 configs have no engine/piper_voice — must parse and
        // silently adopt the current default engine.
        let json = r#"{"speaker":"xenia","sample_rate":48000,"speech_rate":1.0}"#;
        let c: UIConfig = serde_json::from_str(json).unwrap();
        assert_eq!(c.engine, "teratts");
        assert_eq!(c.piper_voice, "ruslan");
        assert_eq!(c.teratts_voice, "ru_m5");
        assert_eq!(c.gigaedge_voice, "voice_2");
    }

    #[test]
    fn config_without_gigaedge_voice_defaults_to_voice_2() {
        // A config written before the engine existed has no gigaedge_voice
        // key; it must parse and adopt the default instead of failing load,
        // and must not disturb the other engines' voice choices.
        let json = r#"{"engine":"gigaedge","speaker":"xenia","teratts_voice":"ru_f1"}"#;
        let c: UIConfig = serde_json::from_str(json).unwrap();
        assert_eq!(c.gigaedge_voice, "voice_2");
        assert_eq!(c.teratts_voice, "ru_f1");
    }

    #[test]
    fn config_persisted_silero_native_engine_is_not_migrated() {
        // The default moved to TeraTTSv2, but a config that already names its
        // engine keeps it: no silent switch on upgrade.
        let json = r#"{"engine":"silero_native","speaker":"xenia"}"#;
        let c: UIConfig = serde_json::from_str(json).unwrap();
        assert_eq!(c.engine, "silero_native");
    }

    #[test]
    fn config_unknown_keys_are_ignored() {
        // Default serde behaviour: unknown keys are silently dropped, not an
        // error — newer builds may write fields this build does not know.
        let json = r#"{
            "speaker": "aidar",
            "brand_new_future_field": {"nested": true},
            "another_unknown": 42
        }"#;
        let c: UIConfig = serde_json::from_str(json).unwrap();
        assert_eq!(c.speaker, "aidar");
        // Everything else falls back to the defaults.
        assert_eq!(c.sample_rate, 24000);
        assert_eq!(c.engine, "teratts");
    }

    #[test]
    fn config_patch_all_none_default() {
        let p = UIConfigPatch::default();
        assert!(p.speaker.is_none());
        assert!(p.sample_rate.is_none());
        assert!(p.theme.is_none());
        assert!(p.teratts_voice.is_none());
    }

    #[test]
    fn entry_missing_optional_fields() {
        // Must handle older entries that lack optional fields.
        let json = r#"{
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "original_text": "Only text",
            "status": "pending",
            "created_at": "2025-01-01T12:00:00.000000"
        }"#;
        let e: TextEntry = serde_json::from_str(json).unwrap();
        assert!(e.audio_path.is_none());
        assert!(e.normalized_text.is_none());
        assert!(e.format.is_none());
        assert!(e.display_mode.is_none());
        assert!(e.html_source.is_none());
        assert!(e.source.is_none());
        assert!(!e.was_regenerated);
        assert!(e.generation.is_none());
        assert_eq!(e.generation_count, 0);
    }

    #[test]
    fn entry_source_serialization() {
        // All source values must round-trip via JSON as lowercase strings.
        let cases = [
            (EntrySource::Clipboard, "\"clipboard\""),
            (EntrySource::File, "\"file\""),
            (EntrySource::Url, "\"url\""),
        ];
        for (source, expected) in cases {
            let serialized = serde_json::to_string(&source).unwrap();
            assert_eq!(serialized, expected);
            let deserialized: EntrySource = serde_json::from_str(&serialized).unwrap();
            assert_eq!(deserialized, source);
        }
    }

    #[test]
    fn entry_generation_snapshot_roundtrip() {
        let generation = GenerationParams {
            engine: "silero_native".to_string(),
            voice: "xenia".to_string(),
            sample_rate: Some(24000),
            model: Some(ModelParams {
                name: "silero_v5_ru".to_string(),
                sha256: Some("ab12".repeat(32)),
                bundle_version: None,
                model_id: None,
                upstream_revision: None,
            }),
            app_version: "0.4.0".to_string(),
            code_block_mode: Some("read".to_string()),
            image_mode: Some("describe_link".to_string()),
            normalized_text_sha256: Some("cd34".repeat(32)),
            audio_codec: Some("Ogg Opus".to_string()),
            audio_bytes: Some(54321),
            timings: Some(GenerationTimings {
                synthesis_ms: 12_000,
                saving_ms: Some(800),
                total_ms: 12_800,
            }),
        };
        let entry_json = format!(
            r#"{{
                "id": "550e8400-e29b-41d4-a716-446655440000",
                "original_text": "Тест",
                "status": "ready",
                "created_at": "2025-01-01T12:00:00.000000",
                "audio_generated_at": "2025-01-01T12:01:00.000000",
                "generation_count": 2,
                "generation": {}
            }}"#,
            serde_json::to_string(&generation).unwrap()
        );
        let e: TextEntry = serde_json::from_str(&entry_json).expect("parse entry with snapshot");
        assert_eq!(e.generation_count, 2);
        assert_eq!(e.generation.as_ref(), Some(&generation));

        let round: TextEntry = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!(round.generation, e.generation);
        assert_eq!(round.generation_count, 2);
    }

    #[test]
    fn entry_generation_snapshot_absent_fields_deserialize_as_none() {
        // A snapshot without optional keys (model, checksums, audio facts)
        // must still parse; unknown-ness is null, not a parse error.
        let json = r#"{
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "original_text": "Тест",
            "status": "ready",
            "created_at": "2025-01-01T12:00:00.000000",
            "generation": {
                "engine": "piper",
                "voice": "ruslan",
                "app_version": "0.5.0"
            }
        }"#;
        let e: TextEntry = serde_json::from_str(json).expect("parse minimal snapshot");
        let g = e.generation.expect("snapshot present");
        assert_eq!(g.engine, "piper");
        assert_eq!(g.voice, "ruslan");
        assert_eq!(g.sample_rate, None);
        assert_eq!(g.model, None);
        assert_eq!(g.audio_codec, None);
    }

    #[test]
    fn generation_timings_are_optional_and_absent_save_stays_absent() {
        // Older snapshots carry no timings at all, and an engine that encodes
        // while it synthesizes has no separate save pass: both cases must
        // parse, and the save measurement must stay out of the JSON instead of
        // claiming 0 ms.
        let minimal = r#"{
            "engine": "piper",
            "voice": "ruslan",
            "app_version": "0.5.0"
        }"#;
        let parsed: GenerationParams =
            serde_json::from_str(minimal).expect("snapshot without timings");
        assert_eq!(parsed.timings, None);

        let timings = GenerationTimings {
            synthesis_ms: 211_400,
            saving_ms: None,
            total_ms: 211_400,
        };
        let json = serde_json::to_string(&timings).unwrap();
        assert_eq!(json, r#"{"synthesis_ms":211400,"total_ms":211400}"#);
        let back: GenerationTimings = serde_json::from_str(&json).unwrap();
        assert_eq!(back, timings);
    }

    #[test]
    fn entry_html_source_roundtrip() {
        // HTML-ingested entries keep their sanitized source alongside the
        // extracted original_text.
        let json = r#"{
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "original_text": "Вызови API",
            "status": "pending",
            "format": "html",
            "html_source": "<p>Вызови <code>API</code></p>",
            "created_at": "2025-01-01T12:00:00.000000"
        }"#;
        let e: TextEntry = serde_json::from_str(json).unwrap();
        assert_eq!(e.format, Some(TextFormat::Html));
        assert_eq!(
            e.html_source.as_deref(),
            Some("<p>Вызови <code>API</code></p>")
        );
        let serialized = serde_json::to_string(&e).unwrap();
        let e2: TextEntry = serde_json::from_str(&serialized).unwrap();
        assert_eq!(e2.format, Some(TextFormat::Html));
        assert_eq!(e2.html_source, e.html_source);
    }

    #[test]
    fn entry_title_and_note_roundtrip() {
        // Editable metadata persists as plain optional strings; both are
        // `#[serde(default)]` so pre-#353 histories keep parsing.
        let json = r##"{
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "original_text": "# Установка\nТекст",
            "status": "pending",
            "title": "Установка",
            "note": "вернуться к бенчмаркам Wasm",
            "created_at": "2025-01-01T12:00:00.000000"
        }"##;
        let e: TextEntry = serde_json::from_str(json).unwrap();
        assert_eq!(e.title.as_deref(), Some("Установка"));
        assert_eq!(e.note.as_deref(), Some("вернуться к бенчмаркам Wasm"));

        let serialized = serde_json::to_string(&e).unwrap();
        let e2: TextEntry = serde_json::from_str(&serialized).unwrap();
        assert_eq!(e2.title, e.title);
        assert_eq!(e2.note, e.note);
    }

    #[test]
    fn legacy_entry_without_title_or_note_parses() {
        let json = r#"{
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "original_text": "Текст",
            "status": "pending",
            "created_at": "2025-01-01T12:00:00.000000"
        }"#;
        let e: TextEntry = serde_json::from_str(json).unwrap();
        assert_eq!(e.title, None);
        assert_eq!(e.note, None);
    }

    #[test]
    fn entry_format_serialization() {
        // All format values must round-trip via JSON as lowercase strings.
        let cases = [
            (TextFormat::Plain, "\"plain\""),
            (TextFormat::Markdown, "\"markdown\""),
            (TextFormat::Html, "\"html\""),
        ];
        for (format, expected) in cases {
            let serialized = serde_json::to_string(&format).unwrap();
            assert_eq!(serialized, expected);
            let deserialized: TextFormat = serde_json::from_str(&serialized).unwrap();
            assert_eq!(deserialized, format);
        }
    }

    #[test]
    fn entry_display_mode_roundtrip() {
        // The viewer's display choice persists separately from the immutable
        // source format, as lowercase `rendered` / `plain` strings.
        let json = r##"{
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "original_text": "# Установка",
            "status": "pending",
            "format": "markdown",
            "display_mode": "plain",
            "created_at": "2025-01-01T12:00:00.000000"
        }"##;
        let e: TextEntry = serde_json::from_str(json).unwrap();
        assert_eq!(e.format, Some(TextFormat::Markdown));
        assert_eq!(e.display_mode, Some(DisplayMode::Plain));

        let round: TextEntry = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!(round.format, Some(TextFormat::Markdown));
        assert_eq!(round.display_mode, Some(DisplayMode::Plain));

        for (mode, expected) in [
            (DisplayMode::Rendered, "\"rendered\""),
            (DisplayMode::Plain, "\"plain\""),
        ] {
            let serialized = serde_json::to_string(&mode).unwrap();
            assert_eq!(serialized, expected);
            let deserialized: DisplayMode = serde_json::from_str(&serialized).unwrap();
            assert_eq!(deserialized, mode);
        }
    }

    #[test]
    fn legacy_history_entry_without_display_mode_parses() {
        // history.json written before the field existed: the source format
        // stays as persisted and the display choice defaults to None (the
        // rendered view). Re-saving writes the field explicitly as null.
        let json = r##"{
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "original_text": "# Установка",
            "status": "ready",
            "format": "markdown",
            "created_at": "2025-01-01T12:00:00.000000"
        }"##;
        let e: TextEntry = serde_json::from_str(json).unwrap();
        assert_eq!(e.format, Some(TextFormat::Markdown));
        assert_eq!(e.display_mode, None);

        let value: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert!(value["display_mode"].is_null());
    }

    #[test]
    fn entry_status_serialization() {
        // All status values must round-trip via JSON as lowercase strings.
        let cases = [
            (EntryStatus::Pending, "\"pending\""),
            (EntryStatus::Processing, "\"processing\""),
            (EntryStatus::Ready, "\"ready\""),
            (EntryStatus::Playing, "\"playing\""),
            (EntryStatus::Error, "\"error\""),
            (EntryStatus::Cancelled, "\"cancelled\""),
        ];
        for (status, expected) in cases {
            let serialized = serde_json::to_string(&status).unwrap();
            assert_eq!(serialized, expected);
            let deserialized: EntryStatus = serde_json::from_str(&serialized).unwrap();
            assert_eq!(deserialized, status);
        }
    }

    #[test]
    fn config_roundtrip() {
        let c = UIConfig::default();
        let j = serde_json::to_string(&c).unwrap();
        let c2: UIConfig = serde_json::from_str(&j).unwrap();
        assert_eq!(c.speaker, c2.speaker);
        assert_eq!(c.sample_rate, c2.sample_rate);
    }

    #[test]
    fn history_file_roundtrip_with_entry() {
        let entry_json = r#"{
            "id": "550e8400-e29b-41d4-a716-446655440001",
            "original_text": "Тест",
            "normalized_text": null,
            "status": "pending",
            "created_at": "2025-06-01T08:00:00.000000",
            "audio_path": null,
            "timestamps_path": null,
            "duration_sec": null,
            "audio_generated_at": null,
            "was_regenerated": false,
            "error_message": null
        }"#;
        let e: TextEntry = serde_json::from_str(entry_json).unwrap();
        let h = HistoryFile {
            version: 1,
            entries: vec![e],
        };
        let j = serde_json::to_string_pretty(&h).unwrap();
        let h2: HistoryFile = serde_json::from_str(&j).unwrap();
        assert_eq!(h2.entries[0].original_text, "Тест");
        assert_eq!(h2.entries[0].status, EntryStatus::Pending);
    }
    #[test]
    fn config_ignores_the_removed_player_hotkeys_field() {
        // config.json written by an older build still carries the dropped
        // `player_hotkeys` map. Unknown fields are ignored on load, and the key
        // disappears on the next save because UIConfig serializes only its own
        // fields.
        let json = r#"{
            "player_hotkeys": { "play_pause": "Enter" },
            "engine": "piper"
        }"#;
        let config: UIConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.engine, "piper");
        assert_eq!(config.speaker, "aidar");

        let saved = serde_json::to_value(&config).unwrap();
        assert!(saved.get("player_hotkeys").is_none());
    }
}
