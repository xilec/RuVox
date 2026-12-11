//! Speech-tempo regression: the normalizer plus the engine must not race
//! through a stretch of text.
//!
//! A listener hears the race as "galloping": syllables per second inside a run
//! far above the document's own pace. The two fixtures are the reports that
//! prompted the check — a table-heavy answer (the table used to reach the model
//! as one punctuation-free run) and a short status message whose first phrase
//! raced on the old per-sentence chunking mode.
//!
//! Both tests run the real pipeline: the text is normalized with the GigaEdge
//! profile and synthesized in the default voice, exactly as the app feeds the
//! engine. Skipped unless `GIGAEDGE_BUNDLE` points at a verified bundle.

use gigaedge::{Engine, Synthesis, WordTiming};
use tts_normalize::pipeline::TTSPipeline;

const QUALITY_TABLE: &str = include_str!("fixtures/tempo/quality-table.md");
const SPEECH_UI_STATUS: &str = include_str!("fixtures/tempo/speech-ui-status.md");

/// The table may not read faster than this. Prose in these fixtures sits
/// around 4–7 vowels/s; before the change the table reached 8.2.
const TABLE_MAX_RATE: f64 = 6.0;

/// A four-second voiced window may not read faster than this. The old chunking
/// mode reached 10.5 on the status fixture; the current mode stays below 7.0.
const WINDOW_MAX_RATE: f64 = 8.0;

const VOWELS: &str = "аеёиоуыэюяАЕЁИОУЫЭЮЯ";

fn bundle() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("GIGAEDGE_BUNDLE")?;
    let dir = std::path::PathBuf::from(dir);
    dir.join("manifest.json").is_file().then_some(dir)
}

/// Normalizes with the GigaEdge profile and synthesizes in the default voice.
fn synthesize(text: &str, dir: &std::path::Path) -> Synthesis {
    let mut pipeline = TTSPipeline::new();
    let normalized = pipeline
        .process_for_engine(text, &gigaedge::profile::PROFILE)
        .text;
    let mut engine = Engine::load(dir).expect("load the bundle");
    engine
        .synthesize(&normalized, "voice_2", &|| false)
        .expect("synthesize")
}

fn vowels(words: &[WordTiming]) -> usize {
    words
        .iter()
        .map(|word| word.text.chars().filter(|ch| VOWELS.contains(*ch)).count())
        .sum()
}

fn word_matches(word: &WordTiming, expected: &str) -> bool {
    word.text.to_lowercase() == expected
}

/// Vowels per second over the span from the first word's start to the last
/// word's end — pauses inside the span count against the rate, as they do for
/// a listener.
fn span_rate(words: &[WordTiming]) -> f64 {
    let span_ms = words
        .last()
        .expect("a non-empty span")
        .end_ms
        .saturating_sub(words[0].start_ms);
    assert!(span_ms > 0, "zero-length span");
    vowels(words) as f64 / (f64::from(span_ms) / 1000.0)
}

/// The highest rate of a window holding at least `window_ms` of voiced speech,
/// at any start word.
fn max_window_rate(words: &[WordTiming], window_ms: u32) -> f64 {
    let mut best = 0.0f64;
    for start in 0..words.len() {
        let mut end = start;
        let mut voiced_ms = 0u32;
        while end < words.len() && voiced_ms < window_ms {
            voiced_ms += words[end].end_ms.saturating_sub(words[end].start_ms);
            end += 1;
        }
        if voiced_ms < window_ms {
            break;
        }
        let window = &words[start..end];
        best = best.max(span_rate(window));
    }
    best
}

#[test]
fn the_quality_table_does_not_race() {
    let Some(dir) = bundle() else {
        eprintln!("skipping: GIGAEDGE_BUNDLE is not set");
        return;
    };
    let synthesis = synthesize(QUALITY_TABLE, &dir);
    let start = synthesis
        .words
        .iter()
        .position(|word| word_matches(word, "движок"))
        .expect("the table header is narrated");
    let end = start
        + synthesis.words[start..]
            .iter()
            .position(|word| word_matches(word, "квалити"))
            .expect("the paragraph after the table is narrated");

    // The header and the six data rows; the marker words themselves are
    // outside the table.
    let table = &synthesis.words[start..end];
    assert!(
        table.len() >= 25,
        "the span covers the header and the rows: {} words",
        table.len()
    );
    let rate = span_rate(table);
    assert!(
        rate <= TABLE_MAX_RATE,
        "the table reads at {rate:.2} vowels/s (max {TABLE_MAX_RATE}); \
         it reached 8.2 before the table normalization"
    );
}

#[test]
fn the_status_message_does_not_race() {
    let Some(dir) = bundle() else {
        eprintln!("skipping: GIGAEDGE_BUNDLE is not set");
        return;
    };
    let synthesis = synthesize(SPEECH_UI_STATUS, &dir);
    assert!(
        synthesis.words.len() > 100,
        "fixture narrates enough words: {}",
        synthesis.words.len()
    );

    let rate = max_window_rate(&synthesis.words, 4_000);
    assert!(
        rate <= WINDOW_MAX_RATE,
        "a four-second window reads at {rate:.2} vowels/s (max {WINDOW_MAX_RATE}); \
         the old chunking mode reached 10.5"
    );
}
