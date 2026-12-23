# Design: preview-enter-to-synthesize

## Context

`PreviewDialog` is a floating, non-modal `react-rnd` window in a Mantine
`Portal` — not a focus-managed `Modal`. It never receives focus on open, and no
key handler exists besides the window-level ESC listener. The confirm button
«Синтезировать» / «Перегенерировать» is styled as the primary action, but Enter
does nothing: the key goes to whatever element happens to hold focus (usually
the main window or nothing at all). The user's expectation — press Enter and
synthesis starts — is the fastest path for the common "text is fine" case.

## Goals / Non-Goals

**Goals:**

- Enter in the open dialog confirms synthesis (same handler as the confirm
  button), in both `add` and `regenerate` modes.
- Enter does not fire from interactive controls: the edit-mode textarea, footer
  buttons/checkboxes/select, and the help popover.
- Respect the confirm button's disabled state (normalization loading; unreadable
  character in add mode).

**Non-Goals:**

- No autofocus on the confirm button (a visible focus ring would imply focus
  landed there; the handler is dialog-level instead).
- No changes to the disabled conditions, payload, or other dialogs.

## Decisions

1. **Dialog-level keydown listener, not button autofocus.** Extend the existing
   window-level listener (the one already handling ESC) with an Enter branch.
   Rejected alternative: `autoFocus` on the confirm button — it shows a focus
   ring the user did not ask for, and Mantine buttons fire `click` on Enter via
   their native behavior, which would double-fire with a dialog-level handler.
   One handler at the dialog level keeps a single code path.

2. **Skip Enter when focus is inside an interactive control.** The handler reads
   `document.activeElement`: if it is a `TEXTAREA`, `INPUT`, `SELECT`, `BUTTON`,
   or an element with `role="switch"`/`role="checkbox"`, Enter belongs to that
   control and the dialog ignores it. This keeps edit-mode newline typing,
   checkbox/select/button activation, and the help popover's own behavior intact.
   Rejected alternative: checking only for `TEXTAREA` — too narrow; focused
   buttons/switches already have their own Enter semantics.

3. **Skip Enter while the help popover is open.** Same rationale as ESC: the
   popover is the focused interaction; Enter there must not synthesize. The
   existing `helpOpened` state gates it.

4. **Respect the disabled state.** The Enter branch computes the same predicate
   as the button's `disabled` prop (`loading || (unreadable !== null && !isRegen)`)
   and calls `handleSynthesize()` only when it is false. Rejected alternative:
   dispatching a synthetic click on the button — indirect and brittle.

## Risks / Trade-offs

- A focused checkbox/button swallowing Enter could surprise users who expect
  Enter to always confirm; the trade-off is that native control behavior stays
  predictable (Space still toggles checkboxes, Enter activates focused buttons
  themselves).
- `document.activeElement` can be `null`/`body` when nothing is focused; both
  cases must confirm (the common case right after opening the dialog).