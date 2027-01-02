//! Marker-based disambiguation of a dotted `DD.MM.YY` date from a version.
//!
//! The numeric layer parses a date before it parses a version, and a dotted
//! triple with a two-digit year is a valid date and a valid semantic version.
//! Shape alone cannot decide it, so the date parser asks this module whether
//! the surrounding clause carries a date marker and no version marker. Anything
//! less than that is left to the plain-number parser, whose dotted reading is
//! the neutral «точка» form.

use super::{context, lexicon};

/// Words inspected on each side of the triple.
const WINDOW_WORDS: usize = 4;

/// Whether an ambiguous dotted triple is confirmed as a calendar date.
pub(crate) fn dotted_date_confirmed(text: &str, start: usize, end: usize) -> bool {
    let mut markers = Markers::default();
    scan_before(text, start, &mut markers);
    scan_after(text, end, &mut markers);
    markers.reads_as_date()
}

#[derive(Default)]
struct Markers {
    date_noun: bool,
    date_preposition: bool,
    version_noun: bool,
    weak_version: bool,
}

impl Markers {
    /// A version noun beats everything; a date noun beats a weak version
    /// noun; a weak version noun beats a bare date preposition; with only
    /// weak date markers the date reading stands.
    fn reads_as_date(&self) -> bool {
        if self.version_noun {
            return false;
        }
        if self.date_noun {
            return true;
        }
        if self.weak_version {
            return false;
        }
        self.date_preposition
    }

    fn observe(&mut self, token: &str, text: &str, token_end: usize) {
        let lower = token.to_lowercase();
        if is_version_noun(&lower) || is_version_label(&lower) {
            self.version_noun = true;
        } else if is_weak_version(&lower) {
            self.weak_version = true;
        }
        if is_date_noun(&lower) || is_year_word(&lower, text, token_end) {
            self.date_noun = true;
        } else if is_date_preposition(&lower) {
            self.date_preposition = true;
        }
    }
}

fn scan_before(text: &str, pos: usize, markers: &mut Markers) {
    let mut cursor = pos;
    for _ in 0..WINDOW_WORDS {
        let Some(word) = context::word_before(text, cursor) else {
            break;
        };
        if clause_break(&text[word.end..cursor]) {
            break;
        }
        markers.observe(&text[word.start..word.end], text, word.end);
        cursor = word.start;
    }
}

fn scan_after(text: &str, pos: usize, markers: &mut Markers) {
    let mut cursor = pos;
    for _ in 0..WINDOW_WORDS {
        let Some(word) = context::word_after(text, cursor) else {
            break;
        };
        if clause_break(&text[cursor..word.start]) {
            break;
        }
        markers.observe(&text[word.start..word.end], text, word.end);
        cursor = word.end;
    }
}

/// A comma or semicolon separates clauses; markers beyond it belong to another
/// statement and must not vote on this triple.
fn clause_break(gap: &str) -> bool {
    gap.chars().any(|ch| matches!(ch, ',' | ';'))
}

fn has_form(word: &str, stem: &str, endings: &[&str]) -> bool {
    word.strip_prefix(stem)
        .is_some_and(|rest| endings.contains(&rest))
}

const VERSION_NOUNS: &[(&str, &[&str])] = &[
    (
        "верси",
        &["я", "и", "ю", "ей", "ею", "й", "ям", "ями", "ях"],
    ),
    ("ядр", &["о", "а", "у", "ом", "е", "ер", "ам", "ами", "ах"]),
    (
        "билд",
        &["", "а", "у", "ом", "е", "ы", "ов", "ам", "ами", "ах"],
    ),
    (
        "сборк",
        &["а", "и", "у", "ой", "ою", "е", "ам", "ами", "ах"],
    ),
    (
        "пакет",
        &["", "а", "у", "ом", "е", "ы", "ов", "ам", "ами", "ах"],
    ),
    (
        "прошивк",
        &["а", "и", "у", "ой", "ою", "е", "ам", "ами", "ах"],
    ),
    (
        "драйвер",
        &["", "а", "у", "ом", "е", "ы", "ов", "ам", "ами", "ах"],
    ),
    (
        "модул",
        &["ь", "я", "ю", "ем", "е", "и", "ей", "ям", "ями", "ях"],
    ),
    (
        "линукс",
        &["", "а", "у", "ом", "е", "ы", "ов", "ам", "ами", "ах"],
    ),
];

const VERSION_PREFIXES: &[&str] = &[
    "linux", "kernel", "version", "build", "package", "firmware", "driver", "module",
];

const DATE_NOUNS: &[(&str, &[&str])] = &[
    ("дат", &["а", "ы", "е", "у", "ой", "ою", "ам", "ами", "ах"]),
    ("числ", &["о", "а", "у", "ом", "е", "ам", "ами", "ах"]),
];

const YEAR_WORDS: &[&str] = &[
    "год",
    "года",
    "году",
    "годы",
    "годов",
    "годом",
    "годе",
    "годах",
    "гг",
];

const ENGLISH_DATE_PREPOSITIONS: &[&str] = &["on", "since", "until", "before", "after"];

fn is_version_noun(word: &str) -> bool {
    VERSION_NOUNS
        .iter()
        .any(|(stem, endings)| has_form(word, stem, endings))
        || VERSION_PREFIXES
            .iter()
            .any(|prefix| word.starts_with(prefix))
}

fn is_version_label(word: &str) -> bool {
    lexicon::version_label(word)
}

fn is_weak_version(word: &str) -> bool {
    word.starts_with("обнов") || word.starts_with("update")
}

fn is_date_noun(word: &str) -> bool {
    DATE_NOUNS
        .iter()
        .any(|(stem, endings)| has_form(word, stem, endings))
        || word.starts_with("date")
}

fn is_year_word(word: &str, text: &str, token_end: usize) -> bool {
    YEAR_WORDS.contains(&word) || (word == "г" && text[token_end..].starts_with('.'))
}

fn is_date_preposition(word: &str) -> bool {
    lexicon::date_marker_preposition(word) || ENGLISH_DATE_PREPOSITIONS.contains(&word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn confirmed(sentence: &str, triple: &str) -> bool {
        let start = sentence
            .find(triple)
            .expect("the triple is in the sentence");
        dotted_date_confirmed(sentence, start, start + triple.len())
    }

    #[test]
    fn date_markers_confirm_a_two_digit_year() {
        assert!(confirmed("Дата: 15.01.24", "15.01.24"));
        assert!(confirmed("15.01.24 года", "15.01.24"));
        assert!(confirmed("Отчёт от 15.01.24", "15.01.24"));
        assert!(confirmed("С 15.01.24 по 20.01.24", "15.01.24"));
        assert!(confirmed("15.01.24 г.", "15.01.24"));
    }

    #[test]
    fn version_markers_prevent_the_date_reading() {
        assert!(!confirmed("Версия ядра Linux 7.3.11", "7.3.11"));
        assert!(!confirmed("Обновление до 7.3.11", "7.3.11"));
        assert!(!confirmed("7.3.11", "7.3.11"));
        assert!(!confirmed("Дата выхода ядра Linux 7.3.11", "7.3.11"));
    }

    #[test]
    fn a_date_noun_beats_a_weak_version_noun() {
        assert!(confirmed("Дата обновления: 15.01.24", "15.01.24"));
    }

    #[test]
    fn a_comma_ends_the_marker_window() {
        assert!(confirmed("Дата 15.01.24, версия ядра 6.1.12", "15.01.24"));
        assert!(!confirmed(
            "Дата выхода, версия ядра Linux 7.3.11",
            "7.3.11"
        ));
    }

    #[test]
    fn marker_window_stops_at_a_clause_or_sentence_boundary() {
        assert!(confirmed("Дата 15.01.24; версия ядра 6.1.12", "15.01.24"));
        assert!(!confirmed("15.01.24; дата", "15.01.24"));
        assert!(!confirmed("дата; 15.01.24", "15.01.24"));
        assert!(!confirmed("Дата. 7.3.11", "7.3.11"));
        assert!(!confirmed("7.3.11. Дата", "7.3.11"));
        assert!(confirmed("Версия. Дата: 15.01.24", "15.01.24"));
    }

    #[test]
    fn marker_window_is_capped_at_four_words() {
        assert!(confirmed("Дата один два три 15.01.24", "15.01.24"));
        assert!(!confirmed("Дата один два три четыре 15.01.24", "15.01.24"));
    }

    #[test]
    fn marker_word_forms_and_locative_preposition_are_recognized() {
        assert!(confirmed("число 15.01.24", "15.01.24"));
        assert!(confirmed("date 15.01.24", "15.01.24"));
        assert!(confirmed("в 15.01.24", "15.01.24"));
        assert!(!confirmed("update 7.3.11", "7.3.11"));
        assert!(!confirmed("release 7.3.11", "7.3.11"));
    }

    #[test]
    fn english_markers_are_recognized() {
        assert!(confirmed("the release landed on 12.05.24", "12.05.24"));
        assert!(!confirmed("kernel 7.3.11", "7.3.11"));
    }
}
