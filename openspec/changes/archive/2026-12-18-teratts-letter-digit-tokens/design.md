## Context

`TextProfile` has two independent capabilities: `reads_latin_natively` /
`route.identifier` describe whether the engine can read Latin text, while
`digits: Expanded` says the model alphabet has no digits and the pipeline must
spell every digit out. TeraTTSv2 combines the native Latin routes with
`digits: Expanded`. The letter-digit handling was gated only on the effective
Latin prose route (`narrate_latin`) and the `Narrate` identifier route, so on
TeraTTS the token `C602` — and every other letter-digit token, including
digit-bearing identifiers such as `Wav2Vec2` and `getUserData2` — survived
untouched and its digits were reported as unreadable (`6`, U+0036).

## Goals / Non-Goals

**Goals**

- When `digits: Expanded`, no token containing a digit reaches the engine
  verbatim, including under `Native` prose and identifier routes.
- Pure Latin words and digit-free identifiers keep the existing native text and
  annotation.
- A profile with `digits: Native` keeps the existing `Native` behavior (token
  verbatim plus a native span).

**Non-Goals**

- Reading native fenced code blocks that contain digits; `code_block` is a
  separate route and not part of the reported prose token.
- Changing readings, profiles, or engine alphabets; no hybrid Latin+Cyrillic
  token is introduced.

## Decisions

### D1. Gate digit-bearing tokens on `digits: Expanded`, not on the prose route

A `Native` route means the engine reads Latin letters itself; it does not mean
the engine reads digits. The pipeline already uses this rule for alphanumeric
abbreviations (`IPv6` is narrated on both prose routes). The mixed-token and
identifier phases now treat any token containing a digit as required narration
whenever `digits: Expanded`, while digit-free Latin fragments remain on the
profile route.

### D2. Reuse the narrated reading for the whole token

The whole token is read exactly as the `Narrate` route reads it: the
identifier phase splits camel/snake/kebab shapes, the mixed-token phase reads
letter runs through the existing letter-name/code/English chain and digit runs
through the number normalizer, and hex hashes stay character-by-character.
Keeping the letter half native while expanding only digits was rejected: it
would split one identifier into two language segments, complicate span and
char-mapping handling, and contradict the existing whole-token reading of
`IPv6` and mixed-case identifiers. The token loses its native span because its
output is now Cyrillic.

### D3. Run identifier patterns selectively on the Native route

When the identifier route is `Native` and digits are `Expanded`, the phase
still scans the identifier patterns, but replaces only matches containing an
ASCII digit. Pure identifiers are left untouched and recorded as native spans
after the replacements, so they keep their existing annotation. The English
phase likewise narrates only mixed-alnum/accented-alnum tokens when the prose
route is `Native` with digits expanded, then records native prose spans for the
remaining Latin words.

### D4. Lock the class with the profile combination, not one token

Unit tests cover the reported `C602` line plus mixed CIS/uppercase/lowercase
tokens, Cyrillic and accented alnum tokens, and digit-bearing identifiers on
the TeraTTS profile. A TeraTTS golden fixture pins the reported line and its
char mapping. Tests keep the `digits: Native` native-route expectation intact
so a later change cannot narrate tokens on native-digit profiles.

## Risks / Trade-offs

- TeraTTS no longer reads digit-bearing identifiers in its English voice; the
  previous behavior dropped their digits, so the Russian reading is the first
  readable output for these tokens.
- Existing tests pinned the leaked native text (`Wav2Vec2`, `b7cd7a19` under
  TeraTTS); those expectations are updated together with the fixture.

## Migration Plan

No data or API migration. The change lands in the pipeline and its fixtures.
