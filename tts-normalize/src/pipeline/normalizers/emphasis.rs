//! Markdown emphasis: `*` and `_` delimiter runs are formatting, not speech.
//!
//! A Russian model alphabet has no `*`, so a bold marker left in the text made
//! the preview refuse the whole paste (issue #441): GigaEdge reported the
//! character as unreadable and disabled synthesis, and the TeraTTS indexer
//! dropped it silently. Headings, blockquotes, links and numbered-list markers
//! are already structure by the time this pass runs; emphasis is the same kind
//! of structure and belongs here.
//!
//! The rules follow CommonMark's delimiter flanking closely enough for prose:
//! an intraword underscore stays an identifier part (`get_user_data`), while
//! `_курсив_` is emphasis. A run that pairs with nothing is left in the text —
//! the leftover-symbol phase reads what remains instead of letting the
//! character reach the engine (`2*3` keeps its "умножить"; a lone `*` that was
//! a wildcard or broken markup becomes a word boundary).

use crate::pipeline::tracked_text::TrackedText;

/// A maximal run of one emphasis character.
struct Run {
    /// Byte range of the run in the scanned text.
    start: usize,
    end: usize,
    ch: char,
    /// Whether the run may open or close emphasis, per CommonMark flanking.
    can_open: bool,
    can_close: bool,
    /// The characters right before and after the run, for the spacing decision.
    prev: Option<char>,
    next: Option<char>,
    /// Paragraph index: a pair never spans a blank line.
    /// Paragraph index: a pair never spans a blank line.
    para: usize,
    /// Line index: an ambiguous pair never crosses a line break.
    line: usize,
}

/// Strip Markdown emphasis delimiters from `tracked`.
///
/// A matched pair is removed, and a space takes its place only where the
/// neighbour is a word character: `слово**склейка**слово` must not glue into
/// one token, while `**жирный**` at a word boundary loses the markers alone.
pub(crate) fn strip(tracked: &mut TrackedText) {
    let text = tracked.text().to_string();
    let runs = scan(&text);
    if runs.is_empty() {
        return;
    }
    let pairs = match_pairs(&runs);
    if pairs.is_empty() {
        return;
    }
    let mut ranges = Vec::with_capacity(pairs.len() * 2);
    for (open, close) in pairs {
        let opener = &runs[open];
        let closer = &runs[close];
        ranges.push((opener.start, opener.end, spacing(opener.prev)));
        ranges.push((closer.start, closer.end, spacing(closer.next)));
    }
    tracked.replace_byte_ranges(ranges);
}

/// The delimiter replacement: a space when removing it would glue two words.
fn spacing(neighbour: Option<char>) -> String {
    match neighbour {
        Some(c) if c.is_alphanumeric() => " ".to_string(),
        _ => String::new(),
    }
}

/// Scan the text for delimiter runs and classify each one.
fn scan(text: &str) -> Vec<Run> {
    let breaks = blank_lines(text);
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut runs = Vec::new();
    let mut i = 0;
    let mut line = 0;
    while i < chars.len() {
        let (start, ch) = chars[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if ch != '*' && ch != '_' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() && chars[j].1 == ch {
            j += 1;
        }
        let end = chars.get(j).map_or(text.len(), |(byte, _)| *byte);
        let prev = i.checked_sub(1).map(|at| chars[at].1);
        let next = chars.get(j).map(|(_, c)| *c);
        // An unspaced operator keeps its own reading: `2*3*4` and `x**2` are
        // multiplication and a power, and CommonMark would swallow both.
        let (can_open, can_close) = if is_arithmetic_operator(prev, next) {
            (false, false)
        } else {
            delimiter_rules(ch, prev, next)
        };
        runs.push(Run {
            start,
            end,
            ch,
            can_open,
            can_close,
            prev,
            next,
            para: breaks.partition_point(|break_at| *break_at < start),
            line,
        });
        i = j;
    }
    runs
}

/// CommonMark's left/right flanking, reduced to the rules this pass needs.
///
/// A `*` opens whenever it is left-flanking and closes whenever it is
/// right-flanking. An `_` additionally needs a word boundary on the side it
/// turns away from, which is exactly what keeps `get_user_data` an identifier
/// instead of turning it into emphasis.
fn delimiter_rules(ch: char, prev: Option<char>, next: Option<char>) -> (bool, bool) {
    let prev_space = prev.is_none_or(char::is_whitespace);
    let next_space = next.is_none_or(char::is_whitespace);
    let prev_punct = prev.is_some_and(is_punctuation);
    let next_punct = next.is_some_and(is_punctuation);

    let left_flanking = !next_space && (!next_punct || prev_space || prev_punct);
    let right_flanking = !prev_space && (!prev_punct || next_space || next_punct);

    if ch == '*' {
        return (left_flanking, right_flanking);
    }
    (
        left_flanking && (!right_flanking || prev_punct),
        right_flanking && (!left_flanking || next_punct),
    )
}

/// Whether an unspaced `*` run is arithmetic rather than emphasis or a broken
/// marker: it sits between two word characters and at least one of them is a
/// digit.
///
/// `2*3*4` reads "два умножить три умножить четыре", `x**2` reads
/// "x степень 2": keeping the sign is the information-preserving reading, and
/// the leftover-symbol phase owns the wording.
///
/// One predicate, two callers: the emphasis pass asks it about the raw
/// neighbours so the run never becomes an opener, and the leftover phase asks it
/// about the source neighbours, because by then the digit phases have turned the
/// digits into words.
pub(crate) fn is_arithmetic_operator(before: Option<char>, after: Option<char>) -> bool {
    match (before, after) {
        (Some(before), Some(after)) => {
            before.is_alphanumeric()
                && after.is_alphanumeric()
                && (before.is_ascii_digit() || after.is_ascii_digit())
        }
        _ => false,
    }
}

fn is_punctuation(c: char) -> bool {
    !c.is_alphanumeric() && !c.is_whitespace()
}

/// Byte positions of blank lines (a newline followed only by spaces or tabs and
/// then another newline).
///
/// An opener and a closer on different sides of one are not a pair: CommonMark
/// does not let emphasis span a paragraph break, and stripping two markers a
/// page apart would silently delete text that was never emphasis.
fn blank_lines(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut breaks = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            let mut j = i + 1;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\r') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'\n' {
                breaks.push(i);
                i = j;
                continue;
            }
        }
        i += 1;
    }
    breaks
}

/// Pair every closer with the nearest unmatched opener of the same character
/// in the same paragraph. Nested emphasis (`**a *b* c**`) falls out of the
/// stack: the inner closer matches the inner opener first.
///
/// A pair may cross a line break only when neither run could also play the
/// other role. A dangling `**` at the start of one line (`**kwargs`) must not
/// swallow the opener of a real pair on the next one, while a bold sentence
/// soft-wrapped mid-paragraph (`**начало\nконец**`) still pairs: both of its
/// runs are unambiguous.
fn match_pairs(runs: &[Run]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let mut openers: Vec<usize> = Vec::new();
    let mut para = runs.first().map_or(0, |run| run.para);
    for (index, run) in runs.iter().enumerate() {
        if run.para != para {
            openers.clear();
            para = run.para;
        }
        // A closer wins over an opener on the same run: `*a*b*` reads as
        // emphasis around `a` plus a dangling sign, which is what CommonMark
        // resolves there too. The dangling sign keeps its symbol reading.
        if run.can_close {
            let matched = openers.iter().rposition(|candidate| {
                let opener = &runs[*candidate];
                opener.ch == run.ch && pairs_across_lines(opener, run)
            });
            if let Some(at) = matched {
                pairs.push((openers.remove(at), index));
                continue;
            }
        }
        if run.can_open {
            openers.push(index);
        }
    }
    pairs
}

/// Whether an opener and a closer may pair when a line break sits between them.
///
/// Same line: always. Different lines: only when neither run is ambiguous, so a
/// stray marker on one line cannot capture a genuine delimiter on another.
fn pairs_across_lines(opener: &Run, closer: &Run) -> bool {
    opener.line == closer.line || (!is_ambiguous(opener) && !is_ambiguous(closer))
}

/// A run that can both open and close — `**` right after a word and right
/// before the next one (`слово**склейка**слово`) — is ambiguous.
fn is_ambiguous(run: &Run) -> bool {
    run.can_open && run.can_close
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_case::test_case;

    fn strip_text(input: &str) -> String {
        let mut tracked = TrackedText::new(input);
        strip(&mut tracked);
        tracked.text().to_string()
    }

    #[test_case("**жирный** текст" => "жирный текст"; "bold")]
    #[test_case("__жирный__ текст" => "жирный текст"; "bold underscores")]
    #[test_case("*курсив* текст" => "курсив текст"; "italic")]
    #[test_case("_курсив_ текст" => "курсив текст"; "italic underscores")]
    #[test_case("***жирно-курсив***" => "жирно-курсив"; "bold italic")]
    #[test_case("**a *b* c**" => "a b c"; "nested")]
    #[test_case("слово**склейка**слово" => "слово склейка слово"; "intraword keeps a space")]
    #[test_case("(**текст**)" => "(текст)"; "punctuation around")]
    #[test_case("**a\nb**" => "a\nb"; "soft wrap inside a paragraph")]
    #[test_case("**две строки** и **ещё**" => "две строки и ещё"; "two pairs")]
    #[test_case("**1. пункт**" => "1. пункт"; "bold numbered list marker")]
    #[test_case("**`код`**" => "`код`"; "bold around inline code")]
    #[test_case("**a** **b**" => "a b"; "adjacent pairs")]
    #[test_case("**жирный**, текст" => "жирный, текст"; "comma after the closer")]
    #[test_case("get_user_data" => "get_user_data"; "snake_case identifier")]
    #[test_case("__init__.py" => "init.py"; "dunder")]
    #[test_case("2*3*4" => "2*3*4"; "unspaced multiplication")]
    #[test_case("x**2" => "x**2"; "unspaced power")]
    #[test_case("**kwargs" => "**kwargs"; "unpaired opener")]
    #[test_case("*.rs" => "*.rs"; "glob")]
    #[test_case("* пункт списка" => "* пункт списка"; "bullet is not emphasis")]
    #[test_case("**a\n\nb**" => "**a\n\nb**"; "no pair across a blank line")]
    #[test_case("**akw**" => "akw"; "latin bold")]
    #[test_case("**kwargs\nслово**склейка**слово" => "**kwargs\nслово склейка слово"; "unpaired opener does not capture the next line")]
    #[test_case("**начало\nконец**" => "начало\nконец"; "bold across a soft wrap")]
    #[test_case("a * b" => "a * b"; "spaced asterisk is not emphasis")]
    #[test_case("2*3\n**курсив**" => "2*3\nкурсив"; "a guarded arithmetic star is not a cross-line opener")]
    fn emphasis_rules(input: &str) -> String {
        strip_text(input)
    }

    /// A merged three-sign closer is not split by this pass: it closes the
    /// inner pair and leaves the outer opener to the leftover-symbol phase,
    /// which drops it as broken markup. The end-to-end reading is still
    /// «жирный курсив» — pinned by the pipeline test.
    #[test]
    fn a_merged_closer_strips_the_inner_pair_and_leaves_the_outer() {
        assert_eq!(strip_text("**жирный *курсив***"), "**жирный курсив");
    }

    #[test]
    fn emphasis_keeps_the_mapping_consistent() {
        let mut tracked = TrackedText::new("Слово **жирный** тут");
        strip(&mut tracked);
        let mapping = tracked.build_mapping();
        assert_eq!(mapping.transformed, "Слово жирный тут");
        assert_eq!(
            mapping.char_map.len(),
            mapping.transformed.chars().count(),
            "every output codepoint carries a source range"
        );
    }

    #[test]
    fn emphasis_maps_the_stripped_marker_to_its_source() {
        // An intraword pair is replaced by a space, and that space maps back
        // to the markers it stands for — the dialog's source position for a
        // word inside the emphasis therefore still lands on real text.
        let mut tracked = TrackedText::new("Слово**жирный**тут");
        strip(&mut tracked);
        let mapping = tracked.build_mapping();
        assert_eq!(mapping.transformed, "Слово жирный тут");
        let byte = mapping
            .transformed
            .find(" жирный")
            .expect("the opener became a space");
        let space = mapping.transformed[..byte].chars().count();
        // `char_map` indices are codepoints, not bytes.
        let (start, end) = mapping.char_map[space];
        let stripped: String = mapping
            .original
            .chars()
            .skip(start)
            .take(end - start)
            .collect();
        assert_eq!(stripped, "**");
    }
}
