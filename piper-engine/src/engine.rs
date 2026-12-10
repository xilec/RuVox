//! Voice bundle loading, single-chunk inference and the streaming contract.
//!
//! A voice bundle is one directory holding the `.onnx` VITS model, its
//! `.onnx.json` config and the `manifest.json` integrity record. [`PiperEngine`]
//! verifies the manifest (G11) before any ONNX session opens, then builds the
//! session by hand instead of `Piper::new` to disable ONNX Runtime's
//! memory-pattern cache: chunked synthesis feeds the model a different
//! (chunk-length) shape almost every call, so the cache grows to ~200 MB over a
//! long synthesis (`piper_variable_shape_memory_probe`: plateau ~1.0 GB with
//! patterns versus ~0.8 GB without). Patterns only pay off when the same shape
//! recurs, which rarely happens across variable-length chunks.
//!
//! piper-rs synthesizes through `&mut self` (the session is mutated during
//! `create`), so the handle lives behind a mutex and the engine stays
//! `Send + Sync` — the contract requires `Send`, a host that runs synthesis on
//! a worker thread gets `Sync` for free.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use ort::session::Session;
use piper_rs::{ModelConfig, Piper};
use tracing::info;
use tts_contract::TextProfile;
use tts_engine::{CancelToken, Error, SampleRate, StreamingEngine, Summary, SynthesisInput, Voice};

use crate::chunked;
use crate::manifest::Manifest;
use crate::profile::{CHUNK, PROFILE};

/// VITS `length_scale` applied at synthesis time.
///
/// The voice configs ship `length_scale: 1.0`, which sounds slow on Russian
/// voices; 0.8 cuts the audio length by ~20 % while keeping natural prosody —
/// it changes the model's own duration prediction, not a post-process resample.
const LENGTH_SCALE: f32 = 0.8;

/// A loaded Piper voice with the shared streaming contract over it.
pub struct PiperEngine {
    /// Voice id: the bundle directory name, and the id hosts pass back.
    voice_id: String,
    /// The bundle directory the voice was loaded from.
    bundle_dir: PathBuf,
    piper: Mutex<Piper>,
    /// Per-voice tuning read from the `.onnx.json` config.
    noise_scale: f32,
    noise_w: f32,
    /// The voice's fixed output rate; the contract makes it immutable.
    contract_rate: SampleRate,
    contract_voices: Vec<Voice>,
}

impl PiperEngine {
    /// Load and verify one voice bundle from `bundle_dir`.
    ///
    /// Verification covers `manifest.json` and every listed file (size, then
    /// sha256) and happens before the ONNX session opens. The directory is not
    /// repaired: a bundle without a manifest is not installed, a broken one is
    /// corrupt, and a newer layout is incompatible.
    pub fn load_voice(bundle_dir: &Path) -> Result<Self, Error> {
        let manifest = Manifest::load(bundle_dir)?;
        manifest.verify(bundle_dir)?;
        let (model_path, config_path) = model_files(&manifest, bundle_dir)?;
        let (piper, noise_scale, noise_w, sample_rate) = open_voice(&model_path, &config_path)?;

        let contract_rate = SampleRate::new(sample_rate).ok_or_else(|| {
            Error::BundleCorrupt(format!(
                "voice config {} declares a zero sample rate",
                config_path.display()
            ))
        })?;
        let voice_id = bundle_dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("piper-voice")
            .to_string();

        info!(
            voice = %voice_id,
            sample_rate = sample_rate,
            "loaded piper voice"
        );
        Ok(Self {
            voice_id: voice_id.clone(),
            bundle_dir: bundle_dir.to_path_buf(),
            piper: Mutex::new(piper),
            noise_scale,
            noise_w,
            contract_rate,
            contract_voices: vec![Voice {
                id: voice_id,
                language: "ru".to_string(),
            }],
        })
    }

    /// The voice this engine renders.
    pub fn voice_id(&self) -> &str {
        &self.voice_id
    }

    /// The bundle directory the voice was loaded from.
    pub fn bundle_dir(&self) -> &Path {
        &self.bundle_dir
    }

    /// The voice's output rate in hertz.
    pub fn rate(&self) -> u32 {
        self.contract_rate.get()
    }

    /// Synthesize one chunk of text and return its samples.
    ///
    /// The caller owns chunking ([`crate::chunked`]) so the same inference
    /// serves the contract sink and a host that streams the audio into a file.
    pub fn synthesize_chunk(&self, chunk: &str) -> Result<Vec<f32>, Error> {
        // A poisoned lock means a previous inference panicked; the session
        // holds no Rust-side state between calls, so recovering is safe and
        // keeps the engine usable (spec: "engine panic is contained").
        let mut piper = self
            .piper
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (samples, rate) = piper
            .create(
                chunk,
                false,
                None,
                Some(LENGTH_SCALE),
                Some(self.noise_scale),
                Some(self.noise_w),
            )
            .map_err(|error| Error::Synthesis(format!("piper synthesis failed: {error}")))?;
        if rate != self.contract_rate.get() {
            return Err(Error::Synthesis(format!(
                "the model changed its sample rate mid-synthesis: {rate} Hz, expected {} Hz",
                self.contract_rate.get()
            )));
        }
        Ok(samples)
    }
}

/// Resolve the model and config paths from the verified manifest.
fn model_files(manifest: &Manifest, bundle_dir: &Path) -> Result<(PathBuf, PathBuf), Error> {
    let model = manifest
        .files
        .iter()
        .find(|file| file.path.ends_with(".onnx"))
        .ok_or_else(|| {
            Error::BundleCorrupt("manifest.json lists no .onnx model file".to_string())
        })?;
    let config = manifest
        .files
        .iter()
        .find(|file| file.path.ends_with(".onnx.json"))
        .ok_or_else(|| {
            Error::BundleCorrupt("manifest.json lists no .onnx.json voice config".to_string())
        })?;
    Ok((bundle_dir.join(&model.path), bundle_dir.join(&config.path)))
}

/// Read the voice config and open the ONNX session with the pattern cache off.
fn open_voice(model_path: &Path, config_path: &Path) -> Result<(Piper, f32, f32, u32), Error> {
    let config_text = std::fs::read_to_string(config_path).map_err(|e| {
        Error::BundleCorrupt(format!(
            "cannot read voice config {}: {e}",
            config_path.display()
        ))
    })?;
    let config: ModelConfig = serde_json::from_str(&config_text).map_err(|e| {
        Error::BundleCorrupt(format!(
            "malformed voice config {}: {e}",
            config_path.display()
        ))
    })?;

    let session = Session::builder()
        .map_err(|e| Error::BundleCorrupt(format!("session builder: {e}")))?
        .with_memory_pattern(false)
        .map_err(|e| Error::BundleCorrupt(format!("session configuration: {e}")))?
        .commit_from_file(model_path)
        .map_err(|e| {
            Error::BundleCorrupt(format!(
                "cannot open voice model {}: {e}",
                model_path.display()
            ))
        })?;

    let noise_scale = config.inference.noise_scale;
    let noise_w = config.inference.noise_w;
    let sample_rate = config.audio.sample_rate;
    Ok((
        Piper::from_session(session, config),
        noise_scale,
        noise_w,
        sample_rate,
    ))
}

impl StreamingEngine for PiperEngine {
    fn load(bundle: &Path) -> Result<Self, Error> {
        Self::load_voice(bundle)
    }

    fn engine_id(&self) -> &'static str {
        "piper-native"
    }

    fn sample_rate(&self) -> SampleRate {
        self.contract_rate
    }

    fn voices(&self) -> &[Voice] {
        &self.contract_voices
    }

    fn text_profile(&self) -> &'static TextProfile {
        &PROFILE
    }

    /// eSpeak-ng reads a blank line as a plain space, so the engine inserts the
    /// profile's pause itself; the declared value and the `CHUNK` planning data
    /// are the same number.
    fn paragraph_pause(&self) -> Duration {
        Duration::from_millis(u64::from(CHUNK.pauses.paragraph_ms))
    }

    fn synthesize(
        &mut self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
        sink: &mut dyn FnMut(&[f32]),
    ) -> Result<Summary, Error> {
        // Validation order: voice, then text, then cancellation. Nothing may
        // reach the sink before all three pass.
        let available = self
            .contract_voices
            .iter()
            .map(|advertised| advertised.id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if !self
            .contract_voices
            .iter()
            .any(|advertised| advertised.id == voice)
        {
            return Err(Error::VoiceUnknown {
                voice: voice.to_string(),
                available,
            });
        }
        // Spans are pipeline annotations eSpeak cannot render; the text is
        // already normalized for `PROFILE`.
        if input.text.trim().is_empty() {
            return Err(Error::InvalidText(
                "the text is empty after trimming".to_string(),
            ));
        }
        if !input.text.chars().any(char::is_alphanumeric) {
            return Err(Error::InvalidText(
                "the text has no words to speak".to_string(),
            ));
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }

        let rate = self.contract_rate;
        let limit = CHUNK
            .char_limit()
            .expect("the Piper chunk plan is char-bounded");
        let synthesizer = &*self;
        let mut samples = 0u64;
        let cancelled = || cancel.is_cancelled();
        chunked::synthesize_chunked(input.text, limit, &cancelled, |chunk, pause| {
            if pause > 0.0 {
                let silence = (pause * f64::from(rate.get())).round().max(0.0) as usize;
                if silence > 0 {
                    if cancel.is_cancelled() {
                        return Err(Error::Cancelled);
                    }
                    sink(&vec![0.0f32; silence]);
                    samples += silence as u64;
                }
            }
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let audio = synthesizer.synthesize_chunk(chunk)?;
            // G1: the sink range is the contract's, not the decoder's.
            let mut audio = audio;
            for sample in &mut audio {
                *sample = sample.clamp(-1.0, 1.0);
            }
            if !audio.is_empty() {
                sink(&audio);
                samples += audio.len() as u64;
            }
            Ok(f64::from(audio.len() as u32) / f64::from(rate.get()))
        })?;

        Ok(Summary {
            sample_rate: rate,
            samples,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Manifest, ManifestFile};

    /// A bundle without a manifest is reported as not installed, not as a load
    /// failure of some other kind.
    #[test]
    fn load_reports_a_missing_manifest_as_not_installed() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(matches!(
            PiperEngine::load(dir.path()),
            Err(Error::BundleNotInstalled(_))
        ));
    }

    /// The manifest is verified before the session opens: a listed file with
    /// the wrong size fails as corrupt, not as a missing model.
    #[test]
    fn load_verifies_listed_files_before_opening_a_session() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest = Manifest {
            format_version: crate::manifest::FORMAT_VERSION,
            model_id: "test".to_string(),
            files: vec![ManifestFile {
                path: "voice.onnx".to_string(),
                size: 7,
                sha256: "0".repeat(64),
            }],
        };
        manifest.write(dir.path()).expect("write manifest");
        std::fs::write(dir.path().join("voice.onnx"), b"short").expect("write model");
        assert!(matches!(
            PiperEngine::load(dir.path()),
            Err(Error::BundleCorrupt(_))
        ));
    }
}
