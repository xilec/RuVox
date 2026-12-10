//! Errors surfaced by the silero-native engine.
//!
//! The crate adopts the shared [`tts_engine::Error`] — an engine implementing
//! the streaming contract re-exports the shared enum instead of declaring a
//! local copy — and keeps a small extension trait that turns ONNX Runtime
//! failures into its `Synthesis` variant.

use ort::Error as OrtError;

pub use tts_engine::{Error, Result};

/// Converts an ONNX Runtime failure into the shared synthesis error.
pub fn from_ort(error: OrtError) -> Error {
    Error::Synthesis(format!("onnx runtime error: {error}"))
}

/// Maps an `ort` result into the crate result.
///
/// The shared enum has no ORT-specific variant, so every session, tensor and
/// output-extraction failure lands in `Synthesis` with the runtime message.
pub trait OrtResultExt<T> {
    /// Converts the failure into [`Error::Synthesis`].
    fn ort(self) -> Result<T>;
}

impl<T> OrtResultExt<T> for std::result::Result<T, OrtError> {
    fn ort(self) -> Result<T> {
        self.map_err(from_ort)
    }
}
