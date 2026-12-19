## Why

A GigaEdge normalization report (`bug-reports/2026-12-19T17-30-34.txt`) stops at
the caret in an inline LaTeX formula: `\(n = z^2 \cdot p(1-p) / E^2\)`. The
pipeline does not recognize `\(...\)` as math delimiters; the Markdown escape
pass consumes `\(` and `\)` as escaped parentheses, `\cdot` and `\approx` fall
through to the English-word phase and read as «кдот» and «аппрокс», and the
caret survives to the engine, where GigaEdge treats it as a reserved pause mark
and blocks the preview with "Символ вне алфавита движка".

## What Changes

- **LaTeX math delimiters are recognized before the Markdown escape pass.**
  A matched `\(...\)` inline span and `\[...\]` display span are math
  delimiters: both ends are removed, the formula stays editable by the later
  phases, and an unmatched `\(` remains an ordinary escaped parenthesis.
- **Common LaTeX math commands inside a math span speak their symbol reading.**
  A bounded command table maps `\cdot` to «умножить», `\approx` to
  «приблизительно равно» and the other common operators/relations/arrows
  through the existing symbol tables, so command names never become English
  words.
- **A caret in prose reads as «в степени».** The leftover-symbol phase speaks
  `^` instead of passing it to the engine, and the alphabet-gated engine
  invariant excludes it. Inline code keeps the shared table's «каретка».
- Regression coverage: a GigaEdge golden fixture for the reported formula, unit
  tests for LaTeX delimiters/commands, the caret reading and unmatched escapes,
  and a clean full-source audit for GigaEdge.

## Capabilities

### New Capabilities

### Modified Capabilities

- `text-pipeline`: LaTeX math delimiters and command readings, and the prose
  caret reading with its engine-alphabet invariant.

## Non-goals

- A general LaTeX parser or typesetting engine: `\frac`, `\sqrt` arguments,
  environments, macros and Greek command names keep the existing fallback; only
  the listed symbol commands are mapped.
- Changing the reading of the literal middle dot `·` as prose punctuation or
  changing how inline code splits hyphenated spans.
- Changing engine alphabets, profiles or the preview's unreadable-character
  gate.
