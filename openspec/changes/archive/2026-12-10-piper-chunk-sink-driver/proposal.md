## Why

The Piper chunk driver still hands its rules to the caller: `synth` receives the
pause and must emit it, and both hosts (the engine contract and the Tauri
adapter) copy the chunk bound, the pause rounding and the `-1.0..=1.0` clamp.
The adapter's copy is the one that drifts — #423's review found the WAV test
still clamping samples on its own. The driver should own every audio rule and
emit through a sink, with the progress reporting added in #428 preserved.

## What Changes

- `synthesize_chunked` and `synthesize_chunked_with_progress` take the sample
  rate, a chunk-inference closure that returns samples, and a sample sink. The
  driver reads `CHUNK.char_limit()`, rounds the paragraph pause to samples,
  clamps to `-1.0..=1.0` and reports `(done, total)`.
- `StreamingEngine::synthesize` becomes a counting sink over the driver.
- The Tauri adapter's WAV writer becomes the sink; its chunk limit, pause
  rounding and clamp copies are deleted.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `piper-engine`: the chunk progress requirement is restated for the sink-based
  driver.

## Impact

- `piper-engine::chunked`, `piper-engine::engine`, the `src-tauri` Piper adapter.
- No model, chunking, audio or timestamp change: the same samples, pauses and
  progress reports reach the WAV and the contract sink.
