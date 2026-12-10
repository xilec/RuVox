# tts-engine

Runtime contract for in-process TTS engines: the streaming synthesis trait
(`StreamingEngine`), the shared runtime types (`SampleRate`, `Voice`,
`CancelToken`, `SynthesisInput`, `Summary`), the shared `Error` enum, the
bundle-manifest rule every engine load shares (format gate, per-file size and
sha256, atomic manifest writes), and the conformance suite that checks
guarantees G1–G12 against a real bundle.

The crate owns no acoustics: an engine implements the trait, a host drives one
streaming call, and the conformance suite in the engine's own tests proves the
contract. It depends on `tts-contract` for spans and the text profile only — no
ONNX Runtime, no model bundle, no normalization pipeline.

## Checks

Inside the dev shell (`nix develop`):

```bash
cargo test --manifest-path tts-engine/Cargo.toml
cargo clippy --manifest-path tts-engine/Cargo.toml --all-targets --no-deps -- -D warnings
cargo doc --manifest-path tts-engine/Cargo.toml --no-deps
```

## Where the details live

- The contract and the guarantees: the doc comment on `StreamingEngine` in
  `src/engine.rs` (G1–G12, verbatim from issue #415).
- Enabling the suite: the `suite!` macro in `src/conformance/mod.rs`.
- The bundle rule: `src/manifest.rs` — `ListedFile`, `check_format_version`,
  `verify_files`, `sha256_file`, `write_atomic`.
- Behavior: `openspec/specs/tts-engine/spec.md`.
- Decisions: `openspec/changes/archive/2026-12-09-add-tts-engine-contract/`.

## License

GPL-3.0-only, same as the repository.
