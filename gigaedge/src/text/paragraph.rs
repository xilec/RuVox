//! Paragraph chunks for the acoustic model.
//!
//! The engine speaks one paragraph per model start so the model sees a whole
//! paragraph instead of isolated sentences. The acoustic graph accepts 800
//! marked symbols; a paragraph is capped below that with a reserve for pauses.
//! A paragraph that does not fit is cut at a sentence boundary, then at a word
//! boundary, and only an unbreakable token is cut at the character budget.

use super::{SentenceParams, TextRange, split_sentences};

/// The raw-character budget of one paragraph chunk. The acoustic model accepts
/// 800 marked symbols; 700 raw characters leave room for the stress/pause
/// spelling.
pub const MAX_PARAGRAPH_CHARS: usize = 700;

/// The marked-symbol budget of one paragraph chunk. Pause marks can make a
/// punctuation-heavy chunk longer than its raw text, and the decoder also
/// rejects very long frame/position products, so both budgets apply.
const MAX_PARAGRAPH_MARKED_SYMBOLS: usize = 650;

fn fits(text: &str) -> bool {
    text.chars().count() <= MAX_PARAGRAPH_CHARS
        && estimated_marked_symbols(text) <= MAX_PARAGRAPH_MARKED_SYMBOLS
}

/// Upper bound of the marked spelling: every source character plus one pause
/// mark for each punctuation character that can receive one.
fn estimated_marked_symbols(text: &str) -> usize {
    text.chars()
        .map(|symbol| {
            1 + usize::from(matches!(
                symbol,
                '.' | ',' | ';' | ':' | '?' | '!' | ')' | '-'
            ))
        })
        .sum()
}

/// One paragraph (or a piece of an over-long paragraph) and the pause after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParagraphChunk {
    pub range: TextRange,
    pub pause_after_ms: u32,
}

/// Split `text` into paragraph chunks. Blank lines separate paragraphs; a
/// paragraph over [`MAX_PARAGRAPH_CHARS`] or over the marked-symbol budget is
/// cut at sentence or word boundaries so no chunk crosses either budget.
pub fn split_paragraph_chunks(text: &str, params: &SentenceParams) -> Vec<ParagraphChunk> {
    let mut chunks = Vec::new();
    for paragraph in paragraph_ranges(text) {
        let plain = &text[paragraph.begin..paragraph.end()];
        if !plain.chars().any(char::is_alphabetic) {
            continue;
        }
        if fits(plain) {
            chunks.push(ParagraphChunk {
                range: paragraph,
                pause_after_ms: params.sentence_pause_ms,
            });
            continue;
        }
        let split_params = SentenceParams {
            max_sentence_chars: MAX_PARAGRAPH_CHARS,
            ..params.clone()
        };
        let sentences = split_sentences(plain, &split_params);
        if sentences.is_empty() {
            continue;
        }
        let mut group_start: Option<usize> = None;
        let mut group_end = 0usize;
        let mut group_pause = 0u32;
        for sentence in sentences {
            let begin = paragraph.begin + sentence.range.begin;
            let end = paragraph.begin + sentence.range.end();
            if begin >= end {
                continue;
            }
            let Some(start) = group_start else {
                group_start = Some(begin);
                group_end = end;
                group_pause = sentence.pause_after_ms;
                continue;
            };
            if !fits(&text[start..end]) {
                chunks.push(ParagraphChunk {
                    range: TextRange::new(start, group_end - start),
                    pause_after_ms: group_pause,
                });
                group_start = Some(begin);
                group_end = end;
                group_pause = sentence.pause_after_ms;
            } else {
                group_end = end;
                group_pause = sentence.pause_after_ms;
            }
        }
        if let Some(start) = group_start {
            chunks.push(ParagraphChunk {
                range: TextRange::new(start, group_end - start),
                pause_after_ms: params.sentence_pause_ms,
            });
        }
    }
    chunks
}

/// Byte ranges of whitespace-trimmed paragraphs separated by blank lines.
fn paragraph_ranges(text: &str) -> Vec<TextRange> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut start = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'\n' {
            index += 1;
            continue;
        }
        let mut end = index + 1;
        while end < bytes.len() && (bytes[end] == b'\n' || bytes[end] == b'\r') {
            end += 1;
        }
        if end - index >= 2 {
            if let Some(range) = trimmed_range(text, start, index) {
                ranges.push(range);
            }
            start = end;
        }
        index = end;
    }
    if let Some(range) = trimmed_range(text, start, bytes.len()) {
        ranges.push(range);
    }
    ranges
}

fn trimmed_range(text: &str, start: usize, end: usize) -> Option<TextRange> {
    let mut begin = start;
    let mut finish = end;
    while begin < finish {
        let symbol = text[begin..].chars().next()?;
        if !symbol.is_whitespace() {
            break;
        }
        begin += symbol.len_utf8();
    }
    while finish > begin {
        let symbol = text[..finish].chars().next_back()?;
        if !symbol.is_whitespace() {
            break;
        }
        finish -= symbol.len_utf8();
    }
    (begin < finish).then(|| TextRange::new(begin, finish - begin))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(text: &str) -> Vec<&str> {
        split_paragraph_chunks(text, &SentenceParams::default())
            .iter()
            .map(|chunk| &text[chunk.range.begin..chunk.range.end()])
            .collect()
    }

    #[test]
    fn paragraphs_are_kept_whole() {
        let text = "Первый абзац.\n\nВторой абзац.";
        assert_eq!(chunks(text), vec!["Первый абзац.", "Второй абзац."]);
        let parts = split_paragraph_chunks(text, &SentenceParams::default());
        assert_eq!(parts[0].pause_after_ms, 500);
        assert_eq!(parts[1].pause_after_ms, 500);
    }

    #[test]
    fn a_long_paragraph_is_cut_at_a_sentence_boundary() {
        let sentence = format!("{}. ", "а".repeat(350));
        let text = format!("{sentence}{sentence}{sentence}");
        let parts = split_paragraph_chunks(&text, &SentenceParams::default());
        assert!(parts.len() >= 2);
        for part in &parts {
            assert!(
                text[part.range.begin..part.range.end()].chars().count() <= MAX_PARAGRAPH_CHARS
            );
            let piece = &text[part.range.begin..part.range.end()];
            assert!(
                piece.ends_with('.'),
                "cut is not a sentence boundary: {piece:?}"
            );
        }
    }

    #[test]
    fn a_long_word_is_cut_within_the_budget() {
        let text = "а".repeat(MAX_PARAGRAPH_CHARS + 50);
        let parts = split_paragraph_chunks(&text, &SentenceParams::default());
        assert!(parts.len() >= 2);
        assert!(parts.iter().all(|part| {
            text[part.range.begin..part.range.end()].chars().count() <= MAX_PARAGRAPH_CHARS
        }));
    }

    #[test]
    fn an_inner_cut_keeps_its_clause_pause() {
        let clause = format!("{}, ", "а".repeat(300));
        let text = format!("{clause}{clause}{clause}");
        let parts = split_paragraph_chunks(&text, &SentenceParams::default());
        assert!(parts.len() >= 2);
        assert_eq!(parts[0].pause_after_ms, 150);
        assert_eq!(parts.last().unwrap().pause_after_ms, 500);
    }

    #[test]
    fn a_paragraph_does_not_borrow_the_next_one() {
        let text = format!("{}\n\n{}", "а".repeat(400), "б".repeat(400));
        let parts = split_paragraph_chunks(&text, &SentenceParams::default());
        assert_eq!(parts.len(), 2);
        assert_eq!(
            &text[parts[0].range.begin..parts[0].range.end()],
            "а".repeat(400)
        );
        assert_eq!(
            &text[parts[1].range.begin..parts[1].range.end()],
            "б".repeat(400)
        );
    }

    #[test]
    fn punctuation_heavy_paragraph_is_below_the_marked_budget() {
        let text = "а. ".repeat(233);
        let parts = split_paragraph_chunks(&text, &SentenceParams::default());
        assert!(parts.len() > 1);
        for part in &parts {
            let piece = &text[part.range.begin..part.range.end()];
            assert!(piece.chars().count() <= MAX_PARAGRAPH_CHARS);
            assert!(estimated_marked_symbols(piece) <= MAX_PARAGRAPH_MARKED_SYMBOLS);
        }
    }

    #[test]
    fn whitespace_only_text_has_no_chunks() {
        assert!(split_paragraph_chunks(" \n\n ", &SentenceParams::default()).is_empty());
        assert!(split_paragraph_chunks("!!! ?.", &SentenceParams::default()).is_empty());
    }
}
