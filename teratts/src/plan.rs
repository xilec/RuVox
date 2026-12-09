//! Turning normalized text and its spans into what the model can read.
//!
//! The pipeline hands the engine decisions, not markup: a span marks a
//! mixed-language fragment or a code block, and the engine decides how to
//! render it. This module owns that decision, so the application adapter and
//! the shared streaming contract plan the same way.

use tracing::debug;
use tts_contract::{Span, SpanKind};

use crate::Language;
use crate::engine::Segment;

/// Split the normalized text into language segments at the pipeline spans.
///
/// Spans are sorted and non-overlapping, so a linear walk suffices: text
/// before, between and after spans is Russian, a span with `lang == "en"` is
/// English, and any other span (a dictionary override, or a `ru` tag) stays
/// Russian. Empty and whitespace-only segments are skipped; `text_start`
/// keeps every timestamp in whole-text codepoint coordinates.
///
/// Runs of the same language separated only by punctuation are merged: the
/// prose phase annotates Latin words one by one, and every run boundary would
/// otherwise cost a segment pause.
pub fn segments_for<'a>(text: &'a str, spans: &[Span]) -> Vec<Segment<'a>> {
    let char_count = text.chars().count();
    let byte_offsets: Vec<usize> = text
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(text.len()))
        .collect();
    let slice = |start: usize, end: usize| &text[byte_offsets[start]..byte_offsets[end]];

    // A word-bearing run of one language; adjacent runs are merged below.
    let mut runs: Vec<(usize, usize, Language)> = Vec::new();
    let mut push = |start: usize, end: usize, language: Language| {
        if start >= end {
            return;
        }
        let part = slice(start, end);
        // Whitespace and punctuation-only gaps carry no words; synthesizing
        // them alone makes the model vocalize the punctuation. A word-bearing
        // run may still start with the previous sentence's punctuation (an
        // English span ends before its period), so drop that prefix too.
        let Some(prefix) = part
            .char_indices()
            .find(|(_, character)| character.is_alphanumeric())
            .map(|(byte, _)| byte)
        else {
            return;
        };
        runs.push((start + part[..prefix].chars().count(), end, language));
    };

    let mut cursor = 0usize;
    for span in spans {
        let start = span.start.min(char_count);
        let end = span.end.min(char_count);
        if start > cursor {
            push(cursor, start, Language::Ru);
        }
        let language = if span.lang == Some("en") {
            Language::En
        } else {
            Language::Ru
        };
        push(cursor.max(start), end, language);
        cursor = cursor.max(end);
    }
    if cursor < char_count {
        push(cursor, char_count, Language::Ru);
    }
    // The prose phase annotates Latin words one by one, so an English sentence
    // arrives as one run per word and every run boundary would cost a segment
    // pause. Merge adjacent runs of the same language whose gap carries no
    // words: the chunker inside the engine still splits the merged text by
    // sentence and paragraph, and a language flip keeps its own pause.
    let mut merged: Vec<(usize, usize, Language)> = Vec::new();
    for (start, end, language) in runs {
        match merged.last_mut() {
            Some((_, last_end, last_language))
                if *last_language == language
                    && !slice(*last_end, start)
                        .chars()
                        .any(|character| character.is_alphanumeric()) =>
            {
                *last_end = end;
            }
            _ => merged.push((start, end, language)),
        }
    }

    let mut segments: Vec<Segment<'a>> = merged
        .into_iter()
        .map(|(start, end, language)| Segment {
            text: slice(start, end),
            language,
            text_start: start,
        })
        .collect();
    if segments.is_empty() {
        segments.push(Segment {
            text,
            language: Language::Ru,
            text_start: 0,
        });
    }
    segments
}

/// Replaces tag delimiters inside native code spans with spaces.
///
/// The model understands `<`/`>` only as tag syntax and the text frontend
/// rejects a stray one, but code legitimately contains both (`Vec<T>`,
/// `a < b`). Spaces keep the neighbouring words apart, which dropping them
/// would not, and the codepoint count stays the same, so spans, timestamps and
/// the char mapping remain valid. Every other segment keeps today's validation.
pub fn neutralize_code_markup(text: String, spans: &[Span]) -> String {
    let in_code = |index: usize| {
        spans
            .iter()
            .any(|span| span.kind == SpanKind::CodeBlock && span.start <= index && index < span.end)
    };
    let mut chars: Vec<char> = text.chars().collect();
    let mut replaced = 0usize;
    for (index, character) in chars.iter_mut().enumerate() {
        if matches!(character, '<' | '>') && in_code(index) {
            *character = ' ';
            replaced += 1;
        }
    }
    if replaced > 0 {
        debug!(
            count = replaced,
            "replaced tag delimiters inside a native code block"
        );
        chars.into_iter().collect()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(kind: SpanKind, lang: Option<&'static str>, start: usize, end: usize) -> Span {
        Span {
            kind,
            lang,
            start,
            end,
        }
    }

    #[test]
    fn mixed_language_runs_become_ordered_segments() {
        let text = "Привет, world и снова мир.";
        // "world" is codepoints 8..13.
        let segments = segments_for(text, &[span(SpanKind::ProseLatin, Some("en"), 8, 13)]);
        let summary: Vec<_> = segments
            .iter()
            .map(|segment| (segment.text, segment.language, segment.text_start))
            .collect();
        assert_eq!(
            summary,
            [
                ("Привет, ", Language::Ru, 0),
                ("world", Language::En, 8),
                ("и снова мир.", Language::Ru, 14),
            ]
        );
    }

    #[test]
    fn punctuation_only_gaps_are_merged_without_shifting() {
        let text = "Hello ... world";
        // Two annotated English words with a punctuation-only gap between
        // them; the merged segment keeps the original coordinates.
        let segments = segments_for(
            text,
            &[
                span(SpanKind::ProseLatin, Some("en"), 0, 5),
                span(SpanKind::ProseLatin, Some("en"), 10, 15),
            ],
        );
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, text);
        assert_eq!(segments[0].text_start, 0);
        assert_eq!(segments[0].language, Language::En);
    }

    #[test]
    fn adjacent_runs_of_one_language_are_merged() {
        let text = "Some English";
        // Two annotated words of the same language, separated by a space.
        let segments = segments_for(
            text,
            &[
                span(SpanKind::ProseLatin, Some("en"), 0, 4),
                span(SpanKind::ProseLatin, Some("en"), 5, 12),
            ],
        );
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "Some English");
        assert_eq!(segments[0].language, Language::En);
    }

    #[test]
    fn text_without_spans_is_one_russian_segment() {
        let segments = segments_for("Просто текст.", &[]);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "Просто текст.");
        assert_eq!(segments[0].language, Language::Ru);
        assert_eq!(segments[0].text_start, 0);
    }

    #[test]
    fn code_markup_becomes_spaces_and_keeps_the_length() {
        let text = "x < y and Vec<T>";
        let neutralized = neutralize_code_markup(
            text.to_string(),
            &[span(SpanKind::CodeBlock, None, 0, text.chars().count())],
        );
        assert_eq!(neutralized, "x   y and Vec T ");
        assert_eq!(
            neutralized.chars().count(),
            text.chars().count(),
            "coordinates must not shift"
        );
    }

    #[test]
    fn markup_outside_a_code_span_is_untouched() {
        let text = "a < b";
        let neutralized =
            neutralize_code_markup(text.to_string(), &[span(SpanKind::CodeBlock, None, 4, 5)]);
        assert_eq!(neutralized, "a < b");
    }

    #[test]
    fn multibyte_code_markup_keeps_later_offsets() {
        let text = "Привет <мир>, world";
        // "<мир>" is codepoints 7..12 and "world" is 14..19; replacing the
        // two ASCII delimiters must not move either coordinate.
        let neutralized =
            neutralize_code_markup(text.to_string(), &[span(SpanKind::CodeBlock, None, 7, 12)]);
        assert_eq!(neutralized, "Привет  мир , world");
        assert_eq!(neutralized.chars().count(), text.chars().count());

        let segments = segments_for(
            &neutralized,
            &[span(SpanKind::ProseLatin, Some("en"), 14, 19)],
        );
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].language, Language::Ru);
        assert_eq!(segments[0].text_start, 0);
        assert_eq!(segments[1].text, "world");
        assert_eq!(segments[1].text_start, 14);
    }

    #[test]
    fn malformed_spans_do_not_panic() {
        let text = "Привет, world!";
        let segments = segments_for(
            text,
            &[
                span(SpanKind::CodeBlock, None, 500, 900),
                span(SpanKind::ProseLatin, Some("en"), 8, usize::MAX),
            ],
        );
        assert!(segments.iter().all(|segment| !segment.text.is_empty()));
    }
}
