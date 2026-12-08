## Why

RuVox ships four TTS engines; the default TeraTTSv2 is accurate but slow on
long texts, while the faster Silero Native is noticeably rougher. Issue #411
evaluated GigaEdge TTS (`ai-sage/GigaEdge-Models`, component `tts.oss.1.0.0`)
and found an in-process ONNX VITS backend that is several times faster than
TeraTTSv2 on CPU while bringing a full Russian text frontend of its own
(stress, ё, homographs, pauses, numbers). Its own frontend is a large C++
subsystem, so adopting it wholesale would cost weeks before the first sound.

The change adds GigaEdge as a fifth engine in the cheapest useful shape: its
acoustic pipeline and the pronunciation-critical part of its frontend run on
text that RuVox has already normalized. The engine gets a fast, full-band
24 kHz Russian voice; RuVox keeps ownership of numbers, units, URLs, code and
English, which is where its normalization is strongest and where a second
normalizer would only fight it. Engine-native text handling stays out of scope
and is evaluated separately.

## What Changes

- A new in-process `gigaedge` crate: bundle verification, streaming VITS
  inference (BERT wordpiece + first layer, `text_qf0`, `full_text`, length
  regulator, flow, decoder, pause predictor), the pronunciation-critical text
  stage (dictionary stress and the small stress model, ё, homograph dictionary,
  `+` marks and pauses), word timestamps derived from the length regulator, and
  cancellation with typed errors.
- A new `EngineKind::GigaEdge` with a text profile that keeps digits, units and
  Latin with the RuVox pipeline (`Expanded`/`Expanded`/`Narrate`),
  `Stress::Manual`, `Charset::ModelAlphabet`, `Markup::None` and a
  sentence-sized chunk limit.
- An on-demand model bundle: a maintainer exporter, a versioned manifest pinned
  to one release tag, a `gigaedge.json` channel file, and the
  `download_gigaedge_bundle` command with the existing progress event family.
- Application wiring: adapter, availability probe, engine switcher and startup
  fallback, `gigaedge_voice` config field, voice catalogue, generation-params
  identity.
- Settings and model inventory: the engine option with its two voices, the
  bundle download action, and an inventory row with size, version and the
  engine quality bar.
- Licensing and attribution: bundle `NOTICE` and `licenses/`, the product
  attribution line, and the README/NOTICE updates required by the per-file
  licenses (MIT models, Apache-2.0 ruBERT layer, CC BY-SA dictionaries,
  BSD-style CMUdict data).

## Capabilities

### New Capabilities

- `gigaedge-engine`: what the engine loads, how it prepares RuVox-normalized
  text, how it synthesizes and reports timing, and how it fails and cancels.

### Modified Capabilities

- `model-bundles`: the inventory gains a GigaEdge asset and the channel
  discovery, install, update and delete flows apply to it.
- `ui`: the Settings engine list, the voice selector, the bundle download
  action and the model inventory gain the GigaEdge entries.

## Impact

- New crate `gigaedge/` (workspace member, `just test-gigaedge`, CI rust job
  and cargo cache).
- `src-tauri`: `tts/gigaedge/` adapter, availability, switcher, startup
  fallback, config schema, model lifecycle asset, download command, dictionary
  scope.
- `src/`: engine and voice types, Settings, model inventory, bundle prompt,
  engine selection, generation params, both i18n catalogs.
- `tts-normalize`: `EngineKind::GigaEdge` and its `TextProfile`; no pipeline
  behavior change.
- Docs and packaging: `README.md` / `README.en.md`, `docs/user-guide.md`,
  `docs/development.md`, `CHANGELOG.md`, a new `gigaedge/NOTICE`, and a
  ~220 MB on-demand bundle that no build embeds.

## Non-goals

- Engine-native text handling: its numbers, units, dates, agreement, English
  and foreign-word frontend stays unported; English keeps going through the
  RuVox transliteration pipeline.
- Streaming synthesis into the player (issue #347), engine-side speed control
  (playback keeps `scaletempo2`), the neural homograph models (~50 MB) and the
  optional `morph.dict` unless stress needs it.
- Quantized or GPU inference, voice cloning, and changing the default engine.
- A C++/FFI wrapper around the upstream SDK; the SDK is used only as the
  parity oracle.
