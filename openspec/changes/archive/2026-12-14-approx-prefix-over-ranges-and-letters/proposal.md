## Why

The approximation prefix (`~`, `≈`, `±`) is consumed only when a bare number
follows it. Before a range (`~10–14 тыс.`) or before a token where the digits
are glued to Latin letters (`~3B`, `~30k`) no layer claims the prefix, so the
symbol reaches the engine verbatim: every shipped alphabet drops it without a
sound, the word «около»/«примерно» is never spoken, and the quantity loses its
approximation. The same blind spot makes `~30–35k` keep its left bound as raw
digits — the engine drops those too, so the listener hears only «тридцать пять
кей» — and a shared scale word after a range (`10–14 тыс.`) is swallowed by the
range reader, so «тысяч» is never said.

The user-reported case is exactly this class: a Markdown article with
`активны ~3B` normalized to `~три би`, reported from GigaEdge at
line 1, column 98.

## What Changes

- The numeric span layer consumes an approximation prefix together with the
  construct that follows it, not only a plain number:
  - a range reads «примерно от <X> до <Y>» (`~` and `≈`) and «плюс-минус от
    <X> до <Y>» (`±`), with both bounds in the genitive as a bare range does;
  - a number whose digits are glued to a Latin letter run reads the number in
    the prefix's case plus the letters' names («~3B» → «около трёх би»,
    «~30k» → «около тридцати кей», `≈3B` → «примерно три би»).
- A range SHALL read a shared scale word on its right bound in the genitive
  plural: «10–14 тыс.» → «от десяти до четырнадцати тысяч» (today the word is
  dropped and only the bounds are spoken).
- Regression cases land in the number corpus for every reading above.

Non-goals:

- a digit-glued Latin letter run after a **bare** number keeps its current
  owner (the abbreviation phase: `46k` → «сорок шесть кей», `3d` → «три д»);
  the numeric layer claims it only under an approximation prefix;
- a letter run is not reinterpreted as a scale word (`30k` is «тридцать кей»,
  not «тридцать тысяч»);
- a `~` with no number after it still gets no reading;
- a range whose right bound carries a letter run but has no approximation
  prefix (`30–35k`) keeps today's behavior;
- the English and the native-English routes are unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: the approximation prefix claims ranges and letter-suffixed
  numbers, and a range reads a shared scale word on its right bound.

## Impact

- `tts-normalize/src/pipeline/numeric/parse.rs` — span model (`Number` gains
  the glued letter run), prefix and range parsing.
- `tts-normalize/src/pipeline/numeric/read.rs` — the range prefix, the letter
  run reading and the scale word after a range.
- `tts-normalize/tests/corpus/ranges_percentages.toml` — regression cases.
- `openspec/specs/text-pipeline/spec.md` — the delta in this change.
- No new dependencies, no UI, no config field.
