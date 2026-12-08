//! Sentence boundaries of the text.
//!
//! The upstream stage receives pieces from the normalizer and returns the
//! sentences as text. Here the input is the normalized string and the result
//! is byte ranges into it: the same length measurement, the same cut order and
//! the same pauses, without rebuilding the text, so that the caller can keep
//! mapping words back to the source. The length is measured as in the training
//! data of the acoustic model: each token, a word or a mark, costs its letters
//! and 2 (stress marks not counted), a space before it 1 but before `,`, `:`,
//! `"`, `)`.

use super::TextRange;

/// The shortest and the longest sentence the stage accepts.
pub const MIN_SENTENCE_CHARS: usize = 20;
pub const MAX_SENTENCE_CHARS: usize = 400;
/// The longest pause of the stage.
pub const MAX_PAUSE_MS: u32 = 10_000;

/// The limits and pauses of sentence splitting.
#[derive(Debug, Clone)]
pub struct SentenceParams {
    /// A longer sentence is cut at `:`, or a dash, then at a space, then at
    /// the limit. In `[MIN_SENTENCE_CHARS, MAX_SENTENCE_CHARS]`; a value
    /// outside is clamped.
    pub max_sentence_chars: usize,
    /// After a sentence end: `.`, `?`, `!`, `;`.
    pub sentence_pause_ms: u32,
    /// After a piece cut at `,`, `:` or a dash.
    pub clause_pause_ms: u32,
    /// After a piece cut at a space or at the limit.
    pub word_pause_ms: u32,
}

impl Default for SentenceParams {
    fn default() -> Self {
        Self {
            max_sentence_chars: 180,
            sentence_pause_ms: 500,
            clause_pause_ms: 150,
            word_pause_ms: 20,
        }
    }
}

/// One sentence: its range in the text and the silence after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    pub range: TextRange,
    pub pause_after_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PieceKind {
    Word,
    /// A mark that does not separate clauses: `(`, `)`, `"`, a hyphen inside
    /// a word.
    Mark,
    /// `,`, `:` and a dash between words.
    Clause,
    /// `.`, `?`, `!` and `;`, with the closing quotes right after it.
    End,
}

#[derive(Debug, Clone)]
struct Piece {
    start: usize,
    end: usize,
    kind: PieceKind,
    space_before: bool,
    /// Of an end piece: the mark the sentence ends with (`;` reads as `.`).
    end_char: char,
}

fn char_at(text: &str, pos: usize) -> Option<char> {
    text.get(pos..).and_then(|rest| rest.chars().next())
}

fn is_end_char(ch: char) -> bool {
    matches!(ch, '.' | '?' | '!' | ';' | '…')
}

fn is_dash_char(ch: char) -> bool {
    matches!(ch, '-' | '–' | '—' | '―')
}

fn is_mark_char(ch: char) -> bool {
    matches!(ch, '(' | ')' | '"' | '«' | '»' | '„' | '“' | '”')
}

fn stops_word(ch: char) -> bool {
    ch.is_whitespace()
        || is_end_char(ch)
        || is_dash_char(ch)
        || is_mark_char(ch)
        || matches!(ch, ',' | ':')
}

/// Split the text into words and marks.
fn parse_pieces(text: &str) -> Vec<Piece> {
    let symbols: Vec<(char, usize)> = text
        .char_indices()
        .map(|(begin, value)| (value, begin))
        .collect();
    let count = symbols.len();
    let begin_of = |index: usize| -> usize {
        if index < count {
            symbols[index].1
        } else {
            text.len()
        }
    };
    let mut pieces = Vec::new();
    let mut index = 0;
    let mut space = false;
    while index < count {
        let (symbol, _) = symbols[index];
        if symbol.is_whitespace() {
            space = true;
            index += 1;
            continue;
        }
        let start = begin_of(index);
        if is_end_char(symbol) {
            let mut end = index;
            let mut question = false;
            let mut exclamation = false;
            while end < count && is_end_char(symbols[end].0) {
                question = question || symbols[end].0 == '?';
                exclamation = exclamation || symbols[end].0 == '!';
                end += 1;
            }
            let end_char = if question {
                '?'
            } else if exclamation {
                '!'
            } else {
                '.'
            };
            pieces.push(Piece {
                start,
                end: begin_of(end),
                kind: PieceKind::End,
                space_before: space,
                end_char,
            });
            index = end;
        } else if matches!(symbol, ',' | ':') {
            pieces.push(Piece {
                start,
                end: begin_of(index + 1),
                kind: PieceKind::Clause,
                space_before: space,
                end_char: '.',
            });
            index += 1;
        } else if is_dash_char(symbol) {
            // A dash between words, not a hyphen inside a word.
            let dash = space || index + 1 >= count || symbols[index + 1].0.is_whitespace();
            pieces.push(Piece {
                start,
                end: begin_of(index + 1),
                kind: if dash {
                    PieceKind::Clause
                } else {
                    PieceKind::Mark
                },
                space_before: space,
                end_char: '.',
            });
            index += 1;
        } else if is_mark_char(symbol) {
            pieces.push(Piece {
                start,
                end: begin_of(index + 1),
                kind: PieceKind::Mark,
                space_before: space,
                end_char: '.',
            });
            index += 1;
        } else {
            let mut end = index;
            while end < count && !stops_word(symbols[end].0) {
                end += 1;
            }
            pieces.push(Piece {
                start,
                end: begin_of(end),
                kind: PieceKind::Word,
                space_before: space,
                end_char: '.',
            });
            index = end;
        }
        space = false;
    }
    pieces
}

/// A place to cut a sentence at: the end of the first piece.
#[derive(Debug, Clone, Copy)]
struct Cut {
    offset: usize,
    clause: bool,
}

/// One source sentence in the spelling the measurement expects, with the cuts
/// and the mapping back to the source.
struct Rendered {
    text: String,
    cuts: Vec<Cut>,
    /// For every byte boundary of `text`, the byte offset in the source.
    map: Vec<usize>,
}

impl Rendered {
    fn new(source_begin: usize) -> Self {
        Self {
            text: String::new(),
            cuts: Vec::new(),
            map: vec![source_begin],
        }
    }

    fn push_str(&mut self, source_begin: usize, piece: &str) {
        let base = self.text.len();
        self.text.push_str(piece);
        let new_len = self.text.len();
        if self.map.len() < new_len + 1 {
            self.map.resize(new_len + 1, source_begin + piece.len());
        }
        for offset in 0..=piece.len() {
            if piece.is_char_boundary(offset) {
                self.map[base + offset] = source_begin + offset;
            }
        }
    }

    fn push_space(&mut self, source: usize) {
        let base = self.text.len();
        self.text.push(' ');
        self.map[base] = source;
        self.map.push(source);
    }
}

fn is_closing(piece: &Piece, text: &str) -> bool {
    if piece.kind == PieceKind::Word {
        return false;
    }
    let value = &text[piece.start..piece.end];
    value.chars().count() == 1
        && matches!(
            value.chars().next(),
            Some('.' | ',' | ';' | ':' | '?' | '!' | ')')
        )
}

fn render(text: &str, pieces: &[Piece], begin: usize, end: usize) -> Rendered {
    let source_begin = if begin < pieces.len() {
        pieces[begin].start
    } else {
        text.len()
    };
    let mut rendered = Rendered::new(source_begin);
    let mut last_word = false;
    let mut after_closing = false;
    let mut after_dash = false;
    let mut after_opening = false;
    let mut after_clause = false;
    for piece in &pieces[begin..end] {
        let value = &text[piece.start..piece.end];
        let dash = piece.kind == PieceKind::Clause
            && value.chars().count() == 1
            && value.chars().next().is_some_and(is_dash_char);
        let space = !rendered.text.is_empty()
            && !is_closing(piece, text)
            && !after_opening
            && (piece.space_before
                || dash
                || after_dash
                || (piece.kind == PieceKind::Word && (last_word || after_closing)));
        if !rendered.text.is_empty() && (after_clause || space) {
            rendered.cuts.push(Cut {
                offset: rendered.text.len(),
                clause: after_clause,
            });
        }
        if space {
            rendered.push_space(piece.start);
        }
        rendered.push_str(piece.start, value);
        after_clause = piece.kind == PieceKind::Clause;
        after_closing = is_closing(piece, text);
        last_word = piece.kind == PieceKind::Word;
        after_dash = dash;
        after_opening = value == "(";
    }
    rendered
}

/// The byte after `count` code points from `pos`, stress marks not counted;
/// the end if the text is shorter.
fn advance(text: &str, mut pos: usize, mut count: usize) -> usize {
    while pos < text.len() && count > 0 {
        let Some(symbol) = char_at(text, pos) else {
            break;
        };
        if symbol != '+' {
            count -= 1;
        }
        pos += symbol.len_utf8();
    }
    pos
}

/// The byte after the last whole token from `pos` within `budget` of the
/// measurement; `pos` if the first token is longer.
fn advance_by_measure(text: &str, mut pos: usize, budget: usize) -> usize {
    const MARKS: &str = ".,;:?!()\"";
    const NO_SPACE_BEFORE: &str = ",:\")";
    const TOKEN_RESERVE: usize = 2;
    let mut total = 0;
    let mut fit = pos;
    let mut first = true;
    loop {
        while pos < text.len() && text.as_bytes()[pos] == b' ' {
            pos += 1;
        }
        if pos >= text.len() {
            break;
        }
        let start = pos;
        let mut length = 0;
        let symbol = char_at(text, start).unwrap_or('\0');
        if symbol.is_ascii() && MARKS.contains(symbol) {
            pos += 1;
            length = 1;
        } else {
            while pos < text.len() {
                let Some(symbol) = char_at(text, pos) else {
                    break;
                };
                if symbol == ' ' || (symbol.is_ascii() && MARKS.contains(symbol)) {
                    break;
                }
                if symbol != '+' {
                    length += 1;
                }
                pos += symbol.len_utf8();
            }
        }
        let space = if !first && !NO_SPACE_BEFORE.contains(char_at(text, start).unwrap_or('\0')) {
            1
        } else {
            0
        };
        if total + space + length + TOKEN_RESERVE > budget {
            break;
        }
        total += space + length + TOKEN_RESERVE;
        fit = pos;
        first = false;
    }
    fit
}

const LEADING: &str = " ,-:).;!?–—―";
const TRAILING: &str = " ,;:-(.!?–—―";

/// Add one sentence: trim the piece, skip one without letters, and append the
/// end mark of the source sentence.
#[allow(clippy::too_many_arguments)]
fn add_sentence(
    sentences: &mut Vec<Sentence>,
    text: &str,
    body: TextRange,
    end: Option<TextRange>,
    pause_after_ms: u32,
    final_piece: bool,
    first_of_sentence: usize,
) {
    let piece = &text[body.begin..body.end()];
    let mut begin = 0;
    for (offset, symbol) in piece.char_indices() {
        if LEADING.contains(symbol) {
            begin = offset + symbol.len_utf8();
        } else {
            break;
        }
    }
    let mut finish = piece.len();
    for (offset, symbol) in piece.char_indices().rev() {
        if TRAILING.contains(symbol) {
            finish = offset;
        } else {
            break;
        }
    }
    let body = TextRange::new(body.begin + begin, finish.saturating_sub(begin));
    let has_letters = text[body.begin..body.end()]
        .chars()
        .any(char::is_alphabetic);
    if body.is_empty() || !has_letters {
        // The end mark of a piece without letters goes to its sentence.
        if final_piece && sentences.len() > first_of_sentence {
            if let Some(end) = end {
                let last = sentences.last_mut().unwrap();
                if end.end() >= last.range.begin {
                    last.range.size = end.end() - last.range.begin;
                    last.pause_after_ms = pause_after_ms;
                }
            }
        }
        return;
    }
    let end_at = match end {
        Some(end) if !end.is_empty() => end.end().max(body.end()),
        _ => body.end(),
    };
    sentences.push(Sentence {
        range: TextRange::new(body.begin, end_at - body.begin),
        pause_after_ms,
    });
}

/// Split the text into sentences with the pauses after them.
pub fn split_sentences(text: &str, params: &SentenceParams) -> Vec<Sentence> {
    let max_chars = params
        .max_sentence_chars
        .clamp(MIN_SENTENCE_CHARS, MAX_SENTENCE_CHARS);
    let pieces = parse_pieces(text);
    let mut sentences = Vec::new();
    let mut begin = 0;
    let mut index = 0;
    while index < pieces.len() {
        if pieces[index].kind != PieceKind::End {
            index += 1;
            continue;
        }
        // Closing quotes right after the end mark go with the sentence.
        let mut end_text = String::new();
        end_text.push(pieces[index].end_char);
        let mut end = TextRange::new(pieces[index].start, pieces[index].end - pieces[index].start);
        let mut next = index + 1;
        let mut closings = 0;
        while next < pieces.len()
            && pieces[next].kind == PieceKind::Mark
            && !pieces[next].space_before
            && matches!(
                text[pieces[next].start..pieces[next].end].chars().next(),
                Some('"') | Some(')')
            )
        {
            let value = &text[pieces[next].start..pieces[next].end];
            if closings < 3 {
                end_text.push(value.chars().next().unwrap_or('"'));
                end.size = pieces[next].end - end.begin;
            }
            closings += 1;
            next += 1;
        }
        split_one(
            &mut sentences,
            text,
            &pieces,
            begin,
            index,
            end_text,
            end,
            max_chars,
            params,
        );
        begin = next;
        index = next;
    }
    split_one(
        &mut sentences,
        text,
        &pieces,
        begin,
        pieces.len(),
        ".".to_string(),
        TextRange::new(text.len(), 0),
        max_chars,
        params,
    );
    if let Some(last) = sentences.last_mut() {
        last.pause_after_ms = 0;
    }
    sentences
}

#[allow(clippy::too_many_arguments)]
fn split_one(
    sentences: &mut Vec<Sentence>,
    text: &str,
    pieces: &[Piece],
    begin: usize,
    end: usize,
    end_text: String,
    end_range: TextRange,
    max_chars: usize,
    params: &SentenceParams,
) {
    let first_of_sentence = sentences.len();
    let mut end_cost = 0;
    for symbol in end_text.chars() {
        end_cost += 1 + 2 + usize::from(symbol != '"' && symbol != ')');
    }
    let rendered = render(text, pieces, begin, end);
    let mut pos = 0;
    let mut first_cut = 0;
    loop {
        while pos < rendered.text.len() && rendered.text.as_bytes()[pos] == b' ' {
            pos += 1;
        }
        if pos >= rendered.text.len() {
            add_sentence(
                sentences,
                text,
                TextRange::new(rendered.map[pos], 0),
                Some(end_range),
                params.sentence_pause_ms,
                true,
                first_of_sentence,
            );
            return;
        }
        let budget = max_chars.saturating_sub(end_cost.min(max_chars));
        if advance_by_measure(&rendered.text, pos, budget) >= rendered.text.len() {
            add_sentence(
                sentences,
                text,
                TextRange::new(
                    rendered.map[pos],
                    rendered.map[rendered.text.len()] - rendered.map[pos],
                ),
                Some(end_range),
                params.sentence_pause_ms,
                true,
                first_of_sentence,
            );
            return;
        }
        let mut limit = advance_by_measure(&rendered.text, pos, max_chars);
        if limit == pos {
            limit = advance(&rendered.text, pos, max_chars.saturating_sub(2));
        }
        while first_cut < rendered.cuts.len() && rendered.cuts[first_cut].offset <= pos {
            first_cut += 1;
        }
        let mut best: Option<Cut> = None;
        for cut in &rendered.cuts[first_cut..] {
            if cut.offset > limit {
                break;
            }
            if best.is_none() || cut.clause || !best.is_some_and(|chosen| chosen.clause) {
                best = Some(*cut);
            }
        }
        if !best.is_some_and(|chosen| chosen.clause) && limit >= rendered.text.len() {
            add_sentence(
                sentences,
                text,
                TextRange::new(
                    rendered.map[pos],
                    rendered.map[rendered.text.len()] - rendered.map[pos],
                ),
                Some(end_range),
                params.sentence_pause_ms,
                true,
                first_of_sentence,
            );
            return;
        }
        let mut cut_at = best.map_or(limit, |chosen| chosen.offset);
        if cut_at <= pos {
            // A token longer than the budget: the first code point is cut.
            cut_at = advance(&rendered.text, pos, 1);
        }
        let clause = best.is_some_and(|chosen| chosen.clause);
        add_sentence(
            sentences,
            text,
            TextRange::new(rendered.map[pos], rendered.map[cut_at] - rendered.map[pos]),
            None,
            if clause {
                params.clause_pause_ms
            } else {
                params.word_pause_ms
            },
            false,
            first_of_sentence,
        );
        pos = cut_at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(max: usize) -> SentenceParams {
        SentenceParams {
            max_sentence_chars: max,
            ..SentenceParams::default()
        }
    }

    fn texts<'a>(text: &'a str, sentences: &[Sentence]) -> Vec<&'a str> {
        sentences
            .iter()
            .map(|sentence| &text[sentence.range.begin..sentence.range.end()])
            .collect()
    }

    #[test]
    fn sentences_end_at_their_marks() {
        let text = "Привет, мир! Как дела? Хорошо.";
        let sentences = split_sentences(text, &params(180));
        assert_eq!(
            texts(text, &sentences),
            vec!["Привет, мир!", "Как дела?", "Хорошо."]
        );
        assert_eq!(
            sentences
                .iter()
                .map(|sentence| sentence.pause_after_ms)
                .collect::<Vec<_>>(),
            vec![500, 500, 0]
        );
        for sentence in &sentences {
            assert!(text.is_char_boundary(sentence.range.begin));
            assert!(text.is_char_boundary(sentence.range.end()));
        }
    }

    #[test]
    fn semicolon_ends_a_sentence() {
        let text = "Один; два.";
        let sentences = split_sentences(text, &params(180));
        assert_eq!(texts(text, &sentences), vec!["Один;", "два."]);
        assert_eq!(sentences[0].pause_after_ms, 500);
    }

    #[test]
    fn closing_quotes_go_with_the_sentence() {
        let text = "\"Ты придёшь?\" Нет.";
        let sentences = split_sentences(text, &params(180));
        assert_eq!(texts(text, &sentences), vec!["\"Ты придёшь?\"", "Нет."]);
    }

    #[test]
    fn clause_cut_takes_the_clause_pause() {
        let text = "один два, три четыре";
        let sentences = split_sentences(text, &params(20));
        assert_eq!(texts(text, &sentences), vec!["один два", "три четыре"]);
        assert_eq!(sentences[0].pause_after_ms, 150);
        assert_eq!(sentences[1].pause_after_ms, 0);
        // A clause-cut piece is not given a dot: the range ends before the
        // comma and the caller applies the pause.
        assert!(!text[sentences[0].range.begin..sentences[0].range.end()].ends_with('.'));
    }

    #[test]
    fn space_cut_takes_the_word_pause() {
        let text = "один два три четыре пять";
        let sentences = split_sentences(text, &params(20));
        assert_eq!(texts(text, &sentences), vec!["один два три", "четыре пять"]);
        assert_eq!(sentences[0].pause_after_ms, 20);
        assert_eq!(sentences[1].pause_after_ms, 0);
    }

    #[test]
    fn dash_between_words_is_a_clause() {
        let text = "один два - три четыре";
        let sentences = split_sentences(text, &params(20));
        assert_eq!(texts(text, &sentences), vec!["один два", "три четыре"]);
        assert_eq!(sentences[0].pause_after_ms, 150);
    }

    #[test]
    fn a_word_longer_than_the_limit_is_cut_by_code_points() {
        let text = "суперкалифрагилистик";
        let sentences = split_sentences(text, &params(20));
        assert_eq!(sentences.len(), 2);
        assert_eq!(sentences[0].range.begin, 0);
        // 20 characters is the limit, 2 are the token reserve; the cut keeps
        // the whole code points.
        assert_eq!(sentences[0].range.size, 36);
        assert_eq!(texts(text, &sentences), vec!["суперкалифрагилист", "ик"]);
        assert_eq!(sentences[0].pause_after_ms, 20);
    }

    #[test]
    fn leading_marks_are_not_part_of_the_range() {
        let text = ", - привет, мир.";
        let sentences = split_sentences(text, &params(180));
        assert_eq!(texts(text, &sentences), vec!["привет, мир."]);
    }

    #[test]
    fn pieces_without_letters_are_skipped() {
        let sentences = split_sentences("!!! ?. 123.", &params(180));
        assert!(sentences.is_empty());
        let sentences = split_sentences("123. привет.", &params(180));
        assert_eq!(sentences.len(), 1);
        let text = "123. привет.";
        assert_eq!(texts(text, &sentences), vec!["привет."]);
    }

    #[test]
    fn unsupported_characters_are_not_filtered() {
        // The sentence splitter reports ranges; filtering belongs to the
        // marked stage.
        let text = "abc qwerty. Привет.";
        let sentences = split_sentences(text, &params(180));
        assert_eq!(texts(text, &sentences), vec!["abc qwerty.", "Привет."]);
    }

    #[test]
    fn text_without_end_mark_gets_no_synthesized_char() {
        let text = "привет мир";
        let sentences = split_sentences(text, &params(180));
        assert_eq!(texts(text, &sentences), vec!["привет мир"]);
        assert_eq!(sentences[0].pause_after_ms, 0);
    }

    #[test]
    fn long_text_is_split_everywhere() {
        let text = "Первое предложение тут. Второе предложение здесь! Третье?";
        let sentences = split_sentences(text, &params(30));
        assert!(!sentences.is_empty());
        for sentence in &sentences {
            assert!(!sentence.range.is_empty());
            assert!(sentence.range.end() <= text.len());
        }
        // The ranges are in order and do not overlap.
        for pair in sentences.windows(2) {
            assert!(pair[0].range.end() <= pair[1].range.begin);
        }
        assert_eq!(sentences.last().unwrap().pause_after_ms, 0);
    }

    #[test]
    fn measurement_counts_letters_and_marks() {
        // "один" 4 + 2, " " + "два" 3 + 2: 12; the comma is a token of 3
        // and glues to the word: 15, the byte after it is 16; "три" costs 6
        // more and does not fit 20.
        assert_eq!(advance_by_measure("один два, три", 0, 20), 16);
        // The whole text fits a larger budget.
        assert_eq!(advance_by_measure("один два, три", 0, 100), 23);
        assert_eq!(advance_by_measure("суперкалифрагилистик", 0, 20), 0);
        // Stress marks are not counted.
        assert_eq!(advance_by_measure("з+амок кот", 0, 9), 11);
        assert_eq!(advance_by_measure("з+амок кот", 0, 100), 18);
    }

    #[test]
    fn empty_text_has_no_sentences() {
        assert!(split_sentences("", &params(180)).is_empty());
        assert!(split_sentences("   ", &params(180)).is_empty());
    }

    #[test]
    fn out_of_range_limit_is_clamped() {
        let text = "один два три четыре пять шесть семь восемь девять десять";
        let sentences = split_sentences(text, &params(1));
        assert!(!sentences.is_empty());
        for sentence in &sentences {
            assert!(!sentence.range.is_empty());
        }
    }
}
