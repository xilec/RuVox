## 1. Bundle and release

- [x] 1.1 Add `gigaedge/export/` — a uv-managed maintainer script that downloads
  the pinned `ai-sage/GigaEdge-Models` revision, validates each graph's opset and
  input/output names against the expected signatures (`bert` wordpiece input,
  `text_qf0`/`full_text`/`length_regulator`/`flow`/`decoder` with
  `prev_outputs`, `pause_predictor` with `bert_embeddings`), copies the acoustic
  models with their `.onnx.data` weights, `bert_vocab.txt`, `voice.json`,
  `question_rules.json`, the `text/ru/` pronunciation subset, `LICENSE.txt`,
  `NOTICE` and `licenses/`, and writes `manifest.json` (`format_version`,
  `bundle_version`, `model_id`, `model_version`, `upstream_repo`,
  `upstream_revision`, `opset`, `sample_rate`, `created_at_utc`, `files[]` with
  `path`/`asset`/`size`/`sha256`, `voices[]` with `id`/`speaker`). Its README
  documents the update procedure. Verify: running it on the downloaded snapshot
  produces a bundle whose files hash as the manifest says, totals ~220 MB, and
  contains no `english.dict`, no number/unit/date table, no `morph.dict` and no
  neural homograph files.
- [ ] 1.2 (pending publication) Publish the `gigaedge-models-v1` GitHub Release with the flat asset
  names from the manifest, `manifest.json` and the license files; verify through
  `gh api repos/xilec/RuVox/releases/tags/gigaedge-models-v1` and download one
  small file back to compare its sha256. Verify: every manifest file has a
  matching asset and a fresh full download verifies.
- [ ] 1.3 (the channel is committed with the manifest sha/size; re-check it against the published release) Add `model-channels/gigaedge.json` (`format_version`, `asset`,
  `bundle_version`, `manifest_url`, `manifest_sha256`, `size_bytes`,
  `published_at`) and a test that it parses as a channel. Verify: the file
  matches the published release and `channel_url("gigaedge")` resolves.

## 2. Crate skeleton and model loading

- [x] 2.1 Create the `gigaedge` crate: `Cargo.toml` with the workspace
  `ort`/`ort-sys` pins (`=2.0.0-rc.12`, `load-dynamic` + `disable-linking`),
  `hound`, `serde`, `serde_json`, `sha2`, `thiserror`, `tracing`, `rand` (if the
  test tier needs it); add the crate to the root workspace members; write
  `README.md` (what the crate is for, which command checks it) and `error.rs`
  with the typed error enum. Verify: `cargo check --manifest-path
  gigaedge/Cargo.toml` passes and the crate builds in the workspace.
- [x] 2.2 `bundle.rs`: parse and verify `manifest.json` — `format_version`
  support, per-file existence, size and sha256, missing file, incompatible
  version; expose `model_id`, `bundle_version`, `upstream_revision`, voices.
  Verify: unit tests for a valid bundle, a corrupted file, a truncated file, an
  unsupported version and a missing bundle; no ONNX session is opened on any
  failure path.
- [x] 2.3 `voice.rs`: parse `voice.json` (alphabet, `blank_intersperse`,
  `length_scale`, `noise_scale`, `noise_scale_w`, `gain_db`, `pause_threshold`,
  streaming windows, `model_sample_rate`, `n_speakers`), validate the required
  Russian symbols, the speaker table and the streaming shapes. Verify: unit
  tests on the real `voice.json`, a missing symbol, a negative speaker and a
  speaker beyond `n_speakers`.
- [x] 2.4 `data/` readers for the text files: the binary `stress.dict` and
  `yo.dict` format (header, sorted keys, Adler-32 checksum), the TSV tables
  (`stress_overrides.tsv`, `hyphen.tsv`, `e_to_eh.tsv`, `homographs.tsv`,
  `homographs_priors.tsv`, `yo_extra.tsv`, `no_pause_words.txt`) and the
  `stress_vocab.txt` tokenizer. Verify: unit tests on the real files plus a
  malformed header, a bad checksum, an unsorted key and a truncated file.

## 3. Text preparation

- [x] 3.1 `text/format.rs`: lower-case the input, map `—`/`–` to `-`,
  `«»`/„“” to `"`, `…` to `.`, drop codepoints outside the voice alphabet
  (separator to space), keep `+` marks, and build the codepoint map back to the
  input. Verify: unit tests for a dash, a guillemet, an ellipsis, a dropped `№`,
  a surviving digit, and offsets that map back to the original codepoints.
- [x] 3.2 `text/sentences.rs`: port the SDK sentence splitter with
  `max_sentence_chars` 180 (clamped by the acoustic ceiling of 400) and the
  pause plan (sentence, clause, word), preserving abbreviations the pipeline
  left. Verify: unit tests for `.?!`, a quote after the full stop, a decimal
  point and a sentence longer than the limit.
- [x] 3.3 `text/stress.rs`: the stress stage in the upstream order — explicit
  `+`, hyphenated words from `hyphen.tsv` and letter-name tables, `yo.dict` and
  `yo_extra.tsv`, homograph rules and priors, `stress_overrides.tsv`, one-vowel
  words, `e_to_eh.tsv`, `stress.dict`, then the unknown-word model. Verify: unit
  tests for a dictionary word, an explicit `+`, an unknown word, a ё word, a
  homograph rule win, a prior fallback and a hyphenated compound.
- [x] 3.4 `text/stress_model.rs`: run `stress.onnx` with `stress_vocab.txt` for
  words unknown to every table, with the documented confidence and tie rules.
  Verify: bundle-gated test asserts a stress for a fabricated unknown word and
  that a dictionary word never reaches the model.
- [x] 3.5 `text/prepare.rs`: build the plain spelling for BERT (no stress
  marks, `ё` as written) and the marked spelling for the acoustic model
  (upper-case stressed vowels and `ё`, `^` pauses, spacing before `.,;:?!-)` and
  after `(`), with word ranges in both. Verify: unit tests for a two-sentence
  text, a `+` word, a ё word, a pause mark and a word range that stays inside
  both spellings.

## 4. Acoustic pipeline

- [x] 4.1 `acoustic/bert.rs` and `acoustic/wordpiece.rs`: tokenize the plain
  text with `bert_vocab.txt` (lower-case, unknown token) and run `bert.onnx`
  to embeddings with the attention mask. Verify: bundle-gated test compares the
  token ids and the embedding shape against the reference trace.
- [x] 4.2 `acoustic/text_ids.rs`: encode the marked text into `text_ids` over
  the voice alphabet with blank interspersion, rejecting symbols outside the
  alphabet before any tensor is built. Verify: unit tests for a Cyrillic word, a
  paused sentence, a symbol outside the alphabet and the `2 * symbols + 1`
  length.
- [x] 4.3 `acoustic/prosody.rs` and `question_rules.rs`: derive the quality
  labels from the voice configuration and `question_rules.json` for the
  sentence. Verify: bundle-gated test compares the labels against the reference
  trace for a statement and a question.
- [x] 4.4 `acoustic/start.rs`: run `text_qf0` and `full_text`, validate `w_ceil`
  (positive, under the per-symbol bound, frames-by-positions under the memory
  bound) and run `length_regulator` to obtain `z_p`/`y_mask`. Verify:
  bundle-gated test asserts the shapes, a non-silent first window and the error
  on a malformed duration.
- [x] 4.5 `acoustic/stream.rs`: run `flow` and `decoder` in windows with the
  `prev_outputs` state, assemble the waveform, apply the voice gain reference,
  insert the sentence and punctuation pauses, and write 24 kHz mono PCM16.
  Verify: bundle-gated test asserts the WAV header, the duration within one
  window, non-silence, no clipping and a pause between two sentences.
- [x] 4.6 `acoustic/pauses.rs`: run `pause_predictor.onnx` on the BERT
  embeddings where `pause_threshold` allows and insert the word pauses; skip
  the model when the file is absent. Verify: bundle-gated test with and without
  the model, and a text with no punctuation but a predicted pause.

## 5. Timestamps, cancellation and errors

- [x] 5.1 `timestamps.rs`: sum the `w_ceil` frames of every word range, convert
  frames to seconds with the observed frame length, shift by the inserted
  pauses, clamp to the produced duration, and translate the char offsets through
  the formatting map. Verify: unit tests for monotonic non-overlapping words, a
  zero-frame word, a pause between sentences and offsets that map back to the
  input.
- [x] 5.2 Implement the proportional fallback at sentence granularity used when
  the duration output is unusable, without failing synthesis. Verify: a
  test-injected broken `w_ceil` still produces timestamps inside the duration.
- [x] 5.3 `engine.rs`: the public `Engine` (load, warmup, synthesize, cancel,
  model info) with the `AtomicBool` cancellation checked before every sentence
  and every window, no WAV on cancel, and the typed error mapping. Verify: unit
  tests for cancel-before-first-window, cancel-mid-text, a second synthesis
  after a cancel, and every error code.

## 6. Application integration

- [x] 6.1 `tts-normalize`: add `EngineKind::GigaEdge` (`"gigaedge"`) to the
  enum, `ALL`, `as_str`, the profile registry and `GIGAEDGE_PROFILE`
  (`ru` only, `reads_latin_natively: false`, `Narrate/Narrate`, `Digits::Expanded`,
  `Units::Expanded`, `Stress::Manual`, `Charset::ModelAlphabet`,
  `Chars(400)`, `Markup::None`, paragraph 500 ms / segment 250 ms). Verify: the
  registry test covers the new variant and the profile validates.
- [x] 6.2 `src-tauri/src/tts/gigaedge/`: the `TtsEngine` adapter mapping the
  crate `Engine` to `synthesize`/`synthesize_spans` (default span handling), the
  staged WAV, the error mapping table, `model_info`, `kill_current` and
  `shutdown`; re-export `EngineKind`. Verify: adapter unit tests for the error
  mapping and the profile selection.
- [x] 6.3 `tts/availability.rs`: add `gigaedge` to `AvailableEngines`, a
  stat-only `probe_gigaedge` with `gigaedge.bundle_missing` and
  `gigaedge.bundle_incompatible` reasons, and the profile capability. Verify:
  unit tests for an absent bundle, a valid bundle, a corrupt manifest and a
  bundle with a missing sized file.
- [x] 6.4 `tts/switcher.rs` and `lib.rs`: build the engine from the bundle dir,
  extend `EngineDirs` and the startup fallback (missing bundle stays on Piper,
  the persisted `engine` value is untouched), and wire the initial warmup.
  Verify: switcher tests for a missing bundle, a complete bundle and the
  fallback path.
- [x] 6.5 `storage/schema.rs`: add `gigaedge_voice` (default `"voice_2"`) and
  its `UIConfigPatch` field, with the existing defaulting rules. Verify: storage
  tests for a legacy config without the field, a round-trip and an unknown
  value.
- [x] 6.6 `commands/model_lifecycle.rs` and `commands/mod.rs`: add the
  `gigaedge` asset (bundle dir resolution, `inspect_bundle` with version, model
  id, upstream revision and the two voices, install/update/delete, inventory
  rows) and the `download_gigaedge_bundle` command with the
  `bundle_download_*` events and `engine: "gigaedge"`. Verify: command tests
  for install, delete, active-asset refusal and progress events.
- [x] 6.7 Add `get_gigaedge_voices` returning the installed manifest voice ids
  (empty without a bundle), mirroring the TeraTTS catalogue. Verify: command
  test for an installed bundle, a missing bundle and a corrupt manifest.
- [x] 6.8 `commands/synthesis.rs` and `dictionary`: map `gigaedge_voice` in
  `voice_for_engine`, record the engine and voice in the generation snapshot,
  add the `dictionary.scope.gigaedge` scope and its label. Verify: snapshot test
  for a GigaEdge entry; dictionary scope parsing round-trips.

## 7. Frontend

- [x] 7.1 `src/lib/tauri.ts` and `engineSelection.ts`: add `gigaedge` to
  `EngineKind`, `AvailableEngines`, `UIConfig`, `UIConfigPatch`, the voice
  mapping and the availability coercion; add the GigaEdge face state to the
  Settings form. Verify: `pnpm typecheck` and the engine-selection unit tests.
- [x] 7.2 Settings: add the «GigaEdge» engine option, the voice selector with
  localized names, the bundle download action with progress, the English-text
  fallback hint behaviour and the coerced-engine handling. Verify: the Settings
  component tests for voice listing, saved voice missing from the catalogue and
  bundle download.
- [x] 7.3 Model inventory: add the GigaEdge row with version, model id,
  upstream revision, size, both voices, download/delete/update and the quality
  bar. Verify: the model-assets component tests for installed, missing and
  active states.
- [x] 7.4 i18n: add the RU and EN strings for the engine label, the two voices,
  the bundle prompt copy, the inventory row and the availability reasons.
  Verify: the i18n parity test covers both catalogs.
- [x] 7.5 Recording-parameters dialog: show the GigaEdge engine and its voice
  names through the shared display helpers. Verify: the dialog test for a
  GigaEdge snapshot.

## 8. Documentation and licensing

- [x] 8.1 `gigaedge/NOTICE`: record the upstream model, the pinned revision, the
  per-file licenses (MIT models, Apache-2.0 ruBERT layer, MIT RUAccent and
  Silero Stress, BSD-style CMUdict derivative, CC BY-SA 4.0 dictionaries), the
  redistribution obligations and the statement that no file was modified. Verify:
  the notice names every license file shipped in the bundle.
- [x] 8.2 `README.md` and `README.en.md`: add the engine to the feature list and
  the attribution line with the upstream link; regenerate the English mirror
  from the Russian primary. Verify: both files carry the line.
- [x] 8.3 `docs/user-guide.md`, `docs/development.md` and `CHANGELOG.md`: the
  engine and voice section of the guide with an ASCII mockup, the crate test
  command, and the `[Unreleased]` note. Verify: the guide matches the shipped
  Settings layout.

## 9. Validation

- [ ] 9.1 (deferred: the C++ SDK parity fixtures need a build of the reference demo and a 220 MB artifact; the streaming arithmetic is covered by un-gated unit tests instead) Parity fixtures: build the C++ SDK demo once, synthesize the fixture
  set (stress words, ё, homographs, two sentences, a question, a long sentence)
  and store its stage traces and WAVs under `gigaedge/tests/fixtures/`; add the
  bundle-gated parity suite comparing marked text, stress items and word ranges
  exactly and audio within tolerance. Verify: `cargo test --manifest-path
  gigaedge/Cargo.toml` passes with the bundle and skips cleanly without it.
- [x] 9.2 `justfile` and CI: add `test-gigaedge`, extend the rust job and the
  cargo cache with the new crate. Verify: `just test-gigaedge` runs locally and
  the CI rust job covers the crate.
- [x] 9.3 Gates: `cargo fmt --check`, `cargo clippy -- -D warnings`, the Rust
  test suites (docker builder per the project memory), `pnpm typecheck`,
  `pnpm test:unit`, `openspec validate add-gigaedge-engine`. Verify: all green.
- [x] 9.4 Manual listening pass: start the app on the branch, give the user the
  checklist (#398 article, code-heavy text, a homograph pair, numbers/dates, an
  English term, both voices) and fix the accepted defects on the branch. Verify:
  the user accepts the sound or names the defect.
  _Done 2026-12-09: UI run on the branch (GigaEdge · Женский, 6.57 s of audio,
  correct word timings and generation metadata), three WAV samples listened to;
  the user accepted the sound with no defects. The downloader was also
  exercised end to end against a local HTTP release (progress, 37/37 files
  hash-verified, bundle usable by the app)._
- [x] 9.5 Reviewer pass (`ruvox-reviewer` over the branch diff, DeepSeek model),
  fix loop, archive the change and sync the delta specs. Verify: the reviewer's
  accepted findings are committed, the archive commit contains the synced specs,
  and `openspec validate --all` passes.
  _Review: four shards (backend, frontend, spec, core), fixes in `87e6d49`,
  manifest-parser tests in `37aeb09`; validate --all green. Archive commit
  follows this edit._
