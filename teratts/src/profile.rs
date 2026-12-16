//! The TeraTTSv2 text contract and its planning data.
//!
//! [`PROFILE`] is what the pipeline needs: the engine reads Russian and English
//! prose natively, routes identifiers and fenced code blocks the same way, and
//! owns stress (an explicit `+` from the user dictionary always wins).
//!
//! [`CHUNK`] describes how the engine splits the text it receives. It is not
//! part of [`tts_contract::TextProfile`]: the engine owns its planning, so a host
//! that still calls the segment-level API reads it from here instead of
//! re-declaring model limits. Markup (`<ru>`/`<en>` tags) is emitted by the
//! engine's own frontend and needs no shared constant.

use tts_contract::{
    Charset, Chunk, Digits, Limit, Parentheses, Pauses, Reading, Route, SingleQuote, Stress,
    TextProfile, Units,
};

/// The text contract the pipeline normalizes for.
pub static PROFILE: TextProfile = TextProfile {
    languages: &["ru", "en"],
    reads_latin_natively: true,
    route: Route {
        identifier: Reading::Native,
        code_block: Reading::Native,
    },
    digits: Digits::Expanded,
    units: Units::Expanded,
    stress: Stress::Manual,
    charset: Charset::ModelAlphabet,
    single_quote: SingleQuote::Keep,
    parentheses: Parentheses::Keep,
};

/// The decoder's call limit and the pauses between paragraphs and segments.
pub static CHUNK: Chunk = Chunk {
    limit: Limit::Secs(20),
    pauses: Pauses {
        paragraph_ms: 250,
        segment_ms: 40,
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
        assert_eq!(CHUNK.limit, Limit::Secs(20));
        assert_eq!(CHUNK.paragraph_pause_sec(), 0.25);
        assert_eq!(CHUNK.segment_pause_sec(), 0.04);
        assert_eq!(PROFILE.stress, Stress::Manual);
        assert_eq!(PROFILE.charset, Charset::ModelAlphabet);
    }
}
