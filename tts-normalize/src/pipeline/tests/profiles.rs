//! Profile fixtures for the pipeline tests.
//!
//! The real constants live with their engines; the pipeline tests only need the
//! routing capabilities, so they carry their own copies and never depend on an
//! engine crate. [`SILERO_PROFILE`] is the pipeline's own reference contract.

use tts_contract::{
    Charset, Digits, Parentheses, Reading, Route, SingleQuote, Stress, TextProfile, Units,
};

pub use crate::REFERENCE_PROFILE as SILERO_PROFILE;

/// The in-process Silero engine: same contract as the sidecar, but the accentor
/// is ours and an explicit `+` mark survives.
pub static SILERO_NATIVE_PROFILE: TextProfile = TextProfile {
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

/// Piper: Russian and English voices, Latin prose narrated, code read
/// natively, no stress control.
pub static PIPER_PROFILE: TextProfile = TextProfile {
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

/// TeraTTSv2: Russian and English in one engine, stress owned by the engine.
pub static TERATTS_PROFILE: TextProfile = TextProfile {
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

/// A contract that reads Latin, digits, units and code blocks natively, so the
/// gated pipeline paths can be exercised without an engine.
pub static NATIVE_EN_PROFILE: TextProfile = TextProfile {
    languages: &["ru", "en"],
    reads_latin_natively: true,
    route: Route {
        identifier: Reading::Native,
        code_block: Reading::Native,
    },
    digits: Digits::Native,
    units: Units::Native,
    stress: Stress::Manual,
    charset: Charset::Any,
    single_quote: SingleQuote::Keep,
    parentheses: Parentheses::Keep,
};

/// GigaEdge: the model alphabet has no single quote, and its text stage folds
/// quotes to `"`, so the pipeline hands it the double quote.
pub static GIGAEDGE_PROFILE: TextProfile = TextProfile {
    charset: Charset::ModelAlphabet,
    single_quote: SingleQuote::FoldToDouble,
    parentheses: Parentheses::Keep,
    ..SILERO_NATIVE_PROFILE
};
