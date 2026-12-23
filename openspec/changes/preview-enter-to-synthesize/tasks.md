# Tasks: preview-enter-to-synthesize

## 1. Specs

- [x] 1.1 `preview-dialog` MODIFIED delta: "Floating non-modal window" gains the
  Enter-confirms rule (confirm-button parity, disabled-state respect, textarea/
  control/popover exclusions, no autofocus); keep every existing scenario name.
- [x] 1.2 "Synthesis confirmation" MODIFIED: Enter is equivalent to the confirm
  button; new scenarios pin Enter confirmation, the textarea exclusion, and the
  loading exclusion.

## 2. Implementation

- [x] 2.1 `src/dialogs/PreviewDialog.tsx`: extend the window-level key listener
  with an Enter branch — confirm via `handleSynthesize()` when the confirm
  predicate (`loading || (unreadable !== null && !isRegen)`) is false, the help
  popover is closed, and `document.activeElement` is not an interactive control
  (`TEXTAREA`, `INPUT`, `SELECT`, `BUTTON`, `role="switch"`, `role="checkbox"`).
- [x] 2.2 Unit tests in `src/dialogs/PreviewDialog.test.tsx`: Enter confirms with
  the button payload (add mode); Enter from a focused textarea does not confirm;
  Enter while normalization is loading does not confirm; Enter confirms in
  regeneration mode.
- [x] 2.3 Update `docs/user-guide.md` (Esc/Enter in the preview section) and add
  the `[Unreleased]` CHANGELOG entry.

## 3. Validation

- [x] 3.1 `pnpm typecheck` and `pnpm test:unit`.
- [x] 3.2 `pnpm lint`.
- [ ] 3.3 `openspec validate preview-enter-to-synthesize --strict`, archive the
  change, `openspec validate --specs --strict`.

## Manual test

- [x] 4.1 Open the preview dialog with clipboard text, press Enter (no click):
  synthesis starts, entry appears in the queue, "Read Now" state respected.
- [x] 4.2 In edit mode, focus the textarea, press Enter: nothing confirms, the
  newline behavior of the textarea is unchanged.
- [x] 4.3 With an unreadable character card shown, press Enter: nothing happens.
- [x] 4.4 Open the regeneration preview, press Enter: regeneration runs.
