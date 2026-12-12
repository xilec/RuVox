## Context

The pipeline normalizes Markdown structure before any content phase. A pasted
document reaches it in whatever dialect its source used, and every construct the
pass does not recognize leaves its punctuation in the engine text. The engines
that gate on their alphabet (GigaEdge) stop at the first unreadable character
and block synthesis for the whole document, so one missed construct costs the
user the entire text.

The first two fixes covered emphasis (#441) and digits inside identifiers and
inline code (#444). A sweep over the rest of the syntax found six more families,
listed in the proposal.

## Goals / Non-Goals

**Goals**

- Every construct in the sweep reads as structure plus its text, and the
  GigaEdge alphabet accepts everything that leaves the pipeline.
- A regression test covers all 24 constructs, so the next construct added to
  the list is caught rather than reported by a user.
- The reading of the constructs the change adds is pinned by exact text.

**Non-Goals**

- A CommonMark parser.
- Reading HTML tags (a deliberate «меньше див больше» reading, see the
  operators requirement).
- Dropping `%` or `\` as leftovers: a native profile reads a percentage and a
  Windows path with them.

## Decisions

### Decision: strip markers, keep the text editable

Every new construct is removed in two or more separate replacement passes, the
same way inline links already are: replacing `[text][label]` with `text` in one
step would map every text character to the whole match, and `TrackedText` skips
already-replaced regions, so the identifier and English phases would never see
the text. `strip_markdown_markers` owns that pattern for reference links,
images, strikethrough, math and autolinks.

### Decision: only math delimiters are removed, prices keep their sign

`$` is a currency symbol with a table reading and a numeric phase that speaks
`$5` as «пять долларов». A `$…$` span is therefore treated as math only when it
carries a marker no price would (`^`, `=`, `_`, a brace); otherwise the span is
left for the currency path.

### Decision: a hash before a digit names a number

`#360` is an issue or pull-request reference in every document RuVox is used
on, and «номер триста шестьдесят» is what a listener maps back to the source.
Any other hash keeps the shared table's «решётка», which also covers a color
literal and a bare heading marker that lost its text.

### Decision: a leftover structural character is a word boundary

`[`, `]`, `{`, `}`, `$`, `_` and the other characters no engine alphabet
carries are dropped with the same glue rule the `_` already used: a space when
the character sat between two non-whitespace neighbours, no space when a
boundary already exists. This is the last line of defence — a construct the
passes miss still cannot reach the engine as an unreadable character.

## Consequences

- The setext underline is gone, so a heading reads once instead of «Заголовок
  строго равно строго равно строго равно».
- A `~~~` block now takes the code path, so its body is narrated instead of
  leaking braces into the prose.
- An escaped star reads as a star and is then handled by the emphasis and
  leftover rules, so `\*` is not spoken as a word.
- The HTML tag reading is unchanged and documented as a non-goal.
