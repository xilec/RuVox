## Context

`teratts` accentuates Russian text by looking words up in the RUAccent
dictionaries (`accents.json.gz`, `yo_words.json.gz`). The dictionaries store one
accent per word form, so context-dependent forms are wrong by construction:
«года» is stored as the colloquial plural, «году» as the dative, and prepositions
carry dictionary stress. The upstream RUAccent project ships a neural pipeline
that resolves these cases; its models are MIT-licensed ONNX files that are
deliberately excluded from the TTS bundle today.

## Goals

- Correct context-dependent stress (год/года/году, замок, мука, стрелки) and
  function-word handling for users who download the optional component.
- Keep the default download at ~410 MB: the accent component is a separate,
  optional asset.
- Never make synthesis fail because of the accent component.

## Non-Goals

- Replacing the TTS bundle or changing its version.
- A user-facing accentuation mode switch: the engine uses the component when it
  is installed and falls back to the dictionary otherwise.
- Porting the pipeline to other engines (silero-native, Piper) in this change.
- Quantising the models ourselves: the int8 files come from the upstream
  RUAccent export.

## Decisions

### Separate release asset, not a TTS bundle component

The component lives in its own GitHub release (`ruaccent-nn-v1`) with its own
manifest and version, and is installed under `voices/ruaccent-nn/<variant>/`.
Rationale: the TTS bundle stays 410 MB for every user; the accent component can
be updated independently of the voice models. The downloader reuses the existing
manifest/file verification shape (`path`, `asset`, `size`, `sha256`).

### Two variants, one code path

`int8` (default, ~150 MB) and `fp32` (~500 MB) are the same four models at
different precision, so the engine has one loader and one pipeline. The installed
variant is recorded in `voices/ruaccent-nn/installed.json`; only one variant is
installed at a time.

### Pipeline runs before chunking

Homograph resolution needs the sentence, while chunks are cut at a few hundred
characters. The accent pass therefore runs on the normalized text before
chunking, in sentence windows of at most 512 subword tokens (halving the context
window around the target when a sentence overflows, as upstream does). The
resulting `+` marks are consumed by the existing chunker/prepare path unchanged.

### Four models, faithful port of the upstream pipeline

`nn_stress_usage` (which words carry stress), `nn_yo_homograph` (ё restoration),
`nn_omograph` (NLI pair: sentence with `<w>word</w>` + stressed candidate) and
`nn_accent` (character-level model for out-of-vocabulary words). The Rust port
uses the Hugging Face `tokenizers` crate for the three tokenizer files and `ort`
for the sessions. Behaviour is pinned by golden fixtures generated with the
upstream Python implementation.

### Degradation, not failure

If the component is missing, unreadable or fails to load, the engine logs a
warning and uses the dictionary mode. A corrupt component must not block
synthesis; the inventory still shows the component as installed and offers
delete.

### Performance budget

Measured in the spike (Python, per sentence, warm models): int8 125 ms / 373 MB
RSS, fp32 192 ms / 708 MB. Rust is expected to be at least as fast; the accent
pass adds roughly 15–20 s to a 140 KB article, which is small against the
synthesis time and runs before the first chunk is queued.

## Risks

- **Tokenizer parity.** The upstream pipeline uses Hugging Face tokenizers
  through Python; the Rust crate must reproduce truncation/padding exactly.
  Mitigated by golden fixtures and a parity test on the article sample.
- **Memory.** Four ONNX sessions plus the dictionaries; int8 keeps the process
  near 400 MB. The component is loaded lazily on the first synthesis and can be
  dropped when the engine idles (same policy as the TTS sessions).
- **Quality regressions on ё-homographs.** Upstream misreads «мы все устали» as
  «всё»; accepted as an upstream limitation and documented in the guide.
- **Model licensing.** RUAccent is MIT; the bundle already ships
  `RUACCENT_NOTICE.txt`, the component ships the same notice.

## Migration

No stored data changes: the component is detected by the presence of its files,
and the dictionary path is unchanged. Users who do not download it see no
difference except the «года» fix already shipped for dictionary mode.
