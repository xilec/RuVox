## Why

A recording the user deferred (or simply wants to return to) is hard to find
among the rest of the queue. The user wants a star on the card — including for
an entry that is still synthesizing — plus an optional duplicated block of
important entries at the top of the list, behind a setting that is on by
default.

## What Changes

- `TextEntry` gains an `important: bool` flag (`#[serde(default)]`, so old
  histories parse unchanged). It is display-only and survives status changes
  and regeneration.
- A new Tauri command `set_entry_important(id, important)` persists the flag
  through the storage conditional update and emits `entry_updated`.
- Each queue card gets a star toggle at the bottom-right (the Play action stays
  at the top-right, visually separated). The star is dimmed until the card is
  hovered or selected; a filled star means the entry is important.
- The queue context menu gains a toggling «Пометить как важное» /
  «Снять пометку важного» item.
- With `important_entries_on_top` enabled (default `true`), important entries
  are duplicated in a block above the rest of the queue, under the «Важное»
  caption and above a horizontal divider; the general list still shows them
  with their star. With the setting off, only the star remains.
- Settings (section «Интерфейс») exposes the switch «Показывать важные записи в
  начале списка».
- Update the affected specs, tests, user guide and CHANGELOG.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `queue-lifecycle`: the queue list rendering gains the important flag, the
  star toggle, the context-menu item and the duplicated important block.
- `ui`: the queue list behavior and the settings dialog gain the important
  toggle and the «Показывать важные записи в начале списка» setting.
- `ipc-commands`: the entry metadata commands gain `set_entry_important` and
  `update_config` accepts `important_entries_on_top`.
- `storage`: `TextEntry` persists `important` (default `false`) and `UIConfig`
  persists `important_entries_on_top` (default `true`).

## Non-goals

- Changing playback, synthesis, deletion or search semantics.
- Reordering the general list (important entries are duplicated, not moved).
- Per-entry important notes or colors.
- Queue card badges or the recording parameters dialog.

## Impact

- `src-tauri/src/storage/schema.rs`, `src-tauri/src/commands/mod.rs`,
  `src-tauri/src/lib.rs`
- `src/lib/tauri.ts`, `src/components/QueueList.tsx`,
  `src/components/QueueList.module.css`, `src/components/icons.tsx`,
  `src/components/AppShell.tsx`
- `src/dialogs/Settings.tsx`, `src/dialogs/SettingsSections.tsx`,
  `src/lib/settingsSections.ts`, `src/i18n/ru.ts`, `src/i18n/en.ts`
- Tests, `docs/user-guide.md`, `CHANGELOG.md`, OpenSpec specs
