# gigaedge

In-process GigaEdge TTS engine: a 24 kHz Russian VITS model running on the ONNX
Runtime the app already vendors, with no Python or PyTorch at synthesis time.

The crate owns the model bundle format and verification, the pronunciation
stage ported from the upstream C++ SDK (stress dictionary, `ё` restoration,
homographs, sentence splitting, pause marks), BERT wordpieces, the prosody
labels, the seven ONNX graphs of the acoustic pipeline, the streaming flow and
decoder windows, word timestamps derived from the model's own durations, and
the 24 kHz mono sample buffer. The application adapter
(`src-tauri/src/tts/gigaedge/`) maps it to `TtsEngine` and writes the WAV.

Normalization stays in `tts-normalize`: the crate receives already-normalized
Russian text and never expands numbers, URLs or English. The voice alphabet is
the model one (Cyrillic, `ё`, `^`, punctuation), so a codepoint it does not
contain is dropped and reported through the prepared sentence.

## Layout

| Module | Responsibility |
|--------|----------------|
| `bundle` | Bundle directory, `manifest.json`, size and sha256 verification, format gate |
| `voice` | `voice.json`: alphabet, gain, pause threshold, feature dims, streaming windows |
| `format` | Input cleanup (`—`→`-`, `…`→`.`, quotes, case) with a source map back to the caller's text |
| `text` | Sentence splitting, dictionary and model stress, homographs, `ё`, prepared/marked text with word ranges |
| `acoustic` | BERT window, `text_qf0`, `full_text`, length regulator, flow/decoder streaming, prosody labels, question rules |
| `engine` | Public `Engine`: load, voices, `synthesize`, timings and cancellation |

`Engine::synthesize` checks the cancellation closure before every sentence and
before every flow/decoder window; a cancelled call returns `Error::Cancelled`
and leaves the engine usable.

## Bundle

`gigaedge-models-v1` is assembled by `export/` (~220 MB, 37 files) and
published as flat GitHub Release assets plus `manifest.json`. The manifest
lists each file with its size and sha256; `Bundle::load` hashes them once, and
loading refuses a missing directory (`BundleNotInstalled`), a broken file
(`BundleCorrupt`, naming it) or an unsupported `format_version`
(`BundleIncompatible`). The release is not published yet: `download.rs` in the
application carries the pinned tag.

Licensing, per-file attribution and redistribution obligations are in
[NOTICE](NOTICE). The upstream `LICENSE.txt`, `NOTICE` and `licenses/` are
shipped inside the bundle.

## Verify

```bash
cargo test --manifest-path gigaedge/Cargo.toml
```

Unit tests (bundle arithmetic, voice parsing, the text stage, prosody labels,
question rules) run without the weights. Bundle-gated tests need a verified
directory and are skipped otherwise:

```bash
GIGAEDGE_BUNDLE=/path/to/bundle cargo test --manifest-path gigaedge/Cargo.toml
```

The gated suite checks the manifest hashes, the voice profile, real synthesis
(a second or more of finite, non-silent audio), monotone word timestamps inside
the reported duration, the sentence pause in the timeline, source ranges back
to the input text, cancellation followed by a successful synthesis, and the
unknown-voice error.

Synthesize a file by hand:

```bash
GIGAEDGE_BUNDLE=/path/to/bundle \
  cargo run --release --example synthesize -- /path/to/bundle out.wav voice_2 'Привет, мир!'
```

## Performance

One streaming pass, CPU only, release profile, two speaker voices. RTF is the
synthesis wall time over the audio duration; the model emits 256 samples per
frame at 24 kHz, 32 frames per decoder call.

Measured on the reference development machine (Ryzen 9 7900, 24 logical cores,
ONNX Runtime 1.27, `load-dynamic`, default four threads):

| Text | Audio | Wall time | RTF |
|------|-------|-----------|-----|
| 2 words | 1.15 s | 0.105 s | 0.09 |
| 3 sentences | 4.31 s | 0.260 s | 0.06 |
| 24 words, 5 sentences | 13.21 s | 0.717 s | 0.05 |

Behavior is specified in `openspec/specs/gigaedge-engine/`.
