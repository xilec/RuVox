//! The Piper text contract and its chunk bound.
//!
//! Piper runs the eSpeak-ng frontend, has no stress control of its own and
//! sanitizes anything the pipeline leaves. The #311 probe accepted a raw code
//! block read by the Russian voice, while transliteration still sounds better
//! for prose, so only the code-block route is `Native` and the profile declares
//! no native Latin reading: requesting `native` on Piper falls back to
//! narration. The code route needs a language to annotate its span with, hence
//! `en` in the language list; the list means "the engine accepts the language",
//! not "the pipeline routes every fragment to it".

use tts_contract::{
    Charset, Chunk, Digits, Limit, Parentheses, Pauses, Reading, Route, SingleQuote, Stress,
    TextProfile, Units,
};

/// The text contract the pipeline normalizes for.
pub static PROFILE: TextProfile = TextProfile {
    languages: &["ru", "en"],
    reads_latin_natively: false,
    route: Route {
        identifier: Reading::Narrate,
        code_block: Reading::Native,
    },
    digits: Digits::Expanded,
    units: Units::Expanded,
    stress: Stress::None,
    charset: Charset::Any,
    single_quote: SingleQuote::Keep,
    parentheses: Parentheses::Keep,
};

/// The memory bound of one synthesis call and the paragraph pause eSpeak needs.
///
/// Piper's VITS encoder grows activation memory quadratically with input length
/// (#155): a single unchunked inference over ~22 KB of text requests multi-GB
/// tensors and can freeze the machine. Measured peak process RSS per
/// single-chunk inference (`piper_chunk_limit_probe`, ruslan voice): 300 cp →
/// ~0.5 GB, 600 cp → ~0.9 GB, 1800 cp → ~3 GB, while per-codepoint synthesis
/// time is nearly flat across that range. The 500 cp bound (≈3-5 sentences)
/// sits safely below the 600-point ~0.9 GB peak while keeping chunks big enough
/// for natural sentence grouping. The 450 ms pause exists because eSpeak-ng
/// reads a blank line as a plain space.
pub static CHUNK: Chunk = Chunk {
    limit: Limit::Chars(500),
    pauses: Pauses {
        paragraph_ms: 450,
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
    fn chunk_limit_is_the_measured_memory_bound() {
        assert_eq!(CHUNK.char_limit(), Some(500));
        assert_eq!(CHUNK.paragraph_pause_sec(), 0.45);
        assert_eq!(CHUNK.segment_pause_sec(), 0.0);
    }
}
