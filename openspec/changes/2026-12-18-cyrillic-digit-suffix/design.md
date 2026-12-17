## Context

The bug sits on the seam between the numeric layer and the mixed-token phase.
`parse_plain` returns `None` when a parsed number is followed by a
non-Greek alphabetic character, because the mixed-token phase is supposed to
read the whole alphanumeric token. For Latin that contract holds: `re_mixed_alnum`
matches `3d`, `p95` and the other letter-digit shapes. For Cyrillic it did not:
the regex admitted only ASCII letter runs, and no other phase claimed `1а`
either, so the digit survived into GigaEdge. The nearby Greek case is different:
`2π` is a formula, so the numeric layer claims the number and leaves the letter
to the Greek expansion (`два пи`).

## Goals / Non-Goals

**Goals**

- A token mixing Russian Cyrillic letters and ASCII digits is read as one token
  on every narrating profile, with no digit reaching the engine.
- The existing Latin mixed-token behavior and camelCase exclusion stay intact.

**Non-Goals**

- Covering non-Russian alphabetic scripts.
- Changing numeric-layer handling of Greek formulas.

## Decisions

### D1. Extend the mixed-token phase, not the numeric layer

The numeric layer already defers the whole token in its digit-letter guard. The
missing owner is the mixed-token phase, so `re_mixed_alnum` gains Russian
Cyrillic alternatives alongside its Latin forms. Letting the numeric layer claim
the number and leave the letter was rejected: it would duplicate the
alphanumeric split, and `letter_run` and its letter-name reading only know ASCII
Latin. A separate Cyrillic phase was also rejected — it would repeat the split
logic and leave two owners for one token shape.

### D2. Keep the Cyrillic letter run as written

`mixed_alnum_reading` resolves European letter runs through the code/English
normalizers, which only know ASCII letter names; a Cyrillic run through them
would fall back to `?` or transliteration. The engine already reads Cyrillic
natively, so the run is passed through unchanged and only the digit run is read
as a numeral. The runs join with single spaces, matching the Latin token
reading: `1а` → «один а», `2ГИС` → «два ГИС», `а1` → «а один».

### D3. Match Cyrillic in either case, but keep the Latin case guard

Latin tokens deliberately exclude mixed-case letter runs because the identifier
phase owns camelCase. There is no Cyrillic identifier scan in that phase, so a
mixed-case Cyrillic run inside a digit token has no other owner and is matched
in either case. Cyrillic letter tokens are also annotated as `CodeIdentifier`
on the Native route, where the engine reads the digits itself; this mirrors the
Latin mixed-token annotation and does not change the text.

### D4. Validation includes the full source, not only the reported row

The preview reports only the first unreadable character, and the same source
contains a second `1а`. The fix therefore adds unit, corpus and golden-fixture
coverage and re-runs the normalization audit on the original report source for
GigaEdge, checking that no digit, Latin letter or out-of-alphabet character
remains in the narrated text.

## Risks / Trade-offs

- [Cyrillic case preservation] `2ГИС` keeps its capitalization in the pipeline
  text; engine formatting already handles case, and changing it would be a
  broader output change.
- [Native-route spans] Cyrillic mixed tokens on the Native route now receive
  `CodeIdentifier` spans where they had none. The text is unchanged; the span
  matches the treatment of Latin mixed tokens.
- [Other scripts] The numeric guard still defers letters of other alphabetic
  scripts that the mixed-token phase does not match. That pre-existing gap is
  outside this fix and is listed in Non-goals.
