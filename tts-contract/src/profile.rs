//! Data-only description of what a TTS engine can read.
//!
//! The profile covers text preparation only: the pipeline reads it to decide
//! which fragments it must rewrite, and the engine adapter reads it to decide
//! what to do with the fragments the pipeline left alone. Engine planning data
//! (chunk bounds, pauses, markup syntax) is declared by the engine next to its
//! text code and is deliberately not part of this struct. It holds data only —
//! no callbacks, no trait objects — so it can be shared by two independent
//! crates, copied, logged and asserted in tests.

use std::borrow::Cow;
use std::fmt;

/// What happens to one kind of fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// The pipeline rewrites the fragment into Russian — the compensation a
    /// Russian-only engine needs.
    Narrate,
    /// The fragment survives untouched and the adapter reads it in its own
    /// language.
    Native,
}

/// Per-kind routing decisions the engine makes for itself.
///
/// Only kinds with a decided answer are routed here. A kind gains its field
/// when evidence for a `Native` route exists, never as an unimplemented
/// placeholder: a `Native` value that no phase honours would silently produce
/// narrate behavior.
///
/// Latin prose is deliberately absent: whether English words sound English or
/// Russian is the listener's preference, not a property of the model. The
/// profile only states whether the engine *can* read them
/// ([`TextProfile::reads_latin_natively`]); the pipeline resolves the
/// preference against that capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    /// A code identifier or a part of one, e.g. "getUserData", "snake_case".
    pub identifier: Reading,
    /// A fenced code block the pipeline would otherwise read out in Russian.
    pub code_block: Reading,
}

impl Route {
    /// Whether any routed kind is left to the engine.
    pub fn any_native(&self) -> bool {
        self.identifier == Reading::Native || self.code_block == Reading::Native
    }
}

/// Digits: expanded into words by the pipeline, or read by the engine itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Digits {
    /// The pipeline expands every number, date, time, range and version.
    Expanded,
    /// The pipeline leaves digits untouched; the engine reads them.
    Native,
}

/// Units attached to a number (`%`, `км/ч`, `₽`, `ГБ`): expanded into words by
/// the pipeline, or read by the engine itself.
///
/// Separate from [`Digits`] because the two decisions differ: a number reading
/// is engine data, while a unit reading is language data — "пятьдесят
/// процентов" and "fifty percent" are different words for the same fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    /// The pipeline expands percentages, sizes and currency into words.
    Expanded,
    /// The pipeline leaves units untouched; the engine reads them.
    Native,
}

/// Stress handling.
///
/// The pipeline is the renderer: a user-dictionary entry may carry one `+`
/// before a vowel, and the pipeline keeps that mark in the replacement exactly
/// when this value is not [`Stress::None`]. What the mark means afterwards is
/// the engine's business — an [`Stress::Auto`] engine that predicts stress
/// itself treats an explicit mark as an override, a [`Stress::Manual`] one
/// reads only what it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stress {
    /// No stress control: the mark is removed from the replacement and the
    /// adapter adds nothing.
    None,
    /// Automatic stress; an explicit mark from the user dictionary overtakes
    /// automatic stress for that word.
    Auto,
    /// Only explicit marks are rendered — no automatic stress.
    Manual,
}

/// What the engine accepts as codepoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charset {
    /// Any codepoint the pipeline emits.
    Any,
    /// The engine filters against the model's own symbol table (a codepoint
    /// outside it is dropped silently). The adapter MUST filter; the pipeline
    /// never does, and must not rely on the engine having dropped anything.
    ModelAlphabet,
}

/// What an engine's text frontend would do with a string's characters.
///
/// The probe answers from the engine's own alphabet: the app never keeps a
/// copy of a model's symbol table. `Unknown` is the safe default — an engine
/// without a model alphabet (an eSpeak frontend) cannot answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextReadability {
    /// The frontend reads every character of the probed string.
    Readable,
    /// The frontend would silently drop `character` at `char_index`.
    Unreadable {
        /// The first character the frontend would drop.
        character: char,
        /// Zero-based character index of `character` in the probed string.
        char_index: usize,
    },
    /// The engine has no alphabet the contract can express.
    Unknown,
}

/// What happens to a straight single quote in the text.
///
/// The pipeline folds typographic quotes to their ASCII form either way
/// (`’` and `‘` become `'`); this decides whether the ASCII form survives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingleQuote {
    /// The text keeps `'`: the engine's own text stage decides what it is.
    Keep,
    /// The pipeline rewrites `'` to `"`.
    ///
    /// For an engine whose stage folds the double quote to its own symbol but
    /// has no reading for the single one. Handing it a `'` would lose the
    /// character silently; the double quote is the spelling the engine reads.
    FoldToDouble,
}

/// What happens to parentheses in prose.
///
/// Parentheses carry no word content, but a model alphabet without them drops
/// the glyphs silently and can glue the surrounding words. A profile whose
/// alphabet lacks them asks the pipeline to drop them as a word boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parentheses {
    /// Parentheses reach the engine; its own text stage reads or ignores them.
    Keep,
    /// The pipeline drops them as a word boundary.
    Drop,
}

/// Markup the adapter wraps around a [`Reading::Native`] span.
///
/// The pipeline never emits markup: tags belong to the engine call, not to the
/// text. Variants stay parameterless so a new syntax becomes an explicit
/// choice instead of a configuration string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    /// No tags: the engine reads mixed-language text as it arrives.
    None,
    /// A tag per language code, e.g. `<ru>…</ru>` and `<en>…</en>`.
    RuEnTags,
    /// One generic tag carrying the language as an attribute, e.g.
    /// `<lang="en">…</lang>`.
    LangTag,
}

impl Markup {
    /// Wraps `text` for the given language code, or returns it unchanged when
    /// the engine needs no markup.
    pub fn wrap<'a>(&self, language: &str, text: &'a str) -> Cow<'a, str> {
        match self {
            Markup::None => Cow::Borrowed(text),
            Markup::RuEnTags => Cow::Owned(format!("<{language}>{text}</{language}>")),
            Markup::LangTag => Cow::Owned(format!("<lang=\"{language}\">{text}</lang>")),
        }
    }
}

/// The unit of the per-call synthesis limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// Codepoints of normalized text.
    Chars(usize),
    /// Seconds of produced audio (for engines limited by decoder context).
    Secs(u32),
}

/// Silences the engine inserts, in milliseconds; `0` means "insert nothing".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pauses {
    /// Inserted where the source had a paragraph break.
    pub paragraph_ms: u32,
    /// Inserted at a language-segment boundary.
    pub segment_ms: u32,
}

/// Chunking limits and pauses for one engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk {
    pub limit: Limit,
    pub pauses: Pauses,
}

impl Chunk {
    /// The codepoint limit, when the engine declares one.
    pub fn char_limit(&self) -> Option<usize> {
        match self.limit {
            Limit::Chars(chars) => Some(chars),
            Limit::Secs(_) => None,
        }
    }

    /// Silence inserted after a paragraph break, in seconds.
    pub fn paragraph_pause_sec(&self) -> f64 {
        f64::from(self.pauses.paragraph_ms) / 1000.0
    }

    /// Silence inserted at a language-segment boundary, in seconds.
    pub fn segment_pause_sec(&self) -> f64 {
        f64::from(self.pauses.segment_ms) / 1000.0
    }
}

/// What the pipeline and the adapter need to know about one engine's text.
///
/// Engine planning data (chunk bounds, pauses, markup syntax) is deliberately
/// absent: the engine owns how it splits and tags the text it receives, so a
/// profile states only what the pipeline must rewrite or leave alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextProfile {
    /// Language codes the engine accepts natively. Every voice of the engine
    /// inherits this list: a voice-level capability is deliberately not
    /// modelled until a voice catalogue can supply one.
    pub languages: &'static [&'static str],
    /// Whether the engine can read a Latin run in prose in English, e.g.
    /// "Kubernetes" inside a Russian sentence.
    ///
    /// A capability, never a policy: the user's English reading setting decides
    /// whether it is used (see `text-pipeline`). Requires `"en"` among
    /// [`Self::languages`], because a native prose span is annotated with the
    /// language it is read in.
    pub reads_latin_natively: bool,
    pub route: Route,
    pub digits: Digits,
    pub units: Units,
    pub stress: Stress,
    pub charset: Charset,
    /// Whether a straight single quote reaches the engine or is folded to the
    /// double quote it reads.
    pub single_quote: SingleQuote,
    /// Whether prose parentheses reach the engine or are dropped by the
    /// pipeline as a word boundary.
    pub parentheses: Parentheses,
}

impl TextProfile {
    /// Whether the engine reads `language` natively.
    pub fn reads_natively(&self, language: &str) -> bool {
        self.languages.contains(&language)
    }

    /// The first language this engine reads natively that is not Russian.
    ///
    /// A `Native` fragment is read in that language, so it is also the language
    /// a span annotation carries.
    pub fn native_language(&self) -> Option<&'static str> {
        self.languages.iter().copied().find(|lang| *lang != "ru")
    }

    /// Checks the cross-field invariants a profile must satisfy.
    pub fn validate(&self) -> Result<(), ProfileError> {
        // A native English reading is annotated with `en`, so the profile must
        // list it; claiming the capability without the language is a data
        // error, not a runtime state.
        if self.reads_latin_natively && !self.languages.contains(&"en") {
            return Err(ProfileError::NativeLatinWithoutEnglish);
        }
        // A `Native` fragment is read, and its span annotated, in one of the
        // engine's own languages; Russian-only profiles have none to offer.
        if self.route.any_native() && !self.languages.iter().any(|lang| *lang != "ru") {
            return Err(ProfileError::NativeWithoutLanguage);
        }
        // A unit reading spells the number out ("пятьдесят процентов"), so the
        // pipeline cannot expand units while the engine reads the number.
        if self.units == Units::Expanded && self.digits == Digits::Native {
            return Err(ProfileError::ExpandedUnitsWithoutDigits);
        }
        // An engine that reads identifiers natively reads Latin by definition,
        // so a profile may not route them Native without the capability that
        // justifies it.
        if self.route.identifier == Reading::Native && !self.reads_latin_natively {
            return Err(ProfileError::NativeIdentifierWithoutLatinReading);
        }
        Ok(())
    }
}

/// A violation of a profile invariant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileError {
    /// The profile claims a native English reading but does not list English
    /// among its languages.
    NativeLatinWithoutEnglish,
    /// A fragment is routed `Native` while the engine lists no language other
    /// than Russian — there would be no language to read it in.
    NativeWithoutLanguage,
    /// Units are expanded by the pipeline while digits are left to the engine:
    /// a unit reading needs the number in words.
    ExpandedUnitsWithoutDigits,
    /// Identifiers are routed `Native` while the profile lacks a native Latin
    /// reading — the same engine would read a Latin token it declared unable
    /// to read.
    NativeIdentifierWithoutLatinReading,
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::NativeLatinWithoutEnglish => {
                f.write_str("profile claims a native Latin reading but does not list English")
            }
            ProfileError::NativeWithoutLanguage => f.write_str(
                "profile routes fragments Native but lists no language other than Russian",
            ),
            ProfileError::ExpandedUnitsWithoutDigits => f.write_str(
                "profile expands units while leaving digits Native; a unit reading needs words",
            ),
            ProfileError::NativeIdentifierWithoutLatinReading => {
                f.write_str("profile routes identifiers Native without a native Latin reading")
            }
        }
    }
}

impl std::error::Error for ProfileError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn native_profile() -> TextProfile {
        TextProfile {
            languages: &["ru", "en"],
            reads_latin_natively: true,
            route: Route {
                identifier: Reading::Native,
                code_block: Reading::Native,
            },
            digits: Digits::Native,
            units: Units::Native,
            stress: Stress::None,
            charset: Charset::Any,
            single_quote: SingleQuote::Keep,
            parentheses: Parentheses::Keep,
        }
    }

    fn narrated_route() -> Route {
        Route {
            identifier: Reading::Narrate,
            code_block: Reading::Narrate,
        }
    }

    #[test]
    fn markup_none_returns_the_text_unchanged() {
        let wrapped = Markup::None.wrap("en", "Kubernetes");
        assert_eq!(wrapped, "Kubernetes");
        assert!(matches!(wrapped, Cow::Borrowed(_)));
    }

    #[test]
    fn markup_ru_en_tags_wraps_with_the_language_code() {
        assert_eq!(
            Markup::RuEnTags.wrap("en", "Kubernetes"),
            "<en>Kubernetes</en>"
        );
        assert_eq!(Markup::RuEnTags.wrap("ru", "кластер"), "<ru>кластер</ru>");
    }

    #[test]
    fn markup_lang_tag_wraps_with_a_language_attribute() {
        assert_eq!(
            Markup::LangTag.wrap("en", "Kubernetes"),
            "<lang=\"en\">Kubernetes</lang>"
        );
    }

    #[test]
    fn native_latin_capability_requires_english() {
        let mut profile = native_profile();
        profile.languages = &["ru"];
        profile.route = narrated_route();
        assert_eq!(
            profile.validate(),
            Err(ProfileError::NativeLatinWithoutEnglish)
        );
    }

    #[test]
    fn native_latin_capability_is_valid_with_english_listed() {
        let mut profile = native_profile();
        profile.route = narrated_route();
        assert_eq!(profile.validate(), Ok(()));
    }

    #[test]
    fn native_code_route_without_a_non_russian_language_is_rejected() {
        let mut profile = native_profile();
        profile.languages = &["ru"];
        profile.reads_latin_natively = false;
        profile.route = Route {
            identifier: Reading::Narrate,
            code_block: Reading::Native,
        };
        assert_eq!(profile.validate(), Err(ProfileError::NativeWithoutLanguage));
    }

    #[test]
    fn native_code_without_native_latin_reading_is_valid() {
        let mut profile = native_profile();
        profile.reads_latin_natively = false;
        profile.route = Route {
            identifier: Reading::Narrate,
            code_block: Reading::Native,
        };
        assert_eq!(profile.validate(), Ok(()));
    }

    #[test]
    fn russian_only_profile_narrating_every_fragment_is_valid() {
        let mut profile = native_profile();
        profile.languages = &["ru"];
        profile.reads_latin_natively = false;
        profile.route = narrated_route();
        assert_eq!(profile.validate(), Ok(()));
    }

    #[test]
    fn languages_are_matched_exactly() {
        let profile = native_profile();
        assert!(profile.reads_natively("en"));
        assert!(!profile.reads_natively("de"));
    }

    #[test]
    fn expanding_units_while_leaving_digits_native_is_rejected() {
        let mut profile = native_profile();
        profile.digits = Digits::Native;
        profile.units = Units::Expanded;
        assert_eq!(
            profile.validate(),
            Err(ProfileError::ExpandedUnitsWithoutDigits)
        );
    }

    #[test]
    fn native_identifiers_require_a_native_latin_reading() {
        let mut profile = native_profile();
        profile.reads_latin_natively = false;
        assert_eq!(
            profile.validate(),
            Err(ProfileError::NativeIdentifierWithoutLatinReading)
        );
    }

    #[test]
    fn expanded_digits_with_native_units_is_valid() {
        let mut profile = native_profile();
        profile.digits = Digits::Expanded;
        profile.units = Units::Native;
        assert_eq!(profile.validate(), Ok(()));
    }
}
