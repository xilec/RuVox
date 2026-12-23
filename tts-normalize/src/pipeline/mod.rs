pub mod constants;
pub mod english_reading;
pub mod normalizers;
mod numeric;
pub mod spans;
pub mod tracked_text;

pub use english_reading::EnglishReading;
pub use spans::{Span, SpanKind};

use std::sync::OnceLock;

use regex::Regex;

use crate::dictionary::{KeyScript, UserDictionary};
use crate::pipeline::constants::{
    ARROW_SYMBOLS, GREEK_LETTERS, MATH_SYMBOLS, latex_math_placeholder,
    latex_math_placeholder_symbol,
};
use crate::pipeline::normalizers::abbreviations::AbbreviationNormalizer;
use crate::pipeline::normalizers::code::{
    CodeIdentifierNormalizer, commit_hash_reading, is_commit_hash,
};
use crate::pipeline::normalizers::code_blocks::{CodeBlockHandler, CodeBlockMode};
use crate::pipeline::normalizers::compat;
use crate::pipeline::normalizers::english::{
    EnglishNormalizer, fold_latin_diacritics, letter_name,
};
use crate::pipeline::normalizers::images::{self, ImageMode};
use crate::pipeline::normalizers::numbers::NumberNormalizer;
use crate::pipeline::normalizers::symbols::SymbolNormalizer;
use crate::pipeline::normalizers::urls::{URLPathNormalizer, is_known_tld};
use crate::pipeline::numeric::{
    NumberRoute, NumericRouting, NumericSpanNormalizer, digit_word, fraction_words, is_cyrillic,
};
use crate::pipeline::spans::{
    RecordedSpan, byte_to_char_offsets, debug_assert_spans, record_byte_ranges, record_native,
    record_native_excluding, resolve_spans,
};
use crate::pipeline::tracked_text::{CharMapping, TrackedText};
use tts_contract::{Digits, Parentheses, Reading, SingleQuote, Stress, TextProfile, Units};

// ── Static compiled regexes ───────────────────────────────────────────────────

fn re_url() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"https?://[^\s<>"'\)]+|ftp://[^\s<>"'\)]+|ssh://[^\s<>"'\)]+|git://[^\s<>"'\)]+"#,
        )
        .expect("valid regex")
    })
}

fn re_schemeless_url() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Generic dotted-labels candidate ("example.com", "example.com/path").
    // The www/TLD validation happens in the phase-7 closure, which rejects
    // versions, dates, filenames, and path-internal segments.
    RE.get_or_init(|| {
        Regex::new(r#"\b(?:[a-zA-Z0-9-]+\.)+[a-zA-Z0-9-]+(?:/[^\s<>"'\)]*)?"#).expect("valid regex")
    })
}

/// Split trailing sentence punctuation off a matched URL so it is neither
/// parsed nor read as part of it ("смотри example.com." keeps its dot).
fn split_trailing_punct(url: &str) -> (&str, &str) {
    let core = url.trim_end_matches(['.', ',', ';', ':', '!', '?']);
    (core, &url[core.len()..])
}

fn re_email() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}").expect("valid regex")
    })
}

fn re_ip() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})\b").expect("valid regex"))
}

fn re_path() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Lookbehind is not supported; the closure filters out false positives. A
    // drive-prefixed Windows path (`C:\\users\\app.yml`) is a path on the same
    // footing as a rooted POSIX one, so the prose reads it instead of leaving
    // backslashes and Latin fragments to the engine. A tilde starts a path only
    // as `~/` (a home directory): `~1/2` is an approximated fraction, not a path,
    // and claiming it here would cut the numeric span before the fraction reader
    // sees it.
    RE.get_or_init(|| {
        Regex::new(
            r#"([A-Za-z]:\\[^\s<>"']+|(?:~[/\\]|/)[a-zA-Z0-9_./ \-]+\.[a-zA-Z0-9]+|(?:~[/\\]|/)[a-zA-Z0-9_./\-]+)"#,
        )
        .expect("valid regex")
    })
}

fn re_hex_hash() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b[0-9A-Fa-f]{6,}\b").expect("valid regex"))
}

fn re_inline_code() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"`([^`\n]+)`").expect("valid regex"))
}

/// Whether a token is a filesystem path: it is rooted (`/`), home-relative (`~`),
/// explicitly relative (`./`, `../`) or drive-prefixed (`C:\\users`), and it
/// carries at least one separator. Both the prose path phase and the inline-code
/// phase decide path-likeness here; the prose regex can only produce the rooted
/// forms, so the relative prefixes and the drive form are what inline code adds.
fn is_filesystem_path(token: &str) -> bool {
    let drive_prefixed = token.len() > 2
        && token.as_bytes()[0].is_ascii_alphabetic()
        && token.as_bytes()[1] == b':'
        && token.as_bytes()[2] == b'\\';
    // A tilde opens a path only as a home directory (`~/` or `~\`), the same
    // rule the prose phase applies: a digit after the tilde is an approximation
    // sign, and `~user/file` stays with the code reader.
    let home = token.starts_with("~/") || token.starts_with("~\\");
    drive_prefixed
        || home
        || ((token.starts_with('/') || token.starts_with("./") || token.starts_with("../"))
            && token.contains('/'))
}

fn re_heading() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^#{1,6}\s+").expect("valid regex"))
}

fn re_blockquote() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // One or more nested `>` markers at the start of a line, with their
    // optional padding. An inline comparison (`a > b`) never matches.
    RE.get_or_init(|| Regex::new(r"(?m)^(?:[ \t]*>[ \t]?)+").expect("valid regex"))
}

/// A `*`, `+` or Unicode list bullet at the start of a line is structure, not
/// speech.
///
/// `-` is deliberately absent: a leading dash is also the dialogue dash, the
/// dash phase already gives it a pause, and an engine reads it as punctuation
/// — stripping it would change plain-text reading for no gain.
fn re_md_bullet() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^[ \t]*(?:[*+•‣⁃◦▪▫])[ \t]+").expect("valid regex"))
}

/// A character outside ASCII that is a letter or digit for no script and is read
/// by no table: a pictograph, a set-theoretic sign, the leftovers of an ASCII-art
/// diagram. Structure, not speech: it reads as a word boundary instead of
/// reaching the engine.
///
/// ASCII stays: the phases above own its structural punctuation, with
/// profile-level exceptions in `read_leftover_symbols` (parentheses). Combining marks
/// and the private-use range (the placeholders of Native code blocks, restored
/// after the leftover phase) are not structure either.
fn is_unread_symbol(character: char) -> bool {
    !character.is_ascii()
        && !character.is_alphanumeric()
        && !character.is_whitespace()
        && !('\u{0300}'..='\u{036F}').contains(&character)
        && !('\u{E000}'..='\u{F8FF}').contains(&character)
}

fn re_md_link_full() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Match full [text](url).
    RE.get_or_init(|| Regex::new(r"\[([^\]]+)\]\([^)]+\)").expect("valid regex"))
}

/// A backslash escape in Markdown: `\*` is a literal star, not markup.
fn re_md_escape() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\([\\`*_{}\[\]()#+\-.!>~|])").expect("valid regex"))
}

/// A task-list checkbox after a bullet: `- [ ] text` / `- [x] text`.
fn re_md_task_marker() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^[ \t]*[-*+][ \t]+\[[ xX]\][ \t]+").expect("valid regex"))
}

/// A footnote definition marker: the label is structure, its text is speech.
fn re_md_footnote_definition() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^[ \t]*\[\^[^\]]+\]:[ \t]*").expect("valid regex"))
}

/// A link reference definition line: `[label]: url "title"`.
fn re_md_reference_definition() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^[ \t]*\[[^\]]+\]:[^\n]*(?:\n|$)").expect("valid regex"))
}

/// A footnote reference in running text: `[^1]`.
fn re_md_footnote_reference() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[\^[^\]]+\]").expect("valid regex"))
}

/// A reference-style link: `[text][label]` or `[text][]`.
fn re_md_reference_link() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[([^\]]+)\]\[[^\]]*\]").expect("valid regex"))
}

/// Block math: `$$ ... $$`. The delimiters are structure, the formula is read.
fn re_md_math_block() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\$\$([^\n]+?)\$\$").expect("valid regex"))
}

/// Inline math: `$ ... $`. A span is math only when it carries a marker no
/// price would (`5 долларов` in a price tag, `^` or `=` in a formula).
fn re_md_math_inline() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\$([^$\n]+?)\$").expect("valid regex"))
}

/// A LaTeX math command name: a backslash followed by ASCII letters.
fn re_latex_command() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\([A-Za-z]+)").expect("valid regex"))
}

/// Inline LaTeX math delimiters: `\(...\)`.
fn re_md_latex_math_inline() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\\(([^\n]+?)\\\)").expect("valid regex"))
}

/// Display LaTeX math delimiters: `\[...\]`.
fn re_md_latex_math_display() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\\[([^\n]+?)\\\]").expect("valid regex"))
}

/// Whether `character` is a placeholder a LaTeX math command travels as.
/// The leftover phase reads its canonical symbol through the shared table.
fn is_latex_math_placeholder(character: char) -> bool {
    latex_math_placeholder_symbol(character).is_some()
}

/// Template markers: `{{ name }}` and `{% if %}` are render syntax, not
/// speech. The marker carries the padding next to it, so removing it leaves one
/// space instead of two; a marker at the edge of the line loses its space to the
/// final trim.
fn re_md_template() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[ \t]*\{\{[ \t]*|[ \t]*\{%[ \t]*|[ \t]*\}\}|[ \t]*%\}").expect("valid regex")
    })
}

/// A setext heading underline: a line of `=` or `-` under its text. The text
/// is the heading; the underline itself is structure. A thematic break matches
/// the same shape and is structure too, so dropping the line is safe for both.
fn re_md_setext_underline() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^[ \t]*(?:={3,}|-{3,})[ \t]*$\n?").expect("valid regex"))
}

/// An autolink: `<https://example.com>` or `<user@example.com>`. The brackets
/// are structure; the address inside goes through the URL phase.
fn re_md_autolink() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"<((?:[a-zA-Z][a-zA-Z0-9+.-]*://[^>\s]+)|(?:[^<>\s]+@[^<>\s]+\.[a-zA-Z]{2,}))>")
            .expect("valid regex")
    })
}

/// A struck-out run: `~~text~~` reads as its text. A lone tilde (an
/// approximation sign) has no closing pair and is left alone.
fn re_md_strikethrough() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"~~([^~\n]+)~~").expect("valid regex"))
}

/// An HTML entity: `&amp;`, `&nbsp;`, `&#8212;`, `&#x2014;`. A pasted document
/// carries them where a character was escaped; the entity itself is not speech.
fn re_html_entity() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"&(?:#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z][a-zA-Z0-9]{1,31});")
            .expect("valid regex")
    })
}

/// The character an entity decoded to, ready for speech. The decoder runs as a
/// tracked replacement, and the tracker refuses to rewrite a replaced region:
/// no later phase can reach this output, so a digit, a Latin letter or a
/// non-alphabet punctuation mark is mapped here instead of being left alone.
fn entity_char_reading(character: char) -> String {
    match character {
        '0'..='9' => digit_word(character).to_string(),
        '\u{2014}' | '\u{2013}' | '\u{2212}' => "-".to_string(),
        '\u{00AB}' | '\u{00BB}' | '\u{201C}' | '\u{201D}' | '\u{201E}' => "\"".to_string(),
        '\u{2026}' => "...".to_string(),
        '\u{00A0}' | '\u{2009}' | '\u{200A}' | '\u{202F}' => " ".to_string(),
        c if c.is_ascii_alphabetic() => letter_name(c).unwrap_or(" ").to_string(),
        c if c.is_ascii_punctuation() && ".,;:?!-()\"".contains(c) => c.to_string(),
        c if c.is_alphabetic() || c == ' ' => c.to_string(),
        _ => " ".to_string(),
    }
}

/// The reading of an HTML entity. Named entities map to the wording the symbol
/// table gives the character they encode, so `&amp;` and a literal `&` read the
/// same; an unknown entity is dropped, because its name is not speech.
fn speak_entity(entity: &str) -> String {
    // `&` and `;` are one byte each, so slicing is safe.
    let body = &entity[1..entity.len() - 1];
    if let Some(rest) = body.strip_prefix('#') {
        let (radix, digits) = match rest.chars().next() {
            Some('x') | Some('X') => (16, &rest[1..]),
            _ => (10, rest),
        };
        return u32::from_str_radix(digits, radix)
            .ok()
            .and_then(char::from_u32)
            .map(entity_char_reading)
            .unwrap_or_else(|| " ".to_string());
    }
    match body.to_ascii_lowercase().as_str() {
        "amp" => " амперсанд ".to_string(),
        "lt" => " меньше ".to_string(),
        "gt" => " больше ".to_string(),
        "quot" | "apos" => "\"".to_string(),
        "nbsp" | "ensp" | "emsp" | "thinsp" => " ".to_string(),
        "mdash" | "ndash" | "minus" => " - ".to_string(),
        "hellip" => "...".to_string(),
        "laquo" | "raquo" | "ldquo" | "rdquo" | "bdquo" => "\"".to_string(),
        _ => " ".to_string(),
    }
}

fn re_md_list_number() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // The same optional indentation as the bullet pass: nested numbered items
    // are indented by their parent list's content column.
    RE.get_or_init(|| Regex::new(r"(?m)^[ \t]*(\d+)\.\s+").expect("valid regex"))
}

fn re_camel_lower() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([a-z]+(?:[A-Z][a-z]*)+)\b").expect("valid regex"))
}

fn re_pascal() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Z][a-z]+(?:[A-Z][a-z]+)+)\b").expect("valid regex"))
}

/// A Latin token whose letter run mixes cases and ends with a digit run
/// (`Qwen4`, `Web3`, `getUserData2`, `ChatGPT4`).
///
/// Neither scan in the English phase can claim it: `re_english_words` needs a
/// word boundary, and a digit is a word character, so no boundary falls between
/// the letters and the digits; `re_mixed_alnum` requires the whole letter run to
/// be one case. A mixed-case run is an identifier, so its digit suffix belongs
/// to the identifier phase too.
fn re_mixed_case_alnum() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // Either an upper-case letter before a lower-case one, or the reverse:
        // together they cover every letter run that carries both cases.
        Regex::new(
            r"\b(?:[A-Za-z]*[A-Z][A-Za-z]*[a-z][A-Za-z]*|[A-Za-z]*[a-z][A-Za-z]*[A-Z][A-Za-z]*)\d+(?:\.\d+)*\b",
        )
        .expect("valid regex")
    })
}

/// An all-caps run with a digit and a lowercase tail (`GPT4o`).
///
/// `re_alnum_abbrev` owns the same run without the tail, and
/// [`re_mixed_case_alnum`] needs both cases in the letter run before the
/// digits, so this shape escaped both.
fn re_alnum_tail() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Z]{2,}\d+[a-z]+)\b").expect("valid regex"))
}

/// A Latin token whose digit sits inside the letter run
/// (`Wav2vec`, `Wav2Vec2`, `Wave2Vec2`): the camel scans want a letter after
/// every capital, [`re_mixed_case_alnum`] wants the digits at the end, and
/// [`re_alnum_tail`] wants two capitals up front, so the token reached an
/// alphabet-gated engine unchanged.
fn re_digit_inside() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b([A-Za-z]+[0-9](?:[A-Za-z0-9]*[A-Za-z])[A-Za-z0-9]*)\b")
            .expect("valid regex")
    })
}

fn re_snake() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b([a-zA-Z_][a-zA-Z0-9]*(?:_[a-zA-Z0-9]+)+)\b").expect("valid regex")
    })
}

fn re_kebab() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // A dotted numeric tail belongs to the token: `GLM-5.3` is a name and
        // a version, and the kebab scan used to claim `GLM-5`, leave `.3` for
        // the numeric layer, and let the digit reach the engine.
        Regex::new(r"\b([a-zA-Z][a-zA-Z0-9]*(?:-[a-zA-Z0-9]+)+(?:\.[0-9]+)*)\b")
            .expect("valid regex")
    })
}

/// Byte ranges of the code-identifier patterns, sorted and non-overlapping.
///
/// The identifier phase and the English phase must agree on what an identifier
/// is: the first narrates or annotates it, the second must not re-read it when
/// the profile leaves identifiers to the engine while the user asked for
/// Russian prose.
fn find_identifier_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut ranges: Vec<(usize, usize)> = IdentifierKind::ALL
        .into_iter()
        .flat_map(|kind| kind.pattern().find_iter(text))
        .map(|m| (m.start(), m.end()))
        .collect();
    ranges.sort_unstable();
    // The kebab pattern claims a whole token while the camel or Pascal pattern
    // claims an identifier nested in it (`my-app-getUserData-flag`: both
    // `(0, 23)` and `(7, 18)`), and a binary search over overlapping ranges
    // can miss the outer one; the union covers every fragment either pattern
    // claimed.
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if start < last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// One identifier scan owned by Phase 15 and the native-route annotation.
#[derive(Clone, Copy)]
enum IdentifierKind {
    CamelLower,
    Pascal,
    MixedCaseAlnum,
    AlnumTail,
    DigitInside,
    Snake,
    Kebab,
}

impl IdentifierKind {
    const ALL: [Self; 7] = [
        Self::CamelLower,
        Self::Pascal,
        Self::MixedCaseAlnum,
        Self::AlnumTail,
        Self::DigitInside,
        Self::Snake,
        Self::Kebab,
    ];

    fn pattern(self) -> &'static Regex {
        match self {
            Self::CamelLower => re_camel_lower(),
            Self::Pascal => re_pascal(),
            Self::MixedCaseAlnum => re_mixed_case_alnum(),
            Self::AlnumTail => re_alnum_tail(),
            Self::DigitInside => re_digit_inside(),
            Self::Snake => re_snake(),
            Self::Kebab => re_kebab(),
        }
    }
}

/// Whether `[start, end)` intersects a sorted, non-overlapping range list.
pub(crate) fn overlaps_ranges(ranges: &[(usize, usize)], start: usize, end: usize) -> bool {
    let first_after = ranges.partition_point(|(range_start, _)| *range_start < end);
    first_after > 0 && ranges[first_after - 1].1 > start
}

/// Apply one identifier pattern: all matches on the narrated identifier route,
/// or only digit-bearing matches when a Native route still expands digits.
fn replace_identifier_matches<F>(
    tracked: &mut TrackedText,
    pattern: &Regex,
    replace_all: bool,
    mut reading: F,
) where
    F: FnMut(&str) -> String,
{
    tracked.sub_matching(
        pattern,
        |caps| {
            replace_all
                || caps
                    .get(0)
                    .expect("whole match")
                    .as_str()
                    .chars()
                    .any(|c| c.is_ascii_digit())
        },
        |caps| reading(caps.get(0).expect("whole match").as_str()),
    );
}

/// The alphanumeric abbreviation phase's slash-free token shapes. The slash
/// branch is shared with the numeric digit-start guard, so both phases agree
/// on which slash token this phase owns (`HTTP/2`, `HTTP/1.1`).
const ALNUM_ABBREV_BASE: &str = r"\b(?:[A-Z]{2,}|IPv)[0-9]+(?:\.[0-9]+)*\b";
const ALNUM_ABBREV_SLASH: &str = r"\b[A-Z]{2,}/[0-9]+(?:\.[0-9]+)*\b";

/// The slash branch of [`re_alnum_abbrev`], shared with the numeric guard.
pub(crate) fn re_alnum_abbrev_slash() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(ALNUM_ABBREV_SLASH).expect("valid regex"))
}

fn re_alnum_abbrev() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Alphanumeric tokens the model alphabet cannot read as one word:
    // `IPv6`, `HTTP/2`. Pure letter runs stay prose; this phase
    // exists so a Native prose route does not leave half-normalized fragments
    // (`HTTPслэш два`) behind.
    RE.get_or_init(|| {
        Regex::new(&format!("{ALNUM_ABBREV_BASE}|{ALNUM_ABBREV_SLASH}")).expect("valid regex")
    })
}

/// Case-insensitive counterpart of [`re_alnum_abbrev`] for the editor's
/// built-in marker: the entry key is lowercased, while the pipeline regex
/// matches the original uppercase token.
fn re_alnum_abbrev_ci() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!("(?i){ALNUM_ABBREV_BASE}|{ALNUM_ABBREV_SLASH}")).expect("valid regex")
    })
}

fn re_english_words() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Single letters included: a lone "x" or "I" must also become speakable
    // Cyrillic (read by letter name in process_english_tracked). Accented Latin
    // letters belong to the word so `Société` folds to a single reading.
    RE.get_or_init(|| Regex::new(r"\b([\p{Latin}][\p{Latin}\p{M}]*)\b").expect("valid regex"))
}

/// One run of a single script with its attached combining marks.
fn re_script_run() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(\p{Latin}[\p{Latin}\p{M}]*)|(\p{Cyrillic}[\p{Cyrillic}\p{M}]*)")
            .expect("valid regex")
    })
}

/// Insert a space where a Latin run touches a Cyrillic run.
///
/// `\b` treats both scripts as word characters, so a Latin word glued to
/// Cyrillic (`столкновенияExport`) is invisible to every boundary-checked scan
/// and reaches an alphabet-gated engine verbatim. The script change is a word
/// boundary; splitting it here lets the identifier and English phases own the
/// Latin run. Zero-width replacements splice the space without freezing the
/// run for those later phases. Runs use the Unicode scripts, so decomposed
/// Cyrillic and extended Cyrillic letters are covered too.
fn separate_script_boundaries(tracked: &mut TrackedText) {
    let snapshot = tracked.text().to_string();
    let mut insertions: Vec<(usize, usize, String)> = Vec::new();
    let mut previous: Option<(usize, bool)> = None;
    for caps in re_script_run().captures_iter(&snapshot) {
        let run = caps.get(0).expect("whole match");
        let latin = caps.get(1).is_some();
        let touches_other_script = previous.is_some_and(|(previous_end, previous_latin)| {
            previous_end == run.start() && previous_latin != latin
        });
        if touches_other_script {
            insertions.push((run.start(), run.start(), " ".to_string()));
        }
        previous = Some((run.end(), latin));
    }
    tracked.replace_byte_ranges(insertions);
}

fn re_mixed_alnum() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Letter+digit tokens such as `p95`, `v2`, `sha256` and `H264`, and their
    // Cyrillic counterparts (`1а`, `2ГИС`). Mixed-case Latin identifiers
    // (`getUserData2`) are deliberately excluded: the identifier phase owns
    // camelCase, and splitting one here would destroy its reading. Cyrillic
    // letters are matched in either case because no identifier scan covers
    // them; the numeric layer leaves a digit glued to a Cyrillic letter to
    // this phase.
    RE.get_or_init(|| {
        Regex::new(
            r"\b(?:[a-z]+\d+[a-z0-9]*|[A-Z]+\d+[A-Z0-9]*|\d+[a-z]+[a-z0-9]*|\d+[A-Z]+[A-Z0-9]*|[а-яёА-ЯЁ]+\d+[0-9а-яёА-ЯЁ]*|\d+[а-яёА-ЯЁ]+[0-9а-яёА-ЯЁ]*)\b",
        )
        .expect("valid regex")
    })
}

/// Latin tokens that carry a diacritic or combining mark and a digit
/// (`Société2`, `1ère`, `2ème`). The ASCII case rule in [`re_mixed_alnum`]
/// remains the owner of camelCase identifiers; this scan adds only non-ASCII
/// Latin tokens, which the caller selects by `!is_ascii()`.
fn re_accented_alnum() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\b(?:\p{Latin}[\p{Latin}\p{M}]*\d+[\p{Latin}\p{M}0-9]*|\d+\p{Latin}[\p{Latin}\p{M}]*[\p{Latin}\p{M}0-9]*)\b",
        )
        .expect("valid regex")
    })
}

fn re_user_dict_token() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Letters+digits with at least one letter: pure numbers stay with the
    // number phase, while alnum tokens like "IPv6"/"mp3" — captured by no
    // other prose phase — become user-dictionary candidates. At least one
    // letter is required, so a non-hit flows into later phases unchanged.
    RE.get_or_init(|| Regex::new(r"\b[A-Za-z0-9]*[A-Za-z][A-Za-z0-9]*\b").expect("valid regex"))
}

fn re_user_dict_token_cyrillic() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // The Cyrillic mirror of `re_user_dict_token`: one Russian word (letters and
    // digits, at least one letter), so a stress entry like `замок = "зам+ок"`
    // can match. The two patterns are disjoint — a token belongs to one script —
    // and the pre-pass runs this one only when the dictionary has a Cyrillic
    // key, so a Latin-only dictionary pays nothing for Russian text.
    RE.get_or_init(|| Regex::new(r"\b[0-9]*[а-яёА-ЯЁ][0-9а-яёА-ЯЁ]*\b").expect("valid regex"))
}

fn re_user_dict_hyphenated() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // One token with an internal hyphen (`UTF-8`, `e-mail`, `по-русски`). This
    // pattern feeds the whole-token pass that runs before the code-identifier
    // split, where the kebab pattern would not have claimed the token yet.
    // Both scripts are in the candidate class on purpose: keys are validated to
    // one script, so a mixed or digit-only candidate simply never hits.
    RE.get_or_init(|| {
        Regex::new(r"\b[0-9A-Za-zА-Яа-яЁё]+(?:-[0-9A-Za-zА-Яа-яЁё]+)+\b").expect("valid regex")
    })
}

fn re_multi_spaces() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r" +").expect("valid regex"))
}

fn re_space_before_punct() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r" +([.,!?;:])").expect("valid regex"))
}

fn re_space_after_newline() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\n +").expect("valid regex"))
}

fn re_space_before_newline() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r" +\n").expect("valid regex"))
}

fn re_collapse_newlines() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\n{3,}").expect("valid regex"))
}

fn re_collapse_spaces() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[ \t]+").expect("valid regex"))
}

// ── Multi-char operators processed in tracked mode (longest first) ────────────

/// Operators handled by SymbolNormalizer, processed longest-first to avoid
/// partial matches (e.g. "===" must be checked before "==").
/// Single `=` is intentionally excluded — it would corrupt math formulas
/// like "α = β".
const TRACKED_OPERATOR_KEYS: &[&str] =
    &["===", "!==", "->", "=>", ">=", "<=", "!=", "==", "&&", "||"];

// ── TTSPipeline ────────────────────────────────────────────────────────────────

/// The pipeline's output: the text the engine will speak and the mapping back
/// to the original document.
///
/// The spans describe the fragments the adapter must treat specially (render
/// markup around them, or hand them to the engine as-is); they never appear in
/// `text` itself.
pub struct ProcessedText {
    /// Normalized text — the exact synthesis input.
    pub text: String,
    /// Codepoint-level bridge from `text` back to the original document.
    pub mapping: CharMapping,
    /// Fragments the adapter must render or wrap, sorted and non-overlapping.
    pub spans: Vec<Span>,
}

/// Main pipeline for TTS text preprocessing.
///
/// Owns all normalizer instances. Phase order matters: see `process_with_char_mapping`.
pub struct TTSPipeline {
    number_normalizer: NumberNormalizer,
    numeric_normalizer: NumericSpanNormalizer,
    english_normalizer: EnglishNormalizer,
    abbrev_normalizer: AbbreviationNormalizer,
    symbol_normalizer: SymbolNormalizer,
    code_block_handler: CodeBlockHandler,
    /// How Markdown images are narrated (the `image_mode` config value).
    image_mode: ImageMode,
    code_normalizer: CodeIdentifierNormalizer,
    /// User-authored pronunciation overrides (change `user-dictionary`).
    /// Single home for the map; lookup sites receive it by reference.
    user_dictionary: UserDictionary,
    /// Whether an explicit dictionary stress mark reaches the text: derived
    /// from the profile at the start of every `process_for_engine` run, so an
    /// engine switch cannot inherit the previous run's decision.
    mark_stress: bool,
    /// Whether prose parentheses are dropped as a word boundary: derived from
    /// the profile at the start of every `process_for_engine` run so an engine
    /// switch cannot inherit the previous run's decision.
    drop_parentheses: bool,
    /// Whether a bare `%` is read as a word: derived from the profile's unit
    /// route at the start of every `process_for_engine` run.
    read_percent: bool,
    /// Whether the active profile folds a single quote to a double one.
    fold_single_quote: bool,
    /// How the user wants Latin prose read (the `english_reading` config
    /// value), resolved against the engine capability per run.
    english_reading: EnglishReading,
}

impl TTSPipeline {
    /// Build the pipeline with all normalizers in the default configuration.
    pub fn new() -> Self {
        Self {
            number_normalizer: NumberNormalizer::new(),
            numeric_normalizer: NumericSpanNormalizer::new(),
            english_normalizer: EnglishNormalizer::new(),
            abbrev_normalizer: AbbreviationNormalizer::new(),
            symbol_normalizer: SymbolNormalizer::new(),
            // Implicit default matches the `code_block_mode` config default
            // (brief); production code always sets the mode explicitly from
            // config, so this default only shows up in tests.
            code_block_handler: CodeBlockHandler::new(),
            // Matches the `image_mode` config default (describe).
            image_mode: ImageMode::Describe,
            code_normalizer: CodeIdentifierNormalizer::new(),
            user_dictionary: UserDictionary::default(),
            mark_stress: false,
            drop_parentheses: false,
            read_percent: false,
            fold_single_quote: false,
            // Implicit default matches the `english_reading` config default
            // (auto = follow the engine); production code always sets the
            // preference from config.
            english_reading: EnglishReading::Auto,
        }
    }

    /// Current English reading preference (mirrors the `english_reading`
    /// config value).
    pub fn english_reading(&self) -> EnglishReading {
        self.english_reading
    }

    /// Set the English reading preference. Driven by config: at startup and
    /// whenever `update_config` changes `english_reading`.
    pub fn set_english_reading(&mut self, reading: EnglishReading) {
        self.english_reading = reading;
    }

    /// Current code block narration mode (mirrors the `code_block_mode`
    /// config value).
    pub fn code_block_mode(&self) -> CodeBlockMode {
        self.code_block_handler.mode()
    }

    /// Set the code block narration mode. Driven by config: at startup and
    /// whenever `update_config` changes `code_block_mode`.
    pub fn set_code_block_mode(&mut self, mode: CodeBlockMode) {
        self.code_block_handler.set_mode(mode);
    }

    /// Current image narration mode (mirrors the `image_mode` config value).
    pub fn image_mode(&self) -> ImageMode {
        self.image_mode
    }

    /// Set the image narration mode. Driven by config: at startup and whenever
    /// `update_config` changes `image_mode`.
    pub fn set_image_mode(&mut self, mode: ImageMode) {
        self.image_mode = mode;
    }

    /// Replace the user dictionary. Driven by the dictionary commands after
    /// every persisted change (save/import), same refresh pattern as
    /// `set_code_block_mode`.
    pub fn set_user_dictionary(&mut self, dict: UserDictionary) {
        self.user_dictionary = dict;
    }

    /// Read-only access for the commands layer (override-marker computation).
    pub fn user_dictionary(&self) -> &UserDictionary {
        &self.user_dictionary
    }

    /// Whether `word_lower` has a built-in reading at any dictionary lookup
    /// site (`IT_TERMS`, the abbreviation maps including their special
    /// cases, `CODE_WORDS`). Used by the commands layer to flag user entries
    /// that override built-ins under the strict Silero profile.
    pub fn builtin_contains(&self, word_lower: &str) -> bool {
        self.builtin_contains_for(&crate::REFERENCE_PROFILE, word_lower)
    }

    /// Profile-aware built-in lookup for the editor's override marker: a table
    /// that the active profile does not run cannot be overridden, so it must
    /// not be marked as a built-in hit.
    pub fn builtin_contains_for(
        &self,
        profile: &tts_contract::TextProfile,
        word_lower: &str,
    ) -> bool {
        use crate::pipeline::normalizers::abbreviations;
        use crate::pipeline::normalizers::english::IT_TERMS;
        use tts_contract::Reading;

        let narrate_latin = self.english_reading.narrates(profile.reads_latin_natively);
        let narrate_identifiers = profile.route.identifier == Reading::Narrate;
        // Mixed letter/digit abbreviations are read as a whole on both routes
        // (phase 14.5), so their built-in reading exists even under Native.
        re_alnum_abbrev_ci().is_match(word_lower)
            || (narrate_latin
                && (IT_TERMS.contains_key(word_lower)
                    || abbreviations::special_cases().contains_key(word_lower)
                    || abbreviations::as_word().contains_key(word_lower)))
            || (narrate_identifiers && self.code_normalizer.contains_builtin(word_lower))
    }

    /// Process text for TTS with precise character-level mapping under the
    /// the reference profile.
    ///
    /// Compatibility wrapper for callers that normalize once for the strictest
    /// engine: the golden corpus, dictionary-entry validation and tests. Real
    /// synthesis goes through [`Self::process_for_engine`] with the active
    /// engine's profile.
    pub fn process_with_char_mapping(&mut self, input: &str) -> (String, CharMapping) {
        let processed = self.process_for_engine(input, &crate::REFERENCE_PROFILE);
        (processed.text, processed.mapping)
    }

    /// Process text for TTS under `profile` — the text contract of the engine
    /// that will synthesize the result.
    ///
    /// The profile only selects which phase runs; the phase order itself is
    /// fixed (see the `text-pipeline` spec), so a profile can never make one
    /// phase consume another phase's fragment.
    pub fn process_for_engine(&mut self, input: &str, profile: &TextProfile) -> ProcessedText {
        if input.is_empty() {
            return ProcessedText {
                text: String::new(),
                mapping: CharMapping {
                    original: String::new(),
                    transformed: String::new(),
                    char_map: Vec::new(),
                },
                spans: Vec::new(),
            };
        }

        // Routing decisions, read once per call: a fragment is either narrated
        // in Russian by the pipeline or left for the engine, and the number and
        // unit phases run only when the engine cannot read them.
        let narrate_latin = self.english_reading.narrates(profile.reads_latin_natively);
        let narrate_identifiers = profile.route.identifier == Reading::Narrate;
        let expand_digits = profile.digits == Digits::Expanded;
        let expand_units = profile.units == Units::Expanded;

        // An explicit dictionary stress mark reaches the text only when the
        // active engine renders it; the dictionary carries the decision for the
        // lookup sites that never see the profile.
        self.mark_stress = profile.stress != Stress::None;
        self.drop_parentheses = profile.parentheses == Parentheses::Drop;
        self.read_percent = expand_units;
        self.fold_single_quote = profile.single_quote == SingleQuote::FoldToDouble;

        // The language the engine reads a native fragment in — the same one a
        // `Native` span carries.
        let native_lang = profile.native_language();
        let mut recorded: Vec<RecordedSpan> = Vec::new();
        // Original ranges the numeric layer spelled on the native route: the
        // identifier phase must not relabel the words it produced.
        let mut numeric_claimed: Vec<(usize, usize)> = Vec::new();

        self.english_normalizer.clear_unknown_words();

        let mut tracked = TrackedText::new(input);

        // ── BOM removal ───────────────────────────────────────────────────────
        if tracked.text().starts_with('\u{feff}') {
            tracked.replace("\u{feff}", "");
        }

        // ── Phase 1: Code blocks (must run before space/dash normalization) ───
        // A block the profile routes Native leaves a placeholder here; the
        // code itself is restored only after every narrating phase has run.
        let user_dict = &self.user_dictionary;
        let native_code = self.code_block_handler.process(
            &mut tracked,
            user_dict,
            self.mark_stress,
            profile.route.code_block,
        );
        for block in &native_code {
            record_native(
                &mut tracked,
                SpanKind::CodeBlock,
                native_lang,
                |text| {
                    text.match_indices(&block.placeholder)
                        .map(|(start, matched)| (start, start + matched.len()))
                        .collect()
                },
                &mut recorded,
            );
        }

        // ── Phase 2: Quote normalization ─────────────────────────────────────
        tracked.replace("\u{ab}", "\""); // «
        tracked.replace("\u{bb}", "\""); // »
        tracked.replace("\u{201c}", "\""); // "
        tracked.replace("\u{201d}", "\""); // "
        // An engine without a reading for the single quote gets the double one it
        // knows instead of a character its stage would drop (GigaEdge folds
        // quotes to `"` and has no alphabet entry for `'`). The typographic
        // forms are written straight to their final character: a replacement
        // is protected from later phases, so folding them to `'` first would
        // leave the single quote behind.
        let fold_single = self.fold_single_quote;
        let single = if fold_single { "\"" } else { "'" };
        tracked.replace("\u{2018}", single); // '
        tracked.replace("\u{2019}", single); // '
        if fold_single {
            tracked.replace("'", "\"");
        }

        // ── Phase 3: Compatibility glyphs ────────────────────────────────────
        // A letterlike letter and a super/subscript are their ASCII base in a
        // compatibility form, but a replacement is frozen for the later phases
        // (their matchers skip it), so the reading is spelled here — the same
        // words the ASCII phases would produce. A space goes only where the
        // reading would otherwise glue to an alphanumeric neighbour: the
        // whitespace collapse runs after this phase and cannot see inside a
        // frozen replacement.
        if tracked
            .text()
            .chars()
            .any(|character| compat::reading(character).is_some())
        {
            let text = tracked.text().to_string();
            let mut ranges = Vec::new();
            let mut previous: Option<char> = None;
            for (offset, character) in text.char_indices() {
                let Some(reading) = compat::reading(character) else {
                    previous = Some(character);
                    continue;
                };
                let next = text[offset + character.len_utf8()..].chars().next();
                // A fraction that follows a standalone number belongs to the
                // numeric phase, which reads `3½` as a mixed fraction. One glued
                // to a letter (`a3½`) is an identifier that phase declines, so it
                // is spoken here instead.
                let fraction = matches!(reading, compat::Reading::Fraction { .. });
                if fraction && compat::number_ends_at(&text, offset) {
                    previous = Some(character);
                    continue;
                }
                let reading = match reading {
                    compat::Reading::Digit(digit) => digit_word(*digit).to_string(),
                    compat::Reading::Word(word) => (*word).to_string(),
                    compat::Reading::Fraction {
                        numerator,
                        denominator,
                    } => fraction_words(*numerator, *denominator)
                        .expect("a vulgar fraction has a denominator the reader knows"),
                };
                // A reading next to another compatibility form needs no space of
                // its own: the neighbour already brings one.
                let mut replacement = String::new();
                if previous.is_some_and(|neighbour| {
                    neighbour.is_alphanumeric() && compat::reading(neighbour).is_none()
                }) {
                    replacement.push(' ');
                }
                replacement.push_str(&reading);
                if next.is_some_and(|neighbour| neighbour.is_alphanumeric()) {
                    replacement.push(' ');
                }
                ranges.push((offset, offset + character.len_utf8(), replacement));
                previous = Some(character);
            }
            tracked.replace_byte_ranges(ranges);
        }

        // ── Phase 4: Whitespace normalization ─────────────────────────────────
        tracked.sub(re_collapse_newlines(), |_| "\n\n".to_string());
        tracked.sub(re_collapse_spaces(), |_| " ".to_string());

        if tracked.text().trim().is_empty() {
            return ProcessedText {
                text: String::new(),
                mapping: CharMapping {
                    original: input.to_string(),
                    transformed: String::new(),
                    char_map: Vec::new(),
                },
                spans: Vec::new(),
            };
        }

        // ── Phase 5: Inline code ─────────────────────────────────────────────
        self.process_inline_code_tracked(&mut tracked);

        // ── Phase 6: Markdown structure ───────────────────────────────────────
        self.process_markdown_tracked(&mut tracked, expand_digits);

        // ── Phase 7: URLs, emails, IPs, paths ────────────────────────────────
        // These stay static regexes even though the numeric span layer owns
        // numbers: an address is one token whose reading (host words, group
        // digits, path parts) belongs to `URLPathNormalizer`, not a numeric
        // value. Claiming it here also keeps a dotted address ("192.168.0.1")
        // from being scanned as a version number.
        {
            let num = &self.number_normalizer;
            let eng = &self.english_normalizer;
            let url_norm = URLPathNormalizer::new(eng, num)
                .with_user_dictionary(&self.user_dictionary, self.mark_stress);
            tracked.sub(re_url(), |caps| {
                let url = caps.get(0).unwrap().as_str();
                let (core, suffix) = split_trailing_punct(url);
                format!("{}{}", url_norm.normalize_url(core), suffix)
            });
            tracked.sub(re_email(), |caps| {
                url_norm.normalize_email(caps.get(0).unwrap().as_str())
            });
            // Scheme-less URLs ("www.example.com", "example.com/path") — after
            // schemed URLs and emails so their spans are already consumed.
            {
                let snapshot = tracked.text().to_string();
                let matches: Vec<(usize, usize, String)> = re_schemeless_url()
                    .find_iter(&snapshot)
                    .filter_map(|m| {
                        // Skip path-internal segments ("/home/site.dev/main.py"
                        // or "C:\app.dev\main.py" is a file path, not a domain).
                        if m.start() > 0 && snapshot[..m.start()].ends_with(['/', '\\']) {
                            return None;
                        }
                        let candidate = m.as_str();
                        let (core, suffix) = split_trailing_punct(candidate);
                        let host = core.split(['/', '?', '#']).next().unwrap_or(core);
                        let is_www = host
                            .split('.')
                            .next()
                            .is_some_and(|l| l.eq_ignore_ascii_case("www"));
                        let known_tld = host.rsplit('.').next().is_some_and(is_known_tld);
                        if is_www || known_tld {
                            Some((
                                m.start(),
                                m.end(),
                                format!("{}{}", url_norm.normalize_schemeless(core), suffix),
                            ))
                        } else {
                            None
                        }
                    })
                    .collect();
                tracked.replace_byte_ranges(matches);
            }
            tracked.sub(re_ip(), |caps| {
                url_norm.normalize_ip(caps.get(0).unwrap().as_str())
            });
            // A slash inside a token (`HTTP/2`) is not a filesystem path:
            // the path regex sees only the `/2` part, and normalizing it
            // would leave a mixed-script `HTTPслэш два`. Skip matches whose
            // preceding character is a word character — including Cyrillic,
            // since `ветки/worktree` is a slash, not a rooted path; the
            // alphanumeric abbreviation or leftover-symbol phase reads it.
            let path_snapshot = tracked.text().to_string();
            tracked.sub(re_path(), |caps| {
                let matched = caps.get(0).unwrap();
                let start = matched.start();
                if path_snapshot[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|character| character.is_alphanumeric() || character == '_')
                {
                    return matched.as_str().to_string();
                }
                // Sentence punctuation after a path (`/OpenSpec.`) is prose,
                // not a file extension: keep it outside the path reading.
                let (path, suffix) = split_trailing_punct(matched.as_str());
                if is_filesystem_path(path) {
                    format!("{}{suffix}", url_norm.normalize_filepath(path))
                } else {
                    matched.as_str().to_string()
                }
            });
        }

        // ── Phase 7.5: Script boundaries ─────────────────────────────────────
        // A Latin word glued to Cyrillic is one Unicode word for `\b`, so no
        // boundary-checked phase sees its Latin half. Split the runs here,
        // after URLs, emails, IPs, paths, inline code and code blocks have
        // been consumed (their contents must not be split).
        separate_script_boundaries(&mut tracked);

        // ── Phase 8: Numeric spans ───────────────────────────────────────────
        // One layer owns every numeric shape. Sizes, dates, times, ranges,
        // percentage ranges, percentages, versions, leading-dot decimals and
        // bare numbers used to be separate regex phases whose order was
        // load-bearing ("10-20%" had to beat "20%", versions had to beat
        // numbers); the span layer scans each candidate once and classifies it
        // by shape and context, so no phase can race another for the digits.
        if expand_digits {
            let mut routing = NumericRouting {
                route: if narrate_latin {
                    NumberRoute::Narrate
                } else {
                    NumberRoute::Native
                },
                native_lang,
                dictionary: &self.user_dictionary,
                recorded: &mut recorded,
                claimed: &mut numeric_claimed,
            };
            self.numeric_normalizer
                .process(&mut tracked, expand_units, &mut routing);
        }

        // ── Phase 12.9: Dash normalization ──────────────────────────────────
        // Deliberately after the numeric span phase: a range keeps whatever
        // dash the source used ("5–10"), and replacing the dash earlier would
        // make the span overlap an already-replaced range, which the tracked
        // text drops as double processing.
        tracked.replace("\u{2014}", "-"); // em-dash —
        tracked.replace("\u{2013}", "-"); // en-dash –

        // ── Phase 13: Operators ────────────────────────────────────────
        // Operators run before symbols so that multi-char operators like "=="
        // are matched before single "=".
        for op in TRACKED_OPERATOR_KEYS {
            let replacement = format!(" {} ", self.symbol_normalizer.normalize(op));
            tracked.replace(op, &replacement);
        }

        // ── Phase 14.4: Commit hashes ─────────────────────────────────────────
        // A hex hash is one token read character by character; the identifier
        // phase below would split its digit runs as numbers (`b7cd7a19` →
        // «…эй девятнадцать»). The narrated route rewrites it here; a Native
        // identifier route keeps the token for the engine and annotates it.
        if narrate_identifiers && expand_digits {
            let snapshot = tracked.text().to_string();
            let dictionary = &self.user_dictionary;
            let mark_stress = self.mark_stress;
            let hashes: Vec<(usize, usize, String)> = re_hex_hash()
                .find_iter(&snapshot)
                .filter(|matched| is_commit_hash(matched.as_str()))
                .map(|matched| {
                    let token = matched.as_str();
                    let reading = dictionary
                        .resolve(&token.to_lowercase(), mark_stress)
                        .unwrap_or_else(|| {
                            self.hex_hash_reading(token, expand_digits)
                                .expect("a commit hash has a character reading")
                        });
                    (matched.start(), matched.end(), reading)
                })
                .collect();
            tracked.replace_byte_ranges(hashes);
        }

        // ── Phase 14.5: Alphanumeric abbreviations ────────────────────────────
        // `IPv6` and `HTTP/2` are not prose words: the symbol and number phases
        // would leave the Latin prefix untouched and speak the rest in Russian
        // (`HTTPслэш два`). Read them as a whole, on both routes, so a Native
        // prose profile never emits a mixed-script fragment.
        {
            let abbrev = &self.abbrev_normalizer;
            let dictionary = &self.user_dictionary;
            let mark_stress = self.mark_stress;
            tracked.sub(re_alnum_abbrev(), |caps| {
                let token = caps.get(0).unwrap().as_str();
                dictionary
                    .resolve(&token.to_lowercase(), mark_stress)
                    .unwrap_or_else(|| abbrev.normalize(token))
            });
        }

        // ── Phase 14: Special symbols (Greek, math, arrows, tilde) ───────────
        for (symbol, replacement) in GREEK_LETTERS
            .iter()
            .chain(MATH_SYMBOLS.iter())
            .chain(ARROW_SYMBOLS.iter())
        {
            tracked.replace(symbol, &format!(" {} ", replacement));
        }
        // A bare `<`/`>` that survived the operator phase is markup to an
        // engine: TeraTTS reads the delimiters only as its own tag syntax and
        // rejects the segment, while the alphabet-gated engines drop the
        // character and lose the comparison or shell redirect it belonged to.
        // Multi-character operators are already consumed above, and native
        // code blocks sit behind placeholders restored after the narrating
        // phases, so only prose reaches this loop.
        // The reading comes from the shared symbol table, the same one the
        // inline-code and identifier normalizers use, so a wording change there
        // reaches prose too.
        // A decoded entity can produce an ampersand, and a literal `&` in prose
        // is the same symbol. The shared table names it, so it is spoken instead
        // of reaching an alphabet-gated engine.
        for bracket in ["<", ">", "&"] {
            let reading = self.symbol_normalizer.normalize(bracket);
            tracked.replace(bracket, &format!(" {reading} "));
        }

        // ── Phase 14.9: Hyphenated dictionary keys ───────────────────────────
        // A hyphenated key is a whole-token reading, and the phase-15.5
        // pre-pass only ever sees its parts: resolve it here, ahead of the
        // identifier split, so it wins over its own parts and the built-in
        // tables on both the narrating and the native identifier route.
        self.process_hyphenated_dictionary_tracked(&mut tracked, &mut recorded);

        // ── Phase 15: Code identifiers ────────────────────────────────────────
        // A profile that routes identifiers `Native` keeps them verbatim for the
        // engine; the English phase below must not re-read them either, which is
        // why identifier routing implies prose routing (see `TextProfile`).
        if narrate_identifiers || expand_digits {
            let replace_all = narrate_identifiers;
            for kind in IdentifierKind::ALL {
                replace_identifier_matches(&mut tracked, kind.pattern(), replace_all, |token| {
                    self.identifier_reading(kind, token)
                });
            }
        }
        if !narrate_identifiers {
            // The identifiers that carried no digit stay for the engine and are
            // annotated here; the prose scan below would claim the same fragment,
            // and `keep_specific_spans` resolves that overlap in original
            // coordinates.
            record_native_excluding(
                &mut tracked,
                SpanKind::CodeIdentifier,
                native_lang,
                find_identifier_ranges,
                &numeric_claimed,
                &mut recorded,
            );
        }

        // ── Phase 15.5: User dictionary pre-pass ─────────────────────────────
        // After code-identifier splitting (single-token entries apply to
        // identifier parts, never whole identifiers; a hyphenated key was
        // resolved on the whole token in phase 14.9) and before English-word
        // resolution (user entries win over every built-in table). No-op for an
        // empty dictionary — output stays byte-identical.
        self.process_user_dictionary_tracked(&mut tracked, &mut recorded);

        // ── Phase 16: English words ───────────────────────────────────────────
        // Skipped entirely for a Latin-native profile: transliteration, the
        // built-in IT dictionary, abbreviation readings and single-letter names
        // are all the compensation a Russian-only engine needs.
        if narrate_latin {
            // A native identifier is the profile's decision and stays Latin even
            // when the user asked for Russian prose: the English block must not
            // re-read a fragment the identifier route left to the engine.
            self.process_english_tracked(&mut tracked, expand_digits, !narrate_identifiers);
        } else {
            // A Native route keeps pure Latin prose, but a token carrying a
            // digit cannot stay verbatim: the model alphabet has no digit
            // (`TeraTTSv2` routes Latin natively and expands digits). Read the
            // mixed token as on the narrating route; digit-free words remain
            // native below.
            if expand_digits {
                let mixed = self.mixed_alnum_readings(tracked.text(), expand_digits);
                if !mixed.is_empty() {
                    tracked.replace_byte_ranges(mixed);
                }
            }
            // Words the numeric phase produced are already inside its span:
            // annotating them here would split a spelled number or construct
            // into word-sized fragments (a reference reading reuses a source
            // word, so "page 5" would otherwise become "page" + "five").
            record_native_excluding(
                &mut tracked,
                SpanKind::ProseLatin,
                native_lang,
                |text| {
                    re_english_words()
                        .find_iter(text)
                        .map(|m| (m.start(), m.end()))
                        .collect()
                },
                &numeric_claimed,
                &mut recorded,
            );
            // A letter+digit token is identifier-like: the adapter sends it to
            // the engine's native language, not to the Russian number phase.
            // After the replacement above only digit-free mixed tokens remain
            // for this annotation (the `digits: Native` route).
            record_native(
                &mut tracked,
                SpanKind::CodeIdentifier,
                native_lang,
                |text| {
                    re_mixed_alnum()
                        .find_iter(text)
                        .chain(
                            re_accented_alnum()
                                .find_iter(text)
                                .filter(|m| !m.as_str().is_ascii()),
                        )
                        .map(|m| (m.start(), m.end()))
                        .collect()
                },
                &mut recorded,
            );
        }

        // ── Postprocess ───────────────────────────────────────────────────────
        tracked.sub(re_multi_spaces(), |_| " ".to_string());
        tracked.sub(re_space_before_punct(), |caps| {
            caps.get(1).unwrap().as_str().to_string()
        });
        tracked.sub(re_space_after_newline(), |_| "\n".to_string());
        tracked.sub(re_space_before_newline(), |_| "\n".to_string());

        let mut mapping = tracked.build_mapping();
        // The single gate for the markup invariant: whatever a phase produced,
        // no `<`/`>` may leave the pipeline outside a native code block.
        self.read_leftover_symbols(&mut mapping);
        // The narrating phases are done, so the blocks the engine reads are
        // put back into the text; their mapping keeps the source block range.
        for block in native_code {
            let restored = mapping.substitute(&block.placeholder, &block.text);
            debug_assert!(
                restored,
                "native code block {:?} was lost before the mapping was built",
                block
            );
        }
        let result = mapping.transformed.trim().to_string();

        if result != mapping.transformed {
            // char_map is indexed by codepoints, so count whitespace in
            // codepoints too — `&str::len()` returns bytes and panics here
            // on multi-byte input (e.g. trailing space after Cyrillic).
            let leading_chars = mapping
                .transformed
                .chars()
                .take_while(|c| c.is_whitespace())
                .count();
            let trailing_chars = mapping
                .transformed
                .chars()
                .rev()
                .take_while(|c| c.is_whitespace())
                .count();
            let total = mapping.char_map.len();
            let end_idx = (total - trailing_chars).max(leading_chars);
            let new_char_map = mapping.char_map[leading_chars..end_idx].to_vec();
            let final_mapping = CharMapping {
                original: mapping.original,
                transformed: result.clone(),
                char_map: new_char_map,
            };
            let spans = resolve_spans(&final_mapping.char_map, recorded);
            debug_assert_spans(&final_mapping, &spans);
            return ProcessedText {
                text: result,
                mapping: final_mapping,
                spans,
            };
        }

        let spans = resolve_spans(&mapping.char_map, recorded);
        debug_assert_spans(&mapping, &spans);
        ProcessedText {
            text: result,
            mapping,
            spans,
        }
    }

    /// Read the symbols that would break an engine and survived every phase.
    ///
    /// `<`/`>`: TeraTTS reads the delimiters only as its own tag syntax and
    /// rejects the segment; the alphabet-gated engines drop the character and
    /// lose what it stood for. The prose phase reads the brackets it can still
    /// see, but a later phase — inline code, code narration, a dictionary
    /// reading — writes into an already-replaced region, and `TrackedText`
    /// refuses to edit those (that is what keeps a phase from re-processing
    /// another's output), so its brackets would silently survive. Reading them
    /// once on the finished narration text closes that hole for every producer,
    /// present and future, and keeps the invariant in one place instead of
    /// trusting each normalizer.
    ///
    /// `+`: TeraTTS uses the plus as the stress marker its frontend inserts
    /// before a stressed vowel, so a lone plus reaches the model as a mark
    /// pointing at nothing. Worse, the engine strips every plus when it aligns
    /// its timestamps, so a standalone one makes the prepared text one word
    /// longer than the source and the whole synthesis fails with "word count
    /// changed during preparation". Every surviving plus is a spoken operator
    /// (one reading per sign), except the explicit stress mark a dictionary
    /// entry writes inside a word right before a Russian vowel.
    ///
    /// Native code blocks are still placeholders here: their text is restored
    /// afterwards and its delimiters belong to the adapter (the TeraTTS
    /// neutralizer blanks them inside the code-block span).
    fn read_leftover_symbols(&self, mapping: &mut CharMapping) {
        let transformed = &mapping.transformed;
        if !transformed.contains('<')
            && !transformed.contains('>')
            && !transformed.contains('+')
            && !transformed.contains('/')
            && !transformed.contains('^')
            && !transformed.contains('=')
            && !transformed.contains('*')
            && !transformed.contains('_')
            && !transformed.contains('[')
            && !transformed.contains(']')
            && !transformed.contains('\\')
            && !transformed.contains('#')
            && !transformed.contains('{')
            && !transformed.contains('|')
            && !transformed.contains('@')
            && !transformed.contains('}')
            && !transformed.chars().any(is_unread_symbol)
            && !(self.drop_parentheses && (transformed.contains('(') || transformed.contains(')')))
            && !(self.read_percent && transformed.contains('%'))
            && !(!self.fold_single_quote && transformed.contains('"'))
        {
            return;
        }

        let chars: Vec<char> = transformed.chars().collect();
        // The arithmetic reading of a surviving `*` is decided on the source
        // The arithmetic reading of a surviving `*` and the reference reading
        // of a surviving `#` are decided on the source text: the digit phases
        // have already turned `2*3` into "два*три" and `#360` into
        // "#триста шестьдесят", so the neighbours in the working text no longer
        // carry the digits.
        let original: Vec<char> = if transformed.contains('*') || transformed.contains('#') {
            mapping.original.chars().collect()
        } else {
            Vec::new()
        };
        let mut text = String::with_capacity(transformed.len() + 32);
        let mut char_map = Vec::with_capacity(mapping.char_map.len() + 32);
        let mut index = 0;
        // Dropping a separator that sat between two spaces would leave both
        // adjacent; one boundary is enough, so the earlier one is taken back.
        let collapses = |text: &str, after: usize| {
            text.ends_with(' ') && chars.get(after).is_some_and(|c| c.is_whitespace())
        };
        while index < chars.len() {
            let character = chars[index];
            // Every codepoint of a reading maps to the symbol it replaces,
            // exactly like the prose phase's replacement.
            let range = mapping.char_map[index];
            if character == '+' && self.is_stress_mark(&chars, index) {
                text.push(character);
                char_map.push(range);
                index += 1;
                continue;
            }
            // A run of the same sign is one token, so "++" reads twice but
            // never with a stray space between two separate visits.
            let end = if matches!(character, '+' | '/' | '=' | '*') {
                let mut end = index + 1;
                while end < chars.len() && chars[end] == character {
                    end += 1;
                }
                end
            } else {
                index + 1
            };
            // A separator dropped from between two words needs a space, or the
            // words it stood between would glue together.
            let glued = text.chars().next_back().is_some_and(|c| !c.is_whitespace())
                && chars.get(end).is_some_and(|c| !c.is_whitespace());
            // A bar is a table column or a formula delimiter, not speech: it
            // reads as the same word boundary an unreadable glyph does. (Inside
            // inline code the symbol table still names it "пайп".)
            if character == '|' {
                if glued {
                    text.push(' ');
                    char_map.push((range.0, mapping.char_map[end - 1].1));
                } else if collapses(&text, end) {
                    text.pop();
                    char_map.pop();
                }
                index = end;
                continue;
            }
            // A bracket, a backslash, a brace or a dollar sign that survived
            // every phase (an unpaired marker, a template fragment, a delimiter
            // of a construct not recognized as math) is structure, not speech:
            // no engine alphabet carries it, so it reads as a separator. A
            // price keeps its currency word from the numeric phase, which
            // consumed the sign before this point. A backslash that survived the
            // escape, path and math passes is a literal backslash (an escape of
            // a non-punctuation character, a LaTeX command, a UNC prefix): no
            // engine reads it, so it reads as a separator too. Parentheses are
            // the same only for an engine whose alphabet lacks them (Silero);
            // dropping them uncompensated would glue their neighbours, so a
            // Drop profile treats them as the same word boundary.
            if matches!(character, '_' | '[' | ']' | '\\' | '{' | '}' | '$')
                || (self.drop_parentheses && matches!(character, '(' | ')'))
            {
                if glued {
                    text.push(' ');
                    char_map.push((range.0, mapping.char_map[end - 1].1));
                } else if collapses(&text, end) {
                    text.pop();
                    char_map.pop();
                }
                index = end;
                continue;
            }
            // A star that survived emphasis pairing is a wildcard or a
            // fragment of broken markup, not arithmetic: `/home/*/.ssh` reads
            // as words, while `2*3` keeps its multiplication reading.
            if character == '*' {
                // The whole run, not just its first character: `2**3` is one
                // two-sign operator whose neighbours are the digits.
                let after_run = mapping.char_map[end - 1].1;
                let before = range.0.checked_sub(1).and_then(|at| original.get(at));
                let arithmetic = normalizers::emphasis::is_arithmetic_operator(
                    before.copied(),
                    original.get(after_run).copied(),
                );
                if !arithmetic {
                    if glued {
                        text.push(' ');
                        char_map.push((range.0, mapping.char_map[end - 1].1));
                    } else if collapses(&text, end) {
                        text.pop();
                        char_map.pop();
                    }
                    index = end;
                    continue;
                }
            }
            let readable = matches!(
                character,
                '<' | '>' | '+' | '/' | '=' | '*' | '#' | '^' | '@'
            ) || is_latex_math_placeholder(character)
                || (self.read_percent && character == '%');
            if !readable {
                if is_unread_symbol(character) || (!self.fold_single_quote && character == '"') {
                    // The same boundary rule as the `_` branch above: a space
                    // between two words, nothing next to whitespace.
                    if glued {
                        text.push(' ');
                        char_map.push((range.0, mapping.char_map[end - 1].1));
                    } else if collapses(&text, end) {
                        text.pop();
                        char_map.pop();
                    }
                    index = end;
                    continue;
                }
                for symbol_character in &chars[index..end] {
                    text.push(*symbol_character);
                    char_map.push(range);
                }
                index = end;
                continue;
            }
            // Prose slashes and equals signs are not the code readings of the
            // shared table (`/` is "делить" there, `//` is integer division):
            // what survived every other phase is punctuation, spoken per sign.
            let reading = match character {
                '/' => vec!["слэш"; end - index].join(" "),
                '=' => vec!["равно"; end - index].join(" "),
                // Prose caret is a power operator; the shared symbol table
                // keeps «каретка» for inline code and identifiers.
                '^' => "в степени".to_string(),
                // An issue or pull-request reference: the source had a digit
                // right after the hash, so the hash names a number.
                '#' if original
                    .get(range.1)
                    .is_some_and(|next| next.is_ascii_digit()) =>
                {
                    "номер".to_string()
                }
                // A LaTeX command from a math span travels as a placeholder
                // until this phase so numeric readings and whitespace collapse
                // run before its spoken symbol reading.
                other if is_latex_math_placeholder(other) => self.symbol_reading(
                    latex_math_placeholder_symbol(other)
                        .expect("a placeholder carries a canonical symbol"),
                    end - index,
                ),
                _ => self.symbol_reading(character, end - index),
            };
            // This runs after the whitespace post-processing, so the padding is
            // added only where a neighbour does not already provide one.
            let pad_before = !text.chars().next_back().is_some_and(char::is_whitespace);
            let pad_after = !chars.get(end).copied().is_some_and(char::is_whitespace);
            if pad_before {
                text.push(' ');
                char_map.push(range);
            }
            for reading_character in reading.chars() {
                text.push(reading_character);
                char_map.push(range);
            }
            if pad_after {
                text.push(' ');
                char_map.push(range);
            }
            index = end;
        }

        mapping.transformed = text;
        mapping.char_map = char_map;
    }

    /// Whether the `+` at `index` is the explicit stress mark of a dictionary
    /// reading (`М+осква`), the one mark TeraTTS understands.
    ///
    /// The shape alone cannot decide it: an expression (`а+а`) looks exactly
    /// like a mark, and reading a dictionary mark as "плюс" instead would
    /// mangle a pronunciation the user typed. So the token around the mark is
    /// looked up in the dictionary's stressed readings: only a mark that came
    /// from an entry is kept.
    fn is_stress_mark(&self, chars: &[char], index: usize) -> bool {
        let is_word_char = |c: char| c.is_alphabetic() || c == '+';
        let mut start = index;
        while start > 0 && is_word_char(chars[start - 1]) {
            start -= 1;
        }
        let mut end = index + 1;
        while end < chars.len() && is_word_char(chars[end]) {
            end += 1;
        }
        let word: String = chars[start..end].iter().filter(|c| **c != '+').collect();
        self.user_dictionary.carries_stress_mark(&word)
    }

    /// The spoken form of one symbol the operator phase left behind.
    fn symbol_reading(&self, symbol: char, count: usize) -> String {
        let run = symbol.to_string().repeat(count);
        let known = self.symbol_normalizer.normalize(&run);
        if known != run.as_str() {
            return known.to_string();
        }
        // A run longer than the table's longest entry reads once per sign.
        let single = symbol.to_string();
        let unit = self.symbol_normalizer.normalize(&single);
        vec![unit; count].join(" ")
    }

    // ── Private processing helpers ─────────────────────────────────────────────

    fn process_inline_code_tracked(&self, tracked: &mut TrackedText) {
        let snapshot = tracked.text().to_string();
        let replacements: Vec<(usize, usize, String)> = re_inline_code()
            .captures_iter(&snapshot)
            .map(|caps| {
                let whole = caps.get(0).expect("whole match");
                let code = caps.get(1).expect("code capture").as_str();
                (whole.start(), whole.end(), self.read_inline_code(code))
            })
            .collect();
        // The quote phase folds `'` to `"` for GigaEdge before this pass, and
        // other earlier phases may commit a glyph inside the span too. The
        // span is still one construct: its reading supersedes those interior
        // replacements instead of being skipped as an overlap.
        tracked.replace_byte_ranges_absorbing_replacements(replacements);
    }

    fn read_inline_code(&self, code: &str) -> String {
        // Pre-process Greek and special symbols
        let mut processed = code.to_string();
        let mut has_special = false;

        for (ch, repl) in GREEK_LETTERS.iter() {
            if processed.contains(*ch) {
                processed = processed.replace(*ch, &format!(" {} ", repl));
                has_special = true;
            }
        }
        for (ch, repl) in ARROW_SYMBOLS.iter() {
            if processed.contains(*ch) {
                processed = processed.replace(*ch, &format!(" {} ", repl));
                has_special = true;
            }
        }
        processed = processed.split_whitespace().collect::<Vec<_>>().join(" ");

        // A filesystem path reads through the same normalizer as a path in
        // prose: character-by-character code transliteration would turn
        // `~/.dsh/cordis.patch.yml` into unpronounceable Cyrillic clusters
        // («дсх», «паткх») that an engine skips entirely.
        if is_filesystem_path(&processed) {
            let url_norm =
                URLPathNormalizer::new(&self.english_normalizer, &self.number_normalizer)
                    .with_user_dictionary(&self.user_dictionary, self.mark_stress);
            return url_norm.normalize_filepath(&processed);
        }

        if has_special {
            return self.normalize_code_words(&processed);
        }

        let user_dict = &self.user_dictionary;
        if processed.contains('_') {
            self.code_normalizer
                .normalize_snake_case(&processed, user_dict, self.mark_stress)
        } else if processed.contains('-') && !processed.starts_with('-') {
            self.code_normalizer
                .normalize_kebab_case(&processed, user_dict, self.mark_stress)
        } else if processed.chars().skip(1).any(|c| c.is_uppercase())
            && processed.chars().any(|c| c.is_lowercase())
        {
            self.code_normalizer
                .normalize_camel_case(&processed, user_dict, self.mark_stress)
        } else {
            self.normalize_code_words(&processed)
        }
    }

    fn normalize_code_words(&self, code: &str) -> String {
        code.split_whitespace()
            .map(|word| {
                // A lone symbol (`&`, `|`, `$`) is not a code word: the code
                // chain passes it through, and an engine whose alphabet lacks
                // it drops the segment. The shared table names it instead, so
                // `` `&` `` reads the same as a literal ampersand in prose.
                let reading = self.symbol_normalizer.normalize(word);
                if reading != word {
                    return reading.to_string();
                }
                let lower = word.to_lowercase();
                // Underscores win over dashes, mirroring the phase's own
                // branch order, so `--dry_run` splits like `dry_run`.
                if !lower.contains('_')
                    && lower.contains('-')
                    && lower.chars().any(|c| c.is_ascii_alphabetic())
                {
                    // A flag's dashes are separators, not sounds, and the kebab
                    // split also reads the words around them: `--force` → «форс»,
                    // `--dry-run` → «драй ран».
                    self.code_normalizer.normalize_kebab_case(
                        &lower,
                        &self.user_dictionary,
                        self.mark_stress,
                    )
                } else {
                    // Single words go through the shared chain: the user
                    // dictionary, the code-word table, curated English words,
                    // then the English spelling rules.
                    self.code_normalizer.normalize_snake_case(
                        &lower,
                        &self.user_dictionary,
                        self.mark_stress,
                    )
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Strip the markers around a Markdown construct while keeping its text
    /// editable by the later phases.
    ///
    /// Replacing the whole construct at once would map every text character to
    /// the full match, and `TrackedText` skips already-replaced regions, so a
    /// link text or an image alt text would never reach the identifier or the
    /// English phase. The marker ranges are removed separately instead; a
    /// prefix glued to a preceding word gains a space, or the two would merge.
    fn strip_markdown_markers(
        &self,
        tracked: &mut TrackedText,
        pattern: &Regex,
        text_group: usize,
    ) {
        let snapshot = tracked.text().to_string();
        let mut ranges: Vec<(usize, usize, String)> = Vec::with_capacity(16);
        for caps in pattern.captures_iter(&snapshot) {
            let whole = caps.get(0).expect("whole match");
            let text = caps.get(text_group).expect("text capture");
            let prefix_glued = snapshot[..whole.start()]
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace());
            let prefix = if prefix_glued { " " } else { "" };
            ranges.push((whole.start(), text.start(), prefix.to_string()));
            ranges.push((text.end(), whole.end(), String::new()));
        }
        tracked.replace_byte_ranges_around_replacements(ranges);
    }

    /// Replace a structural match even when an earlier phase committed a
    /// replacement inside it.
    ///
    /// The whitespace phase collapses a run of two or more spaces into one
    /// committed replacement. A marker regex that includes its padding then
    /// overlaps that replacement, and `TrackedText::sub` skips the whole
    /// match, so "1.  Пункт" leaked into the number phase as "один. Пункт".
    /// A marker is one construct: feed its match through the absorbing
    /// replacement so the collapsed padding goes with the marker.
    fn replace_markdown_structure<F>(
        &self,
        tracked: &mut TrackedText,
        pattern: &Regex,
        mut replacement: F,
    ) where
        F: FnMut(&regex::Captures<'_>) -> String,
    {
        let blocked = tracked.non_whitespace_replacement_byte_ranges();
        let snapshot = tracked.text().to_string();
        let mut ranges = Vec::new();
        let mut blocked_index = 0;
        for caps in pattern.captures_iter(&snapshot) {
            let whole = caps.get(0).expect("whole match");
            // An escaped literal (`\#`, `1\.`) is not structure: keep the
            // rule `TrackedText::sub` has for any non-whitespace replacement.
            while blocked_index < blocked.len() && blocked[blocked_index].1 <= whole.start() {
                blocked_index += 1;
            }
            if blocked_index < blocked.len() && blocked[blocked_index].0 < whole.end() {
                continue;
            }
            ranges.push((whole.start(), whole.end(), replacement(&caps)));
        }
        tracked.replace_byte_ranges_absorbing_replacements(ranges);
    }

    /// Replaces math spans (`$$…$$`, marker-bearing `$…$`, `\(...\)`,
    /// `\[...\]`) with their content, removing only the delimiter runs and
    /// replacing known LaTeX commands with a placeholder carrying their
    /// canonical Unicode symbol.
    ///
    /// The content stays editable by the later phases: replacing the whole span
    /// would mark every formula character as already replaced, so the
    /// identifier, numeric and English phases would skip it. Commands become
    /// placeholders rather than spoken words here: a reading placed before the
    /// numeric phase would influence numeral gender (`2 \cdot` as «две
    /// умножить») and `≈`/`±` would be claimed together with a following
    /// number, dropping the overlapping numeric span. The leftover phase reads
    /// the placeholder through the shared table, after numerics and whitespace
    /// collapse. An opening `\(`/`\[` or `$$` delimiter adds one pad space when
    /// the preceding character and the formula's first character are
    /// non-whitespace; single-dollar math keeps its previous no-pad delimiter
    /// behaviour.
    fn read_math_spans(&self, tracked: &mut TrackedText, spans: Vec<(usize, usize, usize, usize)>) {
        if spans.is_empty() {
            return;
        }
        let snapshot = tracked.text().to_string();
        let mut ranges: Vec<(usize, usize, String)> = Vec::with_capacity(spans.len() * 2);
        for &(whole_start, content_start, content_end, whole_end) in &spans {
            let opener = &snapshot[whole_start..content_start];
            let prefix = if (opener.starts_with('\\') || opener == "$$")
                && snapshot[..whole_start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_whitespace())
                && snapshot[content_start..content_end]
                    .chars()
                    .next()
                    .is_some_and(|c| !c.is_whitespace())
            {
                " "
            } else {
                ""
            };
            ranges.push((whole_start, content_start, prefix.to_string()));
            ranges.push((content_end, whole_end, String::new()));
            let content = &snapshot[content_start..content_end];
            for caps in re_latex_command().captures_iter(content) {
                let command = caps.get(1).expect("command capture").as_str();
                let Some(placeholder) = latex_math_placeholder(command) else {
                    continue;
                };
                let matched = caps.get(0).expect("whole match");
                ranges.push((
                    content_start + matched.start(),
                    content_start + matched.end(),
                    placeholder.to_string(),
                ));
            }
        }
        tracked.replace_byte_ranges_around_replacements(ranges);
    }

    /// Reads LaTeX math delimiters `\(...\)` and `\[...\]` before the
    /// Markdown escape pass.
    ///
    /// `re_md_escape` treats `\(` and `\)` as escaped literal parentheses, so
    /// the paired delimiters have to be consumed first; an unmatched delimiter
    /// falls through to the escape pass. The dollar math passes still run later.
    /// A delimiter whose backslash is itself escaped by an odd backslash run
    /// (`\\\(`) is Markdown-escaped, not math, and is left to the escape pass.
    fn process_latex_math_tracked(&self, tracked: &mut TrackedText) {
        let snapshot = tracked.text().to_string();
        let escaped = |position: usize| {
            snapshot.as_bytes()[..position]
                .iter()
                .rev()
                .take_while(|&&byte| byte == b'\\')
                .count()
                % 2
                == 1
        };
        let mut spans: Vec<(usize, usize, usize, usize)> = Vec::new();
        for pattern in [re_md_latex_math_inline(), re_md_latex_math_display()] {
            for caps in pattern.captures_iter(&snapshot) {
                let whole = caps.get(0).expect("whole match");
                let content = caps.get(1).expect("content capture");
                let closer_start = whole.end() - 2;
                if escaped(whole.start()) || escaped(closer_start) {
                    continue;
                }
                spans.push((whole.start(), content.start(), content.end(), whole.end()));
            }
        }
        spans.sort_unstable_by_key(|span| span.0);
        let mut kept = Vec::with_capacity(spans.len());
        let mut next_free = 0;
        for span in spans {
            if span.0 >= next_free {
                next_free = span.3;
                kept.push(span);
            }
        }
        self.read_math_spans(tracked, kept);
    }

    fn process_markdown_tracked(&self, tracked: &mut TrackedText, expand_digits: bool) {
        // LaTeX math delimiters must run before the Markdown escape pass:
        // `re_md_escape` consumes `\(` and `\)` as escaped parentheses.
        self.process_latex_math_tracked(tracked);
        // An HTML entity encodes one character, not a word: `&amp;` is an
        // ampersand, `&nbsp;` a space, `&#8212;` an em dash. Decoding runs before
        // every content phase, so the character it produces goes through the
        // usual rules (a decoded `<` reads «меньше», a decoded `&` «амперсанд»,
        // a decoded `—` becomes the dash pause). An unknown entity is dropped:
        // its name is not speech, and the ampersand left behind is not in any
        // engine alphabet either.
        tracked.sub(re_html_entity(), |caps| {
            let whole = caps.get(0).expect("whole match").as_str();
            // `&` and `;` are one byte each, so the slice is safe.
            speak_entity(whole)
        });
        // A backslash escapes the next Markdown punctuation and carries no
        // sound of its own: `\*` is a literal star, `\_` a literal underscore.
        // The unescape runs before the emphasis scan, so an escaped delimiter
        // is never paired as markup.
        tracked.sub(re_md_escape(), |caps| {
            caps.get(1).expect("capture group").as_str().to_string()
        });
        // Emphasis delimiters are formatting, not speech (issue #441). Runs
        // before the numbered-list pass, so a bolded `**1.` still starts its
        // line with the marker and reads as "первое:".
        normalizers::emphasis::strip(tracked);
        // Strikethrough is formatting like emphasis: `~~текст~~` is its text,
        // while a lone `~` (an approximation sign) has no pair and stays.
        self.strip_markdown_markers(tracked, re_md_strikethrough(), 1);
        self.replace_markdown_structure(tracked, re_heading(), |_| String::new());
        // A setext heading underline (`===` / `---` on its own line) is
        // structure: the heading text above it already carries the content, and
        // the operator phase would otherwise read the line as `строго равно`.
        tracked.sub(re_md_setext_underline(), |_| String::new());
        // Blockquote markers are structure, not speech; leaving them in the
        // text also trips the TeraTTS tag validation on a leading `>`.
        self.replace_markdown_structure(tracked, re_blockquote(), |_| String::new());
        // Bullet markers are structure as well: a `*` bullet would otherwise
        // read as "умножить", a `+` bullet as "плюс".
        self.replace_markdown_structure(tracked, re_md_bullet(), |_| String::new());

        // Task-list checkboxes, footnote and link reference definitions are
        // structure too. A footnote keeps its text; a link definition goes
        // whole, because the URL it carries is not speech.
        self.replace_markdown_structure(tracked, re_md_task_marker(), |_| String::new());
        self.replace_markdown_structure(tracked, re_md_footnote_definition(), |_| String::new());
        tracked.sub(re_md_reference_definition(), |_| String::new());
        self.replace_markdown_structure(tracked, re_md_footnote_reference(), |_| String::new());
        self.strip_markdown_markers(tracked, re_md_reference_link(), 1);
        images::normalize(tracked, self.image_mode);

        // Math delimiters are structure and the formula between them is read.
        // Only the delimiters are removed: replacing the whole span with its
        // content would mark the formula as already replaced and the English
        // and identifier phases would skip it. An inline `$...$` counts as
        // math only when it carries a marker a price would not (`^`, `=`, `_`,
        // a brace): `$5` stays a price.
        {
            let snapshot = tracked.text().to_string();
            let mut spans: Vec<(usize, usize, usize, usize)> = re_md_math_block()
                .captures_iter(&snapshot)
                .map(|caps| {
                    let whole = caps.get(0).expect("whole match");
                    let content = caps.get(1).expect("capture group");
                    (whole.start(), content.start(), content.end(), whole.end())
                })
                .collect();
            for caps in re_md_math_inline().captures_iter(&snapshot) {
                let whole = caps.get(0).expect("whole match");
                let content = caps.get(1).expect("capture group");
                let overlaps = spans
                    .iter()
                    .any(|span| whole.start() < span.3 && span.0 < whole.end());
                if content.as_str().contains(['^', '=', '_', '{', '}']) && !overlaps {
                    spans.push((whole.start(), content.start(), content.end(), whole.end()));
                }
            }
            self.read_math_spans(tracked, spans);
        }
        // A template's markers are render syntax: `{{ name }}` reads its name.
        self.replace_markdown_structure(tracked, re_md_template(), |_| " ".to_string());
        // An autolink keeps its address and loses the angle brackets; the URL
        // phase then reads the address the same way it reads a bare one.
        self.strip_markdown_markers(tracked, re_md_autolink(), 1);

        // Markdown links: [text](url) → text (link text preserved for further normalization).
        //
        // Two-pass strip: first "[", then "](url)". Replacing the whole "[text](url)" at once
        // would assign every link-text character to the full "[text](url)" range, preventing
        // subsequent phases (CamelCase etc.) from processing those characters — TrackedText
        // skips regions already marked as replaced.
        {
            let snapshot = tracked.text().to_string();
            // Collect the "[" prefix and the "](url "title")" suffix of every link.
            // The batch helper removes the parts of each range that do not overlap
            // a replacement, so a doubled space in the title no longer keeps the
            // whole suffix alive.
            let link_ranges: Vec<(usize, usize, String)> = re_md_link_full()
                .captures_iter(&snapshot)
                .flat_map(|caps| {
                    let full_m = caps.get(0).unwrap();
                    let text_m = caps.get(1).unwrap();
                    // "[" is a 1-byte ASCII char.
                    let bracket_start = full_m.start();
                    let bracket_end = bracket_start + 1;
                    let suffix_start = text_m.end();
                    let suffix_end = full_m.end();
                    // A glued link brackets a word boundary (`CVE.[12]`); removing
                    // the bracket without a separator would merge the link text
                    // with the preceding token and hide the number from the
                    // numbers phase.
                    let needs_separator = snapshot[..bracket_start]
                        .chars()
                        .next_back()
                        .is_some_and(|c| !c.is_whitespace());
                    let prefix = if needs_separator { " " } else { "" };
                    [
                        (bracket_start, bracket_end, prefix.to_string()),
                        (suffix_start, suffix_end, String::new()),
                    ]
                })
                .collect();
            tracked.replace_byte_ranges_around_replacements(link_ranges);
        }

        // Numbered lists: "1. " → "первое: ". Gated with the digit phases: the
        // marker is a number, and an engine that reads digits itself does not
        // need it spelled out.
        if expand_digits {
            let num = &self.number_normalizer;
            self.replace_markdown_structure(tracked, re_md_list_number(), |caps| {
                let n: u32 = caps.get(1).unwrap().as_str().parse().unwrap_or(0);
                let ordinal = match n {
                    1 => "первое".to_string(),
                    2 => "второе".to_string(),
                    3 => "третье".to_string(),
                    4 => "четвёртое".to_string(),
                    5 => "пятое".to_string(),
                    6 => "шестое".to_string(),
                    7 => "седьмое".to_string(),
                    8 => "восьмое".to_string(),
                    9 => "девятое".to_string(),
                    10 => "десятое".to_string(),
                    _ => num.normalize_number(&n.to_string()),
                };
                format!("{}:", ordinal)
            });
        }

        // Markdown tables: the delimiter row is structure, not speech; each
        // remaining row reads as its label and its values (change
        // `read-markdown-tables`). Runs after the list pass so a row whose
        // label starts with "1. " is not mistaken for a numbered list.
        normalizers::tables::normalize(tracked);
    }

    /// Whole-token user-dictionary pass for hyphenated keys (change
    /// `add-hyphenated-dictionary-keys`): replace a token that exactly matches
    /// a key containing a hyphen, case-insensitively, before the code-identifier
    /// phase splits kebab identifiers into parts.
    ///
    /// Only exact whole-token hits are replaced; everything else flows into the
    /// identifier phase unchanged, so part entries keep working and a
    /// hyphenated entry never rewrites a fragment of a longer identifier.
    fn process_hyphenated_dictionary_tracked(
        &mut self,
        tracked: &mut TrackedText,
        recorded: &mut Vec<RecordedSpan>,
    ) {
        if !self.user_dictionary.has_hyphenated_keys() {
            return;
        }
        let snapshot = tracked.text().to_string();
        let matches = self.dictionary_hits(&snapshot, re_user_dict_hyphenated());
        self.apply_dictionary_matches(tracked, recorded, matches);
    }

    /// User-dictionary pre-pass (change `user-dictionary`): replace tokens
    /// that exactly match an entry key, case-insensitively, with the entry's
    /// spoken form. Only exact hits are replaced — non-hits flow into the
    /// English-word phase unchanged, so built-in behavior and golden fixtures
    /// are unaffected.
    fn process_user_dictionary_tracked(
        &mut self,
        tracked: &mut TrackedText,
        recorded: &mut Vec<RecordedSpan>,
    ) {
        if self.user_dictionary.is_empty() {
            return;
        }
        let snapshot = tracked.text().to_string();
        // A script the dictionary cannot match costs no scan: the two candidate
        // patterns are disjoint, so a Latin-only dictionary never pays for the
        // Cyrillic pass and vice versa.
        let mut matches: Vec<(usize, usize, String)> = Vec::new();
        if self.user_dictionary.has_keys_in(KeyScript::Latin) {
            matches.extend(self.dictionary_hits(&snapshot, re_user_dict_token()));
        }
        if self.user_dictionary.has_keys_in(KeyScript::Cyrillic) {
            matches.extend(self.dictionary_hits(&snapshot, re_user_dict_token_cyrillic()));
        }
        // Two passes produce two sorted runs, not one: the replacement applies
        // in reverse order, so the merged list has to be sorted by start.
        matches.sort_by_key(|(start, _, _)| *start);
        self.apply_dictionary_matches(tracked, recorded, matches);
    }

    /// Record dictionary hits as override spans and replace them in the text.
    /// Shared by both dictionary passes, so "a hit is an override span plus a
    /// replacement" has one home.
    fn apply_dictionary_matches(
        &self,
        tracked: &mut TrackedText,
        recorded: &mut Vec<RecordedSpan>,
        matches: Vec<(usize, usize, String)>,
    ) {
        if matches.is_empty() {
            return;
        }
        let offsets = byte_to_char_offsets(tracked.text());
        let ranges: Vec<(usize, usize)> = matches.iter().map(|(s, e, _)| (*s, *e)).collect();
        record_byte_ranges(
            tracked,
            &offsets,
            SpanKind::DictionaryOverride,
            None,
            &ranges,
            recorded,
        );
        tracked.replace_byte_ranges(matches);
    }

    /// Exact case-insensitive dictionary hits of one candidate pattern, with the
    /// text to insert already resolved for the active stress mode.
    fn dictionary_hits(&self, text: &str, pattern: &Regex) -> Vec<(usize, usize, String)> {
        pattern
            .captures_iter(text)
            .filter_map(|caps| {
                let m = caps.get(0)?;
                let word_lower = m.as_str().to_lowercase();
                self.user_dictionary
                    .resolve(&word_lower, self.mark_stress)
                    .map(|to| (m.start(), m.end(), to))
            })
            .collect()
    }

    /// Reading of one pure-letter English run, shared by the pure-word scan
    /// and the letter/digit split so both paths resolve a run identically.
    fn english_word_reading(&mut self, word: &str) -> String {
        let word_lower = word.to_lowercase();
        let folded_lower = fold_latin_diacritics(&word_lower);

        // Priority: single letter by name → curated tables (in any letter
        // case) → composed inflection → abbreviations → transliterate
        use crate::pipeline::normalizers::english::curated_reading;
        if folded_lower.chars().count() == 1
            && folded_lower.chars().all(|c| c.is_ascii_alphabetic())
        {
            // Lone letters are read by English letter name via the same
            // table as code identifiers ("x" → "икс"), not
            // transliterated, and are not tracked as unknown words.
            CodeIdentifierNormalizer::spell_abbreviation(&folded_lower)
        } else if let Some(v) = curated_reading(&folded_lower) {
            // One chain for prose, identifiers and inline code. The lookup runs
            // in any letter case, so "VIEW" reads "вью" exactly like "view"
            // instead of being spelled out.
            v.to_string()
        } else if let Some(composed) = self.english_normalizer.compose_inflection(&folded_lower) {
            // Bounded inflection composition is attempted before the
            // all-uppercase abbreviation rule, so an all-caps inflected
            // form ("SUPPORTING") composes the curated stem reading
            // instead of being spelled letter by letter. The helper
            // fires only for a recognized suffix on a curated stem and
            // never records unknown words, so pure abbreviations
            // ("API", "HTML", "SQL", "JSON") keep their readings.
            composed
        } else if word.chars().all(|c| c.is_ascii_uppercase()) && word.len() >= 2 {
            if self.abbrev_normalizer.reads_as_word(word) {
                // Long vowel-rich all-caps tokens ("DEVELOPER",
                // "JAVASCRIPT") are words, not initialisms: spelling
                // them letter by letter is unreadable. They go through
                // the digraph transliteration and are tracked as
                // unknown, like any other transliterated word.
                self.english_normalizer.normalize(word, true)
            } else {
                self.abbrev_normalizer.normalize(word)
            }
        } else if crate::pipeline::normalizers::abbreviations::as_word()
            .contains_key(folded_lower.as_str())
        {
            crate::pipeline::normalizers::abbreviations::as_word()[folded_lower.as_str()]
                .to_string()
        } else {
            self.english_normalizer.normalize(word, true)
        }
    }

    /// Reading of a token that looks like a commit hash (`50c6792`).
    ///
    /// The predicate is narrow on purpose — six or more ASCII hex characters
    /// with at least one digit and one letter — so a version (`3d`), a short
    /// code (`p95`) and an all-digit number keep their existing readings. A
    /// hex-shaped token that is not a hash (`cafe01`) still reads per
    /// character: it is a code token, not a word, and spelling it out beats
    /// guessing a word reading.
    ///
    /// Within that shape, a matched token reads character by character:
    /// digits as numerals, letters by name, joined with single spaces.
    fn hex_hash_reading(&self, token: &str, expand_digits: bool) -> Option<String> {
        expand_digits.then(|| commit_hash_reading(token)).flatten()
    }

    /// Reading of a token that mixes letters and digits.
    ///
    /// A curated whole-token reading wins (`mp3` → "эм пэ три"); otherwise the
    /// token is split into letter and digit runs and each run is resolved by
    /// the normalizer that owns it. The split happens here, after the
    /// identifier phase, so camelCase/snake_case identifiers are never torn
    /// apart by it.
    fn mixed_alnum_reading(&mut self, token: &str, expand_digits: bool) -> String {
        use crate::pipeline::normalizers::english::IT_TERMS;
        let lower = token.to_lowercase();
        if let Some(v) = IT_TERMS.get(lower.as_str()) {
            return v.to_string();
        }

        if let Some(reading) = self.hex_hash_reading(token, expand_digits) {
            return reading;
        }

        let chars: Vec<char> = token.chars().collect();
        let mut parts = Vec::new();
        let mut index = 0;
        while index < chars.len() {
            let digits = chars[index].is_ascii_digit();
            let mut end = index + 1;
            while end < chars.len() && chars[end].is_ascii_digit() == digits {
                end += 1;
            }
            let run: String = chars[index..end].iter().collect();
            if digits {
                if expand_digits {
                    parts.push(self.number_normalizer.normalize_number(&run));
                } else {
                    parts.push(run);
                }
            } else if run.chars().all(is_cyrillic) {
                // Cyrillic letters are already readable by the engine; only
                // the digit run needs words. Joining the runs with a space
                // separates them: `1а` reads «один а».
                parts.push(run);
            } else if run.len() == 1 {
                parts.push(CodeIdentifierNormalizer::spell_abbreviation(&run));
            } else if !run.is_ascii() {
                parts.push(self.english_word_reading(&run));
            } else if let Some(reading) = self.code_normalizer.builtin_reading(&run.to_lowercase())
            {
                parts.push(reading.to_string());
            } else {
                parts.push(self.english_normalizer.normalize(&run, true));
            }
            index = end;
        }
        parts.join(" ")
    }

    /// Letter-digit tokens matched by the mixed-token patterns with their
    /// readings, sorted by position.
    fn mixed_alnum_readings(
        &mut self,
        text: &str,
        expand_digits: bool,
    ) -> Vec<(usize, usize, String)> {
        let mut matches: Vec<(usize, usize, String)> = re_mixed_alnum()
            .find_iter(text)
            .map(|matched| {
                (
                    matched.start(),
                    matched.end(),
                    self.mixed_alnum_reading(matched.as_str(), expand_digits),
                )
            })
            .collect();
        matches.extend(
            re_accented_alnum()
                .find_iter(text)
                .filter(|matched| !matched.as_str().is_ascii())
                .map(|matched| {
                    (
                        matched.start(),
                        matched.end(),
                        self.mixed_alnum_reading(matched.as_str(), expand_digits),
                    )
                }),
        );
        matches.sort_unstable_by_key(|(start, _, _)| *start);
        matches
    }

    /// Reads one match of an identifier pattern with its owning normalizer.
    fn identifier_reading(&self, kind: IdentifierKind, token: &str) -> String {
        let code = &self.code_normalizer;
        let user_dict = &self.user_dictionary;
        let mark_stress = self.mark_stress;
        match kind {
            IdentifierKind::CamelLower
            | IdentifierKind::Pascal
            | IdentifierKind::MixedCaseAlnum
            | IdentifierKind::AlnumTail => code.normalize_camel_case(token, user_dict, mark_stress),
            IdentifierKind::DigitInside => {
                // A token without a lower-case letter is an acronym spelled with
                // a digit (`WAV2VEC`): its lower-case form reads as words, which
                // is what the rest of the pipeline does with acronyms.
                let lowered;
                let token = if token
                    .chars()
                    .filter(|character| character.is_alphabetic())
                    .all(|character| character.is_uppercase())
                {
                    lowered = token.to_lowercase();
                    lowered.as_str()
                } else {
                    token
                };
                code.normalize_camel_case(token, user_dict, mark_stress)
            }
            IdentifierKind::Snake => code.normalize_snake_case(token, user_dict, mark_stress),
            IdentifierKind::Kebab => code.normalize_kebab_case(token, user_dict, mark_stress),
        }
    }

    /// Transliterates English words, abbreviations and letter-digit tokens.
    ///
    /// `protect_native_identifiers` keeps the identifiers the profile left to
    /// the engine out of the match set when the user asked for Russian prose —
    /// the mixed mode. The ranges are taken from the same snapshot the matches
    /// are taken from, so the special-term rewrites above cannot shift them,
    /// and an identifier the user dictionary already partly rewrote leaves its
    /// remaining Latin parts to transliteration.
    fn process_english_tracked(
        &mut self,
        tracked: &mut TrackedText,
        expand_digits: bool,
        protect_native_identifiers: bool,
    ) {
        // Special programming language terms (C++, C#, F#) before general English processing.
        let special_terms: &[(&str, &str)] = &[
            ("C++", "си плюс плюс"),
            ("c++", "си плюс плюс"),
            ("C#", "си шарп"),
            ("c#", "си шарп"),
            ("F#", "эф шарп"),
            ("f#", "эф шарп"),
        ];
        for (term, replacement) in special_terms {
            tracked.replace(term, replacement);
        }

        // General English word handling via IT_TERMS, abbreviations, and transliteration.
        // Collect matches first, then process — avoids borrow issues with &mut self.
        let snapshot = tracked.text().to_string();
        let protected = if protect_native_identifiers {
            find_identifier_ranges(&snapshot)
        } else {
            Vec::new()
        };
        let mut matches: Vec<(usize, usize, String)> = re_english_words()
            .captures_iter(&snapshot)
            .map(|caps| {
                let m = caps.get(0).unwrap();
                (m.start(), m.end(), self.english_word_reading(m.as_str()))
            })
            .collect();
        matches.extend(self.mixed_alnum_readings(&snapshot, expand_digits));
        matches.retain(|(start, end, _)| !overlaps_ranges(&protected, *start, *end));
        matches.sort_unstable_by_key(|(start, _, _)| *start);

        tracked.replace_byte_ranges(matches);
    }
}

impl Default for TTSPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl TTSPipeline {
    /// Normalized text under the reference profile, mapping discarded.
    ///
    /// Test-only: production callers need the mapping for word highlighting, so
    /// no bare `process()` exists on the public surface.
    #[cfg(test)]
    fn process_text(&mut self, input: &str) -> String {
        self.process_for_engine(input, &crate::REFERENCE_PROFILE)
            .text
    }
}

// ── Tests ──────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests;
