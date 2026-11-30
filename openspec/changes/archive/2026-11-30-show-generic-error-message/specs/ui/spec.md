## MODIFIED Requirements

### Requirement: Queue list behavior

The system SHALL load entries on mount via `commands.getEntries()` sorted by `created_at` descending, and SHALL keep the list in sync by listening to `events.entryUpdated` (prepend new entries, replace existing ones in place) and `events.entryRemoved` (remove and clear the selection if the selected entry was deleted).

Each queue item SHALL show a 60-character preview of `original_text`, the duration when available, and a Play action enabled only for `ready`/`playing` entries. The status badge (`Готово` / `Играет` / `Отменено`) SHALL be rendered for those statuses; `pending`, `processing` and `error` cards SHALL omit it because their stage line or failure block already states the status. Clicking an item SHALL store it as the selected entry in the Zustand `selectedEntry` store. Double-clicking an item SHALL open the recording parameters dialog under the same gate as the "Параметры записи…" menu item: only when the entry has a generation snapshot or a generation timestamp; otherwise the double-click SHALL be a no-op. Single-click selection, the context menu, and keyboard activation keep their existing behavior.

Right-clicking an item SHALL open a context menu with "Воспроизвести", "Сохранить аудио как…", "Перегенерировать аудио" and "Удалить". The "Сохранить аудио как…" item SHALL be enabled under the same gate as Play (`ready`/`playing` entries). Activating it SHALL call `commands.pickExportAudioPath(entryId)`; a `null` result (cancelled dialog) SHALL be a silent no-op; a chosen path SHALL be handed to `commands.exportAudio(entryId, path)`, and on success a confirmation notification SHALL show the target path. Failures SHALL surface the localized red error notification. Deletion MUST be confirmed via `modals.openConfirmModal` before calling `commands.deleteEntry`.

The navbar search input SHALL filter entries case-insensitively by `original_text` substring; when the playing entry is scrolled out of view, a floating "К читаемому" button SHALL appear that selects and scrolls to the playing entry.

#### Scenario: New entry appears at the top

- GIVEN the queue shows existing entries
- WHEN an `entry_updated` event arrives with an entry id not in the list
- THEN the entry is prepended and the list remains sorted by `created_at` descending

#### Scenario: Delete requires confirmation

- GIVEN a queue item's context menu is open
- WHEN the user clicks "Удалить"
- THEN a confirmation modal appears, and only after confirming does the system call `commands.deleteEntry` and remove the item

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

### Requirement: Synthesis failure on the queue card

A queue card SHALL render the entry's persisted `error_message` when present; it MUST NOT depend on the transient `tts_error` toast. When the entry status is `error`, the card SHALL show a red-tinted row with a 3 px left border and, below the title, a localized prefix («Ошибка синтеза» in RU) followed by the stored engine message verbatim — the message MUST NOT be parsed, classified or translated. When `error_message` is `null`, the same red treatment SHALL show the localized generic message «Ошибка синтеза» ("Synthesis failed" in EN) instead of a prefix and reason. The message SHALL be clamped to two lines, SHALL expose the full text through the `title` attribute, and SHALL be selectable and copyable. When the clamped text overflows, a localized expand control («Показать полностью») SHALL appear and toggle the message between the clamped and the full state («Свернуть» when expanded).

Both failure variants SHALL offer a «Повторить» action that invokes `commands.regenerateEntry(id, false)` directly — no regeneration preview dialog, because the text has not changed and this is failure recovery. The action SHALL be disabled while its command is pending and SHALL stay busy until an `entry_updated` event for that entry reports that the retryable error state has cleared; a rejected command SHALL clear the busy state and surface the localized red error notification.

When the entry is playable (`ready`) and `error_message` is set — a failed regeneration that kept the previous recording — the card SHALL show an amber inline note «Последняя перегенерация не удалась: <message>» with the hint that the previous recording still plays and the same «Повторить» action. The audio SHALL stay playable, the red error treatment MUST NOT be applied, and the note SHALL disappear when the next regeneration starts (its `entry_updated` clears `error_message`).

The `tts_error` toast SHALL keep its existing behavior. Cards in non-error statuses whose `error_message` is `null` SHALL render exactly as before.

#### Scenario: failed entry shows its stored reason

- GIVEN an entry with status `error` and `error_message`
  "модель не загружена (ttsd)"
- WHEN the queue renders
- THEN the card shows "Ошибка синтеза: модель не загружена (ttsd)" with the red
  error treatment, without waiting for a toast

#### Scenario: error without a stored reason shows a generic message

- GIVEN an entry with status `error` and `error_message` `null`
- WHEN the queue renders
- THEN the card shows the red error treatment, the generic message «Ошибка
  синтеза» and «Повторить», and no status badge

#### Scenario: long failure message expands and collapses

- GIVEN an error card whose stored message overflows the two-line clamp
- WHEN the user activates «Показать полностью»
- THEN the message is shown in full and the control reads «Свернуть»;
  activating it clamps the message again

#### Scenario: retry starts a regeneration without a preview

- GIVEN an error card
- WHEN the user activates «Повторить»
- THEN `commands.regenerateEntry(entryId, false)` is called once, no preview
  dialog opens, and the action is disabled until the entry's `entry_updated`
  clears the error state

#### Scenario: failed regeneration shows the amber note

- GIVEN a `ready` entry with stored audio and `error_message` "таймаут ttsd"
- WHEN the queue renders
- THEN the card shows the amber «Последняя перегенерация не удалась: таймаут
  ttsd» note with «Повторить», the Play action stays enabled, and the red
  error treatment is absent

#### Scenario: a new regeneration hides the note

- GIVEN a `ready` entry showing the amber failed-regeneration note
- WHEN the retry starts and `entry_updated` arrives with `error_message: null`
- THEN the note disappears and the card renders like a healthy entry

#### Scenario: healthy entries are unchanged

- GIVEN entries in `ready`, `playing`, `pending`, `processing` or `cancelled`
  with no `error_message`
- WHEN the queue renders
- THEN no error block, retry action or amber note appears, and the card layout
  matches the pre-change layout
