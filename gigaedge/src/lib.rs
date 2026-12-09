//! GigaEdge TTS engine: a 24 kHz Russian VITS model on ONNX Runtime with the
//! pronunciation stage of its frontend and word timestamps derived from the
//! model's durations.
//!
//! The crate is a port of the text-side parts of the upstream C++ SDK that
//! affect pronunciation (stress, ё, homographs, sentence splitting, pauses);
//! normalization stays in `tts-normalize`. The application adapter
//! (`src-tauri/src/tts/gigaedge/`) maps the engine to `TtsEngine`.
//!
//! Behavior is specified in `openspec/specs/gigaedge-engine/`.

pub mod acoustic;
pub mod bundle;
pub mod engine;
pub mod error;
pub mod format;
pub mod profile;
pub mod text;
pub mod voice;

pub use bundle::{Bundle, Manifest, ManifestFile, Voice};
pub use engine::{Engine, EngineParams, Synthesis, WordTiming};
pub use error::{Error, Result};
pub use voice::VoiceConfig;
