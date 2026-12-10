//! Chunked synthesis driver.
//!
//! VITS encoder activation memory grows quadratically with input length, so a
//! single `Piper::create` call over long text can request multi-GB tensors and
//! freeze the machine (#155). [`synthesize_chunked`] splits the normalized
//! text with the shared splitter from `tts-contract` and drives the caller's
//! synthesis closure once per chunk; the closure synthesizes and persists the
//! chunk (the application streams the samples into a WAV file instead of
//! accumulating the whole text in memory, the contract emits them through the
//! sink), and this module records each chunk's `(start, end, duration_sec)`.
//!
//! A paragraph break between two chunks (blank line in the source) earns the
//! profile's fixed silence pause before the second chunk — the model itself
//! collapses `\n\n` into a plain space, so without the inserted pause
//! paragraphs would be unreadable as paragraphs. The pause is folded into the
//! preceding chunk's duration, keeping the timeline and the audio aligned.
//!
//! The closure is injected so the chunk/cancel/pause logic is testable
//! without a real ONNX model.

use tracing::warn;
use tts_contract::chunk::split_with_limit;
use tts_engine::Error;

use crate::profile::CHUNK;

/// Silence inserted before a chunk that follows a paragraph break (blank
/// line) in the source text, in seconds — declared by the Piper chunk bound.
fn paragraph_pause_sec() -> f64 {
    CHUNK.paragraph_pause_sec()
}

/// Per-chunk timeline: `(start, end, duration_sec)` in order — codepoint
/// offsets into the full input text. Durations include the paragraph pause
/// that followed each chunk, so their sum equals the emitted audio length.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ChunkedTimeline {
    /// One entry per synthesized chunk, in order.
    pub chunk_durations: Vec<(usize, usize, f64)>,
}

impl ChunkedTimeline {
    /// Total audio duration: chunk audio plus the pauses folded into it.
    pub fn total_duration_sec(&self) -> f64 {
        self.chunk_durations.iter().map(|(_, _, d)| d).sum()
    }
}

/// Synthesize `text` in chunks of at most `limit` codepoints, polling
/// `cancelled` before each chunk inference and again after the last one (so a
/// cancel arriving during a final single chunk still discards the result).
/// A chunk inference failure aborts the whole synthesis.
///
/// `synth` receives the chunk text and the pause (seconds of silence) it must
/// emit *before* the chunk's own audio (non-zero only right after a paragraph
/// break), and returns the chunk's own audio duration.
pub fn synthesize_chunked(
    text: &str,
    limit: usize,
    cancelled: &dyn Fn() -> bool,
    synth: impl FnMut(&str, f64) -> Result<f64, Error>,
) -> Result<ChunkedTimeline, Error> {
    synthesize_chunked_with_progress(text, limit, cancelled, synth, &mut |_, _| {})
}

/// Like [`synthesize_chunked`], reporting `(done, total)` chunks so the host
/// can estimate the remaining time of a long text.
pub fn synthesize_chunked_with_progress(
    text: &str,
    limit: usize,
    cancelled: &dyn Fn() -> bool,
    mut synth: impl FnMut(&str, f64) -> Result<f64, Error>,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<ChunkedTimeline, Error> {
    let mut out = ChunkedTimeline::default();
    let mut prev_content_end: Option<usize> = None;
    let chunks = split_with_limit(text, limit);
    let total_chunks = chunks.len();
    progress(0, total_chunks as u64);
    for (chunk_index, (chunk_text, chunk_start)) in chunks.into_iter().enumerate() {
        if cancelled() {
            warn!(
                chunk = chunk_index + 1,
                total = total_chunks,
                "cancel observed before the chunk was synthesized"
            );
            return Err(Error::Cancelled);
        }
        let pause = match prev_content_end {
            None => 0.0,
            Some(prev_end) if is_paragraph_break(text, prev_end, chunk_start) => {
                paragraph_pause_sec()
            }
            Some(_) => 0.0,
        };
        if let Some(last) = out.chunk_durations.last_mut().filter(|_| pause > 0.0) {
            // The pause sits between the previous chunk's audio and this
            // chunk's; folding it into the previous duration keeps the
            // timeline (and the audio) aligned for the timestamp estimator.
            last.2 += pause;
        }
        let duration_sec = synth(&chunk_text, pause)?;
        progress((chunk_index + 1) as u64, total_chunks as u64);
        let norm_end = chunk_start + chunk_text.chars().count();
        out.chunk_durations
            .push((chunk_start, norm_end, duration_sec));
        prev_content_end = Some(norm_end);
    }
    if cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(out)
}

/// Whether the whitespace between two consecutive chunks contains a blank
/// line (a paragraph break). The chunker guarantees this gap is
/// whitespace-only.
fn is_paragraph_break(text: &str, from: usize, to: usize) -> bool {
    if to <= from {
        return false;
    }
    let gap: String = text.chars().skip(from).take(to - from).collect();
    let mut newline_run = 0usize;
    for c in gap.chars() {
        if c == '\n' || c == '\r' {
            newline_run += 1;
            if newline_run >= 2 {
                return true;
            }
        } else if c.is_whitespace() {
            continue;
        } else {
            newline_run = 0;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Fake synthesizer: reports each chunk's char count as its duration (at
    /// 100 Hz) and can fail on a chosen chunk.
    struct FakeSynth {
        fail_on_chunk: Option<usize>,
        calls: Vec<(String, f64)>,
    }

    impl FakeSynth {
        fn new() -> Self {
            Self {
                fail_on_chunk: None,
                calls: Vec::new(),
            }
        }

        fn closure(&mut self) -> impl FnMut(&str, f64) -> Result<f64, Error> + '_ {
            move |chunk: &str, pause: f64| {
                self.calls.push((chunk.to_string(), pause));
                if Some(self.calls.len() - 1) == self.fail_on_chunk {
                    return Err(Error::Synthesis("boom".to_string()));
                }
                Ok(chunk.chars().count() as f64 / 100.0)
            }
        }
    }

    #[test]
    fn short_text_is_a_single_call_without_pause() {
        let cancelled = || false;
        let mut fake = FakeSynth::new();
        let out = synthesize_chunked("привет мир", 600, &cancelled, fake.closure()).expect("ok");
        assert_eq!(fake.calls, vec![("привет мир".to_string(), 0.0)]);
        assert_eq!(out.chunk_durations, vec![(0, 10, 0.1)]);
    }

    #[test]
    fn long_text_splits_in_order() {
        let cancelled = || false;
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        let out = synthesize_chunked(text, 25, &cancelled, fake.closure()).expect("ok");
        assert!(fake.calls.len() > 1, "must be chunked: {:?}", fake.calls);
        let starts: Vec<usize> = out.chunk_durations.iter().map(|(s, _, _)| *s).collect();
        assert!(starts.windows(2).all(|w| w[0] < w[1]));
        for (chunk_text, pause) in &fake.calls {
            assert_eq!(*pause, 0.0, "unexpected pause before {chunk_text:?}");
        }
    }

    #[test]
    fn progress_reports_every_chunk() {
        let cancelled = || false;
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        let mut events = Vec::new();
        synthesize_chunked_with_progress(
            text,
            25,
            &cancelled,
            fake.closure(),
            &mut |done, total| events.push((done, total)),
        )
        .expect("ok");

        let total = events
            .first()
            .expect("progress must start before the first chunk")
            .1;
        assert!(total > 1, "the text must be chunked: {events:?}");
        let expected: Vec<(u64, u64)> = (0..=total).map(|done| (done, total)).collect();
        assert_eq!(events, expected, "every chunk must report exactly once");
    }

    #[test]
    fn paragraph_break_gets_a_pause_folded_into_the_previous_chunk() {
        let cancelled = || false;
        let text = "Первая часть.\n\nВторая часть.";
        let mut fake = FakeSynth::new();
        let out = synthesize_chunked(text, 300, &cancelled, fake.closure()).expect("ok");
        assert_eq!(fake.calls.len(), 2, "paragraph break forces a chunk split");
        assert_eq!(fake.calls[0].1, 0.0, "no pause before the first chunk");
        assert_eq!(
            fake.calls[1].1,
            paragraph_pause_sec(),
            "pause before the chunk after a blank line"
        );
        assert_eq!(
            out.chunk_durations[0].2,
            13.0 / 100.0 + paragraph_pause_sec()
        );
        assert_eq!(out.chunk_durations[1].2, 13.0 / 100.0);
    }

    #[test]
    fn sentence_boundary_gets_no_inserted_pause() {
        let cancelled = || false;
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        synthesize_chunked(text, 25, &cancelled, fake.closure()).expect("ok");
        assert!(fake.calls.len() > 1);
        assert!(
            fake.calls.iter().all(|(_, pause)| *pause == 0.0),
            "plain whitespace between chunks must not pause: {:?}",
            fake.calls
        );
    }

    #[test]
    fn cancel_before_first_chunk_produces_cancelled_error() {
        let cancelled = || true;
        let mut fake = FakeSynth::new();
        let err = synthesize_chunked("текст", 600, &cancelled, fake.closure()).unwrap_err();
        assert!(matches!(err, Error::Cancelled), "got {err:?}");
        assert!(fake.calls.is_empty(), "no inference may run after cancel");
    }

    #[test]
    fn cancel_during_chunk_stops_before_the_next_one() {
        let cancelled = AtomicBool::new(false);
        let probe = || cancelled.load(Ordering::Relaxed);
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut calls = Vec::new();
        let err = synthesize_chunked(text, 25, &probe, |chunk: &str, pause: f64| {
            calls.push((chunk.to_string(), pause));
            if calls.len() == 1 {
                cancelled.store(true, Ordering::Relaxed);
            }
            Ok(chunk.chars().count() as f64 / 100.0)
        })
        .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
        assert_eq!(calls.len(), 1, "no chunk after the cancel was observed");
    }

    #[test]
    fn chunk_failure_fails_the_whole_synthesis() {
        let cancelled = || false;
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        fake.fail_on_chunk = Some(1);
        let mut events = Vec::new();
        let err = synthesize_chunked_with_progress(
            text,
            25,
            &cancelled,
            fake.closure(),
            &mut |done, total| events.push((done, total)),
        )
        .unwrap_err();
        assert!(matches!(err, Error::Synthesis(_)), "got {err:?}");
        assert_eq!(fake.calls.len(), 2, "failed chunk aborts the loop");
        let total = events.first().expect("the plan must be reported").1;
        assert!(
            events.last().is_some_and(|(done, _)| *done < total),
            "a failed run must not report completion: {events:?}"
        );
    }

    #[test]
    fn cancel_after_last_chunk_discards_samples() {
        // Single-chunk text: the cancel arrives while the only chunk is being
        // synthesized. The post-loop check must still discard the audio.
        let cancelled = AtomicBool::new(false);
        let probe = || cancelled.load(Ordering::Relaxed);
        let err = synthesize_chunked(
            "короткий текст",
            600,
            &probe,
            |chunk: &str, _pause: f64| {
                cancelled.store(true, Ordering::Relaxed);
                Ok(chunk.chars().count() as f64 / 100.0)
            },
        )
        .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
    }
}
