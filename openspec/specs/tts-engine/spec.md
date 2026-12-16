# tts-engine Specification

## Purpose

The runtime contract shared by every in-process TTS engine: one streaming
synthesis entry, the shared runtime types and error enum, and the conformance
suite that proves guarantees G1–G12 against a real bundle.
## Requirements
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
- THEN it receives non-empty samples from its own synthesis, in order and
  inside the sink range, within the length variation the engine's duration
  model allows, with no extra failure mode

#### Scenario: Sink cannot fail

- GIVEN a sink that only records samples
- WHEN the engine synthesizes
- THEN the engine has no way to observe a sink error and stops only through the
  cancel token

### Requirement: Shared runtime types

`tts-engine` SHALL own the runtime types hosts and engines agree on:
`SampleRate` (a `NonZeroU32` newtype), `Voice { id, language }`, a cloneable
`CancelToken` over `Arc<AtomicBool>`, `SynthesisInput { text, spans }` and
`Summary { sample_rate, samples }`.

A zero sample rate SHALL be unrepresentable: construction from `u32` SHALL
fail. The spans in `SynthesisInput` SHALL be documented as sorted,
non-overlapping codepoint ranges inside the text; an engine SHALL ignore a kind
it does not render and SHALL NOT panic on a malformed set. `Summary` SHALL
carry the sample count and the rate, never a floating-point duration.

#### Scenario: Zero rate is rejected

- GIVEN the value `0`
- WHEN it is converted into a `SampleRate`
- THEN the conversion fails and no zero-rate value exists

#### Scenario: Cancel token clones share the flag

- GIVEN a token and its clone
- WHEN the clone is cancelled
- THEN both report cancellation

### Requirement: Shared engine error

One `tts_engine::Error` enum SHALL carry the seven variants the in-process
engines already share: `BundleNotInstalled(PathBuf)`,
`BundleCorrupt(String)`, `BundleIncompatible { found, expected }`,
`VoiceUnknown { voice, available }`, `InvalidText(String)`,
`Synthesis(String)` and `Cancelled`. Engines adopting the trait SHALL re-export
this enum instead of declaring a local copy. Messages SHALL be
developer-facing English and SHALL carry the concrete file or tensor.

#### Scenario: Bundle states stay distinguishable

- GIVEN a missing directory, an unparseable manifest and an unsupported format
  version
- WHEN each is loaded
- THEN the three failures are `BundleNotInstalled`, `BundleCorrupt` and
  `BundleIncompatible` respectively, never one catch-all variant

#### Scenario: Unknown voice carries the catalogue

- GIVEN a voice id the bundle does not list
- WHEN synthesis validates the request
- THEN the error names the requested id and the available ids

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

### Requirement: Conformance suite

`tts_engine::conformance` SHALL provide one generic rule per guarantee
(`g1_output_format_and_rate` … `g12_no_panics`) and a `suite!` macro that
expands to a module `conformance` with one `#[test]` per rule, loading the
bundle once per test binary from an environment variable. With the variable
unset every test SHALL print a skip line and pass.

A failing rule SHALL panic with a self-describing report: the guarantee id, how
many scenarios failed, and for each failure the scenario name, the observed
behavior, the expectation and the usual fix. A model-free stub engine SHALL
fail all twelve rules in the crate's own tests, proving the harness exists
before an engine implements the trait. The documented host use cases (cold
load, missing or corrupt bundle, voice discovery, unknown voice, short text,
long progressive text, paragraph pauses, spans, empty text, cancel before and
mid-stream, reuse after cancel, sequential calls, `Send`, adversarial UTF-8,
self-cancelling sink) SHALL stay covered by the scenarios at no less than 80%.

#### Scenario: Macro generates the twelve tests

- GIVEN an engine test file with `tts_engine::conformance::suite!(Engine, "BUNDLE_ENV")`
- WHEN `cargo test` compiles it
- THEN the binary contains the twelve named tests and no extra test harness
  dependency is required

#### Scenario: Unset bundle skips

- GIVEN `BUNDLE_ENV` is unset
- WHEN a generated test runs
- THEN it prints a skip line and passes

#### Scenario: Failure names the rule and the fix

- GIVEN an engine that emits nothing
- WHEN G4 runs
- THEN the panic report starts with `[G4] progressive emission` and carries the
  observed call count, the expected shape and the hint to emit decoded chunks

### Requirement: Span annotations in the shared contract

`Span` and `SpanKind` SHALL live in `tts-contract` as plain data with no
dependency on the normalization crate. `tts-normalize` SHALL re-export them at
`pipeline::{Span, SpanKind}` so existing hosts and tests compile unchanged.

#### Scenario: Pipeline path is unchanged

- GIVEN the pipeline exports used by the application and the golden tests
- WHEN the span types move
- THEN `tts_normalize::pipeline::Span` and `tts_normalize::pipeline::SpanKind`
  remain the same types and every caller compiles without edits

#### Scenario: Contract stays data-only

- GIVEN the `tts-contract` crate
- WHEN it is built
- THEN it has no dependency on `tts-normalize`, an engine, ONNX Runtime or a
  model bundle

### Requirement: Timed synthesis extension

`tts_engine::TimedEngine` SHALL be an extension trait over `StreamingEngine`
with one entry point: `synthesize_timed(&mut self, input: &SynthesisInput,
voice: &str, cancel: &CancelToken, sink: &mut dyn FnMut(&[f32]), words: &mut
Vec<TimedWord>, progress: &mut dyn FnMut(u64, u64)) -> Result<Summary>`. The
sink, cancel token, validation order, `Summary` and threading guarantees SHALL
be identical to `StreamingEngine::synthesize` for the same request; the timed
call SHALL NOT create a second synthesis mode.

`TimedWord` SHALL carry `word`, `start`, `end`, `start_char` and `end_char`.
`start_char`/`end_char` SHALL be a half-open range in **codepoint** offsets of
`input.text` (not UTF-8 bytes), and `start`/`end` SHALL be seconds from the
start of the utterance. Words SHALL be appended in reading order, with
`end >= start`, non-overlapping times and ranges, and no word ending after the
audio duration. An engine that cannot align one chunk SHALL omit those words
rather than fail the synthesis.

`progress` SHALL report `(done, total)` in engine-defined chunks: `(0, total)`
before the first chunk, an increasing `done` as chunks complete, and
`(total, total)` on success. The engine SHALL NOT call `progress` after
cancellation or validation failure.

#### Scenario: Timed and plain paths produce the same audio

- GIVEN a loaded engine and one valid request
- WHEN the request is synthesized once through `synthesize` and once through
- THEN both calls return the same rate and sink-call pattern, their total
  sample counts stay within 10% (a duration predictor can vary between
  identical runs), and only the timed call fills `words`

#### Scenario: Word ranges count codepoints

- GIVEN the normalized text `ёж мир`, where the first word occupies two bytes
  per character
- WHEN `synthesize_timed` returns its words
- THEN the first word range is `0..2`, the second is `3..6`, and both words
  carry monotonic times inside the audio duration

#### Scenario: Cancellation stops a timed call

- GIVEN a token that is cancelled from the audio sink during the first chunk
- WHEN the engine reaches the next cancellation check
- THEN no further sink call, word or progress report follows, the call returns
  `Error::Cancelled`, and the instance still accepts a later call

#### Scenario: Validation precedes audio and words

- GIVEN an unknown voice and empty text
- WHEN `synthesize_timed` is called
- THEN it returns `Error::VoiceUnknown`, appends no words, calls neither sink
  nor progress, and validates the voice before the text

#### Scenario: Progress ends at the total

- GIVEN a request that the engine splits into several chunks
- WHEN `synthesize_timed` succeeds
- THEN progress starts at `(0, total)`, `done` never decreases, and the last
  report is `(total, total)`

### Requirement: Timed conformance suite

`tts_engine::conformance` SHALL provide named timed rules — word shape and
codepoint ranges, audio parity with `StreamingEngine`, cancellation, and
progress accounting — and a `timed_suite!` macro that expands to one `#[test]`
per rule for an engine implementing `TimedEngine`. The macro SHALL load the
bundle once per test binary from an environment variable and print a skip line
and pass when the variable is unset. The existing `suite!` macro and its twelve
G1–G12 tests SHALL remain unchanged and pass for an engine that implements only
`StreamingEngine`.

A failing timed rule SHALL panic with the same report format as the streaming
rules: rule id, failing scenario, observed behavior, expectation and fix.

#### Scenario: Timed suite opts in per engine

- GIVEN a test file with `tts_engine::conformance::timed_suite!(Engine, "BUNDLE_ENV")`
- WHEN `cargo test` compiles it
- THEN the binary contains the named timed tests in addition to the `suite!`
  tests and needs no extra test-harness dependency

#### Scenario: Unset bundle skips timed rules

- GIVEN `BUNDLE_ENV` is unset
- WHEN a generated timed test runs
- THEN it prints a skip line and passes

#### Scenario: Broken word ranges name the rule

- GIVEN an engine that emits byte offsets as codepoint offsets
- WHEN the word-shape rule runs
- THEN the report starts with the timed rule id and names the offending word
  range and the expectation

### Requirement: Text readability probe

The shared engine contract SHALL expose
`StreamingEngine::text_readability(&self, text: &str) -> TextReadability`, with
`TextReadability` defined in `tts-contract` as one of:

- `Readable` — the text frontend reads every character of the probe string;
- `Unreadable { character, char_index }` — the first character the frontend
  would silently drop, with its zero-based character index in the probe string;
- `Unknown` — the engine has no alphabet the contract can express.

The default implementation SHALL answer `Unknown`, so an engine without a model
alphabet needs no implementation and the conformance suite compiles unchanged.

An engine whose frontend filters against a model alphabet SHALL derive the
answer from its own table — Silero Native's bundle `frontend.json` symbol tail,
TeraTTS's indexer, GigaEdge's voice `supported_characters` — and never from a
copy of that table maintained elsewhere.

The probe SHALL mirror the frontend's own normalization (case folding, NFKD
where the frontend applies it, whitespace handling, stress and `^` markers), so
a string the frontend reads is never reported unreadable. It SHALL NOT report
whitespace: paragraph breaks belong to the chunker and every frontend
normalizes whitespace itself. It SHALL NOT start a model load — an engine
answers only when it is loaded, and the command layer maps a missing engine to
`Unknown`.

#### Scenario: The probe names the first dropped character

- GIVEN a loaded Silero Native engine whose symbol tail lacks `|`
- WHEN `text_readability("привет | мир")` is called
- THEN the result is `Unreadable { character: '|', char_index: <index of the pipe> }`

#### Scenario: A readable string is not reported

- GIVEN a loaded Silero Native engine
- WHEN `text_readability("Привет, мир!")` is called
- THEN the result is `Readable` (the frontend case-folds before filtering)

#### Scenario: An engine without an alphabet answers unknown

- GIVEN an engine with no model alphabet
- WHEN `text_readability` is called for any string
- THEN the result is `Unknown`

### Requirement: Single-quote folding follows the engine profile

`TextProfile` SHALL carry `single_quote: SingleQuote` (`Keep` or
`FoldToDouble`). With `FoldToDouble` the normalization pipeline SHALL rewrite a
straight single quote — both a typed `'` and the typographic `‘`/`’` — to `"`,
so an engine whose text stage handles the double quote but has no reading for
the single one receives a character it reads instead of silently dropping it.
`Keep` leaves the quote untouched. GigaEdge's profile SHALL set `FoldToDouble`
(its model alphabet has no `'`); every other engine profile SHALL keep the
quote.

#### Scenario: GigaEdge receives the double quote

- GIVEN the GigaEdge text profile
- WHEN the pipeline normalizes `'цитата'`
- THEN the text handed to the engine is `"цитата"`
- AND the readability probe does not report the quotes

#### Scenario: Other engines keep the quote

- GIVEN the Silero or TeraTTS text profile
- WHEN the pipeline normalizes `'цитата'`
- THEN the text still contains `'`

### Requirement: Parentheses handling follows the engine profile

`TextProfile` SHALL carry `parentheses: Parentheses` (`Keep` or `Drop`). With
`Drop`, the normalization pipeline SHALL drop prose parentheses as a word
boundary, so an engine whose model alphabet lacks them (Silero) neither reports
them as unreadable in the preview nor glues the surrounding words. `Keep`
leaves parentheses to the engine. The Silero sidecar and native profiles SHALL
set `Drop`; TeraTTS, GigaEdge and the test-only native profile SHALL set `Keep`.

#### Scenario: Silero preview no longer reports a parenthesis

- GIVEN the active Silero Native profile declares `parentheses: Drop`
- WHEN the preview normalizes "Вызови getUserData() через API"
- THEN the normalized text is "Вызови гет юзер дата через эй пи ай"
- AND the readability probe reports no unreadable character

#### Scenario: GigaEdge keeps prose parentheses

- GIVEN the GigaEdge profile declares `parentheses: Keep`
- WHEN the pipeline normalizes "Вызови getUserData() через API"
- THEN the text handed to the engine is "Вызови гет юзер дата() через эй пи ай"

