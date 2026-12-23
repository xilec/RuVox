# Proposal: preview-enter-to-synthesize

## Why

The normalization preview dialog visually presents «Синтезировать» as the primary
action, but pressing Enter does nothing: the floating non-modal window never
receives focus, so the key goes nowhere. When the text is fine the user's fastest
path is to copy the text, open the dialog, and press Enter — today that last step
requires a mouse click on the button instead. The dialog also has no keyboard way
to reach its other actions (cancel, edit, the checkboxes, the «Read Now» switch).

## What Changes

- `preview-dialog` "Floating non-modal window": opening the dialog moves focus to
  the confirm button («Синтезировать» / «Перегенерировать») once its first
  normalization settles; while the button is blocked (unreadable-character card)
  focus falls back to «Редактировать» so the text can be fixed.
- Enter and Space activate the focused footer control — the primary action,
  «Отмена», «Редактировать», «В словарь», the checkboxes, the «Read Now» switch —
  and nothing else. Enter outside a footer control (the edit textarea, the
  source-format Select) keeps the control's native behavior.
- Arrow Left/Arrow Right walk the footer controls (wrapping, disabled skipped);
  Tab/Shift+Tab keep the native focus order.
- While a popover (the help affordance) is open, the keys are inert.
- New scenarios pin the behavior for both dialog modes.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the floating window requirement gains the focus-claim,
  Enter/Space activation, and arrow-walk rules; the "Synthesis confirmation"
  requirement states that Enter on the focused confirm button is equivalent to
  pressing it.

## Impact

- Affected specs: `preview-dialog`.
- Affected code: `src/dialogs/PreviewDialog.tsx`, `src/dialogs/PreviewDialog.test.tsx`.
- User-visible: the dialog is fully keyboard-driven from open to confirm;
  documented in `docs/user-guide.md` and `CHANGELOG.md`.

## Non-goals

- Changing the confirm-button's disabled conditions or the synthesis payload.
- Submitting forms with Enter anywhere else in the app; other dialogs keep their
  current behavior.
- Making the source-format Select a keyboard-walk target (it keeps native keys).