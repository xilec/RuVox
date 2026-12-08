//! The shared data-table reader of the text stage.
//!
//! Tables are UTF-8 lines of tab-separated fields; empty lines and lines
//! starting with `#` are skipped. Errors name the file and the 1-based line.

use std::fmt::Display;

use crate::error::Error;

/// One data row of a table.
pub(crate) struct Row<'a> {
    /// 1-based line number in the file.
    pub line: usize,
    pub fields: Vec<&'a str>,
}

/// Split `text` at `separator`; the empty string yields one empty part.
pub(crate) fn split(text: &str, separator: char) -> Vec<&str> {
    text.split(separator).collect()
}

/// Parse the rows of a table.
pub(crate) fn read_table(data: &str) -> Vec<Row<'_>> {
    let mut rows = Vec::new();
    for (index, mut text) in data.split('\n').enumerate() {
        if let Some(stripped) = text.strip_suffix('\r') {
            text = stripped;
        }
        if !text.is_empty() && !text.starts_with('#') {
            rows.push(Row {
                line: index + 1,
                fields: split(text, '\t'),
            });
        }
    }
    rows
}

/// A `BundleCorrupt` error of a table line.
pub(crate) fn table_error(name: &str, line: usize, what: impl Display) -> Error {
    Error::BundleCorrupt(format!("{name}:{line}: {what}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_empty_lines_are_skipped() {
        let rows = read_table("# comment\n\nа\tб\r\nв\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].line, 3);
        assert_eq!(rows[0].fields, vec!["а", "б"]);
        assert_eq!(rows[1].fields, vec!["в"]);
    }

    #[test]
    fn empty_fields_are_kept() {
        assert_eq!(split("а\t\tб", '\t'), vec!["а", "", "б"]);
        assert_eq!(split("", ','), vec![""]);
    }
}
