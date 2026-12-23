# Design: preview-enter-to-synthesize

## Context

`PreviewDialog` is a floating, non-modal `react-rnd` window in a Mantine
`Portal` — not a focus-managed `Modal`. It never receives focus on open, and the
only key handler was the window-level ESC listener. The confirm button
«Синтезировать» / «Перегенерировать» is styled as the primary action, but Enter
does nothing, and the dialog's other actions (cancel, edit, the checkboxes, the
«Read Now» switch) have no keyboard path at all.

## Goals / Non-Goals

**Goals:**

- Focus lands on the primary action when the dialog opens, so Enter confirms
  immediately in both `add` and `regenerate` modes.
- Enter/Space activate the focused footer control — never a hardcoded action.
- Arrow Left/Right walk the footer controls; Tab/Shift+Tab keep native order.
- When the confirm button is blocked (unreadable card), focus falls back to
  «Редактировать» so the text stays fixable by keyboard.

**Non-Goals:**

- No changes to the disabled conditions, payload, or other dialogs.
- The source-format Select is not a walk target (native keys).

## Decisions

1. **Focus claim on settle, not on mount.** A `focusClaim` counter increments
   when the first normalization for the current open settles (`!loading &&
   normalized !== ''`); the claim effect keys on it. Rejected alternative:
   claiming on mount — the confirm button is disabled while normalization is in
   flight, so `focus()` is ignored and the claim would land nowhere (or on a
   control the debounced re-render then steals).

2. **Claim once per open, and never steal focus.** The claim effect runs once
   per settled state (`focusClaim` change) and bails when `document.activeElement`
   already sits inside the panel (`[data-preview-panel]`) — the footer walk, the
   edit textarea, anything the user reached. The open-reset effect clears
   `focusClaim` (and the preview state) so a reopen re-claims. Rejected
   alternative: claiming on every settle — that yanks focus out of the textarea
   mid-edit when the debounce resolves.

3. **Fallback to «Редактировать» when confirm is blocked.** With an
   unreadable-character card the confirm button is disabled and cannot take
   focus; the claim targets `editButtonRef` (the «Редактировать» button) so the
   user can fix the text, falling back to the first enabled footer control when
   the edit button is not rendered (regeneration mode hides it). Rejected
   alternative: "nearest enabled control" via a DOM query — in add mode that is
   the opt-out checkbox, and Enter on it would silently disable the dialog.

4. **Enter/Space activate the focused control via `click()`.** The keydown
   handler checks `active.matches(FOOTER_CONTROL_SELECTOR)` (buttons, checkboxes,
   the switch — not the Select) and calls `preventDefault()` + `click()`, so the
   activated control is exactly the focused one. Rejected alternative: relying on
   native Enter-activates-button — jsdom does not implement it and Mantine's
   button does not either, so the behavior would be untestable and inconsistent.

5. **Arrow walk over the same selector.** Left/Right move focus through
   `FOOTER_CONTROL_SELECTOR` matches that are not disabled, wrapping at the ends;
   the walk is inert when focus is outside a footer control.

## Risks / Trade-offs

- `document.activeElement` can be `null`/`body`; the claim treats both as "no
  focus held" and claims (the common case right after opening).
- The claim effect reads `confirmDisabled` and the refs at claim time and is
  intentionally kept out of the dependency array (eslint-disable) — re-running on
  every render would steal focus back from the user mid-walk.