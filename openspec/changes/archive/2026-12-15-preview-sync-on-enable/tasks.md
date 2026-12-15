## 1. Specs

- [x] 1.1 Add the `preview-dialog` MODIFIED delta for "Footer controls": checking
  «Синхронный скроллинг» immediately aligns the right pane to the left pane's
  relative position; keep every existing scenario name.
- [x] 1.2 Add the scenario pinning the immediate alignment on enable.

## 2. Implementation

- [x] 2.1 `src/dialogs/PreviewDialog.tsx`: extract the relative-position mirror
  into `mirrorPaneScroll`; call it from the checkbox handler with the left pane
  as the source when synchronization is enabled.
- [x] 2.2 Unit test in `src/dialogs/PreviewDialog.test.tsx`: pre-scroll the left
  pane while sync is off, enable sync, assert the right pane aligns and the
  programmatic echo does not move the left pane.
- [x] 2.3 Extend the `preview-scroll` e2e scenario to scroll the left pane before
  enabling sync and assert the immediate alignment.
- [x] 2.4 Update `docs/user-guide.md` and add the `[Unreleased]` CHANGELOG entry.

## 3. Validation

- [x] 3.1 `pnpm typecheck` and `pnpm test:unit`.
- [x] 3.2 `pnpm lint` and `pnpm test:e2e:unit`.
- [x] 3.3 `openspec validate preview-sync-on-enable --strict`, archive the change,
  `openspec validate --specs --strict`.
