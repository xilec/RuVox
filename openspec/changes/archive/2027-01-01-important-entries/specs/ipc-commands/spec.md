## ADDED Requirements

### Requirement: Entry important command

The backend SHALL expose `set_entry_important(id, important: bool)`, which
persists the entry's important flag through the storage conditional update and
emits `entry_updated` with the updated entry. The command SHALL NOT touch
`original_text`, `normalized_text`, audio fields or the entry status, so it
works for any status including `processing` and `pending`. An unknown entry id
SHALL be rejected with a typed `not_found` error and SHALL emit no event. The
command SHALL be registered in the Tauri handler and wrapped in
`src/lib/tauri.ts` as `commands.setEntryImportant`.

`update_config(patch)` SHALL accept `important_entries_on_top: Option<bool>` and
persist it; a patch without the field SHALL leave the current value untouched.

#### Scenario: Marking an entry important persists and emits

- GIVEN a stored entry
- WHEN the frontend calls `set_entry_important` with `important: true`
- THEN the stored entry has `important: true`, the status and audio fields are
  unchanged, and `entry_updated` carries the updated entry

#### Scenario: Unknown entry is rejected

- GIVEN no entry with the given id
- WHEN `set_entry_important` is called
- THEN the command rejects with a typed error and emits no `entry_updated`

#### Scenario: The setting is applied through update_config

- GIVEN a config with `important_entries_on_top: true`
- WHEN `update_config({ important_entries_on_top: false })` succeeds
- THEN the stored config has `important_entries_on_top: false`
