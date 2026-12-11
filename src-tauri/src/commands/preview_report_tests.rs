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
