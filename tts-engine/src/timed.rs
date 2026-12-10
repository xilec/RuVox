//! Optional timing extension over the streaming contract.
//!
//! A host that highlights words asks an engine through [`TimedEngine`] instead
//! of switching to an engine-specific API. The audio path is still
//! [`StreamingEngine::synthesize`]: the same sink, cancel token, validation
//! order and [`Summary`] apply, and the timing data is an addition rather than
//! a second synthesis mode.

use crate::engine::StreamingEngine;
use crate::error::Result;
use crate::types::{CancelToken, Summary, SynthesisInput, TimedWord};

/// A streaming engine that can report word timings for one request.
///
/// # Contract
///
/// - The audio, validation and cancellation guarantees are exactly those of
///   [`StreamingEngine::synthesize`] for the same request. Nothing reaches the
///   sink, `words` or `progress` before validation passes.
/// - `words` is append-only and uses normalized-text **codepoint** ranges. The
///   words arrive in reading order; a chunk whose alignment failed is omitted
///   instead of failing the synthesis.
/// - `progress` reports `(done, total)` in engine-defined chunks: `(0, total)`
///   before the first chunk and `(total, total)` on success. `done` never
///   decreases and no report follows cancellation.
/// - The timed call costs a duration estimate per word; hosts without
///   highlighting should stay on [`StreamingEngine::synthesize`].
pub trait TimedEngine: StreamingEngine {
    /// Synthesizes one request through the streaming sink and appends its word
    /// timings and chunk progress.
    fn synthesize_timed(
        &mut self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
        sink: &mut dyn FnMut(&[f32]),
        words: &mut Vec<TimedWord>,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Summary>;
}
