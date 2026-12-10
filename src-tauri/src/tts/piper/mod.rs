//! Piper TTS — the application adapter over the `piper-engine` crate.
//!
//! The crate owns the voice catalogue, the text profile and chunk bound, the
//! voice bundle manifest, the chunked synthesis driver and the streaming
//! contract. This module keeps the application's side: the [`TtsEngine`]
//! adapter (WAV streaming, word timestamps, events, cancellation) and the
//! on-demand voice downloader.
//!
//! [`TtsEngine`]: crate::tts::engine::TtsEngine

pub mod download;
pub mod engine;
pub mod timestamps;

/// The voice catalogue is the crate's; re-exported so the application keeps
/// one import path for it.
pub use piper_engine::catalog;
/// The text contract and chunk plan are the crate's.
pub use piper_engine::profile;

pub use engine::PiperEngine;
