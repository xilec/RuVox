# Proposal: preview-enter-to-synthesize

## Why

The normalization preview dialog visually presents «Синтезировать» as the primary
action, but pressing Enter does nothing: the floating non-modal window never
receives focus, so the key goes nowhere. When the text is fine the user's fastest
path is to copy the text, open the dialog, and press Enter — today that last step
requires a mouse click on the button instead.

## What Changes

- `preview-dialog` "Floating non-modal window": while the dialog is open, pressing
  Enter SHALL confirm synthesis (equivalent to clicking «Синтезировать» /
  «Перегенерировать»), respecting the button's disabled state (normalization in
  flight, or an unreadable character in add mode).
- Enter from the edit-mode textarea (and from footer controls) SHALL NOT confirm;
  only Enter reaching the dialog itself (focus outside an interactive control)
  confirms.
- While a popover (the help affordance) is open, Enter SHALL NOT confirm.
- New scenarios pin the behavior for both dialog modes.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the floating window requirement gains the Enter-confirms rule;
  the "Synthesis confirmation" requirement states that Enter is equivalent to
  pressing the confirm button.

## Impact

- Affected specs: `preview-dialog`.
- Affected code: `src/dialogs/PreviewDialog.tsx`, `src/dialogs/PreviewDialog.test.tsx`.
- User-visible: pressing Enter in the open dialog starts synthesis; documented in
  `docs/user-guide.md` and `CHANGELOG.md`.

## Non-goals

- Changing the confirm-button's disabled conditions or the synthesis payload.
- Focusing the confirm button itself (a visible focus ring would imply keyboard
  focus landed on it; Enter is handled at the dialog level instead).
- Submitting forms with Enter anywhere else in the app; other dialogs keep their
  current behavior.