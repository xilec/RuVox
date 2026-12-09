## Why

`TextProfile` currently mixes two different kinds of data: what the pipeline
must rewrite for an engine (languages, routes, digits, units, stress, charset)
and how the engine plans its own synthesis call (chunk limit, pause policy,
markup syntax). The second kind is engine internals, yet every engine has to
read it from the shared contract, so the values live far away — in
`tts-normalize/src/profiles.rs`, a crate that knows no engine at all. The
consequences are already visible:

- an engine crate cannot state its own contract: `teratts`, `gigaedge` and
  `silero-native` all import their numbers from the normalization crate, and
  `gigaedge` does not depend on `tts-contract` at all;
- the app re-exports the registry (`src-tauri/src/tts/profiles.rs`) and carries
  drift guards to keep two Silero chunk limits in lockstep;
- `tts-engine`'s conformance rule G3 reads
  `engine.text_profile().chunk.pauses.paragraph_ms`, so the engine contract
  still depends on planning data that this change moves into the engines.

Issue #415 step 5 asks for the opposite layout: each engine owns its
`TextProfile`, the per-engine constants move next to their engines, and
`chunk`/`markup` leave `TextProfile`.

## What Changes

- `tts-contract`: `TextProfile` loses the `chunk` and `markup` fields and their
  documentation. `Chunk`, `Pauses`, `Limit` and `Markup` stay in the crate as
  data types any engine can use.
- Every engine declares its own contract next to its text code:
  - `teratts/src/profile.rs` — `PROFILE` and `CHUNK` (`Secs(20)`, 250/200 ms);
  - `gigaedge/src/profile.rs` — `PROFILE` and `CHUNK` (`Chars(400)`,
    500/150 ms); the crate gains a `tts-contract` dependency;
  - `silero-native/src/profile.rs` — `PROFILE` and `CHUNK` (`Chars(900)`,
    pinned to `chunking::MAX_CHUNK_SIZE`);
  - `src-tauri/src/tts/piper/profile.rs` — `PROFILE` and `CHUNK`
    (`Chars(500)`, 450 ms), because Piper's chunking lives in the application
    adapter;
  - `src-tauri/src/tts/silero/profile.rs` — the `ttsd` sidecar's `PROFILE` and
    `CHUNK` (`Chars(900)`), because the Python engine has no Rust crate.
- `tts-normalize`: `profiles.rs` and its export are deleted. The crate keeps
  the pipeline, the dictionary and one strict `REFERENCE_PROFILE` behind the
  compatibility entry points (`process_with_char_mapping`, `builtin_contains`),
  plus test-local profile fixtures. It no longer declares engine profiles.
- Application registry (`src-tauri/src/tts/profiles.rs`): re-exports the engine
  declarations, maps `EngineKind` to them, and owns the test-only
  `NATIVE_EN_PROFILE` the golden harness uses. The Silero drift guard becomes
  cross-engine checks over the two declarations.
- `tts-engine`: `StreamingEngine` gains `paragraph_pause() -> Duration`, the
  engine's declared silence after a paragraph break; the G3 conformance rule
  reads it instead of `text_profile().chunk`. `Duration::ZERO` keeps the
  existing "punctuation carries the pause" behavior for the Silero family.
- Tests and fixtures follow the move: pipeline tests use test-local profile
  fixtures, the corpus harness mirrors the Silero Native contract, and the
  engine crates pin their own model limits.

The move is behavior-preserving: every profile keeps its exact field values,
the golden fixtures are untouched, and `process_for_engine` receives the same
route/stress/charset data as before.

## Non-goals

- No acoustic, bundle, model or WAV change; no profile value changes.
- No engine implements `StreamingEngine` in this change — `gigaedge` and
  `teratts` adopt it, with real incremental streaming, in the next stages.
- No move of the normalization pipeline itself; `tts-normalize` stays the text
  layer and `EngineKind` does not move.
- No word timings in the contract and no change to the application's
  `TtsEngine` trait.
