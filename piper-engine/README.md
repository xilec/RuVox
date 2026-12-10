# piper-engine

In-process Piper TTS voices on ONNX Runtime, behind the shared
[`tts_engine::StreamingEngine`](../tts-engine/) contract. The crate owns the
voice catalogue, the text profile, the chunk driver, the bundle manifest and the
voice loader; the application keeps WAV/Opus encoding, word timestamps and
progress events.

```sh
# Unit tier — catalogue, profile, chunking, manifest, loader errors.
nix develop -c cargo test -p piper-engine

# Conformance: the twelve contract rules against a real voice bundle
# (skips when PIPER_BUNDLE is unset).
nix develop -c env PIPER_BUNDLE=$HOME/.local/share/ruvox/voices/piper/ruslan \
  cargo test -p piper-engine --test conformance
```

Layout, the manifest format and the streaming contract:
[`docs/architecture.md`](docs/architecture.md). Behaviour:
[`openspec/specs/piper-engine/`](../openspec/specs/piper-engine/).
