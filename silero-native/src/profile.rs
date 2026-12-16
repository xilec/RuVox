//! The Silero v5 text contract and its planning data.
//!
//! [`PROFILE`] is what the pipeline needs: Russian only, so every Latin fragment
//! is narrated, and the model alphabet bounds the output. The accentor is ours,
//! so an explicit `+` survives ([`Stress::Auto`]).
//!
//! [`CHUNK`] bounds one synthesis call. It is not part of
//! [`tts_contract::TextProfile`]: the engine owns its planning, and the constant
//! matches [`crate::chunking::MAX_CHUNK_SIZE`].

use tts_contract::{
    Charset, Chunk, Digits, Limit, Parentheses, Pauses, Reading, Route, SingleQuote, Stress,
    TextProfile, Units,
};

/// The text contract the pipeline normalizes for.
pub static PROFILE: TextProfile = TextProfile {
    languages: &["ru"],
    reads_latin_natively: false,
    route: Route {
        identifier: Reading::Narrate,
        code_block: Reading::Narrate,
    },
    digits: Digits::Expanded,
    units: Units::Expanded,
    stress: Stress::Auto,
    charset: Charset::ModelAlphabet,
    single_quote: SingleQuote::Keep,
    parentheses: Parentheses::Drop,
};

/// The codepoint bound of one synthesis call and the pauses between paragraphs
/// and segments (the model needs none: the pipeline narrates punctuation).
pub static CHUNK: Chunk = Chunk {
    limit: Limit::Chars(900),
    pauses: Pauses {
        paragraph_ms: 0,
        segment_ms: 0,
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_satisfies_its_invariants() {
        assert_eq!(PROFILE.validate(), Ok(()));
    }

    #[test]
    fn chunk_matches_the_chunking_constant() {
        assert_eq!(CHUNK.limit, Limit::Chars(crate::chunking::MAX_CHUNK_SIZE));
        assert_eq!(CHUNK.paragraph_pause_sec(), 0.0);
        assert_eq!(CHUNK.segment_pause_sec(), 0.0);
    }
}
