//! `silero-native`-backed [`TtsEngine`] implementation.
//!
//! Loads the pre-exported ONNX bundle from `bundle_dir` (see
//! `silero-native/src/bundle.rs` for the manifest format) and runs Silero v5
//! inference fully in-process — no Python sidecar. Model load and synthesis
//! are synchronous CPU work, so both run in `spawn_blocking`, same as the
//! Piper engine.
//!
//! ## Failure mapping
//! - bundle missing on disk → `TtsError::Ttsd { code: "bundle_not_installed", … }`
//! - bundle corrupt / incompatible → `bundle_corrupt` / `bundle_incompatible`
//! - unknown speaker or unusable text → `voice_unknown` / `text_invalid_tags`
//! - inference failure → `synthesis_failed`; cancellation → `silero_cancelled`
//! - WAV write failure → `TtsError::Ipc(io::Error)`
//!
//! ## Word timestamps
//! The engine derives timestamps from the model's `dur_hat` output (exact
//! per-symbol frame durations); their `original_pos` are char offsets into
//! the text it synthesized (after stripping unsupported markup). The app
//! pipeline never emits `[[...]]` / SSML markup, so those offsets line up
//! with the normalized text; we then map them back to original-text offsets
//! through the pipeline `char_mapping` with the same span-merge logic ttsd
//! uses (`tts::map_via_spans`). When markup *is* present the positions
//! degrade to an approximation — the same class of drift the ttsd path has.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::json;
use silero_native::{Error as EngineError, SileroNative};
use tokio::sync::{Mutex, RwLock};
use tracing::{info, warn};
use tts_contract::TextReadability;

use crate::tts::engine::{EngineKind, TtsEngine};
use crate::tts::map_via_spans;
use crate::tts::supervisor::Emitter;
use crate::tts::{
    CharMappingEntry, ModelInfo, ProgressSink, SynthesisStage, SynthesizeOutput, TtsError,
    WordTimestamp,
};

/// In-process Silero v5 engine (ONNX Runtime, no Python).
pub struct SileroNativeEngine {
    bundle_dir: PathBuf,
    /// Loaded model — behind `Arc<RwLock<...>>` so the detached
    /// `spawn_initial_warmup` task can install it without holding a borrow
    /// of `&self`. `None` until the first successful load.
    loaded: Arc<RwLock<Option<Arc<SileroNative>>>>,
    /// Serializes model loads: without it, concurrent `synthesize` /
    /// warmup callers on a cold engine each pay for their own load
    /// (~230 MB transient double-load).
    load_lock: Arc<Mutex<()>>,
    /// Frontend event emitter.
    emitter: Emitter,
}

/// User-facing explanation (Russian) for a missing model bundle. Shared by
/// the load path and the warmup path so both say the same thing.
fn bundle_missing_message(bundle_dir: &std::path::Path) -> String {
    format!(
        "Бандл моделей Silero не скачан ({}). \
         Скачайте его в настройках (движок «Silero (нативный)»).",
        bundle_dir.display()
    )
}

impl SileroNativeEngine {
    /// Build a new engine. No I/O — the model is loaded lazily on first
    /// `warmup` / `synthesize`.
    pub fn new(bundle_dir: PathBuf, emitter: Emitter) -> Self {
        Self {
            bundle_dir,
            loaded: Arc::new(RwLock::new(None)),
            load_lock: Arc::new(Mutex::new(())),
            emitter,
        }
    }

    /// Whether the bundle directory looks loadable (manifest present). The
    /// full manifest + per-file probe lives in `tts::availability`; here we
    /// only need a cheap gate before paying for `SileroNative::load`.
    fn bundle_present(bundle_dir: &std::path::Path) -> bool {
        bundle_dir.join("manifest.json").exists()
    }

    /// Load the model unless already loaded. Single-flighted by
    /// `load_lock`: the first caller loads, concurrent callers wait and then
    /// observe the filled slot. Shared by `ensure_loaded` and
    /// `spawn_initial_warmup` so both walk the same path.
    async fn load_single_flight(
        bundle_dir: &std::path::Path,
        loaded: &RwLock<Option<Arc<SileroNative>>>,
        load_lock: &Mutex<()>,
    ) -> Result<Arc<SileroNative>, TtsError> {
        {
            let guard = loaded.read().await;
            if let Some(engine) = guard.as_ref() {
                return Ok(Arc::clone(engine));
            }
        }

        let _single = load_lock.lock().await;
        // A competitor may have filled the slot while we waited.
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
        // The chunk limit is the engine's own planning data, so the bound lives
        // next to the model code instead of being re-declared here.
        let chunk_limit = silero_native::profile::CHUNK
            .char_limit()
            // A seconds-based limit would need a duration estimate before the text
            // could be cut; the shipping profile declares characters, and a
            // profile that silently fell back to a constant would split by a
            // number no profile declared.
            .expect("the Silero profile declares a codepoint chunk limit");
        let engine = tokio::task::spawn_blocking(move || SileroNative::load(&dir, chunk_limit))
            .await
            .map_err(|e| TtsError::Ttsd {
                code: "silero_native_load_panic".to_string(),
                message: format!("silero-native load task panicked: {e}"),
            })?
            .map_err(map_error)?;

        let engine = Arc::new(engine);
        let mut guard = loaded.write().await;
        *guard = Some(Arc::clone(&engine));
        info!(target: "tts::silero_native", "model bundle loaded");
        Ok(engine)
    }

    /// Load the model unless already loaded.
    async fn ensure_loaded(&self) -> Result<Arc<SileroNative>, TtsError> {
        Self::load_single_flight(&self.bundle_dir, &self.loaded, &self.load_lock).await
    }

    /// Reads the bundle manifest for the generation-params snapshot. The
    /// bundle identity is voice-independent. Best-effort: any read/parse
    /// failure — or a manifest without the main model file — yields `None`
    /// rather than blocking synthesis or guessing a value.
    fn bundle_model_info(bundle_dir: &std::path::Path) -> Option<ModelInfo> {
        let manifest = silero_native::bundle::Manifest::load(bundle_dir).ok()?;
        let sha256 = manifest
            .files
            .iter()
            .find(|f| f.path == silero_native::bundle::TTS_MAIN)
            .map(|f| f.sha256.clone());
        let install = crate::tts::model_lifecycle::read_install_record(bundle_dir);
        Some(ModelInfo {
            name: manifest.model_id.clone(),
            sha256,
            bundle_version: install.map(|r| r.bundle_version),
            model_id: Some(manifest.model_id),
            upstream_revision: None,
        })
    }

    /// Shared synthesis path for the plain and span-aware entry points. The
    /// progress callback reports finished chunks to the queue card; a caller
    /// with no card passes [`ProgressSink::silent`].
    async fn run_synthesis(
        &self,
        text: String,
        voice: String,
        sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        let engine = self.ensure_loaded().await?;
        let progress_for_blocking = progress.clone();

        let result = tokio::task::spawn_blocking(move || {
            engine.synthesize_with_progress(&text, &voice, sample_rate, &mut |done, total| {
                progress_for_blocking.report(SynthesisStage::Synthesizing, done, total);
            })
        })
        .await
        .map_err(|e| TtsError::Ttsd {
            code: "silero_native_synthesis_panic".to_string(),
            message: format!("synthesis task panicked: {e}"),
        })?
        .map_err(map_error)?;

        let out_path = PathBuf::from(&out_wav);
        if let Some(parent) = out_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(TtsError::Ipc)?;
        }
        tokio::fs::write(&out_path, &result.wav)
            .await
            .map_err(TtsError::Ipc)?;

        let timestamps = map_timestamps(result.timestamps, char_mapping.as_deref());

        Ok(SynthesizeOutput {
            timestamps,
            duration_sec: result.duration_sec as f64,
            ..Default::default()
        })
    }
}

/// Map a crate error to the user-facing code/message pair. One mapper for
/// load and synthesis: the variants are disjoint, and a second table would
/// drift.
fn map_error(e: EngineError) -> TtsError {
    match e {
        EngineError::BundleNotInstalled(dir) => TtsError::Ttsd {
            code: "bundle_not_installed".to_string(),
            message: bundle_missing_message(&dir),
        },
        EngineError::BundleIncompatible { found, expected } => TtsError::Ttsd {
            code: "bundle_incompatible".to_string(),
            message: format!(
                "Бандл Silero формата {found} не поддерживается этой версией \
                 (нужен формат {expected}). Обновите приложение или перекачайте бандл."
            ),
        },
        EngineError::BundleCorrupt(detail) => TtsError::Ttsd {
            code: "bundle_corrupt".to_string(),
            message: format!("Бандл Silero повреждён: {detail}. Перекачайте его в настройках."),
        },
        EngineError::VoiceUnknown { voice, available } => TtsError::Ttsd {
            code: "voice_unknown".to_string(),
            message: format!("Голос «{voice}» не найден. Доступны: {available}."),
        },
        EngineError::InvalidText(detail) => TtsError::Ttsd {
            code: "text_invalid_tags".to_string(),
            message: format!("Текст не подходит для Silero: {detail}"),
        },
        EngineError::Synthesis(detail) => TtsError::Ttsd {
            code: "synthesis_failed".to_string(),
            message: format!("Ошибка синтеза Silero: {detail}"),
        },
        EngineError::Cancelled => TtsError::Ttsd {
            code: "silero_cancelled".to_string(),
            message: "Синтез отменён.".to_string(),
        },
    }
}

/// Map engine word timestamps (offsets in the synthesized text) back to
/// original-text offsets through the pipeline char mapping — the ttsd
/// contract (`_map_via_spans` in `ttsd/timestamps.py`).
fn map_timestamps(
    engine_ts: Vec<silero_native::WordTimestamp>,
    char_mapping: Option<&[CharMappingEntry]>,
) -> Vec<WordTimestamp> {
    engine_ts
        .into_iter()
        .map(|w| WordTimestamp {
            word: w.word,
            start: w.start as f64,
            end: w.end as f64,
            original_pos: match char_mapping {
                Some(spans) => map_via_spans(spans, w.original_pos.0, w.original_pos.1),
                None => w.original_pos,
            },
        })
        .collect()
}

#[async_trait]
impl TtsEngine for SileroNativeEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::SileroNative
    }

    async fn model_info(&self, _voice: &str) -> Option<ModelInfo> {
        Self::bundle_model_info(&self.bundle_dir)
    }

    async fn text_readability(&self, text: String) -> TextReadability {
        let Some(engine) = self.loaded.read().await.clone() else {
            return TextReadability::Unknown;
        };
        tts_engine::StreamingEngine::text_readability(&*engine, &text)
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
            (emitter)("model_loading", json!({ "engine": "silero_native" }));

            match SileroNativeEngine::load_single_flight(&bundle_dir, &slot, &load_lock).await {
                Ok(_) => {
                    info!(target: "tts::silero_native", "warmup complete");
                    (emitter)("model_loaded", json!({ "engine": "silero_native" }));
                }
                Err(err) => {
                    warn!(target: "tts::silero_native", "warmup load failed: {err}");
                    // Keep the user-facing payload as the bare Russian
                    // message for a missing bundle (no error-code prefix).
                    let message = match &err {
                        TtsError::Ttsd { code, message } if code == "bundle_not_installed" => {
                            message.clone()
                        }
                        other => other.to_string(),
                    };
                    (emitter)(
                        "model_error",
                        json!({ "engine": "silero_native", "message": message }),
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

    async fn shutdown(&self) -> Result<(), TtsError> {
        // In-process — drop the model so onnxruntime releases its sessions.
        // The next `warmup` will reload.
        let mut guard = self.loaded.write().await;
        *guard = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::supervisor::test_helpers::recording_emitter;

    #[test]
    fn error_mapping_pins_the_wire_codes() {
        let cases = [
            (
                EngineError::BundleNotInstalled(std::path::PathBuf::from("/bundle")),
                "bundle_not_installed",
            ),
            (
                EngineError::BundleCorrupt("sha256 mismatch".into()),
                "bundle_corrupt",
            ),
            (
                EngineError::BundleIncompatible {
                    found: 2,
                    expected: 1,
                },
                "bundle_incompatible",
            ),
            (
                EngineError::VoiceUnknown {
                    voice: "nobody".into(),
                    available: "xenia".into(),
                },
                "voice_unknown",
            ),
            (
                EngineError::InvalidText("no speakable content".into()),
                "text_invalid_tags",
            ),
            (
                EngineError::Synthesis("ort failed".into()),
                "synthesis_failed",
            ),
            (EngineError::Cancelled, "silero_cancelled"),
        ];
        for (error, expected) in cases {
            let TtsError::Ttsd { code, message } = map_error(error) else {
                panic!("expected a Ttsd error with code {expected}")
            };
            assert_eq!(code, expected);
            assert!(
                message.contains(|c: char| c.is_alphabetic()),
                "{expected}: empty message"
            );
        }
        // The leak the single mapper replaces: an untranslated English detail
        // on the Russian UI.
        let TtsError::Ttsd { message, .. } = map_error(EngineError::BundleCorrupt("x".into()))
        else {
            unreachable!()
        };
        assert!(message.starts_with("Бандл Silero повреждён"), "{message}");
    }

    fn engine_at(dir: &std::path::Path) -> SileroNativeEngine {
        let (emitter, _) = recording_emitter();
        SileroNativeEngine::new(dir.to_path_buf(), emitter)
    }

    #[tokio::test]
    async fn synthesize_without_bundle_is_bundle_not_installed() {
        let dir = tempfile::TempDir::new().unwrap();
        let engine = engine_at(dir.path());
        let err = engine
            .synthesize(
                "привет".to_string(),
                "xenia".to_string(),
                24000,
                dir.path().join("out.wav").to_string_lossy().into_owned(),
                None,
            )
            .await
            .unwrap_err();
        match err {
            TtsError::Ttsd { code, message } => {
                assert_eq!(code, "bundle_not_installed");
                // User-facing errors must be Russian.
                assert!(
                    message.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')),
                    "message should be Russian: {message}"
                );
            }
            other => panic!("expected bundle_not_installed, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn concurrent_cold_loads_are_single_flighted() {
        // Without a real bundle every caller fails with bundle_not_installed;
        // what this pins is that N concurrent cold-load attempts complete
        // (no deadlock on the load lock) and all see the same error.
        let dir = tempfile::TempDir::new().unwrap();
        let engine = Arc::new(engine_at(dir.path()));
        let mut handles = Vec::new();
        for _ in 0..8 {
            let engine = Arc::clone(&engine);
            handles.push(tokio::spawn(async move { engine.ensure_loaded().await }));
        }
        for h in handles {
            let err = match h.await.unwrap() {
                Ok(_) => panic!("cold load without a bundle must fail"),
                Err(err) => err,
            };
            match err {
                TtsError::Ttsd { code, .. } => assert_eq!(code, "bundle_not_installed"),
                other => panic!("expected bundle_not_installed, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn warmup_without_bundle_emits_model_error() {
        let dir = tempfile::TempDir::new().unwrap();
        let (emitter, log) = recording_emitter();
        let engine = SileroNativeEngine::new(dir.path().to_path_buf(), emitter);
        engine.spawn_initial_warmup().await;
        // Wait for the detached warmup task to finish its (failing) load.
        for _ in 0..100 {
            if log.lock().unwrap().iter().any(|(n, _)| n == "model_error") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let log = log.lock().unwrap();
        let names: Vec<&str> = log.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"model_loading"));
        assert!(names.contains(&"model_error"));
        assert!(!names.contains(&"model_loaded"));
        let (_, payload) = log.iter().find(|(n, _)| n == "model_error").unwrap();
        assert_eq!(payload["engine"], "silero_native");
        // The missing-bundle payload must be the bare Russian message — no
        // "ttsd error [code]:" prefix (user-facing string).
        let message = payload["message"].as_str().unwrap();
        assert!(
            message.starts_with("Бандл моделей Silero"),
            "unexpected message: {message}"
        );
        assert!(!message.contains("ttsd error ["), "prefixed: {message}");
    }

    #[test]
    fn map_timestamps_applies_char_mapping() {
        // Normalized "эй пи ай" (8 chars) came from original "API" (3 chars).
        let spans = vec![CharMappingEntry {
            norm_start: 0,
            norm_end: 8,
            orig_start: 0,
            orig_end: 3,
        }];
        let engine_ts = vec![
            silero_native::WordTimestamp {
                word: "эй".to_string(),
                start: 0.0,
                end: 0.3,
                original_pos: (0, 2),
            },
            silero_native::WordTimestamp {
                word: "пи".to_string(),
                start: 0.3,
                end: 0.6,
                original_pos: (3, 5),
            },
        ];
        let mapped = map_timestamps(engine_ts, Some(&spans));
        assert_eq!(mapped.len(), 2);
        for w in &mapped {
            assert_eq!(w.original_pos, (0, 3));
        }
        assert!((mapped[1].end - 0.6).abs() < 1e-6);
    }

    #[test]
    fn map_timestamps_without_mapping_keeps_engine_offsets() {
        let engine_ts = vec![silero_native::WordTimestamp {
            word: "мир".to_string(),
            start: 0.0,
            end: 0.5,
            original_pos: (7, 10),
        }];
        let mapped = map_timestamps(engine_ts, None);
        assert_eq!(mapped[0].original_pos, (7, 10));
    }

    #[test]
    fn kind_is_silero_native() {
        let dir = tempfile::TempDir::new().unwrap();
        assert_eq!(engine_at(dir.path()).kind(), EngineKind::SileroNative);
        assert_eq!(EngineKind::SileroNative.as_str(), "silero_native");
    }

    fn write_manifest(dir: &std::path::Path, json: &str) {
        std::fs::write(dir.join("manifest.json"), json).unwrap();
    }

    #[tokio::test]
    async fn model_info_reads_bundle_manifest() {
        let dir = tempfile::TempDir::new().unwrap();
        write_manifest(
            dir.path(),
            r#"{
                "model_id": "silero_v5_ru",
                "opset": 17,
                "export_date_utc": "2026-01-01T00:00:00+00:00",
                "files": [
                    {"path": "tts_main.onnx", "size": 10, "sha256": "abc123"},
                    {"path": "istft.onnx", "size": 10, "sha256": "def456"}
                ]
            }"#,
        );
        let info = engine_at(dir.path())
            .model_info("xenia")
            .await
            .expect("manifest readable");
        assert_eq!(info.name, "silero_v5_ru");
        assert_eq!(info.sha256.as_deref(), Some("abc123"));
    }

    #[tokio::test]
    async fn model_info_without_manifest_is_none() {
        let dir = tempfile::TempDir::new().unwrap();
        assert!(engine_at(dir.path()).model_info("xenia").await.is_none());
    }

    #[tokio::test]
    async fn model_info_with_corrupt_manifest_is_none() {
        let dir = tempfile::TempDir::new().unwrap();
        write_manifest(dir.path(), "not json");
        assert!(engine_at(dir.path()).model_info("xenia").await.is_none());
    }

    #[tokio::test]
    async fn model_info_without_main_model_file_has_null_checksum() {
        let dir = tempfile::TempDir::new().unwrap();
        write_manifest(
            dir.path(),
            r#"{
                "model_id": "silero_v5_ru",
                "opset": 17,
                "export_date_utc": "2026-01-01T00:00:00+00:00",
                "files": [
                    {"path": "istft.onnx", "size": 10, "sha256": "def456"}
                ]
            }"#,
        );
        let info = engine_at(dir.path())
            .model_info("xenia")
            .await
            .expect("manifest readable");
        assert_eq!(info.name, "silero_v5_ru");
        assert_eq!(info.sha256, None);
    }
}
