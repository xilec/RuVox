## Context

`renderMarkdown()` in `src/lib/markdown.ts` uses `markdown-it` with custom
renderer rules that emit `data-orig-start` / `data-orig-end` anchors for word
highlighting. `TextViewer` renders the result with
`dangerouslySetInnerHTML`; `html` is disabled in markdown-it and the existing
path is already the rendering boundary. Formulas currently reach the browser
as raw LaTeX.

The previous `latex-inline-math` change made TTS read `\(...\)` and
`\[...\]` formulas, so the viewer now disagrees with the narration. DeepSeek's
web chat renders its formulas with KaTeX (`katex` CSS, inline `.katex` spans,
HTML plus hidden MathML), which is the visual reference for this change.

Constraints:

- `TextViewer` relies on source offsets in Unicode codepoints; formulas must
  not shift offsets for the surrounding text.
- Playback highlights a timestamp range through `buildWordIndex()`; rendered
  text nodes inside hidden MathML must not be indexed as narrated words.
- The WebKitGTK webview is a local Tauri webview; KaTeX renders visually with
  HTML/CSS and does not depend on native MathML support.
- The CSP already permits local styles and fonts (`default-src 'self'`,
  `style-src 'self' 'unsafe-inline'`); a new remote script/style source is not
  introduced.
- Every frontend dependency must be pinned in `pnpm-lock.yaml` and reflected
  in the Nix `fetchPnpmDeps` hash.

## Goals / Non-Goals

**Goals:**

- Render inline and display LaTeX math in Markdown mode with KaTeX.
- Support the delimiter forms already handled by the TTS pipeline:
- Support the delimiter forms already handled by the TTS pipeline:
  `\(...\)`, `\[...\]`, `$$...$$`, and guarded, marker-bearing `$...$`;
  each delimiter pair sits on one line.
- Preserve source positions and keep each rendered formula a single highlight
  atom with a literal fallback when rendering or locating fails.
- Keep source/HTML modes, storage, ingestion, and TTS unchanged.

**Non-Goals:**

- A general LaTeX parser, macro definitions, or MathJax-level coverage.
- Rendering math inside code blocks/inline code or HTML-mode content.
- Word-level highlighting inside a formula.
- Client-side lazy loading of KaTeX (see D5).

## Decisions

### D1. Use KaTeX, not MathJax or native MathML

KaTeX is synchronous and lightweight enough for a viewer that re-renders its
whole Markdown string in `useMemo`; it produces visually predictable HTML for
the same `.katex` styling DeepSeek uses. MathJax covers more LaTeX but adds a
large asynchronous renderer and a layout pass that complicates the source
anchor and word-index contract. Native MathML would offload rendering to
WebKit but its coverage and layout differ across WebKitGTK versions, and a
Rust MathML converter would duplicate the parser without matching the
reference appearance. A hand-written Unicode renderer was rejected because it
would not handle fractions, roots, matrices, or spacing.

KaTeX is used with `throwOnError: true` so the renderer can catch a rejected
formula and fall back to the literal TeX; `trust: false` keeps `\href`/`\url`
and similar trust-based commands unavailable; `strict: "ignore"` avoids
console noise for Unicode text that KaTeX renders but would otherwise warn
about. `output` stays at KaTeX's default HTML + MathML pair.

### D2. Parse all four delimiter forms as inline math tokens

`markdown-it`'s inline parser is extended with one rule registered before its
escape rule. It recognizes:

- `\(...\)` — inline math;
- `$...$` — inline math when the opening `$` is not followed by whitespace,
  the closing `$` is not preceded by whitespace, it is not followed by an
  ASCII digit, the span is non-empty, and its content carries at least one
  pipeline formula marker (`^`, `=`, `_`, `{` or `}`);
- `\[...\]` and `$$...$$` — display math, with `displayMode: true`.

The pair must open and close on the same line: a line break before the closer
leaves the delimiter literal. That matches the line-based math regexes in the
TTS pipeline. Parsing all forms in one inline rule keeps tokens in source
order, which is what the existing source-anchor cursor relies on. Block-level
parsing was not chosen because display math at a paragraph boundary would
need a second token path and a separate locator; the renderer instead emits a
block-level CSS wrapper for display tokens. The guarded `$` rule follows the
pandoc/CommonMark-math convention and requires the same formula marker as the
pipeline (`^`, `=`, `_`, `{` or `}`), so a markerless span such as
`$a \cdot b$` stays literal in both places and the viewer never hides a command
the narration skips. It also keeps currency pairs such as `$5 and $10` as
text. An escaped delimiter or an unmatched opener falls through to
markdown-it's normal escape or text handling; code spans and fences never reach
an inline math rule.

### D3. Preserve source offsets and mark each formula as one atom

Each math token carries its raw source slice. Its renderer searches the raw
source through the existing source cursor, skipping link destinations and
reference definitions, then emits a wrapper with
`data-orig-start` / `data-orig-end` covering the whole formula and
`data-orig-atom="true"`. The wrapper contains the KaTeX output (or the escaped
literal fallback). The cursor is advanced past the matched source so later
Markdown text anchors keep their true offsets. If the exact slice cannot be
located (for example when Markdown parsing normalized the formula's source
text), the formula still renders but without
`data-orig-*`; no wrong highlight is preferable to a mislocated one.

`buildWordIndex()` treats `data-orig-atom` anchors as one segment regardless
of their visible text length and ignores text nodes below `.katex-mathml`.
Without that exclusion the index would see both MathML and visible HTML, and
the highlight range/`scrollToRange` would start in the hidden MathML node.
The class fallback still paints the one wrapper element, so formulas work
with and without the CSS Custom Highlight API.

### D4. Fall back instead of failing the whole document

KaTeX rendering is attempted per formula. A `ParseError` (or any thrown
error) returns the escaped raw source including its delimiters in a
`math-fallback` wrapper; the rest of the Markdown view is unaffected. The
same wrapper still gets the source anchor when the slice was located, so
highlighting remains useful for literal formulas. This mirrors the existing
Mermaid fallback policy: a bad input keeps its source visible and does not
break the view.

### D5. Eagerly import KaTeX and bundle its CSS/fonts

KaTeX's JS and CSS are imported statically. Lazy loading would make the first
formula-less document cheap but introduces an asynchronous second render and
a visible raw-TeX flash for the common case where a report contains formulas;
it also complicates anchor replacement while playback is active. The CSS is
imported once at the application entry, and Vite copies KaTeX's font files
into the existing local asset pipeline. No CSP or remote resource is added.
The cost is a larger frontend bundle, accepted because the application is a
local desktop app and the renderer runs synchronously.

### D6. Keep the existing `markdown-it` security boundary

`html: false` remains unchanged. KaTeX with `trust: false` is inserted into
the trusted renderer output; user-provided HTML still cannot enter the
viewer through Markdown. Math content is not passed through an additional
HTML parser. Tests cover the rendered output, but no new raw-HTML sink is
added.

## Risks / Trade-offs

- **Duplicate text in MathML and visible HTML** → `buildWordIndex()` excludes
  `.katex-mathml`; a formula anchor is an explicit atom.
- **Source cursor drift after a formula** → the renderer advances the same
  decoded/raw cursors used by text and code anchors; tests put text and
  identical formulas after each other and assert the following offsets.
- **Unsupported or malformed TeX** → catch `ParseError` and render literal
  escaped source; never reject the document.
- **Currency misparsed as `$...$`** → require non-space boundaries, reject
  a closing dollar followed by a digit, and require a pipeline formula marker;
  tests cover common price forms and markerless dollar spans.
- **Viewer and narration disagree on math** → the viewer's recognition is a
  subset of the pipeline's (`$` needs a formula marker and spans stay on one
  line); regression tests cover markerless dollar spans and line breaks.
- **Long display formulas overflow the reading column** → the display wrapper
  scrolls horizontally inside the content width; inline formulas wrap as
  inline content.
- **Bundle size and WebKitGTK compatibility** → use KaTeX's synchronous
  HTML/CSS output, verify with `pnpm build` and the existing WebKitGTK dev
  run; MathJax/native MathML remain future alternatives if coverage becomes
  insufficient.
- **Nix build fetches stale dependencies** → update `fetchPnpmDeps.hash` after
  changing the lockfile and verify the package build path.
