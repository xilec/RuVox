## Why

`TextViewer` renders Markdown headings, code, tables and Mermaid diagrams, but
LaTeX math is left as markup. A pasted report with formulas such as
`\(n = z^2 \cdot p(1-p) / E^2\)` is now read correctly by TTS, yet the reader
still sees raw delimiters and commands instead of the formula. The reader is
the fallback for unclear speech, so it should display the same math the
listener hears about.

## What Changes

- Render LaTeX math in Markdown mode with KaTeX: inline `\(...\)` and guarded,
  marker-bearing `$...$`; display `\[...\]` and `$$...$$`. A delimiter pair
  must sit on one line.
- Match the TTS pipeline's single-dollar marker rule (`^`, `=`, `_`, `{` or
  `}`) so the viewer never hides a command the narration skips.
- Keep the rendered formula as one word-highlight atom carrying the source
  `data-orig-*` offsets; exclude KaTeX's hidden MathML from the word index.
- Fall back to literal TeX when KaTeX rejects a formula; when its source slice
  cannot be located, render it without anchors instead of breaking the view.
- Bundle KaTeX CSS and fonts with the frontend; add the `katex` dependency and
  refresh the pnpm dependency hash.
- Keep source/HTML display modes, ingestion, stored text and the TTS pipeline
  unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities

- `text-display`: Markdown mode typesets LaTeX math through KaTeX with literal
  fallbacks and display-block scrolling.
- `word-highlight`: a rendered formula is one highlight atom; hidden MathML is
  not indexed as spoken text.

## Impact

- Frontend: `src/lib/markdown.ts`, `src/lib/wordHighlight.ts`,
  `src/components/TextViewer.module.css`, `src/main.tsx` and their tests.
- Dependencies: `katex` and its fonts; frontend bundle size increases.
- Build: `pnpm-lock.yaml` and the `fetchPnpmDeps` hash in `flake.nix`.
- Docs: user guide and `CHANGELOG.md`.

## Non-goals

- Replacing the TTS normalizer's LaTeX handling or adding selective LaTeX
  reading inside code blocks.
- MathJax, native MathML rendering, a general LaTeX macro engine, chemistry,
  or executing commands that require network access.
- Rendering formulas in HTML-mode or source-mode views.
- Word-level highlighting inside a formula: the whole formula is one atom.
