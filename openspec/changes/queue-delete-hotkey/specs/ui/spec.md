## MODIFIED Requirements

### Requirement: Queue list behavior

The system SHALL load entries on mount via `commands.getEntries()` sorted by `created_at` descending, and SHALL keep the list in sync by listening to `events.entryUpdated` (prepend new entries, replace existing ones in place) and `events.entryRemoved` (remove and clear the selection if the selected entry was deleted).

Each queue item SHALL show a 60-character preview of `original_text`, the duration when available, and a Play action enabled only for `ready`/`playing` entries. The status badge (`Готово` / `Играет` / `Отменено`) SHALL be rendered for those statuses; `pending`, `processing` and `error` cards SHALL omit it because their stage line or failure block already states the status. Clicking an item SHALL store it as the selected entry in the Zustand `selectedEntry` store. Double-clicking an item SHALL open the recording parameters dialog under the same gate as the "Параметры записи…" menu item: only when the entry has a generation snapshot or a generation timestamp; otherwise the double-click SHALL be a no-op. Single-click selection, the context menu, and keyboard activation keep their existing behavior.

Right-clicking an item SHALL open a context menu with "Воспроизвести", "Сохранить аудио как…", "Перегенерировать аудио" and "Удалить". The "Сохранить аудио как…" item SHALL be enabled under the same gate as Play (`ready`/`playing` entries). Activating it SHALL call `commands.pickExportAudioPath(entryId)`; a `null` result (cancelled dialog) SHALL be a silent no-op; a chosen path SHALL be handed to `commands.exportAudio(entryId, path)`, and on success a confirmation notification SHALL show the target path. Failures SHALL surface the localized red error notification. Deletion MUST be confirmed via `modals.openConfirmModal` before calling `commands.deleteEntry`.

The navbar search input SHALL filter entries case-insensitively by `original_text` substring; when the playing entry is scrolled out of view, a floating "К читаемому" button SHALL appear that selects and scrolls to the playing entry.

Arrow keys SHALL navigate the (filtered) queue: `↑`/`↓` move the selection and, when focus is in the search field, move focus to the selected card; `↑` on the first record returns focus to the search field. `Tab`/`Shift+Tab` move focus between records and card buttons; `Enter` starts playback of the focused record when its audio is ready/playing; `Space` selects the record. `Enter` pressed in the search field starts playback of the selected ready/playing record.

Pressing `Delete` while an entry is selected in the queue SHALL open the same delete confirmation dialog for the selected entry as the context menu's "Удалить". `Delete` SHALL be ignored while focus is in an editable control (input, textarea, contentEditable), while a menu or any other modal dialog is open, and when no entry is selected. The confirmation dialog SHALL receive focus on its confirm button, so `Enter` confirms the deletion and `Escape` cancels it without deleting.

#### Scenario: New entry appears at the top

- GIVEN the queue shows existing entries
- WHEN an `entry_updated` event arrives with an entry id not in the list
- THEN the entry is prepended and the list remains sorted by `created_at` descending

#### Scenario: Delete requires confirmation

- GIVEN a queue item's context menu is open
- WHEN the user clicks "Удалить"
- THEN a confirmation modal appears, and only after confirming does the system call `commands.deleteEntry` and remove the item

#### Scenario: Delete key opens the confirmation for the selected entry

- GIVEN a queue with a selected entry
- WHEN the user presses `Delete`
- THEN the delete confirmation dialog appears for that entry and `commands.deleteEntry` is not called yet

#### Scenario: Enter confirms the delete dialog

- GIVEN the delete confirmation dialog is open
- WHEN the user presses `Enter`
- THEN `commands.deleteEntry` is called for the entry and the entry is removed from the list

#### Scenario: Escape cancels the delete dialog

- GIVEN the delete confirmation dialog is open
- WHEN the user presses `Escape`
- THEN the dialog closes and `commands.deleteEntry` is not called

#### Scenario: Delete key is ignored while typing

- GIVEN focus is in the queue search field or another editable control
- WHEN the user presses `Delete`
- THEN the delete confirmation dialog does not open

#### Scenario: Delete key does nothing without a selection

- GIVEN no entry is selected in the queue
- WHEN the user presses `Delete`
- THEN the delete confirmation dialog does not open

#### Scenario: Search filters the list

- GIVEN the queue contains entries
- WHEN the user types into "Поиск по записям"
- THEN only entries whose `original_text` contains the query (case-insensitive) remain visible, or "Ничего не найдено" is shown when none match

#### Scenario: Export a ready entry's audio

- GIVEN an entry with status `ready` and a stored audio file
- WHEN the user activates "Сохранить аудио как…" and chooses a target path
- THEN `commands.exportAudio` is called with the entry id and the chosen
  path, and a confirmation notification with the path is shown

#### Scenario: Cancelled save dialog does nothing

- GIVEN the save dialog opened from "Сохранить аудио как…"
- WHEN the user cancels it
- THEN no export command is invoked and no notification is shown

#### Scenario: Export failure surfaces an error

- GIVEN an entry whose cached audio file has been evicted
- WHEN the user activates "Сохранить аудио как…" and chooses a target path
- THEN a red error notification is shown and no success notification appears

#### Scenario: Export is disabled for pending entries

- GIVEN an entry with status `pending` or `processing` or `error`
- WHEN the item's context menu is open
- THEN "Сохранить аудио как…" is disabled

#### Scenario: Double-click opens the parameters dialog

- GIVEN a ready entry with a generation snapshot
- WHEN the user double-clicks the queue item
- THEN the recording parameters dialog opens for that entry and the entry is selected

#### Scenario: Double-click is a no-op for never-synthesized entries

- GIVEN a pending entry with no generation snapshot and no generation timestamp
- WHEN the user double-clicks the queue item
- THEN the recording parameters dialog does not open
