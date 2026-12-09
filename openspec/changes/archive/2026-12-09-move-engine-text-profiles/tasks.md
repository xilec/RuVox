## 1. Contract and pipeline

- [x] 1.1 Remove `chunk` and `markup` from `tts_contract::TextProfile` and update its docs/tests.
- [x] 1.2 Delete `tts-normalize/src/profiles.rs`; add `tts-normalize/src/reference.rs` with `REFERENCE_PROFILE`.
- [x] 1.3 Rewire the pipeline compatibility entry points to the reference profile.
- [x] 1.4 Move the pipeline tests onto test-local profile fixtures and mirror the corpus profile.

## 2. Engine-owned profiles

- [x] 2.1 Add `teratts/src/profile.rs` and register it in the crate.
- [x] 2.2 Add `gigaedge/src/profile.rs` and the `tts-contract` dependency.
- [x] 2.3 Add `silero-native/src/profile.rs` with the chunk bound pinned to `chunking::MAX_CHUNK_SIZE`.
- [x] 2.4 Add the Piper and `ttsd` profiles next to the application adapters.
- [x] 2.5 Rewrite the application registry and update every chunk consumer.

## 3. Conformance ripple

- [x] 3.1 Add `StreamingEngine::paragraph_pause()` with its G3 documentation.
- [x] 3.2 Make G3 read the declared pause and keep the stub engine failing the rule.

## 4. Verification and record

- [x] 4.1 `cargo fmt`, workspace clippy and the affected crate tests are green.
- [x] 4.2 Golden fixtures are unchanged and the golden test binary is green.
- [x] 4.3 Update the docs that describe profile ownership.
- [x] 4.4 Sync the delta specs and archive this change in the same PR.
