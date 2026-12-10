## ADDED Requirements

### Requirement: Timed synthesis path

TeraTTSv2 SHALL implement `tts_engine::TimedEngine` by routing the timed call
through the same planner, chunk loop and duration predictor that back
`synthesize_stream_with_timestamps`. `TimedWord` ranges SHALL stay in
whole-utterance normalized-text codepoint coordinates; `word` SHALL be the
source word without stress hints. The timed path SHALL NOT re-plan the text or
recompute timestamps in the application adapter.

Chunk boundaries known to the engine SHALL be reported through the progress
callback as `(index + 1, chunk_total)`, in the same order as the audio parts
are emitted. Validation order and cancellation checks SHALL match the
`StreamingEngine` path.

#### Scenario: Timed words match the buffered timeline

- GIVEN a normalized text with several chunks and a loaded bundle
- WHEN it is synthesized through the timed contract and through the inherent
  buffered API
- THEN both return the same word strings, times and codepoint ranges in order

#### Scenario: Markup and stress hints keep their coordinates

- GIVEN a code span containing `<` and `>` and a user dictionary `+` mark
- WHEN `synthesize_timed` returns its words
- THEN every range still points at the corresponding codepoint of the input
  text and no `+` appears in a word string

#### Scenario: Progress follows planned chunks

- GIVEN a text the planner splits into N chunks
- WHEN the timed call runs to completion
- THEN progress is reported once per finished chunk with `total == N`,
  starting at `(0, N)` and ending at `(N, N)`
