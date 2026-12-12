## Context

`CodeIdentifierNormalizer` reads identifiers and inline code. Its
`transliterate_parts` chain handled a whole part: all digits became a number, a
table entry or the spelling rules handled a word, and anything else — a version,
a commit hash, a file name — fell to `basic_transliterate`, which maps ASCII
letters to Cyrillic and copies whatever it does not map. Digits are never
mapped, so they survived into the engine text.

The engines' alphabets carry no digit. GigaEdge reads the normalized text with
`Engine::text_readability`, finds the first character outside the voice
alphabet, and the preview blocks synthesis until the user edits the text; that
is issue #444.

## Goals / Non-Goals

**Goals**

- No ASCII digit reaches the engine from an identifier or a code span.
- A version reads as a version («в ноль точка семь точка ноль»), a hash as
  spelled characters, and a word glued to a digit («utf8», «mp3») keeps its
  familiar reading.
- The split changes only the shapes that used to leak digits; every other part
  keeps its current reading.

**Non-Goals**

- A general number-with-separator grammar for prose. The prose path already
  rewrites numbers, units and dates; this change is about identifiers.
- Reading dots as «точка» in file names or paths.

## Decisions

### Decision: split the part, read the runs

`read_part` keeps the old order for whole-part shapes (digits, dictionary,
tables, curated English) and only then, if the part still contains an ASCII
digit, hands it to `read_mixed_part`. That function walks the part once: an
ASCII letter run goes through `read_word`, a digit run through
`number_to_russian`, a dot between two digits becomes «точка», any other
punctuation is skipped, and a run in another script is passed through.

Splitting first keeps each reading local: `f34168f` is «ф три четыре один шесть
восемь ф» because the hash has no structure the pipeline could know, while
`getUser2Data` still splits on the case boundary before this code sees it.

### Decision: tables outrank the split

`mp3` is in the built-in code-word table as «эм пэ три», and tokens like `v8`
have no entry. Checking the table and the curated English list before the split
keeps the curated readings and only falls back to run-by-run spelling for the
unknown shapes.

### Decision: a dot between digits is «точка»

`v0.7.0` is a version: dropping the dots would read «в ноль семь ноль», which a
listener cannot map back to the source. «Точка» is short, unambiguous and sits
between two numbers, so `v0.7.0` reads as the version it is. A dot anywhere else
carries no sound, matching the existing rule that punctuation around a code
token carries no sound (`forge*`, `worktrees:`).

### Decision: long digit runs fall back to digit-by-digit

The number table covers 0–1000 and the generic branch spells the digits of
larger values. A run that does not fit `u64` is spelled digit by digit instead
of collapsing to zero.

## Consequences

- The `foo1;` case changes from «фоо1;» to «фу один»: the pin that kept the
  digits is replaced by the new rule.
- Any identifier that used to keep digits now spells them; the change is
  visible in the preview and in tests, not in the API.
- The character mapping still points every inserted word at the source token,
  because the replacement goes through the same tracked replacement the phase
  already used.
