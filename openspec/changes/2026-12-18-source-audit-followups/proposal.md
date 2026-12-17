## Why

The full-source audit required by `2026-12-18-cyrillic-digit-suffix` confirmed the
reported `1а` line is fixed, but the same `2026-12-17` source still produces
characters GigaEdge cannot read:

- Accented Latin prose words such as `Société`, `algériens` and `Lourenço` are
  skipped because the English word scan matches ASCII letters only.
- A bare `%` in a heading or table header has no owning phase: it is not part of
  a number, and the leftover-symbol pass does not treat it as readable.
- Years after a Cyrillic name joined by a hyphen (`Кимберли-1882`,
  `Иджора-1923`) stay as digits because the numeric layer's hyphen guard treats
  every letter before a hyphen as an identifier prefix.

The narrated output still contains those characters, so the audit is not clean.

## What Changes

- The English word scan SHALL match Unicode Latin letters and combining marks,
  not only ASCII, so an accented word is one prose word whether the accent is
  precomposed or decomposed. On a `Narrate` profile, Latin diacritics, attached
  combining marks and common ligatures SHALL fold to their ASCII base before
  lookup/transliteration; `Société` reads «сосит», `Lourenço` reads «лауренко».
  Non-Latin characters stay untouched, and the `Native` route keeps the original
  spelling with a `ProseLatin` annotation.
- On a `Narrate` profile, the mixed-token phase SHALL also claim an accented
  Latin letter-digit token
  (`Société2`, `1ère`, `2ème`), including a capitalized word before digits. Its
  Latin run SHALL use the same folding English path; ASCII camelCase identifiers
  keep their existing owner.

  The `Native` route SHALL leave the token unchanged and annotate it as a code
  identifier.
- A bare `%` SHALL read «процент» when the active profile expands units; a
  profile that keeps units native SHALL keep the sign.
- The numeric layer SHALL allow a digit run after a hyphen preceded by a
  Cyrillic letter, so `Кимберли-1882` reads the year. The guard for a Latin
  letter or underscore before the hyphen stays in place for identifiers such as
  `UTF-8` and `GLM-5`.
- Regression coverage: unit tests, corpus cases, and a full-source re-audit.

## Non-goals

- Translating or reading non-Latin scripts, or changing TeraTTS/other native
  Latin handling.
- Removing the Latin identifier guard (`UTF-8`, `GLM-5`, `my_var-2`).
- A general pronunciation dictionary for accented words; folding handles the
  spelling, existing English rules handle the reading.
- Engine profile/alphabets or symbols not found by this audit.

## Capabilities

- `text-pipeline` (modified): accented Latin prose words, bare percent signs,
  and Cyrillic letter-hyphen prefixes become speakable.

## Impact

- `tts-normalize`: English word scan and folding, leftover percent handling,
  numeric digit-start guard, unit tests and corpus cases.
- `CHANGELOG.md`: `[Unreleased]` notes.
- Full-source audit of the original report.
- No API or profile change.
