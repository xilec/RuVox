## Context

The pipeline normalizes Markdown structure in `process_markdown_tracked`
(`tts-normalize/src/pipeline/mod.rs`), the first content phase: inline code,
ATX headings, blockquotes, `[text](url)` links and `N.` list markers. Nothing
consumes emphasis. `*` and `_` do not appear in `TRACKED_OPERATOR_KEYS`, the
leftover-symbol phase matched only `<`, `>`, `+`, `/` and `=`, and the shared
`SymbolNormalizer` knows `*` ("умножить") and `**` ("степень") but is called
only from the code and identifier normalizers.

So the character reached the engine. For GigaEdge that is a hard failure: its
`CONTRACT_SYMBOLS` (`gigaedge/src/text/marked.rs`) is
`"АЕЁИОУЫЭЮЯ .,;:?!-()\"^"`, `*` is not in it, `text_readability` answers
unreadable, and the preview disables synthesis ([#441]). A bolded numbered item
(`**1. Первый пункт**`) was worse than a lost character: the `**` kept the
line from starting with `N.`, so the list marker was never rewritten and the
line read «**один. Первый пункт**».

The regression suite already pins the leak instead of the fix:
`teratts/shell_redirect` expects «слэш*слэш» in its golden text, and the two
bolded year cases in `tts-normalize/tests/corpus/dates.toml` expect the markers
to survive.

## Goals / Non-Goals

**Goals:**

- A pasted Markdown text with emphasis reaches every engine with no `*` or `_`,
  and reads the words that were emphasized without gluing them together.
- An identifier keeps its underscores (`get_user_data`), arithmetic keeps its
  operator (`2*3`, `x**2`), and a bullet is structure rather than a word.
- The character mapping stays honest: a removed delimiter maps back to its own
  source position.

**Non-Goals:**

- A CommonMark implementation. Inline code spans, HTML and links are already
  consumed before this pass, and a full parser brings an emphasis tree this
  pipeline has no use for.
- Changing what `-` means. A leading `-` is both a list marker and the dialogue
  dash; the dash phase already gives it a pause, and stripping it would change
  the reading of ordinary prose.
- Removing `*` from the symbol table or renaming its readings.

## Decisions

### Decision: one scanner and an opener stack, not a regex pair

A regex (`(\*\*|__)(.+?)\1`) is the smallest diff, but it cannot tell the
opener from the closer: `слово**склейка**слово` would match on the markers
inside words, `get_user_data` would lose its underscores, and `2**3` would
become emphasis. Instead `normalizers/emphasis.rs` scans for maximal runs of one
character, classifies each run with CommonMark's flanking rules
(`left_flanking` / `right_flanking` over the neighbours' whitespace and
punctuation), and pairs the nearest unmatched opener of the same character from
a stack. Nested emphasis falls out of the stack (`**a *b* c**` strips the inner
pair first), and the `_` variant carries CommonMark's intraword restriction, so
an underscore between two letters can never open.

### Decision: a blank line splits the scope; a line break needs unambiguous runs

Emphasis may span a soft wrap in CommonMark (`**начало\nконец**`), so the scope
cannot simply be one line — a bolded paragraph would keep its markers and the
engine would still see them. But pairing freely across a whole paragraph lets a
stray opener capture a real one: with `**kwargs` on one line and
`слово**склейка**слово` on the next, the closer of the second line pairs with
the distant opener and the intended pair loses its closer.

The rule is therefore: a pair never spans a blank line, and a pair crosses a
line break only when **neither** run could also play the other role
(`can_open && can_close` is false for both). `**kwargs` at a line start can only
open, `слово**склейка**слово`'s markers are ambiguous, so the distant pair is
refused and the local one wins. `**начало\nконец**` has an unambiguous opener
and an unambiguous closer and pairs correctly.

### Decision: a space only where the removed run touched a word

Stripping `**` between two words without a space would glue them
(`слово**склейка**слово` → «словосклейкаслово»), and the engines pronounce that
as one token. The replacement is a space when the neighbour in the source is
alphanumeric and an empty string otherwise, so `**жирный**` at a word boundary
loses its markers alone while an intraword pair leaves a boundary. The inserted
space maps back to the removed run (`TrackedText::replace_byte_range` records
the replaced span), so a click on the word in the dialog still lands on real
text.

A run dropped between two spaces (`a ** b`) leaves the two source spaces
adjacent, so the leftover phase takes the earlier one back and the line keeps a
single gap — the whitespace normalizer ran long before this phase and would not
see it again.

### Decision: an unspaced numeric operator is not emphasis

`2*3*4` and `x**2` are arithmetic. The scan refuses to pair a run that sits
between two word characters with a digit on one side, which leaves it for the
leftover-symbol phase and its "умножить"/"степень" readings. The same shape
keeps `2**3` from being read as bold and `get_user_data` from being read as
emphasis — the flanking rules alone already exclude the underscore case, but the
explicit guard documents which shapes the pass deliberately declines.

### Decision: bullets are `*` and `+`; `-` stays

A `*` or `+` followed by whitespace at a line start is a list bullet, not
emphasis and not a word: today the line reads «умножить пункт» or «плюс пункт».
They are stripped with a `(?m)^[ \t]*[*+][ \t]+` regex next to the other
structure regexes. `-` is deliberately absent: it is the dialogue dash, the
dash phase gives it a pause, and an engine already reads it as punctuation —
stripping it would change plain-text reading for no gain.

### Decision: the leftover phase narrates the star, drops the underscore

A `*` that pairs with nothing is a wildcard (`/home/*/.ssh`) or broken markup
(`**kwargs`), not a word: it is dropped as a word boundary, with a space when it
sat between two non-whitespace characters. Only an unspaced run between two word
characters with a digit on one side keeps the shared table's reading. The
decision reads the neighbours from `mapping.original`: the digit phases run
before the leftover phase, so in the working text `2*3` is already «два*три»
and the digits are gone.

An `_` that survived every phase is a separator (a dunder the pass did not pair,
a key, an aligned snippet), so it is dropped the same way. Both characters are
in the engine-text invariant: no engine alphabet carries them, Russian models
drop them silently and glue the neighbours, and an alphabet-gated model blocks
the whole preview.

## Consequences

- A text where `*` really is a wildcard loses the sign but keeps its word
  boundary; an arithmetic sign between digits keeps its reading.
- The `teratts/shell_redirect` golden text changes from «слэш*слэш» to «слэш
  слэш»: the fixture was pinning the leak this change closes.
- Cost is one O(n) scan per pipeline run over the text plus one `Run` per
  delimiter run; the leftover fast path grows two `contains` checks and only
  allocates the source `Vec<char>` when a star survived.
- A `-` bullet keeps its dash reading. Recorded as a non-goal rather than an
  oversight: the dash is also dialogue punctuation.
- A merged closer that CommonMark would split (`**жирный *курсив***`) is not
  split: it closes the inner pair and the outer opener is left to the leftover
  phase, which drops it as broken markup. The reading is the same; the cost is a
  second pass over that text instead of one precise stack deduction.

[#441]: https://github.com/xilec/RuVox/issues/441
