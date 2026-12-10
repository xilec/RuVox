## Why

Silero Native already splits long text into chunks, but its adapter ignores the
`ProgressSink` that the queue card passes into `TtsEngine::synthesize_spans`.
A long Silero run therefore shows the stage name and elapsed time without a
remaining-time estimate, while TeraTTSv2 and GigaEdge report each finished
chunk.

## What Changes

- Add `SileroNative::synthesize_with_progress`, which reports `(done, total)`
  for the crate's top-level chunk plan. `synthesize` becomes the silent wrapper
  over the same path.
- Make the `src-tauri` Silero adapter implement `synthesize_spans` with the
  queue's `ProgressSink`; its plain `synthesize` entry point stays silent.
- Add a bundle-gated test that pins the first `(0, N)` report, a monotonic
  sequence, and the final `(N, N)` report.
- Add a `[Unreleased]` CHANGELOG note.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `silero-native-engine`: long-text synthesis reports chunk progress.

## Impact

- `silero-native` crate API and integration test, the `src-tauri` adapter, and
  `CHANGELOG.md`.
- No model, chunking, audio or timestamp change; the callback is observation
  only.

## Non-goals

- No Piper or GigaEdge progress change.
- No frontend change: the queue card already consumes `synthesis_progress`.
- No change to the plain `synthesize` API or its callers.
