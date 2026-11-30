## Why

The dictionary accentuation in `teratts` cannot disambiguate homographs: RUAccent
keeps one accent per word form, so «года» always gets the colloquial plural
accent («год+а») and «в году» gets the dative one («г+оду»). The neural RUAccent
pipeline resolves both from the sentence context and additionally restores «ё»,
skips function words and accents out-of-vocabulary words.

A spike on a real article (80 sentences) showed the neural pipeline fixing every
«год» form (genitive «г+ода», locative «год+у», dative «г+оду»), the
«замок»/«мука»/«стрелки» homographs and the preposition stress that the
dictionary mode gets wrong. The int8 variant runs at 125 ms/sentence with
373 MB peak RSS and differs from fp32 in 3 of 80 lines (proper nouns only).

## What Changes

- New optional model asset `ruaccent-nn` (RUAccent, MIT, ONNX) in two variants:
  `int8` (~150 MB) and `fp32` (~500 MB), downloaded on demand from its own
  GitHub release with a verified manifest.
- `teratts` gains a neural accentuation pass (four ONNX models + Hugging Face
  tokenizers) that runs before chunking, so homographs see the sentence context;
  the dictionary mode stays the fallback and keeps the «года» correction.
- The model inventory gains an «Акцентуатор» card with a three-way download
  choice (не скачивать / int8 / fp32) and a delete action.
- The user guide documents the component, the recommended int8 variant and the
  fallback behaviour.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `teratts-engine`: neural accentuation mode with sentence-window context,
  dictionary fallback, typed degradation on a broken component.
- `model-bundles`: optional accent component inventory, variant selection,
  verified download and deletion.
- `ui`: the accent card in the model inventory dialog and the user-guide entry.
