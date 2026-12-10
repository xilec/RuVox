//! Edge-case tests (spec "Edge Cases" + "Speakers and Sample Rates"):
//! invalid inputs must fail with a typed error (`InvalidText` / `VoiceUnknown`)
//! before any inference runs.
//! Bundle-gated like the other integration tests.

use silero_native::Error;
use silero_native::SileroNative;
use silero_native::chunking::MAX_CHUNK_SIZE;

mod common;

fn engine() -> Option<SileroNative> {
    SileroNative::load(common::gated_bundle_dir()?, MAX_CHUNK_SIZE).ok()
}

#[test]
fn empty_and_whitespace_input_rejected() {
    let Some(engine) = engine() else { return };
    for text in ["", "   ", "\n\t "] {
        let err = engine
            .synthesize(text, "aidar", 24000)
            .expect_err("empty input must fail");
        assert!(
            matches!(err, Error::InvalidText(_)),
            "expected InvalidText for {text:?}, got {err}"
        );
    }
}

#[test]
fn unknown_speaker_rejected_before_inference() {
    let Some(engine) = engine() else { return };
    let err = engine
        .synthesize("привет", "unknown", 24000)
        .expect_err("unknown speaker must fail");
    match err {
        Error::VoiceUnknown { voice, available } => {
            assert_eq!(voice, "unknown");
            assert!(available.contains("aidar"), "available: {available}");
        }
        other => panic!("expected VoiceUnknown, got {other}"),
    }
}

#[test]
fn unsupported_sample_rate_rejected() {
    let Some(engine) = engine() else { return };
    let err = engine
        .synthesize("привет", "aidar", 16000)
        .expect_err("unsupported rate must fail");
    assert!(matches!(err, Error::InvalidText(_)), "got {err}");
}

#[test]
fn punctuation_only_input_rejected() {
    let Some(engine) = engine() else { return };
    let err = engine
        .synthesize("?!.,", "aidar", 24000)
        .expect_err("punctuation-only input must fail");
    assert!(matches!(err, Error::InvalidText(_)), "got {err}");
}

#[test]
fn markup_is_stripped_and_synthesized() {
    let Some(engine) = engine() else { return };
    let result = engine
        .synthesize("<speak>привет [[zzz]] мир</speak>", "aidar", 24000)
        .expect("markup input must synthesize after stripping");
    assert!(!result.wav.is_empty());
    assert!(result.duration_sec > 0.0);
    // Timestamps are computed over the markup-stripped text.
    let words: Vec<&str> = result.timestamps.iter().map(|t| t.word.as_str()).collect();
    assert_eq!(words, vec!["привет", "мир"]);
}

#[test]
fn multiline_text_synthesizes_without_gluing_words() {
    let Some(engine) = engine() else { return };
    // The pipeline keeps `\n\n` paragraph breaks; the engine must turn them
    // into word separators (ttsd `sanitize_for_silero` parity), not drop
    // them and glue the surrounding words into one.
    let result = engine
        .synthesize("строки\n\nновая", "aidar", 24000)
        .expect("multiline input must synthesize");
    assert!(!result.wav.is_empty());
    let words: Vec<&str> = result.timestamps.iter().map(|t| t.word.as_str()).collect();
    assert_eq!(words, vec!["строки", "новая"]);
}

#[test]
fn long_text_is_chunked_with_monotonic_timestamps() {
    let Some(engine) = engine() else { return };
    // 1000 chars > MAX_CHUNK_SIZE (900) → at least two chunks. The split
    // itself is pinned by unit + golden tests; here we check the end-to-end
    // contract: audio concatenated, timeline monotonic, duration summed.
    let text = "Это тест. ".repeat(100);
    assert!(text.chars().count() > silero_native::chunking::MAX_CHUNK_SIZE);
    let mut events = Vec::new();
    let result = engine
        .synthesize_with_progress(&text, "aidar", 24000, &mut |done, total| {
            events.push((done, total));
        })
        .expect("long text must synthesize in chunks");
    let total = events
        .first()
        .expect("progress must start before the first chunk")
        .1;
    assert!(total > 1, "the long text must produce several chunks");
    assert_eq!(events.first().copied(), Some((0, total)));
    assert_eq!(events.last().copied(), Some((total, total)));
    assert_eq!(
        events.len() as u64,
        total + 1,
        "every chunk must report exactly once: {events:?}"
    );
    assert!(
        events
            .windows(2)
            .all(|pair| pair[1].0 == pair[0].0 + 1 && pair[1].1 == total),
        "progress must advance by one with a stable total: {events:?}"
    );
    assert!(result.duration_sec > 0.0);
    assert!(result.timestamps.len() > 100);
    for pair in result.timestamps.windows(2) {
        assert!(
            pair[0].end <= pair[1].start + 1e-3,
            "timestamps must be monotonic: {:?}",
            pair
        );
    }
    let last_end = result.timestamps.last().map(|t| t.end).unwrap_or(0.0);
    assert!(
        last_end <= result.duration_sec + 1e-3,
        "last word must end within the total duration: {last_end} vs {}",
        result.duration_sec
    );
}

#[test]
fn a_failed_run_does_not_report_completion() {
    let Some(engine) = engine() else { return };
    let text = "Это тест. ".repeat(100);
    let mut events = Vec::new();
    let error = engine
        .synthesize_with_progress(&text, "unknown", 24000, &mut |done, total| {
            events.push((done, total));
        })
        .expect_err("an unknown speaker must fail");
    assert!(matches!(error, Error::VoiceUnknown { .. }), "got {error}");
    assert_eq!(events.len(), 1, "only the plan may be reported: {events:?}");
    assert_eq!(events[0].0, 0);
    assert!(events[0].1 > 1, "the long text must plan several chunks");
}
