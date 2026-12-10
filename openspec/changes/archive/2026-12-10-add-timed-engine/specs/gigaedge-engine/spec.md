## ADDED Requirements

### Requirement: Timed synthesis path

GigaEdge SHALL implement `tts_engine::TimedEngine` over the same sentence
loop and acoustic timing data used by the inherent `synthesize` and
`StreamingEngine::synthesize` paths. Before a word enters the shared `words`
buffer, the engine SHALL convert its byte range in the normalized input text to
a codepoint range, convert millisecond timings to seconds, and remove `+`
stress hints from the word string. The last word SHALL end at the duration of
the produced audio. Validation order and cancellation checks SHALL match the
`StreamingEngine` path.

Sentence boundaries SHALL be the progress units: `(0, sentence_count)` before
the first sentence, one increasing report per finished sentence, and
`(sentence_count, sentence_count)` on success.

#### Scenario: Multibyte words use codepoint ranges

- GIVEN the normalized text `ёж мир` and model word frames for both words
- WHEN the engine fills the shared word buffer
- THEN the first word reports `start_char == 0`, `end_char == 2`, and the
  second `start_char == 3`, `end_char == 6`, not UTF-8 byte offsets

#### Scenario: Stress hints are absent from word text

- GIVEN a word whose normalized spelling contains a user-dictionary `+`
- WHEN the engine emits its `TimedWord`
- THEN `word` contains the spelling without `+` and its range still covers
  the original source word

#### Scenario: Timed audio matches streaming audio

- GIVEN a loaded bundle and one valid request
- WHEN the request is synthesized through `synthesize_timed` and through
  `StreamingEngine::synthesize`
- THEN both deliver the same samples and `Summary`, and the timed words' last
  `end` equals the audio duration

#### Scenario: Progress counts sentences

- GIVEN a text that the sentence splitter divides into N sentences
- WHEN `synthesize_timed` succeeds
- THEN progress starts at `(0, N)` and ends at `(N, N)` with no decreasing
  `done`
