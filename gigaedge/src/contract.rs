//! The shared streaming and timed contracts over the engine.
//!
//! GigaEdge owns its text planning: it takes the normalized text, splits it
//! into sentences bounded by its own limit, stresses and prepares each one, and
//! emits every decoded acoustic chunk as soon as the model returns it. The
//! shared methods forward to the same loop as the inherent buffered API, so a
//! host and a tool cannot see different timelines.

use std::path::Path;
use std::time::Duration;

use tts_contract::{TextProfile, TextReadability};
use tts_engine::{
    CancelToken, Error, SampleRate, StreamingEngine, Summary, SynthesisInput, TimedEngine,
    TimedWord,
};

use crate::engine::{Engine, timed_words};

impl StreamingEngine for Engine {
    fn load(bundle: &Path) -> Result<Self, Error> {
        // `load_with` keeps the plain constructor and the parameterized one on
        // the same verified path.
        Engine::load_with(bundle, &crate::engine::EngineParams::default())
    }

    fn engine_id(&self) -> &'static str {
        "gigaedge-tts"
    }

    fn sample_rate(&self) -> SampleRate {
        self.contract_rate
    }

    fn voices(&self) -> &[tts_engine::Voice] {
        &self.voices
    }

    fn text_profile(&self) -> &'static TextProfile {
        &crate::profile::PROFILE
    }

    fn text_readability(&self, text: &str) -> TextReadability {
        Engine::text_readability(self, text)
    }

    fn paragraph_pause(&self) -> Duration {
        Duration::from_millis(u64::from(self.sentence_params.sentence_pause_ms))
    }

    fn synthesize(
        &mut self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
        sink: &mut dyn FnMut(&[f32]),
    ) -> Result<Summary, Error> {
        let run = self.synthesize_impl(
            input.text,
            voice,
            &|| cancel.is_cancelled(),
            sink,
            &mut |_, _| {},
        )?;
        Ok(Summary {
            sample_rate: run.sample_rate,
            samples: run.samples as u64,
        })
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
        let run =
            self.synthesize_impl(input.text, voice, &|| cancel.is_cancelled(), sink, progress)?;
        // The loop keeps source byte ranges; the shared contract counts
        // codepoints, so the conversion is one engine-side step.
        words.extend(timed_words(input.text, run.words));
        Ok(Summary {
            sample_rate: run.sample_rate,
            samples: run.samples as u64,
        })
    }
}
