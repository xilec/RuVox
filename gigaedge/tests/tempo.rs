//! Speech-tempo regression: the normalizer plus the engine must not race
//! through a stretch of text.
//!
//! A listener hears the race as "galloping": syllables per second inside a run
//! far above the document's own pace. The fixtures are the reports that
//! prompted the check — a table-heavy answer (the table used to reach the model
//! as one punctuation-free run), a short status message whose first phrase
//! raced on the old per-sentence chunking mode, and a CTC paragraph whose
//! duration prediction collapsed to one frame per symbol.
//!
//! All three tests run the real pipeline: the text is normalized with the GigaEdge
//! profile and synthesized in the default voice, exactly as the app feeds the
//! engine. Skipped unless `GIGAEDGE_BUNDLE` points at a verified bundle.

use gigaedge::{Engine, Synthesis, WordTiming};
use tts_normalize::pipeline::TTSPipeline;

const QUALITY_TABLE: &str = include_str!("fixtures/tempo/quality-table.md");
const SPEECH_UI_STATUS: &str = include_str!("fixtures/tempo/speech-ui-status.md");
const COLLAPSED_DURATION: &str = include_str!("fixtures/tempo/collapsed-duration.md");

/// The table may not read faster than this. With the fixed speed label `2` and
/// chunk termination the fixture measures 4.78 vowels/s; the table used to
/// reach 8.2 before the table normalization.
const TABLE_MAX_RATE: f64 = 6.0;

/// A four-second voiced window may not read faster than this. With the fixed
/// speed label `2` and chunk termination the status fixture measures 6.98; the
/// old chunking mode reached 10.5 and the old `3..=4` clamp 6.95.
const WINDOW_MAX_RATE: f64 = 8.0;

/// The CTC paragraph may not read faster than this. The duration predictor
/// collapsed it to one frame per symbol until the engine retried with scaled
/// BERT conditioning.
const COLLAPSED_MAX_RATE: f64 = 8.0;

const VOWELS: &str = "аеёиоуыэюяАЕЁИОУЫЭЮЯ";

fn bundle() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("GIGAEDGE_BUNDLE")?;
    let dir = std::path::PathBuf::from(dir);
    dir.join("manifest.json").is_file().then_some(dir)
}

/// Normalizes with the GigaEdge profile, as the app feeds the engine.
fn normalize(text: &str) -> String {
    let mut pipeline = TTSPipeline::new();
    pipeline
        .process_for_engine(text, &gigaedge::profile::PROFILE)
        .text
}

/// Synthesizes `normalized` in the default voice.
fn synthesize(normalized: &str, dir: &std::path::Path) -> Synthesis {
    let mut engine = Engine::load(dir).expect("load the bundle");
    engine
        .synthesize(normalized, "voice_2", &|| false)
        .expect("synthesize")
}

/// Byte range of the normalized table block: the paragraph holding the header
/// and the rows, delimited by blank lines.
///
/// Selecting the words by their source range keeps the span anchored to the
/// table itself, not to a word that a transliteration change could rename.
fn table_block(normalized: &str) -> Option<(usize, usize)> {
    let header = normalized.find("Движок")?;
    let start = normalized[..header]
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let end = normalized[start..]
        .find("\n\n")
        .map_or(normalized.len(), |index| start + index);
    Some((start, end))
}

fn vowels(words: &[&WordTiming]) -> usize {
    words
        .iter()
        .map(|word| word.text.chars().filter(|ch| VOWELS.contains(*ch)).count())
        .sum()
}

/// Vowels per second over the span from the first word's start to the last
/// word's end — pauses inside the span count against the rate, as they do for
/// a listener.
fn span_rate(words: &[&WordTiming]) -> f64 {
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
fn max_window_rate(words: &[&WordTiming], window_ms: u32) -> f64 {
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
    let normalized = normalize(QUALITY_TABLE);
    let (table_start, table_end) =
        table_block(&normalized).expect("the table stays one paragraph after normalization");
    let synthesis = synthesize(&normalized, &dir);
    let table: Vec<&WordTiming> = synthesis
        .words
        .iter()
        .filter(|word| word.source.begin >= table_start && word.source.end() <= table_end)
        .collect();

    // The header and the six data rows.
    assert!(
        table.len() >= 25,
        "the span covers the header and the rows: {} words",
        table.len()
    );
    let rate = span_rate(&table);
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
    let normalized = normalize(SPEECH_UI_STATUS);
    let synthesis = synthesize(&normalized, &dir);
    let words: Vec<&WordTiming> = synthesis.words.iter().collect();
    assert!(
        words.len() > 100,
        "fixture narrates enough words: {}",
        words.len()
    );

    let rate = max_window_rate(&words, 4_000);
    assert!(
        rate <= WINDOW_MAX_RATE,
        "a four-second window reads at {rate:.2} vowels/s (max {WINDOW_MAX_RATE}); \
         the old chunking mode reached 10.5"
    );
}

#[test]
fn the_ctc_paragraph_does_not_collapse_to_one_frame_per_symbol() {
    let Some(dir) = bundle() else {
        eprintln!("skipping: GIGAEDGE_BUNDLE is not set");
        return;
    };
    let normalized = normalize(COLLAPSED_DURATION);
    let before_last_sentence = normalized
        .to_lowercase()
        .find("благодаря этому")
        .expect("the fixture keeps its final sentence");
    let synthesis = synthesize(&normalized, &dir);
    let words: Vec<&WordTiming> = synthesis
        .words
        .iter()
        .filter(|word| word.source.end() <= before_last_sentence)
        .collect();
    assert!(
        words.len() > 100,
        "the span covers the paragraph before its final sentence: {} words",
        words.len()
    );

    let rate = span_rate(&words);
    assert!(
        rate <= COLLAPSED_MAX_RATE,
        "the CTC paragraph reads at {rate:.2} vowels/s (max {COLLAPSED_MAX_RATE}); \
         the duration prediction used to collapse to one frame per symbol"
    );
}
