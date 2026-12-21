//! The acoustic input of a sentence: the plain and the marked spellings.
//!
//! `plain` is the normalized lower-case text with punctuation: the input of
//! BERT. `marked` is the alphabet of the acoustic model: an upper-case vowel
//! for a stressed one and for every `ё`, `^` pauses at the marks (none at a
//! comma next to a no-pause phrase). Both spellings filter the stage through
//! the voice alphabet: an unsupported separator reads as a space, an
//! unsupported letter leaves the marked spelling only, and a `^` of the text
//! is dropped.

use std::collections::BTreeMap;

use crate::error::{Error, Result};

use super::letters::{fold_yo, is_russian_lower, to_upper};
use super::stress::{Join, StressItem, Stresser};
use super::{PreparedSentence, PreparedWord, TextRange};

const PAUSE: char = '^';
/// What the stage may write to the acoustic input at all, whatever else the
/// voice knows.
const CONTRACT_SYMBOLS: &str = "АЕЁИОУЫЭЮЯ .,;:?!-()\"^";

fn is_contract_symbol(symbol: char) -> bool {
    is_russian_lower(symbol) || CONTRACT_SYMBOLS.contains(symbol)
}

/// Whether the encoder may write `symbol` to the acoustic input: the acoustic
/// contract accepts it and the voice alphabet knows it.
///
/// The `^` pause is such a symbol — the stage writes its own, see
/// [`accepts_text`] for the caller's text.
pub(crate) fn accepts(alphabet: &str, symbol: char) -> bool {
    is_contract_symbol(symbol) && alphabet.contains(symbol)
}

/// Whether the stage keeps `symbol` of the caller's text.
///
/// Everything [`accepts`] keeps, minus a `^`: pauses are the stage's own, so a
/// `^` typed in the text is always dropped. The encoder and the readability
/// probe ask this question, so a character cannot be "readable" and dropped at
/// once.
pub(crate) fn accepts_text(alphabet: &str, symbol: char) -> bool {
    symbol != PAUSE && accepts(alphabet, symbol)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Word,
    Mark,
    Space,
    Pause,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    text: String,
    /// The item of a word token.
    item: usize,
}

fn is_mark(token: &Token, marks: &str) -> bool {
    token.kind == TokenKind::Mark
        && token.text.chars().count() == 1
        && marks.contains(token.text.chars().next().unwrap_or('\0'))
}

/// A separator outside the alphabet still separates the words: it reads as a
/// space.
struct Dropped(Vec<char>);

impl Dropped {
    fn push(&mut self, symbol: char) {
        self.0.push(symbol);
    }

    fn into_unique(self) -> Vec<char> {
        let mut unique = Vec::new();
        for symbol in self.0 {
            if !unique.contains(&symbol) {
                unique.push(symbol);
            }
        }
        unique
    }
}

/// A comma right before a no-pause phrase or right after it takes no pause;
/// each side is looked at on its own.
fn drop_pauses_at_phrases(tokens: &mut Vec<Token>, items: &[StressItem], phrases: &[Vec<String>]) {
    let is_comma_pause = |index: usize| {
        tokens[index].kind == TokenKind::Pause
            && index + 1 < tokens.len()
            && is_mark(&tokens[index + 1], ",")
    };
    let mut words = Vec::new();
    let mut has_comma_pause = false;
    for (index, token) in tokens.iter().enumerate() {
        if token.kind == TokenKind::Word {
            words.push(index);
        }
        has_comma_pause = has_comma_pause || is_comma_pause(index);
    }
    if !has_comma_pause {
        return;
    }
    let folded: Vec<String> = words
        .iter()
        .map(|index| fold_yo(&items[tokens[*index].item].text))
        .collect();
    let is_inside = |token: &Token| {
        token.kind == TokenKind::Word || token.kind == TokenKind::Space || is_mark(token, "-")
    };
    // The words of a phrase are whole words: no hyphen glues them to a part of
    // a hyphenated word.
    let is_glued = |first: usize, last: usize| {
        (first > 0 && is_mark(&tokens[first - 1], "-"))
            || (last + 1 < tokens.len() && is_mark(&tokens[last + 1], "-"))
    };
    let mut drop = vec![false; tokens.len()];
    for word in 0..words.len() {
        for phrase in phrases {
            if phrase.len() > words.len() - word
                || phrase.as_slice() != &folded[word..word + phrase.len()]
            {
                continue;
            }
            let first = words[word];
            let last = words[word + phrase.len() - 1];
            if !tokens[first..=last].iter().all(is_inside) || is_glued(first, last) {
                continue;
            }
            for step in [-1isize, 1] {
                let mut at = if step < 0 { first } else { last } as isize + step;
                while at >= 0
                    && (at as usize) < tokens.len()
                    && tokens[at as usize].kind != TokenKind::Word
                {
                    if tokens[at as usize].kind == TokenKind::Pause {
                        drop[at as usize] = is_comma_pause(at as usize);
                        break;
                    }
                    at += step;
                }
            }
            break;
        }
    }
    let mut kept = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.drain(..).enumerate() {
        if !drop[index] {
            kept.push(token);
        }
    }
    *tokens = kept;
}

/// `^` before `,`, `:`, `;`, before a dash between spaces and before a `)`
/// that words follow, after `.`, `?`, `!` inside the sentence.
fn add_pauses(tokens: &[Token]) -> Vec<Token> {
    let pause = Token {
        kind: TokenKind::Pause,
        text: PAUSE.to_string(),
        item: 0,
    };
    let add_pause = |result: &mut Vec<Token>| {
        if result.last().map(|token| token.kind) != Some(TokenKind::Pause) {
            result.push(pause.clone());
        }
    };
    let count = tokens.len();
    let mut last_word = 0;
    for (index, token) in tokens.iter().enumerate() {
        last_word = if token.kind == TokenKind::Word {
            index
        } else {
            last_word
        };
    }
    let mut result = Vec::with_capacity(count + 8);
    for (index, token) in tokens.iter().enumerate() {
        let dash = is_mark(token, "-")
            && index > 0
            && index + 1 < count
            && tokens[index - 1].kind == TokenKind::Space
            && tokens[index + 1].kind == TokenKind::Space;
        if is_mark(token, ",:;") || (is_mark(token, ")") && index < last_word) {
            add_pause(&mut result);
            result.push(token.clone());
        } else if dash {
            let space = result.pop();
            add_pause(&mut result);
            if let Some(space) = space {
                result.push(space);
            }
            result.push(token.clone());
        } else {
            result.push(token.clone());
            if is_mark(token, ".?!") && index + 1 < count && !is_mark(&tokens[index + 1], ".?!") {
                add_pause(&mut result);
            }
        }
    }
    result
}

impl Stresser {
    /// The sentence in both spellings.
    ///
    /// `plain` holds the words as they are written, without the stress marks
    /// (`ё` is not restored there); `marked` holds an upper-case vowel for a
    /// stressed one and for every `ё`, and `^` pauses at the marks. A word is
    /// a run of the parts joined by [`StressItem::join`]. The returned
    /// characters are the ones the alphabet dropped, once each.
    pub fn prepare(
        &self,
        items: &[StressItem],
        alphabet: &str,
    ) -> Result<(PreparedSentence, Vec<char>)> {
        if !alphabet.contains(' ') {
            return Err(Error::InvalidText(
                "the voice alphabet has no space".to_string(),
            ));
        }
        let is_known = |symbol: char| accepts(alphabet, symbol);
        let mut dropped = Dropped(Vec::new());
        let e_to_eh = self.e_to_eh();

        let mut spaced: Vec<Token> = Vec::with_capacity(items.len());
        let mut quote_open = false;
        for (index, item) in items.iter().enumerate() {
            if item.is_word {
                let text = acoustic_word(item, e_to_eh, &is_known, &mut dropped);
                spaced.push(Token {
                    kind: TokenKind::Word,
                    text,
                    item: index,
                });
                continue;
            }
            let space = item.text == " ";
            let symbol = item.text.chars().next().unwrap_or('\0');
            // A separator outside the alphabet still separates the words: it
            // reads as a space. So does a '^' of the text: the pauses are the
            // stage's own.
            if !space && (symbol == PAUSE || !is_known(symbol)) {
                dropped.push(symbol);
            } else if !space {
                let mark = Token {
                    kind: TokenKind::Mark,
                    text: item.text.clone(),
                    item: 0,
                };
                if is_mark(&mark, ".,:;?!)") || (is_mark(&mark, "\"") && quote_open) {
                    while spaced.last().map(|token| token.kind) == Some(TokenKind::Space) {
                        spaced.pop();
                    }
                }
                quote_open = quote_open != is_mark(&mark, "\"");
                spaced.push(mark);
                continue;
            }
            if spaced.last().map(|token| token.kind) != Some(TokenKind::Space) && !spaced.is_empty()
            {
                spaced.push(Token {
                    kind: TokenKind::Space,
                    text: " ".to_string(),
                    item: 0,
                });
            }
        }

        // No space after an opening bracket or quote, none at the edges.
        let mut tokens: Vec<Token> = Vec::with_capacity(spaced.len());
        quote_open = false;
        for token in spaced {
            if token.kind == TokenKind::Space
                && !tokens.is_empty()
                && (is_mark(tokens.last().unwrap(), "(")
                    || (is_mark(tokens.last().unwrap(), "\"") && quote_open))
            {
                continue;
            }
            quote_open = quote_open != is_mark(&token, "\"");
            tokens.push(token);
        }
        while tokens.last().map(|token| token.kind) == Some(TokenKind::Space) {
            tokens.pop();
        }

        let mut sentence = PreparedSentence::default();
        let mut plain_ranges = vec![TextRange::default(); items.len()];
        for token in &tokens {
            if token.kind == TokenKind::Word {
                let item = &items[token.item];
                plain_ranges[token.item] = TextRange::new(sentence.plain.len(), item.written.len());
                sentence.plain.push_str(&item.written);
            } else {
                sentence.plain.push_str(&token.text);
            }
        }

        if is_known(PAUSE) {
            tokens = add_pauses(&tokens);
            drop_pauses_at_phrases(&mut tokens, items, self.no_pause_phrases());
        }

        let mut marked_ranges = vec![TextRange::default(); items.len()];
        for token in &tokens {
            if token.kind == TokenKind::Word {
                marked_ranges[token.item] = TextRange::new(sentence.marked.len(), token.text.len());
            }
            sentence.marked.push_str(&token.text);
        }

        let mut previous_join = Join::None;
        for (index, item) in items.iter().enumerate() {
            if !item.is_word {
                continue;
            }
            if !sentence.words.is_empty()
                && (previous_join == Join::Next || item.join == Join::Previous)
            {
                let word = sentence.words.last_mut().unwrap();
                word.plain.size =
                    plain_ranges[index].begin + plain_ranges[index].size - word.plain.begin;
                word.marked.size =
                    marked_ranges[index].begin + marked_ranges[index].size - word.marked.begin;
                let end = item.source_range.end();
                if end >= word.source.begin {
                    word.source.size = end - word.source.begin;
                }
            } else {
                sentence.words.push(PreparedWord {
                    plain: plain_ranges[index],
                    marked: marked_ranges[index],
                    source: item.source_range,
                });
            }
            previous_join = item.join;
        }
        sentence
            .check()
            .map_err(|error| Error::InvalidText(format!("prepared sentence: {error}")))?;
        Ok((sentence, dropped.into_unique()))
    }

    /// [`Self::prepare`] of the text.
    pub fn prepare_text(
        &mut self,
        text: &str,
        alphabet: &str,
    ) -> Result<(PreparedSentence, Vec<char>)> {
        let items = self.stress(text)?;
        self.prepare(&items, alphabet)
    }
}

/// The letters of a word: an upper-case vowel after a `+` and for every `ё`;
/// `э` for `е` where the table says so.
fn acoustic_word(
    item: &StressItem,
    e_to_eh: &BTreeMap<String, String>,
    is_known: &dyn Fn(char) -> bool,
    dropped: &mut Dropped,
) -> String {
    let respelled = e_to_eh.get(&item.text);
    let mut word = String::with_capacity(item.stressed.len());
    let mut stress = false;
    let mut letter = 0;
    for mut symbol in item.stressed.chars() {
        if symbol == '+' {
            stress = true;
            continue;
        }
        if let Some(respelled) = respelled {
            if let Some(replaced) = respelled.chars().nth(letter) {
                symbol = replaced;
            }
        }
        letter += 1;
        // A '+' stands before a vowel only.
        let upper = stress || symbol == 'ё';
        stress = false;
        if upper && to_upper(symbol).is_some_and(is_known) {
            word.push(to_upper(symbol).unwrap_or(symbol));
        } else if is_known(symbol) {
            word.push(symbol);
            if upper {
                if let Some(upper) = to_upper(symbol) {
                    dropped.push(upper);
                }
            }
        } else {
            dropped.push(symbol);
        }
    }
    word
}

#[cfg(test)]
mod tests {

    use tempfile::TempDir;

    use super::*;
    use crate::text::stress::StressParams;
    use crate::text::stress_dict::test_support::encode;

    const ALPHABET: &str = "_ ~*.,;:?!-()\"абвгдеёжзийклмнопрстуфхцчшщъыьэюяАЯОЁУЮЫИЭЕ^";

    fn stresser(files: &[(&str, &[u8])]) -> (TempDir, Stresser) {
        let dir = tempfile::tempdir().unwrap();
        let dictionary = encode(&[("замок", &[1]), ("север", &[1])], 4);
        std::fs::write(dir.path().join("stress.dict"), dictionary).unwrap();
        for (name, data) in files {
            std::fs::write(dir.path().join(name), data).unwrap();
        }
        let stresser = Stresser::load(dir.path(), &StressParams::default()).unwrap();
        (dir, stresser)
    }

    fn slices(sentence: &PreparedSentence, text: &str, marked: &str) -> Vec<(String, String)> {
        sentence
            .words
            .iter()
            .map(|word| {
                (
                    text[word.plain.begin..word.plain.end()].to_string(),
                    marked[word.marked.begin..word.marked.end()].to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn plain_and_marked_spellings() {
        let (_dir, mut stresser) = stresser(&[]);
        let (sentence, dropped) = stresser
            .prepare_text("з+амок и ёлка, кот!", ALPHABET)
            .unwrap();
        assert_eq!(sentence.plain, "замок и ёлка, кот!");
        assert_eq!(sentence.marked, "зАмок И Ёлка^, кОт!");
        assert!(dropped.is_empty());
        assert!(sentence.check().is_ok());
        assert_eq!(
            slices(&sentence, &sentence.plain, &sentence.marked),
            vec![
                ("замок".to_string(), "зАмок".to_string()),
                ("и".to_string(), "И".to_string()),
                ("ёлка".to_string(), "Ёлка".to_string()),
                ("кот".to_string(), "кОт".to_string()),
            ]
        );
    }

    /// Every Russian vowel accepts an explicit user stress mark and reaches
    /// the marked spelling with only that vowel upper-cased.
    #[test]
    fn user_stress_marks_before_every_vowel_reach_the_marked_spelling() {
        let (_dir, mut stresser) = stresser(&[]);
        for vowel in "аеёиоуыэюя".chars() {
            let upper = vowel.to_uppercase().to_string();
            let input = format!("м+{vowel}м");
            let (sentence, dropped) = stresser.prepare_text(&input, ALPHABET).unwrap();
            assert_eq!(sentence.plain, format!("м{vowel}м"), "{input}");
            assert_eq!(sentence.marked, format!("м{upper}м"), "{input}");
            assert!(dropped.is_empty(), "{input}: {dropped:?}");
            assert!(sentence.check().is_ok(), "{input}");
        }
    }

    #[test]
    fn source_ranges_point_into_the_stress_input() {
        let (_dir, mut stresser) = stresser(&[]);
        let text = "з+амок и ёлка";
        let items = stresser.stress(text).unwrap();
        let (sentence, _) = stresser.prepare(&items, ALPHABET).unwrap();
        let sources: Vec<&str> = sentence
            .words
            .iter()
            .map(|word| &text[word.source.begin..word.source.end()])
            .collect();
        assert_eq!(sources, vec!["з+амок", "и", "ёлка"]);
        let plains: Vec<&str> = sentence
            .words
            .iter()
            .map(|word| &sentence.plain[word.plain.begin..word.plain.end()])
            .collect();
        assert_eq!(plains, vec!["замок", "и", "ёлка"]);
    }

    #[test]
    fn unsupported_letter_leaves_the_marked_spelling_only() {
        let alphabet = ALPHABET.replace('ц', "");
        let (_dir, mut stresser) =
            stresser(&[("stress_overrides.tsv", "цена\tцен+а\n".as_bytes())]);
        let (sentence, dropped) = stresser.prepare_text("цена кот", &alphabet).unwrap();
        assert_eq!(sentence.plain, "цена кот");
        assert_eq!(sentence.marked, "енА кОт");
        assert_eq!(dropped, vec!['ц']);
    }

    #[test]
    fn unsupported_separator_reads_as_a_space() {
        let (_dir, mut stresser) = stresser(&[]);
        let (sentence, dropped) = stresser.prepare_text("кот|кот", ALPHABET).unwrap();
        assert_eq!(sentence.plain, "кот кот");
        assert_eq!(sentence.marked, "кОт кОт");
        assert_eq!(dropped, vec!['|']);
    }

    #[test]
    fn pause_of_the_text_is_dropped() {
        let (_dir, mut stresser) = stresser(&[]);
        let (sentence, dropped) = stresser.prepare_text("кот ^ кот", ALPHABET).unwrap();
        assert_eq!(sentence.plain, "кот кот");
        assert_eq!(sentence.marked, "кОт кОт");
        assert_eq!(dropped, vec!['^']);
    }

    #[test]
    fn dropped_characters_are_returned_once_each() {
        let (_dir, mut stresser) = stresser(&[]);
        let alphabet = ALPHABET.replace('ц', "");
        let (_, dropped) = stresser.prepare_text("цена|цена ц", &alphabet).unwrap();
        assert_eq!(dropped, vec!['ц', '|']);
    }

    #[test]
    fn no_pause_phrase_drops_the_comma_pause() {
        let (_dir, mut stresser) = stresser(&[("no_pause_words.txt", "хорошо\n".as_bytes())]);
        let (sentence, _) = stresser
            .prepare_text("ну, хорошо, что, да", ALPHABET)
            .unwrap();
        assert_eq!(sentence.marked, "нУ, хорОшо, чтО^, дА");
    }

    #[test]
    fn comma_pauses_without_the_phrase() {
        let (_dir, mut stresser) = stresser(&[]);
        let (sentence, _) = stresser.prepare_text("ну, хорошо, что", ALPHABET).unwrap();
        assert_eq!(sentence.marked, "нУ^, хорОшо^, чтО");
    }

    #[test]
    fn hyphenated_compound_parts_keep_their_ranges() {
        let (_dir, mut stresser) = stresser(&[]);
        let text = "северо-западный";
        let items = stresser.stress(text).unwrap();
        let (sentence, _) = stresser.prepare(&items, ALPHABET).unwrap();
        assert_eq!(sentence.plain, "северо-западный");
        assert_eq!(sentence.marked, "сЕверо-запАдный");
        // The compound parts are stressed on their own, so they stay two
        // words.
        assert_eq!(sentence.words.len(), 2);
        let first = &sentence.words[0];
        assert_eq!(
            &sentence.plain[first.plain.begin..first.plain.end()],
            "северо"
        );
        assert_eq!(
            &sentence.marked[first.marked.begin..first.marked.end()],
            "сЕверо"
        );
        assert_eq!(&text[first.source.begin..first.source.end()], "северо");
        let second = &sentence.words[1];
        assert_eq!(
            &sentence.plain[second.plain.begin..second.plain.end()],
            "западный"
        );
        assert_eq!(
            &sentence.marked[second.marked.begin..second.marked.end()],
            "запАдный"
        );
        assert_eq!(&text[second.source.begin..second.source.end()], "западный");
    }

    #[test]
    fn e_to_eh_respells_the_acoustic_input() {
        let (_dir, mut stresser) = stresser(&[("e_to_eh.tsv", "тест\tтэст\n".as_bytes())]);
        let (sentence, _) = stresser.prepare_text("тест", ALPHABET).unwrap();
        assert_eq!(sentence.plain, "тест");
        assert_eq!(sentence.marked, "тЭст");
    }

    #[test]
    fn marks_are_glued_and_pauses_follow_the_marks() {
        let (_dir, mut stresser) = stresser(&[]);
        let (sentence, _) = stresser
            .prepare_text("\"кот\" (кот) - кот", ALPHABET)
            .unwrap();
        assert_eq!(sentence.plain, "\"кот\" (кот) - кот");
        assert_eq!(sentence.marked, "\"кОт\" (кОт^)^ - кОт");
    }

    #[test]
    fn alphabet_without_space_is_rejected() {
        let (_dir, mut stresser) = stresser(&[]);
        let error = stresser.prepare_text("кот", "абв").unwrap_err();
        assert!(matches!(error, Error::InvalidText(_)));
    }

    #[test]
    fn plain_keeps_yo_as_written() {
        let yo = encode(&[("елка", &[0])], 4);
        let (_dir, mut stresser) = stresser(&[("yo.dict", &yo)]);
        let (sentence, _) = stresser.prepare_text("елка", ALPHABET).unwrap();
        assert_eq!(sentence.plain, "елка");
        assert_eq!(sentence.marked, "Ёлка");
    }

    #[test]
    fn clitic_parts_join_one_word() {
        let (_dir, mut stresser) = stresser(&[]);
        let text = "кто-то";
        let (sentence, _) = stresser.prepare_text(text, ALPHABET).unwrap();
        assert_eq!(sentence.plain, "кто-то");
        assert_eq!(sentence.marked, "кто-тО");
        assert_eq!(sentence.words.len(), 1);
        let word = &sentence.words[0];
        assert_eq!(
            &sentence.plain[word.plain.begin..word.plain.end()],
            "кто-то"
        );
        assert_eq!(
            &sentence.marked[word.marked.begin..word.marked.end()],
            "кто-тО"
        );
        assert_eq!(&text[word.source.begin..word.source.end()], "кто-то");
    }
}
