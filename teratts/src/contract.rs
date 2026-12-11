//! The shared streaming and timed contracts over the engine.
//!
//! The engine owns the plan: it turns the normalized text and the pipeline
//! spans into language segments and chunks under `teratts::profile::CHUNK`,
//! then drives the existing streaming synthesis. Spans the engine does not
//! render stay ignored; code-markup delimiters are neutralized without moving
//! a single codepoint, so timestamps and the caller's char mapping keep their
//! coordinates. Both contract methods use the same internal loop as the
//! inherent streaming API.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tts_contract::{TextProfile, TextReadability};
use tts_engine::{
    CancelToken, Error, SampleRate, StreamingEngine, Summary, SynthesisInput, TimedEngine,
    TimedWord,
};

use crate::engine::{AudioPart, Engine};
use crate::plan::{neutralize_code_markup, segments_for};
use crate::profile::CHUNK;

/// Extra outputs of the shared synthesis call. The audio sink is always
/// present; word timings and chunk progress are collected only when a host
/// asks for them, so the plain path does not pay for the duration predictor.
enum Output<'a> {
    Audio,
    Timed {
        words: &'a mut Vec<TimedWord>,
        progress: &'a mut dyn FnMut(u64, u64),
    },
}

impl Engine {
    /// The one path behind `StreamingEngine::synthesize` and
    /// `TimedEngine::synthesize_timed`.
    fn contract_synthesize(
        &self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
        sink: &mut dyn FnMut(&[f32]),
        mut output: Output<'_>,
    ) -> Result<Summary, Error> {
        // Validation order: voice, then text, then cancellation. Nothing may
        // reach the sink, words or progress before all three pass.
        let available = self
            .contract_voices
            .iter()
            .map(|voice| voice.id.as_str())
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

        // The model reads `<`/`>` as tag syntax; inside a code span they are
        // ordinary comparison operators. Replacing them with spaces keeps the
        // codepoint coordinates, so the plan and the word ranges stay aligned.
        let text = neutralize_code_markup(input.text.to_string(), input.spans);
        let segments = segments_for(&text, input.spans);

        // The token is polled before the first emit through this flag and
        // after every sink call; the engine polls it between chunks too.
        let cancelled = AtomicBool::new(cancel.is_cancelled());
        let mut samples = 0u64;
        let mut progress_started = false;
        let mut collected = Vec::new();
        let words = match &output {
            Output::Audio => None,
            Output::Timed { .. } => Some(&mut collected),
        };
        let live = || cancel.is_cancelled();
        let result = self.synthesize_stream_impl(
            &segments,
            voice,
            &CHUNK,
            &cancelled,
            Some(&live),
            CHUNK.pauses.segment_ms,
            words,
            &mut |part: AudioPart<'_>| {
                if cancel.is_cancelled() {
                    cancelled.store(true, Ordering::Relaxed);
                    return Err(Error::Cancelled);
                }
                if let Output::Timed { progress, .. } = &mut output {
                    if !progress_started {
                        progress_started = true;
                        progress(0, part.chunk_total as u64);
                    }
                }
                if cancel.is_cancelled() {
                    cancelled.store(true, Ordering::Relaxed);
                    return Err(Error::Cancelled);
                }
                sink(part.samples);
                samples += part.samples.len() as u64;
                if cancel.is_cancelled() {
                    cancelled.store(true, Ordering::Relaxed);
                    return Err(Error::Cancelled);
                }
                if let Output::Timed { progress, .. } = &mut output {
                    // Pause parts have no chunk index; one report per finished
                    // chunk keeps the host's ETA window stable.
                    if let Some(index) = part.chunk_index {
                        progress(index as u64 + 1, part.chunk_total as u64);
                    }
                }
                if cancel.is_cancelled() {
                    cancelled.store(true, Ordering::Relaxed);
                    return Err(Error::Cancelled);
                }
                Ok(())
            },
        );
        result.map(|_| {
            if let Output::Timed { words: out, .. } = output {
                out.extend(collected);
            }
            Summary {
                sample_rate: self.contract_rate,
                samples,
            }
        })
    }
}

impl StreamingEngine for Engine {
    fn load(bundle: &Path) -> Result<Self, Error> {
        // The plain constructor opens the default lane pool; `load_with_lanes`
        // stays available for tools that must pin the thread count.
        Engine::load(bundle)
    }

    fn engine_id(&self) -> &'static str {
        "terattsv2-distilled"
    }

    fn sample_rate(&self) -> SampleRate {
        self.contract_rate
    }

    fn voices(&self) -> &[tts_engine::Voice] {
        &self.contract_voices
    }

    fn text_profile(&self) -> &'static TextProfile {
        &crate::profile::PROFILE
    }

    fn text_readability(&self, text: &str) -> TextReadability {
        Engine::text_readability(self, text)
    }

    /// Silence the chunker inserts after a paragraph break inside one
    /// language segment. A paragraph break that also crosses a span boundary
    /// currently falls back to the 40 ms segment pause; the declared value
    /// stays the engine's paragraph model either way.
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
        self.contract_synthesize(input, voice, cancel, sink, Output::Audio)
    }
}

impl TimedEngine for Engine {
    fn synthesize_timed(
        &mut self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
        sink: &mut dyn FnMut(&[f32]),
        words: &mut Vec<TimedWord>,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Summary, Error> {
        self.contract_synthesize(
            input,
            voice,
            cancel,
            sink,
            Output::Timed { words, progress },
        )
    }
}
