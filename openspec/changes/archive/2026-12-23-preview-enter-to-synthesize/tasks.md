# Tasks: preview-enter-to-synthesize

## 1. Specs

- [x] 1.1 `preview-dialog` MODIFIED delta: "Floating non-modal window" gains the
  focus-claim rule (focus on the confirm button once normalization settles,
  «Редактировать» fallback when blocked), the Enter/Space focused-control
  activation, and the Arrow Left/Right walk; keep every existing scenario name
  (including "Underlying UI stays interactive").
- [x] 1.2 "Synthesis confirmation" MODIFIED: Enter on the focused confirm button
  is equivalent to pressing it; new scenarios pin the focus claim, the arrow
  walk, the non-primary-button activation, and the Space toggle.

## 2. Implementation

- [x] 2.1 `src/dialogs/PreviewDialog.tsx`: focus claim on first normalization
  settle (`focusClaim` counter, cleared on open-reset, inert while focus sits
  inside the panel); Enter/Space activate the focused footer control via
  `click()`; Arrow Left/Right walk `FOOTER_CONTROL_SELECTOR` (wrapping, disabled
  skipped); «Редактировать» fallback when the confirm button is blocked.
- [x] 2.2 Unit tests in `src/dialogs/PreviewDialog.test.tsx`: focus lands on the
  confirm button on open; Enter confirms with the button payload (add and
  regenerate modes); a later settle does not steal focus from the edit textarea;
  Enter on a focused checkbox/switch/non-primary button activates that control;
  Space toggles a focused switch; the focused Select keeps its native Enter;
  arrow walk covers buttons, checkboxes and the switch; focus falls back to
  «Редактировать» while synthesis is blocked.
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
