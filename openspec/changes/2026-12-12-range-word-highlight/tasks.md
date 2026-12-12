## 1. Index and paint module

- [ ] 1.1 Turn `src/lib/wordHighlight.ts` into an index builder: walk the
  `data-orig-*` anchors of the viewer container, derive one segment per word
  (`codepoint start`, `codepoint end`, text node, offsets) and keep the sorted
  array plus an exact-start map.
- [ ] 1.2 Resolve a timestamp range to a `Range` (first overlapping segment start
  to last overlapping segment end), so a timestamp covering several rendered words
  paints all of them.
- [ ] 1.3 Add the paint layer: one registry name (`ruvox-current-word`), idempotent
  `clear()`, feature detection for `CSS.highlights` + `Highlight`.
- [ ] 1.4 Keep the class fallback in the same module: painted element by reference,
  clear before every rebuild; no `querySelectorAll` on the position path.

## 2. Renderers

- [ ] 2.1 `src/lib/plainTextHtml.ts`: one run anchor per line (per-word anchors when
  the API is unavailable).
- [ ] 2.2 `src/lib/markdown.ts`: decoded source skeleton (entities decoded, escapes
  removed) with a skeleton-to-source codepoint table; run anchors for text tokens,
  anchors for inline code, fenced code blocks and raw inline HTML.
- [ ] 2.3 `src/lib/htmlText.ts`: keep per-word anchors (whitespace collapse makes run
  arithmetic unsafe) but route them through the shared anchor helper.
- [ ] 2.4 `src/lib/wordSpans.ts`: split into the run-anchor and per-word-anchor
  helpers, keeping the codepoint contract and the escape rules.

## 3. Viewer wiring

- [ ] 3.1 `src/components/TextViewer.tsx`: rebuild the index after every content
  generation and clear the registry first.
- [ ] 3.2 Clear on stop, finish, entry switch, display-mode switch, unmount and
  `playback_started` (resume) — the regression this change exists for.
- [ ] 3.3 Paint by range on word changes; scroll via the range rect and the
  containing element; keep the "outside the viewport only" rule.
- [ ] 3.4 `src/components/TextViewer.module.css`: scoped
  `::highlight(ruvox-current-word)` rule with `--ruvox-highlight-bg`; keep the
  `.word-highlight` rule for the fallback path.

## 4. Tests

- [ ] 4.1 jsdom shim for `CSS.highlights`/`Highlight` in `src/test/setup.ts`; the
  registry path is what the unit tests exercise, the fallback is tested by deleting
  the shim.
- [ ] 4.2 Resume regression: start → position (word 0) → `playback_started` →
  position (word 1) leaves exactly one painted word.
- [ ] 4.3 Markdown gaps: entity text, inline code, fenced code block.
- [ ] 4.4 Multi-word timestamp paints every covered word.
- [ ] 4.5 Lifecycle: stop/finish/entry switch/mode switch/unmount leave no registry
  entry; a MutationObserver over the viewer sees no content mutations while
  painting.
- [ ] 4.6 Update the existing `wordHighlight`/`wordSpans`/`markdown`/
  `plainTextHtml`/`htmlText`/`TextViewer` tests to the new anchors.

## 5. Docs and specs

- [ ] 5.1 Delta specs: `word-highlight`, `text-display`, `html-ingestion`, `ui`.
- [ ] 5.2 `CHANGELOG.md` `[Unreleased]` note.
- [ ] 5.3 `docs/user-guide.md` if the visible behavior changes (highlight look).

## 6. Verification

- [ ] 6.1 `nix develop -c pnpm typecheck`
- [ ] 6.2 `nix develop -c pnpm test:unit`
- [ ] 6.3 `nix develop -c just lint`
- [ ] 6.4 Re-run the WebKitGTK harness against the new path and record
  before/after numbers for 2k/20k/100k words.
- [ ] 6.5 Manual pass in the dev app: pause/resume on a markdown article with code
  and a table, seek both directions, entry switch, finish.
- [ ] 6.6 Archive the change after the manual pass.
