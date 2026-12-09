//! `gigaedge`-backed [`TtsEngine`] implementation.
//!
//! Loads the verified ONNX bundle from `bundle_dir` and runs GigaEdge fully
//! in-process — no Python sidecar, no PyTorch. Model load and synthesis are
//! synchronous CPU work, so both run in `spawn_blocking`, same as the Piper,
//! Silero Native and TeraTTS engines.
//!
//! The crate takes the text the RuVox pipeline already normalized and applies
//! only its pronunciation stage (stress, ё, homographs, sentence splitting,
//! pauses and the acoustic alphabet). It has no language segments, no code
//! markup and one voice id from `gigaedge_voice`, so this adapter is a plain
//! one-voice mapping — unlike the TeraTTS adapter.
//!
//! ## Failure mapping
//! - bundle missing on disk → `TtsError::Ttsd { code: "bundle_not_installed", … }`
//! - bundle corrupt / incompatible / ONNX failure → `bundle_corrupt` /
//!   `bundle_incompatible` / `synthesis_failed`
//! - unknown voice → `voice_unknown`
//! - text the model cannot read (empty alphabet, bad mark) → `text_invalid`
//! - cancellation between sentences → `gigaedge_cancelled`
//! - WAV write failure → `TtsError::Ttsd { code: "synthesis_failed", … }`
//!
//! ## Cancellation
//! Every call captures a generation from an `AtomicU64`; the crate compares it
//! before every sentence and every flow / decoder window. `kill_current` bumps
//! the counter, so only the running call is cancelled and a later call cannot
//! revive it. A cancelled call returns an error and writes no WAV, which the
//! synthesis worker reports as the entry's cancellation, matching the other
//! in-process engines.
//!
//! ## Word timestamps
//! The crate derives timings from the model's duration output and reports them
//! as millisecond offsets plus a byte range in the normalized text it was
//! given. The adapter converts the range to char offsets (the pipeline's
//! `char_mapping` is char-based) and maps them back to original-text offsets
//! through `tts::map_via_spans`, the same span-merge logic ttsd, Piper,
//! silero-native and TeraTTS use.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use parking_lot::Mutex as BlockingMutex;
use serde_json::json;
use tokio::sync::{Mutex, RwLock};
use tracing::{info, warn};

use crate::tts::engine::{EngineKind, TtsEngine};
use crate::tts::map_via_spans;
use crate::tts::supervisor::Emitter;
use crate::tts::{
    CharMappingEntry, ModelInfo, ProgressSink, SynthesisStage, SynthesizeOutput, TtsError,
    WordTimestamp,
};

/// In-process GigaEdge engine (ONNX Runtime, no Python).
pub struct GigaEdgeEngine {
    bundle_dir: PathBuf,
    /// Loaded model. `synthesize` needs `&mut self`, so the engine instance
    /// sits behind a blocking mutex, and the slot is a `RwLock` so the
    /// detached `spawn_initial_warmup` task can install it without holding a
    /// borrow of `&self`. `None` until the first successful load.
    loaded: Arc<RwLock<Option<Arc<BlockingMutex<gigaedge::Engine>>>>>,
    /// Serializes model loads: without it, concurrent `synthesize` / warmup
    /// callers on a cold engine each pay for their own load (the bundle is
    /// verified and the dictionaries are parsed on every load).
    load_lock: Arc<Mutex<()>>,
    /// Bumped by `kill_current` and by every new synthesis. A call captures
    /// its own value and stops when the counter moves on, so cancelling one
    /// request cannot un-cancel another and a later call cannot revive a
    /// cancelled one.
    generation: Arc<AtomicU64>,
    /// Frontend event emitter.
    emitter: Emitter,
}

/// User-facing explanation (Russian) for a missing model bundle. Shared by
/// the load path and the warmup path so both say the same thing.
fn bundle_missing_message(bundle_dir: &Path) -> String {
    format!(
        "Бандл моделей GigaEdge не скачан ({}). \
         Скачайте его в настройках (движок «GigaEdge»).",
        bundle_dir.display()
    )
}

impl GigaEdgeEngine {
    /// Build a new engine. No I/O — the model is loaded lazily on first
    /// `warmup` / `synthesize`.
    pub fn new(bundle_dir: PathBuf, emitter: Emitter) -> Self {
        Self {
            bundle_dir,
            loaded: Arc::new(RwLock::new(None)),
            load_lock: Arc::new(Mutex::new(())),
            generation: Arc::new(AtomicU64::new(0)),
            emitter,
        }
    }

    /// Cheap gate before paying for the full bundle verification.
    fn bundle_present(bundle_dir: &Path) -> bool {
        bundle_dir.join(gigaedge::bundle::MANIFEST_NAME).exists()
    }

    /// Load the model unless already loaded. Single-flighted by `load_lock`:
    /// the first caller loads, concurrent callers wait and then observe the
    /// filled slot. Shared by `ensure_loaded` and `spawn_initial_warmup` so
    /// both walk the same path.
    async fn load_single_flight(
        bundle_dir: &Path,
        loaded: &RwLock<Option<Arc<BlockingMutex<gigaedge::Engine>>>>,
        load_lock: &Mutex<()>,
    ) -> Result<Arc<BlockingMutex<gigaedge::Engine>>, TtsError> {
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
        let engine = tokio::task::spawn_blocking(move || gigaedge::Engine::load(&dir))
            .await
            .map_err(|e| TtsError::Ttsd {
                code: "synthesis_failed".to_string(),
                message: format!("загрузка GigaEdge прервана: {e}"),
            })?
            .map_err(map_error)?;

        let engine = Arc::new(BlockingMutex::new(engine));
        let mut guard = loaded.write().await;
        *guard = Some(Arc::clone(&engine));
        info!(target: "tts::gigaedge", "model bundle loaded");
        Ok(engine)
    }

    async fn ensure_loaded(&self) -> Result<Arc<BlockingMutex<gigaedge::Engine>>, TtsError> {
        Self::load_single_flight(&self.bundle_dir, &self.loaded, &self.load_lock).await
    }

    /// Reads the bundle manifest for the generation-params snapshot. The
    /// bundle identity is voice-independent. Best-effort and manifest-only —
    /// no file is hashed on the synthesis path: a read/parse failure yields
    /// `None` rather than blocking synthesis or guessing a value.
    fn bundle_model_info(bundle_dir: &Path) -> Option<ModelInfo> {
        let manifest = gigaedge::bundle::Manifest::load(bundle_dir).ok()?;
        Some(ModelInfo {
            name: "GigaEdge TTS".to_string(),
            sha256: None,
            bundle_version: Some(manifest.bundle_version.to_string()),
            model_id: Some(manifest.model_id),
            upstream_revision: Some(manifest.upstream_revision),
        })
    }

    /// Shared synthesis path for the plain and span-aware entry points.
    async fn run_synthesis(
        &self,
        text: String,
        voice: String,
        _sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        let engine = self.ensure_loaded().await?;

        // A new call starts a new generation; `kill_current` bumps the counter
        // and the crate stops before the next sentence or window.
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let current = Arc::clone(&self.generation);

        progress.report(SynthesisStage::Synthesizing, 0, 1);
        let (timestamps, duration_sec, audio) = tokio::task::spawn_blocking(move || {
            let synthesis = {
                let mut engine = engine.lock();
                engine.synthesize(&text, &voice, &|| {
                    current.load(Ordering::SeqCst) != generation
                })
            }
            .map_err(map_error)?;

            let staged_path = PathBuf::from(&out_wav);
            if let Some(parent) = staged_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| TtsError::Ttsd {
                    code: "synthesis_failed".to_string(),
                    message: format!("не удалось создать каталог аудио: {e}"),
                })?;
            }

            // The engine returns the whole phrase at once; write the WAV and
            // only then encode. The WAV stays a valid recording even when the
            // encode fails (the command publishes it as the fallback).
            if let Err(error) = write_wav(&staged_path, synthesis.sample_rate, &synthesis.samples) {
                let _ = std::fs::remove_file(&staged_path);
                return Err(error);
            }
            let audio = encode_opus(&staged_path, synthesis.sample_rate, &synthesis.samples);
            progress.report(SynthesisStage::Synthesizing, 1, 1);

            let duration_sec = if synthesis.sample_rate == 0 {
                0.0
            } else {
                synthesis.samples.len() as f64 / f64::from(synthesis.sample_rate)
            };
            let timestamps = map_timestamps(synthesis.words, &text, char_mapping.as_deref());
            Ok::<_, TtsError>((timestamps, duration_sec, audio))
        })
        .await
        .map_err(|e| TtsError::Ttsd {
            code: "synthesis_failed".to_string(),
            message: format!("задача синтеза GigaEdge прервана: {e}"),
        })??;

        Ok(SynthesizeOutput {
            timestamps,
            duration_sec,
            audio,
        })
    }
}

/// Write a mono PCM16 WAV of the engine's samples.
fn write_wav(staged_path: &Path, sample_rate: u32, samples: &[f32]) -> Result<(), TtsError> {
    let mut wav = hound::WavWriter::create(
        staged_path,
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
    for &sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        wav.write_sample(value).map_err(|e| TtsError::Ttsd {
            code: "synthesis_failed".to_string(),
            message: format!("не удалось записать WAV: {e}"),
        })?;
    }
    wav.finalize().map_err(|e| TtsError::Ttsd {
        code: "synthesis_failed".to_string(),
        message: format!("не удалось записать WAV: {e}"),
    })
}

/// Encode the finished samples to a `.opus.part` next to the staged WAV.
///
/// A failed encode is not a synthesis failure: the command keeps the WAV as
/// the recording (`WavFallback`) and the run still succeeds.
fn encode_opus(staged_path: &Path, sample_rate: u32, samples: &[f32]) -> crate::tts::AudioOutcome {
    let part_path = crate::audio::opus_part_path_for(staged_path);
    let encoded =
        crate::audio::OpusStreamEncoder::new(&part_path, sample_rate).and_then(|mut stream| {
            stream.push(samples)?;
            stream.finish()
        });
    match encoded {
        Ok(()) => crate::tts::AudioOutcome::Encoded(part_path),
        Err(e) => {
            warn!("gigaedge opus encode failed, keeping wav: {e}");
            let _ = std::fs::remove_file(&part_path);
            crate::tts::AudioOutcome::WavFallback
        }
    }
}

/// Map a crate error to the user-facing code/message pair. One mapper for
/// load and synthesis: the variants are disjoint, and a second table would
/// drift.
fn map_error(e: gigaedge::Error) -> TtsError {
    match e {
        gigaedge::Error::BundleNotInstalled(dir) => TtsError::Ttsd {
            code: "bundle_not_installed".to_string(),
            message: bundle_missing_message(&dir),
        },
        gigaedge::Error::BundleIncompatible { found, expected } => TtsError::Ttsd {
            code: "bundle_incompatible".to_string(),
            message: format!(
                "Бандл GigaEdge формата {found} не поддерживается этой версией \
                 (нужен формат {expected}). Обновите приложение или перекачайте бандл."
            ),
        },
        gigaedge::Error::BundleCorrupt(detail) => TtsError::Ttsd {
            code: "bundle_corrupt".to_string(),
            message: format!("Бандл GigaEdge повреждён: {detail}. Перекачайте его в настройках."),
        },
        gigaedge::Error::VoiceUnknown { voice, available } => TtsError::Ttsd {
            code: "voice_unknown".to_string(),
            message: format!("Голос «{voice}» не найден. Доступны: {available}."),
        },
        gigaedge::Error::InvalidText(detail) => TtsError::Ttsd {
            code: "text_invalid".to_string(),
            message: format!("Текст не подходит для GigaEdge: {detail}"),
        },
        gigaedge::Error::Synthesis(detail) => TtsError::Ttsd {
            code: "synthesis_failed".to_string(),
            message: format!("Ошибка синтеза GigaEdge: {detail}"),
        },
        gigaedge::Error::Cancelled => TtsError::Ttsd {
            code: "gigaedge_cancelled".to_string(),
            message: "Синтез отменён.".to_string(),
        },
    }
}

/// Char-offset lookup table for a text: the byte offset of every char start
/// plus one sentinel at `text.len()`.
fn char_offsets(text: &str) -> Vec<usize> {
    let mut offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    offsets.push(text.len());
    offsets
}

/// Char index of a byte offset that the engine guarantees to sit on a char
/// boundary. A non-boundary offset (never produced in practice) floors to the
/// char that contains it instead of panicking.
fn char_index(offsets: &[usize], byte: usize) -> usize {
    offsets
        .partition_point(|&start| start <= byte)
        .saturating_sub(1)
}

/// Map engine word timings (byte ranges in the synthesized text) back to
/// original-text offsets through the pipeline char mapping.
fn map_timestamps(
    engine_ts: Vec<gigaedge::WordTiming>,
    text: &str,
    char_mapping: Option<&[CharMappingEntry]>,
) -> Vec<WordTimestamp> {
    let offsets = char_offsets(text);
    engine_ts
        .into_iter()
        .map(|word| {
            let start_char = char_index(&offsets, word.source.begin);
            let end_char = char_index(&offsets, word.source.begin + word.source.size);
            WordTimestamp {
                word: word.text,
                start: f64::from(word.start_ms) / 1000.0,
                end: f64::from(word.end_ms) / 1000.0,
                original_pos: match char_mapping {
                    Some(spans) => map_via_spans(spans, start_char, end_char),
                    None => (start_char, end_char),
                },
            }
        })
        .collect()
}

#[async_trait]
impl TtsEngine for GigaEdgeEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::GigaEdge
    }

    async fn model_info(&self, _voice: &str) -> Option<ModelInfo> {
        let bundle_dir = self.bundle_dir.clone();
        tokio::task::spawn_blocking(move || Self::bundle_model_info(&bundle_dir))
            .await
            .ok()
            .flatten()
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
            (emitter)("model_loading", json!({ "engine": "gigaedge" }));

            match GigaEdgeEngine::load_single_flight(&bundle_dir, &slot, &load_lock).await {
                Ok(_) => {
                    info!(target: "tts::gigaedge", "warmup complete");
                    (emitter)("model_loaded", json!({ "engine": "gigaedge" }));
                }
                Err(err) => {
                    warn!(target: "tts::gigaedge", "warmup load failed: {err}");
                    let message = match &err {
                        TtsError::Ttsd { code, message } if code == "bundle_not_installed" => {
                            message.clone()
                        }
                        other => other.to_string(),
                    };
                    (emitter)(
                        "model_error",
                        json!({ "engine": "gigaedge", "message": message }),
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
        _spans: Vec<crate::pipeline::Span>,
        voice: String,
        sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        self.run_synthesis(text, voice, sample_rate, out_wav, char_mapping, progress)
            .await
    }

    async fn kill_current(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    async fn shutdown(&self) -> Result<(), TtsError> {
        // In-process — drop the model so ONNX Runtime releases its sessions.
        // The next `warmup` reloads.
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
                gigaedge::Error::BundleNotInstalled(PathBuf::from("/bundle")),
                "bundle_not_installed",
            ),
            (
                gigaedge::Error::BundleIncompatible {
                    found: 2,
                    expected: 1,
                },
                "bundle_incompatible",
            ),
            (
                gigaedge::Error::BundleCorrupt("bad".into()),
                "bundle_corrupt",
            ),
            (
                gigaedge::Error::VoiceUnknown {
                    voice: "voice_3".into(),
                    available: "voice_1, voice_2".into(),
                },
                "voice_unknown",
            ),
            (
                gigaedge::Error::InvalidText("empty alphabet".into()),
                "text_invalid",
            ),
            (gigaedge::Error::Synthesis("ort".into()), "synthesis_failed"),
            (gigaedge::Error::Cancelled, "gigaedge_cancelled"),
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
    fn missing_bundle_message_names_the_directory_and_settings() {
        let message = map_error(gigaedge::Error::BundleNotInstalled(PathBuf::from(
            "/data/ge",
        )));
        match message {
            TtsError::Ttsd { code, message } => {
                assert_eq!(code, "bundle_not_installed");
                assert!(message.contains("/data/ge"), "{message}");
                assert!(message.contains("настройках"), "{message}");
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn timings_map_to_char_offsets_and_original_spans() {
        // "ёж" occupies bytes 0..4, "мир" bytes 5..11: a multibyte first word
        // proves the byte→char conversion, the spans prove the mapping back.
        let text = "ёж мир";
        let words = vec![
            gigaedge::WordTiming {
                text: "ёж".to_string(),
                source: gigaedge::text::TextRange::new(0, 4),
                start_ms: 0,
                end_ms: 400,
            },
            gigaedge::WordTiming {
                text: "мир".to_string(),
                source: gigaedge::text::TextRange::new(5, 6),
                start_ms: 400,
                end_ms: 900,
            },
        ];
        let spans = [
            CharMappingEntry {
                norm_start: 0,
                norm_end: 2,
                orig_start: 10,
                orig_end: 13,
            },
            CharMappingEntry {
                norm_start: 3,
                norm_end: 6,
                orig_start: 20,
                orig_end: 23,
            },
        ];

        let mapped = map_timestamps(words, text, Some(&spans));
        assert_eq!(mapped.len(), 2);
        assert_eq!(mapped[0].word, "ёж");
        assert!((mapped[0].start - 0.0).abs() < f64::EPSILON);
        assert!((mapped[0].end - 0.4).abs() < f64::EPSILON);
        assert_eq!(mapped[0].original_pos, (10, 13));
        assert_eq!(mapped[1].original_pos, (20, 23));
    }

    #[test]
    fn timings_without_a_mapping_keep_normalized_offsets() {
        let text = "привет мир";
        let words = vec![gigaedge::WordTiming {
            text: "привет".to_string(),
            source: gigaedge::text::TextRange::new(0, 12),
            start_ms: 0,
            end_ms: 500,
        }];

        let mapped = map_timestamps(words, text, None);
        assert_eq!(mapped[0].original_pos, (0, 6));
    }

    #[test]
    fn write_wav_round_trips_the_spec_and_clamps() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let path = dir.path().join("out.wav");
        write_wav(&path, 24_000, &[-2.0, 0.0, 0.5, 2.0]).expect("write");
        let reader = hound::WavReader::open(&path).expect("open");
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, 24_000);
        assert_eq!(reader.spec().bits_per_sample, 16);
        let samples: Vec<i16> = reader.into_samples::<i16>().map(|s| s.unwrap()).collect();
        assert_eq!(samples, vec![-32767, 0, 16384, 32767]);
    }

    #[test]
    fn a_failed_opus_encode_keeps_the_wav() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let wav = dir.path().join("out.wav");
        std::fs::write(&wav, b"wav").expect("write");
        // A directory where the part file belongs makes the encoder fail.
        let part = crate::audio::opus_part_path_for(&wav);
        std::fs::create_dir(&part).expect("part dir");
        let outcome = encode_opus(&wav, 24_000, &[0.0; 480]);
        assert!(matches!(outcome, crate::tts::AudioOutcome::WavFallback));
        assert!(wav.exists(), "the WAV stays the fallback recording");
    }

    #[test]
    fn char_index_floors_a_mid_character_byte() {
        let offsets = char_offsets("ёж мир");
        assert_eq!(offsets, vec![0, 2, 4, 5, 7, 9, 11]);
        assert_eq!(char_index(&offsets, 0), 0);
        // Offsets inside a multi-byte character floor to its start.
        assert_eq!(char_index(&offsets, 1), 0);
        assert_eq!(char_index(&offsets, 3), 1);
        // The text length maps to the exclusive end index.
        assert_eq!(char_index(&offsets, 11), 6);
    }
}
