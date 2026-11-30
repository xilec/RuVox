## MODIFIED Requirements

### Requirement: Parallel chunk synthesis across lanes

The engine SHALL synthesize the chunks of one utterance concurrently across a
pool of independent ONNX session sets ("lanes"), at most one chunk per lane at
a time. The pool SHALL default to four lanes — or fewer when the machine's
thread budget cannot give every lane at least one intra-op thread — and the
engine's intra-op thread budget (half the logical cores, as before) SHALL be
split evenly across the lanes, never below one thread per lane. Every chunk
SHALL be planned before any lane starts: split under the seconds limit,
validated by the duration predictor, and assigned its segment's language and
synthesis options. Planned chunks SHALL be assembled strictly in text order;
lane scheduling MUST NOT change the produced samples, the pause placement or
the timestamps. An engine loaded with `n` lanes and `t` intra-op threads per
lane SHALL therefore produce the same WAV bytes and timestamps as an engine
loaded with one lane and the same `t` threads.

The streaming path SHALL return the same word timestamps as the buffered path
when the caller asks for them: the same `run_plan` closure computes them, and
the streamed words SHALL use one ordered timeline in whole-utterance codepoint
coordinates, offset by each chunk's audio start and `text_start`. A caller that
does not ask for timestamps SHALL NOT pay for the duration predictor.

#### Scenario: The default pool splits the thread budget

- GIVEN a thread budget of 12 intra-op threads
- WHEN the default pool is derived from it
- THEN it has 4 lanes with 3 threads each; a budget of 3 threads yields 3 lanes
  with one thread each, and a budget of 1 thread yields a single lane

#### Scenario: Lane count does not change the audio

- GIVEN a multi-chunk text synthesized by an engine with one lane and by an
  engine with four lanes, both at one intra-op thread
- WHEN their outputs are compared
- THEN the WAV samples, the pause lengths and the timestamps are identical

#### Scenario: Buffered and streamed output stay identical on a lane pool

- GIVEN an engine loaded with the default pool
- WHEN the same text is synthesized through the buffered and the streaming
  paths
- THEN both emit the same samples in the same order, with the same pause parts
  and part offsets

#### Scenario: Streamed timestamps match the buffered ones

- GIVEN an engine loaded with the default pool and a text with several chunks
- WHEN the text is synthesized through the buffered path and through the
  streaming path with a timestamp collector
- THEN both produce the same word list: same words, same start/end times and
  the same codepoint ranges

#### Scenario: Timestamps keep one ordered timeline across lanes

- GIVEN a mixed-language utterance whose chunks complete out of order
- WHEN the timestamps are inspected
- THEN they are sorted, monotonic, non-overlapping, and each word's range stays
  inside its chunk's audio range
