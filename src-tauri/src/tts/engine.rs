//! Engine-agnostic interface for the TTS layer.
//!
//! Four concrete impls exist:
//! - [`crate::tts::supervisor::TtsSupervisor`] — Silero, runs as a Python
//!   `ttsd` sidecar that can die and respawn.
//! - [`crate::tts::silero_native::SileroNativeEngine`] — Silero v5, runs
//!   in-process via the `silero-native` crate on ONNX Runtime.
//! - [`crate::tts::teratts::TeraTtsEngine`] — TeraTTSv2, runs in-process via
//!   the `teratts` crate on ONNX Runtime.
//! - [`crate::tts::gigaedge::GigaEdgeEngine`] — GigaEdge, runs in-process via
//!   the `gigaedge` crate on ONNX Runtime.
//!
//! [`crate::state::AppState::tts`] holds a `Arc<dyn TtsEngine>` so the rest of
//! the codebase (commands, synthesis worker, tray) is engine-agnostic.

use std::sync::Arc;

use async_trait::async_trait;

use super::{CharMappingEntry, ModelInfo, ProgressSink, SynthesizeOutput, TtsError};
use crate::pipeline::Span;

use crate::tts::profiles;
use tts_contract::{TextProfile, TextReadability};

pub use tts_normalize::EngineKind;

/// Engine-agnostic TTS interface.
///
/// All methods are async and return [`TtsError`]. Implementations must be
/// `Send + Sync` so the engine can be shared via `Arc<dyn TtsEngine>` across
/// the Tokio runtime.
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait TtsEngine: Send + Sync {
    /// Identifies the concrete engine. Cheap. Called for logs/events and for
    /// engine-aware decisions (the input length limit gates on it), so it must
    /// reflect the actually-active engine at call time.
    fn kind(&self) -> EngineKind;

    /// The text contract of the active engine: what it reads itself and what
    /// the pipeline must rewrite on its behalf.
    ///
    /// Default: the registry entry for [`Self::kind`]. A wrapper that moves
    /// between engines (the switcher) therefore reports the profile of the
    /// engine that is active right now, and an engine with a bespoke contract
    /// overrides this method.
    fn text_profile(&self) -> &'static TextProfile {
        profiles::profile_for(self.kind())
    }

    /// Whether the text frontend of the active engine can read `text`, and
    /// which character it would silently drop first.
    ///
    /// Default: [`TextReadability::Unknown`] — an engine without a model
    /// alphabet (the eSpeak frontend) cannot answer, and guessing "readable"
    /// would hide a silent drop. An engine that is not loaded yet answers
    /// `Unknown` too: the probe never starts a load.
    async fn text_readability(&self, text: String) -> TextReadability {
        let _ = text;
        TextReadability::Unknown
    }

    /// Load the model. Idempotent — calling it twice should be a no-op.
    /// Implementations should emit `model_loading` → `model_loaded` /
    /// `model_error` events themselves if they want UI feedback.
    async fn warmup(&self) -> Result<(), TtsError>;

    /// Run the warmup in the background, mirroring the
    /// `model_loading` → `model_loaded` / `model_error` lifecycle that the
    /// frontend expects on startup. Returns immediately; the warmup runs in
    /// a detached task.
    async fn spawn_initial_warmup(&self);

    /// Synthesize `text` and write the WAV file to `out_wav`.
    ///
    /// `voice` is the engine-specific voice id (`xenia` for Silero,
    /// `ru_m5` for TeraTTS, etc.). `char_mapping` is the optional pipeline
    /// bridge for mapping normalized text positions back to original-text
    /// offsets in the returned word timestamps.
    async fn synthesize(
        &self,
        text: String,
        voice: String,
        sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
    ) -> Result<SynthesizeOutput, TtsError>;

    /// Synthesize a text that carries pipeline spans, when the engine can use
    /// them. The default ignores the spans and calls [`Self::synthesize`], so
    /// engines that never receive `Native` spans (all Russian-only profiles)
    /// need no override. `voice` is used for every language segment: a
    /// TeraTTS voice reads both Russian and English, so only the tag changes.
    ///
    /// `progress` receives the run's stage progress: an engine that knows its
    /// chunk plan reports each finished chunk, the others ignore it and the
    /// queue card stays on the stage name without an estimate.
    #[allow(clippy::too_many_arguments)]
    async fn synthesize_spans(
        &self,
        text: String,
        spans: Vec<Span>,
        voice: String,
        sample_rate: u32,
        out_wav: String,
        char_mapping: Option<Vec<CharMappingEntry>>,
        progress: ProgressSink,
    ) -> Result<SynthesizeOutput, TtsError> {
        let _ = spans;
        let _ = progress;
        self.synthesize(text, voice, sample_rate, out_wav, char_mapping)
            .await
    }

    /// Identity of the loaded model/voice, when the engine can report it
    /// cheaply (no file hashing on the synthesis path). `voice` is the same
    /// engine-specific voice id `synthesize` receives; engines whose model
    /// identity is voice-independent (silero-native bundle) ignore it. `None`
    /// means the engine cannot report an identity — the generation-params
    /// snapshot renders it as absent. Default impl: `None` (engines with no
    /// exposed model identity, and test stubs).
    ///
    /// Async so engine wrappers (the switcher) can delegate to the engine
    /// that is current at call time; concrete engines resolve theirs without
    /// blocking awaits.
    async fn model_info(&self, voice: &str) -> Option<ModelInfo> {
        let _ = voice;
        None
    }

    /// Forcibly terminate the engine's current in-flight work (for Silero,
    /// the ttsd subprocess). Default is a no-op: engines with no external
    /// subprocess (test stubs) have nothing to kill. Called by
    /// `cancel_synthesis` when the cancelled entry had entered the TTS stage.
    async fn kill_current(&self) {}

    /// Graceful shutdown. After this call the engine should release model
    /// memory / subprocess handles and refuse subsequent requests.
    async fn shutdown(&self) -> Result<(), TtsError>;
}

/// Convenience alias for a shared dynamic-dispatch engine handle.
pub type SharedEngine = Arc<dyn TtsEngine>;

/// Probe a loaded engine's text frontend off the async reactor.
///
/// The probe walks the alphabet table and the engines are not cheap to share
/// for CPU work, so it runs on a blocking thread under the engine's own mutex —
/// the same mutex a whole article's synthesis holds. The probe therefore only
/// *tries* to take it: a long synthesis must not freeze the preview pane, and
/// `Unknown` (a state the dialog does not warn about) is the honest answer while
/// is busy.
pub async fn probe_readability<E, F>(
    engine: Option<Arc<parking_lot::Mutex<E>>>,
    probe: F,
) -> TextReadability
where
    E: Send + 'static,
    F: FnOnce(&E) -> TextReadability + Send + 'static,
{
    let Some(engine) = engine else {
        return TextReadability::Unknown;
    };
    tokio::task::spawn_blocking(move || match engine.try_lock() {
        Some(guard) => probe(&guard),
        None => TextReadability::Unknown,
    })
    .await
    .unwrap_or(TextReadability::Unknown)
}
