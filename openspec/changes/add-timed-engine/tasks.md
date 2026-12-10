## 1. Shared timed contract
- [x] 1.1 Add `TimedWord { word, start, end, start_char, end_char }` to `tts-engine/src/types.rs` and re-export it from `lib.rs`.
- [x] 1.2 Add `TimedEngine: StreamingEngine` with `synthesize_timed(input, voice, cancel, sink, words, progress)` and document the timing/progress guarantees next to `StreamingEngine`.
- [x] 1.3 Add named timed conformance rules and a `timed_suite!` macro without changing `suite!` or G1–G12; cover the skip path in the harness self-check.

## 2. TeraTTSv2 implementation
- [x] 2.1 Re-export the shared word type as `teratts::timestamps::Word` so inherent APIs and tests keep their type and field names.
- [x] 2.2 Route `StreamingEngine::synthesize` and `synthesize_timed` through one private helper with optional word and progress outputs, reusing `synthesize_stream_with_timestamps`; report one `(index + 1, chunk_total)` per finished chunk.
- [x] 2.3 Add bundle-gated tests that compare the timed words/audio with the inherent buffered path and pin progress order.

## 3. GigaEdge implementation
- [x] 3.1 Route inherent `synthesize`, `StreamingEngine::synthesize` and `synthesize_timed` through one streaming loop with optional word and progress outputs, keeping validation and cancellation order.
- [x] 3.2 Convert model byte ranges to codepoint ranges, milliseconds to seconds, strip `+` stress hints and clamp the last word to the audio duration.
- [x] 3.3 Add unit tests for the byte→codepoint conversion and bundle-gated tests for timed/streaming audio parity and sentence progress.

## 4. Application adapters

- [x] 4.1 Move the TeraTTS loaded engine behind a blocking mutex, call `synthesize_timed` through the shared contract, remove `teratts::plan`/`profile` imports and planning glue, and keep WAV/Opus, mapping and error codes.
- [x] 4.2 Move the GigaEdge adapter from the inherent `synthesize` to the shared timed call and forward chunk progress to `ProgressSink`.
- [x] 4.3 Remove adapter tests that only re-check engine planning; keep timestamp/byte→char mapping and error-mapping tests, and check that original-offset mapping still uses the golden fixtures.

## 5. Documentation and validation

- [x] 5.1 Add a 1–2 line `[Unreleased]` CHANGELOG note for the shared timed path.
- [x] 5.2 Run `cargo fmt`, `cargo clippy -- -D warnings`, all crate unit tests, both bundle-gated conformance suites where bundles are available, and the app synthesis tests.
- [ ] 5.3 Run `openspec validate --specs --strict`, sync the delta specs and archive the change.
