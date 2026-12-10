//! The text the acoustic stage sees: lower case, no typographic dashes or
//! quotes, a period instead of an ellipsis, every byte mapped back to the input.
//!
//! Paragraph breaks stay as newlines so the engine can chunk by paragraph.
//! RuVox normalizes the text before the engine (numbers, units, Latin words,
//! links), so this stage only folds case and the marks the voice alphabet does
//! not know.

use crate::text::TextRange;

/// Formatted text and the input byte of every formatted byte.
#[derive(Debug, Clone, Default)]
pub struct FormattedText {
    text: String,
    /// For every byte of `text`, the byte of the input it came from; one more
    /// entry maps the end.
    source: Vec<usize>,
}

impl FormattedText {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// The input range of a formatted range.
    pub fn source_range(&self, range: TextRange) -> TextRange {
        let begin = self.source[range.begin.min(self.text.len())];
        let end = self.source[range.end().min(self.text.len())];
        TextRange::new(begin, end.saturating_sub(begin))
    }

    /// The input byte of a formatted byte.
    pub fn source_of(&self, byte: usize) -> usize {
        self.source[byte.min(self.text.len())]
    }
}

/// Fold the input for the acoustic stage.
pub fn format(input: &str) -> FormattedText {
    let mut text = String::with_capacity(input.len());
    let mut source = Vec::with_capacity(input.len() + 1);
    for (index, ch) in input.char_indices() {
        // Treat a Windows line break as one newline, not as a blank line.
        if ch == '\r' && input[index + 1..].starts_with('\n') {
            continue;
        }
        let end = index + ch.len_utf8();
        // A newline from a collapsed CRLF maps to the CR, so a word range
        // ending at the line break stops before the skipped byte.
        let source_index = if ch == '\n' && index > 0 && input.as_bytes()[index - 1] == b'\r' {
            index - 1
        } else {
            index
        };
        let replacement = match ch {
            '\u{2014}' | '\u{2013}' => Some('-'),
            '\u{00a0}' | '\t' => Some(' '),
            '\r' | '\n' => Some('\n'),
            '\u{2026}' => Some('.'),
            '«' | '»' | '“' | '”' | '„' => Some('"'),
            _ => None,
        };
        match replacement {
            Some(ch) => push_char(&mut text, &mut source, ch, source_index, end),
            None => {
                for lower in ch.to_lowercase() {
                    push_char(&mut text, &mut source, lower, source_index, end);
                }
            }
        }
    }
    source.push(input.len());
    FormattedText { text, source }
}

fn push_char(text: &mut String, source: &mut Vec<usize>, ch: char, index: usize, _end: usize) {
    let mut buf = [0u8; 4];
    let bytes = ch.encode_utf8(&mut buf).len();
    text.push(ch);
    // Every byte of the character maps to its first source byte; the end of a
    // range maps to the first byte of the next character, which is its source
    // end as well.
    source.extend(std::iter::repeat_n(index, bytes));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lower_cases_and_maps_bytes() {
        let formatted = format("Привет, МИР!");
        assert_eq!(formatted.text(), "привет, мир!");
        let range = TextRange::new(0, "привет".len());
        assert_eq!(
            formatted.source_range(range),
            TextRange::new(0, "Привет".len())
        );
    }

    #[test]
    fn folds_dashes_quotes_and_ellipsis() {
        let formatted = format("а — «б»…");
        assert_eq!(formatted.text(), "а - \"б\".");
    }

    #[test]
    fn range_after_a_removed_character_still_maps() {
        let formatted = format("«да»!");
        let start = formatted.text().find('!').unwrap();
        assert_eq!(
            formatted.source_range(TextRange::new(start, 1)),
            TextRange::new(8, 1)
        );
    }

    #[test]
    fn non_breaking_space_becomes_a_space() {
        let formatted = format("а\u{00a0}б");
        assert_eq!(formatted.text(), "а б");
    }

    #[test]
    fn paragraph_breaks_are_preserved() {
        let formatted = format("Первый.\n\nВторой.");
        assert_eq!(formatted.text(), "первый.\n\nвторой.");
    }

    #[test]
    fn crlf_is_one_newline() {
        assert_eq!(format("а\r\nб").text(), "а\nб");
        assert_eq!(format("а\r\n\r\nб").text(), "а\n\nб");
    }

    #[test]
    fn crlf_soft_break_is_not_a_paragraph_break() {
        use crate::text::{SentenceParams, split_paragraph_chunks};

        let soft = format("а\r\nб");
        assert_eq!(
            split_paragraph_chunks(soft.text(), &SentenceParams::default()).len(),
            1
        );
        let b = soft.text().rfind('б').expect("б");
        assert_eq!(
            soft.source_range(TextRange::new(b, "б".len())),
            TextRange::new(4, "б".len())
        );
        let hard = format("а\r\n\r\nб");
        assert_eq!(
            split_paragraph_chunks(hard.text(), &SentenceParams::default()).len(),
            2
        );
    }
}
