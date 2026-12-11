//! Markdown table normalization: rows read as "label. value; value.".
//!
//! The delimiter row (`|---|:---:|`) is structure, not speech. A block is
//! recognized by that row, so a prose line that happens to contain `|` is left
//! alone. Only the gaps between cells and the pipes are rewritten, never the
//! cell text: a replaced character no longer takes part in later phases, so
//! rebuilding the row from strings would freeze its numbers and Latin words
//! before the numeric and English layers see them.

use crate::pipeline::numeric::is_sentence_end;
use crate::pipeline::tracked_text::TrackedText;

/// One row of a Markdown table: the non-empty cell ranges, absolute byte
/// offsets, in order.
struct TableRow {
    cells: Vec<(usize, usize)>,
}

fn table_row(line_start: usize, line: &str) -> Option<TableRow> {
    // A delimiter row after the first body row starts another table; without
    // this guard the row loop would narrate it as "---. ---.".
    if is_table_separator(line) {
        return None;
    }
    let mut segments = Vec::new();
    let mut segment_start = 0;
    for (offset, byte) in line.bytes().enumerate() {
        if byte == b'|' {
            segments.push((segment_start, offset));
            segment_start = offset + 1;
        }
    }
    segments.push((segment_start, line.len()));
    let cells: Vec<(usize, usize)> = segments
        .into_iter()
        .filter_map(|(start, end)| {
            let raw = &line[start..end];
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return None;
            }
            let leading = raw.len() - raw.trim_start().len();
            let cell_start = line_start + start + leading;
            Some((cell_start, cell_start + trimmed.len()))
        })
        .collect();
    (cells.len() >= 2).then_some(TableRow { cells })
}

/// Whether `line` is a Markdown table delimiter row (`|---|:---:|`).
fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('|') {
        return false;
    }
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
    cells.len() >= 2 && cells.iter().all(|cell| is_table_separator_cell(cell))
}

fn is_table_separator_cell(cell: &str) -> bool {
    let cell = cell.strip_prefix(':').unwrap_or(cell);
    let cell = cell.strip_suffix(':').unwrap_or(cell);
    cell.len() >= 3 && cell.bytes().all(|byte| byte == b'-')
}

/// Rewrites one table row into the spoken row shape: the label is its own
/// sentence, values are separated by `;`, and the row ends with a stop.
///
/// The label/sentence split is load-bearing: without a sentence end before the
/// values, a Latin label (`TeraTTSv2; 82; 73; 25`) makes the numeric layer read
/// the following numbers as English (`эйти-ту`).
fn table_row_replacements(
    row: &TableRow,
    snapshot: &str,
    line_start: usize,
    line_content_end: usize,
    replacements: &mut Vec<(usize, usize, String)>,
) {
    let first_cell = row.cells[0];
    if line_start < first_cell.0 {
        replacements.push((line_start, first_cell.0, String::new()));
    }
    for index in 1..row.cells.len() {
        let separator = if index == 1 { ". " } else { "; " };
        replacements.push((
            row.cells[index - 1].1,
            row.cells[index].0,
            separator.to_string(),
        ));
    }

    let last_cell = row.cells.last().expect("at least two cells");
    let last_text = &snapshot[last_cell.0..last_cell.1];
    let last_has_end = last_text.chars().next_back().is_some_and(is_sentence_end);
    let stop = if last_has_end { "" } else { "." };
    if last_cell.1 < line_content_end || !last_has_end {
        replacements.push((last_cell.1, line_content_end, stop.to_string()));
    }

    // The label ends a sentence: a trailing colon/comma/semicolon would make
    // "label:. ", so drop it before the pipe becomes the full stop.
    let label_text = &snapshot[first_cell.0..first_cell.1];
    if label_text.ends_with([':', ';', ',']) {
        replacements.push((first_cell.1 - 1, first_cell.1, String::new()));
    }
}

/// Byte ranges of the text's lines: `(start, content_end, end)`, the content
/// range excluding the line break.
fn line_bounds(text: &str) -> Vec<(usize, usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        let content = line.trim_end_matches(['\r', '\n']);
        lines.push((start, start + content.len(), end));
        start = end;
    }
    lines
}

/// Rewrites every Markdown table in `tracked`: drops the delimiter row and
/// turns each row into its label plus its values.
pub(crate) fn normalize(tracked: &mut TrackedText) {
    if !tracked.text().contains('|') {
        return;
    }
    let snapshot = tracked.text().to_string();
    let lines = line_bounds(&snapshot);
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();
    let mut index = 1;
    while index < lines.len() {
        let (delimiter_start, delimiter_content_end, delimiter_end) = lines[index];
        if !is_table_separator(&snapshot[delimiter_start..delimiter_content_end]) {
            index += 1;
            continue;
        }
        let (header_start, header_content_end, _) = lines[index - 1];
        let Some(header) = table_row(header_start, &snapshot[header_start..header_content_end])
        else {
            index += 1;
            continue;
        };
        replacements.push((delimiter_start, delimiter_end, String::new()));
        table_row_replacements(
            &header,
            &snapshot,
            header_start,
            header_content_end,
            &mut replacements,
        );
        let mut next = index + 1;
        while next < lines.len() {
            let (row_start, row_content_end, row_end) = lines[next];
            let Some(row) = table_row(row_start, &snapshot[row_start..row_content_end]) else {
                // A delimiter row here starts no new table (the line above
                // already belongs to this one); drop it and keep reading rows.
                if is_table_separator(&snapshot[row_start..row_content_end]) {
                    replacements.push((row_start, row_end, String::new()));
                    next += 1;
                    continue;
                }
                break;
            };
            table_row_replacements(
                &row,
                &snapshot,
                row_start,
                row_content_end,
                &mut replacements,
            );
            next += 1;
        }
        index = next;
    }
    if !replacements.is_empty() {
        replacements.sort_unstable_by_key(|&(start, _, _)| start);
        tracked.replace_byte_ranges(replacements);
    }
}
