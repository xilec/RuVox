//! The shared streaming contract over the engine.
//!
//! The engine owns the plan: it turns the normalized text and the pipeline
//! spans into language segments and chunks under `teratts::profile::CHUNK`,
//! then drives the existing streaming synthesis. Spans the engine does not
//! render stay ignored; code-markup delimiters are neutralized without moving
//! a single codepoint, so timestamps and the caller's char mapping keep their
//! coordinates.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tts_contract::TextProfile;
use tts_engine::{
    CancelToken, Error as ContractError, SampleRate, StreamingEngine, Summary, SynthesisInput,
};

use crate::engine::Engine;
use crate::error::Error;
use crate::plan::{neutralize_code_markup, segments_for};
use crate::profile::CHUNK;

impl From<Error> for ContractError {
    fn from(error: Error) -> Self {
        match error {
            Error::BundleNotInstalled(path) => Self::BundleNotInstalled(path),
            Error::BundleCorrupt(message) => Self::BundleCorrupt(message),
            Error::BundleIncompatible { found, expected } => {
                Self::BundleIncompatible { found, expected }
            }
            Error::VoiceUnknown { voice, available } => Self::VoiceUnknown { voice, available },
            Error::InvalidText(message) => Self::InvalidText(message),
            Error::Synthesis(message) => Self::Synthesis(message),
            Error::Cancelled => Self::Cancelled,
        }
    }
}

impl StreamingEngine for Engine {
    fn load(bundle: &Path) -> Result<Self, ContractError> {
        // The plain constructor opens the default lane pool; `load_with_lanes`
        // stays available for tools that must pin the thread count.
        Engine::load(bundle).map_err(ContractError::from)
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

    fn paragraph_pause(&self) -> Duration {
        Duration::from_millis(u64::from(CHUNK.pauses.paragraph_ms))
    }

    fn synthesize(
        &mut self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
        sink: &mut dyn FnMut(&[f32]),
    ) -> Result<Summary, ContractError> {
        // Validation order: voice, then text, then cancellation. Nothing may
        // reach the sink before all three pass.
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
            return Err(ContractError::VoiceUnknown {
                voice: voice.to_string(),
                available,
            });
        }
        if input.text.trim().is_empty() {
            return Err(ContractError::InvalidText(
                "the text is empty after trimming".to_string(),
            ));
        }
        if !input.text.chars().any(char::is_alphanumeric) {
            return Err(ContractError::InvalidText(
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
        let emitted = self.synthesize_stream(
            &segments,
            voice,
            &CHUNK,
            &cancelled,
            CHUNK.pauses.segment_ms,
            &mut |part| {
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
                Ok(())
            },
        );
        match emitted {
            Ok(_) => Ok(Summary {
                sample_rate: self.contract_rate,
                samples,
            }),
            Err(Error::Cancelled) => Err(ContractError::Cancelled),
            Err(error) => Err(error.into()),
        }
    }
}
