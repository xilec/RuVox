# Delta: tts-engine

## MODIFIED Requirements

### Requirement: Streaming synthesis contract

Every in-process TTS engine SHALL implement `tts_engine::StreamingEngine`:
`load(&Path)` (static, verifying and never downloading), `engine_id()`,
`sample_rate() -> SampleRate`, `voices() -> &[Voice]`,
`text_profile() -> &'static TextProfile`, `paragraph_pause() -> Duration`
(silence the engine inserts after a paragraph break, emitted as zero samples;
`Duration::ZERO` means the engine narrates the break instead), and
`synthesize(&mut self, input: &SynthesisInput, voice: &str, cancel: &CancelToken, sink: &mut dyn FnMut(&[f32])) -> Result<Summary>`.

The contract SHALL be streaming-first: the sink call is the only synthesis
path, and a buffered result SHALL be the provided `synthesize_to_buffer`
collector rather than a second synthesis mode. The sink SHALL be a synchronous
callback that cannot fail; a host that must stop SHALL cancel the token. The
engine MUST NOT retain the slice after the call and MUST call the sink only
while `synthesize` runs. The trait SHALL require `Send`.

#### Scenario: One call streams through the sink

- GIVEN a loaded engine and a valid request
- WHEN `synthesize` runs
- THEN every chunk is delivered to the sink before the call returns and the
  call returns a `Summary` with the rate and the emitted sample count

#### Scenario: Collector is the buffered mode

- GIVEN a host that wants one buffer
- WHEN it calls `synthesize_to_buffer`
- THEN it receives exactly the samples the sink would have received, in order,
  with no extra failure mode

#### Scenario: Sink cannot fail

- GIVEN a sink that only records samples
- WHEN the engine synthesizes
- THEN the engine has no way to observe a sink error and stops only through the
  cancel token


### Requirement: Synthesis guarantees

The trait documentation and the conformance rules SHALL define the same twelve
guarantees, each as one named rule:

- **G1 — Output format and rate.** Every sink call carries contiguous mono
  `f32` samples in `-1.0..=1.0` at a rate fixed for the loaded engine and equal
  to the bundle manifest rate.
- **G2 — Completeness and accounting.** The concatenation of all sink calls is
  the complete audio; `Summary::samples` equals their total length and
  `Summary::sample_rate == sample_rate()`.
- **G3 — Engine-owned text processing.** The engine alone decides sentence and
  chunk boundaries, span rendering, markup and pauses, and declares the
  paragraph pause it inserts via `paragraph_pause()`; silence is emitted as zero
  samples.
- **G4 — Progressive emission.** A text longer than one internal chunk produces
  at least three sink calls with the first carrying less than a third of the
  total samples.
- **G5 — Cancellation.** The token is polled before the first emit and at least
  once per emitted chunk; after cancellation no sink call follows, the method
  returns `Error::Cancelled`, and the instance stays usable.
- **G6 — Validation before audio.** Unknown voice and empty or unusable text
  fail with their typed variants and nothing emitted, voice before text.
- **G7 — Voices.** `voices()` is non-empty, ids are unique, every listed id is
  accepted and no other id is.
- **G8 — Input contract.** The text is already normalized for the
  `text_profile`; spans are sorted non-overlapping ranges; unknown kinds are
  ignored, never misrendered.
- **G9 — Sink contract.** The sink is synchronous and cannot fail; the engine
  never retains the slice and calls it only while `synthesize` runs.
- **G10 — Threading.** The engine is `Send`; one in-flight call per instance,
  accessors on `&self`, no thread affinity.
- **G11 — Bundle integrity.** `load` verifies the manifest and every listed
  file before opening a session, never downloads or repairs, and reports the
  three bundle states as distinct variants.
- **G12 — No panics.** Any UTF-8 text, voice id or span set returns audio or a
  typed error.

#### Scenario: Long text emits progressively

- GIVEN a text of about ten internal chunks
- WHEN the engine synthesizes it
- THEN the sink is called at least three times and the first call carries less
  than a third of the total samples

#### Scenario: Cancel mid-stream stops before the next chunk

- GIVEN a token cancelled from the sink during the first call
- WHEN the engine reaches the next internal chunk
- THEN no further sink call happens and the call returns `Error::Cancelled`

#### Scenario: Validation happens before audio

- GIVEN an empty text and an unknown voice
- WHEN the request is validated
- THEN the voice error wins, no sink call happens and nothing is emitted

#### Scenario: Adversarial input never panics

- GIVEN NUL, emoji, combining marks, markup characters, a lone carriage return,
  a 4 KiB run, overlapping spans and an out-of-range span
- WHEN each is synthesized
- THEN the call returns audio or a typed error and never panics

