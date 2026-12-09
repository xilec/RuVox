# Delta: teratts-engine

## MODIFIED Requirements

### Requirement: Chunking under the seconds limit

The engine SHALL honor the `Limit::Secs(20)` it declares in
`teratts::profile::CHUNK` by deriving a conservative codepoint budget from a
measured chars-per-second constant, splitting with the shared splitter, and
validating every chunk with the duration predictor. A chunk predicted above the
model's hard 25-second call limit SHALL be re-split at the last sentence
boundary inside it (then a clause boundary, then whitespace, then a hard split)
and re-validated. The engine SHALL insert the paragraph pause it declares
(250 ms) after a chunk that ended at a paragraph break and the segment pause
(200 ms) between chunks, and SHALL check cancellation before dispatching each
chunk to a lane. A cancellation raised while chunks are running SHALL discard
their audio and still return the cancellation error.

#### Scenario: A long article is split into bounded chunks

- GIVEN a multi-paragraph text whose single-call duration would exceed 25 s
- WHEN it is synthesized
- THEN every chunk is predicted at or below 25 s and the chunks cover the text
  in order without dropping content

#### Scenario: An over-budget chunk is re-split

- GIVEN one sentence whose predicted duration exceeds 25 s
- WHEN the chunker validates it
- THEN it is split at an inner boundary and each part is re-validated

#### Scenario: Pauses are inserted between chunks

- GIVEN two consecutive chunks without a paragraph break
- WHEN their audio is joined
- THEN 200 ms of silence separates them; after a paragraph break the pause is
  250 ms

#### Scenario: Cancellation stops between chunks

- GIVEN a synthesis in progress with several chunks
- WHEN cancellation is requested after the first chunk
- THEN synthesis stops with a cancellation error, chunks that had not been
  dispatched are not synthesized, and no output WAV is written
