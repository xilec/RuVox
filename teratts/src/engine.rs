//! The public engine: bundle, sessions, text frontend, chunking, synthesis and
//! timestamps behind one call.
//!
//! The application adapter owns the `TtsEngine` trait, error translation and
//! file writing; this type owns everything that is model-specific.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};

use tracing::{info, instrument, warn};
use tts_contract::Chunk as ChunkPolicy;

use crate::accent::{NeuralAccentizer, Variant};
use crate::bundle::{Bundle, Manifest, Voice};
use crate::chunk;
use crate::error::{Error, Result};
use crate::indexer::Indexer;
use crate::styles::Styles;
use crate::synth::{self, SessionPool, Sessions, SynthOptions};
use crate::text::{self, Accentizer, Language};
use crate::timestamps::{self, Word};

/// Live cancellation probe from the shared contract. Inherent callers keep
/// their existing `AtomicBool` flag and pass `None`.
type LiveCancel<'a> = Option<&'a (dyn Fn() -> bool + Sync)>;

fn is_cancelled(flag: &AtomicBool, live: LiveCancel<'_>) -> bool {
    flag.load(Ordering::Relaxed) || live.is_some_and(|probe| probe())
}

/// Duration-scale multiplier for isolated one- or two-letter Russian words.
/// The predictor treats them as a whole utterance and returns ~0.9 s; 0.3
/// brings a conjunction to a natural ~0.25 s.
const SHORT_RU_SEGMENT_SCALE: f32 = 0.3;

/// Model identity for the generation snapshot.
#[derive(Debug, Clone)]
pub struct ModelInfo {
    pub name: String,
    pub sample_rate: u32,
}

/// One complete synthesis result.
#[derive(Debug)]
pub struct Synthesis {
    /// Mono PCM16 WAV at 44 100 Hz.
    pub wav: Vec<u8>,
    /// Raw mono samples (44 100 Hz, -1.0..=1.0) before WAV encoding; used to
    /// concatenate language segments without re-parsing the WAV.
    pub samples: Vec<f32>,
    pub timestamps: Vec<Word>,
    pub duration_sec: f64,
}

/// One language segment of a mixed utterance.
#[derive(Debug, Clone, Copy)]
pub struct Segment<'a> {
    /// Segment text in the normalized utterance.
    pub text: &'a str,
    pub language: Language,
    /// Codepoint offset of the segment in the normalized utterance; added to
    /// every timestamp so the caller maps ranges against the whole text.
    pub text_start: usize,
}

/// One piece of audio produced by [`Engine::synthesize_stream`].
#[derive(Debug)]
pub struct AudioPart<'a> {
    /// Mono f32 samples at [`synth::SAMPLE_RATE`]. Silence inserted between
    /// chunks and language segments is emitted as its own part (zeros).
    pub samples: &'a [f32],
    /// Codepoint offset of the chunk's first character in the *normalized*
    /// utterance — the same coordinate space as `Word::start_char`; `None`
    /// for a pause between parts.
    pub text_start: Option<usize>,
    /// Whether the source had a paragraph break right after this chunk.
    pub paragraph_break_after: bool,
    /// Offset of the part's first sample from the start of the stream, seconds.
    pub start_sec: f64,
    /// Zero-based index of the synthesized chunk in the utterance's plan;
    /// `None` for a pause part. A consumer can derive "chunks done" from it
    /// and, together with [`Self::chunk_total`], a remaining-time estimate.
    pub chunk_index: Option<usize>,
    /// Number of chunks in the whole plan, pauses excluded. Constant for every
    /// part of one stream; `0` when the plan is empty (never emitted).
    pub chunk_total: usize,
}

/// Totals of a streamed synthesis, known once it returns.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StreamSummary {
    /// Emitted parts, pauses included.
    pub parts: usize,
    /// Total samples across all parts.
    pub samples: usize,
    /// Total duration, seconds.
    pub duration_sec: f64,
}

/// In-process TeraTTSv2 engine.
pub struct Engine {
    bundle: Bundle,
    indexer: Indexer,
    accentizer: Accentizer,
    /// Optional neural RUAccent pipeline, loaded lazily on the first Russian
    /// segment; `disabled` latches the dictionary mode when it is broken.
    neural: Mutex<NeuralState>,
    sessions: SessionPool,
    styles: Mutex<HashMap<String, Arc<Styles>>>,
    options: SynthOptions,
    /// Voices and output rate advertised through the shared engine contract.
    pub(crate) contract_voices: Vec<tts_engine::Voice>,
    pub(crate) contract_rate: tts_engine::SampleRate,
}

/// Lazily loaded neural accentuation.
///
/// The component is optional and heavy (four ONNX sessions, hundreds of
/// megabytes), so it is loaded on the first Russian segment rather than at
/// engine construction. A missing or broken component disables the neural
/// path for the engine's lifetime: synthesis keeps using the dictionary.
struct NeuralState {
    /// Detected component variant and directory; `None` when not installed.
    source: Option<(Variant, PathBuf)>,
    accentizer: Option<NeuralAccentizer>,
    disabled: bool,
}

impl NeuralState {
    fn new(bundle_dir: &Path) -> Self {
        let source = bundle_dir
            .parent()
            .map(|voices| voices.join("ruaccent-nn"))
            .and_then(|root| detect_variant(&root));
        Self {
            disabled: source.is_none(),
            source,
            accentizer: None,
        }
    }

    /// The accentizer, loading the component on first use.
    fn accentizer(&mut self) -> Option<&mut NeuralAccentizer> {
        if self.disabled {
            return None;
        }
        if self.accentizer.is_none() {
            let (variant, dir) = self.source.clone()?;
            match NeuralAccentizer::load(&dir, variant) {
                Ok(accentizer) => {
                    info!(
                        variant = ?variant,
                        dir = %dir.display(),
                        "neural accentuation loaded"
                    );
                    self.accentizer = Some(accentizer);
                }
                Err(error) => {
                    warn!(%error, "neural accentuation disabled; using the dictionary");
                    self.disabled = true;
                    return None;
                }
            }
        }
        self.accentizer.as_mut()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Half the logical cores, at least one: ONNX Runtime oversubscribes badly on
/// SMT and the model is memory-bandwidth bound at full width.
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|parallelism| (parallelism.get() / 2).max(1))
        .unwrap_or(1)
}

/// Lanes the engine opens by default when the thread budget allows.
pub const DEFAULT_LANES: usize = 4;

/// Split a total intra-op thread budget into lanes: four lanes when the budget
/// allows it, never fewer than one thread per lane.
pub fn lane_split(total_threads: usize) -> (usize, usize) {
    let total = total_threads.max(1);
    let lanes = DEFAULT_LANES.min(total);
    (lanes, (total / lanes).max(1))
}

/// One chunk of work for the lane pool: everything a lane needs to synthesize
/// it, plus where it belongs in the assembled utterance.
struct PlannedChunk {
    /// Synthesis text; with neural accentuation it carries `+` marks.
    text: String,
    /// The same chunk without the inserted `+` marks. The timestamp frontend
    /// aligns words against this and the original utterance offsets.
    source_text: String,
    /// Whether the dictionary must still accent this chunk (`false` when the
    /// neural pass already marked the whole segment).
    accentuate: bool,
    /// Absolute codepoint offset in the normalized utterance.
    text_start: usize,
    language: Language,
    options: SynthOptions,
    /// Whether the source had a paragraph break after this chunk; the
    /// streamed part reports it separately from the pause that follows.
    paragraph_break_after: bool,
    /// What separates this chunk from the next one in the assembled audio.
    pause_after: PauseAfter,
}

/// What separates this chunk from the next one in the assembled audio.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PauseAfter {
    /// The chunk ends the utterance.
    None,
    /// Another chunk of the same segment follows, without a paragraph break.
    Chunk,
    /// Another chunk of the same segment follows after a paragraph break.
    Paragraph,
    /// Another segment follows; the caller's segment pause separates them.
    Segment,
}

/// One synthesized chunk with its word timestamps in chunk-local coordinates:
/// audio seconds from the chunk's first sample, codepoints from its first
/// character. The assembler shifts both.
struct ChunkAudio {
    samples: Vec<f32>,
    timestamps: Vec<Word>,
}

/// The pause that follows `chunk`, if any: inside a segment the profile's
/// paragraph or segment pause, between segments the caller's value.
fn chunk_pause(
    chunk: &PlannedChunk,
    policy: &ChunkPolicy,
    segment_pause_ms: u32,
) -> Option<(f64, bool)> {
    match chunk.pause_after {
        PauseAfter::None => None,
        PauseAfter::Chunk => Some((policy.segment_pause_sec(), false)),
        PauseAfter::Paragraph => Some((policy.paragraph_pause_sec(), true)),
        PauseAfter::Segment => Some((f64::from(segment_pause_ms) / 1000.0, false)),
    }
}

impl Engine {
    /// Load and verify a bundle with the default lane pool.
    #[instrument(skip_all, fields(dir = %dir.display()))]
    pub fn load(dir: &Path) -> Result<Self> {
        let (lanes, threads) = lane_split(default_threads());
        Self::load_with_lanes(dir, lanes, threads)
    }

    /// Load and verify a bundle with one lane of `threads` intra-op threads.
    ///
    /// One lane keeps the intra-op thread count explicit for tools and tests
    /// that must pin it: ONNX Runtime's reduction order changes the samples, so
    /// an implicit multi-lane default would silently move their reference.
    pub fn load_with_threads(dir: &Path, threads: usize) -> Result<Self> {
        Self::load_with_lanes(dir, 1, threads)
    }

    /// Load and verify a bundle with `lanes` independent session sets of
    /// `threads` intra-op threads each.
    pub fn load_with_lanes(dir: &Path, lanes: usize, threads: usize) -> Result<Self> {
        let started = std::time::Instant::now();
        let bundle = Bundle::load(dir)?;
        // The manifest is the source of truth for the output rate; reject a
        // bundle whose declared rate differs from the model's before opening
        // any ONNX session.
        let contract_rate = contract_sample_rate(bundle.manifest().sample_rate)?;
        let indexer = Indexer::load(&bundle.file("unicode_indexer.json"))?;
        let accentizer = Accentizer::load(&bundle.dir().join("ruaccent/dictionary"))?;
        let sessions = SessionPool::open(&bundle, lanes, threads)?;
        let neural = Mutex::new(NeuralState::new(bundle.dir()));
        info!(
            elapsed_ms = started.elapsed().as_secs_f64() * 1e3,
            lanes = sessions.lanes().len(),
            threads = sessions.threads_per_lane(),
            model = %bundle.manifest().model_id,
            "teratts engine loaded"
        );
        let contract_voices = bundle
            .manifest()
            .voices
            .iter()
            .map(|voice| tts_engine::Voice {
                id: voice.id.clone(),
                language: voice.language.clone(),
            })
            .collect();
        Ok(Self {
            bundle,
            indexer,
            accentizer,
            sessions,
            neural,
            styles: Mutex::new(HashMap::new()),
            options: SynthOptions::default(),
            contract_voices,
            contract_rate,
        })
    }

    /// Bundle manifest (voices, model id, upstream revision).
    pub fn manifest(&self) -> &Manifest {
        self.bundle.manifest()
    }

    /// All voices shipped in the bundle.
    pub fn voices(&self) -> &[Voice] {
        &self.bundle.manifest().voices
    }

    /// The first character the text frontend would drop, if any.
    ///
    /// Mirrors `text::prepare_with`'s gate: NFKD-normalize the character (the
    /// frontend normalizes the whole string, and NFKD decomposes per
    /// character) and ask the model's own indexer whether it has a token.
    /// Whitespace is never reported: the frontend maps it to a space instead
    /// of dropping it, and paragraph breaks belong to the chunker.
    pub fn text_readability(&self, text: &str) -> tts_contract::TextReadability {
        use unicode_normalization::UnicodeNormalization as _;

        for (index, original) in text.chars().enumerate() {
            if original.is_whitespace() {
                continue;
            }
            let dropped = original
                .to_string()
                .nfkd()
                .any(|c| !c.is_whitespace() && !self.indexer.supports(c));
            if dropped {
                return tts_contract::TextReadability::Unreadable {
                    character: original,
                    char_index: index,
                };
            }
        }
        tts_contract::TextReadability::Readable
    }

    /// Model identity for the generation snapshot.
    pub fn model_info(&self) -> ModelInfo {
        let manifest = self.bundle.manifest();
        let short = &self.bundle.manifest_sha256()[..12];
        ModelInfo {
            name: format!(
                "{} bundle v{} ({short})",
                manifest.model_id, manifest.bundle_version
            ),
            sample_rate: synth::SAMPLE_RATE,
        }
    }

    /// Override sampling options (tests and the parity fixture).
    pub fn with_options(mut self, options: SynthOptions) -> Self {
        self.options = options;
        self
    }

    /// Synthesize `text` in `voice`, honoring the profile's chunk policy.
    ///
    /// Cancellation is checked before every chunk and before the WAV is
    /// produced; a cancelled call returns [`Error::Cancelled`] and no audio.
    pub fn synthesize(
        &self,
        text: &str,
        voice: &str,
        policy: &ChunkPolicy,
        cancelled: &AtomicBool,
    ) -> Result<Synthesis> {
        self.synthesize_lang(text, voice, Language::Ru, policy, cancelled)
    }

    /// Synthesize one segment in an explicit language.
    pub fn synthesize_lang(
        &self,
        text: &str,
        voice: &str,
        language: Language,
        policy: &ChunkPolicy,
        cancelled: &AtomicBool,
    ) -> Result<Synthesis> {
        let segments = [Segment {
            text,
            language,
            text_start: 0,
        }];
        self.synthesize_segments(&segments, voice, policy, cancelled, 0)
    }

    /// Synthesize a mixed utterance segment by segment, joining them with
    /// `segment_pause_ms` of silence. Timestamps stay in one timeline and in
    /// codepoint coordinates of the whole normalized text.
    pub fn synthesize_segments(
        &self,
        segments: &[Segment<'_>],
        voice: &str,
        policy: &ChunkPolicy,
        cancelled: &AtomicBool,
        segment_pause_ms: u32,
    ) -> Result<Synthesis> {
        if segments.is_empty() {
            return Err(Error::InvalidText("empty text".into()));
        }
        let (styles, plan) = self.plan_chunks(segments, voice, policy, cancelled, None)?;
        let mut samples: Vec<f32> = Vec::new();
        let mut timestamps: Vec<Word> = Vec::new();
        self.run_plan(&plan, &styles, true, cancelled, None, |_, chunk, audio| {
            let ChunkAudio {
                samples: chunk_samples,
                timestamps: words,
            } = audio;
            let audio_start = samples_to_secs(samples.len());
            timestamps.extend(words.into_iter().map(|mut word| {
                word.start += audio_start;
                word.end += audio_start;
                word.start_char += chunk.text_start;
                word.end_char += chunk.text_start;
                word
            }));
            samples.extend_from_slice(&chunk_samples);
            if let Some((pause, _)) = chunk_pause(chunk, policy, segment_pause_ms) {
                samples.extend(std::iter::repeat_n(0.0, pause_samples(pause)));
            }
            Ok(())
        })?;
        if is_cancelled(cancelled, None) {
            return Err(Error::Cancelled);
        }
        let wav = synth::encode_wav(&samples)?;
        Ok(Synthesis {
            wav,
            duration_sec: samples_to_secs(samples.len()),
            samples,
            timestamps,
        })
    }

    /// Synthesize `segments`, handing every ready piece of audio to `emit`
    /// instead of returning one buffer.
    ///
    /// `emit` runs on the calling thread between model chunks: a consumer that
    /// must not block (a socket writer) enqueues and returns. This path does
    /// not produce word timestamps; use
    /// [`Self::synthesize_stream_with_timestamps`] when the consumer needs
    /// them (they cost a duration-predictor call per word).
    ///
    /// Cancellation is checked between chunks; a cancelled stream returns
    /// [`Error::Cancelled`] after the parts it already handed out. The whole
    /// utterance is planned before the first part is emitted, so the time to
    /// the first part grows with the text, not with one chunk.
    pub fn synthesize_stream(
        &self,
        segments: &[Segment<'_>],
        voice: &str,
        policy: &ChunkPolicy,
        cancelled: &AtomicBool,
        segment_pause_ms: u32,
        emit: &mut dyn FnMut(AudioPart<'_>) -> Result<()>,
    ) -> Result<StreamSummary> {
        self.synthesize_stream_impl(
            segments,
            voice,
            policy,
            cancelled,
            None,
            segment_pause_ms,
            None,
            emit,
        )
    }

    /// Like [`Self::synthesize_stream`], but also fills `words` with the same
    /// word timestamps the buffered path returns: one ordered timeline in
    /// whole-utterance codepoint coordinates, with `start`/`end` in seconds
    /// from the start of the stream and `start_char`/`end_char` offset by each
    /// chunk's `text_start`.
    ///
    /// The timestamps are computed by the same closure the buffered path uses,
    /// so both outputs carry identical words and ranges; callers that do not
    /// need them should use [`Self::synthesize_stream`] and avoid paying for
    /// the duration predictor.
    #[allow(clippy::too_many_arguments)]
    pub fn synthesize_stream_with_timestamps(
        &self,
        segments: &[Segment<'_>],
        voice: &str,
        policy: &ChunkPolicy,
        cancelled: &AtomicBool,
        segment_pause_ms: u32,
        words: &mut Vec<Word>,
        emit: &mut dyn FnMut(AudioPart<'_>) -> Result<()>,
    ) -> Result<StreamSummary> {
        self.synthesize_stream_impl(
            segments,
            voice,
            policy,
            cancelled,
            None,
            segment_pause_ms,
            Some(words),
            emit,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn synthesize_stream_impl(
        &self,
        segments: &[Segment<'_>],
        voice: &str,
        policy: &ChunkPolicy,
        cancelled: &AtomicBool,
        live: LiveCancel<'_>,
        segment_pause_ms: u32,
        mut words: Option<&mut Vec<Word>>,
        emit: &mut dyn FnMut(AudioPart<'_>) -> Result<()>,
    ) -> Result<StreamSummary> {
        if segments.is_empty() {
            return Err(Error::InvalidText("empty text".into()));
        }
        let (styles, plan) = self.plan_chunks(segments, voice, policy, cancelled, live)?;
        let mut summary = StreamSummary::default();
        let with_timestamps = words.is_some();
        let emit = &mut *emit;
        self.run_plan(
            &plan,
            &styles,
            with_timestamps,
            cancelled,
            live,
            |index, chunk, audio| {
                let ChunkAudio {
                    samples,
                    timestamps: chunk_words,
                } = audio;
                let start_sec = samples_to_secs(summary.samples);
                if let Some(out) = words.as_mut() {
                    out.extend(chunk_words.into_iter().map(|mut word| {
                        word.start += start_sec;
                        word.end += start_sec;
                        word.start_char += chunk.text_start;
                        word.end_char += chunk.text_start;
                        word
                    }));
                }
                summary.parts += 1;
                summary.samples += samples.len();
                emit(AudioPart {
                    samples: &samples,
                    text_start: Some(chunk.text_start),
                    paragraph_break_after: chunk.paragraph_break_after,
                    start_sec,
                    chunk_index: Some(index),
                    chunk_total: plan.len(),
                })?;
                if let Some((pause, paragraph)) = chunk_pause(chunk, policy, segment_pause_ms) {
                    emit_pause(&mut summary, emit, pause, paragraph, plan.len())?;
                }
                Ok(())
            },
        )?;
        // Same cancellation contract as the buffered path: a cancel raised
        // during the last chunk still surfaces as `Cancelled`.
        if is_cancelled(cancelled, live) {
            return Err(Error::Cancelled);
        }
        summary.duration_sec = samples_to_secs(summary.samples);
        Ok(summary)
    }

    /// Split every segment into chunks under the policy and record where each
    /// chunk goes, so the lanes only have to synthesize.
    fn plan_chunks(
        &self,
        segments: &[Segment<'_>],
        voice: &str,
        policy: &ChunkPolicy,
        cancelled: &AtomicBool,
        live: LiveCancel<'_>,
    ) -> Result<(Arc<Styles>, Vec<PlannedChunk>)> {
        let styles = self.styles_for(voice)?;
        let mut plan = Vec::new();
        for (index, segment) in segments.iter().enumerate() {
            if is_cancelled(cancelled, live) {
                return Err(Error::Cancelled);
            }
            // An isolated one- or two-letter Russian word (a conjunction or a
            // preposition between English fragments) makes the duration
            // predictor return a nearly fixed ~0.9 s, which sounds stretched.
            // Scale only such short Russian segments down; longer text keeps
            // the measured optimum.
            let mut options = self.options;
            if segment.language == Language::Ru && segment.text.trim().chars().count() <= 2 {
                options.duration_scale *= SHORT_RU_SEGMENT_SCALE;
            }
            // The neural pass accents the whole segment before chunking so the
            // homograph models see the sentence, not just the chunk. Its marks
            // are `+` inserted before vowels, but the input may already carry
            // its own `+` (manual stress) and combining acutes the pass drops,
            // so chunk offsets go through an explicit alignment instead of
            // counting marks.
            let accented = if segment.language == Language::Ru {
                self.accentuate(segment.text)
            } else {
                None
            };
            let neural_accented = accented.is_some();
            let source: &str = accented.as_deref().unwrap_or(segment.text);
            let origin = accented
                .as_deref()
                .map(|accented| origin_map(segment.text, accented));
            let estimate =
                |part: &str| self.estimate(part, &styles, segment.language, !neural_accented);
            let chunks = chunk::split(source, policy, estimate)?;
            let last_segment = index + 1 == segments.len();
            let chunk_count = chunks.len();
            for (position, chunk) in chunks.iter().enumerate() {
                let pause_after = if position + 1 < chunk_count {
                    if chunk.paragraph_break_after {
                        PauseAfter::Paragraph
                    } else {
                        PauseAfter::Chunk
                    }
                } else if last_segment {
                    PauseAfter::None
                } else {
                    PauseAfter::Segment
                };
                plan.push(PlannedChunk {
                    text: chunk.text.clone(),
                    source_text: strip_marks(&chunk.text),
                    text_start: segment.text_start
                        + origin.as_ref().map_or(chunk.start, |map| {
                            original_char_offset(segment.text, map, chunk.start)
                        }),
                    accentuate: !neural_accented,
                    language: segment.language,
                    options,
                    paragraph_break_after: chunk.paragraph_break_after,
                    pause_after,
                });
            }
        }
        Ok((styles, plan))
    }

    /// Accent one segment with the neural pipeline, sentence by sentence.
    ///
    /// Returns `None` when the component is absent or a sentence fails; the
    /// caller then leaves the text unmarked and [`text::prepare`] falls back to
    /// the dictionary inside each chunk.
    fn accentuate(&self, text: &str) -> Option<String> {
        let mut state = lock(&self.neural);
        let mut failed = None;
        let mut out = String::with_capacity(text.len());
        {
            let accentizer = state.accentizer()?;
            for (start, end) in sentence_spans(text) {
                match accentizer.accentize(&text[start..end]) {
                    Ok(accented) => out.push_str(&accented),
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                }
            }
        }
        if let Some(error) = failed {
            warn!(%error, "neural accentuation failed; falling back to the dictionary");
            state.disabled = true;
            return None;
        }
        Some(out)
    }

    /// Run the plan across the lane pool, delivering chunks in text order.
    ///
    /// `with_timestamps` is off for `synthesize_stream` and on when the caller
    /// collects words; a word costs a duration-predictor call, so the plain
    /// streaming path must not pay for it.
    fn run_plan(
        &self,
        plan: &[PlannedChunk],
        styles: &Styles,
        with_timestamps: bool,
        cancelled: &AtomicBool,
        live: LiveCancel<'_>,
        mut emit: impl FnMut(usize, &PlannedChunk, ChunkAudio) -> Result<()>,
    ) -> Result<()> {
        if plan.is_empty() {
            return Ok(());
        }
        let next = AtomicUsize::new(0);
        // Set when the consumer stops early (an error or a cancellation): the
        // lanes then stop taking new chunks instead of draining the plan.
        let stop = AtomicBool::new(false);
        // Bounded so a slow consumer (a streaming sink) throttles the lanes:
        // four queued results per lane plus one chunk per worker in flight,
        // so the window stays O(lanes) regardless of the plan length.
        let capacity = plan.len().min(self.sessions.lanes().len() * 4).max(1);
        let (sender, receiver) = mpsc::sync_channel(capacity);
        std::thread::scope(|scope| -> Result<()> {
            let next = &next;
            let stop = &stop;
            for lane in self.sessions.lanes() {
                let sender = sender.clone();
                scope.spawn(move || {
                    while !stop.load(Ordering::Relaxed) && !is_cancelled(cancelled, live) {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= plan.len() {
                            break;
                        }
                        let result = self.synthesize_chunk(
                            lane,
                            styles,
                            &plan[index],
                            with_timestamps,
                            cancelled,
                            live,
                        );
                        if sender.send((index, result)).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(sender);

            // Dropping the receiver on the way out turns a lane blocked in
            // `send` into an error, so the scope can always finish.
            let outcome = (|| -> Result<()> {
                let mut pending: BTreeMap<usize, Result<ChunkAudio>> = BTreeMap::new();
                let mut expected = 0;
                while expected < plan.len() {
                    if is_cancelled(cancelled, live) {
                        stop.store(true, Ordering::Relaxed);
                        return Err(Error::Cancelled);
                    }
                    while !pending.contains_key(&expected) {
                        match receiver.recv() {
                            Ok((index, result)) => {
                                pending.insert(index, result);
                            }
                            Err(_) => break,
                        }
                    }
                    let Some(result) = pending.remove(&expected) else {
                        if is_cancelled(cancelled, live) {
                            return Err(Error::Cancelled);
                        }
                        return Err(Error::Synthesis(
                            "chunk lanes stopped before delivering the next chunk".into(),
                        ));
                    };
                    let audio = match result {
                        Ok(audio) => audio,
                        Err(error) => {
                            stop.store(true, Ordering::Relaxed);
                            return Err(error);
                        }
                    };
                    if let Err(error) = emit(expected, &plan[expected], audio) {
                        stop.store(true, Ordering::Relaxed);
                        return Err(error);
                    }
                    expected += 1;
                }
                Ok(())
            })();
            drop(receiver);
            outcome
        })
    }

    fn styles_for(&self, voice: &str) -> Result<Arc<Styles>> {
        let directory = self.bundle.voice_dir(voice)?;
        let mut cache = lock(&self.styles);
        if let Some(styles) = cache.get(voice) {
            return Ok(styles.clone());
        }
        let styles = Arc::new(Styles::load(&directory)?);
        cache.insert(voice.to_string(), styles.clone());
        Ok(styles)
    }

    fn estimate(
        &self,
        part: &str,
        styles: &Styles,
        language: Language,
        accentuate: bool,
    ) -> Result<f64> {
        let prepared =
            text::prepare_with(part, &self.accentizer, &self.indexer, language, accentuate)?;
        let duration_text = prepared.text.replace('+', "");
        let encoded = self.indexer.encode(&duration_text);
        let raw = synth::predict_raw(self.sessions.lane(0), encoded.ids, encoded.mask, &styles.dp)?;
        Ok(raw * self.options.duration_scale as f64 / synth::SPEED as f64)
    }

    /// Prepare one chunk and run the four sessions on it, on its own lane.
    fn synthesize_chunk(
        &self,
        lane: &Sessions,
        styles: &Styles,
        chunk: &PlannedChunk,
        with_timestamps: bool,
        cancelled: &AtomicBool,
        live: LiveCancel<'_>,
    ) -> Result<ChunkAudio> {
        if is_cancelled(cancelled, live) {
            return Err(Error::Cancelled);
        }
        let prepared = text::prepare_with(
            &chunk.text,
            &self.accentizer,
            &self.indexer,
            chunk.language,
            chunk.accentuate,
        )?;
        let ids = self.indexer.encode(&prepared.text);
        let duration_text = prepared.text.replace('+', "");
        let duration_ids = self.indexer.encode(&duration_text);
        let wave = synth::synthesize(
            lane,
            styles,
            ids.ids,
            ids.mask,
            duration_ids.ids,
            duration_ids.mask,
            &chunk.options,
        )?;
        let timestamps = if with_timestamps {
            self.chunk_timestamps(lane, styles, chunk, &prepared, &wave)?
        } else {
            Vec::new()
        };
        Ok(ChunkAudio {
            samples: wave.samples,
            timestamps,
        })
    }

    /// Word timestamps of one chunk in chunk-local coordinates; the assembler
    /// shifts the audio and codepoint origins to their place in the utterance.
    fn chunk_timestamps(
        &self,
        lane: &Sessions,
        styles: &Styles,
        chunk: &PlannedChunk,
        prepared: &text::PreparedText,
        wave: &synth::Waveform,
    ) -> Result<Vec<Word>> {
        let open = format!("<{}>", chunk.language.tag());
        let close = format!("</{}>", chunk.language.tag());
        let inner = prepared
            .text
            .strip_prefix(&open)
            .and_then(|rest| rest.strip_suffix(&close))
            .unwrap_or(&prepared.text);
        let predict = |prefix: &str| {
            let encoded = self.indexer.encode(&prefix.replace('+', ""));
            synth::predict_raw(lane, encoded.ids, encoded.mask, &styles.dp)
        };
        timestamps::chunk_timestamps(
            &chunk.source_text,
            inner,
            &prepared.dropped,
            timestamps::ChunkTiming {
                chunk_start: 0,
                audio_start: 0.0,
                audio_end: wave.duration_sec,
                leading_silence: timestamps::leading_silence(&wave.samples),
            },
            predict,
        )
    }
}

/// Samples of silence for `seconds` of pause. One rounding rule shared by the
/// buffered and the streaming path — the two must produce identical audio.
fn pause_samples(seconds: f64) -> usize {
    (seconds * synth::SAMPLE_RATE as f64).round() as usize
}

/// Seconds at `samples` samples into the stream. Offsets come from the integer
/// sample count, so `StreamSummary::duration_sec` equals `samples / rate`
/// instead of a sum of rounded per-part quotients that can drift in the last
/// bits.
fn samples_to_secs(samples: usize) -> f64 {
    samples as f64 / synth::SAMPLE_RATE as f64
}

/// Emit `seconds` of silence as its own stream part, updating the totals.
fn emit_pause(
    summary: &mut StreamSummary,
    emit: &mut dyn FnMut(AudioPart<'_>) -> Result<()>,
    seconds: f64,
    paragraph_break_after: bool,
    chunk_total: usize,
) -> Result<()> {
    let count = pause_samples(seconds);
    if count == 0 {
        return Ok(());
    }
    let silence = vec![0.0f32; count];
    let start_sec = samples_to_secs(summary.samples);
    summary.parts += 1;
    summary.samples += count;
    emit(AudioPart {
        samples: &silence,
        text_start: None,
        paragraph_break_after,
        start_sec,
        chunk_index: None,
        chunk_total,
    })
}

/// Variant recorded by the downloader, falling back to a directory probe.
fn detect_variant(root: &Path) -> Option<(Variant, PathBuf)> {
    let recorded = match std::fs::read_to_string(root.join("installed.json")) {
        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(value) => value
                .get("variant")
                .and_then(|variant| variant.as_str())
                .map(str::to_string),
            Err(error) => {
                warn!(%error, "installed.json is unreadable; probing the variants");
                None
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            warn!(%error, "installed.json is unreadable; probing the variants");
            None
        }
    };
    // The recorded variant wins, but a directory that is not complete must
    // not hide the other one: a partial re-download leaves the old variant
    // loadable while the record already points at the new one.
    let candidates = match recorded.as_deref() {
        Some("int8") => vec![("int8", Variant::Int8), ("fp32", Variant::Fp32)],
        Some("fp32") => vec![("fp32", Variant::Fp32), ("int8", Variant::Int8)],
        _ => vec![("int8", Variant::Int8), ("fp32", Variant::Fp32)],
    };
    candidates.into_iter().find_map(|(name, variant)| {
        let dir = root.join(name);
        dir.join("nn_omograph/tokenizer.json")
            .is_file()
            .then_some((variant, dir))
    })
}

/// Byte spans of sentences, each ending after its trailing whitespace.
fn sentence_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, character)) = chars.next() {
        if matches!(character, '.' | '!' | '?' | '…') {
            let mut end = index + character.len_utf8();
            while let Some(&(next, following)) = chars.peek() {
                if following.is_whitespace() {
                    end = next + following.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            spans.push((start, end));
            start = end;
        }
    }
    if start < text.len() {
        spans.push((start, text.len()));
    }
    if spans.is_empty() {
        spans.push((0, text.len()));
    }
    spans
}

/// Remove every `+` mark from *text*: the ones the neural pass inserted and
/// the manual-stress marks the input carried.
fn strip_marks(text: &str) -> String {
    text.replace('+', "")
}

/// Map each accented character to its character index in `original`.
///
/// Inserted `+` marks map to `None`. The pipeline only drops input combining
/// stress marks and rewrites е → ё, so a greedy alignment is exact; input `+`
/// marks survive and are aligned like any other character.
fn origin_map(original: &str, accented: &str) -> Vec<Option<usize>> {
    let original_chars: Vec<char> = original.chars().collect();
    let mut map = Vec::with_capacity(accented.chars().count());
    let mut next = 0;
    for character in accented.chars() {
        if original_chars
            .get(next)
            .is_some_and(|original| same_letter(*original, character))
        {
            map.push(Some(next));
            next += 1;
            continue;
        }
        if character == '+' {
            map.push(None);
            continue;
        }
        // A dropped input mark (a combining stress) sits between the aligned
        // characters: skip it and try the following original character.
        let mut probe = next;
        while probe < original_chars.len() && !same_letter(original_chars[probe], character) {
            probe += 1;
        }
        if probe < original_chars.len() {
            map.push(Some(probe));
            next = probe + 1;
        } else {
            map.push(None);
        }
    }
    map
}

/// Compare two characters across the pipeline's е → ё substitution.
fn same_letter(original: char, accented: char) -> bool {
    original == accented || matches!((original, accented), ('е', 'ё') | ('ё', 'е'))
}

/// Character offset in `original` of a character offset in `accented`,
/// using the map from [`origin_map`].
///
/// `chunk.start` is a codepoint offset in the accented text, and
/// `segment.text_start` is a codepoint offset too. Treating the chunk start
/// as a byte offset would shift every timestamp after a multi-byte character
/// and slice inside a Cyrillic letter (a panic), so the mapping stays in
/// characters end to end.
fn original_char_offset(original: &str, map: &[Option<usize>], start: usize) -> usize {
    let mut index = start;
    loop {
        match map.get(index) {
            Some(Some(original_char)) => return *original_char,
            Some(None) => index += 1,
            None => return original.chars().count(),
        }
    }
}

/// The contract output rate, taken from the verified bundle manifest.
///
/// The manifest rate must match the rate the model's WAV encoder uses; a
/// bundle that declares anything else is corrupt rather than merely
/// incompatible, because the samples and the declared rate would disagree.
fn contract_sample_rate(manifest_rate: u32) -> Result<tts_engine::SampleRate> {
    if manifest_rate != synth::SAMPLE_RATE {
        return Err(Error::BundleCorrupt(format!(
            "manifest sample rate {manifest_rate} does not match the model rate {}",
            synth::SAMPLE_RATE
        )));
    }
    tts_engine::SampleRate::new(manifest_rate)
        .ok_or_else(|| Error::BundleCorrupt("the manifest sample rate is zero".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserted_marks_do_not_shift_the_source_offsets() {
        let original = "До 1914 года это был поселок.";
        let accented = "До 1914 г+ода +это был пос+ёлок.";
        let map = origin_map(original, accented);
        assert_eq!(strip_marks(accented), "До 1914 года это был посёлок.");
        let word = accented[..accented.find("+это").expect("the marked word is there")]
            .chars()
            .count();
        let expected = original[..original.find("это").expect("the word is there")]
            .chars()
            .count();
        assert_eq!(
            original_char_offset(original, &map, word),
            expected,
            "the inserted mark does not move the word start"
        );
    }

    #[test]
    fn manual_marks_survive_the_alignment() {
        let original = "До г+ода это";
        let accented = "До г+ода +это";
        let map = origin_map(original, accented);
        assert_eq!(
            map,
            vec![
                Some(0),
                Some(1),
                Some(2),
                Some(3),
                Some(4),
                Some(5),
                Some(6),
                Some(7),
                Some(8),
                None,
                Some(9),
                Some(10),
                Some(11),
            ]
        );
        let word = accented[..accented.find("+это").expect("the marked word is there")]
            .chars()
            .count();
        let expected = original[..original.find("это").expect("the word is there")]
            .chars()
            .count();
        assert_eq!(original_char_offset(original, &map, word), expected);
    }

    #[test]
    fn dropped_input_marks_do_not_shift_the_source_offsets() {
        let original = "го\u{301}да";
        let accented = "г+ода";
        let map = origin_map(original, accented);
        assert_eq!(map, vec![Some(0), None, Some(1), Some(3), Some(4)]);
        assert_eq!(
            original_char_offset(original, &map, accented.chars().count()),
            original.chars().count(),
            "the end of the accented text maps to the end of the source"
        );
    }

    /// Regression: a chunk boundary after four Cyrillic characters is the
    /// fifth codepoint but the sixth byte; slicing the accented text by it
    /// panicked inside a letter and produced wrong timestamps.
    #[test]
    fn a_cyrillic_chunk_boundary_maps_by_characters_not_bytes() {
        let original = "Это тест";
        let accented = "Это +тест";
        let map = origin_map(original, accented);
        let start = accented.chars().count() - "тест".chars().count();
        let expected = original.chars().count() - "тест".chars().count();
        assert_eq!(original_char_offset(original, &map, start), expected);
    }

    #[test]
    fn sentences_cover_the_text_without_gaps() {
        let text = "Привет. Мир! Ещё?";
        let spans = sentence_spans(text);
        assert_eq!(spans, vec![(0, 14), (14, 22), (22, text.len())]);
        assert_eq!(
            spans.iter().map(|(s, e)| &text[*s..*e]).collect::<String>(),
            text
        );
    }

    /// What the streaming callbacks received, so the pause accounting is
    /// checked without a model bundle.
    #[derive(Default)]
    struct Parts {
        lens: Vec<usize>,
        starts: Vec<f64>,
        paragraph_after: Vec<bool>,
        all_zero: Vec<bool>,
    }

    impl Parts {
        fn record(&mut self, part: AudioPart<'_>) {
            self.lens.push(part.samples.len());
            self.starts.push(part.start_sec);
            self.paragraph_after.push(part.paragraph_break_after);
            self.all_zero
                .push(part.samples.iter().all(|sample| *sample == 0.0));
        }
    }

    #[test]
    fn pause_samples_is_the_shared_rounding_rule() {
        assert_eq!(pause_samples(0.0), 0);
        assert_eq!(pause_samples(0.2), 8_820);
        assert_eq!(pause_samples(0.25), 11_025);
        assert_eq!(pause_samples(0.001), 44, "rounds, never truncates to zero");
    }

    #[test]
    fn sample_offsets_do_not_drift_like_a_float_sum() {
        // Summing per-part seconds and dividing the total sample count
        // disagree in the last bits for these sizes; the stream derives every
        // offset from the sample count, so it cannot drift.
        assert_ne!(
            samples_to_secs(30_640) + samples_to_secs(57_895),
            samples_to_secs(30_640 + 57_895)
        );
    }

    #[test]
    fn a_zero_length_pause_emits_no_part() {
        let mut summary = StreamSummary::default();
        let mut parts = Parts::default();
        let mut emit = |part: AudioPart<'_>| {
            parts.record(part);
            Ok(())
        };

        emit_pause(&mut summary, &mut emit, 0.0, true, 0).expect("a zero pause cannot fail");

        assert!(parts.lens.is_empty(), "no callback for an empty pause");
        assert_eq!(summary, StreamSummary::default(), "totals stay untouched");
    }

    #[test]
    fn consecutive_pauses_are_offset_by_the_samples_before_them() {
        let mut summary = StreamSummary {
            parts: 1,
            samples: 1_000,
            ..StreamSummary::default()
        };
        let mut parts = Parts::default();
        let mut emit = |part: AudioPart<'_>| {
            parts.record(part);
            Ok(())
        };

        emit_pause(&mut summary, &mut emit, 0.2, false, 3).expect("first pause");
        emit_pause(&mut summary, &mut emit, 0.25, true, 3).expect("second pause");

        assert_eq!(parts.lens, vec![8_820, 11_025]);
        assert_eq!(
            parts.starts,
            vec![samples_to_secs(1_000), samples_to_secs(9_820)],
            "each pause starts where the previous audio ended"
        );
        assert_eq!(parts.paragraph_after, vec![false, true]);
        assert!(
            parts.all_zero.iter().all(|zero| *zero),
            "a pause is silence"
        );
        assert_eq!(summary.parts, 3);
        assert_eq!(summary.samples, 20_845);
    }

    #[test]
    fn lane_split_caps_the_pool_and_never_starves_a_lane() {
        assert_eq!(lane_split(12), (4, 3));
        assert_eq!(lane_split(24), (4, 6));
        assert_eq!(lane_split(4), (4, 1));
        assert_eq!(lane_split(3), (3, 1));
        assert_eq!(lane_split(1), (1, 1));
        assert_eq!(lane_split(0), (1, 1), "a zero budget still yields one lane");
    }

    fn planned(pause_after: PauseAfter) -> PlannedChunk {
        PlannedChunk {
            text: String::new(),
            source_text: String::new(),
            accentuate: true,
            text_start: 0,
            language: Language::Ru,
            options: SynthOptions::default(),
            paragraph_break_after: false,
            pause_after,
        }
    }

    #[test]
    fn the_pause_after_a_chunk_follows_its_kind() {
        let policy = ChunkPolicy {
            limit: tts_contract::Limit::Chars(40),
            pauses: tts_contract::Pauses {
                paragraph_ms: 250,
                segment_ms: 200,
            },
        };

        assert_eq!(chunk_pause(&planned(PauseAfter::None), &policy, 120), None);
        assert_eq!(
            chunk_pause(&planned(PauseAfter::Chunk), &policy, 120),
            Some((0.2, false)),
            "a plain chunk boundary uses the profile's segment pause"
        );
        assert_eq!(
            chunk_pause(&planned(PauseAfter::Paragraph), &policy, 120),
            Some((0.25, true)),
            "a paragraph break uses the profile's paragraph pause"
        );
        assert_eq!(
            chunk_pause(&planned(PauseAfter::Segment), &policy, 120),
            Some((0.12, false)),
            "between segments the caller's pause wins"
        );
    }

    #[test]
    fn the_contract_rate_follows_the_manifest() {
        assert_eq!(
            contract_sample_rate(synth::SAMPLE_RATE)
                .expect("the model rate is valid")
                .get(),
            synth::SAMPLE_RATE
        );
        assert!(matches!(
            contract_sample_rate(24_000),
            Err(Error::BundleCorrupt(_))
        ));
        assert!(matches!(
            contract_sample_rate(0),
            Err(Error::BundleCorrupt(_))
        ));
    }
}
