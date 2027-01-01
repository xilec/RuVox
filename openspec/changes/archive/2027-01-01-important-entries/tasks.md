## 1. Backend

- [x] 1.1 Add `important: bool` (`#[serde(default)]`) to `TextEntry` and
  `important_entries_on_top: bool` (default `true`) to `UIConfig` /
  `UIConfigPatch`, and initialize the new field in `add_entry_with_source`.
- [x] 1.2 Add the `set_entry_important` command through `patch_entry` and
  register it in the Tauri handler.
- [x] 1.3 Rust tests for the command (persists, emits, unknown id rejected) and
  for the legacy-history/config defaults.

## 2. Frontend

- [x] 2.1 Add the star icon, the card star toggle (bottom-right), the
  context-menu item and the duplicated «Важное» block with divider.
- [x] 2.2 Pass `important_entries_on_top` from the AppShell config to `QueueList`.
- [x] 2.3 Add the Settings switch in the «Интерфейс» section and the RU/EN
  catalog keys.

## 3. Tests

- [x] 3.1 Unit tests for the star state/toggle, the context-menu labels, the
  important block/divider and the error notification.
- [x] 3.2 Update Settings section tests and the `UIConfig` fixtures.

## 4. Docs and specs

- [x] 4.1 Update `docs/user-guide.md` (queue section, context menu, settings).
- [x] 4.2 Add the `CHANGELOG.md` `[Unreleased]` entry.
- [x] 4.3 Archive the change and sync the delta specs.

## 5. Validation

- [x] 5.1 `pnpm typecheck`, `pnpm lint`, `pnpm test:unit` green.
- [x] 5.2 Rust tests for the changed modules green.
- [x] 5.3 OpenSpec validation for the change and the specs.
- [x] 5.4 Reviewer pass over the branch diff and fold accepted findings.
