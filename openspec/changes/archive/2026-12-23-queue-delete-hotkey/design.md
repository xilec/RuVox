## Approach

`QueueList` already owns the queue keyboard model (window-level `keydown`,
`selectedEntry` store, refs for stale-closure safety) and the single
`handleDelete` confirmation used by the context menu. The change stays inside
that component: one extra key branch plus a focus hint on the confirm button.

- **Delete key branch.** The existing window `keydown` handler grows a
  `Delete` branch with its own gating: no modifiers, no IME composition, a
  selected entry id, focus outside editable controls (`INPUT`/`TEXTAREA`/
  contentEditable — the search field and the title/note editors), and no
  `[role="dialog"]`/`[role="menu"]` in the DOM (context menu, any modal).
  The branch calls `handleDelete(selectedId)` through a ref (the same pattern
  as `handlePlayRef`) so the listener keeps its stable dependency list.
- **Enter/Escape in the dialog.** Mantine's `Modal` already closes on Escape
  (`closeOnEscape` default) and traps focus. Mantine's focus trap picks
  `[data-autofocus]` first, so the confirm button gets initial focus via
  `confirmProps: { 'data-autofocus': true }`; with focus on the button, the
  native `Enter` activation confirms («Удалить»), and Escape closes without
  deleting. No custom Enter handler is needed — a document-level Enter hook
  would fire inside the search field and other controls too.
- **Same dialog for both paths.** The context menu item and the key share
  `handleDelete`, so the confirmation text, zIndex and cleanup stay single
  sourced.

## Rejected alternatives

- **`useHotkeys('Delete', …)`** — Mantine's hook ignores `INPUT`/`TEXTAREA`
  but not contentEditable, menus or open modals, and cannot see the selection
  without extra refs; the existing raw listener already models these gates.
- **Document-level Enter handler in the dialog** — Enter is native button
  activation once the confirm button holds focus; a global hook would also
  hijack Enter in the search field and the card.
- **A visible delete button on the card** — removed deliberately in af631e6
  after smoke-test feedback; the key keeps deletion keyboard-reachable
  without regressing that decision.
- **Backspace as a second key** — collides with text editing habits and adds
  no value over `Delete`.

## Risks / edge cases

- Deleting the currently playing entry: unchanged behavior — `delete_entry`
  is the same command the menu invokes; the backend handles playback.
- Selection cleared by a prior `entry_removed`: `selectedIdRef.current` is
  null, the branch is a no-op.
- Filtered-out selected entry: the id still exists; confirming deletes it and
  the list filters it out naturally.
