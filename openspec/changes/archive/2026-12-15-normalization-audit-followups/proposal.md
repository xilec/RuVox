## Why

A normalization audit of a real release-summary text found three defects in the
text pipeline:

- an unsupported slash fraction (`23/28`, `18/18`, `13/22/24`) leaves its raw
  digits in the narrated text; Silero and GigaEdge drop them because their
  alphabets carry no digits, so the model input literally says «слэш» without
  the numbers;
- a slash after a Cyrillic word (`ветки/worktree`, `доки/OpenSpec.`) is treated
  as a rooted path, glues its reading to the word and reads the sentence period
  as a file extension («точка»);
- a letter-leading hex hash (`b7cd7a19`, `d29bf20`) reaches the identifier phase
  first, which splits its digit runs as numbers instead of reading the hash
  character by character.

The audit also exposed a process gap: a fix that turns the new corpus cases
green can still leave a different defect in the full source text, because the
audit rows are not all represented by one fixture. A normalization fix must be
re-checked by running the audit on the fixed pipeline and reading the normalized
text, not only by running tests.

## What Changes

- Unsupported slash fractions and slash chains read every side as a cardinal
  number word around «слэш»; a trailing percent, unit, currency or scale agrees
  with the final denominator. Simple fractions (`1/2`, `2/3`) are unchanged.
- The path phase skips a slash glued to a preceding word character, including
  Cyrillic, and keeps trailing sentence punctuation outside the path reading.
- A dedicated commit-hash phase runs before alphanumeric abbreviations and code
  identifiers on the narrated route. It reads a valid hex hash character by
  character. Hash-shaped runs inside inline code and hyphen/underscore
  identifier parts use the same character-by-character reading (including the
  existing `f34168f` inline-code case); a user-dictionary override still wins,
  and the Native identifier route is unchanged.
- `ai/rules/conventions.md` and the normalization-audit skill require a
  post-fix audit run on the original source text, with the fixed normalized
  text checked for the accepted rows and for new misreadings before a fix is
  reported.

## Non-goals

- `mpv` -> «мпв» and the `preview`/`tauri` dictionary gaps are not changed.
- Inline-code paths without a slash keep their existing reading.
- No engine frontend or model alphabet changes.

## Capabilities

- `text-pipeline` (added): a new requirement for slash ratios without a simple
  fraction and a new requirement for path boundaries in prose. Hex hashes
  already fall under the existing `Letter-digit tokens` requirement; this change
  restores it and adds regression coverage rather than changing the contract.

## Impact

- `tts-normalize`: numeric slash reader, path phase, commit-hash phase, unit
  tests and corpus cases.
- Rule docs and `CHANGELOG.md`.
- A normalization fix now carries an audit re-run on the original source text.
