## Why

The normalization audit of a real developer message found readings no spec
covers. A relative path or a branch name keeps its `/`, and the engine silently
drops the character, gluing the neighbours (`фит/квалити` → «фитквалити»). A
commit hash is parsed as a number with a unit (`50c6792` → «пятьдесят си шесть
тысяч семьсот девяносто два»). A lone `=` in prose is never spoken at all,
even though the operator phase deliberately leaves it alone. Each case is a rule
gap, not a dictionary gap: the fix belongs in the pipeline, so every text with
the same shape reads the same way instead of waiting for its own exception.

## What Changes

- `text-pipeline` "Operators and special symbols": the leftover-symbol phase
  reads a bare `/` as «слэш» and a bare `=` as «равно», one reading per sign,
  after every earlier phase has had its chance (URLs, paths, operators, code).
  The single `=` stays out of the operator phase — it is now spoken later
  instead of never.
- `text-pipeline` "Letter-digit tokens": a token that looks like a hex hash
  (6+ characters of `[0-9a-f]`, at least one digit and one letter) reads
  character by character instead of splitting into letter and digit runs:
  digits as numerals, letters as names (`50c6792` → «пять ноль цэ шесть семь
  девять два»).
- Dictionary: `ui` → «ю ай», `ai` → «эй ай», `pnpm`/`npm`/`npx` → «пнпм»/
  «нпм»/«нпкс», `tauri` → «таури», `md` → «эм ди» in `IT_TERMS`; `qmetrics` →
  «кью метрикс», `width` → «видс», `changelog` → «чейнджлог» in
  `ENGLISH_WORDS`.
- Identifier case bug: a camelCase part reads through the same word rules as
  prose regardless of its original case, so `Width` stops falling to
  letter-by-letter spelling (`scrollWidth` → «скролл видс»).

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `text-pipeline`: the leftover-symbol phase owns `/` and `=`, and a hash-like
  letter-digit token reads per character.

## Impact

- Affected specs: `text-pipeline`.
- Affected code: `tts-normalize/src/pipeline/mod.rs` (leftover-symbol phase),
  `tts-normalize/src/pipeline/normalizers/english.rs` (the hash predicate sits
  beside the letter-digit rule; the dictionary tables),
  `tts-normalize/src/pipeline/normalizers/code.rs` (case comparison), golden
  fixtures and corpus cases.
- User-visible: branch names and relative paths are narrated with «слэш»,
  commit hashes are spelled out, `=` is spoken, and a handful of common terms
  stop being misread.

## Non-goals

- Detecting "branch name vs file path": every leftover slash is spoken, no
  guessing.
- Removing the pinned bare-filename behaviour: the dot before an extension is
  still not read.
- The syllable-based transliteration rewrite (#433) and the alphabet-validation
  error flow — both separate changes.
