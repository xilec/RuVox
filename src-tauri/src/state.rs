use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use parking_lot::Mutex;
use tokio::task::AbortHandle;

use crate::dictionary::DictionaryStore;
use crate::pipeline::TTSPipeline;
use crate::player::{PlayerBackend, PreviewAudioBackend};
use crate::storage::schema::EntryId;
use crate::storage::service::StorageService;
use crate::tray::TrayCmd;
use crate::tts::progress::ProgressSink;
use crate::tts::supervisor::Emitter;
use crate::tts::{EngineSwitcher, TtsEngine};

/// Application-wide state held in `tauri::State<AppState>`.
///
/// Runtime-agnostic by design (no `AppHandle` / `Player<R>` generics), so the
/// same state can be registered with `app.manage()` both in the production
/// `Wry` app and in the `MockRuntime` test harness.
pub struct AppState {
    pub storage: Arc<StorageService>,
    /// TTS engine — actually an [`EngineSwitcher`], exposed as a trait object
    /// so the synthesis pipeline stays engine-agnostic. Use `engine_switcher`
    /// when the caller needs to swap the underlying engine.
    pub tts: Arc<dyn TtsEngine>,
    /// Typed handle to the same switcher held in `tts`. Used by
    /// `update_config` to apply engine / voice changes at runtime.
    pub engine_switcher: Arc<EngineSwitcher>,
    /// Resolved on-disk location of the optional `ttsd/` Python package.
    /// Consumed by `get_available_engines` to probe Silero's environment
    /// without re-discovering the path on every call.
    pub ttsd_dir: PathBuf,
    /// Directory holding the Silero Native model bundle (`manifest.json` +
    /// ONNX/dict files). Consumed by `get_available_engines` (availability
    /// probe) and `download_silero_native_bundle`.
    pub silero_native_bundle_dir: PathBuf,
    /// Directory holding the TeraTTSv2 model bundle. Consumed by
    /// `get_available_engines` and `download_teratts_bundle`.
    pub teratts_bundle_dir: PathBuf,
    /// Directory holding the GigaEdge model bundle. Consumed by
    /// `get_available_engines` and `download_gigaedge_bundle`.
    pub gigaedge_bundle_dir: PathBuf,
    /// Serializes model-bundle downloads: both download commands write into
    /// their own directory, but two concurrent runs would interleave progress
    /// events and can race the shared `.partial` files. A second command
    /// returns `bundle.download_in_progress` instead of starting.
    pub bundle_download_lock: tokio::sync::Mutex<()>,
    /// Serializes an engine switch with the config write that records it: two
    /// concurrent engine changes must not leave `config.json` naming an engine
    /// the switcher is not running (issue #365). Patches that do not name an
    /// engine never switch and do not take it.
    pub engine_switch_lock: tokio::sync::Mutex<()>,

    /// Frontend emitter shared with the engine layer. Held here so the
    /// download path can reuse it without rebuilding the closure.
    pub emitter: Emitter,
    /// Audio player behind an object-safe trait so tests can substitute a
    /// fake (no mpv subprocess / window). Production holds `Player<Wry>`.
    pub player: Arc<dyn PlayerBackend>,
    /// Cloneable handle to the system media controls task (headset keys).
    pub media_controls: crate::media_controls::MediaControls,
    pub pipeline: Arc<Mutex<TTSPipeline>>,
    /// Owns the user dictionary file (config root). Commands layer reads it
    /// for save/import/export; the loaded dictionary itself lives in
    /// `pipeline` (single home for the active map).
    pub dictionary_store: Arc<DictionaryStore>,
    /// Sender for tray menu commands (read_now / read_later).
    /// `None` before the background loop is started in `setup()`.
    pub tray_cmd_tx: Option<tokio::sync::mpsc::Sender<TrayCmd>>,
    /// Set to `true` when the user picks "Выход" in the tray menu.  Lets the
    /// runtime distinguish a real quit from a window-close that should keep
    /// the app running in the tray.
    pub user_quit: Arc<AtomicBool>,
    /// Abort handles of the spawned synthesis tasks, keyed by entry.
    /// Populated by `spawn_synthesis` and removed when the task finishes
    /// (any outcome) or when `cancel_synthesis` aborts it.
    pub synthesis_tasks: Arc<Mutex<HashMap<EntryId, AbortHandle>>>,
    /// Progress sinks of the runs currently in flight, keyed by entry.
    /// `cancel_synthesis` closes one so a blocking encode thread that outlives
    /// its aborted task stops emitting `synthesis_progress`; the task's reaper
    /// closes and removes its own sink on every other outcome.
    pub progress_sinks: Arc<Mutex<HashMap<EntryId, ProgressSink>>>,
    /// Entries currently inside the `tts.synthesize()` await. Lets
    /// `cancel_synthesis` decide whether the ttsd subprocess must be killed
    /// (only entries that reached the TTS stage keep ttsd busy).
    pub synthesize_entered: Arc<Mutex<HashSet<EntryId>>>,
    /// Directory for the ephemeral WAV files of pronunciation previews.
    /// Resolved once from the app cache dir at startup (a `TempDir` in
    /// tests), so the preview command never guesses a platform path and the
    /// files never land next to user data.
    pub preview_dir: PathBuf,
    /// Plays the editor's preview WAVs in a dedicated mpv instance, off the
    /// narration player and off the webview's media stack (issue #349).
    pub preview_audio: Arc<dyn PreviewAudioBackend>,
    /// Serializes the engine between a pronunciation preview and the queue's
    /// synthesis stage, and previews among themselves. Both sides hold it
    /// around their engine call; a preview that finds it taken answers
    /// `preview.engine_busy` instead of waiting, so it never queues behind a
    /// narration that can run for minutes. Shared with `SynthesisDeps` so the
    /// tray path uses the same lock.
    pub preview_lock: Arc<tokio::sync::Mutex<()>>,
}
