//! Fixtures shared by the rules: texts, sinks and temporary bundle layouts.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tts_contract::{Span, SpanKind};

use crate::engine::StreamingEngine;
use crate::error::Error;
use crate::types::{CancelToken, Summary, SynthesisInput};

use super::report::Failure;

/// Counter that keeps temporary bundle directories unique within a process.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A sink that records every call it receives.
#[derive(Debug, Default)]
pub(crate) struct Captured {
    /// Length in samples of every sink call, in order.
    pub calls: Vec<usize>,
    /// Concatenation of every sink call.
    pub samples: Vec<f32>,
}

impl Captured {
    /// Appends one sink call.
    pub(crate) fn push(&mut self, chunk: &[f32]) {
        self.calls.push(chunk.len());
        self.samples.extend_from_slice(chunk);
    }
}

/// Runs one call with a recording sink.
pub(crate) fn synthesize<E: StreamingEngine>(
    engine: &mut E,
    text: &str,
    spans: &[Span],
    voice: &str,
    cancel: &CancelToken,
) -> (Captured, Result<Summary, Error>) {
    let mut captured = Captured::default();
    let result = {
        let mut sink = |chunk: &[f32]| captured.push(chunk);
        engine.synthesize(&SynthesisInput::new(text, spans), voice, cancel, &mut sink)
    };
    (captured, result)
}

/// The first voice id, or the failure the rules report.
pub(crate) fn first_voice<E: StreamingEngine>(engine: &E) -> Result<String, Failure> {
    engine
        .voices()
        .first()
        .map(|voice| voice.id.clone())
        .ok_or_else(|| {
            Failure::new(
                "voices() returned no voice for a loaded bundle",
                "at least one voice",
                "build the voice list from the verified manifest",
            )
        })
}

/// A short, already-normalized Russian sentence.
pub(crate) const SHORT: &str = "Привет, мир.";
/// Text with a paragraph break between the two sentences.
pub(crate) const TWO_PARAGRAPHS: &str = "Первый абзац текста.\n\nВторой абзац текста.";
/// Text with a Latin word a profile may annotate as `ProseLatin`.
pub(crate) const PROSE_LATIN: &str = "Мы используем Kubernetes в продакшене.";
/// Text with markup characters inside a code span.
pub(crate) const CODE_MARKUP: &str = "Функция Vec<T> и ссылка & значение.";
/// No text at all.
pub(crate) const EMPTY: &str = "";
/// Whitespace only.
pub(crate) const WHITESPACE: &str = " \n\t ";

/// A little over three thousand characters, enough for about ten internal
/// chunks in every engine profile.
pub(crate) fn long_text() -> String {
    const SENTENCE: &str = "Это проверка длинного текста без цифр и латиницы. ";
    let mut text = String::new();
    while text.chars().count() < 3_000 {
        text.push_str(SENTENCE);
    }
    text
}

/// A prose span over `Kubernetes` in [`PROSE_LATIN`].
pub(crate) fn prose_span() -> Span {
    Span {
        kind: SpanKind::ProseLatin,
        lang: Some("en"),
        start: 14,
        end: 24,
    }
}

/// A code-block span over `Vec<T>` in [`CODE_MARKUP`].
pub(crate) fn code_span() -> Span {
    Span {
        kind: SpanKind::CodeBlock,
        lang: Some("en"),
        start: 8,
        end: 14,
    }
}

/// The longest run of exact zeros in `samples`.
pub(crate) fn longest_zero_run(samples: &[f32]) -> usize {
    let mut longest = 0usize;
    let mut current = 0usize;
    for sample in samples {
        if *sample == 0.0 {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

/// A temporary bundle directory layout for the integrity rule.
pub(crate) struct TempBundle {
    path: PathBuf,
    remove: bool,
}

impl TempBundle {
    /// A bundle path that does not exist.
    pub(crate) fn missing() -> Self {
        Self {
            path: unique_path("missing"),
            remove: false,
        }
    }

    /// A directory whose `manifest.json` is not JSON.
    pub(crate) fn corrupt() -> std::io::Result<Self> {
        let bundle = Self {
            path: unique_path("corrupt"),
            remove: true,
        };
        fs::create_dir_all(&bundle.path)?;
        fs::write(bundle.path.join("manifest.json"), b"{ not a manifest")?;
        Ok(bundle)
    }

    /// A parseable manifest with a format version no engine supports.
    pub(crate) fn incompatible() -> std::io::Result<Self> {
        let bundle = Self {
            path: unique_path("incompatible"),
            remove: true,
        };
        fs::create_dir_all(&bundle.path)?;
        let manifest = format!(
            concat!(
                "{{\"format_version\":{},\"bundle_version\":1,",
                "\"model_id\":\"conformance\",\"model_version\":\"0\",",
                "\"upstream_repo\":\"none\",\"upstream_revision\":\"none\",",
                "\"opset\":0,\"sample_rate\":0,",
                "\"created_at_utc\":\"1970-01-01T00:00:00Z\",",
                "\"voices\":[],\"files\":[]}}"
            ),
            u32::MAX
        );
        fs::write(bundle.path.join("manifest.json"), manifest)?;
        Ok(bundle)
    }

    /// The bundle directory.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempBundle {
    fn drop(&mut self) {
        if self.remove {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// Builds a unique path under the system temporary directory.
fn unique_path(label: &str) -> PathBuf {
    let index = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "tts-engine-conformance-{label}-{}-{index}",
        std::process::id()
    ));
    path
}
