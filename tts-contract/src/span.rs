//! Span annotations: the decisions the pipeline records for an engine.
//!
//! A span is `(kind, language, range)` over the normalized text, in codepoint
//! coordinates. Spans express decisions, never markup: the engine decides how
//! to render them, and the normalized text itself never carries tags.
//!
//! The types live below both the pipeline and the engines, so an engine
//! contract can accept the pipeline output without depending on the
//! normalization crate.

/// What a span annotation marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanKind {
    /// A code identifier the engine reads itself.
    CodeIdentifier,
    /// A Latin run in prose the engine reads itself.
    ProseLatin,
    /// A fenced code block the engine reads itself.
    CodeBlock,
    /// A fragment the user dictionary replaced.
    DictionaryOverride,
}

/// An annotation over the normalized text, in output codepoint coordinates.
///
/// Spans are sorted, non-overlapping and non-empty. An engine renders the kinds
/// it knows and ignores the rest instead of guessing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub kind: SpanKind,
    /// The language the engine reads the fragment in; `None` when the pipeline
    /// rewrote the fragment instead of leaving it to the engine.
    pub lang: Option<&'static str>,
    /// Half-open range in codepoints of the normalized text.
    pub start: usize,
    pub end: usize,
}
