//! Shared contract between the text pipeline and the TTS engines.
//!
//! Three layers need the same data: the pipeline and the application need to
//! know what an engine can read ([`profile::TextProfile`]), the pipeline needs
//! the splitter that turns normalized text into bounded synthesis calls
//! ([`chunk::split_with_limit`]), and every in-process engine needs the span
//! annotations the pipeline recorded for it ([`span::Span`]). They live below
//! all of them — the application (`src-tauri`) depends on the engine crates
//! (`silero-native`, `teratts`, `gigaedge`), so a shared home cannot be any of
//! them.
//!
//! Nothing here knows about a concrete engine: mapping an engine identity to a
//! profile is the application's job.

pub mod chunk;
pub mod profile;
pub mod span;

pub use chunk::split_with_limit;
pub use profile::{
    Charset, Chunk, Digits, Limit, Markup, Parentheses, Pauses, ProfileError, Reading, Route,
    SingleQuote, Stress, TextProfile, TextReadability, Units,
};
pub use span::{Span, SpanKind};
