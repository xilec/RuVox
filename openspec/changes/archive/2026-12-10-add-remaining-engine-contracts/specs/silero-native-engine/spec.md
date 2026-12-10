# Delta: silero-native-engine

## MODIFIED Requirements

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

## ADDED Requirements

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
