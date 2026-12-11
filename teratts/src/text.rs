//! Russian text frontend: language tags, RUAccent dictionary stress, and the
//! codepoint gate.
//!
//! The engine is deliberately not a normalizer. The shared pipeline has already
//! expanded numbers, units and Latin fragments according to the text profile;
//! this module only does what is specific to TeraTTSv2: wrap the text in the
//! `<ru>` tag the model requires, apply the deterministic RUAccent dictionary
//! (`ё` words and `+` stress marks), normalize to NFKD, and drop codepoints the
//! model's 65 536-entry alphabet does not contain — with one counted warning,
//! never silently.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::LazyLock;

use flate2::read::GzDecoder;
use regex::Regex;
use tracing::warn;
use unicode_normalization::UnicodeNormalization;

use crate::error::{Error, Result};
use crate::indexer::Indexer;

static WORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-zА-Яа-яЁё+]+").expect("word regex"));
/// Characters that may not appear in the input: the engine owns the only tags.
const MARKUP: [char; 2] = ['<', '>'];

/// Deterministic RUAccent dictionary mode.
///
/// Loads the four shipped dictionaries but only `accents` and `yo_words` are
/// consulted; `omographs` and `yo_homographs` belong to the neural full mode
/// that this engine does not ship.
pub struct Accentizer {
    accents: HashMap<String, String>,
    yo_words: HashMap<String, String>,
    /// Loaded for format completeness; the dictionary mode never consults
    /// them (they belong to the neural full mode this engine does not ship).
    _omographs: HashMap<String, Vec<String>>,
    _yo_homographs: HashMap<String, String>,
}

impl Accentizer {
    /// Load the dictionaries from the bundle's `ruaccent/dictionary` directory.
    pub fn load(directory: &Path) -> Result<Self> {
        Ok(Self {
            accents: load_json_gz(&directory.join("accents.json.gz"))?,
            yo_words: load_json_gz(&directory.join("yo_words.json.gz"))?,
            _omographs: load_json_gz(&directory.join("omographs.json.gz"))?,
            _yo_homographs: load_json_gz(&directory.join("yo_homographs.json.gz"))?,
        })
    }

    /// Apply dictionary stress to every word of `text`, preserving casing and
    /// any explicit `+` the caller already put in a word.
    pub fn accentuate(&self, text: &str) -> String {
        WORD_RE
            .replace_all(text, |captures: &regex::Captures<'_>| {
                self.word(&captures[0])
            })
            .into_owned()
    }

    fn word(&self, word: &str) -> String {
        // An explicit mark is authoritative: never add a second one.
        if word.contains('+') {
            return word.to_string();
        }
        let lowered = word.to_lowercase();
        let normalized = match self.yo_words.get(&lowered) {
            Some(yo) => fix_capital(word, yo),
            None => word.to_string(),
        };
        let normalized_lower = normalized.to_lowercase();
        // RUAccent stores one accent per word form, and its «года» entry is
        // the colloquial plural («года́»). Prose almost always uses the
        // genitive of a year («го́да»), so the whole form is corrected here.
        if normalized_lower == "года" {
            return match word.chars().next() {
                Some(first) if first.is_uppercase() => "Г+ода".to_string(),
                _ => "г+ода".to_string(),
            };
        }
        let Some(accented) = self.accents.get(&normalized_lower) else {
            return normalized;
        };
        if accented == &normalized_lower {
            return normalized;
        }
        // Transfer the dictionary marker positions to the source spelling.
        let mut target: Vec<char> = normalized.chars().collect();
        let mut inserted = 0;
        for (index, character) in accented.chars().enumerate() {
            if character == '+' {
                let position = index + inserted;
                if position <= target.len() {
                    target.insert(position, '+');
                    inserted += 1;
                }
            }
        }
        target.into_iter().collect()
    }
}

/// Copy the source word's capitalisation onto the dictionary spelling.
///
/// Returns the dictionary spelling unchanged when the lengths differ: the
/// per-character mapping is only meaningful for equal-length strings.
fn fix_capital(source: &str, target: &str) -> String {
    let source: Vec<char> = source.chars().collect();
    let target: Vec<char> = target.chars().collect();
    if source.len() != target.len() {
        return target.into_iter().collect();
    }
    source
        .iter()
        .zip(target.iter())
        .map(|(from, to)| {
            if from.is_uppercase() {
                to.to_uppercase().to_string()
            } else {
                to.to_lowercase().to_string()
            }
        })
        .collect()
}

fn load_json_gz<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let file = File::open(path)
        .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", path.display())))?;
    serde_json::from_reader(GzDecoder::new(file))
        .map_err(|e| Error::BundleCorrupt(format!("{}: {e}", path.display())))
}

/// Language of one synthesis segment; selects the tag and the accent frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Ru,
    En,
}

impl Language {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
        }
    }
}

/// Text ready for the indexer, plus what the alphabet rejected.
#[derive(Debug, Clone)]
pub struct PreparedText {
    /// Tagged, accented, NFKD-normalized text containing only supported
    /// codepoints.
    pub text: String,
    /// Characters dropped by the gate, in order of appearance.
    pub dropped: Vec<char>,
}

/// Validate that the input carries no markup of its own.
///
/// The engine is the only place that emits `<ru>` tags. A stray `<` or `>`
/// would either be read as a broken tag by the model or silently dropped; both
/// are worse than a clear error the user can act on.
pub fn validate_no_markup(text: &str) -> Result<()> {
    if let Some((index, character)) = text
        .char_indices()
        .find(|(_, character)| MARKUP.contains(character))
    {
        return Err(Error::InvalidText(format!(
            "unexpected markup character {character:?} at byte {index}; \
             language tags are added by the engine, not by the caller"
        )));
    }
    Ok(())
}

/// Wrap, (for Russian) accentuate, normalize and gate a text segment.
pub fn prepare(
    text: &str,
    accentizer: &Accentizer,
    indexer: &Indexer,
    language: Language,
) -> Result<PreparedText> {
    prepare_with(text, accentizer, indexer, language, true)
}

/// The first character [`prepare_with`] would drop, with its zero-based
/// character index in `text`.
///
/// Mirrors the gate below: the frontend normalizes the whole string to NFKD,
/// and NFKD decomposes per character, so probing one character at a time asks
/// the same question. Whitespace is never reported: the frontend maps it to a
/// space instead of dropping it.
pub fn first_dropped(text: &str, indexer: &Indexer) -> Option<(char, usize)> {
    for (index, original) in text.chars().enumerate() {
        if original.is_whitespace() {
            continue;
        }
        let dropped = original
            .to_string()
            .nfkd()
            .any(|c| !c.is_whitespace() && !indexer.supports(c));
        if dropped {
            return Some((original, index));
        }
    }
    None
}

/// Like [`prepare`], with control over the dictionary accentuation pass.
///
/// The neural pipeline marks the whole segment before chunking, so its chunks
/// must not be re-accented by the dictionary; `accentuate: false` skips it.
pub fn prepare_with(
    text: &str,
    accentizer: &Accentizer,
    indexer: &Indexer,
    language: Language,
    accentuate: bool,
) -> Result<PreparedText> {
    validate_no_markup(text)?;
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::InvalidText("empty text".into()));
    }
    let body = match language {
        Language::Ru if accentuate => accentizer.accentuate(text),
        _ => text.to_string(),
    };
    let tag = language.tag();
    let wrapped = format!("<{tag}>{body}</{tag}>");
    let normalized: String = wrapped.nfkd().collect();

    let mut kept = String::with_capacity(normalized.len());
    let mut dropped = Vec::new();
    for character in normalized.chars() {
        if indexer.supports(character) {
            kept.push(character);
        } else if character.is_whitespace() {
            // The alphabet has a space but no line breaks or tabs. Dropping
            // them would glue the words on both sides into one token and make
            // the timestamp word count disagree with the source chunk.
            kept.push(' ');
        } else {
            dropped.push(character);
        }
    }

    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let content = kept
        .strip_prefix(&open)
        .and_then(|rest| rest.strip_suffix(&close))
        .unwrap_or("");
    if content.trim().is_empty() {
        return Err(Error::InvalidText(
            "text contains no characters supported by the model".into(),
        ));
    }
    if kept.is_empty() {
        return Err(Error::InvalidText("text produced no tokens".into()));
    }

    if !dropped.is_empty() {
        let total = dropped.len();
        let mut unique: Vec<char> = dropped.clone();
        unique.sort_unstable();
        unique.dedup();
        let shown: Vec<String> = unique
            .iter()
            .take(16)
            .map(|character| format!("{character:?} (U+{:04X})", *character as u32))
            .collect();
        warn!(
            count = total,
            characters = %shown.join(", "),
            "dropped characters absent from the TeraTTS alphabet"
        );
        let digits: Vec<char> = unique
            .iter()
            .copied()
            .filter(char::is_ascii_digit)
            .collect();
        if !digits.is_empty() {
            warn!(
                digits = %digits.iter().collect::<String>(),
                "normalization gap: digits reached the TeraTTS frontend and were dropped; \
                 the pipeline owns number expansion"
            );
        }
    }

    Ok(PreparedText {
        text: kept,
        dropped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    fn write_dict(path: &Path, entries: &[(&str, &str)]) {
        let map: HashMap<&str, &str> = entries.iter().copied().collect();
        let file = File::create(path).unwrap();
        let mut encoder = GzEncoder::new(file, Compression::fast());
        encoder
            .write_all(serde_json::to_string(&map).unwrap().as_bytes())
            .unwrap();
        encoder.finish().unwrap();
    }

    fn accentizer(dir: &Path) -> Accentizer {
        write_dict(
            &dir.join("accents.json.gz"),
            &[
                ("молоко", "молок+о"),
                ("привет", "прив+ет"),
                ("о", "+о"),
                ("года", "год+а"),
            ],
        );
        write_dict(
            &dir.join("yo_words.json.gz"),
            &[("все", "всё"), ("елка", "ёлка")],
        );
        write_dict(&dir.join("omographs.json.gz"), &[]);
        write_dict(&dir.join("yo_homographs.json.gz"), &[]);
        Accentizer::load(dir).unwrap()
    }

    fn indexer() -> Indexer {
        let mut table = vec![-1i32; crate::indexer::TABLE_LEN];
        for (code, id) in [
            ('<', 1),
            ('>', 2),
            ('/', 3),
            ('r', 4),
            ('u', 5),
            ('а', 10),
            ('б', 11),
            ('в', 12),
            ('г', 13),
            ('д', 14),
            ('е', 15),
            ('ж', 16),
            ('з', 17),
            ('и', 18),
            ('й', 19),
            ('к', 20),
            ('л', 21),
            ('м', 22),
            ('н', 23),
            ('о', 24),
            ('п', 25),
            ('р', 26),
            ('с', 27),
            ('т', 28),
            ('у', 29),
            ('ф', 30),
            ('х', 31),
            ('ц', 32),
            ('ч', 33),
            ('ш', 34),
            ('щ', 35),
            ('ъ', 36),
            ('ы', 37),
            ('ь', 38),
            ('э', 39),
            ('ю', 40),
            ('я', 41),
            ('ё', 42),
            (' ', 43),
            ('+', 44),
            (',', 45),
            ('.', 46),
            ('!', 47),
            ('?', 48),
            ('-', 49),
            ('\u{0306}', 50),
            ('\u{0308}', 51),
            ('М', 60),
            ('<', 61),
            ('>', 62),
            ('/', 63),
            ('e', 64),
            ('n', 65),
        ] {
            table[code as usize] = id;
        }
        Indexer::from_table(table)
    }

    #[test]
    fn wraps_and_accentuates_a_dictionary_word() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared =
            prepare("молоко", &accentizer(tmp.path()), &indexer(), Language::Ru).unwrap();
        assert_eq!(prepared.text, "<ru>молок+о</ru>");
    }

    #[test]
    fn year_genitive_is_stressed_on_the_o() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared = prepare("года", &accentizer(tmp.path()), &indexer(), Language::Ru).unwrap();
        assert_eq!(prepared.text, "<ru>г+ода</ru>");
    }

    #[test]
    fn english_segments_are_tagged_en_and_skip_accentuation() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared =
            prepare("молоко", &accentizer(tmp.path()), &indexer(), Language::En).unwrap();
        assert_eq!(prepared.text, "<en>молоко</en>");
        assert!(!prepared.text.contains('+'));
    }

    #[test]
    fn explicit_stress_wins() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared =
            prepare("молок+о", &accentizer(tmp.path()), &indexer(), Language::Ru).unwrap();
        assert_eq!(prepared.text, "<ru>молок+о</ru>");
        assert_eq!(prepared.text.matches('+').count(), 1);
    }

    #[test]
    fn unknown_words_are_untouched() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared = prepare("кот", &accentizer(tmp.path()), &indexer(), Language::Ru).unwrap();
        assert_eq!(prepared.text, "<ru>кот</ru>");
    }

    #[test]
    fn the_probe_reports_what_the_gate_would_drop() {
        let indexer = indexer();

        // NFKD decomposes `й` into `и` + U+0306, and the table has both.
        assert_eq!(first_dropped("привет, й", &indexer), None);
        // Line breaks become a space in the frontend instead of being dropped.
        assert_eq!(first_dropped("привет\nмир", &indexer), None);
        assert_eq!(first_dropped("привет 😀", &indexer), Some(('😀', 7)));
        assert_eq!(first_dropped("привет | мир", &indexer), Some(('|', 7)));
    }

    #[test]
    fn yo_words_are_applied() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared = prepare("елка", &accentizer(tmp.path()), &indexer(), Language::Ru).unwrap();
        let expected: String = "<ru>ёлка</ru>".nfkd().collect();
        assert_eq!(prepared.text, expected);
    }

    #[test]
    fn casing_is_preserved() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared =
            prepare("Молоко", &accentizer(tmp.path()), &indexer(), Language::Ru).unwrap();
        assert_eq!(prepared.text, "<ru>Молок+о</ru>");
    }

    #[test]
    fn unsupported_characters_are_dropped_with_a_warning() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared = prepare(
            "молоко — привет",
            &accentizer(tmp.path()),
            &indexer(),
            Language::Ru,
        )
        .unwrap();
        assert!(!prepared.text.contains('—'));
        assert_eq!(prepared.dropped, vec!['—']);
        assert!(prepared.text.contains("молок+о"));
    }

    #[test]
    fn unsupported_whitespace_becomes_a_space() {
        // The test indexer has no `\n`; dropping it would glue the two words.
        let tmp = tempfile::tempdir().unwrap();
        let prepared = prepare(
            "молоко\nпривет",
            &accentizer(tmp.path()),
            &indexer(),
            Language::Ru,
        )
        .unwrap();
        assert_eq!(prepared.text, "<ru>молок+о прив+ет</ru>");
        assert!(prepared.dropped.is_empty());
    }

    #[test]
    fn digits_are_reported_as_a_normalization_gap() {
        let tmp = tempfile::tempdir().unwrap();
        let prepared = prepare(
            "молоко 5",
            &accentizer(tmp.path()),
            &indexer(),
            Language::Ru,
        )
        .unwrap();
        assert_eq!(prepared.dropped, vec!['5']);
    }

    #[test]
    fn markup_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let accentizer = accentizer(tmp.path());
        let indexer = indexer();
        assert!(prepare("привет < мир", &accentizer, &indexer, Language::Ru).is_err());
        assert!(prepare("<ru>привет</ru>", &accentizer, &indexer, Language::Ru).is_err());
    }

    #[test]
    fn empty_text_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(prepare("   ", &accentizer(tmp.path()), &indexer(), Language::Ru).is_err());
    }

    #[test]
    fn text_of_only_unsupported_characters_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(prepare("—", &accentizer(tmp.path()), &indexer(), Language::Ru).is_err());
    }
}
