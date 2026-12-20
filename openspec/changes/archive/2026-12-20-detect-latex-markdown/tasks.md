## 1. Lock behavior

- [x] 1.1 Add `detectFormat` tests for recognized inline and display LaTeX math
  being classified as Markdown, and for markerless, multiline and escaped math
  staying plain; run the new tests failing before the implementation.
- [x] 1.2 Extract the math-span matcher from `markdown.ts` into a pure shared
  module and keep the existing Markdown math tests green.

## 2. Detection implementation

- [x] 2.1 Add `hasLatexMath()` to the shared module and make `detectFormat` treat
  a recognized math span as a Markdown signal while preserving HTML precedence.
- [x] 2.2 Update `docs/user-guide.md` with the formula-aware auto-detection note
  and add the `CHANGELOG.md` entry.

## 3. Validation

- [x] 3.1 `pnpm test:unit` green, including the new detection tests and the
  existing renderer math tests.
- [x] 3.2 `pnpm typecheck`, `pnpm lint`, `pnpm knip`, and `pnpm build` green.
- [x] 3.3 `nix develop -c pnpm dlx @fission-ai/openspec@1.6.0 validate
  detect-latex-markdown --strict` green.
- [x] 3.4 Run the reviewer pass over the branch diff and fold accepted findings.
- [x] 3.5 Archive the change and sync the `preview-dialog` delta spec.
