## Context

The numeric span layer ([`tts-normalize/src/pipeline/numeric`](../../../../../tts-normalize/src/pipeline/numeric))
parses numeric shapes in `parse.rs` and turns them into words in `read.rs`. A
four-digit value becomes a year only when the surrounding text says so; the year
word ("год", "года", "году", …) is *not* owned by the span — the reader looks at
the raw text after the digits to classify it.

That neighbour lookup uses four different helpers: `read_token` (parse side),
`next_token`, `next_word` and `prev_word` (read side), each with its own idea of
where a token ends. `read_token` returns everything up to whitespace, so
`"год,"` is the token; `next_token` does the same; only `year_plural_after`
trims punctuation. The year vocabulary match is exact, so one glued character
flips the year to a cardinal and leaves the noun dangling. The same assumption
sits in the date path (`consume_optional_year_word`), the dash-range path
(`parse_range_trailing`) and the `-м` suffix path, which is why the symptom is
not one line but four sites.

The corpus already contains the year readings, but they are `target` cases and
`corpus_target_rate` is `#[ignore]`d, so the end-to-end suite never ran them;
the only sentence-final locked case is a numeric date (no year word in the
source). The regression guard was designed (the corpus README promises the
`target → locked` flip once the layer ships) but never armed.

## Goals / Non-Goals

**Goals:**

- One tokenization rule for the year word, shared by the scanner and the reader,
  so punctuation cannot change the reading at any of the sites.
- The punctuation stays in the output; no character is consumed twice.
- The reported paragraph ("… 2026 год, 44,1 килогерца, 100 процентов. …")
  becomes a regression case at both the corpus and the golden-fixture level.
- No measurable normalization slowdown.
- Arm the numeric corpus so this class is caught by CI from now on.

**Non-Goals:**

- Migrating units, currencies and times onto the same tokenizer (they are not
  broken; the helper is where the next migration starts).
- Making the parser own the year word as part of the span. That would move span
  ends and the character mapping for every year and is the follow-up if another
  neighbour-context gap appears.

## Decisions

### Decision: a shared `YearWord` vocabulary plus one tokenizer

Add `YearWord` (the ten forms: eight full words plus "г." and "гг.") and
`year_word_at(text, pos)` to `parse.rs`. The function skips the same whitespace
`next_token` skipped (including `\n`/`\r`, so a hard-wrapped source line does not
break the construct), reads the token, and matches **exact first, then with
trailing punctuation stripped**. It returns the matched form and the end of the
word itself, so the punctuation is not consumed.

All five sites use it: `read_year`, the `-м` suffix arm of `read_suffix`,
`consume_optional_year_word`, `parse_range_trailing` and `year_plural_after`.
The subsets each site accepts live as `YearWord` methods (`is_range_word`,
`follows_date`), and `year_word_case` becomes an exhaustive match on the enum —
adding a form forces the reader to decide its case instead of silently missing
it.

Alternatives rejected:

- **Trim punctuation at each site.** Smallest diff, but the boundary rule would
  stay duplicated five times — the exact structure that produced this bug.
- **Parser owns the year word as a trailing construct.** The cleanest long-term
  shape, but it moves span ends, span replacement and the character mapping for
  every year and date, which is a much larger blast radius than the bug needs.

### Decision: exact match before the trim

The period belongs to the abbreviation forms ("г.", "гг."), while a
sentence-final period does not. Matching the untrimmed token first preserves the
abbreviation (and its consuming `end`), and the trimmed retry handles
`"годы."`, `"году,"`, `"год)"`, `"год**"`. A token that is punctuation only, or
a longer word (`"годовой."`), never matches.

The trim set is scoped to the year word
(`. , ; : ! ? … ) » " ' — – * _ ` ~ ] }`). `parse_trailing`'s
scale/currency trimming is deliberately left alone: there a period belongs to
the abbreviation ("5 тыс."), so trimming it would leave the dot in the output.

### Decision: keep `next_token` for the `с … по …` frame

The frame check requires the whole next token to be exactly "по"/"до"; switching
it to a word prefix would treat "по-русски" as a frame. It runs only for
`с/со/от` and stays as is.

### Decision: arm the corpus, do not just add cases

Flip the 199 `target` cases to `locked` (they pass) in a separate commit and add
the punctuation/date/range cases as `locked`. The `target` mechanism stays for
future epics; the harness documentation and corpus README record that the #343
targets are armed.

## Risks / Trade-offs

- **A punctuation-only or non-year token matching by accident** → the vocabulary
  is a closed enum and the trimmed retry runs only on the token boundary, not on
  a prefix; unit tests cover `"годовой."`, `"года,"`, `"г."`.
- **Whitespace behaviour change for a year word on the next line** → the
  tokenizer skips exactly the `next_token` whitespace set (` `, NBSP, `\t`,
  `\n`, `\r`), so no regression.
- **The corpus flip makes CI stricter for future intentional changes** → that is
  the point; such a change updates the affected corpus case deliberately.
- **Golden fixture drift if the app's Silero profile diverges from the reference
  profile** → the app already asserts they are equal
  (`profile_matches_the_pipeline_reference_it_implements`), and the fixture is
  generated from `REFERENCE_PROFILE`.
- **Performance** → the helper replaces `next_token`'s `String` allocation with a
  slice and matches the exact lowercase spelling before any lowercasing. An
  interleaved A/B release harness (best of five runs, three rounds) measured the
  year-heavy 0.31 MiB sample at 0.1378 s before / 0.1392 s after (+1.0%), the
  mixed 0.32 MiB sample at 0.1228 s / 0.1226 s (flat) and prose at 0.0519 s /
  0.0523 s (+0.8%) — the fix costs at most ~1% on a sample made almost entirely
  of years, against a 2-4 MiB/s pipeline.

## Migration Plan

No data or API migration. The behavior is internal to the pipeline; the corpus
and golden fixture ship with the change. Rollback is a revert of the branch.

## Open Questions

None. The decision to flip the whole corpus (not only the year cases) is
recorded above; it is mechanical and covered by the existing distribution guard.
