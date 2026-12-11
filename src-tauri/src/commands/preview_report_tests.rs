//! Tests for the preview report path: locating an unreadable character in the
//! source text and dumping the source for an issue attachment.

use super::*;

fn identity_mapping(text: &str) -> CharMapping {
    CharMapping {
        original: text.to_string(),
        transformed: text.to_string(),
        char_map: (0..text.chars().count()).map(|i| (i, i + 1)).collect(),
    }
}

#[test]
fn locates_the_character_in_its_source_line() {
    let text = "первая строка\nфит|квалити\n";
    let mapping = identity_mapping(text);
    let char_index = text.chars().position(|c| c == '|').unwrap();

    let found = unreadable_character(&mapping, "teratts", '|', char_index);

    assert_eq!(found.character, "|");
    assert_eq!(found.codepoint, 124);
    assert_eq!(found.char_index, char_index);
    assert_eq!(found.source_line, 2);
    assert_eq!(found.source_column, 4);
    assert_eq!(found.source_snippet, "фит|квалити");
}

#[test]
fn maps_through_an_inserted_prefix() {
    // The pipeline spoke a fragment before the character, so the character
    // sits later in the normalized text than in the source.
    let mapping = CharMapping {
        original: "|".to_string(),
        transformed: "икс |".to_string(),
        char_map: vec![(0, 0), (0, 0), (0, 0), (0, 0), (0, 1)],
    };
    let char_index = mapping.transformed.chars().position(|c| c == '|').unwrap();

    let found = unreadable_character(&mapping, "teratts", '|', char_index);

    assert_eq!(found.source_line, 1);
    assert_eq!(found.source_column, 1);
    assert_eq!(found.source_snippet, "|");
}

#[test]
fn dumps_the_source_verbatim_under_a_timestamped_name() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("bug-reports");

    let path = write_preview_source(&dir, "фит|квалити").unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "фит|квалити");
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(name.ends_with(".txt"), "{name}");
    // `<YYYY-MM-DDTHH-MM-SS>.txt` — 19 timestamp characters plus `.txt`.
    assert_eq!(name.chars().count(), 23, "{name}");
    assert_eq!(&name[4..5], "-", "{name}");
    assert_eq!(path.parent().unwrap(), dir);
}

#[test]
fn readable_and_unknown_answers_produce_no_report() {
    let mapping = identity_mapping("привет");
    assert_eq!(
        unreadable_from(&mapping, "teratts", TextReadability::Readable),
        None
    );
    assert_eq!(
        unreadable_from(&mapping, "teratts", TextReadability::Unknown),
        None
    );
}

#[test]
fn unreadable_answer_produces_the_report() {
    let mapping = identity_mapping("привет | мир");
    let found = unreadable_from(
        &mapping,
        "teratts",
        TextReadability::Unreadable {
            character: '|',
            char_index: 7,
        },
    )
    .expect("unreadable answer is reported");

    assert_eq!(found.character, "|");
    assert_eq!(found.source_column, 8);
    assert_eq!(found.engine, "teratts");
}

#[test]
fn long_source_lines_are_cut_around_the_column() {
    let line = format!("{}|{}", "a".repeat(300), "b".repeat(300));
    let snippet = excerpt(&line, 301);

    assert!(snippet.chars().count() <= SNIPPET_LIMIT + 2, "{snippet}");
    assert!(snippet.starts_with('…'), "{snippet}");
    assert!(snippet.ends_with('…'), "{snippet}");
    // The reported column stays inside the window: 100 characters before it,
    // and only the ellipsis precedes that window.
    assert_eq!(snippet.chars().nth(1 + 100), Some('|'), "{snippet}");
}

#[test]
fn a_second_dump_in_the_same_second_gets_its_own_name() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("bug-reports");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("2026-01-01T00-00-00.txt"), "first").unwrap();

    let path = write_new_report(&dir, "2026-01-01T00-00-00", "second").unwrap();

    assert_eq!(
        path.file_name().unwrap().to_str().unwrap(),
        "2026-01-01T00-00-00-1.txt"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
    assert_eq!(
        std::fs::read_to_string(dir.join("2026-01-01T00-00-00.txt")).unwrap(),
        "first"
    );
}

#[test]
fn a_failing_dump_reports_the_io_error() {
    let root = tempfile::tempdir().unwrap();
    // A file where the directory should be: `create_dir_all` must fail.
    let not_a_dir = root.path().join("bug-reports");
    std::fs::write(&not_a_dir, "occupied").unwrap();

    let err = write_preview_source(&not_a_dir, "text").expect_err("not a directory");

    assert!(
        matches!(
            err.kind(),
            std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::NotADirectory
        ),
        "unexpected kind: {:?}",
        err.kind()
    );
}
