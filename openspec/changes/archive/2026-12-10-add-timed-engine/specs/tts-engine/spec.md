## ADDED Requirements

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
