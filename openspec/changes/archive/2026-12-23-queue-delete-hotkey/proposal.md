## Why

Deleting an entry currently requires a right-click and the context menu, and
the confirmation dialog does not respond to `Enter`/`Escape` the way a
keyboard user expects. The queue is already fully keyboard-navigable
(`↑`/`↓` selection, `Enter` play, `Space` select), so the destructive action
should be reachable from the keyboard too — with the existing confirmation
dialog as the safety net.

## What Changes

- Pressing `Delete` while an entry is selected in the queue opens the existing
  delete confirmation dialog ("Удалить запись?") for the selected entry.
- The confirmation dialog accepts `Enter` to activate its confirm button
  («Удалить») and `Escape` to cancel.
- `Delete` is ignored while focus is in a text input/textarea/contentEditable
  (e.g. the search field or a title/note editor), while a context menu or
  another modal dialog is open, and when no entry is selected.
- The user guide and `CHANGELOG.md` describe the new key.
- No visible delete button is added to the card; the context menu stays the
  pointer path to deletion.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui`: the queue keyboard navigation requirement gains the `Delete` hotkey
  opening the delete confirmation for the selected entry, and the confirmation
  modal's keyboard contract (`Enter` confirms, `Escape` cancels).
- `queue-lifecycle`: the entry deletion requirement gains the keyboard entry
  path and states that the dialog's confirm button receives initial focus.

## Impact

- `src/components/QueueList.tsx` (Delete key handler, confirm modal props).
- New/extended frontend tests for the queue delete dialog.
- `docs/user-guide.md` (queue section and hotkeys table), `CHANGELOG.md`
  `[Unreleased]`.
- No backend, storage, or TTS changes.

## Non-goals

- Adding a visible «Удалить» button to queue cards.
- Deleting via `Backspace` or any other key, or deleting when no entry is
  selected.
- Changing the delete command, storage behavior, or the confirmation text.
- Changing delete dialogs in other parts of the UI (dictionary, models,
  updater).
