# piper-engine

> This crate is kept as standalone source for reference only. It is no longer
a Cargo workspace member and is not a dependency of the application, so it is
not built by default. Piper is not a selectable RuVox engine. Building it explicitly requires an external `cmake`/espeak toolchain, which the devshell no longer provides.

Build and test it explicitly from its own manifest if needed:

In-process Piper TTS voices on ONNX Runtime, behind the shared
[`tts_engine::StreamingEngine`](../tts-engine/) contract. The crate owns the
voice catalogue, the text profile, the chunk driver, the bundle manifest and the
voice loader; the application keeps WAV/Opus encoding, word timestamps and
progress events.

```sh
nix develop -c cargo test --manifest-path piper-engine/Cargo.toml

# Conformance: the twelve contract rules against a real voice bundle
# (skips when PIPER_BUNDLE is unset).
nix develop -c env PIPER_BUNDLE=$HOME/.local/share/ruvox/voices/piper/ruslan \
  cargo test -p piper-engine --test conformance
```

Layout, the manifest format and the streaming contract:
[`docs/architecture.md`](docs/architecture.md). Behaviour:
[`openspec/specs/piper-engine/`](../openspec/specs/piper-engine/).
