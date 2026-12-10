//! Named timed rules T1–T4 over the optional [`TimedEngine`] extension.
//!
//! They probe what a host needs for highlighting: word shape and codepoint
//! ranges, audio parity with the plain path, cancellation, and chunk progress.

use crate::TimedEngine;
use crate::conformance::report::{Failure, Report};
use crate::conformance::support::{Captured, EMPTY, SHORT, first_voice, long_text};
use crate::error::Error;
use crate::types::{CancelToken, Summary, SynthesisInput, TimedWord};

/// Result of one timed call, with everything a rule can assert.
struct TimedCall {
    audio: Captured,
    words: Vec<TimedWord>,
    progress: Vec<(u64, u64)>,
    result: Result<Summary, Error>,
}

fn run_timed<E: TimedEngine>(
    engine: &mut E,
    text: &str,
    voice: &str,
    cancel: &CancelToken,
) -> TimedCall {
    let mut audio = Captured::default();
    let mut words = Vec::new();
    let mut progress = Vec::new();
    let result = {
        let mut sink = |chunk: &[f32]| audio.push(chunk);
        let mut report_progress = |done: u64, total: u64| {
            progress.push((done, total));
        };
        engine.synthesize_timed(
            &SynthesisInput::without_spans(text),
            voice,
            cancel,
            &mut sink,
            &mut words,
            &mut report_progress,
        )
    };
    TimedCall {
        audio,
        words,
        progress,
        result,
    }
}

fn duration(summary: &Summary) -> f64 {
    summary.samples as f64 / summary.sample_rate.get() as f64
}

/// T1: word shape, ordering and codepoint ranges.
pub fn t1_word_shape_and_codepoints<E: TimedEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("T1", "word shape and codepoints");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("short text words", check_words(engine, SHORT, &voice));
    report.scenario("multibyte word ranges", check_codepoints(engine, &voice));
    report.finish()
}

fn check_words<E: TimedEngine>(engine: &mut E, text: &str, voice: &str) -> Result<(), Failure> {
    let call = run_timed(engine, text, voice, &CancelToken::new());
    let summary = call.result.map_err(|error| {
        Failure::new(
            format!("timed call failed: {error}"),
            "a valid request returns a Summary",
            "route the timed path through the streaming synthesis loop",
        )
    })?;
    if call.words.is_empty() {
        return Err(Failure::new(
            "no words were reported",
            "at least one word for a short Russian sentence",
            "fill the words buffer from the same timeline as the buffered path",
        ));
    }
    let limit = duration(&summary) + 0.05;
    let mut previous_end = 0.0;
    for word in &call.words {
        if word.word.is_empty() {
            return Err(Failure::new(
                "an empty word string",
                "a non-empty spelling for every word",
                "build words from source text, not from prepared acoustic input",
            ));
        }
        if !word.start.is_finite() || !word.end.is_finite() || word.end <= word.start {
            return Err(Failure::new(
                format!(
                    "word {:?} has times {}..{}",
                    word.word, word.start, word.end
                ),
                "finite times with end greater than start",
                "scale the duration predictor output before emitting words",
            ));
        }
        if word.start < previous_end - 1e-6 || word.end > limit {
            return Err(Failure::new(
                format!(
                    "word {:?} has times {}..{}, limit {limit}",
                    word.word, word.start, word.end
                ),
                "monotonic words that end inside the audio",
                "keep the word timeline inside the chunk's audio range",
            ));
        }
        if word.start_char >= word.end_char || word.end_char > text.chars().count() {
            return Err(Failure::new(
                format!(
                    "word {:?} has codepoints {}..{}",
                    word.word, word.start_char, word.end_char
                ),
                "a non-empty codepoint range inside the input text",
                "use char indices, not UTF-8 byte offsets",
            ));
        }
        previous_end = word.end;
    }
    Ok(())
}

fn check_codepoints<E: TimedEngine>(engine: &mut E, voice: &str) -> Result<(), Failure> {
    const TEXT: &str = "ёж мир";
    let call = run_timed(engine, TEXT, voice, &CancelToken::new());
    call.result.map_err(|error| {
        Failure::new(
            format!("timed call failed: {error}"),
            "multibyte text synthesizes",
            "avoid byte-length assumptions in the text frontend",
        )
    })?;
    for word in &call.words {
        let spelling: String = TEXT
            .chars()
            .skip(word.start_char)
            .take(word.end_char - word.start_char)
            .collect();
        if spelling != word.word {
            return Err(Failure::new(
                format!(
                    "word {:?} maps to codepoints {}..{} = {:?}",
                    word.word, word.start_char, word.end_char, spelling
                ),
                "codepoint ranges that select the word from the input text",
                "convert source byte ranges to char indices before filling words",
            ));
        }
    }
    if call.words.is_empty() {
        return Err(Failure::new(
            "no words for multibyte text",
            "at least one word anchored to the input text",
            "keep multibyte words in the timing map",
        ));
    }
    Ok(())
}

/// T2: the timed call's audio matches the plain streaming path.
pub fn t2_audio_parity<E: TimedEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("T2", "audio parity with streaming");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("same request", check_parity(engine, &voice));
    report.finish()
}

fn check_parity<E: TimedEngine>(engine: &mut E, voice: &str) -> Result<(), Failure> {
    let plain =
        crate::conformance::support::synthesize(engine, SHORT, &[], voice, &CancelToken::new());
    let timed = run_timed(engine, SHORT, voice, &CancelToken::new());
    let plain_summary = plain.1.map_err(|error| {
        Failure::new(
            format!("plain call failed: {error}"),
            "both paths accept the same request",
            "keep validation identical between the traits",
        )
    })?;
    let timed_summary = timed.result.map_err(|error| {
        Failure::new(
            format!("timed call failed: {error}"),
            "both paths accept the same request",
            "route the timed path through the streaming synthesis loop",
        )
    })?;
    // Both paths drive the same loop, but a model's duration predictor can
    // vary between identical runs (GigaEdge's final chunk varied in local
    // bundle runs). Compare the call pattern and total magnitude, not bytes.
    let plain_samples = plain.0.samples.len();
    let timed_samples = timed.audio.samples.len();
    let prefix_len = plain.0.calls.len().saturating_sub(1);
    let same_prefix = plain.0.calls.len() == timed.audio.calls.len()
        && plain
            .0
            .calls
            .iter()
            .zip(&timed.audio.calls)
            .take(prefix_len)
            .all(|(plain, timed)| plain == timed);
    if plain_summary.sample_rate != timed_summary.sample_rate
        || plain_samples == 0
        || !same_prefix
        || (plain_samples as f64 - timed_samples as f64).abs() > plain_samples as f64 * 0.1
    {
        return Err(Failure::new(
            format!(
                "plain {:?} calls / {} samples at {}, timed {:?} calls / {} samples at {}",
                plain.0.calls,
                plain_samples,
                plain_summary.sample_rate,
                timed.audio.calls,
                timed_samples,
                timed_summary.sample_rate
            ),
            "the same rate and call pattern with total samples within 10%",
            "make both traits call the same synthesis loop",
        ));
    }
    Ok(())
}

/// T3: cancellation stops words, audio and progress.
pub fn t3_cancellation<E: TimedEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("T3", "cancellation");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("cancel before start", check_cancel_before(engine, &voice));
    report.scenario("cancel from sink", check_cancel_mid(engine, &voice));
    report.scenario("reuse after cancel", check_reuse(engine, &voice));
    report.scenario("validation before output", check_validation(engine, &voice));
    report.finish()
}

fn check_cancel_before<E: TimedEngine>(engine: &mut E, voice: &str) -> Result<(), Failure> {
    let cancel = CancelToken::new();
    cancel.cancel();
    let call = run_timed(engine, SHORT, voice, &cancel);
    if !matches!(call.result, Err(Error::Cancelled)) {
        return Err(Failure::new(
            format!(
                "result was {:?}",
                call.result.map(|summary| summary.samples)
            ),
            "Error::Cancelled before any work",
            "poll the token before validation-complete audio and words",
        ));
    }
    if !call.audio.calls.is_empty() || !call.words.is_empty() || !call.progress.is_empty() {
        return Err(Failure::new(
            format!(
                "{} sink calls, {} words, {} progress reports",
                call.audio.calls.len(),
                call.words.len(),
                call.progress.len()
            ),
            "no output after pre-cancellation",
            "check the token before the first emit",
        ));
    }
    Ok(())
}

fn check_cancel_mid<E: TimedEngine>(engine: &mut E, voice: &str) -> Result<(), Failure> {
    let cancel = CancelToken::new();
    let mut audio = Captured::default();
    let mut words = Vec::new();
    let mut late_progress = 0;
    let token = cancel.clone();
    let result = {
        let mut sink = |chunk: &[f32]| {
            audio.push(chunk);
            token.cancel();
        };
        let mut progress = |_: u64, _: u64| {
            if token.is_cancelled() {
                late_progress += 1;
            }
        };
        engine.synthesize_timed(
            &SynthesisInput::without_spans(SHORT),
            voice,
            &cancel,
            &mut sink,
            &mut words,
            &mut progress,
        )
    };
    if !matches!(result, Err(Error::Cancelled)) {
        return Err(Failure::new(
            format!("result was {:?}", result.map(|summary| summary.samples)),
            "Error::Cancelled when the sink cancels",
            "poll the token after every sink call",
        ));
    }
    if !words.is_empty() {
        return Err(Failure::new(
            format!("{} words were appended before cancellation", words.len()),
            "no words after the token was cancelled",
            "fill the word buffer only for completed chunks",
        ));
    }
    if audio.calls.len() > 1 || late_progress > 0 {
        return Err(Failure::new(
            format!(
                "{} sink calls, {late_progress} late progress reports",
                audio.calls.len()
            ),
            "no emit or progress after the cancel",
            "check the token before each chunk and progress report",
        ));
    }
    Ok(())
}

fn check_reuse<E: TimedEngine>(engine: &mut E, voice: &str) -> Result<(), Failure> {
    let cancel = CancelToken::new();
    cancel.cancel();
    let _ = run_timed(engine, SHORT, voice, &cancel);
    let call = run_timed(engine, SHORT, voice, &CancelToken::new());
    call.result
        .map_err(|error| {
            Failure::new(
                format!("reuse failed: {error}"),
                "a fresh call succeeds after cancellation",
                "keep no cancelled state on the engine instance",
            )
        })
        .and_then(|summary| {
            if summary.samples == 0 {
                Err(Failure::new(
                    "reuse emitted no samples",
                    "audio on a fresh call",
                    "reset per-call state before synthesis",
                ))
            } else {
                Ok(())
            }
        })
}

/// T4: progress starts, increases and completes.
pub fn t4_progress_accounting<E: TimedEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("T4", "progress accounting");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("long text", check_progress(engine, &voice));
    report.finish()
}

fn check_progress<E: TimedEngine>(engine: &mut E, voice: &str) -> Result<(), Failure> {
    let text = long_text();
    let call = run_timed(engine, &text, voice, &CancelToken::new());
    call.result.map_err(|error| {
        Failure::new(
            format!("timed call failed: {error}"),
            "a long request succeeds",
            "route the timed path through the streaming synthesis loop",
        )
    })?;
    let first = call.progress.first().copied();
    let last = call.progress.last().copied();
    let total = first.map(|(_, total)| total).unwrap_or(0);
    if total == 0 || first != Some((0, total)) || last != Some((total, total)) {
        return Err(Failure::new(
            format!("first {first:?}, last {last:?}"),
            "progress from (0, total) to (total, total)",
            "report before the first chunk and after the last one",
        ));
    }
    let mut previous = 0;
    for (done, reported_total) in call.progress {
        if done < previous || reported_total != total || done > total {
            return Err(Failure::new(
                format!("report ({done}, {reported_total}) after {previous}"),
                "a non-decreasing done within one total",
                "report once per finished chunk from the same plan",
            ));
        }
        previous = done;
    }
    Ok(())
}

/// Validation must precede every output channel, including the timed ones.
fn check_validation<E: TimedEngine>(engine: &mut E, _voice: &str) -> Result<(), Failure> {
    let mut audio = Captured::default();
    let mut words = Vec::new();
    let mut progress = Vec::new();
    let result = {
        let mut sink = |chunk: &[f32]| audio.push(chunk);
        let mut report = |done: u64, total: u64| progress.push((done, total));
        engine.synthesize_timed(
            &SynthesisInput::without_spans(EMPTY),
            "conformance-unknown-voice",
            &CancelToken::new(),
            &mut sink,
            &mut words,
            &mut report,
        )
    };
    if !matches!(result, Err(Error::VoiceUnknown { .. })) {
        return Err(Failure::new(
            format!("result was {:?}", result.map(|summary| summary.samples)),
            "Error::VoiceUnknown before text validation",
            "keep the trait's validation order",
        ));
    }
    if !audio.calls.is_empty() || !words.is_empty() || !progress.is_empty() {
        return Err(Failure::new(
            format!(
                "{} sink calls, {} words, {} progress reports",
                audio.calls.len(),
                words.len(),
                progress.len()
            ),
            "no output after a validation failure",
            "validate before filling any output buffer",
        ));
    }
    Ok(())
}
