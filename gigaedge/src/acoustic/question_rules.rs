//! Question intonation rules from `question_rules.json`.
//!
//! The lists name words and phrases; `Find` returns the byte ranges of the
//! plain text that get the question labels. Ported from `question_rules.cpp`.

use crate::error::{Error, Result};
use crate::text::{PreparedSentence, TextRange};

/// The five word lists of the rules file.
#[derive(Debug, Default)]
pub struct QuestionRules {
    words: Vec<String>,
    sentence_starts: Vec<String>,
    before_particles: Vec<String>,
    before_question_mark: Vec<String>,
    contrast_conjunctions: Vec<String>,
}

impl QuestionRules {
    /// Parse and validate the JSON file.
    pub fn parse(json: &str, name: &str) -> Result<Self> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| Error::BundleCorrupt(format!("{name}: {e}")))?;
        let object = value
            .as_object()
            .ok_or_else(|| Error::BundleCorrupt(format!("{name}: must be a JSON object")))?;
        let mut rules = Self::default();
        for (key, value) in object {
            let list = match key.as_str() {
                "words" => &mut rules.words,
                "sentence_starts" => &mut rules.sentence_starts,
                "before_particles" => &mut rules.before_particles,
                "before_question_mark" => &mut rules.before_question_mark,
                "contrast_conjunctions" => &mut rules.contrast_conjunctions,
                _ => {
                    return Err(Error::BundleCorrupt(format!(
                        "{name}: unknown list {key:?}"
                    )));
                }
            };
            let items = value
                .as_array()
                .ok_or_else(|| Error::BundleCorrupt(format!("{name}: {key:?} must be an array")))?;
            for item in items {
                let text = item
                    .as_str()
                    .filter(|text| !text.is_empty())
                    .ok_or_else(|| {
                        Error::BundleCorrupt(format!("{name}: {key:?} must hold non-empty strings"))
                    })?;
                let text = fold_yo(text);
                if !list.iter().any(|known| known == &text) {
                    list.push(text);
                }
            }
        }
        Ok(rules)
    }

    /// The byte ranges of `sentence.plain` that get the question labels.
    pub fn find(&self, sentence: &PreparedSentence) -> Vec<TextRange> {
        let text = fold_yo(&sentence.plain);
        if !text.contains('?') {
            return Vec::new();
        }
        // Words joined by a bare '-' are one word: "кто-то" is not "кто".
        let mut words: Vec<TextRange> = Vec::new();
        for word in &sentence.words {
            let range = word.plain;
            let joined = words.last().is_some_and(|last| {
                last.begin + last.size + 1 == range.begin
                    && text.as_bytes().get(range.begin - 1) == Some(&b'-')
            });
            if joined {
                let last = words.last_mut().expect("checked above");
                last.size = range.end() - last.begin;
            } else {
                words.push(range);
            }
        }
        if words.is_empty() {
            return Vec::new();
        }
        let end_of = |i: usize| words[i].begin + words[i].size;
        let word_at = |i: usize| &text[words[i].begin..end_of(i)];
        let before_question_mark =
            |i: usize| end_of(i) < text.len() && text.as_bytes()[end_of(i)] == b'?';
        let space_after = |i: usize| {
            i + 1 < words.len()
                && end_of(i) + 1 == words[i + 1].begin
                && text.as_bytes()[end_of(i)] == b' '
        };

        let mut spans: Vec<TextRange> = Vec::new();
        let mut keep_default = true;
        let mut add = |begin: usize, end: usize, in_any_clause: bool| {
            spans.push(TextRange::new(begin, end - begin));
            keep_default = keep_default && !in_any_clause && text[end..].find(',').is_some();
        };

        for start in &self.sentence_starts {
            if text.starts_with(start.as_str()) {
                add(0, start.len(), false);
            }
        }
        for i in 0..words.len() {
            for phrase in &self.words {
                let begin = words[i].begin;
                let phrase_end = begin + phrase.len();
                if phrase_end > text.len() || !text[begin..].starts_with(phrase.as_str()) {
                    continue;
                }
                for last in i..words.len() {
                    if end_of(last) > phrase_end {
                        break;
                    }
                    if end_of(last) == phrase_end {
                        add(begin, phrase_end, false);
                        break;
                    }
                }
            }
            if i > 0 && self.before_particles.iter().any(|w| w == word_at(i)) {
                add(words[i - 1].begin, end_of(i - 1), true);
            }
            if before_question_mark(i) && self.before_question_mark.iter().any(|w| w == word_at(i))
            {
                add(words[i].begin, end_of(i), true);
            }
            if self.contrast_conjunctions.iter().any(|w| w == word_at(i)) && space_after(i) {
                let begin = words[i].begin;
                let comma_or_space_before = begin > 0
                    && (text.as_bytes()[begin - 1] == b' ' || text.as_bytes()[begin - 1] == b',');
                if comma_or_space_before && before_question_mark(i + 1) {
                    add(begin, end_of(i + 1), true);
                }
                let one_letter = words[i + 1].size > 0
                    && words[i + 1].size
                        == text[words[i + 1].begin..]
                            .chars()
                            .next()
                            .map_or(0, char::len_utf8);
                if one_letter
                    && i + 2 < words.len()
                    && space_after(i + 1)
                    && before_question_mark(i + 2)
                {
                    add(begin, end_of(i + 2), true);
                }
            }
        }
        if keep_default {
            if let Some(space) = text.rfind(' ') {
                spans.push(TextRange::new(space, text.len() - space));
            }
        }
        spans
    }
}

/// `ё` -> `е`; both take two bytes, so offsets stay valid.
fn fold_yo(text: &str) -> String {
    text.replace('ё', "е")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::PreparedWord;

    fn sentence(plain: &str, words: &[&str]) -> PreparedSentence {
        let mut prepared = PreparedSentence {
            plain: plain.to_string(),
            marked: plain.to_string(),
            words: Vec::new(),
        };
        let mut cursor = 0;
        for word in words {
            let begin = plain[cursor..]
                .find(word)
                .unwrap_or_else(|| panic!("no {word:?} after {cursor}"))
                + cursor;
            prepared.words.push(PreparedWord {
                plain: TextRange::new(begin, word.len()),
                marked: TextRange::new(begin, word.len()),
                source: TextRange::new(begin, word.len()),
            });
            cursor = begin + word.len();
        }
        prepared
    }

    #[test]
    fn parses_lists_and_rejects_unknown_keys() {
        let json = r#"{"words": ["что именно"], "sentence_starts": ["включить"]}"#;
        let rules = QuestionRules::parse(json, "rules").unwrap();
        assert_eq!(rules.words, ["что именно"]);
        assert!(QuestionRules::parse(r#"{"nope": []}"#, "rules").is_err());
    }

    #[test]
    fn last_word_gets_question_intensity() {
        let rules = QuestionRules::parse(r#"{"words": []}"#, "rules").unwrap();
        let text = "как дела?";
        let prepared = sentence(text, &["как", "дела?"]);
        let space = text.rfind(' ').unwrap();
        assert_eq!(
            rules.find(&prepared),
            [TextRange::new(space, text.len() - space)]
        );
    }

    #[test]
    fn a_particle_marks_the_previous_word() {
        let rules = QuestionRules::parse(r#"{"before_particles": ["ли"]}"#, "rules").unwrap();
        let text = "пойдёшь ли ты?";
        let prepared = sentence(text, &["пойдёшь", "ли", "ты?"]);
        assert_eq!(
            rules.find(&prepared).first().copied(),
            Some(TextRange::new(0, "пойдёшь".len()))
        );
    }

    #[test]
    fn folded_yo_matches_both_spellings() {
        let rules = QuestionRules::parse(r#"{"before_question_mark": ["ещё"]}"#, "rules").unwrap();
        let text = "еще?";
        let prepared = sentence(text, &["еще"]);
        assert_eq!(rules.find(&prepared), [TextRange::new(0, "еще".len())]);
    }

    #[test]
    fn no_question_mark_gives_no_spans() {
        let rules = QuestionRules::parse(r#"{"words": ["что"]}"#, "rules").unwrap();
        let prepared = sentence("что это.", &["что", "это."]);
        assert!(rules.find(&prepared).is_empty());
    }
}
