//! The shared streaming contract over the engine.
//!
//! GigaEdge owns its text planning: it takes the normalized text, splits it
//! into sentences bounded by its own limit, stresses and prepares each one, and
//! emits every decoded acoustic chunk as soon as the model returns it. Spans
//! are input annotations the Russian-only frontend does not render, so an
//! engine that receives them ignores them rather than misreading the markup:
//! `<` and `>` are ordinary characters here.

use std::path::Path;
use std::time::Duration;

use tts_contract::TextProfile;
use tts_engine::{
    CancelToken, Error as ContractError, SampleRate, StreamingEngine, Summary, SynthesisInput,
};

use crate::engine::{Engine, EngineParams};
use crate::error::Error;
use crate::format::format;
use crate::text::split_sentences;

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
        // `load_with` keeps the plain constructor and the parameterized one on
        // the same verified path.
        Engine::load_with(bundle, &EngineParams::default()).map_err(ContractError::from)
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

    fn paragraph_pause(&self) -> Duration {
        Duration::from_millis(u64::from(crate::profile::CHUNK.pauses.paragraph_ms))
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
        let available = self.voice_ids();
        let speaker = self
            .bundle
            .manifest()
            .voice(voice)
            .map(|voice| i64::from(voice.speaker))
            .ok_or_else(|| ContractError::VoiceUnknown {
                voice: voice.to_string(),
                available: available.join(", "),
            })?;
        if input.text.trim().is_empty() {
            return Err(ContractError::InvalidText(
                "the text is empty after trimming".to_string(),
            ));
        }
        if cancel.is_cancelled() {
            return Err(ContractError::Cancelled);
        }

        let formatted = format(input.text);
        if formatted.text().trim().is_empty() {
            return Err(ContractError::InvalidText(
                "the text has no readable characters".to_string(),
            ));
        }

        let sentences = split_sentences(formatted.text(), &self.sentence_params);
        let rate = u64::from(self.contract_rate.get());
        let mut samples = 0u64;

        for (index, sentence) in sentences.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(ContractError::Cancelled);
            }
            if sentence.range.is_empty() || sentence.range.end() > formatted.len() {
                continue;
            }
            let slice = &formatted.text()[sentence.range.begin..sentence.range.end()];
            let items = self.stresser.stress(slice)?;
            let (prepared, dropped) = self.stresser.prepare(&items, &self.alphabet)?;
            if !dropped.is_empty() {
                tracing::debug!(
                    dropped = ?dropped,
                    "the voice alphabet does not contain these codepoints; a separator became a space"
                );
            }
            self.model.start(&prepared, speaker)?;
            if !self.model.finished() {
                loop {
                    if cancel.is_cancelled() {
                        return Err(ContractError::Cancelled);
                    }
                    let chunk = self.model.next_chunk()?;
                    if chunk.is_empty() {
                        break;
                    }
                    sink(&chunk);
                    samples += chunk.len() as u64;
                    // Poll after the sink as well: a sink is allowed to cancel
                    // the token from inside its own call (G9).
                    if cancel.is_cancelled() {
                        return Err(ContractError::Cancelled);
                    }
                }
            }
            let last = index + 1 == sentences.len();
            if !last && sentence.pause_after_ms > 0 {
                let pause = u64::from(sentence.pause_after_ms) * rate / 1000;
                if pause > 0 {
                    let silence = vec![0.0f32; pause as usize];
                    sink(&silence);
                    samples += silence.len() as u64;
                    if cancel.is_cancelled() {
                        return Err(ContractError::Cancelled);
                    }
                }
            }
        }

        Ok(Summary {
            sample_rate: self.contract_rate,
            samples,
        })
    }
}
