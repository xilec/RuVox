#![cfg(not(debug_assertions))]
//! Performance regression lock for the normalization pipeline (openspec
//! change `fix-pipeline-quadratic`).
//!
//! The file compiles away in debug (`#![cfg(not(debug_assertions))]`): a
//! wall-time budget in a debug build measured the runner's load, not the
//! pipeline (1 MB took 12-33 s in debug against ~2 s in release). CI runs
//! `cargo test -p tts-normalize --release --test perf`.
//!
//! Pre-fix `TrackedText` was O(M·n + M²): ~2 s at 256 KB and ~28 s at 1 MB
//! of dense markup in release, minutes in debug. The reworked batch apply
//! normalizes 1 MB in ~2 s in release on a dev machine, so the budgets below
//! sit well above the measured pass while a quadratic implementation blows
//! straight through them. The 10 s budget matches the text-pipeline scenario
//! "Large replacement-heavy input normalizes within budget".

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tts_normalize::pipeline::TTSPipeline;

/// Serializes the timing tests: `cargo test` runs tests of one binary in
/// parallel threads, which would skew wall-time measurements.
static PERF_LOCK: Mutex<()> = Mutex::new(());

/// One dense, replacement-heavy HTML fragment: nested tags, attributes, a
/// URL with an entity, Cyrillic text mixed with Latin identifiers and a
/// version string.
const HTML_UNIT: &str = concat!(
    "<div class=\"container content-block user-card\" id=\"card-1234\" data-user-id=\"5678\">",
    "<a href=\"https://example.com/users/profile?id=5678&amp;tab=settings\">",
    "<span class=\"username\">Иван Петров</span>",
    "<img src=\"https://cdn.example.com/images/avatar_256x256.png\" alt=\"Аватар\">",
    "</a><p class=\"description\">Текст &amp; данные, версия v2.3.1.</p></div>\n"
);

fn dense_markup(target_bytes: usize) -> String {
    let mut s = String::with_capacity(target_bytes + HTML_UNIT.len());
    while s.len() < target_bytes {
        s.push_str(HTML_UNIT);
    }
    s
}

/// Spec scenario "Large replacement-heavy input normalizes within budget".
#[test]
fn dense_markup_1mb_normalizes_within_budget() {
    let _guard = PERF_LOCK
        .lock()
        .expect("perf test serialization lock poisoned");
    let mut pipeline = TTSPipeline::new();
    let input = dense_markup(1_000_000);

    let start = Instant::now();
    let (normalized, mapping) = pipeline.process_with_char_mapping(&input);
    let elapsed = start.elapsed();

    assert!(
        elapsed < Duration::from_secs(10),
        "1 MB dense markup normalized in {elapsed:?}, budget is 10 s"
    );
    assert_eq!(
        mapping.char_map.len(),
        normalized.chars().count(),
        "char_map length must equal the transformed codepoint count"
    );
}

/// A 128 KB run of bare integers: every one is a candidate for the English
/// context, so an unbounded neighbour scan would make the layer quadratic.
#[test]
fn integer_run_128kb_normalizes_within_budget() {
    let _guard = PERF_LOCK
        .lock()
        .expect("perf test serialization lock poisoned");
    let mut pipeline = TTSPipeline::new();
    let mut input = String::with_capacity(128_064);
    while input.len() < 128_000 {
        input.push_str("7 42 913 ");
    }

    let start = Instant::now();
    let _ = pipeline.process_with_char_mapping(&input);
    let elapsed = start.elapsed();

    assert!(
        elapsed < Duration::from_secs(10),
        "128 KB integer run normalized in {elapsed:?}, budget is 10 s"
    );
}

/// A Cyrillic dictionary entry adds one candidate scan over Cyrillic words.
/// The input is a quarter of the main case so the suite does not pay a second
/// full-size debug pass, but a quadratic scan still blows the budget.
#[test]
fn cyrillic_dictionary_entry_keeps_the_quarter_size_budget() {
    let _guard = PERF_LOCK
        .lock()
        .expect("perf test serialization lock poisoned");
    let mut pipeline = TTSPipeline::new();
    let mut dict = tts_normalize::dictionary::UserDictionary::default();
    dict.insert(tts_normalize::dictionary::DictionaryEntry::with_forms(
        "замок",
        "зам+ок",
        ["замка"],
    ));
    pipeline.set_user_dictionary(dict);
    let input = dense_markup(256_000);

    let start = Instant::now();
    let _ = pipeline.process_with_char_mapping(&input);
    let elapsed = start.elapsed();

    assert!(
        elapsed < Duration::from_secs(10),
        "256 KB with a Cyrillic dictionary entry normalized in {elapsed:?}, budget is 10 s"
    );
}

/// Spec scenario "Doubling the input scales near-linearly".

#[test]
fn dense_markup_scaling_is_near_linear() {
    let _guard = PERF_LOCK
        .lock()
        .expect("perf test serialization lock poisoned");
    let mut pipeline = TTSPipeline::new();
    let input_n = dense_markup(128_000);
    let input_2n = dense_markup(256_000);

    let start = Instant::now();
    let _ = pipeline.process_with_char_mapping(&input_n);
    let time_n = start.elapsed();

    let start = Instant::now();
    let _ = pipeline.process_with_char_mapping(&input_2n);
    let time_2n = start.elapsed();

    // A quadratic implementation grows ~4x or worse per doubling; near-linear
    // stays close to 2x, so the 4x threshold separates the two with margin.
    assert!(
        time_2n < time_n * 4,
        "time(2n)={time_2n:?} must be < 4x time(n)={time_n:?}"
    );
}

/// A Markdown list run exercises the structural marker passes. Every marker
/// overlaps a collapsed whitespace entry, so a per-match scan of the whole
/// text would make the pass quadratic.
#[test]
fn markdown_list_128kb_normalizes_within_budget() {
    let _guard = PERF_LOCK
        .lock()
        .expect("perf test serialization lock poisoned");
    let mut pipeline = TTSPipeline::new();
    let mut input = String::with_capacity(128_064);
    while input.len() < 128_000 {
        input.push_str("    1.  Пункт списка\n    2.  Второй пункт\n\n");
    }

    let start = Instant::now();
    let _ = pipeline.process_with_char_mapping(&input);
    let elapsed = start.elapsed();

    assert!(
        elapsed < Duration::from_secs(10),
        "128 KB Markdown list normalized in {elapsed:?}, budget is 10 s"
    );
}
