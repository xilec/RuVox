# Markdown markers survive collapsed whitespace

## Why

A GigaEdge history entry with a nested numbered list was read at roughly twice
the surrounding pace on the block:

```markdown
   1.  **Трансляция адресов:** ... (RAM).
   2.  **Защита:** ...
```

The whitespace phase collapses a run of two or more spaces into one committed
`TrackedText` replacement. The numbered-list pass consumes the trailing `\s+`,
so its match overlaps that replacement on `1.  ` and `TrackedText::sub` skips
the whole marker. The numeric phase then reads the unmatched `1.` as the
standalone ordinal «один.», adding false sentence boundaries; the engine cuts
the paragraph after «один.» and the detached item becomes a GigaEdge chunk
whose duration predictor compresses the speech. Nested list markers were also
never recognized because the list regex, unlike the bullet pass, had no
optional leading indentation.

The same whitespace-overlap class disables other Markdown structural markers
whose padding had multiple spaces: headings, blockquotes, bullets, task-list
checkboxes, footnote definitions and references, and template markers.

## What Changes

- Numbered-list markers accept optional leading horizontal indentation, so
  nested `1.  ` items are structure like unindented items and bullets.
- Markdown structure passes that remove or replace a marker use an absorbing
  span replacement: a marker match containing collapsed whitespace supersedes
  the interior whitespace entry instead of being skipped.
- A marker match that overlaps a committed replacement whose current text is
  not whitespace (an escaped literal such as `\#` or `1\.`) is skipped, so
  escaped line-start markers stay literal.

- Regression tests cover indented and doubled-space numbered lists and the
  other affected structural markers, and a GigaEdge golden fixture pins the
  normalized nested list from the report.

## Capabilities

### Modified Capabilities

- `text-pipeline`: numbered-list markers recognize indentation, and structural
  marker matches survive whitespace collapsed by an earlier phase.

## Non-goals

- Changing the fixed phase order or `TrackedText::sub` semantics for every
  phase.
- Changing whole-line constructs whose match can cover only part of a collapsed
  newline run (setext underlines and reference-definition lines); they keep the
  existing `sub` path.
- Engine tempo correction, GigaEdge model changes, or UI changes.

## Impact

- `tts-normalize/src/pipeline/mod.rs` — list-marker regex and structural
  marker passes.
- `tts-normalize/src/pipeline/tests.rs` — regression tests.
- `src-tauri/tests/fixtures/pipeline/gigaedge/nested_numbered_list.*` — golden
  fixture.
- `CHANGELOG.md` — one `[Unreleased]` line.
