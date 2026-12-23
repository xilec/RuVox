## 1. Implementation

- [x] 1.1 Add a per-open `initialPreviewStartedRef` to `PreviewDialog`, reset it
  in the open-reset effect, and make the normalization effect fire the first
  request of each open immediately while keeping the 1 s debounce for later
  triggers.
- [x] 1.2 Add three unit tests: initial request fires on open, re-open fires
  immediately again, and edits after the initial request stay debounced by 1 s.

## 2. Spec & docs

- [x] 2.1 Update the `preview-dialog` delta spec with the immediate-initial
  preview behavior and the two new scenarios.
- [x] 2.2 Add a `CHANGELOG.md` `[Unreleased]` → "Fixed" entry.

## 3. Validation

- [x] 3.1 `pnpm typecheck` green.
- [x] 3.2 `pnpm lint` green.
- [x] 3.3 `pnpm test:unit` green (full suite).
- [x] 3.4 OpenSpec validation for the change (`openspec validate
  fix-preview-initial-latency --strict`).
- [x] 3.5 Measure the open-to-normalized delay in the running webview after the
  fix and record the before/after numbers (before 1025-1027 ms, after 32-48 ms).
- [x] 3.6 Run the reviewer pass over the branch diff and fold accepted findings.
  (Dup changelog line and comment, duplicate assertion, debounce literal, and
  edited-text payload assertion folded; dev-mode StrictMode double-invoke is
  noted but not fixed — production issues exactly one request.)
- [x] 3.7 Archive the change and sync the `preview-dialog` delta spec.