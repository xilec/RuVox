# Delta: teratts-engine

## MODIFIED Requirements

### Requirement: Language tags and text validation

The model requires every fragment to be wrapped in a language tag. The engine
SHALL wrap each language segment in its own top-level tag: `<ru>…</ru>` for
Russian and `<en>…</en>` for English. Tags SHALL be top-level only: nested
tags, an unknown tag name, an unbalanced tag, or a stray `<`/`>` outside a tag
MUST fail with a typed invalid-text error rather than reach the model. The
pipeline SHALL NOT emit tags; wrapping is the engine's job, and a segment's
language is chosen from its span annotation, never guessed from the text.

A native code-block span is the one place where segment text may legitimately
contain the tag delimiters. The engine SHALL replace `<` and `>` inside a
code-block span with spaces before wrapping, because code may contain generics
or comparisons (`Vec<T>`, `a < b`) and the model interprets those characters
only as tag syntax. The codepoint count SHALL stay unchanged so spans, word
timestamps and the `CharMapping` remain valid, and the substitution SHALL be
limited to code-block spans: every other stray `<`/`>` still fails with the
typed error.

#### Scenario: Russian text is wrapped

- GIVEN the normalized text "привет мир"
- WHEN the engine prepares it for synthesis
- THEN the model input is `<ru>привет мир</ru>`

#### Scenario: English segment is wrapped

- GIVEN a segment with language `en` and text "Kubernetes"
- WHEN the engine prepares it for synthesis
- THEN the model input is `<en>Kubernetes</en>`

#### Scenario: Nested tags are rejected

- GIVEN the text `<ru>привет <en>world</en></ru>`
- WHEN the engine validates it
- THEN it fails with a typed invalid-text error

#### Scenario: Stray angle bracket is rejected

- GIVEN a Russian text `привет < мир`
- WHEN the engine validates it
- THEN it fails with a typed invalid-text error

#### Scenario: Angle brackets in native code are neutralised

- GIVEN a normalized text with a code-block span whose text is `Vec<T>`
- WHEN the engine prepares the segments for synthesis
- THEN the English segment reads `Vec T` inside the `<en>` tag, its codepoint
  count is unchanged, and synthesis does not fail

## ADDED Requirements

### Requirement: Shared streaming contract

The engine SHALL implement `tts_engine::StreamingEngine`. Loading SHALL go
through the same verified bundle path as the inherent constructor and report a
missing, corrupt or incompatible bundle as the shared typed error variants.

The contract accessors SHALL report the engine identity `terattsv2-distilled`,
the fixed 44 100 Hz output rate, the bundle voices in bundle order, the engine
text profile `teratts::profile::PROFILE`, and the 250 ms paragraph pause
declared in `teratts::profile::CHUNK.pauses`.

The engine SHALL own the text plan for a contract call, using the same
`teratts::plan` decisions the application adapter uses: spans are sorted,
non-overlapping codepoint ranges, a span with language `en` becomes an English
segment, every other span stays Russian, punctuation-only gaps are dropped or
merged into a neighbouring run, and `<`/`>` inside a `CodeBlock` span become
spaces with the codepoint count unchanged. Unknown span kinds SHALL be ignored.

`synthesize` SHALL validate the voice first (an unknown id returns
`VoiceUnknown` with the available ids), then the text (empty, whitespace-only or
wordless text returns `InvalidText`); nothing SHALL reach the sink before both
checks pass. It SHALL then drive the existing streaming synthesis and emit each
ready part through the sink, with silence between chunks and segments emitted
as zero samples. The cancellation token SHALL be polled before the first emit
and after every sink call; after cancellation no further sink call SHALL
happen, the call SHALL return `Error::Cancelled`, and the instance SHALL stay
usable. `Summary::samples` SHALL equal the total samples emitted, and
`Summary::sample_rate` SHALL equal `sample_rate()`.

#### Scenario: Identity and rate come from the bundle

- GIVEN a loaded bundle with the default voice catalogue
- WHEN the contract accessors are read
- THEN `engine_id()` is `terattsv2-distilled`, `sample_rate()` is 44 100 Hz,
  `voices()` lists the bundle voices, and `paragraph_pause()` is 250 ms

#### Scenario: The engine plans mixed-language segments

- GIVEN the text "Привет, world и снова мир." with an English span over `world`
- WHEN it is synthesized through the contract
- THEN the call returns audio whose sample count matches `Summary::samples`,
  and the planning produces Russian, English and Russian segments in order
  with whole-text codepoint offsets

#### Scenario: Code markup is neutralized without shifting

- GIVEN a text with a `CodeBlock` span containing `Vec<T>` and a stray `<`
  outside any span
- WHEN it is synthesized through the contract
- THEN the code span is planned with spaces instead of the delimiters, the
  codepoint count is unchanged, and the stray delimiter fails validation

#### Scenario: Audio arrives progressively

- GIVEN a text of about ten engine chunks
- WHEN it is synthesized through the contract
- THEN the sink is called at least three times and the first call carries less
  than a third of the total samples

#### Scenario: Cancellation from the sink stops the stream

- GIVEN a sink that cancels the token during its first call
- WHEN the engine reaches the next part
- THEN no further sink call happens, the call returns `Error::Cancelled`, and a
  following synthesis on the same instance produces audio

#### Scenario: Validation happens before audio

- GIVEN an empty text and an unknown voice
- WHEN the request is validated
- THEN `VoiceUnknown` wins over `InvalidText` and no sink call happens
- AND wordless text with a known voice returns `InvalidText` with no sink call
