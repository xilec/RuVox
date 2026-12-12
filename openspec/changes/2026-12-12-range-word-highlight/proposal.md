## Why

Word highlighting is the fallback a listener uses when the audio is unclear, so a
mark that is missing or stale costs more than it looks. Today the viewer paints by
adding the `word-highlight` class to a per-word span and remembers the painted word
as an index into the timestamp array. Playback resume re-emits `playback_started`,
the handler reloads the timestamps and resets that index without removing the class,
and the next position event only adds a second mark; separately, inline code, code
blocks, markdown text containing HTML entities or escapes, and timestamps that cover
two rendered words never paint at all.

The paint is also the hot path of playback: every word change collects and parses
every `data-orig-*` span twice. Measured in a real WebKitGTK 2.54.1 harness
(1280x1000 viewport, Russian words): 0.19 ms at 2 000 words, 2.09 ms at 20 000 and
14.87 ms at 100 000 — a dropped frame per word change on a long article — while the
class write that follows forces a synchronous style/layout flush that also grows
with the document (0.014 / 0.038 / 0.159 ms). The same document painted through the
CSS Custom Highlight API costs 0.0019 / 0.0020 / 0.0043 ms and does not scale with
the word count; paint correctness on paragraphs, table cells inside the horizontal
scroll box, hljs-highlighted code and words split across inline nodes was verified by
snapshot diff in that engine.

## What Changes

- Paint the active word with the CSS Custom Highlight API: one `Range` registered as
  `ruvox-current-word` in `CSS.highlights`, styled by a scoped
  `::highlight(ruvox-current-word)` rule. Nothing in the rendered content is written
  while painting or clearing, a range whose nodes were replaced paints nothing, and
  every exit path is the same idempotent delete.
- Keep exact codepoint offsets. `data-orig-*` stays the mapping contract but moves
  from per-word spans to anchors over the runs the renderers already locate (a plain
  line, a markdown text token, an HTML text node). A decoded source skeleton lets the
  markdown renderer locate tokens containing entities or escapes, inline code and
  fenced code blocks get anchors from the raw source (found by their own delimiters),
  and raw inline HTML is located as text — so the narrated words in them are painted
  instead of silently skipped. Mermaid diagram bodies and indented code blocks stay
  anchor-free: the rendered text has no exact source slice to paint.
- Build the word index once per content generation; a word change becomes a binary
  search over sorted segments plus a `Range`, so the position path never runs
  `querySelectorAll` and its cost does not grow with the document.
- Keep a fallback: without `CSS.highlights` the renderers emit per-word anchors and
  the class paint runs, with the stale-mark bookkeeping fixed on that path too
  (painted element by reference, clear before every rebuild).
- Specs, tests and the user guide follow: the highlight requirements change from
  span/class wording to range/registry wording, and the resume, entity, code and
  multi-word cases become regression tests.
