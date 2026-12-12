## Why

No engine alphabet carries an ASCII digit: GigaEdge's voice alphabet is
lower-case Cyrillic plus a few separators, and the preview's readability probe
blocks synthesis on the first digit it finds. Prose numbers are rewritten by the
number phases, but a token whose digits are glued to letters or punctuation —
`` `v0.7.0` ``, `` `f34168f` ``, `` `utf8` `` — is neither a number nor a word,
so `CodeIdentifierNormalizer::transliterate_parts` fell through to
`basic_transliterate`, which copies characters it does not map. The normalized
text kept `в0.7.0` and `ф34168ф`, the preview showed "Символ вне алфавита
движка" for `0`, and the text could not be synthesized
([#444](https://github.com/xilec/RuVox/issues/444)).

The defect also hid behind #441: the report that first surfaced an unreadable
`*` carried `v0.7.0` on the same line, so stripping the emphasis markers only
moved the probe to the next unreadable character.

## What Changes

- A part that mixes letters and digits is read run by run: a letter run through
  the usual word chain (dictionary, code-word table, curated English, all-caps
  abbreviation, spelling rules), a digit run as a number.
- A dot between two digits separates version components and reads «точка»; any
  other punctuation inside such a part carries no sound.
- Table readings still outrank the split: `mp3` keeps «эм пэ три» from the
  built-in table instead of becoming «мп три».
- No ASCII digit reaches the engine from an identifier or a code span, so the
  readability probe no longer blocks a document that mentions a version or a
  commit hash.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: the "Markdown constructs" requirement states that digits
  inside an identifier or a code span read as numbers, that a dot between two
  digits reads «точка», and pins the version and hash readings with a scenario.

## Impact

- `tts-normalize/src/pipeline/normalizers/code.rs`: `transliterate_parts` is
  split into `read_part`, `read_word` and `read_mixed_part`, keeping the
  existing order for digits-only, dictionary, table, curated and all-caps
  shapes.
- `tts-normalize/src/pipeline/normalizers/code.rs` tests and
  `tts-normalize/src/pipeline/tests.rs`: the pinned `foo1;` reading changes and
  the version, hash and glued-digit shapes are pinned.
- Every caller of the identifier normalizer: camelCase, snake_case, kebab-case
  and inline code. No API, profile, engine or UI change.

## Non-goals

- Reading dots as «точка» outside digit runs: a file name keeps dropping them.
- Deciding whether a number is a version, a port or a quantity; the run is read
  as a number and the punctuation inside it as a separator.
- Touching the prose path: prose numbers and Latin words with digits are already
  rewritten there.
