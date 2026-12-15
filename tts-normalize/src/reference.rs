//! The strict reference profile behind the compatibility entry points.
//!
//! [`REFERENCE_PROFILE`] is not an engine profile: it is the strictest text
//! contract the pipeline's compatibility entry points use, kept so
//! [`crate::pipeline::TTSPipeline::process_with_char_mapping`] and
//! [`crate::pipeline::TTSPipeline::builtin_contains`] keep working without an
//! engine. Engine crates declare their own profiles, and the application owns
//! the registry that maps an engine kind to one.

use tts_contract::{
    Charset, Digits, Parentheses, Reading, Route, SingleQuote, Stress, TextProfile, Units,
};

/// The strict Russian-only contract: every Latin fragment is narrated, digits
/// and units are expanded, no stress mark survives, and the model alphabet
/// bounds the output.
pub static REFERENCE_PROFILE: TextProfile = TextProfile {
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
