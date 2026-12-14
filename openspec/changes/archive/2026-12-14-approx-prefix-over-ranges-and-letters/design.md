## Context

The numeric span layer (`tts-normalize/src/pipeline/numeric/`) scans a text once,
classifies each numeric candidate into a `Body` (`Number`, `Range`, `Date`, …)
and reads it. Approximation symbols are one shape in that layer: `parse_approx`
consumes `~`/`≈`/`±`, skips spaces, then hands the rest to `parse_at_digit` and
attaches `Approx` to the resulting `Body::Number`.

Two independent gaps break the prefix:

1. `parse_approx` destructures `Body::Number` and returns `None` for anything
   else, so a range after a prefix (`~10–14`) is not claimed at all;
2. `parse_plain` deliberately rejects a digit run glued to a letter (`3B`,
   `30k`, `35k`) and leaves that token to the abbreviation phase, so
   `parse_at_digit` yields `None` and the prefix is dropped.

A third, independent one hides in the range reader: `read_range` speaks a
shared percent/unit/currency but has no arm for `TrailingKind::Scale`, so
`10–14 тыс.` reads «от десяти до четырнадцати» and loses «тысяч».

The engine makes all three audible, not silent-but-harmless: no shipped
alphabet carries `~`, so the symbol is dropped (Silero-style, without a pause;
GigaEdge reads it as a separator) and the digits of an unclaimed left bound
disappear the same way.

## Goals / Non-Goals

**Goals:**

- An approximation prefix always finds its word: no `~`, `≈` or `±` survives
  the numeric phase when a numeric construct follows it.
- Ranges and letter-suffixed numbers read the prefix in the form the spec
  assigns to the symbol, with correct agreement.
- A shared scale word after a range is spoken.

**Non-Goals:**

- Making the numeric layer own every digit+letter token. That belongs to the
  abbreviation phase today and stays there for bare tokens.
- Reinterpreting a Latin letter run as a scale word (`30k` → «тридцать тысяч»).
- Giving a bare `~` (no number) a reading.
- The English and native-English routes.

## Decisions

### D1. The letter run is claimed by the numeric layer only under a prefix

A global "digits + Latin letters" rule in `parse_plain` would make
`Qwen4-35B-A3B` read as a range («от четырёх до тридцати пяти би»): the run
`4-35B` matches the range shape, and only the current "a letter after the right
bound rejects the range" guard keeps that model name in one piece. The bug
being fixed is about the prefix, so the run is allowed only on the path the
prefix opens (`parse_plain` gains a `Letters::{Denied, Allowed}` mode, and only
`parse_approx` passes `Allowed`).

Alternative considered: enable letters for every range (fixes bare `30–35k`).
Rejected for the reason above — the same rule re-reads model names.

### D2. The prefix word for a range is «примерно»

«около» governs the genitive of a single quantity, and «около от … до …» is not
Russian. A range under `~` or `≈` therefore reads «примерно от <X> до <Y>»;
`±` keeps «плюс-минус» in front of the same construct. A single number keeps
the current wording from the spec (точнее: `~` → «около» + genitive, `≈` →
«примерно», `±` → «плюс-минус»).

### D3. The prefix of a range lives in the left bound

`Span` has no `approx` field and adding one touches every constructor. A range
is already two `Number`s, and the left bound's own reading ignores `approx`
(`bound_genitive` only reads the value), so `left.approx` carries the prefix
for the whole range and `read_range` renders it once. This keeps the span model
and the scanners unchanged.

### D4. The letter run is data on the number, read through the shared table

`Number` gains `letters: Option<String>` (the exact `[A-Za-z]+` run). Its
reading appends `letter_name` per character — the same table the abbreviation
and code-identifier normalizers share, so «~3B» reads «около трёх би» and
`46k` outside the prefix keeps reading «сорок шесть кей».

The case comes from the prefix: `~` forces the genitive for the number part
(«около трёх би»), `≈`/`±` keep the nominative («примерно три би»).

### D5. A shared scale word reads in the genitive plural

`read_range` gains the `TrailingKind::Scale` arm and appends
`Scale::forms().2` («тысяч», «миллионов», «миллиардов»), then the currency the
range may carry. The bounds are already genitive, so the noun agrees.

## Risks / Trade-offs

- [The letter path reads letters the abbreviation table knows nothing about] →
  `letter_name` returns `None` for a non-ASCII letter; the run is not consumed
  then, and the prefix falls back to today's behavior (the symbol survives).
- [A model name right after `~`] → the prefix is the only trigger; a name is
  not written after an approximation sign in prose. A regression case pins
  `Qwen4-35B-A3B` outside the prefix.
- [Bare `30–35k` still leaves the left bound unread] → explicitly a non-goal:
  the letter run without a prefix belongs to the abbreviation phase, and the
  fix stays scoped to the reported class. Filed as a known limitation in the
  proposal, not silently fixed.
- [The English route drops the prefix and the letters] → `constructs::read_number`
  declines a number with a letter run, and `constructs::read_range` declines a
  range carrying a prefix or a letter run, so the span falls back to the Russian
  reading, which speaks both. An English wording for these shapes stays a
  non-goal; what matters is that the claim never silently eats the run.
- [Shapes the prefix still does not claim] → a date (`~10.05`), a clock value
  (`~12:30`), a slash fraction (`~1/2`), a Greek-letter run (`~5π`) and a token
  with a digit after the letters (`~3B5`) keep today's behavior: the symbol
  survives in the text. The change covers the reported class — a range and a
  Latin letter run — and leaves the rest to a follow-up.
- [No new golden fixture] → the fixture trio can only be generated by the app
  crate's harness, which does not build in the agent sandbox. The readings are
  pinned in the corpus instead, no existing fixture carries a prefix over a
  range or a letter run (checked by content), and the CI job runs the suite.
