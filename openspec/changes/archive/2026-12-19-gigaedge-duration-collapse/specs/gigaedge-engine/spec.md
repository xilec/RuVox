## ADDED Requirements

### Requirement: Duration collapse recovery

The engine SHALL treat a chunk of at least 16 text symbols as having a
collapsed duration prediction when the `w_ceil` values returned by `full_text`
average below 2.0 frames per position. Before using those durations, it SHALL
retry `full_text` with `bert_emb` scaled by the first factor in the descending
sequence `[0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0]` that yields a
non-collapsed average. The retry SHALL reuse the `text_emb` produced by
`text_qf0`; it SHALL NOT change the text, its symbols, or the source ranges used
for word timestamps.

If no factor yields a non-collapsed average, the engine SHALL use the attempt
with the largest average and SHALL still synthesize the chunk. A chunk whose
first `full_text` call is not collapsed SHALL NOT be retried, so its output
stays unchanged. The engine SHALL log a warning whenever the recovery path is
taken.

#### Scenario: Reported CTC paragraph recovers

- GIVEN a normalized paragraph containing the reported CTC explanation
- WHEN `full_text` returns an average below 2.0 frames per position for the
  chunk
- THEN the engine retries with scaled `bert_emb` and uses a non-collapsed
  duration output
- AND the span before the paragraph's last sentence reads at most 8 vowels/s

#### Scenario: Normal chunk is not retried

- GIVEN a chunk of at least 16 symbols whose first `full_text` call averages
  2.5 frames per position
- WHEN the chunk is synthesized
- THEN `full_text` is called once with the original BERT input
- AND no recovery warning is logged

#### Scenario: Short chunk is not checked

- GIVEN a chunk with fewer than 16 text symbols
- WHEN its `w_ceil` average is below 2.0 frames per position
- THEN the engine does not treat it as collapsed and does not retry

#### Scenario: No scale recovers

- GIVEN a collapsed chunk for which every retry scale still averages below 2.0
- WHEN the recovery loop finishes
- THEN the engine keeps the attempt with the largest average
- AND synthesis still produces audio
