## Why

A pasted Markdown release translation on GigaEdge reports an unreadable
backtick `` ` `` (U+0060) at source line 20, column 32:

```markdown
*   **`Sheet::title` принимает `'static`**: ... `impl IntoElement + 'static` ...
```

GigaEdge has no single quote in its voice alphabet, so the quote phase folds
`'` to `"` before the inline-code phase runs. The replacement is committed
inside `` `'static` ``; `TrackedText::sub` skips any match overlapping a
committed replacement, so the whole span is skipped and its backticks reach the
engine. The same happens for any earlier replacement inside an inline-code span
(a folded quote, a compatibility glyph, a collapsed space).

## What Changes

- `TrackedText` gains an operation that replaces byte ranges even when they
  contain replacements committed by earlier phases; the new span replacement
  absorbs the interior entries and maps to the span's whole original range.
- The inline-code phase reads every backtick span through that operation, so a
  span containing a folded apostrophe is still normalized as code and its
  backticks are removed.

## Non-goals

- No change to the fixed phase order or to GigaEdge's quote-folding policy.
- No engine, UI or alphabet changes.

## Capabilities

- `text-pipeline` (added): a requirement that an inline-code span supersedes
  earlier replacements inside it and never leaves backticks in the engine
  input.

## Impact

- `tts-normalize`: `TrackedText`, the inline-code phase, unit tests.
- Golden fixture `gigaedge/inline_code_folded_apostrophe` and the GigaEdge
  entry in the golden profile harness (`src-tauri/tests/common`).
- `CHANGELOG.md`.
