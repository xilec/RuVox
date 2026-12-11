//! `teratts`-backed [`TtsEngine`] implementation.
//!
//! Loads the verified ONNX bundle from `bundle_dir` and runs TeraTTSv2 fully
//! in-process — no Python sidecar, no PyTorch. Model load and synthesis are
//! synchronous CPU work, so both run in `spawn_blocking`, same as the Piper
//! and Silero Native engines.
//!
//! ## Failure mapping
//! - bundle missing on disk → `TtsError::Ttsd { code: "bundle_not_installed", … }`
//! - bundle corrupt / incompatible / ONNX failure → `bundle_corrupt` /
//!   `bundle_incompatible` / `synthesis_failed`
//! - unknown voice → `voice_unknown`
//! - text the model cannot read (tags, empty alphabet) → `text_invalid_tags`
//! - cancellation between chunks → `teratts_cancelled`
//! - WAV write failure → `TtsError::Ipc(io::Error)`
//!
//! ## Cancellation
//! Each call creates a fresh shared `CancelToken`. `kill_current` cancels it;
//! the engine polls it before every chunk and the token is replaced on the next
//! call. A cancelled call returns an error and writes no WAV, which the
//! synthesis worker reports as the entry's cancellation, matching Piper.
//!
//! ## Word timestamps
//! The crate returns approximate word boundaries in normalized-text
//! coordinates (sentence boundaries are exact, word boundaries lag an ASR
//! reference by 0.2–0.4 s). They are mapped back to original-text offsets
//! through the pipeline `char_mapping` with the same span-merge logic ttsd and
//! silero-native use (`tts::map_via_spans`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use parking_lot::Mutex as BlockingMutex;
use serde_json::json;
use tokio::sync::{Mutex, RwLock};
use tracing::{info, warn};

use crate::pipeline::Span;
use crate::tts::engine::{EngineKind, TtsEngine};
use crate::tts::map_via_spans;
use crate::tts::supervisor::Emitter;
use crate::tts::{
    CharMappingEntry, ModelInfo, ProgressSink, SynthesisStage, SynthesizeOutput, TtsError,
    WordTimestamp,
};
use tts_contract::TextReadability;
use tts_engine::{CancelToken, StreamingEngine, SynthesisInput, TimedEngine, TimedWord};

/// In-process TeraTTSv2 engine (ONNX Runtime, no Python).
pub struct TeraTtsEngine {
    bundle_dir: PathBuf,
    /// Loaded model — behind `Arc<RwLock<...>>` so the detached
    /// `spawn_initial_warmup` task can install it without holding a borrow
    /// of `&self`. `None` until the first successful load.
    loaded: Arc<RwLock<Option<Arc<BlockingMutex<teratts::Engine>>>>>,
    /// Serializes model loads: without it, concurrent `synthesize` / warmup
    /// callers on a cold engine each pay for their own load (the bundle is
    /// verified and the dictionaries are parsed on every load).
    load_lock: Arc<Mutex<()>>,
    /// The token of the in-flight call, replaced on every synthesis.
    cancel: Arc<RwLock<CancelToken>>,
    /// Frontend event emitter.
    emitter: Emitter,
}

/// User-facing explanation (Russian) for a missing model bundle. Shared by
/// the load path and the warmup path so both say the same thing.
fn bundle_missing_message(bundle_dir: &Path) -> String {
    format!(
        "Бандл моделей TeraTTS не скачан ({}). \
         Скачайте его в настройках (движок «TeraTTSv2»).",
        bundle_dir.display()
    )
}

impl TeraTtsEngine {
    /// Build a new engine. No I/O — the model is loaded lazily on first
    /// `warmup` / `synthesize`.
    pub fn new(bundle_dir: PathBuf, emitter: Emitter) -> Self {
        Self {
            bundle_dir,
            loaded: Arc::new(RwLock::new(None)),
            load_lock: Arc::new(Mutex::new(())),
            cancel: Arc::new(RwLock::new(CancelToken::new())),
            emitter,
        }
    }

    /// Cheap gate before paying for the full bundle verification.
    fn bundle_present(bundle_dir: &Path) -> bool {
        bundle_dir.join(teratts::bundle::MANIFEST_NAME).exists()
    }

    /// Load the model unless already loaded. Single-flighted by `load_lock`:
    /// the first caller loads, concurrent callers wait and then observe the
    /// filled slot. Shared by `ensure_loaded` and `spawn_initial_warmup` so
    /// both walk the same path.
    async fn load_single_flight(
        bundle_dir: &Path,
        loaded: &RwLock<Option<Arc<BlockingMutex<teratts::Engine>>>>,
        load_lock: &Mutex<()>,
    ) -> Result<Arc<BlockingMutex<teratts::Engine>>, TtsError> {
        {
            let guard = loaded.read().await;
            if let Some(engine) = guard.as_ref() {
                return Ok(Arc::clone(engine));
            }
        }

        let _single = load_lock.lock().await;
        {
            let guard = loaded.read().await;
            if let Some(engine) = guard.as_ref() {
                return Ok(Arc::clone(engine));
            }
        }

        if !Self::bundle_present(bundle_dir) {
            return Err(TtsError::Ttsd {
                code: "bundle_not_installed".to_string(),
                message: bundle_missing_message(bundle_dir),
            });
        }

        let dir = bundle_dir.to_path_buf();
        let engine = tokio::task::spawn_blocking(move || teratts::Engine::load(&dir))
            .await
            .map_err(|e| TtsError::Ttsd {
                code: "synthesis_failed".to_string(),
                message: format!("загрузка TeraTTS прервана: {e}"),
            })?
            .map_err(map_error)?;

        let engine = Arc::new(BlockingMutex::new(engine));
        let mut guard = loaded.write().await;
        *guard = Some(Arc::clone(&engine));
        info!(target: "tts::teratts", "model bundle loaded");
        Ok(engine)
    }

    async fn ensure_loaded(&self) -> Result<Arc<BlockingMutex<teratts::Engine>>, TtsError> {
        Self::load_single_flight(&self.bundle_dir, &self.loaded, &self.load_lock).await
    }

    /// Reads the bundle manifest for the generation-params snapshot. The
    /// bundle identity is voice-independent. Best-effort: a read/parse failure
    /// yields `None` rather than blocking synthesis or guessing a value.
    fn bundle_model_info(bundle_dir: &Path) -> Option<ModelInfo> {
        let manifest = teratts::bundle::Manifest::load(bundle_dir).ok()?;
        let sha256 =
            tts_engine::manifest::sha256_file(&bundle_dir.join(teratts::bundle::MANIFEST_NAME))
                .ok();
        Some(ModelInfo {
            name: format!("{} bundle v{}", manifest.model_id, manifest.bundle_version),
            sha256,
            bundle_version: Some(manifest.bundle_version.to_string()),
            model_id: Some(manifest.model_id),
            upstream_revision: Some(manifest.upstream_revision),
        })
    }

    /// Shared synthesis path for the plain and span-aware entry points.
    #[allow(clippy::too_many_arguments)]
    async fn run_synthesis(
        &self,
        text: String,
        spans: Vec<Span>,
        voice: String,
        _sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        let engine = self.ensure_loaded().await?;

        // A fresh token per call: `kill_current` cancels only this run, and a
        // later call cannot inherit a previous cancellation.
        let cancel = CancelToken::new();
        *self.cancel.write().await = cancel.clone();
        let sample_rate = engine.lock().sample_rate().get();
        let (words, audio, duration_sec) = tokio::task::spawn_blocking(move || {
            let staged_path = PathBuf::from(&out_wav);
            let part_path = crate::audio::opus_part_path_for(&staged_path);
            if let Some(parent) = staged_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| TtsError::Ttsd {
                    code: "synthesis_failed".to_string(),
                    message: format!("не удалось создать каталог аудио: {e}"),
                })?;
            }

            let mut wav = hound::WavWriter::create(
                &staged_path,
                hound::WavSpec {
                    channels: 1,
                    sample_rate,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .map_err(|e| TtsError::Ttsd {
                code: "synthesis_failed".to_string(),
                message: format!("не удалось открыть WAV: {e}"),
            })?;

            // One continuous Opus stream, encoded on its own thread while the
            // model synthesizes. A bounded channel keeps the queue at a few
            // blocks: the shipped codec runs ~230x real time against a model
            // at ~30x, so the producer never waits. In an unoptimized dev build
            // the codec drops to ~4x and the encoder does become the limiter.
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(ENCODER_QUEUE_BLOCKS);
            let encoder_path = part_path.clone();
            let encoder = std::thread::spawn(move || {
                let mut stream = crate::audio::OpusStreamEncoder::new(&encoder_path, sample_rate)?;
                for samples in rx {
                    stream.push(&samples)?;
                }
                stream.finish()
            });

            let mut words = Vec::new();
            let mut encode_failed = false;
            let mut wav_error: Option<teratts::Error> = None;
            let synthesis = {
                let mut engine = engine.lock();
                engine.synthesize_timed(
                    &SynthesisInput::new(&text, &spans),
                    &voice,
                    &cancel,
                    &mut |samples| {
                        // The shared sink cannot fail: remember a WAV write
                        // error and report it after the synthesis returns.
                        if wav_error.is_none() {
                            for &sample in samples {
                                let value = (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                                if let Err(error) = wav.write_sample(value) {
                                    wav_error = Some(teratts::Error::Synthesis(format!(
                                        "wav write: {error}"
                                    )));
                                    // Stop the engine at once: a full article
                                    // must not keep synthesizing into a broken
                                    // output file just to fail at the end.
                                    cancel.cancel();
                                    break;
                                }
                            }
                        }
                        if !encode_failed && tx.send(samples.to_vec()).is_err() {
                            // The encoder thread stopped; keep writing the WAV so
                            // a failed encode still yields the recording as Opus
                            // fallback. The error is reported after the join.
                            warn!("opus encoder thread stopped early");
                            encode_failed = true;
                        }
                    },
                    &mut words,
                    &mut |done, total| {
                        progress.report(SynthesisStage::Synthesizing, done, total);
                    },
                )
            };
            drop(tx);
            let encoded = encoder.join();
            let wav_finalized = wav.finalize();

            if synthesis.is_err() || wav_error.is_some() || wav_finalized.is_err() {
                let _ = std::fs::remove_file(&part_path);
                let _ = std::fs::remove_file(&staged_path);
            }
            // The sink cancels the token when the WAV write fails, so the
            // synthesis error is `Cancelled` by then. Report the real IO cause
            // first; otherwise the user sees a cancellation instead of ENOSPC.
            if let Some(error) = wav_error {
                return Err(map_error(error));
            }
            let summary = synthesis.map_err(map_error)?;
            wav_finalized.map_err(|e| TtsError::Ttsd {
                code: "synthesis_failed".to_string(),
                message: format!("не удалось записать WAV: {e}"),
            })?;

            let audio = match encoded {
                Ok(Ok(())) if !encode_failed => crate::tts::AudioOutcome::Encoded(part_path),
                Ok(Ok(())) => {
                    let _ = std::fs::remove_file(&part_path);
                    crate::tts::AudioOutcome::WavFallback
                }
                Ok(Err(e)) => {
                    warn!("streaming opus encode failed, keeping wav: {e}");
                    let _ = std::fs::remove_file(&part_path);
                    crate::tts::AudioOutcome::WavFallback
                }
                Err(_) => {
                    warn!("streaming opus encoder panicked, keeping wav");
                    let _ = std::fs::remove_file(&part_path);
                    crate::tts::AudioOutcome::WavFallback
                }
            };
            let duration_sec = summary.samples as f64 / f64::from(summary.sample_rate.get());
            Ok::<_, TtsError>((words, audio, duration_sec))
        })
        .await
        .map_err(|e| TtsError::Ttsd {
            code: "synthesis_failed".to_string(),
            message: format!("задача синтеза TeraTTS прервана: {e}"),
        })??;

        Ok(SynthesizeOutput {
            timestamps: map_timestamps(words, char_mapping.as_deref()),
            duration_sec,
            audio,
        })
    }
}

/// Map a crate error to the user-facing code/message pair. One mapper for
/// load and synthesis: the variants are disjoint, and a second table would
/// drift.
fn map_error(e: teratts::Error) -> TtsError {
    match e {
        teratts::Error::BundleNotInstalled(dir) => TtsError::Ttsd {
            code: "bundle_not_installed".to_string(),
            message: bundle_missing_message(&dir),
        },
        teratts::Error::BundleIncompatible { found, expected } => TtsError::Ttsd {
            code: "bundle_incompatible".to_string(),
            message: format!(
                "Бандл TeraTTS формата {found} не поддерживается этой версией \
                 (нужен формат {expected}). Обновите приложение или перекачайте бандл."
            ),
        },
        teratts::Error::BundleCorrupt(detail) => TtsError::Ttsd {
            code: "bundle_corrupt".to_string(),
            message: format!("Бандл TeraTTS повреждён: {detail}. Перекачайте его в настройках."),
        },
        teratts::Error::VoiceUnknown { voice, available } => TtsError::Ttsd {
            code: "voice_unknown".to_string(),
            message: format!("Голос «{voice}» не найден. Доступны: {available}."),
        },
        teratts::Error::InvalidText(detail) => TtsError::Ttsd {
            code: "text_invalid_tags".to_string(),
            message: format!("Текст не подходит для TeraTTS: {detail}"),
        },
        teratts::Error::Synthesis(detail) => TtsError::Ttsd {
            code: "synthesis_failed".to_string(),
            message: format!("Ошибка синтеза TeraTTS: {detail}"),
        },
        teratts::Error::Cancelled => TtsError::Ttsd {
            code: "teratts_cancelled".to_string(),
            message: "Синтез отменён.".to_string(),
        },
    }
}

/// Number of synthesized audio blocks kept between the synthesis and encoder
/// threads. Each block is one chunk's audio (or a pause), so four slots keep
/// memory at a few MB even for a two-hour article.
const ENCODER_QUEUE_BLOCKS: usize = 4;

/// Map engine word timestamps (offsets in the synthesized text) back to
/// original-text offsets through the pipeline char mapping.
fn map_timestamps(
    engine_ts: Vec<TimedWord>,
    char_mapping: Option<&[CharMappingEntry]>,
) -> Vec<WordTimestamp> {
    engine_ts
        .into_iter()
        .map(|word| WordTimestamp {
            word: word.word,
            start: word.start,
            end: word.end,
            original_pos: match char_mapping {
                Some(spans) => map_via_spans(spans, word.start_char, word.end_char),
                None => (word.start_char, word.end_char),
            },
        })
        .collect()
}

#[async_trait]
impl TtsEngine for TeraTtsEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::TeraTts
    }

    async fn model_info(&self, _voice: &str) -> Option<ModelInfo> {
        Self::bundle_model_info(&self.bundle_dir)
    }

    async fn text_readability(&self, text: String) -> TextReadability {
        let Some(engine) = self.loaded.read().await.clone() else {
            return TextReadability::Unknown;
        };
        tokio::task::spawn_blocking(move || {
            let engine = engine.lock();
            teratts::Engine::text_readability(&engine, &text)
        })
        .await
        .unwrap_or(TextReadability::Unknown)
    }

    async fn warmup(&self) -> Result<(), TtsError> {
        let _ = self.ensure_loaded().await?;
        Ok(())
    }

    async fn spawn_initial_warmup(&self) {
        let bundle_dir = self.bundle_dir.clone();
        let emitter = Arc::clone(&self.emitter);
        let slot = Arc::clone(&self.loaded);
        let load_lock = Arc::clone(&self.load_lock);

        tokio::spawn(async move {
            (emitter)("model_loading", json!({ "engine": "teratts" }));

            match TeraTtsEngine::load_single_flight(&bundle_dir, &slot, &load_lock).await {
                Ok(_) => {
                    info!(target: "tts::teratts", "warmup complete");
                    (emitter)("model_loaded", json!({ "engine": "teratts" }));
                }
                Err(err) => {
                    warn!(target: "tts::teratts", "warmup load failed: {err}");
                    let message = match &err {
                        TtsError::Ttsd { code, message } if code == "bundle_not_installed" => {
                            message.clone()
                        }
                        other => other.to_string(),
                    };
                    (emitter)(
                        "model_error",
                        json!({ "engine": "teratts", "message": message }),
                    );
                }
            }
        });
    }

    async fn synthesize(
        &self,
        text: String,
        voice: String,
        sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
    ) -> Result<SynthesizeOutput, TtsError> {
        self.run_synthesis(
            text,
            Vec::new(),
            voice,
            sample_rate,
            out_wav,
            char_mapping,
            ProgressSink::silent(),
        )
        .await
    }

    async fn synthesize_spans(
        &self,
        text: String,
        spans: Vec<Span>,
        voice: String,
        sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        self.run_synthesis(
            text,
            spans,
            voice,
            sample_rate,
            out_wav,
            char_mapping,
            progress,
        )
        .await
    }

    async fn kill_current(&self) {
        self.cancel.read().await.cancel();
    }

    async fn shutdown(&self) -> Result<(), TtsError> {
        // In-process — drop the model so ONNX Runtime releases its sessions
        // (and the accentizer's ~3M entries). The next `warmup` reloads.
        let mut guard = self.loaded.write().await;
        *guard = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_mapping_keeps_the_codes_stable() {
        let cases = [
            (
                teratts::Error::BundleNotInstalled(PathBuf::from("/b")),
                "bundle_not_installed",
            ),
            (
                teratts::Error::BundleIncompatible {
                    found: 2,
                    expected: 1,
                },
                "bundle_incompatible",
            ),
            (
                teratts::Error::BundleCorrupt("bad".into()),
                "bundle_corrupt",
            ),
            (
                teratts::Error::VoiceUnknown {
                    voice: "ru_m9".into(),
                    available: "ru_m5".into(),
                },
                "voice_unknown",
            ),
            (
                teratts::Error::InvalidText("tag".into()),
                "text_invalid_tags",
            ),
            (teratts::Error::Synthesis("ort".into()), "synthesis_failed"),
            (teratts::Error::Cancelled, "teratts_cancelled"),
        ];
        for (error, expected) in cases {
            let mapped = map_error(error);
            match mapped {
                TtsError::Ttsd { code, message } => {
                    assert_eq!(code, expected);
                    assert!(!message.is_empty());
                }
                other => panic!("unexpected variant: {other:?}"),
            }
        }
    }
    #[test]
    fn shared_timed_words_map_back_to_original_offsets() {
        let word = TimedWord {
            word: "ёж".to_string(),
            start: 0.0,
            end: 0.4,
            start_char: 0,
            end_char: 2,
        };
        let spans = [CharMappingEntry {
            norm_start: 0,
            norm_end: 2,
            orig_start: 10,
            orig_end: 13,
        }];
        let mapped = map_timestamps(vec![word], Some(&spans));
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].original_pos, (10, 13));
        assert!((mapped[0].end - 0.4).abs() < f64::EPSILON);
    }
}
