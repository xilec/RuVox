//! Bundle-gated end-to-end checks of the engine.
//!
//! Set `GIGAEDGE_BUNDLE` to a verified bundle directory, otherwise the test is
//! skipped (the CI runners do not carry the ~220 MB weights).

use gigaedge::{Engine, Error};

fn bundle() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("GIGAEDGE_BUNDLE")?;
    let dir = std::path::PathBuf::from(dir);
    dir.join("manifest.json").is_file().then_some(dir)
}

#[test]
fn synthesizes_russian_text_with_timings() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let text = "Всё началось с того, что я купил новый компьютер. Привет, мир!";
    let mut engine = Engine::load(&dir).expect("load");
    let synthesis = engine
        .synthesize(text, "voice_2", &|| false)
        .expect("synthesize");

    assert_eq!(synthesis.sample_rate, 24_000);
    assert!(
        synthesis.samples.len() > 24_000,
        "at least a second of audio"
    );
    let duration_ms = synthesis.duration_ms() as u32;
    assert!(
        (2_000..20_000).contains(&duration_ms),
        "duration {duration_ms} ms"
    );
    assert!(synthesis.samples.iter().all(|sample| sample.is_finite()));
    assert!(synthesis.samples.iter().any(|sample| sample.abs() > 0.01));

    assert!(
        synthesis.words.len() >= 10,
        "words: {}",
        synthesis.words.len()
    );
    let mut previous = 0u32;
    for word in &synthesis.words {
        assert!(
            word.start_ms >= previous,
            "{} starts before the previous word ends",
            word.text
        );
        assert!(
            word.end_ms >= word.start_ms,
            "{} ends before it starts",
            word.text
        );
        assert!(
            word.end_ms <= duration_ms + 50,
            "{} outlives the audio",
            word.text
        );
        assert_eq!(
            &text[word.source.begin..word.source.end()],
            word.text,
            "the source range names the word"
        );
        previous = word.end_ms;
    }
    let last = synthesis.words.last().expect("words");
    assert!(
        (duration_ms - last.end_ms) < 100,
        "the last word ends at {} of {duration_ms} ms",
        last.end_ms
    );
}

#[test]
fn cancels_and_stays_usable() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let cancelled = engine.synthesize("Привет, мир!", "voice_2", &|| true);
    assert!(matches!(cancelled, Err(Error::Cancelled)));

    let synthesis = engine
        .synthesize("Привет, мир!", "voice_1", &|| false)
        .expect("the engine survives a cancellation");
    assert!(!synthesis.samples.is_empty());
    assert_eq!(synthesis.sample_rate, 24_000);
}

#[test]
fn rejects_an_unknown_voice() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    match engine.synthesize("Привет", "nobody", &|| false) {
        Err(Error::VoiceUnknown { voice, available }) => {
            assert_eq!(voice, "nobody");
            assert!(available.contains("voice_1"));
        }
        other => panic!("expected VoiceUnknown, got {other:?}"),
    }
}

#[test]
fn a_paragraph_pause_shifts_the_next_paragraph() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let synthesis = engine
        .synthesize("Раз.\n\nПривет.", "voice_2", &|| false)
        .expect("synthesize");
    let first = synthesis
        .words
        .iter()
        .find(|word| word.text == "Раз")
        .expect("Раз");
    let second = synthesis
        .words
        .iter()
        .find(|word| word.text == "Привет")
        .expect("Привет");
    assert!(
        second.start_ms >= first.end_ms + 400,
        "{} -> {}, no paragraph pause between",
        first.end_ms,
        second.start_ms
    );
}

#[test]
fn a_crlf_soft_wrap_is_not_a_paragraph_pause() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let synthesis = engine
        .synthesize("Раз\r\nПривет.", "voice_2", &|| false)
        .expect("synthesize");
    let first = synthesis
        .words
        .iter()
        .find(|word| word.text == "Раз")
        .expect("Раз");
    let second = synthesis
        .words
        .iter()
        .find(|word| word.text == "Привет")
        .expect("Привет");
    assert!(
        second.start_ms < first.end_ms + 400,
        "{} -> {}, a soft CRLF wrap became a paragraph pause",
        first.end_ms,
        second.start_ms
    );
}

#[test]
fn source_ranges_survive_the_formatting() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let text = "Привет — «мир»!\n\nВторой абзац.";
    let mut engine = Engine::load(&dir).expect("load");
    let synthesis = engine
        .synthesize(text, "voice_2", &|| false)
        .expect("synthesize");
    assert!(synthesis.words.len() >= 2);
    for word in &synthesis.words {
        assert_eq!(&text[word.source.begin..word.source.end()], word.text);
    }
}

#[test]
fn a_user_stress_mark_is_not_part_of_the_word() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let synthesis = engine
        .synthesize("з+амок стоит", "voice_2", &|| false)
        .expect("synthesize");
    let first = synthesis.words.first().expect("words");
    assert_eq!(first.text, "замок");
    assert!(!synthesis.words.iter().any(|word| word.text.contains('+')));
}

#[test]
fn a_long_paragraph_is_chunked_below_the_model_limit() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let text = "Это длинный абзац для проверки предела модели. ".repeat(20);
    assert!(text.chars().count() > gigaedge::MAX_PARAGRAPH_CHARS);
    let synthesis = engine
        .synthesize(&text, "voice_2", &|| false)
        .expect("a long paragraph must be chunked, not rejected");
    assert!(synthesis.samples.len() > 24_000);
    assert!(!synthesis.words.is_empty());
}

#[test]
fn zero_noise_makes_the_same_text_bit_identical() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let text = "Привет, мир! Это проверка устойчивости.";
    let first = engine
        .synthesize(text, "voice_2", &|| false)
        .expect("first");
    let second = engine
        .synthesize(text, "voice_2", &|| false)
        .expect("second");
    assert_eq!(first.samples, second.samples);
    assert_eq!(first.words.len(), second.words.len());
}

#[test]
fn a_punctuation_heavy_paragraph_stays_below_the_model_limit() {
    let Some(dir) = bundle() else {
        eprintln!("GIGAEDGE_BUNDLE is not set, skipping");
        return;
    };
    let mut engine = Engine::load(&dir).expect("load");
    let text = "а. ".repeat(233);
    let chars = text.chars().count();
    assert!(
        chars <= gigaedge::MAX_PARAGRAPH_CHARS,
        "the raw budget must not be what splits this probe"
    );
    let marked: usize = text
        .chars()
        .map(|symbol| {
            1 + usize::from(matches!(
                symbol,
                '.' | ',' | ';' | ':' | '?' | '!' | ')' | '-'
            ))
        })
        .sum();
    assert!(
        marked > 650,
        "the marked budget must be what splits this probe"
    );
    let synthesis = engine
        .synthesize(&text, "voice_2", &|| false)
        .expect("punctuation-heavy paragraph must be split before the symbol limit");
    assert!(!synthesis.samples.is_empty());
}
