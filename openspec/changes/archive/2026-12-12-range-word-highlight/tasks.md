# Tasks: range-based word highlight

## 1. Index and paint module

- [x] 1.1 Turn `src/lib/wordHighlight.ts` into an index builder: walk the
  `data-orig-*` anchors of the viewer container, derive one segment per word
  (codepoint start, codepoint end, text node, offsets) and keep the sorted array.
- [x] 1.2 Resolve a timestamp range to a `Range` (first overlapping segment start
  to last overlapping segment end), so a timestamp covering several rendered words
  paints all of them.
- [x] 1.3 Add the paint layer: one registry name (`ruvox-current-word`), idempotent
  `clear()`, feature detection for `CSS.highlights` + `Highlight`.
- [x] 1.4 Keep the class fallback in the same module: painted element by reference,
  clear before every rebuild; no `querySelectorAll` on the position path.

## 2. Renderers

- [x] 2.1 `src/lib/plainTextHtml.ts`: one run anchor per line (per-word anchors when
  the API is unavailable).
- [x] 2.2 `src/lib/markdown.ts`: decoded source skeleton (entities decoded, escapes
  removed) with a skeleton-to-source codepoint table; run anchors for text tokens,
  anchors for inline code and fenced code blocks. With `html: false` raw inline HTML
  arrives as text and is located like any other text token.
- [x] 2.3 `src/lib/htmlText.ts`: keep per-word anchors (whitespace collapse makes run
  arithmetic unsafe); its spans are created through the DOM, so no string helper is
  shared with the renderers.
- [x] 2.4 `src/lib/wordSpans.ts`: split into run-anchor and per-word-anchor helpers,
  keeping the codepoint contract and the escape rules.

## 3. Viewer wiring

- [x] 3.1 `src/components/TextViewer.tsx`: rebuild the index after every content
  generation and clear the registry first.
- [x] 3.2 Clear on stop, finish, entry switch, display-mode switch, unmount and
  `playback_started` (resume) — the regression this change exists for.
- [x] 3.3 Paint by range on word changes; scroll via the range rect and the
  containing element; keep the "outside the viewport only" rule.
- [x] 3.4 `src/components/TextViewer.module.css`: document-wide
  `::highlight(ruvox-current-word)` rule with `--ruvox-highlight-bg` (the registry is
  document-wide and only the viewer registers ranges; verified by snapshot diff in
  WebKitGTK); keep the `.word-highlight` rule for the fallback path.

## 4. Tests

- [x] 4.1 jsdom shim for `CSS.highlights`/`Highlight` in `src/test/setup.ts`; the
  registry path is what the unit tests exercise, the fallback is tested by deleting
  the shim.
- [x] 4.2 Resume regression: start → position (word 0) → `playback_started` →
  position (word 1) leaves exactly one painted word.
- [x] 4.3 Markdown gaps: entity text, inline code, fenced code block.
- [x] 4.4 Multi-word timestamp paints every covered word.
- [x] 4.5 Lifecycle: stop leaves no registry entry; a MutationObserver over the
  viewer sees no content mutations while painting.
- [x] 4.6 Update the existing `wordHighlight`/`wordSpans`/`markdown`/
  `plainTextHtml`/`htmlText`/`TextViewer` tests to the new anchors.

## 5. Docs and specs

- [x] 5.1 Delta specs: `word-highlight`, `text-display`, `html-ingestion`, `ui`.
- [x] 5.2 `CHANGELOG.md` `[Unreleased]` note.
- [x] 5.3 `docs/user-guide.md` does not describe the mark's look, and the text it
  does describe (highlight follows playback, stays on pause, moves on seek) is
  unchanged — no edit.

## 6. Verification

- [x] 6.1 `nix develop -c pnpm typecheck`
- [x] 6.2 `nix develop -c pnpm test:unit`
- [x] 6.3 `nix develop -c just lint` — `cargo deny` cannot run in this environment
  (read-only advisory DB lock, see project memory); fmt, clippy, eslint, knip,
  typecheck and ruff pass, and `pnpm build` compiles the new CSS rule.
- [x] 6.4 Re-run the WebKitGTK harness against the shipped modules
  (`tmp/bench-real/`): 2 000/20 000/100 000 words, index build 4/24/79 ms, word
  switch 0.001/0.002/0.005 ms, range rect 0.010/0.038/0.735 ms.
- [x] 6.5 Manual pass in the dev app: pause/resume on a markdown article with code
  and a table, seek both directions, entry switch, finish.
- [x] 6.6 Archive the change after the manual pass.
