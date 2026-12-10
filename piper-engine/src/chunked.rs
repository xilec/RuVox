//! Chunked synthesis driver.
//!
//! VITS encoder activation memory grows quadratically with input length, so a
//! single `Piper::create` call over long text can request multi-GB tensors and
//! freeze the machine (#155). [`synthesize_chunked`] splits the normalized
//! text with the shared splitter from `tts-contract` and drives the caller's
//! inference closure once per chunk. The driver owns every rule a host would
//! otherwise have to copy — the profile's chunk bound, the paragraph-pause
//! silence rounding and the `-1.0..=1.0` clamp — and emits the finished audio
//! through a sink. The engine contract and the application's WAV writer are
//! two sinks over the same driver, so their audio and timing cannot drift
//! apart.
//!
//! A paragraph break between two chunks (blank line in the source) earns the
//! profile's fixed silence pause before the second chunk — the model itself
//! collapses `\n\n` into a plain space, so without the inserted pause
//! paragraphs would be unreadable as paragraphs. The pause is emitted through
//! the sink as zero samples and folded into the preceding chunk's duration,
//! keeping the timeline and the audio aligned.
//!
//! The inference closure is injected so the chunk/cancel/pause logic is
//! testable without a real ONNX model.

use tracing::warn;
use tts_contract::chunk::split_with_limit;
use tts_engine::{Error, SampleRate};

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

/// Synthesize `text` in chunks of the profile's bound, polling `cancelled`
/// before each chunk inference and again after the last one (so a cancel
/// arriving during a final single chunk still discards the result).
///
/// `synth` renders one chunk and returns its samples; the driver clamps them
/// to `-1.0..=1.0` and hands the audio to `sink`, preceded by the pause
/// silence the chunk needs. Every emitted sample is at `rate`.
pub fn synthesize_chunked(
    text: &str,
    rate: SampleRate,
    cancelled: &dyn Fn() -> bool,
    synth: impl FnMut(&str) -> Result<Vec<f32>, Error>,
    sink: &mut dyn FnMut(&[f32]),
) -> Result<ChunkedTimeline, Error> {
    synthesize_chunked_with_progress(text, rate, cancelled, synth, sink, &mut |_, _| {})
}

/// Like [`synthesize_chunked`], reporting `(done, total)` chunks so the host
/// can estimate the remaining time of a long text.
pub fn synthesize_chunked_with_progress(
    text: &str,
    rate: SampleRate,
    cancelled: &dyn Fn() -> bool,
    synth: impl FnMut(&str) -> Result<Vec<f32>, Error>,
    sink: &mut dyn FnMut(&[f32]),
    progress: &mut dyn FnMut(u64, u64),
) -> Result<ChunkedTimeline, Error> {
    let limit = CHUNK
        .char_limit()
        .expect("the Piper chunk plan is char-bounded");
    synthesize_chunked_with_limit_and_progress(text, limit, rate, cancelled, synth, sink, progress)
}

/// [`synthesize_chunked`] with an explicit chunk bound: tests drive smaller
/// bounds to force several chunks.
///
/// A chunk inference failure aborts the whole synthesis.
#[cfg(test)]
fn synthesize_chunked_with_limit(
    text: &str,
    limit: usize,
    rate: SampleRate,
    cancelled: &dyn Fn() -> bool,
    synth: impl FnMut(&str) -> Result<Vec<f32>, Error>,
    sink: &mut dyn FnMut(&[f32]),
) -> Result<ChunkedTimeline, Error> {
    synthesize_chunked_with_limit_and_progress(
        text,
        limit,
        rate,
        cancelled,
        synth,
        sink,
        &mut |_, _| {},
    )
}

fn synthesize_chunked_with_limit_and_progress(
    text: &str,
    limit: usize,
    rate: SampleRate,
    cancelled: &dyn Fn() -> bool,
    mut synth: impl FnMut(&str) -> Result<Vec<f32>, Error>,
    sink: &mut dyn FnMut(&[f32]),
    progress: &mut dyn FnMut(u64, u64),
) -> Result<ChunkedTimeline, Error> {
    let mut out = ChunkedTimeline::default();
    let mut prev_content_end: Option<usize> = None;
    let chunks = split_with_limit(text, limit);
    let total_chunks = chunks.len();
    let rate_hz = rate.get();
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
        if pause > 0.0 {
            // The profile declares the pause in seconds; the sink carries
            // samples, so the rounding lives here, in the one place both
            // hosts share.
            let silence = (pause * f64::from(rate_hz)).round().max(0.0) as usize;
            if silence > 0 {
                if cancelled() {
                    return Err(Error::Cancelled);
                }
                let pause_samples = vec![0.0f32; silence];
                sink(&pause_samples);
            }
        }
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let mut audio = synth(&chunk_text)?;
        // G1: the sink range is the driver's, not the decoder's — the engine
        // contract and the WAV writer get the same clamp.
        for sample in &mut audio {
            *sample = sample.clamp(-1.0, 1.0);
        }
        let duration_sec = audio.len() as f64 / f64::from(rate_hz);
        if !audio.is_empty() {
            sink(&audio);
        }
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

    /// The test rate: at 100 Hz one sample is one hundredth of a second, so a
    /// chunk's duration is its sample count divided by 100.
    const RATE_HZ: u32 = 100;

    fn rate() -> SampleRate {
        SampleRate::new(RATE_HZ).expect("the test rate is non-zero")
    }

    /// Fake synthesizer: emits one sample per codepoint, so the sink input is
    /// easy to read back, and can fail on a chosen chunk.
    struct FakeSynth {
        fail_on_chunk: Option<usize>,
        sample: f32,
        calls: Vec<String>,
    }

    impl FakeSynth {
        fn new() -> Self {
            Self {
                fail_on_chunk: None,
                sample: 0.5,
                calls: Vec::new(),
            }
        }

        fn closure(&mut self) -> impl FnMut(&str) -> Result<Vec<f32>, Error> + '_ {
            move |chunk: &str| {
                self.calls.push(chunk.to_string());
                if Some(self.calls.len() - 1) == self.fail_on_chunk {
                    return Err(Error::Synthesis("boom".to_string()));
                }
                Ok(vec![self.sample; chunk.chars().count()])
            }
        }
    }

    /// Collects every sink call in order.
    #[derive(Default)]
    struct Collected {
        parts: Vec<Vec<f32>>,
    }

    impl Collected {
        fn sink(&mut self) -> impl FnMut(&[f32]) + '_ {
            |part: &[f32]| self.parts.push(part.to_vec())
        }

        fn total_samples(&self) -> usize {
            self.parts.iter().map(Vec::len).sum()
        }
    }

    #[test]
    fn short_text_is_a_single_call_without_pause() {
        let cancelled = || false;
        let mut fake = FakeSynth::new();
        let mut collected = Collected::default();
        let out = synthesize_chunked(
            "привет мир",
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
        )
        .expect("ok");
        assert_eq!(fake.calls, vec!["привет мир".to_string()]);
        assert_eq!(out.chunk_durations, vec![(0, 10, 0.1)]);
        assert_eq!(collected.parts, vec![vec![0.5f32; 10]]);
    }

    #[test]
    fn long_text_splits_in_order() {
        let cancelled = || false;
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        let mut collected = Collected::default();
        let out = synthesize_chunked_with_limit(
            text,
            25,
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
        )
        .expect("ok");
        assert!(fake.calls.len() > 1, "must be chunked: {:?}", fake.calls);
        let starts: Vec<usize> = out.chunk_durations.iter().map(|(s, _, _)| *s).collect();
        assert!(starts.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(collected.parts.len(), fake.calls.len());
        for (chunk, part) in fake.calls.iter().zip(&collected.parts) {
            assert_eq!(part.len(), chunk.chars().count());
            assert!(
                part.iter().all(|sample| *sample == 0.5),
                "unexpected pause samples before {chunk:?}"
            );
        }
    }

    #[test]
    fn paragraph_break_emits_the_pause_before_the_next_chunk() {
        let cancelled = || false;
        let text = "Первая часть.\n\nВторая часть.";
        let mut fake = FakeSynth::new();
        let mut collected = Collected::default();
        let out = synthesize_chunked_with_limit(
            text,
            300,
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
        )
        .expect("ok");
        assert_eq!(fake.calls.len(), 2, "paragraph break forces a chunk split");
        assert_eq!(collected.parts.len(), 3, "chunk, pause, chunk");
        assert_eq!(collected.parts[1], vec![0.0f32; 45], "450 ms at 100 Hz");
        assert_eq!(
            out.chunk_durations[0].2,
            13.0 / 100.0 + paragraph_pause_sec()
        );
        assert_eq!(out.chunk_durations[1].2, 13.0 / 100.0);
        assert_eq!(
            collected.total_samples(),
            (out.total_duration_sec() * f64::from(RATE_HZ)).round() as usize,
            "the emitted audio and the timeline must describe the same length"
        );
    }

    #[test]
    fn sentence_boundary_gets_no_inserted_pause() {
        let cancelled = || false;
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        let mut collected = Collected::default();
        synthesize_chunked_with_limit(
            text,
            25,
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
        )
        .expect("ok");
        assert!(fake.calls.len() > 1);
        assert!(
            collected
                .parts
                .iter()
                .all(|part| part.iter().all(|sample| *sample != 0.0)),
            "plain whitespace between chunks must not pause: {:?}",
            collected.parts
        );
    }

    #[test]
    fn samples_are_clamped_before_the_sink() {
        let cancelled = || false;
        let mut collected = Collected::default();
        synthesize_chunked(
            "громко",
            rate(),
            &cancelled,
            |_chunk: &str| Ok(vec![-2.0, -1.0, 0.25, 1.0, 2.0]),
            &mut collected.sink(),
        )
        .expect("ok");
        assert_eq!(
            collected.parts,
            vec![vec![-1.0, -1.0, 0.25, 1.0, 1.0]],
            "the driver owns the -1.0..=1.0 range"
        );
    }

    #[test]
    fn the_chunk_bound_comes_from_the_profile() {
        let cancelled = || false;
        // 120 six-codepoint words: far beyond the profile's bound, so the
        // public entry point must split without a caller-supplied limit.
        let text = "слово ".repeat(120);
        let mut fake = FakeSynth::new();
        let mut collected = Collected::default();
        synthesize_chunked(
            &text,
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
        )
        .expect("ok");
        let bound = CHUNK.char_limit().expect("the profile is char-bounded");
        assert!(fake.calls.len() > 1, "must be chunked: {:?}", fake.calls);
        assert!(
            fake.calls
                .iter()
                .all(|chunk| chunk.chars().count() <= bound),
            "a chunk exceeded the profile's bound of {bound}"
        );
    }

    #[test]
    fn cancel_before_first_chunk_produces_cancelled_error() {
        let cancelled = || true;
        let mut fake = FakeSynth::new();
        let mut collected = Collected::default();
        let err = synthesize_chunked(
            "текст",
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
        )
        .unwrap_err();
        assert!(matches!(err, Error::Cancelled), "got {err:?}");
        assert!(fake.calls.is_empty(), "no inference may run after cancel");
        assert!(collected.parts.is_empty(), "nothing may reach the sink");
    }

    #[test]
    fn cancel_during_chunk_stops_before_the_next_one() {
        let cancelled = AtomicBool::new(false);
        let probe = || cancelled.load(Ordering::Relaxed);
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut calls = 0usize;
        let mut collected = Collected::default();
        let err = synthesize_chunked_with_limit(
            text,
            25,
            rate(),
            &probe,
            |chunk: &str| {
                calls += 1;
                if calls == 1 {
                    cancelled.store(true, Ordering::Relaxed);
                }
                Ok(vec![0.5; chunk.chars().count()])
            },
            &mut collected.sink(),
        )
        .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
        assert_eq!(calls, 1, "no chunk after the cancel was observed");
    }

    #[test]
    fn chunk_failure_fails_the_whole_synthesis() {
        let cancelled = || false;
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        fake.fail_on_chunk = Some(1);
        let mut collected = Collected::default();
        let err = synthesize_chunked_with_limit(
            text,
            25,
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
        )
        .unwrap_err();
        assert!(matches!(err, Error::Synthesis(_)), "got {err:?}");
        assert_eq!(fake.calls.len(), 2, "failed chunk aborts the loop");
        assert_eq!(collected.parts.len(), 1, "the failed chunk emitted nothing");
    }

    #[test]
    fn cancel_after_last_chunk_discards_samples() {
        // Single-chunk text: the cancel arrives while the only chunk is being
        // synthesized. The post-loop check must still discard the audio.
        let cancelled = AtomicBool::new(false);
        let probe = || cancelled.load(Ordering::Relaxed);
        let mut collected = Collected::default();
        let err = synthesize_chunked(
            "короткий текст",
            rate(),
            &probe,
            |chunk: &str| {
                cancelled.store(true, Ordering::Relaxed);
                Ok(vec![0.5; chunk.chars().count()])
            },
            &mut collected.sink(),
        )
        .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
    }
    #[test]
    fn progress_reports_every_chunk() {
        let cancelled = || false;
        // The public entry point reads the profile's chunk bound, so the text
        // has to exceed it to produce several chunks.
        let text = "Первое предложение. Второе предложение. ".repeat(40);
        let mut fake = FakeSynth::new();
        let mut collected = Collected::default();
        let mut events = Vec::new();
        synthesize_chunked_with_progress(
            &text,
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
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
    fn a_failed_run_does_not_report_completion() {
        let cancelled = || false;
        // Long enough for several chunks through the public profile bound.
        let text = "Первое предложение. Второе предложение. ".repeat(40);
        let mut fake = FakeSynth::new();
        fake.fail_on_chunk = Some(1);
        let mut collected = Collected::default();
        let mut events = Vec::new();
        let err = synthesize_chunked_with_progress(
            &text,
            rate(),
            &cancelled,
            fake.closure(),
            &mut collected.sink(),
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
    fn cancel_from_the_sink_stops_before_the_next_chunk() {
        // A host may cancel from inside its sink (a failed write, a dropped
        // consumer); the driver must not synthesize another chunk after that.
        let cancelled = AtomicBool::new(false);
        let probe = || cancelled.load(Ordering::Relaxed);
        let text = "Первое предложение. Второе предложение. Третье предложение.";
        let mut fake = FakeSynth::new();
        let mut sink_calls = 0usize;
        let mut sink = |_part: &[f32]| {
            sink_calls += 1;
            cancelled.store(true, Ordering::Relaxed);
        };
        let err =
            synthesize_chunked_with_limit(text, 25, rate(), &probe, fake.closure(), &mut sink)
                .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
        assert_eq!(
            fake.calls.len(),
            1,
            "no inference may run after a cancel from the sink"
        );
        assert_eq!(sink_calls, 1, "the sink must not be called again");
    }
}
