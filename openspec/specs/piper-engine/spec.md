# piper-engine Specification

## Purpose
Covers the native in-process Piper engine (`piper-rs`, the zero-dependency
fallback when Silero is unavailable): bounded chunking of the normalized text
before inference so long text never requests an unbounded ONNX allocation,
paragraph pauses, word timestamps estimated per chunk over the concatenated
audio, and cancellation between chunks.
## Requirements
### Requirement: Bounded chunking by the engine's declared limit

The engine SHALL split the normalized text before inference using the limit it
declares next to its text code (`piper-engine`, `profile::CHUNK`) — currently
500 codepoints, chosen from peak-memory measurements because Piper's VITS
encoder grows activation memory quadratically with input length. The split
SHALL be performed by the shared splitter (see `text-chunking`), not by an
engine-local copy.

The split SHALL prefer, in order: sentence-ending punctuation (`.`, `!`, `?`)
followed by whitespace, then clause punctuation (`,`, `;`, `:`) followed by
whitespace, then any whitespace run; a hard split at the limit SHALL be used
only when the window contains no whitespace at all. A paragraph break (blank
line) SHALL always end the current chunk, even before the limit is reached.
Whitespace between chunks SHALL not be synthesized. Each chunk SHALL be
synthesized by a separate inference call, and the chunk plan SHALL be produced
once, by the crate's shared chunk driver, for both the application adapter
(which writes the audio into one WAV in chunk order) and the streaming
contract (which emits it through the sink). A chunk whose inference fails
SHALL fail the whole synthesis with that error; chunks already synthesized
SHALL be discarded.

#### Scenario: long text is split on sentence boundaries

- GIVEN a normalized text longer than the per-chunk limit containing
  sentence-ending punctuation
- WHEN the engine synthesizes it
- THEN the text is split into multiple chunks, each within the limit, every
  non-final chunk ends on a sentence boundary, and the concatenated audio is a
  single valid WAV

#### Scenario: paragraph break always ends the chunk

- GIVEN a normalized text shorter than the per-chunk limit containing a blank
  line between two paragraphs
- WHEN the engine synthesizes it
- THEN the text is split at the paragraph break into separate chunks, one per
  paragraph

#### Scenario: text without boundaries is hard-split

- GIVEN a normalized text longer than the per-chunk limit containing no
  sentence or clause punctuation in a split window (e.g. one long token)
- WHEN the engine synthesizes it
- THEN the text is still split into chunks within the limit and synthesis
  completes

#### Scenario: chunk inference failure fails the synthesis

- GIVEN a multi-chunk text where inference fails on some chunk
- WHEN the engine synthesizes the text
- THEN the synthesis fails with that chunk's error and no WAV is written

#### Scenario: limit comes from the engine's declaration

- GIVEN the engine declares a different codepoint limit
- WHEN the engine synthesizes a long text
- THEN the chunks honour the declared limit without editing engine code

#### Scenario: one chunk plan feeds both paths

- GIVEN the same text synthesized by the application adapter and through the
  streaming contract
- WHEN both run
- THEN both use the crate's chunk driver with the same limit, the same
  paragraph-break pauses and the same chunk order

### Requirement: Paragraph pauses by the engine's declared silence

The engine SHALL insert the silence it declares (`profile::CHUNK.pauses`,
currently 450 ms) into the audio between two chunks separated by a paragraph
break in the source text (espeak-ng reads blank lines as plain spaces, so the
model alone produces no paragraph pause). The pause SHALL be reflected in the
synthesis duration and in word timestamps, so the audio, the reported duration
and the timestamps stay aligned; through the streaming contract the pause SHALL
be emitted through the sink as zero samples. A sentence-boundary chunk
separation SHALL NOT get an inserted pause. A language-segment boundary pause
SHALL NOT be inserted while the profile routes every fragment `Narrate`.

#### Scenario: paragraph break produces an audible pause

- GIVEN a normalized text of two paragraphs separated by a blank line
- WHEN the engine synthesizes it
- THEN the audio contains a fixed silence between the paragraphs, the reported
  duration equals the silence plus both paragraphs' audio, and the second
  paragraph's word timestamps start after the silence

#### Scenario: sentence boundary gets no inserted pause

- GIVEN a multi-chunk text whose chunks are separated by single spaces
- WHEN the engine synthesizes it
- THEN no silence is inserted at those chunk boundaries

#### Scenario: pause value comes from the declaration

- GIVEN the engine declares a different `paragraph_ms`
- WHEN the engine synthesizes two paragraphs
- THEN the inserted silence equals the declared value

#### Scenario: the declared pause is zero samples on the stream

- GIVEN a two-paragraph text synthesized through the streaming contract
- WHEN the audio is captured from the sink
- THEN a run of zero samples at least as long as the declared pause separates
  the paragraphs

### Requirement: Chunked word timestamps

Word timestamps SHALL be estimated per chunk over that chunk's audio duration and shifted by
the accumulated duration of all preceding chunks, so timestamps are monotonically non-decreasing
across chunk boundaries and contiguous with the concatenated audio. Word positions SHALL be
offsets into the full normalized text (codepoint units), so the pipeline char mapping maps them
to original-text offsets exactly as single-chunk timestamps do.

#### Scenario: timestamps advance monotonically across chunk boundaries

- GIVEN a multi-chunk synthesis
- WHEN word timestamps are estimated
- THEN every word's start is at or after the previous word's end, and the first word after a
  chunk boundary starts at or after the accumulated duration of the preceding chunks

#### Scenario: timestamps map through char mapping

- GIVEN a multi-chunk synthesis with a pipeline char mapping
- WHEN word timestamps are estimated
- THEN each word's `original_pos` is the mapped original-text span for its full-normalized-text
  offsets, same as the single-chunk path

### Requirement: Cancellation between chunks

The engine SHALL support cancellation of in-flight synthesis between chunks: a
cancellation request SHALL cause the chunk loop to stop before the next chunk
inference with a typed cancellation error. A cancelled synthesis SHALL NOT
write any WAV at the output path, and the model lock SHALL be released
promptly so the next synthesis can start. Through the streaming contract the
request is the shared `CancelToken`: after it is observed no further sink call
SHALL happen and the call SHALL return `Error::Cancelled`, with the engine
instance staying usable.

#### Scenario: cancellation stops before the next chunk

- GIVEN a multi-chunk synthesis in progress
- WHEN cancellation is requested while chunk k is being synthesized
- THEN no chunk after k starts inference, the synthesis ends with a cancellation
  error, and the next synthesis attempt can acquire the model immediately after

#### Scenario: cancelled synthesis writes no audio

- GIVEN a multi-chunk synthesis that is cancelled mid-way
- WHEN the cancellation completes
- THEN no WAV file exists at the synthesis output path

#### Scenario: a cancelled contract call stream ends cleanly

- GIVEN a token cancelled from the first sink call
- WHEN the engine reaches the next chunk
- THEN no further sink call happens and the call returns `Error::Cancelled`

### Requirement: Voice bundle format and verification

A downloaded Piper voice SHALL be a bundle directory carrying
`manifest.json` alongside the `.onnx` model and its `.onnx.json` config. The
manifest SHALL record a `format_version` (currently 1), a model id and every
bundled file with its size and sha256. `piper_engine::PiperEngine::load` SHALL
verify the manifest and every listed file before opening the ONNX session and
SHALL never download or repair: a missing directory or manifest returns
`Error::BundleNotInstalled`, an unreadable or malformed manifest, a missing
listed file, a size mismatch or a sha256 mismatch returns
`Error::BundleCorrupt`, and a `format_version` other than 1 returns
`Error::BundleIncompatible { found, expected }`. The version SHALL be read
from a minimal header before the full manifest is deserialized.

The application SHALL write the manifest after a successful voice download and
SHALL backfill it once for a voice directory installed before the manifest
existed; that one-time write is the application's migration, not the engine's
`load`.

#### Scenario: a verified voice loads

- GIVEN a voice directory whose manifest lists the model and config with
  matching sizes and sha256 values
- WHEN `load` runs
- THEN the ONNX session opens and the engine reports the voice

#### Scenario: a tampered model is rejected

- GIVEN a voice directory whose model no longer matches its manifest sha256
- WHEN `load` runs
- THEN loading fails with `BundleCorrupt` naming the file, and no session is
  opened

#### Scenario: incompatible format is distinct

- GIVEN a manifest whose `format_version` is not 1
- WHEN `load` runs
- THEN loading fails with `BundleIncompatible { found, expected }`

#### Scenario: download writes the manifest

- GIVEN a voice downloaded into an empty directory
- WHEN the download completes
- THEN the directory contains a manifest listing both files with their sizes
  and sha256 values

#### Scenario: legacy voice gets the manifest once

- GIVEN a voice directory with both files and no manifest
- WHEN the application loads it for the first time
- THEN a manifest is written once and the following loads verify it without
  rewriting

### Requirement: Shared streaming contract

`piper_engine::PiperEngine` SHALL implement `tts_engine::StreamingEngine`. The
voice is the one the bundle directory carries: `load` verifies the bundle and
opens its model, `voices()` reports that single voice (id from the voice
directory, language `ru`), `sample_rate()` is the config's rate fixed for the
instance, `text_profile()` is `piper_engine::profile::PROFILE`,
`paragraph_pause()` is the declared `CHUNK.pauses.paragraph_ms`, and
`engine_id()` is `piper-native`.

`synthesize` SHALL validate the voice first (an id other than the loaded one
returns `VoiceUnknown` with the available id), then the text (empty or
whitespace-only text returns `InvalidText`); nothing SHALL reach the sink
before both checks pass. It SHALL drive the crate's chunk loop, emitting the
declared paragraph pause as zero samples and each decoded chunk through the
sink as soon as it is ready, clamped to `-1.0..=1.0`. The `CancelToken` SHALL
be polled before the first emit and before every chunk; after cancellation no
further sink call SHALL happen, the call SHALL return `Error::Cancelled`, and
the instance SHALL stay usable. `Summary::samples` SHALL equal the total
emitted samples, and `Summary::sample_rate` SHALL equal `sample_rate()`.

#### Scenario: identity and accessors come from the bundle

- GIVEN a voice directory loaded through the contract
- WHEN the accessors are read
- THEN `engine_id()` is `piper-native`, `voices()` is the single bundle voice,
  `sample_rate()` is the config rate, and `text_profile()` is the catalogue
  profile

#### Scenario: chunks stream progressively

- GIVEN a text longer than one chunk
- WHEN it is synthesized through the contract
- THEN the sink is called once per chunk, the first call carries less than a
  third of the audio, and `Summary::samples` equals the emitted sample count

#### Scenario: voice and text are validated before audio

- GIVEN an unknown voice and an empty text
- WHEN `synthesize` is called
- THEN it returns `VoiceUnknown` (the voice is checked first) with no sink
  call, and an empty text alone returns `InvalidText` with no sink call

#### Scenario: the conformance suite passes on a real voice

- GIVEN `PIPER_BUNDLE` points at a verified voice directory
- WHEN `piper-engine/tests/conformance.rs` runs
- THEN all twelve contract rules pass, and the suite skips when the variable is
  unset

### Requirement: Chunk progress reporting

The chunk driver SHALL expose `synthesize_chunked(text, rate, cancelled, synth,
sink)` and `synthesize_chunked_with_progress(text, rate, cancelled, synth, sink,
progress)`. `synth` SHALL render one chunk and return its samples; the driver
SHALL read the chunk bound from `profile::CHUNK`, emit the declared paragraph
pause as zero samples, clamp every sample to `-1.0..=1.0` and hand each chunk's
audio to `sink`; every emitted sample SHALL be at `rate`. Both entry points
SHALL use one chunk plan; `progress` SHALL receive `(0, N)` before the first
chunk and `(index + 1, N)` after each of the N chunks completes. Reports SHALL be
monotonic in `done` and SHALL end at `(N, N)` on success. `synthesize_chunked`
SHALL use a no-op callback.

The application adapter SHALL forward these reports to the queue card's
`ProgressSink` on the span-aware synthesis path, and its WAV writer SHALL be the
driver's sink. Its plain `synthesize` path SHALL stay silent because that path
has no queue card.

#### Scenario: A multi-chunk run reports progress

- GIVEN text that the splitter divides into several chunks
- WHEN `synthesize_chunked_with_progress` succeeds
- THEN the first report is `(0, N)`, each finished chunk advances `done` by one,
  and the last report is `(N, N)`

#### Scenario: A failing run does not report completion

- GIVEN a chunk inference that fails before every chunk has been synthesized
- WHEN `synthesize_chunked_with_progress` returns an error
- THEN no `(N, N)` completion report is emitted

#### Scenario: The plain path stays silent

- GIVEN a caller that uses `synthesize_chunked`
- WHEN the run succeeds
- THEN the driver performs the same chunking, pause and synthesis without a
  progress callback

