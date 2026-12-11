//! The engine trait: streaming-first synthesis behind a shared contract.

use std::path::Path;
use std::time::Duration;

use tts_contract::{TextProfile, TextReadability};

#[allow(unused_imports)] // `Error` appears in the rustdoc links below
use crate::error::{Error, Result};
use crate::types::{CancelToken, SampleRate, Summary, SynthesisInput, Voice};

/// A loaded in-process engine with one streaming synthesis entry.
///
/// # Contract
///
/// The contract is streaming-first: [`Self::synthesize`] emits through a sink,
/// so responsiveness and generation speed are the default, and a buffered
/// result is a collector built on top ([`Self::synthesize_to_buffer`]) rather
/// than a second mode.
///
/// The guarantees below are normative. The [`crate::conformance`] suite turns
/// each one into a named test, so an engine opts in with one line and a failure
/// names the rule it broke.
///
/// - **G1 — Output format and rate.** Every sink call carries contiguous mono
///   `f32` samples in `-1.0..=1.0` at [`Self::sample_rate`], which is fixed for
///   a loaded engine and equals the bundle manifest rate.
/// - **G2 — Completeness and accounting.** The concatenation of all sink calls
///   is the complete audio of the request, and [`Summary::samples`] equals
///   their total length with `Summary::sample_rate == sample_rate()`.
/// - **G3 — Engine-owned text processing.** Given normalized text and spans,
///   the engine alone decides sentence and chunk boundaries, span rendering,
///   markup and pauses, and declares the paragraph pause it inserts via
///   [`Self::paragraph_pause`]. Silence between chunks or paragraphs is emitted
///   as zero samples.
/// - **G4 — Progressive emission.** For a text longer than one internal chunk
///   the engine calls the sink at least once per chunk and never accumulates the
///   whole utterance before the first call. Checked concretely: a text of about
///   ten chunks produces at least three calls, the first carrying less than a
///   third of the total samples.
/// - **G5 — Cancellation.** The token is polled before the first emit and at
///   least once per emitted chunk. After it reports cancelled, no sink call
///   follows and the method returns [`Error::Cancelled`]; the instance stays
///   usable for a later call.
/// - **G6 — Validation before audio.** An unknown voice returns
///   [`Error::VoiceUnknown`] with the voice and the available ids, and empty or
///   unusable text returns [`Error::InvalidText`], both before the first sink
///   call and with nothing emitted. The voice is validated before the text.
/// - **G7 — Voices.** [`Self::voices`] is non-empty for a loaded bundle, ids are
///   unique, every listed id is accepted and no other id is.
/// - **G8 — Input contract.** The text is already normalized for
///   [`Self::text_profile`]; the engine does not expand digits, units or URLs
///   and does not transliterate Latin. Spans are sorted, non-overlapping
///   codepoint ranges inside the text; a kind the engine does not render is
///   ignored, never misrendered.
/// - **G9 — Sink contract.** The sink is a synchronous `FnMut(&[f32])` that
///   cannot fail; a host that must stop cancels the token (G5). The engine never
///   retains the slice and calls the sink only while `synthesize` runs.
/// - **G10 — Threading.** [`StreamingEngine`] is `Send`; `synthesize` takes
///   `&mut self` (one in-flight call per instance, enforced by the borrow
///   checker), the accessors take `&self`, and no thread affinity is required.
/// - **G11 — Bundle integrity.** [`Self::load`] verifies `manifest.json`
///   (format version, per-file size and sha256) before opening a session, never
///   downloads or repairs, and reports missing, corrupt and incompatible
///   bundles as distinct variants.
/// - **G12 — No panics.** Any UTF-8 text, voice id or span set returns audio or
///   a typed error; no panic and no abort.
///
/// The identities a host publishes come from [`Self::engine_id`] (for example
/// `gigaedge-tts`) and [`Self::sample_rate`]; the text contract it hands to the
/// pipeline comes from [`Self::text_profile`].
pub trait StreamingEngine: Send {
    /// Loads and verifies a bundle from `bundle`.
    ///
    /// Verification covers `manifest.json` and every listed file (size, then
    /// sha256) and happens before any acoustic session opens. The method never
    /// downloads or repairs a bundle. Missing, corrupt and incompatible bundles
    /// are distinct [`Error`] variants. An engine with extra knobs exposes them
    /// through inherent constructors; this entry stays the plain one.
    fn load(bundle: &Path) -> Result<Self>
    where
        Self: Sized;

    /// Stable machine identity, for example `gigaedge-tts`.
    fn engine_id(&self) -> &'static str;

    /// Output sample rate, fixed for the lifetime of the instance.
    fn sample_rate(&self) -> SampleRate;

    /// Voices advertised by the loaded bundle, in bundle order.
    fn voices(&self) -> &[Voice];

    /// The text contract this engine advertises to the pipeline.
    fn text_profile(&self) -> &'static TextProfile;

    /// Whether the text frontend can read `text`, and which character it
    /// would silently drop first.
    ///
    /// The answer comes from the engine's own alphabet (the bundle symbol
    /// table, the indexer, the voice's supported characters); the app never
    /// keeps a copy of it. The default is [`TextReadability::Unknown`]: an
    /// engine without a model alphabet (an eSpeak frontend) cannot answer,
    /// and guessing "readable" would hide a silent drop.
    fn text_readability(&self, text: &str) -> TextReadability {
        let _ = text;
        TextReadability::Unknown
    }

    /// Silence the engine inserts after a paragraph break, as zero samples.
    ///
    /// Planning data the engine declares rather than reads from a profile: the
    /// pipeline never inserts silence. [`Duration::ZERO`] means the engine
    /// narrates the break instead, so the conformance pause check does not
    /// apply.
    ///
    /// An engine that also declares a `Chunk` planning value MUST report the
    /// same paragraph pause here: the conformance check validates the audio
    /// against this method, so a mismatch would silently disable G3.
    fn paragraph_pause(&self) -> Duration;

    /// Synthesizes one request, emitting audio through `sink`.
    ///
    /// `input.text` is already normalized for [`Self::text_profile`]; spans are
    /// sorted, non-overlapping codepoint ranges inside the text. The engine
    /// alone decides sentence and chunk boundaries, span rendering, markup and
    /// pauses, and emits silence between chunks or paragraphs as zero samples.
    /// The sink is synchronous and cannot fail: a host that must stop cancels
    /// `cancel` instead.
    ///
    /// Validation happens before the first sink call: an unknown voice returns
    /// [`Error::VoiceUnknown`] and empty or unusable text returns
    /// [`Error::InvalidText`]. A cancelled call returns [`Error::Cancelled`].
    fn synthesize(
        &mut self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
        sink: &mut dyn FnMut(&[f32]),
    ) -> Result<Summary>;

    /// Buffers the whole stream and returns the samples.
    ///
    /// Provided for hosts that need one buffer: it is a collector over
    /// [`Self::synthesize`], not a separate synthesis mode.
    fn synthesize_to_buffer(
        &mut self,
        input: &SynthesisInput<'_>,
        voice: &str,
        cancel: &CancelToken,
    ) -> Result<Vec<f32>> {
        let mut samples = Vec::new();
        self.synthesize(input, voice, cancel, &mut |chunk| {
            samples.extend_from_slice(chunk);
        })?;
        Ok(samples)
    }
}
