//! One generic rule per contract guarantee.
//!
//! Every rule returns `Ok(())` or a [`Report`] whose scenarios say what the
//! engine did, what the contract requires and which implementation change
//! usually fixes it.

use tts_contract::{Span, SpanKind};

use crate::engine::StreamingEngine;
use crate::error::Error;
use crate::types::{CancelToken, Summary, SynthesisInput};

use super::report::{Failure, Report};
use super::support::{
    CODE_MARKUP, EMPTY, PROSE_LATIN, SHORT, TWO_PARAGRAPHS, TempBundle, WHITESPACE, code_span,
    first_voice, long_text, longest_zero_run, prose_span, synthesize,
};

/// A rule scenario: `Ok` when the contract holds.
type Check = Result<(), Failure>;

/// The voice id used to prove that unknown ids are rejected.
const UNKNOWN_VOICE: &str = "conformance-unknown-voice";

/// G1: output format and rate.
pub fn g1_output_format_and_rate<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G1", "output format and rate");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("identity", check_identity(engine));
    report.scenario("short text", check_format(engine, SHORT, &[], &voice));
    report.scenario("long text", check_format(engine, &long_text(), &[], &voice));
    report.finish()
}

/// G2: completeness and accounting.
pub fn g2_accounting_and_completeness<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G2", "completeness and accounting");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("short text", check_accounting(engine, SHORT, &voice));
    report.scenario("long text", check_accounting(engine, &long_text(), &voice));
    report.finish()
}

/// G3: engine-owned text processing.
pub fn g3_engine_owned_processing<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G3", "engine-owned text processing");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("paragraph pause", check_paragraph_pause(engine, &voice));
    report.scenario(
        "code span with markup",
        check_format(engine, CODE_MARKUP, &[code_span()], &voice),
    );
    report.finish()
}

/// G4: progressive emission.
pub fn g4_progressive_emission<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G4", "progressive emission");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario(
        "text longer than one chunk",
        check_progressive(engine, &voice),
    );
    report.finish()
}

/// G5: cancellation.
pub fn g5_cancellation<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G5", "cancellation");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("cancel before start", check_cancel_before(engine, &voice));
    report.scenario("cancel mid-stream", check_cancel_mid(engine, &voice));
    report.scenario(
        "reuse after cancel",
        check_reuse_after_cancel(engine, &voice),
    );
    report.finish()
}

/// G6: validation before audio.
pub fn g6_validation_order<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G6", "validation before audio");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("empty text", check_invalid_text(engine, EMPTY, &voice));
    report.scenario(
        "whitespace-only text",
        check_invalid_text(engine, WHITESPACE, &voice),
    );
    report.scenario("unknown voice", check_unknown_voice(engine));
    report.scenario("voice before text", check_unknown_voice_before_text(engine));
    report.finish()
}

/// G7: voices.
pub fn g7_voices<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G7", "voices");
    report.scenario("discovery", check_voice_discovery(engine));
    report.scenario("every listed voice accepted", check_listed_voices(engine));
    report.scenario("unknown voice rejected", check_unknown_voice(engine));
    report.finish()
}

/// G8: input contract.
///
/// The suite checks that every documented span shape is accepted and produces
/// accounted audio. Whether the rendered audio is correct belongs to the
/// engine's own tests: the harness cannot judge sound.
pub fn g8_input_contract<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G8", "input contract");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("no spans", check_format(engine, PROSE_LATIN, &[], &voice));
    report.scenario(
        "native prose span",
        check_format(engine, PROSE_LATIN, &[prose_span()], &voice),
    );
    report.scenario(
        "code span with markup",
        check_format(engine, CODE_MARKUP, &[code_span()], &voice),
    );
    report.finish()
}

/// G9: sink contract.
pub fn g9_sink_contract<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G9", "sink contract");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario(
        "self-cancelling sink",
        check_self_cancelling_sink(engine, &voice),
    );
    report.scenario("collector", check_collector(engine, &voice));
    report.finish()
}

/// G10: threading.
pub fn g10_threading<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G10", "threading");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario("send", check_send::<E>());
    report.scenario("sequential calls", check_sequential(engine, &voice));
    report.finish()
}

/// G11: bundle integrity.
pub fn g11_bundle_integrity<E: StreamingEngine>(_engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G11", "bundle integrity");
    report.scenario("missing directory", check_missing::<E>());
    report.scenario("corrupt manifest", check_corrupt::<E>());
    report.scenario("incompatible format", check_incompatible::<E>());
    report.finish()
}

/// G12: no panics.
pub fn g12_no_panics<E: StreamingEngine>(engine: &mut E) -> Result<(), Report> {
    let mut report = Report::new("G12", "no panics");
    let voice = match first_voice(engine) {
        Ok(voice) => voice,
        Err(failure) => {
            report.scenario("voice discovery", Err(failure));
            return report.finish();
        }
    };
    report.scenario(
        "representable text",
        check_format(engine, SHORT, &[], &voice),
    );
    let corpus: [(&'static str, String); 6] = [
        ("NUL", "Текст\u{0}с нулём".to_string()),
        ("emoji", "Текст 😀 с эмодзи".to_string()),
        ("combining marks", "Те\u{301}кст".to_string()),
        ("markup characters", CODE_MARKUP.to_string()),
        (
            "lone carriage return",
            "Строка один\rСтрока два".to_string(),
        ),
        ("4 KiB run", "а".repeat(4_096)),
    ];
    for (name, text) in corpus {
        report.scenario(name, check_corpus(engine, &text, &voice));
    }
    report.scenario("invalid spans", check_invalid_spans(engine, &voice));
    report.finish()
}

/// G1: the identity and the rate are stable and well-formed.
fn check_identity<E: StreamingEngine>(engine: &E) -> Check {
    let id = engine.engine_id();
    if id.is_empty() {
        return Err(Failure::new(
            "engine_id() returned an empty string",
            "a non-empty machine identity",
            "publish the stable id hosts report, for example `gigaedge-tts`",
        ));
    }
    if !id.is_ascii() || id.chars().any(char::is_whitespace) {
        return Err(Failure::new(
            format!("engine_id() returned {id:?}"),
            "an ASCII identity without whitespace",
            "the id is a machine identity, not a display name",
        ));
    }
    let rate = engine.sample_rate();
    if engine.engine_id() != id {
        return Err(Failure::new(
            "engine_id() changed between two calls",
            "a fixed identity",
            "return a constant",
        ));
    }
    if engine.sample_rate() != rate {
        return Err(Failure::new(
            format!(
                "sample_rate() changed from {rate} to {}",
                engine.sample_rate()
            ),
            "a rate fixed for the loaded engine",
            "read the rate from the verified manifest once at load",
        ));
    }
    Ok(())
}

/// G1/G3/G8/G12: one full call must produce well-formed, accounted audio.
fn check_format<E: StreamingEngine>(
    engine: &mut E,
    text: &str,
    spans: &[Span],
    voice: &str,
) -> Check {
    let token = CancelToken::new();
    let rate = engine.sample_rate();
    let (captured, result) = synthesize(engine, text, spans, voice, &token);
    let summary = result.map_err(|error| {
        Failure::new(
            format!("synthesize returned {error}"),
            "Ok(Summary) for normalized Russian text",
            "the request is valid: voice and text must pass validation before audio",
        )
    })?;
    if captured.samples.is_empty() {
        return Err(Failure::new(
            "no samples reached the sink",
            "non-empty audio",
            "emit the synthesized audio through the sink",
        ));
    }
    if let Some(sample) = captured.samples.iter().find(|sample| {
        let value = **sample;
        !value.is_finite() || !(-1.0..=1.0).contains(&value)
    }) {
        return Err(Failure::new(
            format!("a sink sample was {sample}"),
            "every sample finite and inside -1.0..=1.0",
            "normalize the decoder output into the sink range",
        ));
    }
    if summary.sample_rate != rate {
        return Err(Failure::new(
            format!(
                "Summary::sample_rate is {} but sample_rate() is {rate}",
                summary.sample_rate
            ),
            "Summary::sample_rate == sample_rate()",
            "copy the engine rate into the summary",
        ));
    }
    if summary.samples != captured.samples.len() as u64 {
        return Err(Failure::new(
            format!(
                "{} samples were emitted but Summary::samples is {}",
                captured.samples.len(),
                summary.samples
            ),
            "Summary::samples equals the emitted samples",
            "count every sample sent to the sink",
        ));
    }
    if engine.sample_rate() != rate {
        return Err(Failure::new(
            format!("sample_rate() changed to {}", engine.sample_rate()),
            "a rate fixed for the loaded engine",
            "read the rate from the verified manifest once at load",
        ));
    }
    Ok(())
}

/// G2: the summary accounts for what the sink received.
fn check_accounting<E: StreamingEngine>(engine: &mut E, text: &str, voice: &str) -> Check {
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, text, &[], voice, &token);
    let summary = result.map_err(|error| {
        Failure::new(
            format!("synthesize returned {error}"),
            "Ok(Summary)",
            "a valid request must produce audio",
        )
    })?;
    let emitted: u64 = captured.calls.iter().map(|length| *length as u64).sum();
    if emitted == 0 {
        return Err(Failure::new(
            "the sink received no samples",
            "non-empty audio for non-empty text",
            "emit every chunk through the sink",
        ));
    }
    if summary.samples != emitted {
        return Err(Failure::new(
            format!(
                "Summary::samples is {} but the sink received {emitted}",
                summary.samples
            ),
            "Summary::samples equals the concatenated sink calls",
            "count the samples you send, including inserted silence",
        ));
    }
    if summary.sample_rate != engine.sample_rate() {
        return Err(Failure::new(
            format!(
                "Summary::sample_rate is {} but sample_rate() is {}",
                summary.sample_rate,
                engine.sample_rate()
            ),
            "Summary::sample_rate == sample_rate()",
            "copy the engine rate into the summary",
        ));
    }
    Ok(())
}

/// G3: a paragraph break becomes the silence the engine declares.
fn check_paragraph_pause<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let token = CancelToken::new();
    let rate = engine.sample_rate();
    let pause = engine.paragraph_pause();
    let (captured, result) = synthesize(engine, TWO_PARAGRAPHS, &[], voice, &token);
    result.map_err(|error| {
        Failure::new(
            format!("synthesize returned {error}"),
            "Ok(Summary) for a two-paragraph text",
            "a valid request must produce audio",
        )
    })?;
    // A zero declaration means the engine narrates the break instead of
    // inserting silence, so there is no pause to verify.
    if pause.is_zero() {
        return Ok(());
    }
    let needed = (f64::from(rate.get()) * pause.as_secs_f64())
        .ceil()
        .max(1.0) as usize;
    let run = longest_zero_run(&captured.samples);
    if run < needed {
        return Err(Failure::new(
            format!(
                "the longest zero run was {run} samples, {needed} are required for the {} ms paragraph pause the engine declares",
                pause.as_millis()
            ),
            "a zero run at least as long as the declared paragraph pause",
            "insert the declared paragraph pause as zero samples",
        ));
    }
    Ok(())
}

/// G4: audio arrives progressively, not only at the end.
fn check_progressive<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let text = long_text();
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, &text, &[], voice, &token);
    let summary = result.map_err(|error| {
        Failure::new(
            format!("synthesize returned {error}"),
            "Ok(Summary) for a long text",
            "a valid request must produce audio",
        )
    })?;
    if summary.samples == 0 {
        return Err(Failure::new(
            "the long text produced no samples",
            "non-empty audio",
            "emit every decoded chunk through the sink",
        ));
    }
    if captured.calls.len() < 3 {
        return Err(Failure::new(
            format!(
                "{} sink calls for {} samples",
                captured.calls.len(),
                summary.samples
            ),
            "at least three calls for a text of about ten chunks",
            "emit each decoded chunk instead of buffering the utterance",
        ));
    }
    let first = captured.calls[0] as u64;
    if first * 3 >= summary.samples {
        return Err(Failure::new(
            format!(
                "the first call carried {first} of {} samples",
                summary.samples
            ),
            "the first call carries less than a third of the audio",
            "emit the first chunk as soon as it is decoded",
        ));
    }
    Ok(())
}

/// G5: a token cancelled before the call emits nothing.
fn check_cancel_before<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let token = CancelToken::new();
    token.cancel();
    let (captured, result) = synthesize(engine, SHORT, &[], voice, &token);
    match result {
        Err(Error::Cancelled) if captured.calls.is_empty() => Ok(()),
        Err(Error::Cancelled) => Err(Failure::new(
            format!(
                "{} sink calls followed a cancel requested before the call",
                captured.calls.len()
            ),
            "no sink call after the cancel",
            "poll the token before the first emit",
        )),
        Ok(summary) => Err(Failure::new(
            format!("synthesize returned Ok with {} samples", summary.samples),
            "Err(Cancelled)",
            "poll the token before the first emit",
        )),
        Err(error) => Err(Failure::new(
            format!("synthesize returned {error}"),
            "Err(Cancelled)",
            "a cancellation must not surface as another error",
        )),
    }
}

/// G5: a token cancelled from the sink stops the stream.
fn check_cancel_mid<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let (result, calls, after) = cancel_from_sink(engine, &long_text(), voice);
    match result {
        Err(Error::Cancelled) if after > 0 => Err(Failure::new(
            format!("{after} sink calls arrived after the token was cancelled"),
            "no call after the cancel",
            "poll CancelToken between chunks",
        )),
        Err(Error::Cancelled) if calls == 0 => Err(Failure::new(
            "no sink call arrived before the cancel took effect",
            "at least one call before cancellation",
            "emit the first chunk as soon as it is decoded",
        )),
        Err(Error::Cancelled) => Ok(()),
        Ok(summary) => Err(Failure::new(
            format!(
                "synthesize returned Ok with {} samples; the token was cancelled during the first call",
                summary.samples
            ),
            "Err(Cancelled)",
            "poll CancelToken before every internal chunk",
        )),
        Err(error) => Err(Failure::new(
            format!("synthesize returned {error}"),
            "Err(Cancelled)",
            "a cancellation must not surface as another error",
        )),
    }
}

/// G5: the instance stays usable after a cancelled call.
fn check_reuse_after_cancel<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let cancelled = CancelToken::new();
    cancelled.cancel();
    match engine.synthesize(
        &SynthesisInput::without_spans(SHORT),
        voice,
        &cancelled,
        &mut |_chunk: &[f32]| {},
    ) {
        Err(Error::Cancelled) => {}
        Ok(summary) => {
            return Err(Failure::new(
                format!(
                    "the cancelled call returned Ok with {} samples",
                    summary.samples
                ),
                "Err(Cancelled)",
                "poll the token before the first emit",
            ));
        }
        Err(error) => {
            return Err(Failure::new(
                format!("the cancelled call returned {error}"),
                "Err(Cancelled)",
                "a cancellation must not surface as another error",
            ));
        }
    }
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, SHORT, &[], voice, &token);
    match result {
        Ok(_) if !captured.samples.is_empty() => Ok(()),
        Ok(_) => Err(Failure::new(
            "the call after a cancel returned no samples",
            "Ok with audio",
            "keep the instance usable after a cancelled call",
        )),
        Err(error) => Err(Failure::new(
            format!("the call after a cancel returned {error}"),
            "Ok with audio",
            "a cancelled call must not poison the instance",
        )),
    }
}

/// G6: empty or unusable text is rejected before any audio.
fn check_invalid_text<E: StreamingEngine>(engine: &mut E, text: &str, voice: &str) -> Check {
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, text, &[], voice, &token);
    match result {
        Err(Error::InvalidText(_)) if captured.calls.is_empty() => Ok(()),
        Err(Error::InvalidText(_)) => Err(Failure::new(
            format!("{} sink calls preceded InvalidText", captured.calls.len()),
            "no sink call before validation",
            "validate the text before emitting",
        )),
        Err(error) => Err(Failure::new(
            format!("synthesize returned {error}"),
            "Err(InvalidText)",
            "empty or unusable text must be rejected as InvalidText",
        )),
        Ok(summary) => Err(Failure::new(
            format!("synthesize returned Ok with {} samples", summary.samples),
            "Err(InvalidText)",
            "empty or unusable text must be rejected",
        )),
    }
}

/// G6/G7: an unknown voice is rejected with the available ids.
fn check_unknown_voice<E: StreamingEngine>(engine: &mut E) -> Check {
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, SHORT, &[], UNKNOWN_VOICE, &token);
    match result {
        Err(Error::VoiceUnknown {
            voice: reported,
            available,
        }) if reported == UNKNOWN_VOICE && !available.is_empty() && captured.calls.is_empty() => {
            Ok(())
        }
        Err(Error::VoiceUnknown {
            voice: reported,
            available,
        }) => Err(Failure::new(
            format!(
                "VoiceUnknown {{ voice: {reported:?}, available: {available:?} }} with {} sink calls",
                captured.calls.len()
            ),
            "the requested id echoed, the available ids listed, no sink call",
            "report the requested voice and every bundle voice",
        )),
        Ok(summary) => Err(Failure::new(
            format!("synthesize returned Ok with {} samples", summary.samples),
            "Err(VoiceUnknown)",
            "validate the voice before synthesizing",
        )),
        Err(error) => Err(Failure::new(
            format!("synthesize returned {error}"),
            "Err(VoiceUnknown)",
            "an unknown voice is a validation error",
        )),
    }
}

/// G6: the voice is validated before the text.
fn check_unknown_voice_before_text<E: StreamingEngine>(engine: &mut E) -> Check {
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, EMPTY, &[], UNKNOWN_VOICE, &token);
    match result {
        Err(Error::VoiceUnknown { .. }) if captured.calls.is_empty() => Ok(()),
        Err(error) => Err(Failure::new(
            format!("synthesize(empty text, unknown voice) returned {error}"),
            "Err(VoiceUnknown)",
            "validate the voice before the text",
        )),
        Ok(summary) => Err(Failure::new(
            format!("synthesize returned Ok with {} samples", summary.samples),
            "Err(VoiceUnknown)",
            "validate the voice before synthesizing",
        )),
    }
}

/// G7: voices are non-empty and unique.
fn check_voice_discovery<E: StreamingEngine>(engine: &E) -> Check {
    let voices = engine.voices();
    if voices.is_empty() {
        return Err(Failure::new(
            "voices() returned no voice for a loaded bundle",
            "at least one voice",
            "build the voice list from the verified manifest",
        ));
    }
    let mut ids: Vec<&str> = voices.iter().map(|voice| voice.id.as_str()).collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != total {
        return Err(Failure::new(
            "voices() listed a duplicate id",
            "unique voice ids",
            "list every manifest voice once, in bundle order",
        ));
    }
    Ok(())
}

/// G7: every id from `voices()` passes the voice check.
fn check_listed_voices<E: StreamingEngine>(engine: &mut E) -> Check {
    let ids: Vec<String> = engine
        .voices()
        .iter()
        .map(|voice| voice.id.clone())
        .collect();
    if ids.is_empty() {
        return Err(Failure::new(
            "voices() returned no voice for a loaded bundle",
            "at least one voice",
            "build the voice list from the verified manifest",
        ));
    }
    for id in &ids {
        let token = CancelToken::new();
        let (captured, result) = synthesize(engine, EMPTY, &[], id, &token);
        match result {
            Err(Error::InvalidText(_)) if captured.calls.is_empty() => {}
            Err(Error::VoiceUnknown { .. }) => {
                return Err(Failure::new(
                    format!("voice {id:?} from voices() was rejected as unknown"),
                    "every listed id is accepted",
                    "list exactly the ids the bundle accepts",
                ));
            }
            Err(error) => {
                return Err(Failure::new(
                    format!("synthesize for voice {id:?} returned {error}"),
                    "Err(InvalidText) for empty text",
                    "a listed voice must pass the voice check",
                ));
            }
            Ok(_) => {
                return Err(Failure::new(
                    format!("voice {id:?} with empty text returned Ok"),
                    "Err(InvalidText) for empty text",
                    "reject empty text after the voice check",
                ));
            }
        }
    }
    Ok(())
}

/// G9: a sink that cancels on its first call stops the stream.
fn check_self_cancelling_sink<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let (result, calls, late) = cancel_from_sink(engine, &long_text(), voice);
    match result {
        Err(Error::Cancelled) if calls > 0 && late == 0 => Ok(()),
        Err(Error::Cancelled) if calls == 0 => Err(Failure::new(
            "the sink was never called",
            "at least one call before the cancel takes effect",
            "emit the first chunk as soon as it is decoded",
        )),
        Err(Error::Cancelled) => Err(Failure::new(
            format!("{late} sink calls followed the cancellation"),
            "no call after the sink cancels",
            "poll the token after the sink returns",
        )),
        Ok(summary) => Err(Failure::new(
            format!(
                "synthesize returned Ok with {} samples after its sink cancelled the token",
                summary.samples
            ),
            "Err(Cancelled)",
            "poll the token after each sink call",
        )),
        Err(error) => Err(Failure::new(
            format!("synthesize returned {error}"),
            "Err(Cancelled)",
            "a sink cancels through the token; the engine must honour it",
        )),
    }
}

/// G9: the provided collector returns the engine's own audio and adds no
/// failure mode.
fn check_collector<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, SHORT, &[], voice, &token);
    let streamed = match result {
        Ok(_) => captured.samples,
        Err(error) => {
            return Err(Failure::new(
                format!("synthesize returned {error}"),
                "Ok(Summary) for the collector comparison",
                "a valid request must produce audio",
            ));
        }
    };
    if streamed.is_empty() {
        return Err(Failure::new(
            "the streaming call returned no samples",
            "non-empty audio",
            "emit the synthesized audio through the sink",
        ));
    }
    let token = CancelToken::new();
    // A second call need not reproduce the first: engines with a stochastic
    // duration predictor (GigaEdge's `full_text` noise) return a different
    // length per call, and determinism is not part of the contract. The
    // length band still catches a truncated or duplicated buffer; the
    // collector's own samples are checked below.
    match engine.synthesize_to_buffer(&SynthesisInput::without_spans(SHORT), voice, &token) {
        Ok(collected) if collected.is_empty() => Err(Failure::new(
            "the collector returned no samples",
            "non-empty audio",
            "build synthesize_to_buffer over synthesize",
        )),
        Ok(collected) => {
            if let Some(sample) = collected
                .iter()
                .find(|sample| !sample.is_finite() || !(-1.0..=1.0).contains(*sample))
            {
                return Err(Failure::new(
                    format!("a collected sample was {sample}"),
                    "every sample finite and inside -1.0..=1.0",
                    "collect exactly what the sink receives",
                ));
            }
            let difference = collected.len().abs_diff(streamed.len());
            if difference * 4 > streamed.len() {
                return Err(Failure::new(
                    format!(
                        "the collector returned {} samples, the streaming call {} (more than 25% apart)",
                        collected.len(),
                        streamed.len()
                    ),
                    "a length within 25% of the streaming call",
                    "build synthesize_to_buffer over synthesize",
                ));
            }
            Ok(())
        }
        Err(error) => Err(Failure::new(
            format!("synthesize_to_buffer returned {error}"),
            "Ok(samples)",
            "the collector must not add failure modes",
        )),
    }
}

/// G10: the engine is `Send`.
fn check_send<E: StreamingEngine>() -> Check {
    fn assert_send<T: Send>() {}
    assert_send::<E>();
    Ok(())
}

/// G10: two sequential calls on one instance both produce audio.
fn check_sequential<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    for round in 0..2 {
        let token = CancelToken::new();
        let (captured, result) = synthesize(engine, SHORT, &[], voice, &token);
        match result {
            Ok(_) if !captured.samples.is_empty() => {}
            Ok(_) => {
                return Err(Failure::new(
                    format!("call {} returned no samples", round + 1),
                    "Ok with audio",
                    "one instance serves sequential calls",
                ));
            }
            Err(error) => {
                return Err(Failure::new(
                    format!("call {} returned {error}", round + 1),
                    "Ok with audio",
                    "one instance serves sequential calls",
                ));
            }
        }
    }
    Ok(())
}

/// G11: a directory without a manifest is not installed.
fn check_missing<E: StreamingEngine>() -> Check {
    let bundle = TempBundle::missing();
    match E::load(bundle.path()) {
        Err(Error::BundleNotInstalled(_)) => Ok(()),
        Err(error) => Err(Failure::new(
            format!("load returned {error}"),
            "Err(BundleNotInstalled)",
            "a directory without a manifest is not installed",
        )),
        Ok(_) => Err(Failure::new(
            "load returned Ok for a directory that does not exist",
            "Err(BundleNotInstalled)",
            "verify the bundle directory before opening a session",
        )),
    }
}

/// G11: an unparseable manifest is reported as corrupt.
fn check_corrupt<E: StreamingEngine>() -> Check {
    let bundle = TempBundle::corrupt().map_err(temporary_bundle_failure)?;
    match E::load(bundle.path()) {
        Err(Error::BundleCorrupt(_)) => Ok(()),
        Err(error) => Err(Failure::new(
            format!("load returned {error}"),
            "Err(BundleCorrupt)",
            "an unparseable manifest is a corrupt bundle",
        )),
        Ok(_) => Err(Failure::new(
            "load returned Ok for an unparseable manifest",
            "Err(BundleCorrupt)",
            "parse and verify the manifest before opening a session",
        )),
    }
}

/// G11: an unsupported format version is reported separately.
fn check_incompatible<E: StreamingEngine>() -> Check {
    let bundle = TempBundle::incompatible().map_err(temporary_bundle_failure)?;
    match E::load(bundle.path()) {
        Err(Error::BundleIncompatible { found, expected })
            if found == u32::MAX && expected != found =>
        {
            Ok(())
        }
        Err(Error::BundleIncompatible { found, expected }) => Err(Failure::new(
            format!("BundleIncompatible {{ found: {found}, expected: {expected} }}"),
            "found == u32::MAX and expected == the supported format",
            "report the version read from the manifest and the version the engine supports",
        )),
        Err(error) => Err(Failure::new(
            format!("load returned {error}"),
            "Err(BundleIncompatible)",
            "check the format version before verifying files",
        )),
        Ok(_) => Err(Failure::new(
            "load returned Ok for an unsupported format version",
            "Err(BundleIncompatible)",
            "check the format version before opening a session",
        )),
    }
}

/// G12: adversarial text returns audio or a typed error, never a panic.
fn check_corpus<E: StreamingEngine>(engine: &mut E, text: &str, voice: &str) -> Check {
    let token = CancelToken::new();
    let (captured, result) = synthesize(engine, text, &[], voice, &token);
    match result {
        Ok(summary) => {
            if summary.samples != captured.samples.len() as u64 {
                return Err(Failure::new(
                    format!(
                        "{} samples were emitted but Summary::samples is {}",
                        captured.samples.len(),
                        summary.samples
                    ),
                    "Summary::samples equals the emitted samples",
                    "count every sample sent to the sink",
                ));
            }
            Ok(())
        }
        Err(Error::Cancelled) => Err(Failure::new(
            "an uncancelled call returned Cancelled",
            "Ok or a typed error",
            "only a cancelled token cancels",
        )),
        Err(
            error @ (Error::BundleNotInstalled(_)
            | Error::BundleCorrupt(_)
            | Error::BundleIncompatible { .. }),
        ) => Err(Failure::new(
            format!("synthesize returned {error}"),
            "Ok or a text error",
            "a loaded engine does not reopen its bundle per call",
        )),
        Err(_) => Ok(()),
    }
}

/// G12: malformed spans are clamped or ignored, never trusted.
fn check_invalid_spans<E: StreamingEngine>(engine: &mut E, voice: &str) -> Check {
    let text = "Короткий текст.";
    let spans = [
        Span {
            kind: SpanKind::CodeBlock,
            lang: Some("en"),
            start: 0,
            end: 10_000,
        },
        Span {
            kind: SpanKind::ProseLatin,
            lang: None,
            start: 5,
            end: 2,
        },
        Span {
            kind: SpanKind::CodeIdentifier,
            lang: Some("en"),
            start: 0,
            end: 5,
        },
        Span {
            kind: SpanKind::CodeBlock,
            lang: Some("en"),
            start: 3,
            end: 9,
        },
    ];
    let token = CancelToken::new();
    let (_, result) = synthesize(engine, text, &spans, voice, &token);
    match result {
        Ok(_) => Ok(()),
        Err(Error::Cancelled) => Err(Failure::new(
            "an uncancelled call returned Cancelled",
            "Ok or a typed error",
            "only a cancelled token cancels",
        )),
        Err(_) => Ok(()),
    }
}

/// Cancels the token from the first sink call and reports the call counts.
fn cancel_from_sink<E: StreamingEngine>(
    engine: &mut E,
    text: &str,
    voice: &str,
) -> (std::result::Result<Summary, Error>, usize, usize) {
    let token = CancelToken::new();
    let mut calls = 0usize;
    let mut late = 0usize;
    let result = {
        let mut sink = |_chunk: &[f32]| {
            if token.is_cancelled() {
                late += 1;
            }
            calls += 1;
            if calls == 1 {
                token.cancel();
            }
        };
        engine.synthesize(
            &SynthesisInput::without_spans(text),
            voice,
            &token,
            &mut sink,
        )
    };
    (result, calls, late)
}

/// Turns a harness I/O failure into a report entry.
fn temporary_bundle_failure(error: std::io::Error) -> Failure {
    Failure::new(
        format!("the harness could not build a temporary bundle: {error}"),
        "a temporary bundle layout",
        "check access to the system temporary directory",
    )
}
