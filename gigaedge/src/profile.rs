//! The GigaEdge text contract and its planning data.
//!
//! [`PROFILE`] is what the pipeline needs: a Russian-only acoustic model, so
//! every Latin fragment is narrated and the output is bounded by the model
//! alphabet. The engine predicts stress from its own dictionaries and honours an
//! explicit `+`.
//!
//! [`CHUNK`] describes how the engine splits the text it receives. It is not
//! part of [`tts_contract::TextProfile`]: the engine owns its planning. The
//! engine reads no markup: `<` and `>` are ordinary characters.

use tts_contract::{
    Charset, Chunk, Digits, Limit, Parentheses, Pauses, Reading, Route, SingleQuote, Stress,
    TextProfile, Units,
};

use crate::text::MAX_PARAGRAPH_CHARS;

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
    single_quote: SingleQuote::FoldToDouble,
    parentheses: Parentheses::Keep,
};

/// The acoustic input length and the paragraph/chunk pauses of the frontend.
pub static CHUNK: Chunk = Chunk {
    limit: Limit::Chars(MAX_PARAGRAPH_CHARS),
    pauses: Pauses {
        paragraph_ms: 500,
        segment_ms: 150,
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
    fn planning_data_pins_the_model_limits() {
        assert_eq!(CHUNK.limit, Limit::Chars(MAX_PARAGRAPH_CHARS));
        assert_eq!(CHUNK.paragraph_pause_sec(), 0.5);
        assert_eq!(CHUNK.segment_pause_sec(), 0.15);
        assert_eq!(PROFILE.stress, Stress::Auto);
        assert_eq!(PROFILE.charset, Charset::ModelAlphabet);
        // The stage folds quotes to `"` and the alphabet has no `'`; the
        // pipeline must hand it a character it reads.
        assert_eq!(PROFILE.single_quote, SingleQuote::FoldToDouble);
    }

    #[test]
    fn the_splitter_pauses_follow_the_planning_data() {
        let params = crate::text::SentenceParams::default();
        assert_eq!(params.sentence_pause_ms, CHUNK.pauses.paragraph_ms);
        assert_eq!(params.clause_pause_ms, CHUNK.pauses.segment_ms);
    }
}
