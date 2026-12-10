//! The runtime contract every in-process TTS engine implements.
//!
//! [`StreamingEngine`] is the single synthesis entry hosts program against: an
//! engine receives the normalized text plus the pipeline's
//! [`Span`](tts_contract::Span) annotations, plans sentences, chunks, span
//! rendering and pauses itself, and emits mono `f32` samples through a sink as
//! they become available. A host that wants one buffer uses
//! [`StreamingEngine::synthesize_to_buffer`].
//!
//! The crate owns no acoustic code and knows no concrete engine. It carries
//! the types a host and an engine must agree on (sample rate, voice, cancel
//! token, input, summary), one shared [`Error`] enum, the [`manifest`] rule
//! every bundle load shares, and the [`conformance`] suite that turns the
//! contract guarantees into named tests.
//!
//! The text pipeline lives in `tts-normalize`; this crate deliberately does not
//! depend on it, and an engine does not normalize text.

pub mod conformance;
pub mod engine;
pub mod error;
pub mod manifest;
pub mod timed;
pub mod types;

pub use engine::StreamingEngine;
pub use error::{Error, Result};
pub use timed::TimedEngine;
pub use types::{CancelToken, SampleRate, Summary, SynthesisInput, TimedWord, Voice};
