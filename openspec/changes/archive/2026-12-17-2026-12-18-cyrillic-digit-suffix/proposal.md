## Why

The GigaEdge preview of the 2026-12-17 bug report stops on `1` (U+0031) at
`**Таблица 1а. Доколониальные города и Эфиопия**`. The table label `1а` mixes a
digit with a Cyrillic letter: the number layer declines a digit followed by a
non-Greek letter so the alphanumeric phase can read the token as a whole, but
the mixed-token phase only matched ASCII Latin letter runs. No phase claimed
the token, so the digit reached an engine whose alphabet has none. The same
source has `1а` again in the sentence about tables.

## What Changes

- The mixed-token phase SHALL also recognize a token that mixes Russian Cyrillic
  letters and ASCII digits (`1а`, `2ГИС`, `а1`).
- On a profile that narrates Latin prose, a Cyrillic letter run SHALL be kept as
  written and digit runs SHALL be read as Russian numerals; the runs join with
  single spaces (`1а` → «один а»).
- On a profile that reads Latin prose natively, the token SHALL stay unchanged
  and SHALL be annotated as a code-identifier span, as Latin letter-digit tokens
  are.
- The numeric layer SHALL keep deferring a digit glued to a Cyrillic letter; the
  mixed-token phase now owns that deferral.
- Regression coverage: a unit test, a corpus case, and a GigaEdge golden
  fixture with the reported line; the full report source is audited after the
  fix.

## Non-goals

- Other scripts glued to digits (Greek formulas keep their number-only reading;
  CJK, Armenian, Hebrew and other alphabetic scripts are not claimed).
- Hyphenated labels (`1-а`) or a Cyrillic letter-digit pair buried inside a
  larger word without a token boundary.
- Case forms or declension for table labels; `1а` keeps the nominative numeral
  and the letter as written.
- Engine alphabets, profiles, or the Latin mixed-case identifier rules.

## Capabilities

- `text-pipeline` (modified): letter-digit token handling gains Russian
  Cyrillic tokens; the existing Latin rules are unchanged.

## Impact

- `tts-normalize`: mixed-token regex and reading, unit test, corpus case.
- `src-tauri`: GigaEdge golden fixture.
- `CHANGELOG.md`: `[Unreleased]` note.
- No API or profile change.
