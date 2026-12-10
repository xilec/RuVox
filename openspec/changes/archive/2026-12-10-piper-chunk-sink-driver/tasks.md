## 1. Driver

- [x] 1.1 Move the chunk bound, the pause rounding and the clamp into the
  driver, and emit the audio through a sink.
- [x] 1.2 Keep `synthesize_chunked_with_progress` as the driver's progress
  entry point; `synthesize_chunked` stays the silent wrapper.
- [x] 1.3 Route `StreamingEngine::synthesize` through a counting sink.
- [x] 1.4 Route the Tauri WAV adapter through the driver sink and delete its
  limit, pause and clamp copies.
- [x] 1.5 Cover sink cancellation, progress and the driver clamp with unit
  tests.

## 2. Verification

- [x] 2.1 `cargo test -p piper-engine`, `cargo test -p ruvox-tauri --lib`,
  scoped clippy and `cargo fmt --all -- --check`.
- [x] 2.2 No manual pass: the change is internal, and the bundle-gated
  conformance suite exercises the contract path.
