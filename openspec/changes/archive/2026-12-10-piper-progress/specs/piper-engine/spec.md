## ADDED Requirements

### Requirement: Chunk progress reporting

The chunk driver SHALL expose `synthesize_chunked_with_progress(text, limit,
cancelled, synth, progress)` alongside `synthesize_chunked`. Both SHALL use one
chunk plan; `progress` SHALL receive `(0, N)` before the first chunk and
`(index + 1, N)` after each of the N chunks completes. Reports SHALL be
monotonic in `done` and SHALL end at `(N, N)` on success. `synthesize_chunked`
SHALL use a no-op callback.

The application adapter SHALL forward these reports to the queue card's
`ProgressSink` on the span-aware synthesis path. Its plain `synthesize` path
SHALL stay silent because that path has no queue card.

#### Scenario: A multi-chunk run reports progress

- GIVEN text that the splitter divides into several chunks
- WHEN `synthesize_chunked_with_progress` succeeds
- THEN the first report is `(0, N)`, each finished chunk advances `done` by one,
  and the last report is `(N, N)`

#### Scenario: A failing run does not report completion

- GIVEN a chunk inference that fails before every chunk has been synthesized
- WHEN `synthesize_chunked_with_progress` returns an error
- THEN no `(N, N)` completion report is emitted

#### Scenario: The plain path stays silent

- GIVEN a caller that uses `synthesize_chunked`
- WHEN the run succeeds
- THEN the driver performs the same chunking, pause and synthesis without a
  progress callback
