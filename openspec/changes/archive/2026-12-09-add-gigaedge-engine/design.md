## Context

RuVox has four TTS engines behind one `TtsEngine` trait. An engine declares
what it can read through a `TextProfile` (`tts-contract`), receives already
normalized text with span annotations, writes a single WAV, and returns word
timestamps in normalized-text coordinates that the application maps back
through the pipeline `char_mapping`. Downloadable models use one bundle
pipeline: a versioned `manifest.json` with per-file size and sha256, a
`<asset>.json` channel file, an inventory row, and the
`bundle_download_*` event family.

Issue #411 evaluated GigaEdge TTS (`ai-sage/GigaEdge-Models`, component
`tts.oss.1.0.0`): an ONNX VITS voice, 24 kHz mono, two speakers
(`voice_1` female, `voice_2` male), ~280 MB upstream. Its model part has
`models/` (`bert.onnx` + 127 MB of weights, `text_qf0.onnx`,
`full_text.onnx`, `length_regulator.onnx`, `flow.onnx`, `decoder.onnx`,
`pause_predictor.onnx`, `bert_vocab.txt`, `voice.json`, `question_rules.json`)
and `text/ru/` (stress dictionaries and models, `yo.dict`, homograph tables,
number/date/unit/English data). The upstream C++ SDK implements the text
frontend in ~10k lines: a `TextNormalizer` that expands numbers, units, dates
and abbreviations and agrees them, an `EnglishReader` that transliterates Latin
into Russian, a `Stresser` that resolves stress, ё and homographs, and an
`AcousticModel` that runs BERT, the VITS graphs and the pause model while
streaming audio.

Two facts from that evaluation shape this design. First, the engine cannot
speak English: its alphabet has no Latin letters and its English reader
produces Russian transliteration (`weekend` → `уик+энд`), so "engine-native
English" is not a capability RuVox lacks. Second, the frontend is a subsystem,
not a wrapper; porting it wholesale is a multi-week project with a large
surface for divergence.

RuVox already normalizes text into Russian words with punctuation, expands
numbers and units, and transliterates English. The engine therefore receives
that normalized text and only needs the pronunciation-critical part of its
frontend: stress, ё, homographs, sentence splitting and the acoustic input
encoding.

## Goals / Non-Goals

**Goals:**

- A fifth in-process engine, `gigaedge`, with a verified on-demand bundle and
  the same adapter contract as the existing engines.
- The pronunciation-critical part of the upstream frontend ported faithfully:
  stress (dictionary and unknown-word model), ё, homograph rules and priors,
  sentence splitting, `+` stress marks, pauses and the acoustic alphabet.
- Accurate word timestamps derived from the model's duration output instead of
  a post-hoc estimate.
- No change for the four existing engines and no change to the default engine.

**Non-Goals:**

- Numbers, units, dates, agreement, English and foreign-word frontend: the
  RuVox pipeline keeps them (see proposal non-goals).
- Engine-native text handling and a `TextProfile` capability for it.
- Streaming into the player, engine-side speed control, the neural homograph
  models, quantized or GPU inference.
- Bit-exact parity with the C++ SDK: the models inject noise, so parity is
  checked on stage outputs and on audio tolerances.

## Decisions

### D1. A separate `gigaedge` crate

The engine lives in `gigaedge/`, path-depended on by `src-tauri`, mirroring
`teratts/` and `silero-native/`. It owns bundle verification, the ONNX
sessions, text preparation, synthesis, timestamps and typed errors; the
application adapter only maps it onto `TtsEngine`.

- *Alternative — a module under `src-tauri/src/tts/`*: rejected. The bundle
  verifier, the binary dictionary readers and the parity tests would live in
  the application crate and the crate-level test command would disappear; the
  two previous engines established the crate boundary for this reason.
- *Alternative — vendor the C++ SDK behind FFI*: rejected for the shipped
  path. It brings a CMake build into three platforms, a second ONNX Runtime
  consumer next to the pinned dynamic one, C++ exceptions across the boundary,
  no word timestamps and no per-phrase control. The SDK stays a reference
  oracle.

### D2. The text path is a port of the pronunciation stage, not a second normalizer

The crate takes the pipeline's normalized text and runs, in order:

1. a formatting pass that lower-cases, maps the punctuation RuVox emits
   (`—`, `«»`, `…`, quotes) to the engine's alphabet, keeps `+` marks and
   records a codepoint map back to the input;
2. sentence splitting with the SDK's limits (`max_sentence_chars` 180 by
   default, 400 at the acoustic ceiling);
3. the ported `Stresser`: user `+` marks first, then hyphenated words, ё,
   homograph rules and priors, overrides, one-vowel words, the stress
   dictionary, and the unknown-word stress model;
4. `Prepare`: the plain spelling for BERT (no stress marks) and the marked
   spelling for the acoustic model (upper-case stressed vowels and ё, `^`
   pauses), with word ranges in both.

No numeral, unit, date, abbreviation, agreement or English stage is ported:
the pipeline already produced Russian words. This is also why the profile
declares `Digits::Expanded`, `Units::Expanded` and `Narrate` routes; letting
both normalizers run would expand constructs twice.

- *Alternative — port the full frontend and feed raw text*: rejected for this
  change. It duplicates normalization for no Russian gain, doubles the port
  surface (numerals, units, dates, agreement, English, morphology) and is the
  subject of a separate change if the engine earns it.
- *Alternative — reuse the TeraTTS crate's RUAccent dictionary accentuation*:
  rejected. It couples the new engine to another engine's bundle and drops the
  unknown-word stress model, the homograph rules and the `ё` restoration that
  make the voice pronounce its training data.
- *Alternative — feed the text without stress and let the model guess*:
  rejected. The acoustic model is trained on fully stressed input; unstressed
  words get arbitrary stress.

### D3. A bundle with the acoustic and the pronunciation data, no normalizer data

`gigaedge-models-v1` ships:

- `models/` — the six acoustic graphs with their weights, `bert_vocab.txt`,
  `voice.json`, `question_rules.json`, `pause_predictor.onnx` and weights;
- `text/ru/` — `stress.dict`, `stress.onnx` and `stress_vocab.txt`,
  `yo.dict`, `yo_extra.tsv`, `homographs.tsv`, `homographs_priors.tsv`,
  `stress_overrides.tsv`, `hyphen.tsv`, `no_pause_words.txt`,
  `e_to_eh.tsv`;
- `LICENSE.txt`, the upstream `NOTICE`, and `licenses/` with every upstream
  license text.

Excluded: `english.dict`, the number/unit/date/abbreviation/reading tables,
`morph.dict`, the 50 MB neural homograph pair and `homographs.data`, and the
ruBERT vocabulary is kept (it is the BERT input). The bundle is ~220 MB.
The manifest follows the TeraTTS shape (`format_version`, `bundle_version`,
`model_id`, `model_version`, `upstream_repo`, `upstream_revision`, `opset`,
`sample_rate`, `created_at_utc`, `files[]` with `path`/`asset`/`size`/`sha256`,
`voices[]` with `id`/`speaker`) and is verified before any session opens.

- *Alternative — ship the whole 280 MB upstream part*: rejected. It carries
  data this change never reads; a later change can add it with a bundle
  version bump.
- *Alternative — GGUF/audio.cpp*: rejected. It adds a new inference runtime and
  a third-party port to validate, for the same weights.

### D4. One acoustic session set, streaming state per phrase, threads from the host

The crate opens the seven sessions on the CPU execution provider, runs them on
a blocking thread, and keeps the flow/decoder state (`prev_outputs`) per
phrase. One synthesis runs at a time per engine instance: the stateful graphs
cannot be shared across concurrent phrases without a session set per lane, and
a second set would double the ~200 MB model footprint. The RTF measured for
the reference implementation (~0.03) leaves the queue's parallelism to other
engines; this engine's speed is its own.

- *Alternative — a lane pool like `teratts`*: rejected for v1 on memory; revisit
  if long-article latency becomes visible.
- *Alternative — one session per streamed window*: rejected; the flow/decoder
  state is the model contract.

### D5. Word timestamps come from the model's durations

`full_text` returns `w_ceil` (frames per acoustic symbol) and the length
regulator returns `y_mask`. The crate keeps the word ranges of the marked
text, sums the durations of the symbols inside each word, converts frames to
samples with the ratio read from the first decoded chunk, adds the sentence
pauses it inserts, and returns per-word `[start, end)` in seconds plus the
formatted-text offsets. The offset map from D2 translates those back to the
normalized text the adapter received; `map_via_spans` then takes them to the
original text.

Timestamps are clamped to the produced duration, monotonic and non-overlapping;
a word with no frames gets a zero-length interval at the previous end. If
`w_ceil` or the frame ratio is unusable, the crate falls back to the existing
proportional estimate at sentence granularity rather than failing synthesis.

- *Alternative — estimate by characters like `teratts`*: rejected. The model
  already gives frame durations; using them is both cheaper and better, and
  the word-highlight feature is a product promise.
- *Alternative — require an external aligner*: rejected as a new dependency.

### D6. The profile and chunking

`GIGAEDGE_PROFILE`: `languages: ["ru"]`, `reads_latin_natively: false`,
`identifier: Narrate`, `code_block: Narrate`, `Digits::Expanded`,
`Units::Expanded`, `Stress::Auto`, `Charset::ModelAlphabet`, `Markup::None`,
`Limit::Chars(400)`, pauses 500 ms paragraph / 150 ms segment (the engine's
own defaults).

`Chars(400)` is the acoustic ceiling in the model's training-length measure
at speed 1, not a codepoint count; the engine still splits internally at 180
characters and inserts its sentence and punctuation pauses. The profile
declares `Charset::ModelAlphabet` so the adapter, not the pipeline, owns the
final filter; the formatting pass drops or maps what the alphabet rejects and
counts the loss in one warn.

- *Alternative — `Limit::Chars(180)` to match the internal splitter*: rejected.
  It multiplies application-level chunk joins for no acoustic gain; the engine
  splits more accurately because it sees the sentence context.

### D7. Voices, sample rate and playback parameters

Two voices from `voice.json` (`voice_1` female, `voice_2` male); the config
field is `gigaedge_voice`, default `voice_2` like the upstream graph config.
The engine always writes 24 kHz mono PCM16; the app reads the actual rate from
the WAV header and the Opus encoder resamples when needed. Speed stays with
mpv's `scaletempo2`; the engine's own `speed` is fixed at 1.0.

- *Alternative — expose engine speed*: rejected. It would compete with the
  player control and change duration behavior.

### D8. Cancellation and typed errors

`kill_current` flips an `AtomicBool`; the crate checks it before each sentence
and each flow/decoder step, drops the phrase and writes no WAV. Errors are
typed and map to the application's codes:

| Crate error | TtsError code |
|---|---|
| bundle missing | `bundle_not_installed` |
| bundle corrupt / truncated | `bundle_corrupt` |
| unsupported format version | `bundle_incompatible` |
| unknown voice | `voice_unknown` |
| text the alphabet cannot represent | `text_invalid` |
| ONNX/inference failure | `synthesis_failed` |
| cancelled | `gigaedge_cancelled` |

The adapter's messages are Russian and name the bundle directory or the voice,
matching the TeraTTS/Silero Native wording.

### D9. Application wiring mirrors TeraTTS

- `EngineKind::GigaEdge` with serde `"gigaedge"` in `ALL`, `as_str`, the
  profile registry and the availability map (stat-only probe; reasons
  `gigaedge.bundle_missing` and `gigaedge.bundle_incompatible`).
- `EngineDirs` gains `gigaedge_bundle`, `AppState` gains the data dir, the
  startup fallback treats a missing bundle like the other engines and keeps
  the persisted value.
- New commands `download_gigaedge_bundle` (events `engine: "gigaedge"`) and
  `get_gigaedge_voices`; the model lifecycle gains the `gigaedge` asset for
  inventory, install, update and delete.
- Settings gains the engine option, the voice selector and the download
  action; the model inventory gains the row with size, version and quality
  bar; both i18n catalogs get the strings.

### D10. Licensing

The bundle redistributes MIT model files, an Apache-2.0 ruBERT first layer,
RUAccent and Silero Stress models (MIT), a BSD-style CMUdict derivative and
CC BY-SA 4.0 dictionaries. The bundle keeps `LICENSE.txt`, the upstream
`NOTICE` and every `licenses/` text; `gigaedge/NOTICE` records the
redistribution and the changes made upstream; `README.md` and `README.en.md`
carry the attribution line. No file is modified.

## Risks / Trade-offs

- **Stress quality without the full normalizer** → the pipeline's numeric
  expansions may contain words the stress dictionary lacks, and the
  unknown-word model is weaker than contextual stress. Mitigation: port the
  complete `Stresser` (rules, overrides, hyphenation, homographs, model), and
  make the manual listening pass a merge gate on the #398 article and a
  code-heavy text.
- **Divergence from the C++ reference** → the port can drift in sentence
  splitting, punctuation mapping or pause placement. Mitigation: build the
  SDK demo once and store its outputs and stage traces as fixtures; compare
  stage outputs (marked text, stress items, word ranges) exactly, and audio
  within tolerance.
- **No bit-exact audio** → the graphs take noise scales. Mitigation: tests
  assert duration, non-silence, no clipping and timestamp invariants, not
  sample equality.
- **Bundle growth** → 220 MB is another row on disk. Mitigation: on-demand,
  deletable, not embedded in any build; the inventory shows the size before
  download.
- **Timestamps at sentence joins** → silence and pause insertion are ours, not
  the model's. Mitigation: one timeline is built while audio is appended, and
  every timestamp is derived from it, never from a second calculation.
- **ONNX opset/ORT compatibility** → the graphs are fp32 ONNX from a recent
  export. Mitigation: the exporter validates opsets and I/O names; a
  bundle-gated smoke test runs the first chunk on the pinned ORT.
- **Windows build** → no new native toolchain, but the bundle path and long
  file names need a Windows smoke test. Mitigation: the existing CI rust job
  and the release manual pass.

## Migration Plan

The change is additive: a new engine, a new optional bundle, a new config
field with a default. No existing config is rewritten, the default engine stays
TeraTTSv2, and a missing bundle leaves the app on its current engine. Rolling
back is reverting the branch; an installed bundle is inert without the engine
and can be deleted from the inventory.

## Open Questions

- Does the ported `Stresser` alone reach acceptable quality, or does the
  normalizer's `is_word` handling (capitalized words vs abbreviations) need a
  small port? Decide after the first listening pass.
- Is `morph.dict` needed by the stress stage in practice? The header lists it
  for the normalizer's noun analysis; confirm against the C++ trace and drop
  it from the bundle if unused.
- Default voice: `voice_2` matches the upstream graph config; decide after
  listening to both on the benchmark set.
- Pause tuning: the engine's 500/150/20 ms defaults; revisit in the manual
  listening pass.
