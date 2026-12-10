# Silero Native Engine Specification

## Purpose

Specifies the in-process Silero TTS v5 engine (`silero-native/` crate) running on
ONNX Runtime from a pre-exported model bundle: bundle format and verification,
text frontend parity with the upstream Python frontend, the synthesis output
contract shared with the `ttsd` engine, supported speakers and sample rates,
word timestamps, and edge-case handling.
## Requirements
### Requirement: Model Bundle Format and Verification

The engine SHALL load from a model bundle directory containing:
`tts_main.onnx`, `istft.onnx`, `pqmf_24k.onnx`, `pqmf_8k.onnx`,
`homosolver.onnx`, `accentor_tensor.onnx`, the accentor dictionaries
(`exceptions.gz`, `homodict.json`, `frontend.json`), and `manifest.json`. The
manifest SHALL record the upstream model version, per-file sha256, ONNX opset,
the source `.pt` hash, the export date and a `format_version`. A manifest
without `format_version` SHALL be read as version 1, so bundles exported before
the field existed keep loading; a present value other than 1 MUST fail with
`Error::BundleIncompatible { found, expected }`. The version SHALL be read
from a minimal header before the full manifest is deserialized, so a manifest
that carries only an unsupported version reports incompatibility rather than a
parse error.

Before loading, the engine SHALL verify every file against the manifest
sha256; a mismatch MUST fail loading with a typed error, never silently load a
corrupt file. A missing directory or manifest SHALL fail with
`Error::BundleNotInstalled`, an unreadable or malformed manifest, a missing
listed file, a size mismatch and a sha256 mismatch with
`Error::BundleCorrupt`. All bundle errors SHALL use the shared
`tts_engine::Error` variants; the engine SHALL NOT keep a local error enum.

#### Scenario: valid bundle loads

- GIVEN a bundle directory whose files match the manifest checksums
- WHEN the engine loads the bundle
- THEN all ONNX sessions initialize and the engine reports ready

#### Scenario: corrupted file is rejected

- GIVEN a bundle where `tts_main.onnx` does not match its manifest sha256
- WHEN the engine loads the bundle
- THEN loading fails with `BundleCorrupt` naming the mismatched file

#### Scenario: legacy manifest without a format version

- GIVEN a bundle whose manifest has no `format_version` field
- WHEN the engine loads the bundle
- THEN the bundle is treated as format version 1 and loads

#### Scenario: incompatible format version is distinct

- GIVEN a manifest whose `format_version` is not 1
- WHEN the engine loads the bundle
- THEN loading fails with `BundleIncompatible { found, expected }` and no
  session is opened

### Requirement: Text Frontend Parity

The engine's text frontend SHALL reproduce the upstream v5 Russian frontend:
lowercasing, symbol filtering against the model alphabet, dash
normalization, stress placement via the ngram accentor (dictionaries +
`accentor_tensor.onnx`), homograph disambiguation via the HomoSolver BERT,
and ё handling. Explicit `+` stress markers in the input SHALL take
priority over automatic placement. SSML and `[[...]]` phonetic inserts are
NOT supported; unsupported markup MUST be stripped or rejected with a typed
error rather than mispronounced.

#### Scenario: automatic stress is applied

- GIVEN the input text "замок" without stress markers
- WHEN the frontend processes it in a homograph context ("открыть замок")
- THEN the frontend output matches the upstream Python frontend output
  symbol-for-symbol (verified by golden fixtures)

#### Scenario: explicit stress marker wins

- GIVEN the input text "з+амок"
- WHEN the frontend processes it
- THEN the explicit stress is preserved and automatic placement is not
  applied to that word

### Requirement: Synthesis Output Contract

`SileroNative::synthesize(text, speaker, sample_rate)` SHALL return the WAV
audio bytes, word-level timestamps, and total duration, using the same
output contract as the Python `ttsd` engine (`OkSynthesize`) so that
callers in `src-tauri/src/tts/` are engine-agnostic. Synthesis SHALL run
off the async runtime (blocking thread) and MUST NOT propagate a panic
across the engine boundary. Failures SHALL be the shared
`tts_engine::Error` variants: an unknown speaker is `VoiceUnknown` with the
available speakers, empty or unusable text is `InvalidText`, an unsupported
sample rate is `InvalidText`, and an inference failure is `Synthesis`.

#### Scenario: output shape matches the ttsd contract

- GIVEN a loaded engine
- WHEN `synthesize` completes for a valid input
- THEN the result carries WAV bytes at the requested sample rate,
  timestamps in the `WordTimestamp` shape, and `duration_sec` consistent
  with the audio length

#### Scenario: engine panic is contained

- GIVEN an internal failure inside ONNX Runtime during synthesis
- WHEN the panic/unwind reaches the engine boundary
- THEN `synthesize` returns a typed `Synthesis` error and the engine
  remains usable for subsequent calls

#### Scenario: unknown speaker is a shared voice error

- GIVEN a loaded engine
- WHEN `synthesize` is called with speaker "unknown"
- THEN the call fails with `Error::VoiceUnknown` listing the bundle speakers

### Requirement: Speakers and Sample Rates

The engine SHALL support the five upstream v5 speakers (`aidar`, `baya`,
`kseniya`, `xenia`, `eugene`) and the sample rates 8000, 24000, and 48000
(24000 and 8000 via the PQMF path). The engine's default sample rate SHALL
be 24000. An unknown speaker or unsupported sample rate MUST fail with a
typed error before synthesis starts. Through the shared streaming contract
the instance has one fixed rate: `StreamingEngine::load` SHALL use 24000 Hz,
and the public `load_with_rate(bundle, chunk_limit, rate)` SHALL construct an
instance whose contract rate is the requested one of the three supported
values; the inherent `synthesize(text, speaker, sample_rate)` SHALL keep
accepting a rate per call.

#### Scenario: default sample rate

- GIVEN a config without an explicit native-engine sample rate
- WHEN the engine is used
- THEN synthesis runs at 24000 Hz

#### Scenario: unknown speaker rejected

- GIVEN a loaded engine
- WHEN `synthesize` is called with speaker "unknown"
- THEN the call fails naming the speaker

#### Scenario: contract instance keeps its declared rate

- GIVEN an engine loaded with `load_with_rate(…, 48 000)`
- WHEN it is used through the streaming contract
- THEN `sample_rate()` reports 48 000 Hz and every emitted stream is at that
  rate

### Requirement: Word Timestamps

Word-level timestamps SHALL be derived from the model's own duration
predictor output (`dur_hat`, the 4th output of `tts_main.onnx`): per-symbol
durations converted to integer frame counts exactly as the exported graph
renders them (round-half-up, sos/eos clamps already applied in-graph), at
12.5 ms per frame. Symbol ranges SHALL be aggregated into word ranges using
the word boundaries known to the frontend, and converted to seconds. Because
the frame timeline is pre-ISTFT at 48 kHz and PQMF downsampling is
time-preserving, timestamps in seconds SHALL be identical across the 8000,
24000, and 48000 output sample rates; the last word's `end` SHALL be clamped
to the actual synthesized `duration_sec`. The output shape is unchanged:
`WordTimestamp` with `start`/`end` in seconds (millisecond rounding),
monotonically non-decreasing and non-overlapping, mapped back to
original-text codepoint positions via the existing `char_mapping` mechanism.

#### Scenario: word boundaries follow model durations

- GIVEN a synthesized chunk with a `dur_hat` vector
- WHEN timestamps are computed
- THEN each word's `start`/`end` equal the cumulative per-symbol integer
  frame counts of its symbols (times 12.5 ms), not a character-proportional
  share of the chunk duration

#### Scenario: timestamps cover the spoken text

- GIVEN a synthesized entry with a char mapping
- WHEN timestamps are computed
- THEN every word of the spoken text has a timestamp with monotonically
  non-decreasing `start`/`end`, and the last `end` does not exceed
  `duration_sec`

#### Scenario: frame counts match the rendered waveform

- GIVEN a synthesized chunk
- WHEN per-symbol integer frame counts are summed
- THEN the total equals the chunk's rendered waveform length in frames
  (audio samples / 600), and the final word `end` is clamped to
  `duration_sec` when PQMF downsampling rounds the sample count

#### Scenario: timestamps are sample-rate invariant

- GIVEN the same text synthesized at 48000, 24000, and 8000 Hz
- WHEN timestamps are compared
- THEN word `start`/`end` values in seconds are equal across sample rates
  within millisecond rounding

#### Scenario: accuracy against the model reference

- GIVEN the golden parity phrase set with reference `dur_hat` captured in
  the fixtures
- WHEN word onsets derived by the engine are compared to onsets derived
  from the reference `dur_hat`
- THEN they agree within 50 ms for every phrase

#### Scenario: zero-duration words stay ordered

- GIVEN an input containing symbols the model assigns zero frames to
- WHEN timestamps are computed
- THEN such words get `start == end` at the current timeline position and
  the overall sequence remains sorted and non-overlapping

### Requirement: Edge Cases

The frontend and synthesis SHALL handle: empty input (typed `bad_input`,
no inference), single-vowel words, inputs whose predicted durations contain
zeros (durations clamped inside the exported graph before
`repeat_interleave`), and inputs longer than one chunk. Long-text splitting
SHALL use the shared splitter (see `text-chunking`) parameterized by the Silero
text profile — 900 codepoints, no inserted pauses — instead of an engine-local
copy; the engine synthesizes chunk by chunk and concatenates the audio with
monotonically shifted timestamps. Because the exported `tts_main.onnx` bakes a
5000-frame positional table, a chunk that still overflows it MUST be split
recursively until it fits. Newline collapsing before the frontend
(`sanitize_for_silero`) SHALL remain an engine-side step: it exists because the
model's char-level tokenizer does not handle control characters, not because
the pipeline decided anything about the text.

#### Scenario: empty input rejected

- GIVEN a loaded engine
- WHEN `synthesize` is called with an empty or whitespace-only string
- THEN the call fails with `bad_input` and no ONNX session runs

#### Scenario: zero durations clamped

- GIVEN an input for which the duration predictor outputs zeros for some
  symbols (e.g. punctuation-only spans)
- WHEN synthesis runs
- THEN the zero durations are clamped to the model minimum and the output
  waveform matches the upstream reference within the parity threshold

#### Scenario: long text is chunked

- GIVEN an input longer than 900 characters
- WHEN synthesis runs
- THEN the text is split on sentence boundaries, each chunk is synthesized
  separately, and the result is a single waveform with monotonically
  increasing word timestamps whose last `end` does not exceed the total
  duration

#### Scenario: multiline input does not glue words

- GIVEN an input containing newlines (e.g. multi-paragraph text)
- WHEN the frontend prepares it
- THEN newlines are replaced with spaces (mirroring ttsd's
  `sanitize_for_silero`) before symbol filtering, so adjacent words are
  never concatenated

#### Scenario: splitting is shared, not local

- GIVEN the crate's sources
- WHEN the chunk splitter is located
- THEN it comes from the shared crate parameterized by the Silero profile, and
  no local copy of the split algorithm remains

### Requirement: Shared streaming contract

The engine SHALL implement `tts_engine::StreamingEngine` on
`SileroNative`. Loading through the contract SHALL go through the verified
bundle path with the default contract rate of 24 000 Hz and the crate's
declared chunk bound (`silero_native::profile::CHUNK`), and SHALL report a
missing, corrupt or incompatible bundle as the shared typed variants.

The contract accessors SHALL report the engine identity
`silero-native-v5`, the fixed instance rate, the bundle speakers as voices in
bundle order with language `ru`, the engine text profile
`silero_native::profile::PROFILE`, and a zero paragraph pause — the engine
narrates the break instead of inserting silence, which
`CHUNK.pauses.paragraph_ms` declares as 0.

`synthesize` SHALL validate the voice first (an unknown id returns
`VoiceUnknown` with every bundle speaker), then the text (empty,
whitespace-only or markup-only text returns `InvalidText`); nothing SHALL
reach the sink before both checks pass. It SHALL strip the unsupported markup,
split the text with the shared splitter at the crate's chunk bound, synthesize
chunk by chunk (including the positional-table re-split) and emit every
decoded chunk through the sink as soon as it is ready, clamped to
`-1.0..=1.0`. The `CancelToken` SHALL be polled before the first emit and
before every chunk; after cancellation no further sink call SHALL happen, the
call SHALL return `Error::Cancelled`, and the instance SHALL stay usable.
`Summary::samples` SHALL equal the total emitted samples, and
`Summary::sample_rate` SHALL equal `sample_rate()`.

#### Scenario: identity and accessors come from the bundle

- GIVEN a loaded bundle
- WHEN the contract accessors are read
- THEN `engine_id()` is `silero-native-v5`, `sample_rate()` is 24 000 Hz,
  `voices()` lists the bundle speakers, `text_profile()` is
  `silero_native::profile::PROFILE`, and `paragraph_pause()` is zero

#### Scenario: decoded chunks are emitted progressively

- GIVEN a text longer than one chunk
- WHEN it is synthesized through the contract
- THEN the sink is called once per decoded chunk, the first call carries less
  than a third of the audio, and `Summary::samples` equals the emitted sample
  count

#### Scenario: cancellation stops between chunks

- GIVEN a token cancelled from the first sink call
- WHEN the next chunk would start
- THEN no further sink call happens, the call returns `Error::Cancelled`, and
  a later call on the same instance succeeds

#### Scenario: voice and text are validated before audio

- GIVEN an unknown voice and an empty text
- WHEN `synthesize` is called
- THEN it returns `VoiceUnknown` (the voice is checked first) with no sink
  call, and an empty text alone returns `InvalidText` with no sink call

#### Scenario: the conformance suite passes on a real bundle

- GIVEN `SILERO_NATIVE_BUNDLE` points at a verified bundle
- WHEN `silero-native/tests/conformance.rs` runs
- THEN all twelve contract rules pass, and the suite skips when the variable
  is unset

### Requirement: Chunk progress reporting

The crate SHALL expose `SileroNative::synthesize_with_progress(text, speaker,
sample_rate, progress)` alongside `synthesize`. Both SHALL use one chunk plan;
`progress` SHALL receive `(0, N)` before the first chunk and
`(index + 1, N)` after each of the N top-level chunks completes. Reports SHALL
be monotonic in `done` and SHALL end at `(N, N)` on success. `synthesize` SHALL
use a no-op callback.

The application adapter SHALL forward these reports to the queue card's
`ProgressSink` on the span-aware synthesis path. Its plain `synthesize` path
SHALL stay silent because that path has no queue card.

#### Scenario: A multi-chunk run reports progress

- GIVEN text that the splitter divides into several chunks
- WHEN `synthesize_with_progress` succeeds
- THEN the first report is `(0, N)`, each finished chunk advances `done` by one,
  and the last report is `(N, N)`

#### Scenario: A failing run does not report completion

- GIVEN a run that fails before every chunk has been synthesized
- WHEN `synthesize_with_progress` returns an error
- THEN no `(N, N)` completion report is emitted

#### Scenario: The plain path stays silent

- GIVEN a caller that uses `synthesize`
- WHEN the run succeeds
- THEN the engine performs the same chunking and synthesis without a progress
  callback

