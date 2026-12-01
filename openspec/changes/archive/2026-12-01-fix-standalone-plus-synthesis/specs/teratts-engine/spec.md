## MODIFIED Requirements

### Requirement: Approximate word timestamps

The engine SHALL return word timestamps with exact sentence boundaries and
approximate word boundaries: each chunk is sentence-bounded, so its audio
range is exact; inside a chunk, the duration predictor is run on cumulative
word prefixes, the predicted boundaries are scaled to the actual chunk
duration, and the timeline is shifted past leading silence. The predictor's
cumulative values SHALL be converted to non-negative per-word durations, and
every word SHALL receive a minimum share of the chunk so no interval collapses
to zero length. Timestamps SHALL be sorted, monotonic, non-overlapping, with
`start < end` for every word, and their last `end` SHALL be at most the audio
duration. Word ranges SHALL be in normalized-text coordinates so the
application can map them to the original document through `char_mapping`. For a
mixed-language utterance, segment offsets SHALL be applied so the list remains
one utterance-wide timeline. The approximation SHALL be documented: pauses are
attributed to the preceding word, so word boundaries may lag an ASR reference
by 0.2–0.4 s.

Alignment SHALL work on the words that are actually spoken. A source token made
only of characters the alphabet gate dropped is filtered out of the source list,
and a prepared token made only of `+` is filtered out of the prepared list: a `+`
without a vowel is a stress mark that belongs to no word, while every `+` is
stripped from the source words. A word-count mismatch that these two filters do
not explain SHALL NOT fail the chunk: the chunk SHALL keep its audio, return an
empty word list for that chunk only (so the sentence gets no highlight), and the
engine SHALL log a warning naming both counts. The audio of a chunk SHALL NOT
depend on the timestamp estimate.

#### Scenario: Sentence boundaries are exact

- GIVEN a two-sentence text synthesized as two chunks
- WHEN the timestamps are inspected
- THEN the first sentence's words all end before the second sentence's first
  word starts, at the chunk boundary

#### Scenario: Timestamps are monotonic and inside the audio

- GIVEN any synthesized text
- WHEN the timestamps are inspected
- THEN `start < end` for every word, each `start` is at least the previous
  `end`, and the last `end` does not exceed the duration

#### Scenario: Prefix prediction keeps punctuation

- GIVEN a sentence with commas and a colon
- WHEN its word prefixes are measured
- THEN every prefix preserves the punctuation of the sentence prefix

#### Scenario: Mixed-language segments share one timeline

- GIVEN Russian, English and Russian segments synthesized in order
- WHEN the timestamps are inspected
- THEN each segment's words are offset by the audio and codepoint position
  already produced, and the whole list stays monotonic with `start < end`

#### Scenario: A standalone stress mark keeps the chunk's timeline

- GIVEN a chunk whose text carries a literal `+` between words ("рес едит +
  аппли едит")
- WHEN its timestamps are estimated
- THEN the mark is neither counted nor highlighted, and the words of the chunk
  keep their timeline

#### Scenario: An unexplained mismatch degrades instead of failing

- GIVEN a chunk whose prepared word count still differs from the source after
  both filters
- WHEN its timestamps are estimated
- THEN the chunk returns an empty word list, the synthesis succeeds, and a
  warning names both counts
