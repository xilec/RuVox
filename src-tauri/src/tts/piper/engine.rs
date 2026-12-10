//! [`TtsEngine`] adapter over the `piper-engine` crate.
//!
//! The crate owns the voice bundle: manifest verification, model loading,
//! chunk planning and single-chunk inference. This adapter owns what belongs
//! to the application: resolving the voice directory, streaming the samples
//! into a WAV file, the chunk timeline behind the word timestamps,
//! cancellation and the supervisor events.
//!
//! Inference runs in `spawn_blocking` because it is synchronous CPU work. The
//! crate's engine keeps the piper-rs session behind a mutex, so a
//! `Arc<PiperEngine>` can cross into the blocking thread and stay `Sync`.
//!
//! ## Failure mapping
//! - voice files missing → `TtsError::Ttsd { code: "voice_not_installed", … }`
//! - manifest/model load failure → `TtsError::Ttsd { code: "piper_load_failed", … }`
//! - phonemizer / ONNX inference failure → `TtsError::Ttsd { code: "piper_synthesis_failed", … }`
//! - cancelled between chunks → `TtsError::Ttsd { code: "piper_cancelled", … }`
//! - WAV write failure → `TtsError::Ipc(io::Error)`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use parking_lot::Mutex;
use piper_engine::PiperEngine as VoiceEngine;
use piper_engine::catalog;
use piper_engine::chunked::{ChunkedTimeline, synthesize_chunked_with_progress};
use piper_engine::manifest::Manifest;
use piper_engine::profile::CHUNK;
use serde_json::json;
use tokio::sync::RwLock;
use tracing::{info, warn};
use tts_engine::Error as EngineError;

use super::timestamps::estimate_timestamps_chunked;
use crate::tts::engine::{EngineKind, TtsEngine};
use crate::tts::supervisor::Emitter;
use crate::tts::{
    CharMappingEntry, ModelInfo, ProgressSink, SynthesisStage, SynthesizeOutput, TtsError,
};

type LoadedSlot = Arc<RwLock<Option<LoadedVoice>>>;

/// Sets the synthesis cancel flag when dropped. Lives in the async
/// `synthesize` task, while the chunk loop runs in `spawn_blocking` — an
/// aborted task drops the guard, and the orphaned blocking loop (which cannot
/// be aborted) sees the flag before its next chunk and stops instead of
/// synthesizing the whole text nobody is waiting for.
struct CancelFlagGuard(Arc<AtomicBool>);

impl Drop for CancelFlagGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// In-process Piper engine.
pub struct PiperEngine {
    voices_dir: PathBuf,
    /// Currently loaded voice — behind `Arc<RwLock<...>>` so the detached
    /// `spawn_initial_warmup` task can install the loaded voice without
    /// holding a borrow of `&self`.
    loaded: LoadedSlot,
    /// Default voice id, used by `warmup` and as a fallback.
    default_voice: String,
    /// Cancel flag of the synthesis that currently holds the model. Each
    /// `synthesize` creates a fresh flag and installs it (under the model
    /// mutex, right before its chunk loop) — the slot always points at the
    /// inference actually running, never at one waiting for the lock.
    /// `kill_current` sets the flag; the chunk loop aborts on it.
    cancel_current: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    /// Frontend event emitter.
    emitter: Emitter,
}

struct LoadedVoice {
    id: String,
    engine: Arc<VoiceEngine>,
}

/// Lightweight handle returned from `ensure_loaded` — keeps the model alive
/// while a synthesize call runs without holding the engine's RwLock.
struct LoadedHandle {
    engine: Arc<VoiceEngine>,
    sample_rate: u32,
}

impl PiperEngine {
    /// Build a new engine. No I/O — the model is loaded lazily on first
    /// `warmup` / `synthesize`.
    pub fn new(voices_dir: PathBuf, default_voice: String, emitter: Emitter) -> Self {
        Self {
            voices_dir,
            loaded: Arc::new(RwLock::new(None)),
            default_voice,
            cancel_current: Arc::new(Mutex::new(None)),
            emitter,
        }
    }

    /// The voice config file the loader will read for `voice_id`, resolved
    /// through the catalogue's naming rule; `None` for a voice the catalogue
    /// does not know.
    fn voice_config_path(voices_dir: &Path, voice_id: &str) -> Option<PathBuf> {
        let voice = catalog::lookup(voice_id)?;
        Some(
            voices_dir
                .join(voice_id)
                .join(voice.model_config_filename()),
        )
    }

    /// The error both the fast path and the warmup report for a voice that is
    /// not on disk; its code drives the automatic download on the next
    /// synthesis.
    fn voice_not_installed(voices_dir: &Path, voice_id: &str) -> TtsError {
        TtsError::Ttsd {
            code: "voice_not_installed".to_string(),
            message: format!(
                "Piper voice \"{voice_id}\" не установлен ({}).",
                voices_dir.join(voice_id).display()
            ),
        }
    }

    /// Load (or reload, if voice changed) the Piper model.
    async fn ensure_loaded(&self, voice_id: &str) -> Result<LoadedHandle, TtsError> {
        // Fast path — voice already loaded.
        {
            let guard = self.loaded.read().await;
            if let Some(loaded) = guard.as_ref()
                && loaded.id == voice_id
            {
                return Ok(LoadedHandle {
                    engine: Arc::clone(&loaded.engine),
                    sample_rate: loaded.engine.rate(),
                });
            }
        }

        if !Self::voice_config_path(&self.voices_dir, voice_id).is_some_and(|p| p.exists()) {
            return Err(Self::voice_not_installed(&self.voices_dir, voice_id));
        }

        let voice_id_owned = voice_id.to_string();
        let voices_dir = self.voices_dir.clone();
        let engine =
            tokio::task::spawn_blocking(move || load_voice_blocking(&voices_dir, &voice_id_owned))
                .await
                .map_err(|e| TtsError::Ttsd {
                    code: "piper_load_panic".to_string(),
                    message: format!("piper-engine load task panicked: {e}"),
                })??;

        let mut guard = self.loaded.write().await;
        *guard = Some(LoadedVoice {
            id: voice_id.to_string(),
            engine: Arc::clone(&engine),
        });
        let sample_rate = engine.rate();
        info!(target: "tts::piper", "loaded voice \"{voice_id}\" (sr={sample_rate})");
        Ok(LoadedHandle {
            engine,
            sample_rate,
        })
    }

    /// Shared synthesis path for the plain and span-aware entry points. The
    /// progress callback reports finished chunks to the queue card; a caller
    /// with no card passes [`ProgressSink::silent`].
    async fn run_synthesis(
        &self,
        text: String,
        voice: String,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        let handle = self.ensure_loaded(&voice).await?;
        let engine = Arc::clone(&handle.engine);
        let sample_rate = handle.sample_rate;
        let text_for_blocking = text.clone();

        // A fresh flag per synthesis: a cancel racing a new synthesize can
        // never leak into it (no shared state to reset). The guard covers the
        // async side: if this task is aborted while its blocking loop still
        // waits for the model mutex, the guard drop sets the flag and the
        // orphaned loop stops before its first chunk.
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_slot = Arc::clone(&self.cancel_current);
        let _cancel_guard = CancelFlagGuard(Arc::clone(&cancelled));

        let out_path = PathBuf::from(&out_wav);
        if let Some(parent) = out_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(TtsError::Ipc)?;
        }

        // Samples stream straight into the WAV as each chunk is synthesized —
        // accumulating the full text's samples would make RSS grow linearly
        // with input length (manual-pass finding on #155).
        let out_wav_for_write = out_wav.clone();
        let progress_for_blocking = progress.clone();
        let timeline = tokio::task::spawn_blocking(move || -> Result<ChunkedTimeline, TtsError> {
            let cancel_flag = Arc::clone(&cancelled);
            *cancel_slot.lock() = Some(Arc::clone(&cancel_flag));
            let mut writer = hound::WavWriter::create(&out_wav_for_write, wav_spec(sample_rate))
                .map_err(map_hound_err)?;
            let probe = || cancelled.load(Ordering::Relaxed);
            // A disk error must not masquerade as an inference failure: the
            // driver's error type is the engine error, so the sink stashes the
            // real `TtsError::Ipc` here and aborts the driver with a marker.
            let mut wav_failure: Option<TtsError> = None;
            let chunk_limit = CHUNK
                .char_limit()
                .expect("the Piper profile declares a codepoint chunk limit");
            let result = synthesize_chunked_with_progress(
                &text_for_blocking,
                chunk_limit,
                &probe,
                |chunk, pause_before| {
                    if pause_before > 0.0 {
                        let silence = (pause_before * f64::from(sample_rate)).round() as usize;
                        for _ in 0..silence {
                            writer
                                .write_sample(0.0f32)
                                .map_err(|e| stash_wav_error(&mut wav_failure, e))?;
                        }
                    }
                    let samples = engine.synthesize_chunk(chunk)?;
                    for &sample in &samples {
                        writer
                            .write_sample(sample.clamp(-1.0, 1.0))
                            .map_err(|e| stash_wav_error(&mut wav_failure, e))?;
                    }
                    Ok(samples.len() as f64 / f64::from(sample_rate))
                },
                &mut |done, total| {
                    progress_for_blocking.report(SynthesisStage::Synthesizing, done, total);
                },
            )
            .map_err(map_synthesis_error);
            // Unregister only if we still own the slot — a successor may
            // have installed its own flag after we released the model
            // mutex, and kill_current must never aim at a stale flag.
            if cancel_slot
                .lock()
                .as_ref()
                .is_some_and(|f| Arc::ptr_eq(f, &cancel_flag))
            {
                *cancel_slot.lock() = None;
            }
            match result {
                Ok(timeline) => {
                    writer.finalize().map_err(map_hound_err)?;
                    Ok(timeline)
                }
                // Leave no partial WAV behind: a failed or cancelled
                // synthesis produces no audio at the output path. The
                // writer is dropped without `finalize`, so the stub file
                // it already created must be removed explicitly.
                Err(e) => {
                    // A stashed disk error wins: the driver's marker only says
                    // that the sink stopped.
                    let error = wav_failure.unwrap_or(e);
                    drop(writer);
                    if let Err(remove_err) = std::fs::remove_file(&out_wav_for_write)
                        && remove_err.kind() != std::io::ErrorKind::NotFound
                    {
                        warn!(
                            target: "tts::piper",
                            "failed to remove partial WAV {}: {remove_err}",
                            out_wav_for_write
                        );
                    }
                    Err(error)
                }
            }
        })
        .await
        .map_err(|e| TtsError::Ttsd {
            code: "piper_synthesis_panic".to_string(),
            message: format!("synthesis task panicked: {e}"),
        })??;

        let duration_sec = timeline.total_duration_sec();
        let timestamps =
            estimate_timestamps_chunked(&text, &timeline.chunk_durations, char_mapping.as_deref());

        Ok(SynthesizeOutput {
            timestamps,
            duration_sec,
            ..Default::default()
        })
    }
}

/// Load one voice bundle on a blocking thread, backfilling its manifest.
///
/// Voice directories installed before the bundle format existed have no
/// `manifest.json`; the contract requires one for a verified load, so it is
/// written once here (hashing ~63 MB of weights) and verified on every load
/// afterwards.
fn load_voice_blocking(voices_dir: &Path, voice_id: &str) -> Result<Arc<VoiceEngine>, TtsError> {
    let bundle_dir = voices_dir.join(voice_id);
    if !Manifest::is_installed(&bundle_dir) {
        let voice = catalog::lookup(voice_id).ok_or_else(|| TtsError::Ttsd {
            code: "voice_not_installed".to_string(),
            message: format!("неизвестный голос Piper: \"{voice_id}\""),
        })?;
        let files = vec![voice.model_filename(), voice.model_config_filename()];
        Manifest::build(voice_id, &bundle_dir, &files)
            .and_then(|manifest| manifest.write(&bundle_dir))
            .map_err(map_load_error)?;
        info!(target: "tts::piper", "wrote the voice bundle manifest for \"{voice_id}\"");
    }
    VoiceEngine::load_voice(&bundle_dir)
        .map(Arc::new)
        .map_err(map_load_error)
}

fn map_load_error(error: EngineError) -> TtsError {
    match error {
        EngineError::BundleNotInstalled(dir) => TtsError::Ttsd {
            code: "voice_not_installed".to_string(),
            message: format!("Piper voice не установлен ({}).", dir.display()),
        },
        other => TtsError::Ttsd {
            code: "piper_load_failed".to_string(),
            message: format!("piper-engine load failed: {other}"),
        },
    }
}

fn map_synthesis_error(error: EngineError) -> TtsError {
    match error {
        EngineError::Cancelled => TtsError::Ttsd {
            code: "piper_cancelled".to_string(),
            message: "Синтез отменён".to_string(),
        },
        error @ (EngineError::VoiceUnknown { .. } | EngineError::InvalidText(_)) => {
            TtsError::Ttsd {
                code: "bad_input".to_string(),
                message: error.to_string(),
            }
        }
        other => TtsError::Ttsd {
            code: "piper_synthesis_failed".to_string(),
            message: format!("piper synthesis failed: {other}"),
        },
    }
}

#[async_trait]
impl TtsEngine for PiperEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::Piper
    }

    /// Identity of the requested voice, resolved from the static catalog:
    /// the `.onnx` file's basename (e.g. `ru_RU-ruslan-medium.onnx`). The
    /// voice file itself is not hashed — the name is the catalog identity.
    /// Unknown voice ids yield `None`.
    async fn model_info(&self, voice: &str) -> Option<ModelInfo> {
        catalog::lookup(voice).map(|v| ModelInfo {
            name: v.model_filename(),
            sha256: None,
            bundle_version: None,
            model_id: Some(v.id.to_string()),
            upstream_revision: None,
        })
    }

    async fn warmup(&self) -> Result<(), TtsError> {
        let _ = self.ensure_loaded(&self.default_voice).await?;
        Ok(())
    }

    async fn spawn_initial_warmup(&self) {
        let voices_dir = self.voices_dir.clone();
        let voice_id = self.default_voice.clone();
        let emitter = Arc::clone(&self.emitter);
        let slot = Arc::clone(&self.loaded);

        tokio::spawn(async move {
            (emitter)("model_loading", json!({ "engine": "piper" }));

            let config_installed =
                PiperEngine::voice_config_path(&voices_dir, &voice_id).is_some_and(|p| p.exists());
            if !config_installed {
                let msg = format!(
                    "Piper voice \"{voice_id}\" не установлен ({}).",
                    voices_dir.join(&voice_id).display()
                );
                warn!(target: "tts::piper", "warmup skipped: {msg}");
                (emitter)("model_error", json!({ "engine": "piper", "message": msg }));
                return;
            }

            let voices_dir_for_load = voices_dir.clone();
            let voice_id_for_load = voice_id.clone();
            let load_result = tokio::task::spawn_blocking(move || {
                load_voice_blocking(&voices_dir_for_load, &voice_id_for_load)
            })
            .await;

            match load_result {
                Ok(Ok(engine)) => {
                    let mut guard = slot.write().await;
                    *guard = Some(LoadedVoice {
                        id: voice_id,
                        engine,
                    });
                    info!(target: "tts::piper", "warmup complete");
                    (emitter)("model_loaded", json!({ "engine": "piper" }));
                }
                Ok(Err(e)) => {
                    warn!(target: "tts::piper", "warmup load failed: {e}");
                    (emitter)(
                        "model_error",
                        json!({ "engine": "piper", "message": e.to_string() }),
                    );
                }
                Err(e) => {
                    warn!(target: "tts::piper", "warmup task panicked: {e}");
                    (emitter)(
                        "model_error",
                        json!({ "engine": "piper", "message": e.to_string() }),
                    );
                }
            }
        });
    }

    async fn synthesize(
        &self,
        text: String,
        voice: String,
        _sample_rate: u32, // Piper output is fixed by the voice; mpv handles SR mismatch.
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
    ) -> Result<SynthesizeOutput, TtsError> {
        self.run_synthesis(text, voice, out_wav, char_mapping, ProgressSink::silent())
            .await
    }

    async fn synthesize_spans(
        &self,
        text: String,
        _spans: Vec<crate::pipeline::Span>,
        voice: String,
        _sample_rate: u32, // Piper output is fixed by the voice; mpv handles SR mismatch.
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        self.run_synthesis(text, voice, out_wav, char_mapping, progress)
            .await
    }

    /// Piper runs in-process, so "killing" the current work means asking the
    /// chunked synthesis loop that holds the model to stop before the next
    /// chunk inference; the chunk in flight still finishes. A cancelled
    /// synthesis returns `piper_cancelled`, discards all synthesized samples
    /// and writes no WAV.
    ///
    /// Best effort by construction: the flag is registered when a synthesis
    /// starts and only the most recent registration is kept, so this targets
    /// the newest synthesis and an older one that still waits for the model
    /// lock finishes on its own. The application only kills on an engine
    /// switch, where a single synthesis is running.
    async fn kill_current(&self) {
        let registered = self
            .cancel_current
            .lock()
            .as_ref()
            .map(|flag| {
                flag.store(true, Ordering::Relaxed);
                true
            })
            .unwrap_or(false);
        if registered {
            info!(target: "tts::piper", "kill_current: cancel flag set for the active synthesis");
        } else {
            warn!(target: "tts::piper", "kill_current: no synthesis holds the model, nothing to cancel");
        }
    }

    async fn shutdown(&self) -> Result<(), TtsError> {
        // In-process — drop the model so onnxruntime releases its session.
        // The next `warmup` will reload.
        let mut guard = self.loaded.write().await;
        *guard = None;
        Ok(())
    }
}

/// WAV format for streamed chunk audio: mono 32-bit float at the voice's
/// sample rate.
///
/// The float format is what `crate::audio::encode_wav_to_opus` accepts, so a
/// Piper clip transcodes straight to Opus (with any off-list sample rate
/// resampled to the nearest Opus-native one). Writing i16 here would instead
/// make the encoder reject the file (`unsupported wav format: expected 32-bit
/// float PCM`) and keep the much larger `.wav` — the #206 regression. Since
/// Piper synthesizes f32 internally, writing float also skips a lossy i16
/// quantization step.
fn wav_spec(sample_rate: u32) -> hound::WavSpec {
    hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    }
}

/// A WAV write failure is `TtsError::Ipc`, but the chunk driver's error type
/// is the engine contract's; stash the real error and abort the driver with a
/// marker that the caller replaces.
fn stash_wav_error(slot: &mut Option<TtsError>, error: hound::Error) -> EngineError {
    *slot = Some(map_hound_err(error));
    EngineError::Synthesis("cannot write the audio file".to_string())
}

fn map_hound_err(e: hound::Error) -> TtsError {
    match e {
        hound::Error::IoError(io) => TtsError::Ipc(io),
        other => TtsError::Ipc(std::io::Error::other(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piper_engine::catalog::VOICES;

    /// The guard covers the async side of cancellation: when the synthesize
    /// task is aborted (dropping the guard) while its blocking chunk loop is
    /// still queued, the loop must observe the flag and stop instead of
    /// synthesizing for nobody.
    #[test]
    fn cancel_flag_guard_sets_flag_on_drop() {
        let flag = Arc::new(AtomicBool::new(false));
        {
            let guard = CancelFlagGuard(Arc::clone(&flag));
            assert!(!flag.load(Ordering::Relaxed));
            drop(guard);
        }
        assert!(flag.load(Ordering::Relaxed));
    }

    /// `kill_current` must reach the chunk loop through the cancel flag —
    /// Piper has no subprocess to kill, the flag is the whole mechanism. With
    /// no synthesis registered, kill is a no-op.
    #[tokio::test]
    async fn kill_current_sets_the_registered_cancel_flag() {
        let (emitter, _) = crate::tts::supervisor::test_helpers::recording_emitter();
        let engine = PiperEngine::new(
            tempfile::tempdir().expect("tempdir").path().to_path_buf(),
            "ruslan".to_string(),
            emitter,
        );
        engine.kill_current().await; // no synthesis registered: must not panic

        let flag = Arc::new(AtomicBool::new(false));
        *engine.cancel_current.lock() = Some(Arc::clone(&flag));
        engine.kill_current().await;
        assert!(flag.load(Ordering::Relaxed));
    }

    /// The static catalogue mirrors what the crate advertises; a voice the
    /// adapter can resolve is a voice the engine can load and label.
    #[test]
    fn catalog_and_engine_agree_on_the_voice_set() {
        let ids: Vec<&str> = VOICES.iter().map(|v| v.id).collect();
        assert!(ids.contains(&catalog::DEFAULT_VOICE));
        assert_eq!(ids.len(), 4);
    }

    /// A pre-format voice directory gets a manifest written before the load,
    /// and the load then verifies it; a manifest listing a missing file is
    /// reported as a load failure, not silently repaired.
    #[test]
    fn manifest_backfill_runs_before_the_load() {
        // A voice directory installed before the manifest format existed:
        // the load path must write the manifest itself (the load then fails on
        // the dummy weights, which is beside the point).
        let dir = tempfile::tempdir().expect("tempdir");
        let voice_dir = dir.path().join("ruslan");
        std::fs::create_dir_all(&voice_dir).expect("voice dir");
        std::fs::write(voice_dir.join("ru_RU-ruslan-medium.onnx"), b"weights")
            .expect("write model");
        std::fs::write(voice_dir.join("ru_RU-ruslan-medium.onnx.json"), b"{}")
            .expect("write config");
        assert!(!Manifest::is_installed(&voice_dir));

        let error = match load_voice_blocking(dir.path(), "ruslan") {
            Ok(_) => panic!("dummy weights must not load"),
            Err(error) => error,
        };
        assert!(
            matches!(&error, TtsError::Ttsd { code, .. } if code != "voice_not_installed"),
            "unexpected mapping: {error:?}"
        );
        let manifest = Manifest::load(&voice_dir).expect("backfilled manifest");
        assert_eq!(manifest.model_id, "ruslan");
        manifest.verify(&voice_dir).expect("verify manifest");
    }

    /// `wav_spec` must produce a mono 32-bit-float WAV — the exact format
    /// `crate::audio::encode_wav_to_opus` accepts — so a Piper clip transcodes
    /// to Opus instead of being rejected (`expected 32-bit float PCM`) and
    /// kept as a large `.wav` (#206). The samples must round-trip without any
    /// i16 quantization; this is the same write path the streaming chunk loop
    /// uses.
    #[test]
    fn wav_spec_produces_float_mono_wav() {
        let dir = tempfile::tempdir().expect("tempdir");
        let wav_path = dir.path().join("out.wav");
        let samples: Vec<f32> = vec![-1.0, -0.5, 0.0, 0.25, 0.9, 1.5, -2.0];

        let mut writer =
            hound::WavWriter::create(&wav_path, wav_spec(22_050)).expect("create writer");
        for &s in &samples {
            writer
                .write_sample(s.clamp(-1.0, 1.0))
                .expect("write sample");
        }
        writer.finalize().expect("finalize");

        let mut reader = hound::WavReader::open(&wav_path).expect("open wav");
        let spec = reader.spec();
        assert_eq!(spec.channels, 1, "must be mono");
        assert_eq!(
            spec.sample_format,
            hound::SampleFormat::Float,
            "must be float PCM (not int), or the Opus encoder rejects it"
        );
        assert_eq!(spec.bits_per_sample, 32, "must be 32-bit float");
        assert_eq!(spec.sample_rate, 22_050);

        let read: Vec<f32> = reader
            .samples::<f32>()
            .collect::<Result<Vec<f32>, hound::Error>>()
            .expect("read samples");
        let expected: Vec<f32> = vec![-1.0, -0.5, 0.0, 0.25, 0.9, 1.0, -1.0];
        assert_eq!(
            read, expected,
            "in-range samples must round-trip without quantization; out-of-range must clamp to ±1.0"
        );
    }

    #[tokio::test]
    async fn model_info_resolves_voice_model_file_name() {
        let (emitter, _) = crate::tts::supervisor::test_helpers::recording_emitter();
        let engine = PiperEngine::new(
            tempfile::tempdir().expect("tempdir").path().to_path_buf(),
            "ruslan".to_string(),
            emitter,
        );
        let info = engine
            .model_info("ruslan")
            .await
            .expect("catalog voice resolves");
        assert_eq!(info.name, "ru_RU-ruslan-medium.onnx");
        assert_eq!(
            info.sha256, None,
            "voice files are not hashed per synthesis"
        );
    }

    #[tokio::test]
    async fn model_info_unknown_voice_is_none() {
        let (emitter, _) = crate::tts::supervisor::test_helpers::recording_emitter();
        let engine = PiperEngine::new(
            tempfile::tempdir().expect("tempdir").path().to_path_buf(),
            "ruslan".to_string(),
            emitter,
        );
        assert!(engine.model_info("nonexistent").await.is_none());
    }
}
