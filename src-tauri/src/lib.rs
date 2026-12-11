pub mod audio;
pub mod commands;
pub mod dictionary;
pub mod import;
pub mod paths;
pub mod pipeline;
pub mod player;
pub mod state;
pub mod storage;
pub mod tray;
pub mod tts;

#[cfg(test)]
mod test_support;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime};
use tauri_plugin_mpv::MpvExt;

use commands::*;
use dictionary::DictionaryStore;
use pipeline::TTSPipeline;
use player::{Player, PlayerBackend};
use state::AppState;
use storage::service::StorageService;
use tray::TrayCmd;
use tts::TtsEngine;

type SetupError = Box<dyn std::error::Error>;

/// Kill orphan mpv processes left over from a previous crash of this binary.
///
/// tauri-plugin-mpv creates a UNIX socket at
/// `/tmp/tauri_plugin_mpv_socket_<parent_pid>_<window_label>`.  If the
/// parent_pid no longer exists, the corresponding mpv is an orphan that
/// survived a crash/SIGKILL.  Find those mpv PIDs via `/proc/<pid>/cmdline`
/// search and send SIGTERM.
///
/// Unix-only: on Windows the plugin uses named pipes instead of /tmp
/// sockets and there is no /proc — the code would not even compile
/// (`libc::kill`).  A crashed mpv child there exits with its parent or
/// lingers harmlessly until reboot; a named-pipe reaper is a non-goal.
#[cfg(unix)]
fn reap_orphan_mpv() {
    let Ok(entries) = std::fs::read_dir("/tmp") else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if !s.starts_with("tauri_plugin_mpv_socket_") {
            continue;
        }
        let parts: Vec<&str> = s.split('_').collect();
        let Some(parent_pid_str) = parts.get(4) else {
            continue;
        };
        let Ok(parent_pid) = parent_pid_str.parse::<u32>() else {
            continue;
        };
        if std::path::Path::new(&format!("/proc/{parent_pid}")).exists() {
            continue;
        }
        // Parent dead → find mpv with this IPC socket arg and kill it.
        if let Ok(procs) = std::fs::read_dir("/proc") {
            for p in procs.flatten() {
                let Ok(pid) = p.file_name().to_string_lossy().parse::<u32>() else {
                    continue;
                };
                let Ok(cmdline) = std::fs::read_to_string(format!("/proc/{pid}/cmdline")) else {
                    continue;
                };
                if cmdline.contains(&format!("tauri_plugin_mpv_socket_{parent_pid}_")) {
                    tracing::warn!("reaping orphan mpv pid={pid} (parent {parent_pid} dead)");
                    unsafe {
                        libc::kill(pid as i32, libc::SIGTERM);
                    }
                }
            }
        }
        let _ = std::fs::remove_file(entry.path());
    }
}

/// Inject the bundled 128×128 PNG as the WebView window icon.
///
/// `WindowConfig` in `tauri.conf.json` has no `icon` field, and bundle-level
/// icons only get wired up by `cargo tauri build`. For dev (and as hardening
/// for release), set the window icon explicitly so X11 / app switchers / task
/// bars pick it up. Linux GTK CSD title bars typically don't render this
/// icon inside the title bar itself — that is a GNOME/KDE chrome decision,
/// not a Tauri limitation.
fn install_window_icon<R: Runtime>(app: &AppHandle<R>) -> Result<(), SetupError> {
    if let Some(window) = app.get_webview_window("main") {
        let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/128x128.png"))?;
        let _ = window.set_icon(icon);
    }
    Ok(())
}

/// One-shot WAV→Opus migration followed by a startup cache cleanup, then a
/// sweep of stale pronunciation previews, all running on Tauri's async
/// runtime so app startup is not delayed.
///
/// Order matters: migration finishes before the orphan sweep walks the audio
/// directory, so freshly-renamed `.opus` files are already linked to their
/// entries by the time the sweep runs.
///
/// The preview sweep is the backstop for the RAII guard in
/// `preview_pronunciation`: a crash or a killed process skips the guard and
/// leaves its WAV behind, so anything older than
/// [`commands::PREVIEW_STALE_AFTER`] is removed here.
fn spawn_audio_migration_and_cleanup(
    storage: Arc<StorageService>,
    preview_dir: std::path::PathBuf,
) {
    tauri::async_runtime::spawn(async move {
        let storage_for_cleanup = Arc::clone(&storage);
        let stats = tokio::task::spawn_blocking(move || storage.migrate_wav_audio_to_opus()).await;
        match stats {
            Ok(s) if s.considered == 0 => {
                tracing::debug!("audio migration: nothing to do");
            }
            Ok(s) => {
                tracing::info!(
                    "audio migration: considered={}, migrated={}, skipped_missing={}, failed={}",
                    s.considered,
                    s.migrated,
                    s.skipped_missing,
                    s.failed
                );
            }
            Err(e) => {
                tracing::error!("audio migration task panicked: {e}");
            }
        }

        let cleanup_result = tokio::task::spawn_blocking(move || {
            let cfg = storage_for_cleanup.load_config().unwrap_or_default();
            let target_bytes = (cfg.max_cache_size_mb as u64) * 1024 * 1024;
            storage_for_cleanup
                .run_startup_cleanup(target_bytes)
                .map_err(|e| e.to_string())
        })
        .await;
        match cleanup_result {
            Ok(Ok(s)) => {
                tracing::info!(
                    "startup cleanup: orphans={}, evicted_files={}, freed={} bytes",
                    s.sweep.deleted_files,
                    s.evict.deleted_files,
                    s.sweep.freed_bytes + s.evict.freed_bytes,
                );
            }
            Ok(Err(e)) => {
                tracing::warn!("startup cleanup failed: {e}");
            }
            Err(e) => {
                tracing::error!("startup cleanup task panicked: {e}");
            }
        }

        let sweep_dir = preview_dir.join("preview");
        let sweep_result = tokio::task::spawn_blocking(move || {
            let stale_before = std::time::SystemTime::now()
                .checked_sub(commands::PREVIEW_STALE_AFTER)
                .unwrap_or(std::time::UNIX_EPOCH);
            commands::sweep_stale_previews(&sweep_dir, stale_before)
        })
        .await;
        match sweep_result {
            Ok(Ok(0)) => {}
            Ok(Ok(removed)) => tracing::info!("preview sweep: removed {removed} stale file(s)"),
            Ok(Err(e)) => tracing::warn!("preview sweep failed: {e}"),
            Err(e) => tracing::error!("preview sweep task panicked: {e}"),
        }
    });
}

/// Resolve the on-disk `ttsd/` directory used by Silero.
///
/// In production the bundle ships ttsd next to the binary (resource_dir/ttsd).
/// In `cargo tauri dev` cwd is `src-tauri/`, so the project ttsd lives at
/// `../ttsd`; fall back to `./ttsd` for ad-hoc runs from the repo root.
/// The path is consumed by [`tts::EngineSwitcher::apply_config`] only when
/// the user actually picks Silero — the directory is not required to exist
/// at startup.
fn resolve_ttsd_dir<R: Runtime>(app: &AppHandle<R>) -> std::path::PathBuf {
    let res_dir = app
        .path()
        .resource_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .join("ttsd");
    if res_dir.exists() {
        res_dir
    } else if std::path::Path::new("../ttsd/pyproject.toml").exists() {
        std::path::PathBuf::from("../ttsd")
    } else {
        std::path::PathBuf::from("ttsd")
    }
}

/// Build the TTS engine layer for the running app.
///
/// Returns the [`tts::EngineSwitcher`] (which owns the active engine) and
/// the resolved `ttsd/` directory so the rest of the app can re-probe
/// availability later via `get_available_engines`.
///
/// The initial engine is chosen from the persisted config and the Silero
/// availability probe (Phase 3 of #42):
/// - `engine = "piper"` → in-process [`tts::PiperEngine`].
/// - `engine = "silero"` *and* probe says Silero is available →
///   [`tts::TtsSupervisor`] over `uv run python -m ttsd`. Spawn failure
///   (race between probe and spawn) silently falls back to Piper.
/// - `engine = "silero"` but probe says unavailable → silent migration to
///   Piper; the user's `engine` value on disk is left untouched so they
///   can roll back by installing the Silero stack.
/// - `engine = "silero_native"` *and* the model bundle is on disk →
///   in-process [`tts::SileroNativeEngine`]. A missing bundle falls back
///   to Piper the same way; the config value is preserved.
/// - `engine = "teratts"` (default) *and* its model bundle is on disk →
///   in-process [`tts::TeraTtsEngine`]. A missing bundle falls back to Piper
///   the same way; the config value is preserved.
/// - `engine = "gigaedge"` *and* its model bundle is on disk → in-process
///   [`tts::GigaEdgeEngine`]. A missing bundle falls back to Piper the same
///   way; the config value is preserved.
///
/// Voice models live at `<voices_root>/piper/<voice>/…` — see
/// `tts::piper::catalog`. The Silero Native model bundle lives next to
/// them at `<voices_root>/silero-native/`, `<voices_root>/teratts/` and
/// `<voices_root>/gigaedge/`, and are fetched on demand via
/// `download_silero_native_bundle`, `download_teratts_bundle` and
/// `download_gigaedge_bundle`. The voices root itself is resolved per-OS by
/// [`crate::paths::voices_root`].
/// Returns the active engine layer plus the runtime paths and emitter the
/// rest of the app needs (Phase 4 download command, Phase 3 probe).
type EngineWiring = (
    Arc<tts::EngineSwitcher>,
    std::path::PathBuf, // ttsd_dir
    std::path::PathBuf, // piper_voices_dir
    std::path::PathBuf, // silero_native_bundle_dir
    std::path::PathBuf, // teratts_bundle_dir
    std::path::PathBuf, // gigaedge_bundle_dir
    tts::supervisor::Emitter,
);

fn build_engine<R: Runtime>(
    app: &AppHandle<R>,
    storage: &StorageService,
) -> Result<EngineWiring, SetupError> {
    let data_dir = crate::paths::voices_root().ok_or("no per-user data dir for voices")?;
    let voices_dir = data_dir.join("piper");
    let silero_native_bundle_dir = data_dir.join("silero-native");
    let teratts_bundle_dir = data_dir.join("teratts");
    let gigaedge_bundle_dir = data_dir.join("gigaedge");

    let app_handle_for_emitter = app.clone();
    let emitter: tts::supervisor::Emitter = Arc::new(move |event_name, payload| {
        let _ = app_handle_for_emitter.emit(event_name, payload);
    });

    let config = storage.load_config().unwrap_or_default();
    let ttsd_dir = resolve_ttsd_dir(app);

    let want_silero = config.engine == "silero";
    // Targeted probe: the full availability::probe would also stat the
    // silero-native bundle, whose result is not used on this path.
    let silero_available = want_silero && tts::availability::probe_silero(&ttsd_dir).available;
    // Stat-only gate (manifest parses, every listed file present with the
    // recorded size) — the engine's warmup runs the full sha256 verification
    // before opening ONNX sessions.
    let want_silero_native = config.engine == "silero_native"
        && tts::availability::probe_silero_native(&silero_native_bundle_dir).available;
    let want_teratts = config.engine == "teratts"
        && tts::availability::probe_teratts(&teratts_bundle_dir).available;
    let want_gigaedge = config.engine == "gigaedge"
        && tts::availability::probe_gigaedge(&gigaedge_bundle_dir).available;

    let (initial_engine, initial_kind, initial_voice) = if want_teratts {
        let engine: Arc<dyn tts::TtsEngine> = Arc::new(tts::TeraTtsEngine::new(
            teratts_bundle_dir.clone(),
            Arc::clone(&emitter),
        ));
        (engine, tts::EngineKind::TeraTts, None)
    } else if want_gigaedge {
        let engine: Arc<dyn tts::TtsEngine> = Arc::new(tts::GigaEdgeEngine::new(
            gigaedge_bundle_dir.clone(),
            Arc::clone(&emitter),
        ));
        (engine, tts::EngineKind::GigaEdge, None)
    } else if want_silero_native {
        let engine: Arc<dyn tts::TtsEngine> = Arc::new(tts::SileroNativeEngine::new(
            silero_native_bundle_dir.clone(),
            Arc::clone(&emitter),
        ));
        (engine, tts::EngineKind::SileroNative, None)
    } else if silero_available {
        match try_build_silero(&ttsd_dir, Arc::clone(&emitter)) {
            Ok(sup) => {
                let engine: Arc<dyn tts::TtsEngine> = sup;
                (engine, tts::EngineKind::Silero, None)
            }
            Err(e) => {
                tracing::warn!("Silero probe passed but spawn failed ({e}); falling back to Piper");
                build_piper_initial(&voices_dir, &config.piper_voice, &emitter)
            }
        }
    } else {
        if want_silero {
            tracing::info!("Silero requested in config but unavailable; serving Piper this run");
        }
        if config.engine == "silero_native" {
            tracing::info!(
                "Silero Native requested in config but the bundle is missing or incomplete; serving Piper this run"
            );
        }
        if config.engine == "teratts" {
            tracing::info!(
                "TeraTTS requested in config but the bundle is missing or incomplete; serving Piper this run"
            );
        }
        if config.engine == "gigaedge" {
            tracing::info!(
                "GigaEdge requested in config but the bundle is missing or incomplete; serving Piper this run"
            );
        }
        build_piper_initial(&voices_dir, &config.piper_voice, &emitter)
    };

    let switcher = Arc::new(tts::EngineSwitcher::new(
        initial_engine,
        initial_kind,
        initial_voice,
        tts::EngineDirs {
            piper_voices: voices_dir.clone(),
            ttsd: ttsd_dir.clone(),
            silero_native_bundle: silero_native_bundle_dir.clone(),
            teratts_bundle: teratts_bundle_dir.clone(),
            gigaedge_bundle: gigaedge_bundle_dir.clone(),
        },
        Arc::clone(&emitter),
    ));
    Ok((
        switcher,
        ttsd_dir,
        voices_dir,
        silero_native_bundle_dir,
        teratts_bundle_dir,
        gigaedge_bundle_dir,
        emitter,
    ))
}

fn build_piper_initial(
    voices_dir: &std::path::Path,
    voice: &str,
    emitter: &tts::supervisor::Emitter,
) -> (Arc<dyn tts::TtsEngine>, tts::EngineKind, Option<String>) {
    let engine: Arc<dyn tts::TtsEngine> = Arc::new(tts::PiperEngine::new(
        voices_dir.to_path_buf(),
        voice.to_string(),
        Arc::clone(emitter),
    ));
    (engine, tts::EngineKind::Piper, Some(voice.to_string()))
}

fn try_build_silero(
    ttsd_dir: &std::path::Path,
    emitter: tts::supervisor::Emitter,
) -> Result<Arc<tts::TtsSupervisor>, tts::TtsError> {
    let ttsd_dir = ttsd_dir.to_path_buf();
    let factory: tts::supervisor::CommandFactory = Arc::new(move || {
        let mut cmd = tokio::process::Command::new("uv");
        cmd.args(["run", "python", "-m", "ttsd"])
            .current_dir(&ttsd_dir);
        cmd
    });
    // tokio::process::Command::spawn requires an active tokio runtime
    // context; the Tauri setup hook runs synchronously, so enter the
    // runtime explicitly via block_on (the inner spawn returns instantly).
    let supervisor =
        tauri::async_runtime::block_on(async move { tts::TtsSupervisor::spawn(factory, emitter) })?;
    Ok(Arc::new(supervisor))
}

/// Spawn the tray-command handler loop and return the channel sender.
///
/// The tray emits commands for "read clipboard now" / "queue clipboard"; this
/// loop reads the system clipboard on a blocking thread, creates a history
/// entry, and kicks off background synthesis.
#[allow(clippy::too_many_arguments)]
fn spawn_tray_handler<R: Runtime + 'static>(
    storage: Arc<StorageService>,
    tts: Arc<dyn tts::TtsEngine>,
    piper_voices_dir: std::path::PathBuf,
    emitter: tts::supervisor::Emitter,
    player: Arc<dyn PlayerBackend>,
    pipeline: Arc<Mutex<TTSPipeline>>,
    synthesis_tasks: Arc<Mutex<HashMap<storage::schema::EntryId, tokio::task::AbortHandle>>>,
    progress_sinks: Arc<Mutex<HashMap<storage::schema::EntryId, tts::progress::ProgressSink>>>,
    synthesize_entered: Arc<Mutex<HashSet<storage::schema::EntryId>>>,
    preview_lock: Arc<tokio::sync::Mutex<()>>,
    app: AppHandle<R>,
) -> tokio::sync::mpsc::Sender<TrayCmd> {
    let (tray_tx, mut tray_rx) = tokio::sync::mpsc::channel::<TrayCmd>(16);

    tauri::async_runtime::spawn(async move {
        let deps = SynthesisDeps {
            app: app.clone(),
            storage: Arc::clone(&storage),
            tts: Arc::clone(&tts),
            piper_voices_dir,
            emitter,
            player,
            pipeline,
            synthesis_tasks,
            progress_sinks,
            synthesize_entered,
            preview_lock,
        };
        while let Some(cmd) = tray_rx.recv().await {
            // Read clipboard on a blocking thread (required on Linux).
            let text_result = tokio::task::spawn_blocking(|| {
                let mut board = arboard::Clipboard::new()?;
                board.get_text()
            })
            .await;

            let text = match text_result {
                Ok(Ok(t)) if !t.trim().is_empty() => t,
                Ok(Ok(_)) => {
                    tracing::warn!("tray: clipboard is empty");
                    continue;
                }
                Ok(Err(e)) => {
                    tracing::error!("tray: clipboard read failed: {e}");
                    continue;
                }
                Err(e) => {
                    tracing::error!("tray: clipboard task panicked: {e}");
                    continue;
                }
            };

            let entry = match storage.add_entry(text) {
                Ok(e) => e,
                Err(e) => {
                    tracing::error!("tray: failed to add entry: {e}");
                    continue;
                }
            };

            let entry_id = entry.id;
            let _ = app.emit("entry_updated", json!({ "entry": entry }));

            spawn_synthesis(deps.clone(), entry_id, cmd.play_when_ready);
        }
    });

    tray_tx
}

/// The single registration point for all Tauri commands.
///
/// Extracted from `run()` so the test harness (`test_support`) registers the
/// identical command set on its `MockRuntime` app — no drift between the
/// production handler list and what tests exercise.
pub(crate) fn invoke_handler<R: Runtime>()
-> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        add_clipboard_entry,
        add_text_entry,
        preview_normalize,
        save_preview_source,
        preview_pronunciation,
        preview_play,
        preview_stop,
        get_entries,
        get_entry,
        delete_entry,
        delete_audio,
        regenerate_entry,
        set_entry_display_mode,
        set_entry_title,
        set_entry_note,
        cancel_synthesis,
        play_entry,
        pause_playback,
        resume_playback,
        stop_playback,
        shutdown_player_for_update,
        updater_supported,
        seek_to,
        set_speed,
        set_volume,
        get_config,
        update_config,
        get_dictionaries,
        save_dictionary,
        import_dictionary,
        export_dictionary,
        pick_dictionary_import_path,
        pick_dictionary_export_path,
        get_available_engines,
        get_teratts_voices,
        get_gigaedge_voices,
        get_model_status,
        install_model_asset,
        delete_model_asset,
        skip_model_update,
        get_accent_status,
        install_accent_component,
        delete_accent_component,
        download_piper_voice,
        download_silero_native_bundle,
        download_teratts_bundle,
        download_gigaedge_bundle,
        get_timestamps,
        clear_cache,
        get_cache_stats,
        get_cache_dir,
        get_log_dir,
        fetch_image_bytes,
        read_local_image,
        pick_import_file,
        read_text_file,
        fetch_url_text,
        pick_export_audio_path,
        export_audio,
    ]
}

/// Platform-specific startup environment. Windows: point piper-rs at the
/// bundled `espeak-ng-data/` directory (espeak-rs expects
/// `PIPER_ESPEAKNG_DATA_DIRECTORY` to name the directory *containing*
/// `espeak-ng-data`). MUST be called at the top of `main`, before Tokio or
/// Tauri spawn any threads — `std::env::set_var` is `unsafe` in edition
/// 2024 because it races with concurrent environment readers.
///
/// Linux gets the variable from the nix wrapper instead (flake.nix
/// preFixup); dev runs on Windows without the bundled dir fall back to
/// Piper's built-in search (degraded Russian stress, still functional).
#[cfg(windows)]
pub fn init_platform_env() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(exe_dir) = exe.parent() else { return };
    if exe_dir.join("espeak-ng-data").exists() {
        // SAFETY: called from main before any threads exist.
        unsafe { std::env::set_var("PIPER_ESPEAKNG_DATA_DIRECTORY", exe_dir) };
    }
}

/// Linux and other non-Windows platforms: packaged artifacts (.deb,
/// .AppImage) install the vendored espeak-ng-data under Tauri's Linux
/// resource layout (`<exe_dir>/../lib/<product>/espeak-ng-data`); point
/// Piper at it. The nix wrapper sets `PIPER_ESPEAKNG_DATA_DIRECTORY`
/// itself (system espeak) — an existing variable always wins, so dev runs
/// and Nix builds are unaffected.
#[cfg(not(windows))]
pub fn init_platform_env() {
    if std::env::var_os("PIPER_ESPEAKNG_DATA_DIRECTORY").is_none()
        && let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
        && let Some(data) = find_bundled_espeak_data(exe_dir)
    {
        // SAFETY: called from main before any threads exist.
        unsafe { std::env::set_var("PIPER_ESPEAKNG_DATA_DIRECTORY", data) };
    }
    // `ort` with `load-dynamic` dlopens libonnxruntime; without an explicit
    // path it relies on the OS loader search, which does NOT include the
    // install dir on Linux (unlike Windows, where the exe dir is searched).
    // Point it at the bundled copy — an existing variable always wins, so
    // the nix wrapper (system onnxruntime) is unaffected. The size guard
    // skips the committed placeholder so a placeholder build degrades to
    // Piper instead of failing the dlopen.
    if std::env::var_os("ORT_DYLIB_PATH").is_none()
        && let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
        && let Some(dylib) = find_bundled_onnxruntime(exe_dir)
    {
        // SAFETY: called from main before any threads exist.
        unsafe { std::env::set_var("ORT_DYLIB_PATH", dylib) };
    }
}

/// Search the install layouts a bundled Linux build can have for `rel` (a
/// resource path relative to the resource root): flat/portable
/// (`<exe_dir>/<rel>`) and the shared `/usr/bin` + `/usr/lib/<product>`
/// layout of both `.deb` and `.AppImage`. Our own product dir is tried
/// before the wildcard over sibling products, so another app's files can
/// never shadow ours. Returns the first candidate satisfying `pred`.
#[cfg(not(windows))]
fn find_bundled(
    exe_dir: &std::path::Path,
    rel: &str,
    pred: impl Fn(&std::path::Path) -> bool,
) -> Option<std::path::PathBuf> {
    let parent = exe_dir.parent()?;
    let mut candidates = vec![exe_dir.join(rel), parent.join(rel)];
    let lib = parent.join("lib");
    if let Ok(entries) = std::fs::read_dir(&lib) {
        let mut bundled: Vec<_> = entries.flatten().map(|e| e.path().join(rel)).collect();
        bundled.sort();
        if let Some(pos) = bundled
            .iter()
            .position(|p| p.ends_with(std::path::Path::new("RuVox").join(rel)))
        {
            let ours = bundled.remove(pos);
            candidates.push(ours);
        }
        candidates.append(&mut bundled);
    }
    candidates.into_iter().find(|c| pred(c))
}

/// A real payload, not the committed compile-time placeholder (a zero-byte
/// or README-only stand-in must lose to the PATH/dev fallback).
#[cfg(not(windows))]
fn is_nonempty_file(path: &std::path::Path) -> bool {
    path.is_file()
        && std::fs::metadata(path)
            .map(|m| m.len() > 0)
            .unwrap_or(false)
}

/// Flat/portable + shared install-layout search for `espeak-ng-data`.
/// Returns `None` when nothing is bundled — piper-rs then uses its built-in
/// search (degraded Russian stress, still functional), matching
/// pre-packaging behavior.
#[cfg(not(windows))]
fn find_bundled_espeak_data(exe_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    find_bundled(exe_dir, "espeak-ng-data", |p| p.is_dir())
}

/// Same install-layout search, but for the bundled `libonnxruntime.so`
/// file. Returns `None` (→ keep the default loader search / Piper fallback)
/// when only the committed placeholder is present, so a placeholder build
/// never points `ort` at a broken dylib.
#[cfg(not(windows))]
fn find_bundled_onnxruntime(exe_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    find_bundled(exe_dir, "libonnxruntime.so", is_nonempty_file)
}

/// Same install-layout search, but for the bundled `mpv` player the
/// AppImage ships as the `mpv/` resource (the player binary plus its
/// non-core library closure, RPATH'd to `$ORIGIN` — see
/// `scripts/fetch-linux-mpv.sh`). Returns `None` when nothing (or only the
/// committed placeholder) is present, so dev runs, Nix builds and `.deb`
/// installs keep resolving `mpv` from PATH.
#[cfg(not(windows))]
pub(crate) fn find_bundled_mpv(exe_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    find_bundled(exe_dir, "mpv/mpv", is_nonempty_file)
}

#[cfg(all(test, not(windows)))]
mod espeak_lookup_tests {
    use super::find_bundled_espeak_data;
    use std::fs;
    use tempfile::TempDir;

    fn touch_data(dir: &std::path::Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("ru_dict"), b"").unwrap();
    }

    #[test]
    fn finds_flat_portable_layout() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("app").join("bin");
        fs::create_dir_all(&bin).unwrap();
        let data = tmp.path().join("app").join("espeak-ng-data");
        touch_data(&data);

        assert_eq!(find_bundled_espeak_data(&bin), Some(data));
    }

    #[test]
    fn finds_deb_and_appimage_layout() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        let data = tmp
            .path()
            .join("usr")
            .join("lib")
            .join("RuVox")
            .join("espeak-ng-data");
        fs::create_dir_all(&bin).unwrap();
        touch_data(&data);

        assert_eq!(find_bundled_espeak_data(&bin), Some(data));
    }

    #[test]
    fn none_when_not_bundled() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        fs::create_dir_all(&bin).unwrap();

        assert_eq!(find_bundled_espeak_data(&bin), None);
    }

    #[test]
    fn ignores_incomplete_bundles() {
        // A lib/ product dir without the data dir must not shadow a later
        // candidate; with no other candidates the result is None.
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        fs::create_dir_all(tmp.path().join("usr").join("lib").join("Other")).unwrap();
        fs::create_dir_all(&bin).unwrap();

        assert_eq!(find_bundled_espeak_data(&bin), None);
    }

    #[test]
    fn prefers_own_product_dir_over_siblings() {
        // Another product's espeak-ng-data must never shadow ours.
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        let other = tmp
            .path()
            .join("usr")
            .join("lib")
            .join("ZProduct")
            .join("espeak-ng-data");
        let ours = tmp
            .path()
            .join("usr")
            .join("lib")
            .join("RuVox")
            .join("espeak-ng-data");
        fs::create_dir_all(&bin).unwrap();
        touch_data(&other);
        touch_data(&ours);

        assert_eq!(find_bundled_espeak_data(&bin), Some(ours));
    }
}

#[cfg(all(test, not(windows)))]
mod onnxruntime_lookup_tests {
    use super::find_bundled_onnxruntime;
    use std::fs;
    use tempfile::TempDir;

    fn write_dylib(dir: &std::path::Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("libonnxruntime.so"), b"ELF payload").unwrap();
    }

    #[test]
    fn finds_flat_portable_layout() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("app").join("bin");
        let dylib = tmp.path().join("app").join("libonnxruntime.so");
        fs::create_dir_all(&bin).unwrap();
        write_dylib(dylib.parent().unwrap());

        assert_eq!(find_bundled_onnxruntime(&bin), Some(dylib));
    }

    #[test]
    fn finds_deb_and_appimage_layout() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        let dylib = tmp
            .path()
            .join("usr")
            .join("lib")
            .join("RuVox")
            .join("libonnxruntime.so");
        fs::create_dir_all(&bin).unwrap();
        write_dylib(dylib.parent().unwrap());

        assert_eq!(find_bundled_onnxruntime(&bin), Some(dylib));
    }

    #[test]
    fn none_when_not_bundled() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        fs::create_dir_all(&bin).unwrap();

        assert_eq!(find_bundled_onnxruntime(&bin), None);
    }

    #[test]
    fn ignores_placeholder_file() {
        // The committed 0-byte placeholder must not be picked up: ort would
        // fail the dlopen instead of falling back to Piper.
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("libonnxruntime.so"), b"").unwrap();

        assert_eq!(find_bundled_onnxruntime(&bin), None);
    }

    #[test]
    fn prefers_own_product_dir_over_siblings() {
        // Another product's libonnxruntime must never shadow ours: the
        // pinned ort-sys bindings target a specific ONNX Runtime ABI.
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        let other = tmp.path().join("usr").join("lib").join("ZProduct");
        let ours = tmp.path().join("usr").join("lib").join("RuVox");
        fs::create_dir_all(&bin).unwrap();
        write_dylib(&other);
        write_dylib(&ours);

        assert_eq!(
            find_bundled_onnxruntime(&bin),
            Some(ours.join("libonnxruntime.so"))
        );
    }
}

#[cfg(all(test, not(windows)))]
mod mpv_lookup_tests {
    use super::find_bundled_mpv;
    use std::fs;
    use tempfile::TempDir;

    fn write_player(dir: &std::path::Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("mpv"), b"ELF payload").unwrap();
    }

    #[test]
    fn finds_flat_portable_layout() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("app").join("bin");
        let player = tmp.path().join("app").join("mpv").join("mpv");
        fs::create_dir_all(&bin).unwrap();
        write_player(player.parent().unwrap());

        assert_eq!(find_bundled_mpv(&bin), Some(player));
    }

    #[test]
    fn finds_deb_and_appimage_layout() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        let player = tmp
            .path()
            .join("usr")
            .join("lib")
            .join("RuVox")
            .join("mpv")
            .join("mpv");
        fs::create_dir_all(&bin).unwrap();
        write_player(player.parent().unwrap());

        assert_eq!(find_bundled_mpv(&bin), Some(player));
    }

    #[test]
    fn none_when_not_bundled() {
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        fs::create_dir_all(&bin).unwrap();

        assert_eq!(find_bundled_mpv(&bin), None);
    }

    #[test]
    fn ignores_placeholder_file() {
        // The committed placeholder tree must not win over the PATH lookup:
        // spawning a 0-byte "player" would just fail the init.
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(bin.join("mpv")).unwrap();
        fs::write(bin.join("mpv").join("mpv"), b"").unwrap();

        assert_eq!(find_bundled_mpv(&bin), None);
    }

    #[test]
    fn prefers_own_product_dir_over_siblings() {
        // Another product's mpv must never shadow ours. The player lives at
        // <product>/mpv/mpv, so the helper gets the mpv/ subdirectory.
        let tmp = TempDir::new().unwrap();
        let bin = tmp.path().join("usr").join("bin");
        let other = tmp.path().join("usr").join("lib").join("ZProduct");
        let ours = tmp.path().join("usr").join("lib").join("RuVox");
        fs::create_dir_all(&bin).unwrap();
        write_player(&other.join("mpv"));
        write_player(&ours.join("mpv"));

        assert_eq!(find_bundled_mpv(&bin), Some(ours.join("mpv").join("mpv")));
    }
}

/// Diagnostic logging: LogDir always, Stdout in debug builds (#202).
/// `RUST_LOG` overrides the level (level names only, default `info`).
fn logging_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

    let level = std::env::var("RUST_LOG")
        .ok()
        .and_then(|v| v.parse::<log::LevelFilter>().ok())
        .unwrap_or(log::LevelFilter::Info);

    let mut targets = vec![Target::new(TargetKind::LogDir { file_name: None })];
    if cfg!(debug_assertions) {
        targets.push(Target::new(TargetKind::Stdout));
    }

    tauri_plugin_log::Builder::new()
        .targets(targets)
        .rotation_strategy(RotationStrategy::KeepSome(4))
        .max_file_size(5 * 1024 * 1024)
        .level(level)
        .build()
}

/// Handle an unrecoverable storage-open failure at startup (#223): log the
/// cause, show a native dialog (the webview does not exist yet, and the
/// release profile's `panic = "abort"` would turn any `.expect()` into a
/// silent process death), then exit cleanly with a non-zero code.
fn show_startup_storage_error(
    err: storage::service::StorageError,
    log_dir: Option<std::path::PathBuf>,
) -> ! {
    tracing::error!("failed to open storage: {err}");
    let log_hint = log_dir
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "журнал недоступен".to_string());
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("RuVox")
        .set_description(format!(
            "Не удалось открыть хранилище данных.\n\
             Данные не пострадали; проверьте права доступа к домашней папке \
             и свободное место на диске.\n\n\
             Подробности — в журнале: {log_hint}"
        ))
        .show();
    std::process::exit(1);
}

/// Whether a user-initiated window close should hide the window into the
/// system tray instead of quitting (see `UIConfig::hide_to_tray_on_close`).
///
/// The config is re-read on every close so toggling the setting in the
/// Settings dialog takes effect without a restart. A missing state or an
/// unreadable config resolves to `false` — quitting is the safe default and
/// matches the factory configuration (the storage layer logs the read
/// failure). The window is hidden only while a tray icon exists: without the
/// icon there would be no way back to the window.
fn should_hide_to_tray<R: Runtime>(app_handle: &AppHandle<R>) -> bool {
    let Some(state) = app_handle.try_state::<AppState>() else {
        return false;
    };
    let configured = state
        .storage
        .load_config()
        .unwrap_or_default()
        .hide_to_tray_on_close;
    hide_into_tray(configured, crate::tray::is_present(app_handle))
}

/// The close decision: hide into the tray only when the setting is on *and* a
/// tray icon exists to restore the window from.
fn hide_into_tray(configured: bool, tray_present: bool) -> bool {
    configured && tray_present
}

pub fn run() {
    #[cfg(unix)]
    reap_orphan_mpv();
    tauri::Builder::default()
        // Registered first so the other plugins' init records are captured.
        .plugin(logging_plugin())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_mpv::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            install_window_icon(app.handle())?;
            // The tray-menu handlers are registered once for the app lifetime:
            // Tauri never prunes menu-event listeners, so per-icon
            // registration would multiply the menu actions.
            tray::register_menu_events(app);

            let player: Arc<dyn PlayerBackend> = Arc::new(Player::new(app.handle().clone())?);
            player::spawn_position_emitter(Arc::clone(&player), app.handle().clone());

            // A storage-open failure is unrecoverable: no webview exists yet
            // to show anything, so surface the cause via log + native dialog
            // and exit instead of panicking (issue #223).
            let storage = Arc::new(match StorageService::new() {
                Ok(service) => service,
                Err(e) => show_startup_storage_error(e, app.path().app_log_dir().ok()),
            });
            // An unreadable config falls back to the factory default (off):
            // no tray icon and close-to-quit, the same behavior the close gate
            // uses for a failed read.
            let config = storage.load_config().unwrap_or_default();
            // The tray is the only way back into a window hidden on close, so
            // it exists exactly while hiding is enabled. Keep the icon out of
            // the notification area when closing quits. A failed creation
            // leaves the app without an icon; the close gate then quits
            // instead of hiding the window.
            if let Err(e) = tray::set_enabled(app.handle(), config.hide_to_tray_on_close) {
                tracing::warn!("tray: failed to create the icon at startup: {e}");
            }
            // Ephemeral pronunciation previews (dictionary editor, issue
            // #349): the app cache dir keeps them out of user data, and the
            // command deletes each file as soon as it is read. Resolved here
            // so the startup sweep below and the managed state share one path.
            let preview_dir = app.path().app_cache_dir().unwrap_or_else(|e| {
                tracing::warn!(
                    "preview: app cache dir unavailable ({e}); falling back to the data dir"
                );
                storage.data_dir().join("preview-cache")
            });
            spawn_audio_migration_and_cleanup(Arc::clone(&storage), preview_dir.clone());
            // Plays preview WAVs outside the webview's media stack (issue
            // #349). The directory is the same `<cache>/preview` the sweep
            // above walks, so a crashed preview leaves at most one file behind.
            let preview_audio: Arc<dyn player::PreviewAudioBackend> = Arc::new(
                player::MpvPreviewAudio::new(app.handle().clone(), preview_dir.join("preview")),
            );

            let (
                engine_switcher,
                ttsd_dir,
                piper_voices_dir,
                silero_native_bundle_dir,
                teratts_bundle_dir,
                gigaedge_bundle_dir,
                emitter,
            ) = build_engine(app.handle(), &storage)?;
            let tts: Arc<dyn tts::TtsEngine> = engine_switcher.clone();
            // Warm up the model in background. The engine owns the
            // model_loading → model_loaded/model_error emit sequence so the
            // initial warmup and post-respawn warmup share one code path.
            {
                let tts_clone = Arc::clone(&tts);
                tauri::async_runtime::spawn(async move {
                    tts_clone.spawn_initial_warmup().await;
                });
            }

            let pipeline = Arc::new(Mutex::new(TTSPipeline::new()));
            // The pipeline's text-shaping settings (code block mode, English
            // reading) follow the config: apply the persisted values right after
            // construction (later changes arrive via `update_config`).
            apply_configured_text_settings(&pipeline, &config);
            // The user dictionary file lives next to config.json; storage
            // opening it proves the config root is resolvable.
            let dictionary_store = Arc::new(DictionaryStore::new(
                paths::dictionary_path().expect("config root resolvable once storage is open"),
            ));
            let dictionary_book = dictionary_store.load_book();
            pipeline
                .lock()
                .set_user_dictionary(dictionary_book.merged_for(engine_switcher.kind()));
            let synthesis_tasks = Arc::new(Mutex::new(HashMap::new()));
            let progress_sinks = Arc::new(Mutex::new(HashMap::new()));
            let synthesize_entered = Arc::new(Mutex::new(HashSet::new()));
            // Serializes the engine between a preview and the queue's
            // synthesis stage; shared with the tray handler and the state.
            let preview_lock = Arc::new(tokio::sync::Mutex::new(()));
            let tray_tx = spawn_tray_handler(
                Arc::clone(&storage),
                Arc::clone(&tts),
                piper_voices_dir.clone(),
                Arc::clone(&emitter),
                Arc::clone(&player),
                Arc::clone(&pipeline),
                Arc::clone(&synthesis_tasks),
                Arc::clone(&progress_sinks),
                Arc::clone(&synthesize_entered),
                Arc::clone(&preview_lock),
                app.handle().clone(),
            );
            app.manage(AppState {
                storage,
                tts,
                engine_switcher,
                ttsd_dir,
                piper_voices_dir,
                silero_native_bundle_dir,
                teratts_bundle_dir,
                gigaedge_bundle_dir,
                bundle_download_lock: tokio::sync::Mutex::new(()),
                emitter,
                player,
                pipeline,
                dictionary_store,
                progress_sinks,
                tray_cmd_tx: Some(tray_tx),
                user_quit: Arc::new(AtomicBool::new(false)),
                synthesis_tasks,
                synthesize_entered,
                preview_dir,
                preview_audio,
                preview_lock,
            });

            // Startup channel check is intentionally fire-and-forget and
            // throttled by the module's 24-hour cache. An offline machine
            // keeps working from the installed bundle and Settings shows the
            // channel error without a toast.
            tauri::async_runtime::spawn(async {
                let _ = tts::model_lifecycle::channels(false).await;
            });

            Ok(())
        })
        .invoke_handler(invoke_handler())
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| match event {
            // Window-close intercept: hide the main window instead of
            // quitting so the app keeps running in the system tray. Gated by
            // the `hide_to_tray_on_close` config (off by default: closing the
            // window quits). Skipped when the tray's "Выход" item set
            // user_quit — then we let the window close so app.exit(0) can
            // finish.
            RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::CloseRequested { api, .. },
                ..
            } if label == player::WINDOW_LABEL => {
                let user_quit = app_handle
                    .try_state::<AppState>()
                    .map(|s| s.user_quit.load(Ordering::SeqCst))
                    .unwrap_or(false);
                if !user_quit && should_hide_to_tray(app_handle) {
                    api.prevent_close();
                    if let Some(w) = app_handle.get_webview_window(&label) {
                        let _ = w.set_skip_taskbar(true);
                        let _ = w.hide();
                    }
                }
            }
            // ExitRequested fires when Tauri thinks the last window is gone
            // (e.g. user used a window-manager close that we didn't catch
            // via WindowEvent). Block the implicit exit so the app keeps
            // running in the tray; allow it through when the tray's "Выход"
            // set user_quit or when hiding to the tray is disabled (the
            // window close that emptied the last window should quit the
            // app).
            RunEvent::ExitRequested { api, .. } => {
                let user_quit = app_handle
                    .try_state::<AppState>()
                    .map(|s| s.user_quit.load(Ordering::SeqCst))
                    .unwrap_or(false);
                if !user_quit && should_hide_to_tray(app_handle) {
                    api.prevent_exit();
                }
            }
            RunEvent::Exit => {
                // Mark Player as destroyed *before* calling mpv().destroy() so
                // any in-flight command (position-emitter tick, tray callback)
                // short-circuits rather than tripping the plugin's internal
                // unwrap on an already-removed instance.
                if let Some(state) = app_handle.try_state::<AppState>() {
                    state.player.mark_destroyed();
                }
                if let Some(state) = app_handle.try_state::<AppState>() {
                    // The preview instance is a second mpv process; exit is
                    // the backstop when the editor never closed it. Stop
                    // playback and destroy the process.
                    if let Err(e) = state.preview_audio.shutdown() {
                        tracing::warn!("preview mpv shutdown on exit failed: {e}");
                    }
                }
                if let Err(e) = app_handle.mpv().destroy(player::WINDOW_LABEL) {
                    tracing::warn!("mpv destroy on exit failed: {e}");
                }
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::{hide_into_tray, should_hide_to_tray};
    use crate::test_support::build_test_app;

    /// The window is hidden into the tray only when the setting is on *and* a
    /// tray icon exists: without the icon the hidden window could not be
    /// restored, so closing must quit the app instead.
    #[test]
    fn hide_into_tray_requires_the_setting_and_the_icon() {
        assert!(hide_into_tray(true, true));
        assert!(!hide_into_tray(true, false));
        assert!(!hide_into_tray(false, true));
        assert!(!hide_into_tray(false, false));
    }

    /// Closing the window quits by default and only hides into the tray when
    /// the persisted config opts in. The gate re-reads the config, so a
    /// Settings-dialog change applies without a restart. The test app has no
    /// tray icon, so the window must never be hidden.
    #[test]
    fn should_hide_to_tray_follows_persisted_config() {
        let test_app = build_test_app();
        let handle = test_app.app.handle().clone();
        assert!(!should_hide_to_tray(&handle));

        let state = test_app.state();
        let storage = &state.storage;
        let mut config = storage.load_config().unwrap();
        config.hide_to_tray_on_close = true;
        storage.save_config(&config).unwrap();

        assert!(!should_hide_to_tray(&handle));

        config.hide_to_tray_on_close = false;
        storage.save_config(&config).unwrap();
        assert!(!should_hide_to_tray(&handle));
    }
}
