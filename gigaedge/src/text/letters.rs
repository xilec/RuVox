//! The small letter helpers of the stress stage.
//!
//! Upstream works on UTF-8 bytes and assumes every Russian letter is two
//! bytes. That assumption is invalid in Rust, so everything here operates on
//! `char` and byte offsets are derived from the character positions.

/// The Russian vowels, `ё` included.
const VOWELS: &str = "аеёиоуыэюя";

/// Whether `ch` is a lower-case Russian letter, `ё` included.
pub(crate) fn is_russian_lower(ch: char) -> bool {
    ('а'..='я').contains(&ch) || ch == 'ё'
}

/// Whether `ch` is a Russian vowel.
pub(crate) fn is_vowel(ch: char) -> bool {
    VOWELS.contains(ch)
}

/// Whether the character at byte `byte` of `text` is a user stress mark:
/// a `+` immediately before a Russian vowel. Any other `+` is dropped by
/// the stress stage and is not a mark.
pub(crate) fn is_stress_mark(text: &str, byte: usize) -> bool {
    text[byte..]
        .strip_prefix('+')
        .and_then(|rest| rest.chars().next())
        .is_some_and(is_vowel)
}

/// The number of characters of a word.
pub(crate) fn letter_count(word: &str) -> usize {
    word.chars().count()
}

/// The character of `word` at `letter`, if any.
pub(crate) fn letter_at(word: &str, letter: usize) -> Option<char> {
    word.chars().nth(letter)
}

/// Whether the whole word is made of lower-case Russian letters only.
pub(crate) fn is_russian_word(word: &str) -> bool {
    !word.is_empty() && word.chars().all(is_russian_lower)
}

/// A word without its `+` stress marks.
pub(crate) fn without_marks(stressed: &str) -> String {
    stressed.chars().filter(|ch| *ch != '+').collect()
}

/// Whether the word carries valid stress marks: every `+` is a stress mark
/// and Russian letters otherwise.
pub(crate) fn is_stressed_word(stressed: &str) -> bool {
    for (byte, ch) in stressed.char_indices() {
        if ch == '+' && !is_stress_mark(stressed, byte) {
            return false;
        }
    }
    is_russian_word(&without_marks(stressed))
}

/// Whether the text contains `ё`.
pub(crate) fn has_yo(text: &str) -> bool {
    text.contains('ё')
}

/// `ё` -> `е`: words are compared without the difference.
pub(crate) fn fold_yo(text: &str) -> String {
    text.chars()
        .map(|ch| if ch == 'ё' { 'е' } else { ch })
        .collect()
}

/// The upper-case form of a lower-case Russian letter.
pub(crate) fn to_upper(letter: char) -> Option<char> {
    if letter == 'ё' {
        return Some('Ё');
    }
    if ('а'..='я').contains(&letter) {
        let offset = letter as u32 - 'а' as u32;
        return char::from_u32('А' as u32 + offset);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_yo_replaces_every_yo() {
        assert_eq!(fold_yo("ёлка-ёж"), "елка-еж");
        assert_eq!(fold_yo("Ёлка"), "Ёлка");
        assert_eq!(fold_yo("ёёё"), "еее");
        assert_eq!(fold_yo(""), "");
    }

    #[test]
    fn russian_word_is_letters_only() {
        assert!(is_russian_word("замок"));
        assert!(is_russian_word("ёж"));
        assert!(!is_russian_word(""));
        assert!(!is_russian_word("замок-"));
        assert!(!is_russian_word("Замок"));
        assert!(!is_russian_word("abc"));
    }

    #[test]
    fn stress_marks_must_precede_vowels() {
        assert!(is_stressed_word("з+амок"));
        assert!(is_stressed_word("зам+ок"));
        assert!(is_stressed_word("+амок"));
        assert!(is_stressed_word("замок"));
        for vowel in "аеёиоуыэюя".chars() {
            assert!(is_stressed_word(&format!("м+{vowel}м")), "{vowel}");
        }
        assert!(!is_stressed_word("+замок"));
        assert!(!is_stressed_word("зам+к"));
        assert!(!is_stressed_word("замок+"));
        assert!(!is_stressed_word("м+й"));
        assert!(!is_stressed_word("з++амок"));
    }

    #[test]
    fn stress_mark_stands_before_a_vowel_only() {
        let plus = |text: &str| text.find('+').expect("plus");
        for vowel in "аеёиоуыэюя".chars() {
            let text = format!("м+{vowel}м");
            assert!(is_stress_mark(&text, plus(&text)), "{text}");
            let leading = format!("+{vowel}");
            assert!(is_stress_mark(&leading, 0), "{vowel}");
        }
        assert!(is_stress_mark("з+амок", plus("з+амок")));
        assert!(!is_stress_mark("м+к", plus("м+к")));
        assert!(!is_stress_mark("м+й", plus("м+й")));
        assert!(!is_stress_mark("м+ь", plus("м+ь")));
        assert!(!is_stress_mark("зам+к", plus("зам+к")));
        assert!(!is_stress_mark("замок+", plus("замок+")));
        assert!(!is_stress_mark("замок", 0));
    }

    #[test]
    fn letters_are_two_bytes_each() {
        assert_eq!(letter_count("замок"), 5);
        assert_eq!(letter_at("замок", 1), Some('а'));
        assert_eq!(letter_at("замок", 5), None);
        assert_eq!(without_marks("з+ам+ок"), "замок");
        assert_eq!(to_upper('я'), Some('Я'));
        assert_eq!(to_upper('ё'), Some('Ё'));
        assert_eq!(to_upper('-'), None);
    }
}
