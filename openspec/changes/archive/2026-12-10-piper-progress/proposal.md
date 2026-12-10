## Why

The Piper chunk driver already knows its chunk plan, but the application
adapter calls the driver without the queue card's `ProgressSink`. A long Piper
run therefore shows the stage name and elapsed time without a remaining-time
estimate, while TeraTTSv2, GigaEdge and now Silero Native report each finished
chunk.

## What Changes

- Add `piper_engine::chunked::synthesize_chunked_with_progress`, which reports
  `(done, total)` for the driver's chunk plan. `synthesize_chunked` becomes the
  silent wrapper over the same path.
- Make the `src-tauri` Piper adapter implement `synthesize_spans` with the
  queue's `ProgressSink`; its plain `synthesize` entry point stays silent.
- Add a unit test for the first, last and monotonic progress reports.
- Add a `[Unreleased]` CHANGELOG note.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `piper-engine`: chunked synthesis reports chunk progress.

## Impact

- `piper-engine::chunked`, the `src-tauri` Piper adapter, and `CHANGELOG.md`.
- No model, chunking, audio, pause or timestamp change; the callback is
  observation only.

## Non-goals

- No Silero Native or GigaEdge progress change.
- No frontend change: the queue card already consumes `synthesis_progress`.
- No change to the plain `synthesize` API or its callers.
