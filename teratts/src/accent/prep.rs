//! Text preparation and notation helpers for the neural accentuation pipeline.
//!
//! A port of the helpers of `stressonnx/backends/ruaccent.py`
//! (`_ruaccent_norm`, `_whole_words`, `_delete_spaces_before_punc`,
//! `_fix_capital`, `_match_case`, `_ruaccent_split_by_words`,
//! `_ruaccent_split_by_sentences`) plus the notation helpers from
//! `stressonnx/notation.py` that the pipeline needs (`_plus_to_diacritic`,
//! `to_plus_notation`, `render_marks`, `composed`, `in_form_of`).
//!
//! Offsets are Unicode scalar indices into the string they refer to, as in the
//! Python original; regex matches are converted to those indices by
//! [`char_spans`].

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

/// Combining acute accent: a stress mark placed after the stressed vowel.
pub(crate) const STRESS_TOKEN: char = '\u{301}';

/// Russian vowels as the accent step sees them (`_RU_VOWELS` in Python).
pub(crate) const RU_VOWELS: &str = "аоуыэиеяёю";

/// Russian vowel inventory of the usage heuristic (`_count_vowels` in Python).
pub(crate) const COUNTED_VOWELS: &str = "аеёиоуыэюяАЕЁИОУЫЭЮЯ";

/// Russian hyphenated enclitic particles that never carry word stress
/// (`_UNSTRESSED_HYPHEN_CLITICS` in `stressonnx/_common.py`).
pub(crate) const UNSTRESSED_HYPHEN_CLITICS: [&str; 5] = ["то", "нибудь", "либо", "таки", "ка"];

/// Hyphenated adverbs whose first part is stressed (`_PO_ADVERBS` in Python).
pub(crate) const PO_ADVERBS: [(&str, &str); 2] = [("моему", "м+оему"), ("твоему", "тв+оему")];

/// Characters the models never see (`_RE_RUACCENT_NORM` allow-list).
static SPLIT_RE: LazyLock<Regex> = LazyLock::new(|| {
    // `_RU_SPLIT_RE`: a word token or a run of punctuation.  The combining
    // acute is part of a word: it attaches to the preceding vowel.
    Regex::new(r"[\w\u{301}]+|[^\w\s\u{301}]+").expect("accent split regex")
});

/// `\w+` of the Python helpers (`_whole_words` scans words this way).
static WORD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w+").expect("accent word regex"));

/// Base letters a U+0301 may follow when it marks stress rather than spelling
/// part of the letter (`_STRESS_BASES` in `stressonnx/notation.py`).
///
/// The set is the first NFD character of every vowel of every supported script
/// plus the syllabic `r`.  Python computes it from `SCRIPT_VOWELS`; the union
/// below is that table verbatim.
static STRESS_BASES: LazyLock<HashSet<char>> = LazyLock::new(|| {
    const SCRIPT_VOWELS: &str = concat!(
        "аеёиоуыэюя",
        "іїє",
        "әөүұ",
        "ӑӗӳ",
        "ӥӧ",
        "ў",
        "ъ",
        "ӣӯ",
        "ӱ",
        "aeiouy",
        "áéíóúàèìòùâêîôû",
        "äëïöü",
        "åæøœãõ",
        "āēīōū",
        "əı",
        "աեէըիուօ",
        "აეიოუ",
    );
    let mut bases: HashSet<char> = SCRIPT_VOWELS
        .chars()
        .filter_map(|v| v.to_string().nfd().next())
        .collect();
    bases.insert('r');
    bases.insert('р');
    bases
});

/// `_PUNC_CHARS`: punctuation stripped of a preceding space by the omograph
/// context builder.
const PUNC_CHARS: &str = "!\"#%&'()*,./:;<=>?@[\\]^_`{|}-";

/// True for a character that is whitespace for Python's `str.isspace`/`\s`.
///
/// Rust's `char::is_whitespace` follows the Unicode `White_Space` property,
/// which omits the four information separators Python counts as space.
fn is_python_space(c: char) -> bool {
    c.is_whitespace() || matches!(c as u32, 0x1c..=0x1f)
}

/// True for a character the models may see (`_RE_RUACCENT_NORM`).
pub(crate) fn is_allowed(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || is_python_space(c)
        || ('а'..='я').contains(&c)
        || ('А'..='Я').contains(&c)
        || matches!(
            c,
            'ё' | 'Ё'
                | '—'
                | '.'
                | ','
                | '!'
                | '?'
                | ':'
                | ';'
                | '"'
                | '“'
                | '”'
                | '‘'
                | '’'
                | '('
                | ')'
                | '{'
                | '}'
                | '['
                | ']'
                | '«'
                | '»'
                | '„'
                | '-'
        )
}

/// Drop every character outside the allow-list.
pub(crate) fn ruaccent_norm(text: &str) -> String {
    text.chars().filter(|&c| is_allowed(c)).collect()
}

/// Whitespace Python's `split` sees but the tokenizers delete: the models
/// read a space there, so word lists and model labels stay aligned.
pub(crate) fn translate_deleted_whitespace(c: char) -> char {
    match c {
        '\u{0b}' | '\u{0c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{1f}' | '\u{85}' => ' ',
        other => other,
    }
}

/// `unicodedata.combining(ch) != 0`, i.e. the canonical combining class.
pub(crate) fn is_combining(c: char) -> bool {
    canonical_combining_class(c) != 0
}

/// `unicodedata.category(ch) == "Cf"` restricted to the format characters a
/// text can carry; used by [`whole_words`] to look past a format character
/// sitting inside a word.
fn is_format(c: char) -> bool {
    matches!(
        c as u32,
        0x00ad
            | 0x061c
            | 0x06dd
            | 0x070f
            | 0x08e2
            | 0x180e
            | 0xfeff
            | 0x110bd
            | 0x110cd
            | 0x0600..=0x0605
            | 0x0890..=0x0891
            | 0x200b..=0x200f
            | 0x202a..=0x202e
            | 0x2060..=0x2064
            | 0x2066..=0x206f
            | 0xfff9..=0xfffb
            | 0x13430..=0x1343f
            | 0x1bca0..=0x1bca3
            | 0x1d173..=0x1d17a
            | 0xe0001
            | 0xe0020..=0xe007f
    )
}

/// True when a U+0301 after `ch` marks stress rather than spelling the letter.
pub(crate) fn is_stress_base(ch: char) -> bool {
    // `unicodedata.normalize("NFD", ch.lower())[:1]`
    let lowered = ch.to_lowercase().next().unwrap_or(ch);
    lowered
        .to_string()
        .nfd()
        .next()
        .is_some_and(|base| STRESS_BASES.contains(&base))
}

/// *text* in NFC, composed one base character with its following combining
/// marks at a time (`composed` in `stressonnx/notation.py`; the origin map the
/// Python function also returns is not needed here).
pub(crate) fn composed(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    while start < chars.len() {
        let mut end = start + 1;
        while end < chars.len() && is_combining(chars[end]) {
            end += 1;
        }
        out.extend(chars[start..end].iter().collect::<String>().nfc());
        start = end;
    }
    out
}

/// *result* in NFD when *original* is decomposed, else unchanged (`in_form_of`).
pub(crate) fn in_form_of(original: &str, result: &str) -> String {
    if unicode_normalization::is_nfc(original) {
        result.to_string()
    } else if unicode_normalization::is_nfd(original) {
        result.nfd().collect()
    } else {
        result.to_string()
    }
}

/// Char indices of the matches of `re` in `text`.
pub(crate) fn char_spans(re: &Regex, text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut byte = 0;
    let mut chars = 0;
    for m in re.find_iter(text) {
        chars += text[byte..m.start()].chars().count();
        let start = chars;
        let len = m.as_str().chars().count();
        spans.push((start, start + len));
        chars += len;
        byte = m.end();
    }
    spans
}

/// Char spans of the pipeline's word and punctuation tokens (`_RU_SPLIT_RE`).
pub(crate) fn word_spans(text: &str) -> Vec<(usize, usize)> {
    char_spans(&SPLIT_RE, text)
}

/// Offsets in `norm` that lie in a word the models saw as `base` spells it
/// (`_whole_words`).
///
/// *norm* is *base* without the characters outside the allow-list and
/// `kept[i]` is the offset in *base* of `norm[i]`.  A word loses this status
/// when a letter, digit or combining mark was dropped from it or at its edge
/// (`Київ` reaches the models as `Кив`), or when a dropped visible character or
/// a ZERO WIDTH SPACE joined two words into one.  Other dropped format
/// characters (soft hyphen, ZWJ, ZWNJ, WORD JOINER) sit inside the word they
/// were in, so the edge check looks past them.
pub(crate) fn whole_words(base: &[char], kept: &[usize], norm: &str) -> HashSet<usize> {
    let mut is_kept = vec![false; base.len()];
    for &i in kept {
        is_kept[i] = true;
    }
    let dropped: Vec<usize> = (0..base.len()).filter(|&i| !is_kept[i]).collect();
    let dropped_set: HashSet<usize> = dropped.iter().copied().collect();
    // UAX #29 rule WB4 ignores format characters inside a word; of the Cf
    // characters only U+200B is a word boundary.
    let in_word = |i: usize| is_format(base[i]) && base[i] != '\u{200b}';

    let mut whole = HashSet::new();
    for (start, end) in char_spans(&WORD_RE, norm) {
        let mut first = kept[start];
        let mut last = kept[end - 1];
        while first > 0 && dropped_set.contains(&(first - 1)) && in_word(first - 1) {
            first -= 1;
        }
        while last + 1 < base.len() && dropped_set.contains(&(last + 1)) && in_word(last + 1) {
            last += 1;
        }
        if dropped
            .iter()
            .any(|&i| i >= first && i < last && !in_word(i))
        {
            continue;
        }
        let edge_joined = [first.checked_sub(1), Some(last + 1)]
            .into_iter()
            .flatten()
            .filter(|&i| i < base.len())
            .any(|i| base[i].is_alphanumeric() || is_combining(base[i]));
        if edge_joined {
            continue;
        }
        whole.extend(start..end);
    }
    whole
}

/// Remove the spaces before punctuation and turn `~` back into `-`
/// (`_delete_spaces_before_punc`).
pub(crate) fn delete_spaces_before_punc(text: &str) -> String {
    let mut out = text.to_string();
    for ch in PUNC_CHARS.chars() {
        if ch == '-' {
            out = out
                .replace(&format!(" {ch}"), &ch.to_string())
                .replace(&format!("{ch} "), &ch.to_string());
        }
        out = out.replace(&format!(" {ch}"), &ch.to_string());
    }
    out.replace('~', "-")
}

/// Apply the upper/lower case of *source* to *target* (`_fix_capital`).
pub(crate) fn fix_capital(source: &str, target: &str) -> String {
    if source.chars().count() != target.chars().count() {
        return target.to_string();
    }
    source
        .chars()
        .zip(target.chars())
        .map(|(s, t)| {
            if s.is_uppercase() {
                t.to_uppercase().collect::<String>()
            } else {
                t.to_lowercase().collect::<String>()
            }
        })
        .collect()
}

/// *stressed*, a lowercase marked form of *source*, in the case of *source*
/// (`_match_case`).
pub(crate) fn match_case(source: &str, stressed: &str) -> String {
    let mut letters = source.chars();
    let mut out = String::with_capacity(stressed.len());
    for ch in stressed.chars() {
        if ch == STRESS_TOKEN {
            out.push(ch);
            continue;
        }
        let upper = letters.next().is_some_and(char::is_uppercase);
        if upper {
            out.extend(ch.to_uppercase());
        } else {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

/// Slice by Unicode scalar indices, clamping out-of-range requests.
fn slice_chars(chars: &[char], start: usize, end: usize) -> String {
    let start = start.min(chars.len());
    let end = end.min(chars.len()).max(start);
    chars[start..end].iter().collect()
}

/// Split *text* into words and the text between them (`_ruaccent_split_by_words`).
///
/// Returns `(words, remaining)` where `remaining` has `words.len() + 1`
/// elements: the text before the first word, between consecutive words, and
/// after the last word.  The original string can be reconstructed as
/// `remaining[0] + words[0] + remaining[1] + … + words[n-1] + remaining[n]`.
/// Punctuation tokens are part of `words`; spaces fall into `remaining`.
pub(crate) fn split_by_words(text: &str) -> (Vec<String>, Vec<String>) {
    let text = text.replace(" - ", " ~ ");
    let chars: Vec<char> = text.chars().collect();
    let lowered = text.to_lowercase();
    let spans = char_spans(&SPLIT_RE, &lowered);
    if spans.is_empty() {
        return (Vec::new(), vec![String::new(), String::new()]);
    }

    let words: Vec<String> = spans
        .iter()
        .map(|&(start, end)| slice_chars(&chars, start, end))
        .collect();
    let mut remaining = Vec::with_capacity(words.len() + 1);
    remaining.push(slice_chars(&chars, 0, spans[0].0));
    for pair in spans.windows(2) {
        remaining.push(slice_chars(&chars, pair[0].1, pair[1].0));
    }
    remaining.push(slice_chars(&chars, spans[spans.len() - 1].1, chars.len()));
    (words, remaining)
}

/// Split *text* into sentences (`_ruaccent_split_by_sentences`).
///
/// The Python original uses `razdel.sentenize` when that optional package is
/// installed and falls back to the whole text as one sentence otherwise
/// (`except ImportError: return [text]`).  `razdel` is a trained Russian
/// segmenter with an abbreviation dictionary and is not a dependency of this
/// crate, so the port keeps the documented fallback: the whole text is one
/// sentence.  The pipeline is correct either way — sentence offsets are
/// re-based in [`crate::accent::NeuralAccentizer::accentize`] — but a long
/// paragraph gives the models a wider context window than Python would.
pub(crate) fn split_by_sentences(text: &str) -> Vec<String> {
    vec![text.to_string()]
}

/// Convert a word from `+`-before-vowel to combining-acute notation
/// (`_plus_to_diacritic`).
pub(crate) fn plus_to_diacritic(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let mut out = String::with_capacity(word.len() + 1);
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '+' && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            out.push(STRESS_TOKEN);
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Split precomposed acute-accented vowels (and `ŕ`) into base + U+0301
/// (`_decompose_acute`).
fn decompose_acute(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let decomp: Vec<char> = ch.to_string().nfd().collect();
        if decomp.len() > 1
            && decomp.last() == Some(&STRESS_TOKEN)
            && decomp.first().is_some_and(|&base| is_stress_base(base))
        {
            out.extend(decomp);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Convert combining-acute notation to `+`-before-vowel (`to_plus_notation`).
pub(crate) fn to_plus_notation(text: &str) -> String {
    let text = decompose_acute(text);
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    while start < chars.len() {
        let mut end = start + 1;
        while end < chars.len() && is_combining(chars[end]) {
            end += 1;
        }
        let letter = &chars[start..end];
        // A letter is its base character plus the combining marks after it;
        // the `+` lands before the base and not before another mark.
        if letter[1..].contains(&STRESS_TOKEN) && is_stress_base(letter[0]) {
            out.push('+');
            out.push(letter[0]);
            out.extend(letter[1..].iter().filter(|&&c| c != STRESS_TOKEN));
        } else {
            out.extend(letter);
        }
        start = end;
    }
    out
}

/// Render stress marks (and е→ё substitutions) onto *base* by offset
/// (`render_marks`).
///
/// Offsets index *base*; the combining acute is inserted after each marked
/// character and the combining marks that follow it, back to front so earlier
/// offsets stay valid.
pub(crate) fn render_marks(base: &[char], marks: &[usize], yo: &[usize]) -> String {
    let mut chars = base.to_vec();
    for &offset in yo {
        if let Some(ch) = chars.get_mut(offset) {
            if *ch == 'е' {
                *ch = 'ё';
            } else if *ch == 'Е' {
                *ch = 'Ё';
            }
        }
    }
    let mut sorted = marks.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    for offset in sorted {
        if offset < chars.len() {
            let mut end = offset + 1;
            while end < chars.len() && is_combining(chars[end]) {
                end += 1;
            }
            chars.insert(end, STRESS_TOKEN);
        }
    }
    chars.into_iter().collect()
}

/// Return the `+`-marked form of a po-adverb part (`_PO_ADVERBS`).
pub(crate) fn po_adverb(word: &str) -> Option<&'static str> {
    PO_ADVERBS
        .iter()
        .find(|(key, _)| *key == word)
        .map(|(_, value)| *value)
}

/// True when *word* is an unstressed hyphenated clitic.
pub(crate) fn is_unstressed_clitic(word: &str) -> bool {
    UNSTRESSED_HYPHEN_CLITICS.contains(&word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_by_words_round_trips_and_keeps_punctuation() {
        let text = "Привет, мир — это тест.";
        let (words, remaining) = split_by_words(text);
        assert_eq!(words, ["Привет", ",", "мир", "—", "это", "тест", "."]);
        assert_eq!(remaining.len(), words.len() + 1);
        let rebuilt: String = remaining
            .iter()
            .zip(words.iter())
            .map(|(gap, word)| format!("{gap}{word}"))
            .collect::<String>()
            + remaining.last().expect("trailing gap");
        assert_eq!(rebuilt, text);
    }

    #[test]
    fn split_by_words_protects_hyphenated_dash() {
        // " - " becomes "~" so the dashes are not split from the spaces, and
        // `delete_spaces_before_punc` restores it later.
        let (words, remaining) = split_by_words("дом - сад");
        assert_eq!(words, ["дом", "~", "сад"]);
        assert_eq!(remaining, ["", " ", " ", ""]);
    }

    #[test]
    fn fix_capital_follows_source_case() {
        assert_eq!(fix_capital("Ёлка", "ёлка"), "Ёлка");
        // The helper maps case letter by letter: it does not know about ё.
        assert_eq!(fix_capital("Ёлка", "елка"), "Елка");
        assert_eq!(fix_capital("ВСЕ", "все"), "ВСЕ");
        assert_eq!(fix_capital("аб", "абв"), "абв");
    }

    #[test]
    fn match_case_maps_stress_marks_through_case() {
        assert_eq!(match_case("Замок", "за́мок"), "За́мок");
        assert_eq!(match_case("МУКА", "мука́"), "МУКА́");
        // The mark is opaque: every other character consumes one source letter.
        assert_eq!(match_case("а", "а́"), "а́");
    }

    #[test]
    fn delete_spaces_before_punc_removes_spaces_and_restores_dashes() {
        assert_eq!(delete_spaces_before_punc("дом , сад ."), "дом, сад.");
        assert_eq!(delete_spaces_before_punc("дом - сад"), "дом-сад");
        // `~` is only turned back into a dash at the end, after the space
        // stripping, so a protected " - " keeps its spaces.
        assert_eq!(delete_spaces_before_punc("а ~ б"), "а - б");
    }

    #[test]
    fn notation_helpers_agree() {
        assert_eq!(plus_to_diacritic("з+амок"), "за́мок");
        assert_eq!(to_plus_notation("за́мок"), "з+амок");
        // A stressed letter that is already composed decomposes first.
        assert_eq!(to_plus_notation("dünyá"), "düny+a");
    }

    #[test]
    fn whole_words_drops_a_word_with_a_dropped_letter() {
        let base: Vec<char> = "Київ".chars().collect();
        let kept = vec![0, 1, 3];
        assert!(whole_words(&base, &kept, "Кив").is_empty());

        let base: Vec<char> = "дом".chars().collect();
        let kept = vec![0, 1, 2];
        assert_eq!(whole_words(&base, &kept, "дом"), HashSet::from([0, 1, 2]));
    }

    #[test]
    fn ruaccent_norm_keeps_the_allow_list_only() {
        assert_eq!(ruaccent_norm("Привет_мир! #1"), "Приветмир! 1");
        assert_eq!(ruaccent_norm("«дом» — тест"), "«дом» — тест");
    }

    #[test]
    fn stress_bases_cover_vowels_and_syllabic_r() {
        for vowel in "аеёиоуыэюя".chars() {
            assert!(is_stress_base(vowel), "{vowel}");
        }
        assert!(is_stress_base('Й'));
        assert!(is_stress_base('р'));
        assert!(!is_stress_base('б'));
        assert!(!is_stress_base('.'));
    }

    #[test]
    fn split_by_sentences_is_the_documented_fallback() {
        assert_eq!(split_by_sentences("Раз. Два."), ["Раз. Два."]);
    }
}
