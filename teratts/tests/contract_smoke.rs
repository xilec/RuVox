//! Bundle-gated checks of the shared contract that the conformance suite does
//! not cover.
//!
//! Set `TERATTS_BUNDLE` to a verified bundle directory, otherwise the tests are
//! skipped (the CI runners do not carry the ~410 MB weights).

use std::path::PathBuf;
use std::time::Duration;

use teratts::Engine;
use tts_engine::{CancelToken, Error, StreamingEngine, SynthesisInput};

fn bundle() -> Option<PathBuf> {
    let dir = std::env::var_os("TERATTS_BUNDLE")?;
    let dir = PathBuf::from(dir);
    dir.join("manifest.json").is_file().then_some(dir)
}

#[test]
fn identity_and_pauses_come_from_the_engine_data() {
    let Some(dir) = bundle() else {
        eprintln!("TERATTS_BUNDLE is not set, skipping");
        return;
    };
    let engine = Engine::load(&dir).expect("load");
    assert_eq!(engine.engine_id(), "terattsv2-distilled");
    assert_eq!(StreamingEngine::sample_rate(&engine).get(), 44_100);
    assert_eq!(
        StreamingEngine::voices(&engine).len(),
        engine.manifest().voices.len()
    );
    assert_eq!(
        StreamingEngine::voices(&engine)[0].id,
        engine.manifest().voices[0].id
    );
    assert_eq!(
        StreamingEngine::voices(&engine)[0].language,
        engine.manifest().voices[0].language
    );
    assert_eq!(engine.paragraph_pause(), Duration::from_millis(250));
}

#[test]
fn wordless_text_is_rejected_before_audio() {
    let Some(dir) = bundle() else {
        eprintln!("TERATTS_BUNDLE is not set, skipping");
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
        "a wordless text must fail validation, got {result:?}"
    );
    assert_eq!(calls, 0, "nothing may reach the sink");
}
