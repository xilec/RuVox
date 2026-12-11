//! The shared streaming contract over the engine.
//!
//! Silero owns its text planning: it strips the pipeline's markup, splits the
//! text under the char bound of [`CHUNK`], stresses and prepares every chunk,
//! and emits each decoded chunk as soon as the model returns it. The model
//! alphabet covers Russian punctuation, so the engine narrates a paragraph
//! break instead of inserting silence — [`StreamingEngine::paragraph_pause`]
//! is zero and the contract's pause check does not apply.

use std::path::Path;
use std::time::Duration;

use tts_contract::{TextProfile, TextReadability};
use tts_engine::{CancelToken, Error, SampleRate, StreamingEngine, Summary, SynthesisInput};

use crate::profile::CHUNK;
use crate::{SileroNative, frontend};

impl StreamingEngine for SileroNative {
    fn load(bundle: &Path) -> Result<Self, Error> {
        // The contract renders at the declared default rate; `load_with_rate`
        // keeps the engine's other rates (8 kHz and 48 kHz) reachable for
        // hosts that need them.
        let chunk_limit = CHUNK
            .char_limit()
            .expect("the Silero chunk plan is char-bounded");
        SileroNative::load(bundle, chunk_limit)
    }

    fn engine_id(&self) -> &'static str {
        "silero-native-v5"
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
        self.engine.text_readability(text)
    }

    /// The model narrates punctuation, so a paragraph break is spoken, not
    /// padded; the declared `CHUNK` pause is zero for the same reason.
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
        // Spans are annotations the model alphabet cannot render, and the
        // contract hands back no char mapping: the strip keeps the engine on
        // its own (stripped) coordinates.
        let text = frontend::text::strip_unsupported_markup(input.text);
        if text.trim().is_empty() {
            return Err(Error::InvalidText(
                "the text is empty after trimming".to_string(),
            ));
        }
        if !text.chars().any(char::is_alphanumeric) {
            return Err(Error::InvalidText(
                "the text has no words to speak".to_string(),
            ));
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }

        let rate = self.contract_rate.get();
        let mut samples = 0u64;
        self.synthesize_chunks(
            &text,
            voice,
            rate,
            Some(&|| cancel.is_cancelled()),
            &mut |mut output| {
                // G1 states the sink range: the decoder is not clipped, the
                // contract output is.
                for sample in &mut output.output.samples {
                    *sample = sample.clamp(-1.0, 1.0);
                }
                if output.output.samples.is_empty() {
                    return Ok(());
                }
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                sink(&output.output.samples);
                samples += output.output.samples.len() as u64;
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                Ok(())
            },
            &mut |_, _| {},
        )?;
        Ok(Summary {
            sample_rate: self.contract_rate,
            samples,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine advertises the contract default, and `load_with_rate` is the
    /// only way to a different one — checked without a bundle by looking at the
    /// constants the two entries share.
    #[test]
    fn default_contract_rate_is_a_supported_bundle_rate() {
        assert_eq!(crate::DEFAULT_CONTRACT_RATE, 24_000);
        assert_eq!(
            CHUNK.paragraph_pause_sec(),
            0.0,
            "the model narrates the break"
        );
    }
}
