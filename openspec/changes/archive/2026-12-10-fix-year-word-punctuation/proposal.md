## Why

A year word glued to sentence punctuation or Markdown markup defeats the
numeric layer's year detection: the token is `год,` (comma included), does not
match the year-word vocabulary, and the four-digit value falls back to a
cardinal while the noun stays in the text. `2026 год,` reads «две тысячи
двадцать шесть год,», and `к 2030 году.` reads «к двум тысячам двадцати шести
году.». The same boundary assumption breaks a written date's year word
(`15 января 2026 года.` → «… шестого года года.»), a dash year range
(`2020–2024 годы.` → «от … до … шестого годы.») and the `-м` suffix form. Only
the year word that happens to be the last token or is followed by a space
reads correctly.

The corpus has carried year cases since the numeric span layer landed, but they
are `target` and the target check is `#[ignore]`d, so CI never ran them; the
one sentence-final locked case is a numeric date — a different code path. The
phrase is therefore one of the most common real-world shapes and is invisible
to the regression suite.

## What Changes

- One punctuation-aware year-word tokenizer in the numeric span layer
  (`parse::year_word_at`) plus a `YearWord` vocabulary enum shared by the
  scanner and the reader. The five sites that look for a year word stop
  re-deriving the token boundary, so punctuation can no longer flip the
  reading.
- Punctuation and markup glued to the year word no longer change the reading;
  the punctuation itself stays in the output, and the word is never consumed
  twice.
- The corpus year cases flip from `target` to `locked` and gain sentence-final,
  comma, closing-parenthesis, Markdown and written-date cases, so the behavior
  is regression-guarded in CI.
- A golden pipeline fixture pins the reported paragraph end to end.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: the "Years, ordinals, and decades" requirement gains the
  punctuation-invariance rule and its scenarios.

## Impact

- `tts-normalize/src/pipeline/numeric/parse.rs` and `read.rs`: year-word
  tokenization, case selection, and the date/range trailing parsers.
- `tts-normalize/tests/corpus/dates.toml`: new punctuation cases, year cases
  flipped to `locked`, and the rest of the #343 `target` corpus armed the same
  way.
- `src-tauri/tests/fixtures/pipeline/silero/`: one new golden fixture.
- No API, profile, engine or UI change. A year without a year-word context
  still reads as a cardinal, and the normalization cost stays flat (the shared
  tokenizer allocates less than the `next_token` it replaces).

## Non-goals

- Moving every neighbour lookup in the numeric layer (units, currencies, times)
  onto the shared tokenizer. Only the year word is broken today; the shared
  helper is the place to migrate the next one.
- Making the parser own the year word as part of the span, which would change
  span ends and character mapping for every year. Recorded in `design.md` as
  the follow-up if another neighbour-context gap appears.
- Changing the reading of a year with no year-word context: the cardinal
  fallback stays.
