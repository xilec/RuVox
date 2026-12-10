# Tasks

## 1. Silero Native: shared error and bundle format

- [x] 1.1 Re-export `tts_engine::{Error, Result}` from `silero-native/src/error.rs` and delete the local `EngineError`.
- [x] 1.2 Map every call site: missing directory/manifest to `BundleNotInstalled`, unreadable/malformed manifest and size/sha256 mismatch to `BundleCorrupt`, unsupported `format_version` to `BundleIncompatible`, unknown speaker to `VoiceUnknown`, empty text/unsupported rate to `InvalidText`, ORT/frontend failures to `Synthesis`.
- [x] 1.3 Read `format_version` from a minimal manifest header before the full deserialization; absent means version 1; the exporter writes version 1 for new bundles.
- [x] 1.4 Update `silero-native/tests` and the application error mapping (`bad_input`, `silero_native_load_failed`) for the shared variants.

## 2. Silero Native: shared streaming contract

- [x] 2.1 Add `silero-native/src/contract.rs` with `impl StreamingEngine for SileroNative`: `engine_id`, the bundle speakers as voices, `profile::PROFILE`, a zero paragraph pause, the fixed contract rate.
- [x] 2.2 Add `SileroNative::load_with_rate` (8/24/48 kHz) and keep `load` at 24 kHz; the inherent `synthesize(text, speaker, sample_rate)` stays unchanged.
- [x] 2.3 Turn the chunk loop into a per-chunk callback so `synthesize` can collect and the contract can emit each decoded chunk through the sink as it is ready; clamp emitted samples to `-1.0..=1.0`.
- [x] 2.4 Validate voice, then text, before the first emit; poll the `CancelToken` before every chunk and return `Error::Cancelled` without further sink calls; count emitted samples for `Summary`.
- [x] 2.5 Add `silero-native/tests/conformance.rs` with `suite!(silero_native::SileroNative, "SILERO_NATIVE_BUNDLE")` and run the twelve rules against the real bundle.

## 3. `piper-engine`: the crate

- [x] 3.1 Create the workspace crate `piper-engine` with `Cargo.toml`, `README.md` and the `piper-rs`/`ort`/`tts-contract`/`tts-engine` dependencies; add it to the workspace members.
- [x] 3.2 Move the voice catalogue, `PROFILE`/`CHUNK` and the chunked splatter/driver from `src-tauri/src/tts/piper/` into the crate; the driver takes a cancel predicate, hands every chunk and the pause before it to a caller closure, and reports a per-chunk timeline.
- [x] 3.3 Move the voice loader (config parse, ORT session with the memory pattern cache disabled, `noise_scale`/`noise_w`/sample rate) into the crate.
- [x] 3.4 Add `manifest.rs`: format version 1, model id and a per-file size/sha256 list; `verify` returns the shared bundle error variants and never writes; `write` hashes a voice directory and writes the manifest.
- [x] 3.5 Implement `StreamingEngine` for `piper_engine::PiperEngine`: one voice per loaded voice directory, the catalogue profile, the 450 ms paragraph pause, voice-then-text validation, chunk-by-chunk sink emission (pause zeros included) and `CancelToken` cancellation.
- [x] 3.6 Add unit tests for the moved code (catalogue, profile, chunking, paragraph pause, cancellation, manifest verification) and `tests/conformance.rs` with `suite!(piper_engine::PiperEngine, "PIPER_BUNDLE")`.

## 4. Application Piper adapter

- [x] 4.1 Switch `src-tauri/src/tts/piper/engine.rs` to `piper_engine` for loading, planning and the chunk loop; keep WAV/Opus writing, progress events, warmup, the cancel flag and timestamps.
- [x] 4.2 Write `manifest.json` after a successful voice download in `piper.rs/download.rs`, hashing on the blocking pool.
- [x] 4.3 Backfill the manifest once for voice directories installed before this change, before the load; never repair from the engine's `load`.
- [x] 4.4 Re-export the moved catalogue/profile from the application module so importers and the frontend mirror keep working; remove `piper-rs`/`ort` from `src-tauri` if no other user remains.

## 5. Documentation and workspace wiring

- [x] 5.1 Update `AGENTS.md` (project layout, test commands) and `docs/development.md` for `piper-engine`.
- [x] 5.2 Add the `test-piper` recipe to `justfile` and to the aggregate `test` target.
- [x] 5.3 Mention the two suites and their environment variables in the crate READMEs.

## 6. Validation

- [x] 6.1 `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --no-deps -- -D warnings`.
- [x] 6.2 `cargo test -p silero-native`, `cargo test -p piper-engine`, `cargo test -p tts-engine`, `cargo test -p tts-contract`.
- [x] 6.3 Bundle-gated conformance: `SILERO_NATIVE_BUNDLE=… cargo test -p silero-native --test conformance` and `PIPER_BUNDLE=… cargo test -p piper-engine --test conformance` — all twelve rules green for both.
- [x] 6.4 `cargo test --manifest-path src-tauri/Cargo.toml` (application unit and integration suites, including the Piper synthesis path).
- [x] 6.5 `openspec validate add-remaining-engine-contracts --strict`, then archive the change with the synced specs.
