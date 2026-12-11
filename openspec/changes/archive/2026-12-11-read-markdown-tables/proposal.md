## Why

A Markdown table reaches the engine as one punctuation-free run: the numeric
layer reads each cell, but no sentence ends between them, so the acoustic
model races through the whole table. On a real table-heavy answer the table
reads at 8.2 vowels/s against 4–7 in the surrounding prose — the listener hears
the same "galloping" as the old chunking mode. The pipes disappear, so the row
structure that a human sees is also lost.

## What Changes

- Recognize a Markdown table block by its delimiter row (`|---|:---:|`) and
  drop that row: it is formatting, not speech.
- Rewrite each remaining row as one sentence per row: the first cell is the
  row label and ends with a full stop, the other cells follow as a
  semicolon-separated group and the row ends with a full stop
  (`GigaEdge. 83; 73; 19.`).
- Rewrite only the structural characters (pipes, the spaces around them and
  the delimiter row), never the cell text: a character the tracked pipeline
  replaces is skipped by later phases, so rebuilding a row from a string would
  freeze its numbers and Latin words before the numeric and English phases see
  them.
- Make the table tempo a regression check: unit tests for the row shape and a
  bundle-gated test that runs the real pipeline plus the engine over the two
  reported texts and asserts the table stays below 6 vowels/s and no
  four-second window in the short status message exceeds 8.
- Record the behavior in the `text-pipeline` spec and in `CHANGELOG.md`.

## Capabilities

### New Capabilities

<!-- None. This extends the Markdown phase of the existing pipeline. -->

### Modified Capabilities

- `text-pipeline`: the Markdown constructs requirement gains table row
  normalization and the rule that only structural characters are rewritten.

## Impact

- `tts-normalize/src/pipeline/mod.rs`: a table phase at the end of the
  Markdown structure step, after the list pass, so a profile that leaves digits
  native still gets the row boundaries and a numeric label is not mistaken for
  a list marker.
- `tts-normalize/src/pipeline/tests.rs`: row shape, separator row, prose with
  a pipe, cell punctuation and empty cells.
- `gigaedge/tests/tempo.rs` plus two fixtures and a test-only `tts-normalize`
  dev-dependency: the engine-side regression for both reported texts.
- No IPC, UI, bundle format or ONNX change. Tables get longer audio (the fixed
  sample went from 169 s to 181 s) because the model no longer rushes; no
  other text changes shape.

## Non-goals

- HTML tables, column alignment, multi-line cells or a table reader outside
  Markdown.
- Turning a prose line that contains `|` into a table: a block is recognized
  only by a delimiter row that follows a row with at least two cells.
- Changing the English-context rule itself; the label sentence end sidesteps
  it for tables.
- Re-chunking, changing the acoustic model or adding a user-facing speed
  control.
