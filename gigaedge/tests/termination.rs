//! Regression: the duration model compresses a chunk that has no
//! sentence-final mark.
//!
//! A paragraph chunk cut at `;` or at the character budget used to reach the
//! acoustic stage without a terminal `.`, `!` or `?`; the model then read the
//! whole utterance several times faster (a 500 ms word became 299 ms). The
//! engine now terminates every chunk before the acoustic stage, so the same
//! text must keep its pace whether or not the source ends with a mark.
//!
//! Skipped unless `GIGAEDGE_BUNDLE` points at a verified bundle.

use std::path::{Path, PathBuf};

use gigaedge::{Engine, Synthesis};

const TEXT: &str = "Метрика усреднена по двум лучшим голосам, и разброс по голосам \
                    большой: у пайпер ирина ноль точка шестьдесят два против руслан ноль \
                    точка десять";

fn bundle() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("GIGAEDGE_BUNDLE")?);
    dir.join("manifest.json").is_file().then_some(dir)
}

fn synthesize(engine: &mut Engine, text: &str) -> Synthesis {
    engine
        .synthesize(text, "voice_2", &|| false)
        .expect("synthesize")
}

/// The word text and its byte range in the normalized text, in order.
fn words(synthesis: &Synthesis) -> Vec<(String, usize, usize)> {
    synthesis
        .words
        .iter()
        .map(|timing| {
            (
                timing.text.clone(),
                timing.source.begin,
                timing.source.end(),
            )
        })
        .collect()
}

fn word_ms(synthesis: &Synthesis, word: &str) -> u32 {
    let timing = synthesis
        .words
        .iter()
        .find(|timing| timing.text.eq_ignore_ascii_case(word))
        .unwrap_or_else(|| panic!("no {word} in the synthesis"));
    timing.end_ms - timing.start_ms
}

fn assert_same_pace(engine: &mut Engine, unterminated: &str, terminated: &str) {
    let open = synthesize(engine, unterminated);
    let closed = synthesize(engine, terminated);
    let open_ms = word_ms(&open, "усреднена");
    let closed_ms = word_ms(&closed, "усреднена");
    let ratio = f64::from(open_ms) / f64::from(closed_ms);
    assert_eq!(
        words(&open),
        words(&closed),
        "termination must not move the word texts or their source ranges"
    );
    assert!(
        ratio > 0.8,
        "{unterminated:?} reads {open_ms} ms vs {closed_ms} ms for the terminated text \
         (ratio {ratio:.2}); the chunk was not terminated before the acoustic stage"
    );
}

#[test]
fn a_chunk_without_a_terminal_mark_keeps_the_pace() {
    let Some(dir) = bundle() else {
        eprintln!("no bundle, skipping");
        return;
    };
    let mut engine = Engine::load(Path::new(&dir)).expect("load the bundle");
    assert_same_pace(&mut engine, TEXT, &format!("{TEXT}."));
    assert_same_pace(&mut engine, &format!("{TEXT};"), &format!("{TEXT}."));
    assert_same_pace(&mut engine, &format!("{TEXT}\""), &format!("{TEXT}.\""));
}
