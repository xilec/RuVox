## 1. Lock the target behavior

- [x] 1.1 Add Markdown renderer tests for inline `\(...\)` and `$...$`,
  display `\[...\]` and `$$...$$`, currency guards, code literals, escaped and
  unmatched delimiters, unsupported TeX fallback, source-anchor offsets after
  formulas, repeated formulas, markerless dollar spans and line breaks; run
  them failing before the implementation.
- [x] 1.2 Add word-index tests for a `data-orig-atom` anchor, hidden
  `.katex-mathml` nodes and the class-fallback paint/clear path; run them failing
  before the implementation.

## 2. Dependency and build wiring

- [x] 2.1 Add `katex` to `package.json`, refresh `pnpm-lock.yaml`, and recompute
  the `fetchPnpmDeps` hash in `flake.nix`.
- [x] 2.2 Import `katex/dist/katex.min.css` at the frontend entry and confirm
  Vite emits the KaTeX fonts with the local assets.

## 3. Math rendering

- [x] 3.1 Add the Markdown inline math rule for `\(...\)`, `$...$`, `\[...\]`
  and `$$...$$` with the specified delimiter guards, pipeline marker guard and
  one-line limit.
- [x] 3.2 Render matched formulas through KaTeX with HTML+MathML output,
  `trust: false`, `strict: "ignore"`, and a literal `.math-fallback` wrapper on
  render errors.
- [x] 3.3 Locate each formula's raw source slice with the existing cursor and
  skip ranges; emit `data-orig-start/end` plus `data-orig-atom` and advance both
  cursors so following text anchors stay correct.
- [x] 3.4 Add viewer CSS for inline/display math and horizontal scrolling of
  wide display formulas.
- [x] 3.5 Align the viewer's `$...$` marker guard and one-line limit with the
  TTS pipeline, and restore the `$$...$$` pad after a glued word in the
  pipeline.

## 4. Word highlighting

- [x] 4.1 Make `buildWordIndex()` treat `data-orig-atom` anchors as one
  segment and exclude text nodes under `.katex-mathml`.
- [x] 4.2 Verify both CSS Custom Highlight API and class-fallback painting
  still cover the whole formula wrapper.

## 5. Documentation

- [x] 5.1 Add the user-visible math-rendering note to `docs/user-guide.md` and
  the matching feature line to `README.md` / `README.en.md`.
- [x] 5.2 Add the `CHANGELOG.md` `[Unreleased]` note for rendered LaTeX math.

## 6. Validation

- [x] 6.1 `pnpm test:unit` green, including the new math and word-highlight
  tests.
- [x] 6.2 `pnpm typecheck`, `pnpm lint`, and `pnpm build` green; inspect the
  built CSS/font assets.
- [x] 6.3 `nix develop -c pnpm dlx @fission-ai/openspec@1.6.0 validate --specs
  --strict` (or the change validation command) green.
- [x] 6.4 Run a reviewer pass over the branch diff against `origin/main`.
- [ ] 6.5 Manual WebKitGTK check in the dev app: the reported paragraph renders
  with KaTeX, `n ≈ 384` remains plain bold text, the raw view still shows LaTeX,
  and highlighting the formula works during playback.
- [ ] 6.6 After the manual check passes, archive the change and sync the delta
  specs into `openspec/specs/`.
