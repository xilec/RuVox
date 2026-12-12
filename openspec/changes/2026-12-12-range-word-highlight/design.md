# Design: range-based word highlight

## Context

The viewer renders an entry as an HTML string (`dangerouslySetInnerHTML`) and replaces
it wholesale when the entry, the display mode or the source format changes. Playback
positions arrive every 100 ms and the active word changes 2-4 times per second. The
Rust pipeline already produces exact word timestamps with `original_pos` codepoint
ranges into `original_text`, and the renderers already know where each rendered text
run came from, so nothing on the timestamp side changes.

Today the paint is a `word-highlight` class on a per-word span, and the painted word is
remembered as an index into the timestamp array. `playback_started` (emitted on start
*and* on resume) reloads the timestamps and resets that index without removing the
class, so the next word change leaves two marks. Every word change also runs
`querySelectorAll('[data-orig-start]')` twice (removal and addition) and parses every
span, and the class write forces a style/layout flush: measured in WebKitGTK 2.54.1,
0.19 / 2.09 / 14.87 ms per word change at 2 000 / 20 000 / 100 000 words for the scan
and 0.014 / 0.038 / 0.159 ms for the class write.

## Decisions

### 1. Anchors carry offsets, not words

`data-orig-start` / `data-orig-end` stay the mapping contract, but they move to the
smallest run whose text the renderer can map exactly:

- plain mode: one run anchor per line (the line text is the source text);
- markdown: one run anchor per inline text token whose rendered codepoint length equals
  its source slice, plus anchors for inline code, fenced code blocks and raw inline
  HTML;
- html mode: one anchor per word, because the extractor collapses whitespace and a
  rendered node's text therefore does not carry source lengths;
- fallback (no `CSS.highlights`): one anchor per word everywhere, so the class paint
  has an element to target.

The index distinguishes the two kinds by comparing `origEnd - origStart` with the
anchor's codepoint length: equal means "split into words by accumulating codepoint
offsets", otherwise the anchor is one word with that range.

### 2. Markdown mapping through a decoded source skeleton

`markdown-it` hands the renderer decoded text (`&amp;` -> `&`) and unescaped
backslashes, so `source.indexOf(content)` fails for those tokens and the current code
silently drops the token's spans — the "words that never paint" half of the issue. The
renderer builds, once per render, a `skeleton` string (entities decoded, backslash
escapes removed) with a table `skeletonCodepoint -> sourceCodepoint`; tokens are
located in the skeleton and their offsets translated back. A token whose decoded length
differs from its source slice is emitted as per-word anchors, so entity expansion
cannot shift the words that follow it inside the same run.

Inline text is located through the decoded skeleton; inline code and fenced code blocks
through the raw source, because code keeps its text verbatim (backslashes and entities
are not decoded). An inline span is found by its own backtick run, and a fence body from
the block's line range, so an identical string in a link destination, a reference
definition or an indented block cannot capture the anchor. `hljs` spans nest inside a
code anchor without affecting the text-node walk. A mermaid fence is replaced by the
rendered diagram and indented code blocks strip their indent, so both stay anchor-free
rather than pointing at a slice that does not match the rendered text. A multi-line
fence nested in a blockquote or list keeps its blockquote marker or indentation on every
source line, so its rendered body is not a contiguous slice and it stays anchor-free; a
single-line nested body is still located.
### 3. One index per content generation

`buildWordIndex(container)` walks the anchors in document order and produces sorted
segments `{ cpStart, cpEnd, node, offsetStart, offsetEnd, anchor }`. Lookup for a
timestamp range `[s, e)` binary-searches the first segment with `cpEnd > s` and the
last with `cpStart < e`; the painted `Range` runs from the first segment's start to the
last segment's end, so a timestamp covering `1 000` or `т. д.` paints both rendered
words. No overlapping segment means "paint nothing".

A separate effect keyed on the rendered HTML string rebuilds the index after every
content generation, with the registry cleared first (a re-render with identical markup
does not rebuild it). A word change is then one binary search plus two boundary moves
on the live range; the registry is written once per clear→paint cycle — constant time
independent of the document size.

### 4. Paint through the registry, clear by construction

One name (`ruvox-current-word`) bound to one long-lived `Range` inside one registered
`Highlight`. `paint(range)` moves that range's boundaries to the word; `clear()`
collapses it and then deletes the registry entry.

The obvious `set(NAME, new Highlight(range))` per word turned out to be the wrong
shape: the manual pass showed the previous word staying painted. WebKitGTK does not
repaint either the replaced or the new range when `set()` updates an already
registered name ([webkit #321567](https://bugs.webkit.org/show_bug.cgi?id=321567),
fixed upstream in `319154@main`, not in the pinned 2.54.1). Moving a live range is
the path WebKit invalidates both the old and the new rect on
([webkit #262168](https://bugs.webkit.org/show_bug.cgi?id=262168)), so the painter
keeps the range for as long as the highlight is registered. `clear()` collapses it
first for the same reason: `delete()` alone leaves the painted pixels behind
([webkit #305649](https://bugs.webkit.org/show_bug.cgi?id=305649)), while the
collapsed empty range repaints its previous rect and paints nothing.

A range whose nodes were replaced by a re-render paints nothing, so a missed
teardown degrades to "no mark" instead of a stale one. The viewer still calls
`clear()` on stop, finish, entry switch, display-mode switch, unmount and
`playback_started` — the last one is the resume regression this change exists for.

### 5. Styling and scroll

`::highlight(ruvox-current-word)` accepts only `color`, `background-color`,
`text-decoration`, `text-shadow` and `-webkit-text-stroke/fill-color`, so the current
2 px radius and 80 ms transition are dropped; the background stays
`var(--ruvox-highlight-bg)`. The `.word-highlight` rule stays for the fallback path.
Scrolling keeps today's rule (outside the viewport only, `block: 'nearest'`, smooth)
with the range rect for the visibility test and the range's containing element for
`scrollIntoView`.

### 6. Fallback without the CSS Custom Highlight API

`hasHighlightApi()` checks `CSS.highlights` and `Highlight` on every call, so the
renderers and the painter cannot disagree: when the API is missing, the renderers emit
one anchor per word and the viewer paints by adding `word-highlight` to the active
word's anchor. The fallback keeps the painted element by reference (not an index into a
reloaded array) and clears before every reset, so it cannot reproduce the stale-mark
bug. Code blocks render without the highlighter's markup in this mode: splitting its
HTML into word spans is not possible, and the spoken word staying paintable matters more
than code colours on an engine that predates the API.

## Risks

- **WebKitGTK paint.** Verified by snapshot diff in WebKitGTK 2.54.1 for a paragraph, a
  table cell inside `overflow-x:auto` (scrolled), a word inside hljs spans in
  `<pre><code>` and a range across three text nodes; the registry update costs
  0.001-0.005 ms per word change and does not scale with the document (measurement
  table above). The Linux
  floor the README promises (Ubuntu 24.04+, webkit2gtk 2.44+) ships the API; older
  engines take the fallback.
- **Styling loss.** Losing the radius and the fade is visible. Accepted for the
  correctness and cost gains; the overlay alternative preserves the look but needs
  hand-written scroll/resize synchronization.
- **Mapping drift.** A run anchor whose source slice and rendered codepoints differ
  would shift every following word inside it. The length rule, the per-word escape
  hatch and the raw-source location of code make that unreachable silently; tests cover
  entity, escape and code cases.
- **Index rebuild cost.** 24 ms at 20 000 words and 79 ms at 100 000 words, once per
  content generation, against 14/52 ms to build the document itself — the per-word span
  layout this replaces took 126/581 ms to build.

## Alternatives considered

- **Keep per-word spans, paint with a class, remember the element.** Smallest diff and
  keeps the visual, but the paint state still lives outside the DOM: the next missed
  reset reintroduces the reported bug, and the class write costs a layout flush that
  grows with the document.
- **Keep the spans and paint a range over the span's text node.** Removes the state bug
  while keeping the visual, but keeps hundreds of thousands of nodes on a long article
  and gives up covering code spans and words split across inline markup.
- **Port the issue's spoken-to-rendered token alignment.** The plugin case needs it
  because the host owns the rendering; here the renderers already know the source
  offsets, and a heuristic would paint wrong words.
- **Overlay rectangle painted behind the text.** Keeps the radius and the fade and needs
  no API, but scroll, zoom and multi-line ranges have to be synchronized by hand.

## Testing

- jsdom shim for `CSS.highlights` and `Highlight`: the registry path is what the unit
  tests exercise, the fallback is tested by removing the shim.
- Regression sequences: resume (the reported bug), stop/finish/entry/mode switch,
  entity text, inline code, code block, multi-word timestamp, seek past the last word.
- A `MutationObserver` over the viewer content during a playback sequence asserts that
  painting adds no mutation.

## Measurements with the shipped code

`tmp/bench-real/` bundles the real `wordHighlight` and `plainTextHtml` modules with
Vite and runs them in the same WebKitGTK 2.54.1 harness (`Xvfb :117`): the page inserts
the `plainToWordHtml` output, builds the index once and measures one word switch
(binary search + moving the live range's boundaries; the registry entry is written
once per clear→paint cycle, not per word).

| words   | render | index build | word switch | range rect |
|---------|--------|-------------|-------------|------------|
| 2 000   | 4 ms   | 4 ms        | 0.001 ms    | 0.010 ms   |
| 20 000  | 14 ms  | 24 ms       | 0.002 ms    | 0.038 ms   |
| 100 000 | 52 ms  | 79 ms       | 0.005 ms    | 0.735 ms   |

The word switch is flat because it only moves one live range, against
0.19/2.09/14.87 ms for the old per-word scan. The index build is a one-time cost per
content generation and grows linearly; at 100 000 words it is dominated by walking the
text nodes, and the document itself now costs 52 ms to build instead of the 581 ms the
per-word span layout took. The range-rect read (the auto-scroll visibility check) is the
only layout-bound step left: 0.7 ms mean at 100 000 words with a 14.5 ms worst-case
relayout, under 0.04 ms at article sizes.

A second page (`tmp/bench-real/paint-real.html`) builds the DOM through the shipped
`plainToWordHtml`, indexes and paints through the shipped painter, and the snapshot diff
confirms the paint end-to-end in WebKitGTK 2.54.1 for a paragraph word, a table cell
inside a scrolled `overflow-x:auto` box, a word inside a code run and a word split across
inline elements (`пе<b>ре</b>ход`).
