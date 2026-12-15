//! The `ttsd` sidecar's text contract and chunk bound.
//!
//! The sidecar drives Silero v5 through Python: it reads Russian only, so every
//! Latin fragment is transliterated, digits and units are expanded by the
//! pipeline, and codepoints outside the model alphabet are dropped, which is why
//! the alphabet is declared here. Stress is [`Stress::None`]: the Python
//! frontend accentuates on its own, but whether it honours an explicit `+` is
//! not verified yet, so the dictionary mark is stripped until the probe (#311)
//! says otherwise.
//!
//! This is the one engine without a Rust crate, so its profile lives next to the
//! subprocess manager instead of an engine crate. It implements the pipeline's
//! reference contract, and the drift guard below fails if the two diverge.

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
    stress: Stress::None,
    charset: Charset::ModelAlphabet,
    single_quote: SingleQuote::Keep,
    parentheses: Parentheses::Drop,
};

/// The model's codepoint bound and the pauses between paragraphs and segments
/// (the model needs none: the pipeline narrates punctuation).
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
    fn profile_matches_the_pipeline_reference_it_implements() {
        assert_eq!(
            PROFILE,
            tts_normalize::REFERENCE_PROFILE,
            "the sidecar profile and the pipeline reference must state the same contract"
        );
    }
}
