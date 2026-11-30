## 1. Export and release the component

- [ ] 1.1 Add `teratts/export/export_ruaccent_nn.py` that pulls the four RUAccent
  ONNX models (fp32 + int8), the three tokenizer files, the accent vocabulary and
  the dictionaries from the pinned upstream revision, and writes
  `ruaccent-nn/{int8,fp32}/...` plus a manifest (format version, variant, files
  with path/asset/size/sha256).
- [ ] 1.2 Upload the two variants to a `ruaccent-nn-v1` GitHub release and verify
  the manifest against the downloaded files.
- [ ] 1.3 Document the release procedure in `teratts/export/README.md` and keep
  the MIT notice next to the models.

## 2. Rust accent pipeline

- [ ] 2.1 Add the `tokenizers` dependency to `teratts` and a component locator
  that reads `voices/ruaccent-nn/installed.json`.
- [ ] 2.2 Port the preprocessing: sentence split, character allow-list, ё/е
  normalization, word/punctuation split, `+` notation conversion.
- [ ] 2.3 Port the four model steps: stress-usage token classification,
  yo-homograph resolution, omograph NLI pair, character-level accent for OOV
  words, with the 512-token window and context halving.
- [ ] 2.4 Golden fixtures generated with upstream Python for the article sample,
  the год/года/году cases and the homograph phrases; parity test with the int8
  and fp32 variants (bundle-gated).

## 3. Engine integration

- [ ] 3.1 Add the accent pass before chunking, keeping explicit `+` marks and
  dictionary words authoritative.
- [ ] 3.2 Detect the component at synthesis start; fall back to the dictionary
  with a logged warning when it is missing or fails to load.
- [ ] 3.3 Measure the added latency and memory on the fixture article; record
  the numbers in the engine docs.

## 4. Download and inventory backend

- [ ] 4.1 Fetch and verify the component manifest, install one variant
  atomically into `voices/ruaccent-nn/<variant>/`, record `installed.json`.
- [ ] 4.2 Delete the component; switching variants replaces the previous one
  after a successful download.
- [ ] 4.3 Expose the inventory state and the download/delete commands through the
  IPC layer with typed errors.

## 5. UI

- [ ] 5.1 Add the «Акцентуатор» card to the model inventory: three-way selector
  (не скачивать / int8 / fp32), sizes, progress, delete, Russian explanations.
- [ ] 5.2 Show the active accentuation mode next to the engine entry point.
- [ ] 5.3 Update `docs/user-guide.md` and add the `[Unreleased]` CHANGELOG note.

## 6. Verification

- [ ] 6.1 `just test` and `just lint` green.
- [ ] 6.2 Manual pass: download int8, synthesize a text with год/года/году and
  homographs, compare with dictionary mode; delete the component and confirm the
  fallback.
- [ ] 6.3 Archive the change and sync the delta specs.
