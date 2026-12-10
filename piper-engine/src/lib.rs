//! In-process Piper TTS voices on ONNX Runtime.
//!
//! A Piper *voice bundle* is a directory `<voices_dir>/<voice>/` holding the
//! VITS model (`ru_RU-<voice>-medium.onnx`), its config (`…onnx.json`) and
//! `manifest.json` — the integrity record the shared engine contract verifies
//! before a session opens. The crate owns the text profile and the chunk
//! bound ([`profile`]), the voice catalogue ([`catalog`]), the bundle format
//! ([`manifest`]), the chunked streaming driver ([`chunked`]) and the
//! [`StreamingEngine`](tts_engine::StreamingEngine) implementation
//! ([`PiperEngine`]).
//!
//! The application keeps what is presentation, not synthesis: streaming the
//! samples into a WAV/Opus file, word timestamps and progress events.

pub mod catalog;
pub mod chunked;
pub mod engine;
pub mod manifest;
pub mod profile;

pub use engine::PiperEngine;
