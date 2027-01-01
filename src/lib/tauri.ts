import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen as tauriListen, type Event, type UnlistenFn } from '@tauri-apps/api/event';

export type { UnlistenFn };

// --- Shared types (mirror openspec/specs/ipc-commands/spec.md) ---

export type EntryId = string;

export type EntryStatus =
  | 'pending'
  | 'processing'
  | 'ready'
  | 'playing'
  | 'error'
  | 'cancelled';

export type EntryFormat = 'plain' | 'markdown' | 'html';

/** Viewer display mode: the rendered view of the entry's source format, or
 * the verbatim original text. */
export type DisplayMode = 'rendered' | 'plain';

/** Where an entry's text came from (recorded at ingestion; null for
 * entries created before the field existed). */
export type EntrySource = 'clipboard' | 'file' | 'url';

/** How local resources of an imported document are stored. Chosen in
 * Settings; the entry records the mode used at its import time. */
export type ImportAssetMode = 'hardlink' | 'copy' | 'absolute';

export interface TextEntry {
  id: EntryId;
  original_text: string;
  normalized_text: string | null;
  status: EntryStatus;
  /** Source format recorded at ingestion; null = never recorded (older
   * entries, or a path that cannot classify its text). Immutable: the
   * viewer never writes it. */
  format: EntryFormat | null;
  /** Viewer display mode persisted for this entry; null = never chosen, the
   * viewer renders the source format. Display-only. */
  display_mode: DisplayMode | null;
  /** Sanitized HTML kept for rendering in HTML mode; set only for
   * HTML-ingested entries (their original_text is the extracted TTS text). */
  html_source: string | null;
  /** Where the text came from; null for legacy entries. */
  source: EntrySource | null;
  /** Absolute path of the imported source file, regardless of mode. */
  source_path: string | null;
  /** Mode frozen at import; null for entries without local assets. */
  asset_mode: ImportAssetMode | null;
  /** Folder under data/sources/ with the source snapshot and manifest. */
  asset_dir: string | null;
  /** Resources that fell back from hardlink to copy. */
  asset_fallback_count: number;
  /** Display title seeded from the first usable line of `original_text` and
   * editable in the viewer header; null = fall back to the same derivation
   * (legacy entries and cleared titles). */
  title: string | null;
  /** Free-form user note shown under the title; never part of the TTS input. */
  note: string | null;
  /** User-marked important entry: pinned to the top block and starred. */
  important: boolean;
  created_at: string;               // ISO 8601, naive UTC
  audio_generated_at: string | null;
  audio_path: string | null;
  timestamps_path: string | null;
  duration_sec: number | null;
  was_regenerated: boolean;
  /** How many times audio was successfully baked (survives regeneration). */
  generation_count: number;
  /** Snapshot of the synthesis parameters that produced the current audio;
   * null for entries from older builds and entries without audio. */
  generation: GenerationParams | null;
  error_message: string | null;
}

export interface ModelParams {
  name: string;
  sha256: string | null;
  bundle_version?: string | null;
  model_id?: string | null;
  upstream_revision?: string | null;
}

export interface GenerationParams {
  /** Legacy `piper` is accepted for history snapshots but never selected. */
  engine: LegacyEngineId;
  voice: string;
  sample_rate: number | null;
  model: ModelParams | null;
  app_version: string;
  code_block_mode: string | null;
  image_mode: string | null;
  normalized_text_sha256: string | null;
  audio_codec: string | null;
  audio_bytes: number | null;
  /** Omitted on snapshots written before the measurement existed. */
  timings?: GenerationTimings;
}

/** Measured cost of one generation, in milliseconds. */
/**
 * Measured cost of one generation, in milliseconds. Reached through
 * `GenerationParams.timings`, so it is not exported on its own.
 */
interface GenerationTimings {
  synthesis_ms: number;
  /** Omitted when the engine encoded while it synthesized (no separate save). */
  saving_ms?: number;
  total_ms: number;
}

export interface WordTimestamp {
  word: string;
  start: number;
  end: number;
  original_pos: [number, number];
}

type Theme = 'light' | 'dark' | 'auto';

export type EngineKind = 'silero' | 'silero_native' | 'teratts' | 'gigaedge';

/** Engine id that may still arrive from stored data. `piper` is a legacy
 * value kept only for display and coercion; it is never selectable. */
export type LegacyEngineId = EngineKind | 'piper';

/** Machine-readable localizable text (same shape subset as CommandError:
 * translated by the frontend via catalogs, `message` as raw fallback). */
interface LocalizedText {
  code: string;
  params?: string[];
  message?: string;
}

interface EngineAvailability {
  /** Whether the engine can be selected from the UI, as reported by the
   *  backend's runtime probe (bundle presence or Python availability). */
  available: boolean;
  /** Coded explanation rendered through the localization layer when
   *  `available` is `false`. Null when the engine is available. */
  reason: LocalizedText | null;
  /** Whether the engine can read English prose in English (its text profile's
   *  capability). The Settings dialog uses it to explain what the English
   *  reading setting will do instead of hard-coding engine names; requesting
   *  `native` on an engine without it falls back to narration. */
  reads_latin_natively: boolean;
}

export type ModelAssetId = 'silero_native' | 'teratts' | 'gigaedge';

export interface ModelAssetStatus {
  id: ModelAssetId;
  kind: 'bundle' | 'voice';
  installed: boolean;
  active: boolean;
  installed_version: string | null;
  model_id: string | null;
  upstream_revision: string | null;
  /** Voice ids shipped inside the bundle (Silero/TeraTTS); empty for voices. */
  bundled_voices?: string[];
  installed_bytes: number;
  latest_version: string | null;
  latest_bytes: number | null;
  update_available: boolean;
  skipped: boolean;
  deletable: boolean;
  error: string | null;
}

export interface ModelStatus {
  assets: ModelAssetStatus[];
  total_bytes: number;
  channel_error: string | null;
  checked_at: string | null;
}

/** Optional RUAccent neural accentuation component (TeraTTSv2 only). */
export type AccentVariant = 'int8' | 'fp32';

/** Engine id shared with the Rust side (`tts::ruaccent::COMPONENT`): the
 * component directory name and the `engine` field of its bundle-download
 * events, so the UI can tell the accent download apart from an engine one. */
export const ACCENT_COMPONENT_ID = 'ruaccent-nn';

export interface AccentStatus {
  /** A fully installed variant the engine can load. */
  installed: boolean;
  /** Installed variant; null when the dictionary mode is active. */
  variant: AccentVariant | null;
  /** Bytes on disk. Non-zero with installed=false is a removable leftover. */
  bytes: number;
}

export interface AvailableEngines {
  silero: EngineAvailability;
  silero_native: EngineAvailability;
  teratts: EngineAvailability;
  gigaedge: EngineAvailability;
}

/** Reading column width of the text viewer: "narrow" (default) | "wide". */
export type ReadingWidth = 'narrow' | 'wide';

export interface UIConfig {
  speaker: string;
  /** Shared across engines. Global default 24000 — the native Silero
   *  engine's own default. */
  sample_rate: number;
  speech_rate: number;
  notify_on_ready: boolean;
  notify_on_error: boolean;
  text_format: string;
  max_cache_size_mb: number;
  /** Code block narration: "brief" (default) | "read". */
  code_block_mode: string;
  /** Image narration: "skip" | "describe" (default) | "describe_link". */
  image_mode: string;
  /** How Latin prose is read: "auto" (default) | "native" | "narrated".
   *  Resolved against the engine capability on the backend; the stored value
   *  is the listener's preference and is never rewritten by an engine switch. */
  english_reading: string;
  /** Reading column width: "narrow" (default) | "wide". */
  reading_width: ReadingWidth;
  /** Reading text scale in percent (80–200), default 100. */
  reading_scale: number;
  theme: Theme;
  /** UI language: "ru" (default) | "en". Mirrors UIConfig.language on the
   *  backend; narrowed to a Locale via toLocale() before use. */
  language: string;
  /** Resource import strategy for new file imports; default hardlink. */
  import_asset_mode: ImportAssetMode;
  window_geometry: [number, number, number, number] | null;
  preview_dialog_enabled: boolean;
  /** Hide the window into the system tray on close instead of quitting.
   *  Off by default — closing the window exits the app. */
  hide_to_tray_on_close: boolean;
  /** Register with the OS media controls (MPRIS/SMTC) for headset play/pause.
   *  On by default. */
  media_keys_enabled: boolean;
  /** Duplicate important entries into a block at the top of the queue.
   *  On by default; turning it off leaves just the star in the list. */
  important_entries_on_top: boolean;
  /** Active TTS engine. A legacy `piper` value may still come from an old
   *  config: storage keeps it until the next save, while selection coerces it. */
  engine: LegacyEngineId;
  /** Active TeraTTS voice id ("ru_m5" default; any id from the installed
   *  bundle manifest, including the English styles). */
  teratts_voice: string;
  /** Active GigaEdge voice id from the installed bundle manifest
   *  ("voice_2" default; voice_1 is the female voice). */
  gigaedge_voice: string;
}

/** Persisted patch: selectable engine ids only, so a save can never write a
 *  legacy engine id back into the config. */
export type UIConfigPatch = Partial<Omit<UIConfig, 'engine'>> & {
  engine?: EngineKind;
};

/// Inclusive playback-speed range enforced by the `set_speed` command
/// (openspec/specs/ipc-commands). Single TS home for the limit — the Rust
/// side validates against the same range independently.
export const MIN_SPEED = 0.5;
export const MAX_SPEED = 3.0;

export function clampSpeed(v: number): number {
  return Math.min(MAX_SPEED, Math.max(MIN_SPEED, v));
}

/** One character the active engine's text frontend cannot read. */
export interface UnreadableCharacter {
  character: string;
  /** Unicode scalar value (`124` for `|`). */
  codepoint: number;
  /** Zero-based character index in the normalized text. */
  char_index: number;
  /** 1-based line of the first occurrence in the source text. */
  source_line: number;
  /** 1-based column of that occurrence. */
  source_column: number;
  /** The source line containing the occurrence. */
  source_snippet: string;
  /** Stable engine id that reported the character (`teratts`, …). */
  engine: EngineKind;
}

export interface PreviewNormalizeResult {
  normalized: string;
  unreadable: UnreadableCharacter | null;
}

/** One-word audio preview for the dictionary editor (issue #349):
 *  `spoken_text` is what was actually synthesized (the normalized reading or
 *  the stress-adjusted spoken form), `wav_base64` a mono WAV and
 *  `duration_sec` its length. */
export interface PreviewPronunciationResult {
  spoken_text: string;
  wav_base64: string;
  duration_sec: number;
}

/** How a dictionary preview derives the text to speak: the pipeline reading
 *  of the token (`normalize`) or the typed spoken form (`spoken`). */
export type PreviewPronunciationMode = 'normalize' | 'spoken';

/** Result of the backend import file reader: UTF-8 text plus the canonical
 *  name of the encoding actually used (text-import spec, #224). */
export interface ReadTextFileResult {
  text: string;
  encoding: string;
}

/** Result of the backend page fetcher for URL imports: decoded text, the
 *  encoding used, and the response content type the frontend routes on. */
export interface FetchUrlTextResult {
  text: string;
  encoding: string;
  content_type: string | null;
}

/** Canonical `encoding_rs` names of every encoding offered by the manual
 *  override dialog — mirrors SUPPORTED_ENCODING_NAMES in
 *  src-tauri/src/import.rs (the Rust side stays the source of truth). */
export const IMPORT_ENCODING_NAMES = [
  'UTF-8',
  'UTF-16LE',
  'UTF-16BE',
  'windows-1251',
  'IBM866',
  'ISO-8859-5',
  'KOI8-R',
  'KOI8-U',
  'x-mac-cyrillic',
  'windows-1250',
  'windows-1252',
  'ISO-8859-1',
  'ISO-8859-15',
] as const;

export type CleanupMode =
  | { mode: 'size_limit'; target_mb: number }
  | { mode: 'all' };

export interface ClearCacheArgs {
  mode: CleanupMode;
  delete_texts: boolean;
}

export interface ClearCacheResult {
  deleted_files: number;
  deleted_entries: number;
  freed_bytes: number;
}

/** User dictionary entry as the editor sees it (change `user-dictionary`):
 * the mapping plus the backend-computed marker for entries shadowing a
 * built-in table. */
export interface DictionaryEntryDto {
  from: string;
  to: string;
  forms: string[];
  overridesBuiltin: boolean;
}

/** Entry payload for save — `from` as typed, keyed case-insensitively. */
export interface DictionaryEntryInput {
  from: string;
  to: string;
  forms: string[];
}

/** Dictionary collection scope offered by the editor: every engine, or one
 *  selectable engine. Legacy scopes (e.g. `piper`) stored in dictionary files
 *  are preserved by the backend but are never offered here. */
export type DictionaryScope =
  | 'global'
  | 'silero'
  | 'silero_native'
  | 'teratts'
  | 'gigaedge';

/** One named dictionary collection as the editor sees it. */
export interface DictionaryCollectionDto {
  scope: DictionaryScope;
  name: string;
  entries: DictionaryEntryDto[];
}

/** Import outcome counts. */
export interface ImportReport {
  added: number;
  updated: number;
  skipped: number;
}

/** How an import interacts with the current dictionary. */
export type DictionaryImportMode = 'merge' | 'replace';

// --- Commands (frontend → backend) ---

export const commands = {
  addClipboardEntry: (play_when_ready: boolean): Promise<EntryId> =>
    tauriInvoke('add_clipboard_entry', { playWhenReady: play_when_ready }),

  addTextEntry: (
    text: string,
    play_when_ready: boolean,
    format?: EntryFormat,
    html_source?: string,
    source?: EntrySource,
    source_path?: string | null,
  ): Promise<EntryId> =>
    tauriInvoke('add_text_entry', {
      text,
      playWhenReady: play_when_ready,
      format: format ?? null,
      htmlSource: html_source ?? null,
      source: source ?? null,
      sourcePath: source_path ?? null,
    }),

  getEntries: (): Promise<TextEntry[]> =>
    tauriInvoke('get_entries'),

  getEntry: (id: EntryId): Promise<TextEntry | null> =>
    tauriInvoke('get_entry', { id }),

  deleteEntry: (id: EntryId): Promise<void> =>
    tauriInvoke('delete_entry', { id }),

  deleteAudio: (id: EntryId): Promise<void> =>
    tauriInvoke('delete_audio', { id }),

  regenerateEntry: (id: EntryId, play_when_ready: boolean): Promise<void> =>
    tauriInvoke('regenerate_entry', { id, playWhenReady: play_when_ready }),

  setEntryDisplayMode: (id: EntryId, displayMode: DisplayMode): Promise<void> =>
    tauriInvoke('set_entry_display_mode', { id, displayMode }),
  /** Persist the editable title; `null` clears it so the UI falls back to the
   * derived title. Trims and enforces the 200-character limit server-side. */
  setEntryTitle: (id: EntryId, title: string | null): Promise<void> =>
    tauriInvoke('set_entry_title', { id, title }),

  /** Persist the editable note; `null` clears it. Trims and enforces the
   * 2000-character limit server-side; never part of the TTS input. */
  setEntryNote: (id: EntryId, note: string | null): Promise<void> =>
    tauriInvoke('set_entry_note', { id, note }),

  /** Mark or unmark an entry as important. Survives status changes and
   * regeneration; display-only. */
  setEntryImportant: (id: EntryId, important: boolean): Promise<void> =>
    tauriInvoke('set_entry_important', { id, important }),

  cancelSynthesis: (id: EntryId): Promise<void> =>
    tauriInvoke('cancel_synthesis', { id }),

  playEntry: (id: EntryId): Promise<void> =>
    tauriInvoke('play_entry', { id }),

  pausePlayback: (): Promise<void> =>
    tauriInvoke('pause_playback'),

  resumePlayback: (): Promise<void> =>
    tauriInvoke('resume_playback'),

  stopPlayback: (): Promise<void> =>
    tauriInvoke('stop_playback'),

  /** Whether tauri-plugin-updater can serve this install (#226): Windows
   * always, Linux only when running from an AppImage. Gates the whole
   * update UI — .deb/nix installs opt out instead of failing checks. */
  updaterSupported: (): Promise<boolean> =>
    tauriInvoke('updater_supported'),

  /** Destroy the mpv subprocess before the updater runs the installer
   * (#211): the installer force-kills the app, so the exit-time cleanup
   * never runs and the orphaned mpv.exe would lock the install dir. */
  shutdownPlayerForUpdate: (): Promise<void> =>
    tauriInvoke('shutdown_player_for_update'),

  seekTo: (position_sec: number): Promise<void> =>
    tauriInvoke('seek_to', { positionSec: position_sec }),

  setSpeed: (speed: number): Promise<void> =>
    tauriInvoke('set_speed', { speed }),

  setVolume: (volume: number): Promise<void> =>
    tauriInvoke('set_volume', { volume }),

  getConfig: (): Promise<UIConfig> =>
    tauriInvoke('get_config'),

  updateConfig: (patch: UIConfigPatch): Promise<void> =>
    tauriInvoke('update_config', { patch }),

  /** All dictionary collections (global plus every saved engine collection). */
  getDictionaries: (): Promise<DictionaryCollectionDto[]> =>
    tauriInvoke('get_dictionaries'),

  /** Validate-all + atomically replace one collection, then refresh the
   * pipeline; any invalid entry rejects and the file stays unchanged. */
  saveDictionary: (scope: DictionaryScope, entries: DictionaryEntryInput[]): Promise<void> =>
    tauriInvoke('save_dictionary', { scope, entries }),

  /** Import a dictionary TOML file into the selected collection in the chosen
   * mode; returns the added/updated/skipped counts. */
  importDictionary: (
    path: string,
    mode: DictionaryImportMode,
    scope: DictionaryScope,
  ): Promise<ImportReport> =>
    tauriInvoke('import_dictionary', { path, mode, scope }),

  /** Write the selected collection as dictionary TOML to the chosen path. */
  exportDictionary: (path: string, scope: DictionaryScope): Promise<void> =>
    tauriInvoke('export_dictionary', { path, scope }),

  /** Native open dialog filtered to dictionary TOML files; null = cancelled. */
  pickDictionaryImportPath: (): Promise<string | null> =>
    tauriInvoke('pick_dictionary_import_path'),

  /** Native save dialog suggesting user_dictionary.toml; null = cancelled. */
  pickDictionaryExportPath: (): Promise<string | null> =>
    tauriInvoke('pick_dictionary_export_path'),

  getAvailableEngines: (): Promise<AvailableEngines> =>
    tauriInvoke('get_available_engines'),

  /** Voice ids shipped by the installed TeraTTS bundle, in manifest order;
   *  empty when the bundle is missing or unreadable. */
  getTerattsVoices: (): Promise<string[]> =>
    tauriInvoke('get_teratts_voices'),

  /** Voice ids shipped by the installed GigaEdge bundle, in manifest order;
   *  empty when the bundle is missing or unreadable. */
  getGigaEdgeVoices: (): Promise<string[]> =>
    tauriInvoke('get_gigaedge_voices'),

  downloadSileroNativeBundle: (): Promise<void> =>
    tauriInvoke('download_silero_native_bundle'),

  downloadTerattsBundle: (): Promise<void> =>
    tauriInvoke('download_teratts_bundle'),

  downloadGigaEdgeBundle: (): Promise<void> =>
    tauriInvoke('download_gigaedge_bundle'),

  getModelStatus: (force = false): Promise<ModelStatus> =>
    tauriInvoke('get_model_status', { force }),

  installModelAsset: (asset: ModelAssetId): Promise<void> =>
    tauriInvoke('install_model_asset', { asset }),

  deleteModelAsset: (asset: ModelAssetId): Promise<number> =>
    tauriInvoke('delete_model_asset', { asset }),

  skipModelUpdate: (asset: ModelAssetId, version: string): Promise<void> =>
    tauriInvoke('skip_model_update', { asset, version }),

  /** Installed state of the optional RUAccent accentuation component. */
  getAccentStatus: (): Promise<AccentStatus> => tauriInvoke('get_accent_status'),

  /** Download and install one accentuation variant. Progress and the final
   *  outcome arrive through the `bundle_download_*` events with
   *  `engine: ACCENT_COMPONENT_ID`; switching variants replaces the previous
   *  one only after the new files verified. */
  installAccentComponent: (variant: AccentVariant): Promise<void> =>
    tauriInvoke('install_accent_component', { variant }),

  /** Delete both variants and the installed.json record; returns the
   *  reclaimed bytes. */
  deleteAccentComponent: (): Promise<number> => tauriInvoke('delete_accent_component'),

  getTimestamps: (id: EntryId): Promise<WordTimestamp[]> =>
    tauriInvoke('get_timestamps', { id }),

  clearCache: (args: ClearCacheArgs): Promise<ClearCacheResult> =>
    tauriInvoke('clear_cache', { args }),

  getCacheStats: (): Promise<{ total_bytes: number; audio_file_count: number }> =>
    tauriInvoke('get_cache_stats'),

  getCacheDir: (): Promise<string> =>
    tauriInvoke('get_cache_dir'),

  getLogDir: (): Promise<string> =>
    tauriInvoke('get_log_dir'),

  /** Open a folder in the OS file manager (FileManager1 on Linux). */
  openFolder: (path: string): Promise<void> =>
    tauriInvoke('open_folder', { path }),

  /** Reveal a file in the OS file manager with the item selected. */
  revealPath: (path: string): Promise<void> =>
    tauriInvoke('reveal_path', { path }),

  previewNormalize: (text: string): Promise<PreviewNormalizeResult> =>
    tauriInvoke('preview_normalize', { text }),

  /** Dump the preview source into the app data directory for a bug report and
   *  return the absolute file path. */
  savePreviewSource: (text: string): Promise<string> =>
    tauriInvoke('save_preview_source', { text }),

  /** Speak one dictionary word with the active engine (issue #349). The
   *  preview is ephemeral: no entry, timestamps, queue state or events are
   *  created. The audio arrives as base64 and is deleted from disk before the
   *  response. */
  previewPronunciation: (
    text: string,
    mode: PreviewPronunciationMode,
  ): Promise<PreviewPronunciationResult> =>
    tauriInvoke('preview_pronunciation', { text, mode }),

  /** Play a synthesized preview WAV through the app's preview mpv player
   *  (issue #349). The webview never decodes audio: the bytes come back here
   *  from the in-memory cache and the backend writes them for mpv. */
  previewPlay: (wavBase64: string): Promise<void> =>
    tauriInvoke('preview_play', { wavBase64 }),

  /** Stop and release the preview player. Idempotent. */
  previewStop: (): Promise<void> => tauriInvoke('preview_stop'),

  /** Native save dialog for an entry's audio export (#225): the default name
   * and filter follow the entry's stored audio format (rfd backend, like the
   * import picker). null = the user cancelled the dialog. */
  pickExportAudioPath: (id: EntryId): Promise<string | null> =>
    tauriInvoke('pick_export_audio_path', { id }),

  /** Copy the entry's cached audio file to the chosen path (#225). The cache
   * original is untouched and no entry_updated is emitted. */
  exportAudio: (id: EntryId, path: string): Promise<void> =>
    tauriInvoke('export_audio', { id, path }),

  /** Raw bytes of a remote image for the viewer's "Copy image" action.
   * Fetched by a Rust command (scheme/content-type/size validated there) —
   * the webview holds no arbitrary-host http capability (#231). */
  fetchImageBytes: (url: string): Promise<number[]> =>
    tauriInvoke('fetch_image_bytes', { url }),

  /** Data URI for an image authored in an imported document. The backend
   * resolves the URL through the entry's assets; no path crosses IPC. */
  readLocalImage: (id: string, url: string): Promise<string> =>
    tauriInvoke('read_local_image', { id, url }),

  /** Native file picker filtered to importable extensions; null = cancelled
   * (#224). Runs on plain rfd backend-side (no dialog plugin/capability). */
  pickImportFile: (): Promise<string | null> =>
    tauriInvoke('pick_import_file'),

  /** Read a local text file for import; pass an encoding name from
   * IMPORT_ENCODING_NAMES to re-decode under the user's explicit choice. */
  readTextFile: (path: string, encoding?: string): Promise<ReadTextFileResult> =>
    tauriInvoke('read_text_file', { path, encoding: encoding ?? null }),

  /** Fetch an http(s) page for import (scheme/size/timeouts validated in
   * the backend command), decoded to UTF-8 with its content type (#224). */
  fetchUrlText: (url: string): Promise<FetchUrlTextResult> =>
    tauriInvoke('fetch_url_text', { url }),
};

// --- Events (backend → frontend) ---

export interface EntryUpdatedPayload { entry: TextEntry; }
export interface EntryRemovedPayload { id: EntryId; }
/** `synthesis_progress` payload: which stage runs, how far it got, and the
 * backend's remaining-time estimate in seconds (`null` until the first unit of
 * the stage is measured, so the card shows the stage name alone). */
export interface SynthesisProgressPayload {
  entry_id: EntryId;
  /** `synthesizing` while the engine produces audio, `saving` while the
   * staged WAV is encoded to Opus. */
  stage: 'synthesizing' | 'saving';
  done: number;
  total: number;
  eta_sec: number | null;
}
export interface PlaybackPositionPayload { position_sec: number; entry_id: EntryId; duration_sec: number | null; }
export interface PlaybackStartedPayload { entry_id: EntryId; duration_sec: number | null; }
export interface PlaybackPausedPayload { entry_id: EntryId; position_sec: number; }
export interface PlaybackFinishedPayload { entry_id: EntryId; }
export interface ModelErrorPayload { message: string; }
export interface TtsErrorPayload { entry_id: EntryId; message: string; }
export interface TtsFatalPayload { message: string; }


export interface BundleDownloadStartedPayload {
  engine: string;
}
export interface BundleDownloadProgressPayload {
  engine: string;
  /** Bundle-relative file path from the manifest. */
  file: string;
  file_idx: number;
  total_files: number;
  downloaded_bytes: number;
  /** Expected size from the manifest. */
  total_bytes: number;
  /** Set when the file was already on disk and valid (sha256 match). */
  skipped?: boolean;
}
export interface BundleDownloadFinishedPayload {
  engine: string;
  ok: boolean;
  /** Russian-language failure message, present when ok=false. */
  message?: string;
}

export const events = {
  entryUpdated: (cb: (p: EntryUpdatedPayload) => void): Promise<UnlistenFn> =>
    tauriListen<EntryUpdatedPayload>('entry_updated', (e: Event<EntryUpdatedPayload>) => cb(e.payload)),

  entryRemoved: (cb: (p: EntryRemovedPayload) => void): Promise<UnlistenFn> =>
    tauriListen<EntryRemovedPayload>('entry_removed', (e: Event<EntryRemovedPayload>) => cb(e.payload)),

  synthesisProgress: (cb: (p: SynthesisProgressPayload) => void): Promise<UnlistenFn> =>
    tauriListen<SynthesisProgressPayload>('synthesis_progress', (e) => cb(e.payload)),

  playbackPosition: (cb: (p: PlaybackPositionPayload) => void): Promise<UnlistenFn> =>
    tauriListen<PlaybackPositionPayload>('playback_position', (e) => cb(e.payload)),

  playbackStarted: (cb: (p: PlaybackStartedPayload) => void): Promise<UnlistenFn> =>
    tauriListen<PlaybackStartedPayload>('playback_started', (e) => cb(e.payload)),

  playbackPaused: (cb: (p: PlaybackPausedPayload) => void): Promise<UnlistenFn> =>
    tauriListen<PlaybackPausedPayload>('playback_paused', (e) => cb(e.payload)),

  playbackStopped: (cb: () => void): Promise<UnlistenFn> =>
    tauriListen<Record<string, never>>('playback_stopped', () => cb()),

  playbackFinished: (cb: (p: PlaybackFinishedPayload) => void): Promise<UnlistenFn> =>
    tauriListen<PlaybackFinishedPayload>('playback_finished', (e) => cb(e.payload)),

  modelLoading: (cb: () => void): Promise<UnlistenFn> =>
    tauriListen<Record<string, never>>('model_loading', () => cb()),

  modelLoaded: (cb: () => void): Promise<UnlistenFn> =>
    tauriListen<Record<string, never>>('model_loaded', () => cb()),

  modelError: (cb: (p: ModelErrorPayload) => void): Promise<UnlistenFn> =>
    tauriListen<ModelErrorPayload>('model_error', (e) => cb(e.payload)),

  ttsError: (cb: (p: TtsErrorPayload) => void): Promise<UnlistenFn> =>
    tauriListen<TtsErrorPayload>('tts_error', (e) => cb(e.payload)),

  ttsdRestarting: (cb: () => void): Promise<UnlistenFn> =>
    tauriListen<Record<string, never>>('ttsd_restarting', () => cb()),

  ttsFatal: (cb: (p: TtsFatalPayload) => void): Promise<UnlistenFn> =>
    tauriListen<TtsFatalPayload>('tts_fatal', (e) => cb(e.payload)),

  trayReadNow: (cb: () => void): Promise<UnlistenFn> =>
    tauriListen<Record<string, never>>('tray_read_now', () => cb()),

  trayReadLater: (cb: () => void): Promise<UnlistenFn> =>
    tauriListen<Record<string, never>>('tray_read_later', () => cb()),

  bundleDownloadStarted: (cb: (p: BundleDownloadStartedPayload) => void): Promise<UnlistenFn> =>
    tauriListen<BundleDownloadStartedPayload>('bundle_download_started', (e) => cb(e.payload)),

  bundleDownloadProgress: (cb: (p: BundleDownloadProgressPayload) => void): Promise<UnlistenFn> =>
    tauriListen<BundleDownloadProgressPayload>('bundle_download_progress', (e) => cb(e.payload)),

  bundleDownloadFinished: (cb: (p: BundleDownloadFinishedPayload) => void): Promise<UnlistenFn> =>
    tauriListen<BundleDownloadFinishedPayload>('bundle_download_finished', (e) => cb(e.payload)),
};
