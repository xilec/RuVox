## Why

A pasted report can contain a LaTeX formula (`\(...\)`) and otherwise look like
plain prose: a few paragraphs, a short list, no headings or fenced code. The
detector currently requires an ATX heading, a fenced code block, three or more
list lines, or two or more inline links, so such a report is recorded as
`plain`. The viewer already renders LaTeX math in Markdown mode, which makes a
recognized math span a strong Markdown signal now.

## What Changes

- Add recognized LaTeX math spans to the Markdown signals in `detectFormat`:
  inline `\(...\)` or a guarded, marker-bearing `$...$`, and display `\[...\]`
  or `$$...$$`, with the span on one line.
- Reuse the viewer's math-span matching rules instead of duplicating delimiter
  guards; move the matcher into a shared pure module.
- Keep the existing signals and HTML precedence. Bare URLs, paragraph layout
  and em-dash speaker labels are not Markdown signals and remain out of scope.
- Existing entries with a stored `format: "plain"` are not migrated; the
  change affects new ingestion and entries without a stored format.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the source-format auto-detection requirement adds a
  recognized LaTeX math span to the list of strong Markdown structural
  signals.

## Impact

- `src/lib/detectFormat.ts` and its unit tests.
- A new pure math-span matcher shared with `src/lib/markdown.ts`.
- `docs/user-guide.md` and `CHANGELOG.md`.
- No backend, storage, selector, or TTS normalization changes.

## Non-goals

- Detecting plain text that carries no Markdown syntax (bare URLs, paragraph
  layout, em-dash speaker labels).
- Reclassifying or migrating entries whose immutable `format` is already stored
  as `plain` or `html`.
- Changing HTML detection or adding Markdown signals beyond LaTeX math.
- Changing the TTS pipeline or the Markdown rendering rules.
