//! In-process Silero TTS v5 engine running on ONNX Runtime.
//!
//! Replaces the Python `ttsd` sidecar for Silero synthesis: the model is a
//! pre-exported ONNX bundle (see `export/`) loaded from a local directory,
//! and the text frontend (accentor, homograph solver) is a Rust port of the
//! upstream package code. See `docs/architecture.md` for the pipeline map.

pub mod bundle;
pub mod chunking;
pub mod contract;
pub mod engine;
pub mod error;
pub mod frontend;
pub mod profile;
pub mod timestamps;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use tracing::{debug, instrument};
use tts_engine::{SampleRate, Voice};

pub use engine::{Engine, StageTimings};
pub use error::{Error, Result};
pub use timestamps::WordTimestamp;

/// Lock an engine mutex, recovering from poisoning.
///
/// Poisoning here means a previous inference panicked while holding the
/// lock — which the public API already converts into a typed error via
/// `catch_unwind`. ONNX Runtime sessions carry no Rust-side state between
/// `run` calls, so reusing a session after a panic is safe; returning the
/// inner guard keeps the engine usable for subsequent calls (spec:
/// "engine panic is contained").
pub(crate) fn lock_session<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Result of [`SileroNative::synthesize`], mirroring the ttsd
/// `OkSynthesize` contract so callers are engine-agnostic.
pub struct SynthesisResult {
    /// 16-bit PCM mono WAV at the requested sample rate.
    pub wav: Vec<u8>,
    pub timestamps: Vec<WordTimestamp>,
    pub duration_sec: f32,
    /// Per-stage wall times, summed over chunks (issue #164 profiling).
    pub stage_timings: StageTimings,
}

impl std::fmt::Debug for SynthesisResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SynthesisResult")
            .field("wav_len", &self.wav.len())
            .field("timestamps", &self.timestamps)
            .field("duration_sec", &self.duration_sec)
            .finish()
    }
}

/// Contract output rate: what the streaming contract advertises and what
/// [`SileroNative::load`] renders. [`SileroNative::load_with_rate`] covers the
/// engine's other rates (8 kHz and 48 kHz).
pub const DEFAULT_CONTRACT_RATE: u32 = 24_000;

/// Public engine handle: load once, synthesize many.
pub struct SileroNative {
    engine: Engine,
    /// Per-chunk char limit, taken from the engine's declared chunk bound. A
    /// constant here would be a second source of truth for a number the engine
    /// owns.
    chunk_limit: usize,
    /// What the streaming contract advertises; validated against the bundle's
    /// declared rates at load time.
    contract_rate: SampleRate,
    /// Voices advertised through the contract, in bundle order.
    contract_voices: Vec<Voice>,
}

/// One synthesized (sub-)chunk: its text, char offset in the full input and
/// the raw engine output.
struct ChunkOutput {
    text: String,
    offset: usize,
    output: engine::EngineOutput,
}

/// The exported `tts_main` has the decoder's positional table baked in at a
/// fixed size (5000 frames; the torch reference grows it dynamically, so
/// ttsd never hit this). A chunk whose predicted duration exceeds the table
/// fails inside ONNX Runtime with a broadcast error on the `pos_encoder`
/// Add node — the signal to re-split the chunk and retry.
fn is_positional_overflow(e: &Error) -> bool {
    match e {
        Error::Synthesis(msg) => {
            msg.contains("pos_encoder") || msg.contains("Attempting to broadcast")
        }
        _ => false,
    }
}

/// Whether the caller's cancellation probe (if any) asks to stop.
fn cancelled(cancel: Option<&dyn Fn() -> bool>) -> bool {
    cancel.is_some_and(|is_cancelled| is_cancelled())
}

impl SileroNative {
    /// Load and verify the model bundle, open the always-needed ONNX
    /// sessions (PQMF opens lazily on first use).
    ///
    /// `chunk_limit` is the per-chunk char bound the caller takes from the
    /// engine's declaration; the crate holds no default of its own so the
    /// engine stays the only source of that number.
    pub fn load(bundle_dir: impl AsRef<Path>, chunk_limit: usize) -> Result<Self> {
        Self::load_with_rate(bundle_dir, chunk_limit, DEFAULT_CONTRACT_RATE)
    }

    /// Like [`Self::load`], but renders at `sample_rate` — one of the bundle's
    /// declared rates (8000, 24000 or 48000) instead of the contract default.
    ///
    /// The rate is the contract identity of a loaded engine, so it is validated
    /// once here rather than on every synthesis call.
    pub fn load_with_rate(
        bundle_dir: impl AsRef<Path>,
        chunk_limit: usize,
        sample_rate: u32,
    ) -> Result<Self> {
        let engine = Engine::load(bundle_dir.as_ref())?;
        let contract_rate = SampleRate::new(sample_rate).ok_or_else(|| {
            Error::InvalidText("the contract sample rate must be non-zero".to_string())
        })?;
        if !engine.sample_rates().contains(&contract_rate.get()) {
            return Err(Error::InvalidText(format!(
                "unsupported contract sample rate {sample_rate}, expected one of: {:?}",
                engine.sample_rates()
            )));
        }
        let contract_voices = engine
            .speakers()
            .iter()
            .map(|id| Voice {
                id: id.clone(),
                language: "ru".to_string(),
            })
            .collect();
        Ok(Self {
            engine,
            chunk_limit,
            contract_rate,
            contract_voices,
        })
    }

    /// Split `text` with the load-time chunk limit and synthesize every chunk,
    /// re-splitting the ones the decoder cannot render.
    ///
    /// `cancel` is polled before each chunk and again after every emitted
    /// piece, so a host that cancels from inside the sink stops immediately.
    ///
    /// `progress` receives `(0, total)` before the first chunk and
    /// `(index + 1, total)` after each top-level chunk; the streaming contract
    /// passes a no-op.
    fn synthesize_chunks(
        &self,
        text: &str,
        speaker: &str,
        sample_rate: u32,
        cancel: Option<&dyn Fn() -> bool>,
        on_output: &mut dyn FnMut(ChunkOutput) -> Result<()>,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<()> {
        let chunks = tts_contract::chunk::split_with_limit(text, self.chunk_limit);
        let total = chunks.len() as u64;
        progress(0, total);
        for (index, (chunk_text, chunk_start)) in chunks.into_iter().enumerate() {
            if cancelled(cancel) {
                return Err(Error::Cancelled);
            }
            self.synthesize_with_fallback(
                &chunk_text,
                chunk_start,
                speaker,
                sample_rate,
                cancel,
                on_output,
            )?;
            progress((index + 1) as u64, total);
        }
        Ok(())
    }

    /// Synthesize one chunk, re-splitting it in half when the exported
    /// decoder's positional table overflows. Sub-chunks are delivered to
    /// `on_output` in order, with char offsets into the full input text.
    ///
    /// The inference core runs under `catch_unwind`: an ONNX Runtime panic
    /// becomes a typed `Synthesis` error instead of crossing the engine
    /// boundary. `AssertUnwindSafe` is sound here because all mutable state
    /// lives behind mutexes that [`lock_session`] recovers from poisoning,
    /// and ort sessions hold no cross-run Rust state.
    fn synthesize_with_fallback(
        &self,
        text: &str,
        offset: usize,
        speaker: &str,
        sample_rate: u32,
        cancel: Option<&dyn Fn() -> bool>,
        on_output: &mut dyn FnMut(ChunkOutput) -> Result<()>,
    ) -> Result<()> {
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.engine.synthesize(text, speaker, sample_rate)
        }))
        .map_err(|payload| {
            let msg = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".to_string());
            Error::Synthesis(format!("inference panicked: {msg}"))
        });

        match result {
            Ok(Ok(output)) => {
                on_output(ChunkOutput {
                    text: text.to_string(),
                    offset,
                    output,
                })?;
                if cancelled(cancel) {
                    return Err(Error::Cancelled);
                }
                Ok(())
            }
            Ok(Err(e)) if is_positional_overflow(&e) && text.chars().count() > 1 => {
                // ~7 frames/char of Russian speech against the 5000-frame
                // table means a 900-char ttsd-sized chunk can be too long;
                // halve until it fits.
                let half = (text.chars().count() / 2).max(1);
                debug!(
                    chars = text.chars().count(),
                    "chunk overflows the decoder positional table; re-splitting"
                );
                for (sub, sub_offset) in tts_contract::chunk::split_with_limit(text, half) {
                    self.synthesize_with_fallback(
                        &sub,
                        offset + sub_offset,
                        speaker,
                        sample_rate,
                        cancel,
                        on_output,
                    )?;
                }
                Ok(())
            }
            Ok(Err(e)) => Err(e),
            Err(e) => Err(e),
        }
    }

    /// Synthesize text at `sample_rate` (8000/24000/48000; the engine
    /// default used by callers is 24000).
    ///
    /// Text longer than the load-time chunk limit is split into sentence-boundary
    /// chunks by the shared splitter, each chunk is synthesized separately, and
    /// the audio is concatenated; word timestamps are shifted by the accumulated
    /// chunk durations. A chunk that still overflows the exported decoder's
    /// fixed positional table is re-split in half until it fits.
    pub fn synthesize(
        &self,
        text: &str,
        speaker: &str,
        sample_rate: u32,
    ) -> Result<SynthesisResult> {
        self.synthesize_with_progress(text, speaker, sample_rate, &mut |_, _| {})
    }

    /// Like [`Self::synthesize`], reporting `(done, total)` chunks so the host
    /// can estimate the remaining time of a long text.
    #[instrument(skip_all, fields(speaker, sample_rate, text_len = text.len()))]
    pub fn synthesize_with_progress(
        &self,
        text: &str,
        speaker: &str,
        sample_rate: u32,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<SynthesisResult> {
        // The single strip point for the whole crate: markup is removed
        // before chunking so chunk offsets and word timestamps are in
        // stripped-text coordinates. `Engine::prepare` does NOT strip again.
        let stripped = frontend::text::strip_unsupported_markup(text);
        if stripped.trim().is_empty() {
            return Err(Error::InvalidText(
                "the text is empty after trimming".to_string(),
            ));
        }

        let mut outputs: Vec<ChunkOutput> = Vec::new();
        self.synthesize_chunks(
            &stripped,
            speaker,
            sample_rate,
            None,
            &mut |output| {
                outputs.push(output);
                Ok(())
            },
            progress,
        )?;

        let mut timings_total = StageTimings::default();
        let t = Instant::now();
        let mut samples: Vec<f32> = Vec::new();
        let mut chunk_timings: Vec<timestamps::ChunkTiming> = Vec::with_capacity(outputs.len());
        for co in &outputs {
            // The engine always returns audio at the requested rate — take
            // it from the argument, not from "the last chunk wins".
            debug_assert_eq!(co.output.sample_rate, sample_rate);
            chunk_timings.push(timestamps::ChunkTiming {
                text: co.text.as_str(),
                text_offset: co.offset,
                duration_sec: co.output.duration_sec,
                durations: &co.output.durations,
            });
            samples.extend_from_slice(&co.output.samples);
            timings_total += co.output.stage_timings;
        }
        let timestamps = timestamps::timestamps_from_durations(&chunk_timings);
        timings_total.concat_timestamps += t.elapsed();

        let duration_sec = samples.len() as f32 / sample_rate as f32;
        let t = Instant::now();
        let wav = encode_wav(&samples, sample_rate)?;
        timings_total.wav_encode += t.elapsed();
        Ok(SynthesisResult {
            wav,
            timestamps,
            duration_sec,
            stage_timings: timings_total,
        })
    }
}

/// Encode f32 samples as a 16-bit PCM mono WAV.
///
/// Upstream `save_wav` truncates (`(audio * 32767).astype(int16)`); we round
/// instead — at most 1 LSB difference, far below the parity threshold.
fn encode_wav(samples: &[f32], sample_rate: u32) -> Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec)
            .map_err(|e| Error::Synthesis(format!("wav writer init: {e}")))?;
        for &s in samples {
            let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            writer
                .write_sample(v)
                .map_err(|e| Error::Synthesis(format!("wav write: {e}")))?;
        }
        writer
            .finalize()
            .map_err(|e| Error::Synthesis(format!("wav finalize: {e}")))?;
    }
    Ok(cursor.into_inner())
}
