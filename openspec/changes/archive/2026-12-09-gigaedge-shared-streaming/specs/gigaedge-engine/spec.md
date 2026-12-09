# Delta: gigaedge-engine

## ADDED Requirements

### Requirement: Shared streaming contract

The engine SHALL implement `tts_engine::StreamingEngine`. Loading SHALL go
through the same verified bundle path as the inherent constructor and report a
missing, corrupt or incompatible bundle as the shared typed error variants.

The contract accessors SHALL report the engine identity `gigaedge-tts`, the
manifest sample rate, the manifest voices in manifest order with language
`ru`, the engine text profile `gigaedge::profile::PROFILE`, and the 500 ms
paragraph pause its sentence splitter inserts, pinned to
`gigaedge::profile::CHUNK.pauses.paragraph_ms` by a unit test.

`synthesize` SHALL validate in order: the voice (an unknown id returns
`VoiceUnknown` with the requested id and the available ids), the text (empty,
whitespace-only or unreadable text returns `InvalidText`), then the
cancellation token. Nothing SHALL reach the sink before those checks pass.

After validation the engine SHALL own the text plan: it splits the normalized
text into sentences under its own limit (180 codepoints by default, never
above the 400-codepoint acoustic ceiling), stresses and prepares
each phrase, and emits every decoded acoustic window through the sink as soon
as the model returns it, instead of accumulating the utterance. Silence between
sentences SHALL be emitted as zero samples of the declared length. The input
spans SHALL be ignored: the Russian-only frontend renders no language segments
and no markup, and `<` and `>` are ordinary characters.

The cancellation token SHALL be polled before the first emit, before every
emitted window and after every sink call; after cancellation no further sink
call SHALL happen and the call SHALL return `Error::Cancelled`, leaving the
instance usable for a later call. `Summary::samples` SHALL equal the total
number of samples emitted, and `Summary::sample_rate` SHALL equal
`sample_rate()`.

#### Scenario: Identity and rate come from the bundle

- GIVEN a loaded bundle whose manifest rate is 24 000 Hz
- WHEN the contract accessors are read
- THEN `engine_id()` is `gigaedge-tts`, `sample_rate()` is 24 000 Hz,
  `voices()` lists the manifest voices with language `ru`, and
  `paragraph_pause()` is 500 ms

#### Scenario: Audio arrives progressively

- GIVEN a text of about ten engine chunks
- WHEN it is synthesized through the contract
- THEN the sink is called at least three times and the first call carries less
  than a third of the total samples

#### Scenario: Cancellation from the sink stops the stream

- GIVEN a sink that cancels the token during its first call
- WHEN the engine reaches the next check
- THEN no further sink call happens, the call returns `Error::Cancelled`, and a
  following synthesis on the same instance produces audio

#### Scenario: Validation happens before audio

- GIVEN an empty text and an unknown voice
- WHEN the request is validated
- THEN `VoiceUnknown` wins over `InvalidText` and no sink call happens
- AND whitespace-only text with a known voice returns `InvalidText` with no
  sink call
- AND text without words (for example `!!!`) returns `InvalidText` with no
  sink call

#### Scenario: Spans are ignored without misrendering

- GIVEN the text `Функция Vec<T> и ссылка & значение.` with a `CodeBlock` span
  over `Vec<T>`
- WHEN it is synthesized through the contract
- THEN the call returns audio whose sample count matches `Summary::samples`,
  and the markup characters are handled as ordinary unsupported codepoints
