## Context

The Markdown phase in `tts-normalize` strips headings, blockquote markers,
links and numbered-list markers. Tables are not handled: the pipes stay in the
text, the numeric phase reads the cells, but no sentence end separates them.
GigaEdge's duration model sees one long punctuation-free paragraph and predicts
short durations for it — measured 8.2 vowels/s against 4–7 in the prose of the
same answer. The fix is a structural rewrite in the normalizer, not an engine
change: the engine already reads a table correctly when the text reaches it as
short sentences.

Two constraints shape the implementation. First, every phase after Markdown
works on `TrackedText`, and characters inside a replaced range are skipped by
later phases; rebuilding a row from a string would keep its numbers as digits
and its Latin words as Latin. Second, the language of a numeric span is decided
from the original document's sentence map plus the current neighbours, and a
Latin label followed by a number with only `;`/`,` between them reads the number
in English (`TeraTTSv2; 82` → `эйти-ту`); a full stop stops that.

## Goals / Non-Goals

**Goals:**

- A table row reads as its label followed by its values, with a sentence end
  after the label and between rows.
- Cell text still goes through the numeric, English and dictionary phases
  exactly as the same text in prose does.
- The delimiter row is not spoken.
- A prose line with a pipe but no delimiter row is left alone.

**Non-Goals:**

- HTML tables and table syntax beyond the GFM pipe form (multi-line cells,
  escaped pipes).
- Changing the English-context rule; the label stop sidesteps it.
- Changing the engine or the chunker.

## Decisions

### Recognize a table by its delimiter row

A line is a row only when the next line is a delimiter row
(`|---|:---:|`), and body rows are the following lines with at least two
cells. This keeps a prose line like `a | b` untouched and costs one pass over
the lines. Rejected: transforming every line with two pipes — it would rewrite
inline comparisons and ASCII arrows in prose.

### Row shape: `Label. value; value.`

The first cell becomes its own sentence, the rest one `;`-separated group, and
the row ends with a stop. Measured on the reported table (GigaEdge, voice_2):
3.84 vowels/s, 21.9 s for the table, against 8.18 and 10.3 s before.

Rejected alternatives, all prototyped and auditioned on the same bundle:

- **A — a full stop after every cell** (`GigaEdge. 83. 73.`): 3.42 vowels/s,
  the slowest and the most uniform, but every cell becomes a sentence and the
  table takes 24.6 s; the stop-start rhythm is tiring on a six-row table.
- **B — semicolons only, a stop between rows** (`GigaEdge; 83; 73.`):
  4.13 vowels/s, compact, but a Latin label with no sentence end makes the
  numeric layer read the following numbers in English (`TeraTTSv2; 82` →
  `эйти-ту`). Fixing that would mean changing the language rule, a separate
  change.
- **C — semicolons plus a blank line between rows**: 3.41 vowels/s, same
  English leak, and extra pauses.

The chosen shape keeps the label and its values in one breath group while the
stop after the label both marks the sentence and keeps the numbers Russian.

### Rewrite only the structural characters

The phase replaces the delimiter row (whole line), the leading pipe and
indentation, the gap between two cells (pipe plus surrounding spaces) and the
trailing pipe/whitespace. Cell characters keep their original mapping, so the
numeric phase expands `83` to `восемьдесят три` and the English phase reads
`Piper` as `пайпер`. The tracker then merges each inserted punctuation mark
into the pipe's original range; word spans in the output stay correct.

A trailing colon/comma/semicolon on the label is dropped (it would produce
`Метрика:.`), the only edit inside a cell.

Rejected: building the row string and replacing the whole row — simple, but
the numbers and Latin words would stay native because their characters belong
to a replaced range.

### Place the phase after the other Markdown constructs

The Markdown step runs before the numeric phase, so row boundaries exist when
the numeric layer builds its contexts. The call sits at the end of the step,
after the numbered-list pass and outside its `expand_digits` gate: an engine
that reads digits natively still gets table rows, not one run of pipes, and a
row whose label starts with "1. " is not converted into a list marker after the
row has lost its leading pipe. Code blocks are already replaced before the
Markdown step, so a table inside a code block is not touched.

### Regression check on the engine, not only on the text

Text assertions alone prove the row shape, not that the engine stops racing.
`gigaedge/tests/tempo.rs` runs the real pipeline (GigaEdge profile) and the
engine on the two reported texts, measures vowels per second over word timings
and asserts: the table span ≤ 6.0, and no four-second voiced window in the
status message > 8.0. Before the change the numbers were 8.18 and 10.47; after,
3.84 and 6.95. The test is bundle-gated like the other engine suites and adds
`tts-normalize` as a test-only dependency.

## Risks / Trade-offs

- **Unusual table syntax** (no outer pipes, empty cells, alignment colons) →
  the parser trims cells, drops empty ones and accepts both outer-pipe forms;
  unit tests cover each.
- **A row with one cell** is not a table row → left unchanged; a one-column
  GFM table is not spoken as a table, which is acceptable.
- **Longer audio for tables** (169 s → 181 s on the fixed text) → that is the
  point: the model no longer rushes; no other text changes shape.
- **Bundle-dependent tempo test** → thresholds sit 45–55 % above the measured
  values and the suite skips when `GIGAEDGE_BUNDLE` is unset, so CI is
  unaffected.
- **Double spaces after symbol expansion** (`сигнал  стрелка`) → cosmetic,
  pre-existing, and the engine collapses whitespace.

## Migration Plan

No migration: the phase is unconditional and idempotent (its output has no
delimiter rows, so a second pass finds nothing). Rollback is a revert of the
pipeline call; the engine test would fail on the reverted text by design.

## Open Questions

None.
