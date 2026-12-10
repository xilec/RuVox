# piper-engine

In-process Piper TTS voices on ONNX Runtime, behind the shared
[`tts_engine::StreamingEngine`](../tts-engine/) contract.

The crate owns everything about a Piper *voice bundle*; the application keeps
the presentation side (WAV/Opus encoding, word timestamps, progress events).

## What lives here

| Module | Responsibility |
|--------|----------------|
| `catalog` | The curated ru_RU voices: ids, labels, quality tier, download URLs |
| `profile` | The text contract (`PROFILE`) and the chunk bound / pauses (`CHUNK`) |
| `manifest` | `manifest.json`: format version, model id, per-file size and sha256 |
| `chunked` | The chunk driver: split, paragraph pauses, cancellation, timeline |
| `engine` | Voice loading, single-chunk inference, `StreamingEngine` |

## Voice bundle layout

```text
<voices_dir>/<voice>/
├── manifest.json                    # integrity record (format version 1)
├── ru_RU-<voice>-medium.onnx        # VITS model (~63 MB)
└── ru_RU-<voice>-medium.onnx.json   # voice config (sample rate, tuning)
```

`manifest.json`:

```json
{
  "format_version": 1,
  "model_id": "ruslan",
  "files": [
    { "path": "ru_RU-ruslan-medium.onnx", "size": 63201294, "sha256": "…" },
    { "path": "ru_RU-ruslan-medium.onnx.json", "size": 4882, "sha256": "…" }
  ]
}
```

`PiperEngine::load_voice` verifies the manifest and every listed file before it
opens the ONNX session, and never downloads or repairs:

| Situation | Error |
|-----------|-------|
| No directory or no manifest | `BundleNotInstalled` |
| Unparseable manifest, missing file, size or sha256 mismatch | `BundleCorrupt` |
| `format_version` other than 1 | `BundleIncompatible { found, expected }` |

The application writes the manifest when a voice downloads
(`Manifest::build` + `Manifest::write`) and backfills it once for voice
directories installed before the format existed. To write one by hand:

```sh
cargo run -p piper-engine --example write_manifest -- \
  ~/.local/share/ruvox/voices/piper/ruslan ruslan \
  ru_RU-ruslan-medium.onnx ru_RU-ruslan-medium.onnx.json
```

## Streaming contract

`PiperEngine` implements `tts_engine::StreamingEngine` with `engine_id()`
`piper-native`, the loaded voice as its only voice, the config's sample rate
fixed for the instance, `profile::PROFILE` and the declared 450 ms paragraph
pause. `synthesize` validates the voice, then the text, then polls the
`CancelToken`, drives the chunk loop and emits the paragraph silence and every
decoded chunk through the sink, clamped to `-1.0..=1.0`.

A host that streams the audio into a file uses the same driver directly
(`chunked::synthesize_chunked` + `PiperEngine::synthesize_chunk`) and gets the
per-chunk timeline for word timestamps in return.

## Tests

```sh
# Unit tier — catalogue, profile, chunking, manifest, loader errors.
nix develop -c cargo test -p piper-engine

# Conformance: the twelve contract rules against a real voice bundle.
nix develop -c env PIPER_BUNDLE=$HOME/.local/share/ruvox/voices/piper/ruslan \
  cargo test -p piper-engine --test conformance
```

The conformance suite skips when `PIPER_BUNDLE` is unset. The bundle must carry
a verified `manifest.json` (see the example above).

## Runtime requirements

`onnxruntime` is dlopened at run time from `ORT_DYLIB_PATH` (set by the dev
shell and the flake wrapper), and piper-rs finds the eSpeak-ng data through
`PIPER_ESPEAKNG_DATA_DIRECTORY`. Without the first, the ONNX session hangs
instead of erroring.
