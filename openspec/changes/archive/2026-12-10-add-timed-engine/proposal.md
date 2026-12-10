## Why

Epic #415 shipped `tts_engine::StreamingEngine` and its TeraTTSv2/GigaEdge
implementations, but the desktop adapters still call the engines' inherent
buffered and timestamped APIs: `src-tauri` needs word timings for per-word
highlighting and the shared contract has no timing call. Migrating the adapters
without that call would drop the highlighting, so the contract is extended
first (#420).

## What Changes

- Add `tts_engine::TimedEngine`, an extension trait over `StreamingEngine` with
  one `synthesize_timed` entry: it takes the same input, voice, cancel token and
  audio sink as `synthesize`, fills a word-timing buffer in normalized-text
  **codepoint** coordinates, and reports engine-chunk progress as `(done,
  total)`. Validation order, cancellation, sink and `Summary` guarantees stay
  identical to the streaming contract.
- Add the shared `TimedWord { word, start, end, start_char, end_char }` runtime
  type; `teratts::timestamps::Word` becomes a re-export so crate users keep the
  old name.
- Implement `TimedEngine` for TeraTTSv2 and GigaEdge by routing the timed and
  plain paths through one synthesis loop per engine, without duplicating text
  planning or timestamp computation.
- Extend the conformance suite with named timed rules and a `timed_suite!`
  macro; the twelve streaming rules stay green.
- Move `src-tauri/src/tts/teratts/engine.rs` and
  `src-tauri/src/tts/gigaedge/engine.rs` onto `StreamingEngine`/`TimedEngine`
  and delete the remaining engine-specific planning glue from the adapters.
  Mapping back to original-text offsets, WAV/Opus output, `synthesis_progress`
  events and the typed error codes keep their current behavior.
- Add a `[Unreleased]` CHANGELOG entry because the app's synthesis path changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tts-engine`: timed extension trait, shared word type and timed conformance
  rules.
- `teratts-engine`: timed synthesis path reusing the existing timestamp
  pipeline and chunk-progress reports.
- `gigaedge-engine`: timed synthesis path derived from the model's duration
  output, with byte-to-codepoint range conversion.

## Impact

- Crates: `tts-engine` (trait, types, conformance), `teratts`, `gigaedge`,
  `src-tauri` adapters and their tests.
- The adapters no longer import `teratts::plan` or `teratts::profile`; TeraTTS
  model storage gains a blocking mutex so the `&mut self` trait call can run
  inside `spawn_blocking`.
- Validation: Rust unit tests for all four crates, both bundle-gated
  conformance suites, `cargo fmt`/clippy and the app's synthesis tests.

## Non-goals

- No change to Piper, Silero (native or sidecar), the frontend, the
  `word-highlight` UI or its timing tolerance.
- No change to the pipeline's `char_mapping`/span-merge mapping back to
  original-text offsets.
- No breaking change to the engines' inherent APIs or to the existing
  `suite!` macro.
