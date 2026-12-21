//! Bundle-gated checks of the shared contract that the conformance suite does
//! not cover.
//!
//! Set `GIGAEDGE_BUNDLE` to a verified bundle directory, otherwise the tests
//! are skipped (the CI runners do not carry the ~220 MB weights).

use std::path::PathBuf;
use std::time::Duration;

use gigaedge::Engine;
use tts_contract::TextReadability;
use tts_engine::{CancelToken, Error, StreamingEngine, SynthesisInput};
use tts_normalize::dictionary::{DictionaryEntry, UserDictionary};
use tts_normalize::pipeline::TTSPipeline;

fn bundle() -> Option<PathBuf> {
    let dir = std::env::var_os("GIGAEDGE_BUNDLE")?;
    let dir = PathBuf::from(dir);
    dir.join("manifest.json").is_file().then_some(dir)
}

#[test]
fn identity_and_pauses_come_from_the_engine_data() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let engine = Engine::load(&dir).expect("load");
    assert_eq!(engine.engine_id(), "gigaedge-tts");
    assert_eq!(StreamingEngine::sample_rate(&engine).get(), 24_000);
    assert!(!engine.voices().is_empty());
    assert!(engine.voices().iter().all(|voice| voice.language == "ru"));
    assert_eq!(engine.paragraph_pause(), Duration::from_millis(500));
}

#[test]
fn text_without_words_is_rejected() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let voice = engine.voices()[0].id.clone();
    let token = CancelToken::new();
    let mut calls = 0usize;
    let result = StreamingEngine::synthesize(
        &mut engine,
        &SynthesisInput::without_spans("!!!"),
        &voice,
        &token,
        &mut |_| calls += 1,
    );
    assert!(
        matches!(result, Err(Error::InvalidText(_))),
        "an unreadable text must fail validation, got {result:?}"
    );
    assert_eq!(calls, 0, "nothing may reach the sink");
}

#[test]
fn readability_accepts_user_stress_marks_before_every_vowel() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let engine = Engine::load(&dir).expect("load");
    let mut cases: Vec<String> = vec![
        "з+амок стоит".to_string(),
        "З+АМОК — К+ОТ".to_string(),
        "«З+АМОК» — к+от!".to_string(),
        "+амок".to_string(),
        "+Ёлка".to_string(),
        "з+амок и к+от".to_string(),
    ];
    for vowel in "аеёиоуыэюя".chars() {
        let upper = vowel.to_uppercase().to_string();
        cases.push(format!("м+{vowel}м"));
        cases.push(format!("+{vowel}м"));
        cases.push(format!("М+{upper}М"));
        cases.push(format!("+{upper}м"));
    }
    for case in cases {
        assert_eq!(
            StreamingEngine::text_readability(&engine, &case),
            TextReadability::Readable,
            "{case:?}"
        );
    }
}

#[test]
fn readability_reports_the_first_plus_that_is_not_a_stress_mark() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let engine = Engine::load(&dir).expect("load");
    let cases = [
        ("+", '+', 0),
        ("а + б", '+', 2),
        ("м+к", '+', 1),
        ("м+й", '+', 1),
        ("м+ь", '+', 1),
        ("молок+", '+', 5),
        ("к+от+", '+', 4),
        ("кот+.", '+', 3),
        ("кот+1", '+', 3),
        ("кот+a", '+', 3),
        ("з++амок", '+', 1),
        ("м+к+о", '+', 1),
        ("з+амок +", '+', 7),
        ("«з+»", '+', 2),
    ];
    for (text, character, char_index) in cases {
        assert_eq!(
            StreamingEngine::text_readability(&engine, text),
            TextReadability::Unreadable {
                character,
                char_index,
            },
            "{text:?}"
        );
    }
    assert_eq!(
        StreamingEngine::text_readability(&engine, "З+АМОК — 2"),
        TextReadability::Unreadable {
            character: '2',
            char_index: 9,
        }
    );
}

/// The reported source line with the user dictionary that produced `дор+ог`:
/// the mark reaches the normalized text and must not block the preview on
/// GigaEdge, whose stress stage consumes it.
#[test]
fn a_dictionary_stress_mark_does_not_block_the_preview() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let engine = Engine::load(&dir).expect("load");
    let mut dictionary = UserDictionary::default();
    dictionary.insert(DictionaryEntry::with_forms(
        "дорог",
        "дор+ог",
        ["дорога", "дороги"],
    ));
    let mut pipeline = TTSPipeline::new();
    pipeline.set_user_dictionary(dictionary);
    let normalized = pipeline
        .process_for_engine(
            "4. **Транспорт был колониальным по геометрии:** железные дороги шли от порта к шахте или плантации, а не между внутренними рынками. Трамваи появились примерно в десяти городах, автомобиль оставался игрушкой элиты.",
            &gigaedge::profile::PROFILE,
        )
        .text;
    assert!(normalized.contains("дор+ог"), "{normalized}");
    assert_eq!(
        StreamingEngine::text_readability(&engine, &normalized),
        TextReadability::Readable
    );
}

#[test]
fn every_vowel_dictionary_stress_mark_does_not_block_the_preview() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let engine = Engine::load(&dir).expect("load");
    let entries = [
        ("астра", "астр+а"),
        ("берег", "бер+ег"),
        ("ёлка", "+Ёлка"),
        ("игра", "+игра"),
        ("молоко", "молок+о"),
        ("сыр", "с+ыр"),
        ("это", "+это"),
        ("люди", "л+юди"),
        ("пять", "п+ять"),
        ("утро", "+утро"),
    ];
    let mut dictionary = UserDictionary::default();
    for &(from, to) in &entries {
        dictionary.insert(DictionaryEntry::new(from, to));
    }
    let mut pipeline = TTSPipeline::new();
    pipeline.set_user_dictionary(dictionary);
    let normalized = pipeline
        .process_for_engine(
            "Астра, берег, ёлка, игра, молоко, сыр, это, люди, пять, утро.",
            &gigaedge::profile::PROFILE,
        )
        .text;
    let lower = normalized.to_lowercase();
    for &(_, to) in &entries {
        let marked = to.to_lowercase();
        assert!(
            lower.contains(&marked),
            "{marked:?} missing from {normalized}"
        );
    }
    assert_eq!(lower.matches('+').count(), entries.len());
    assert_eq!(
        StreamingEngine::text_readability(&engine, &normalized),
        TextReadability::Readable
    );
}
