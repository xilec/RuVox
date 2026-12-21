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
fn readability_accepts_a_user_stress_mark_before_a_vowel() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let engine = Engine::load(&dir).expect("load");
    assert_eq!(
        StreamingEngine::text_readability(&engine, "з+амок стоит"),
        TextReadability::Readable
    );
    assert_eq!(
        StreamingEngine::text_readability(&engine, "а + б"),
        TextReadability::Unreadable {
            character: '+',
            char_index: 2,
        }
    );
}

/// A dictionary stress mark reaches the normalized text and must not block
/// the preview on GigaEdge, whose stress stage consumes it.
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
        .process_for_engine("железные дороги шли от порта", &gigaedge::profile::PROFILE)
        .text;
    assert!(normalized.contains("дор+ог"), "{normalized}");
    assert_eq!(
        StreamingEngine::text_readability(&engine, &normalized),
        TextReadability::Readable
    );
}
