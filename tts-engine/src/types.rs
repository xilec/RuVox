//! Runtime types shared by hosts and engines.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tts_contract::Span;

/// The output sample rate of a loaded engine.
///
/// The rate is fixed for the lifetime of an instance and equals the bundle
/// manifest rate. The newtype makes an accidental zero impossible to pass to a
/// consumer that divides by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SampleRate(NonZeroU32);

impl SampleRate {
    /// Builds a rate from a value that is already known to be non-zero.
    pub const fn from_nonzero(hertz: NonZeroU32) -> Self {
        Self(hertz)
    }

    /// Builds a rate, returning `None` for zero.
    pub fn new(hertz: u32) -> Option<Self> {
        NonZeroU32::new(hertz).map(Self)
    }

    /// The rate in hertz.
    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

impl TryFrom<u32> for SampleRate {
    type Error = ZeroSampleRate;

    fn try_from(hertz: u32) -> Result<Self, Self::Error> {
        Self::new(hertz).ok_or(ZeroSampleRate)
    }
}

impl std::fmt::Display for SampleRate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} Hz", self.0)
    }
}

/// A zero sample rate was supplied where a real one is required.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("sample rate must be non-zero")]
pub struct ZeroSampleRate;

/// One voice advertised by a loaded engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    /// The engine-specific voice id hosts pass back to synthesis.
    pub id: String,
    /// The language the voice speaks, as a profile language code (`ru`, `en`).
    pub language: String,
}

/// A cancellation handle shared between a host and one synthesis call.
///
/// The engine polls the token before the first sink call and between chunks; a
/// host that must stop cancels it. Cloning shares the same flag.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// Creates an uncancelled token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the engine to stop.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// One synthesis request: normalized text plus the pipeline's span annotations.
///
/// `spans` are sorted, non-overlapping and non-empty codepoint ranges inside
/// `text`. An engine renders the kinds it knows and ignores the rest; it never
/// panics on a malformed set.
#[derive(Debug, Clone, Copy)]
pub struct SynthesisInput<'a> {
    /// The normalized text to read.
    pub text: &'a str,
    /// What the pipeline decided about fragments of the text.
    pub spans: &'a [Span],
}

impl<'a> SynthesisInput<'a> {
    /// Builds an input with spans.
    pub const fn new(text: &'a str, spans: &'a [Span]) -> Self {
        Self { text, spans }
    }

    /// Builds an input without span annotations.
    pub const fn without_spans(text: &'a str) -> Self {
        Self { text, spans: &[] }
    }
}

/// What one synthesis call produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    /// The engine rate, copied from [`crate::StreamingEngine::sample_rate`].
    pub sample_rate: SampleRate,
    /// Total number of samples emitted through the sink.
    pub samples: u64,
}

/// One word of a timed synthesis, in normalized-text codepoint coordinates.
///
/// `start_char`/`end_char` are a half-open range in `SynthesisInput::text`
/// codepoints (not UTF-8 bytes or UTF-16 units). `start`/`end` are seconds from
/// the beginning of the utterance. A host maps the range back to original text
/// with its own char mapping.
#[derive(Debug, Clone, PartialEq)]
pub struct TimedWord {
    /// The word as it appears in the normalized text, without stress hints.
    pub word: String,
    /// Start in seconds from the beginning of the utterance.
    pub start: f64,
    /// End in seconds.
    pub end: f64,
    /// Inclusive start codepoint in the normalized text.
    pub start_char: usize,
    /// Exclusive end codepoint in the normalized text.
    pub end_char: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_sample_rate_is_rejected() {
        assert_eq!(SampleRate::try_from(0), Err(ZeroSampleRate));
        assert!(SampleRate::new(0).is_none());
        assert_eq!(
            SampleRate::try_from(24_000).map(SampleRate::get),
            Ok(24_000)
        );
        assert_eq!(SampleRate::new(44_100).unwrap().to_string(), "44100 Hz");
    }

    #[test]
    fn cancel_token_clones_share_the_flag() {
        let token = CancelToken::new();
        let clone = token.clone();
        assert!(!token.is_cancelled());
        clone.cancel();
        assert!(token.is_cancelled());
        assert!(clone.is_cancelled());
    }
}
