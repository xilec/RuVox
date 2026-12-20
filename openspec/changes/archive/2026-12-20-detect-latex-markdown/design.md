## Context

`detectFormat()` decides whether pasted text is ingested as `plain`, `markdown`
or `html`. Its Markdown rules recognize ATX headings, fenced code blocks, three
or more list lines, and two or more inline links. A report pasted from a chat
can contain a LaTeX formula (`\(...\)`) while otherwise having only ordinary
paragraphs and a short list; with no other signal it is classified as plain
and the viewer never offers Markdown, even though `renderMarkdown()` now typesets
LaTeX math.

The renderer's math rule lives in `src/lib/markdown.ts` and uses guarded,
single-line scanning. The detector should not grow a second, drifting copy of
those delimiter rules.

## Goals / Non-Goals

**Goals:**

- Classify text carrying any LaTeX math span that the Markdown renderer
  recognizes as `markdown`.
- Keep the existing Markdown signals and the HTML precedence unchanged.
- Share the math-span recognition rules between the renderer and the detector.

**Non-Goals:**

- Treating bare URLs, paragraph layout or em-dash speaker labels as Markdown
  signals.
- Migrating entries whose immutable `format` is already stored as `plain` or
  `html`.
- Changing the math rendering rules, HTML detection or the TTS pipeline.

## Decisions

### D1. Treat a recognized LaTeX math span as a Markdown signal

The detector adds one signal: if the text contains a math span that
`renderMarkdown()` would parse, the text is `markdown`. This covers inline
`\(...\)`, guarded marker-bearing `$...$`, and display `\[...\]` / `$$...$$`
on one line. The existing signals stay; the HTML prefix/boundary checks still
run first, so an HTML document containing a formula remains `html`.

Rejected alternative: a permissive `$` or URL regex. A bare URL is common in
plain articles (a URL-based signal would relabel 14 of 32 stored plain entries
in the observed history), and paragraph layout or em-dash labels are ordinary
prose. A URL heuristic was rejected for this change.

### D2. Extract the inline math rule into `src/lib/latexMath.ts`

Move the inline math rule and parser setup out of `markdown.ts` into the shared
module. It exports `createMathMarkdown(options)` — applies the shared
`html`/`breaks`/`linkify` defaults and registers the rule before escapes — and
`hasLatexMath(text)` (used by `detectFormat`). The viewer calls the factory
with its highlight callback; the detector uses a probe without renderer rules.
The set of guards remains in one place: non-empty content, one line, an
unescaped opening/closing dollar with non-space boundaries, no trailing digit,
and the pipeline marker set for `$...$`.

Rejected alternatives:

- **Duplicate the regexes in `detectFormat.ts`.** Cheap now, but the renderer
  and detector would drift the next time a delimiter or guard changes.
- **Scan raw text for delimiters.** Reimplementing escape and code-span
  handling would classify `\(x\)` inside inline code as a signal even though
  the renderer keeps it literal.
- **Reuse the viewer's fully configured MarkdownIt instance in the detector.**
  Exact, but it pulls KaTeX and highlight.js into a pure content classifier;
  the small probe keeps the same inline options and rule without the renderer.

`hasLatexMath()` tokenizes with the shared rule, so math-looking text inside
code spans, fenced blocks and escaped delimiters does not signal Markdown. A
quick delimiter pre-check keeps the common no-math case free of parser work.

### D3. Do not migrate existing entries

The stored `format` is immutable (text-display spec, "Display mode switching"):
entries already saved as `plain` keep that value and the viewer does not
re-detect them. The new signal applies to new ingestion and to entries without
a stored format. Re-adding a formula-bearing report is the workaround.
A history migration was rejected because it would rewrite recorded source
formats and is a separate behavior change with its own rollout risk.

## Risks / Trade-offs

- **Plain technical prose with paired `\(`/`\)` or `$...$` markers** is now
  classified as Markdown. It is rare in prose and the previous reader behavior
  remains available through the explicit format selector; unit tests pin the
  marker and line guards so permissive dollar text stays plain.
- **Existing formula entries stay plain** until re-added; documented in the
  proposal and CHANGELOG rather than hidden by a silent migration.
- **Rule extraction could change rendering.** The existing Markdown math tests
  cover all four delimiter forms, anchors, fallback and guards; they run against
  the shared rule.
- **Probe and viewer parser setup could drift.** The shared
  `createMathMarkdown()` factory owns the inline-affecting options and rule
  registration; detection tests assert math in code spans, markerless dollars
  and escaped delimiters stay plain.
