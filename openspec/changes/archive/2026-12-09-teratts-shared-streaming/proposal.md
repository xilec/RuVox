# Move TeraTTSv2 planning into the engine and adopt the shared contract

## Why

Stage 4 of epic #415. TeraTTSv2 is the default engine and already has a
streaming synthesis path, but the planning that feeds it lives in the
application adapter: splitting the normalized text at the pipeline spans into
language segments, neutralizing code-markup delimiters, and choosing the chunk
policy. The shared `tts_engine::StreamingEngine` contract requires the engine to
own that plan, and the next consumer (the DSH sidecar) would otherwise
reimplement it a third time.

## What Changes

- `teratts::plan` becomes the single home of span planning: `segments_for`
  (spans to ordered language segments in whole-text codepoint coordinates,
  punctuation-only gaps dropped or merged) and `neutralize_code_markup`
  (tag delimiters inside a `CodeBlock` span become spaces without moving a
  codepoint).
- The application adapter stops carrying its copies and calls `teratts::plan`;
  its behaviour and timestamps are unchanged.
- `teratts::Engine` implements `StreamingEngine`: `engine_id`
  `terattsv2-distilled`, 44.1 kHz, the bundle voices, `teratts::profile::PROFILE`,
  and the 250 ms paragraph pause from `teratts::profile::CHUNK`; `synthesize`
  plans the segments and drives the existing streaming synthesis, emitting each
  part through the sink as it is ready, with silence as zero samples.
- Voice and text are validated before the first emit, and the cancellation
  token is polled before the first part and after every sink call; after
  cancellation no further sink call happens and the instance stays usable.
- `teratts/tests/conformance.rs` runs the twelve contract rules against a real
  bundle (`TERATTS_BUNDLE`), skipping without it.
- The inherent APIs (`synthesize_segments`, `synthesize_stream`,
  `synthesize_stream_with_timestamps`, timings) stay unchanged, and the
  application adapter keeps using them until the `TimedEngine` migration.
- No `CHANGELOG` note: nothing user-visible changes until the host migration.
