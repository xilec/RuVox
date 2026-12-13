# A fenced code block ends at its own fence line

## Why

An ASCII drawing on a pasted math page still could not be previewed on
GigaEdge: the report named `|` at line 29, inside a ``` block whose first lines
are

```text
 . - ~~~ - .
 |  o  o  o    |
```

The closing fence was found with a regex that accepted `~~~` as the end of a
``` block, so it stopped at the `~~~` separator in the drawing. Everything
below that line — the rest of the drawing, `|` included — was left as prose and
reached the engine, whose alphabet has no bar.

## What Changes

- **Fenced blocks are found by a line scanner, not a regex.** A block opens on
  a line that starts with three or more backticks or tildes and closes on a
  line of at least as many of the *same* character, with nothing but whitespace
  after the run. The other fence character and a shorter run inside the block
  are content.
- **The closing fence line ends the block; its newline stays in the text**, so
  the words after a block do not glue to its reading.
- **A fence must start a line** (after up to three spaces, e.g. a list item).
  A fence glued to a word (`код:```python`) is not a block, which is what
  CommonMark renderers do as well; the one fixture that relied on the glued
  form now uses a real block.
- **An unclosed fence runs to the end of the text.**

## Impact

- Affected specs: `text-pipeline` (fenced code blocks).
- Affected code: `tts-normalize/src/pipeline/normalizers/code_blocks.rs`.
- Affected fixtures: `silero/user_dict_code_block` input becomes a real fenced
  block; its expectation is unchanged in words.
