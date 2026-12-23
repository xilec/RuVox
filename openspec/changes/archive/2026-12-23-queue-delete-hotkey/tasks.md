## 1. Keyboard deletion

- [x] 1.1 Add a `Delete` branch to the `QueueList` window `keydown` handler:
  no modifiers, no IME composition, a selected entry, focus outside
  editable controls, and no `[role="dialog"]`/`[role="menu"]` in the DOM;
  invoke the shared `handleDelete` through a ref.
- [x] 1.2 Give the confirm button initial focus with
  `confirmProps: { 'data-autofocus': true }` so `Enter` confirms and `Escape`
  cancels without a custom handler.

## 2. Documentation

- [x] 2.1 Update `docs/user-guide.md`: the queue section (Delete key) and the
  hotkeys table; add the `[Unreleased]` note to `CHANGELOG.md`.

## 3. Validation

- [x] 3.1 `pnpm test:unit` green, including the new delete-dialog tests
  (Delete opens the dialog, Enter confirms, Escape cancels, typing/selection
  gates).
- [x] 3.2 `pnpm typecheck`, `pnpm lint`, `pnpm knip` green.
- [x] 3.3 `nix develop -c pnpm dlx @fission-ai/openspec@1.6.0 validate
  queue-delete-hotkey --strict` green.
