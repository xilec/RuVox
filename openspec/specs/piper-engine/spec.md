# piper-engine Specification

## Purpose
Covers the native in-process Piper engine (`piper-rs`, the zero-dependency
fallback when Silero is unavailable): bounded chunking of the normalized text
before inference so long text never requests an unbounded ONNX allocation,
paragraph pauses, word timestamps estimated per chunk over the concatenated
audio, and cancellation between chunks.
## Requirements
### Requirement: Retired Piper source is unbuilt
The `piper-engine/` directory SHALL remain in the repository as reference source but SHALL NOT be a Cargo workspace member or a dependency of the application. Its code SHALL NOT be built or loaded by RuVox.

#### Scenario: workspace excludes the retired crate
- **WHEN** `cargo metadata` is run on the workspace
- **THEN** no `piper-engine` package is a workspace member or a reachable dependency of `src-tauri`

