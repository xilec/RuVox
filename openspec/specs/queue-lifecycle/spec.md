# Queue Lifecycle Specification

## Purpose

Covers how text entries enter the queue (clipboard add flow, with or without
the normalization preview dialog), how their synthesis status progresses, and
how the queue is presented in the UI: entry list rendering, sorting, search,
per-entry actions, deletion, and the resizable queue panel.
## Requirements
### Requirement: Clipboard add flow

The system SHALL read text from the system clipboard when the user activates
the **Add** button in the queue panel header, using
`tauri-plugin-clipboard-manager` on the frontend. When the
`preview_dialog_enabled` config flag is on (default `true`), the system SHALL
open the normalization preview dialog instead of adding the entry directly;
otherwise the text SHALL be passed straight to `add_text_entry`. The system
SHALL reject blank or whitespace-only text with an error and MUST NOT create
an entry for it.

#### Scenario: Add with preview dialog enabled

- GIVEN `preview_dialog_enabled` is `true` in the config
- WHEN the user clicks **Add** and the clipboard contains text
- THEN the preview dialog opens with the original and normalized text, and no
  entry is created yet

#### Scenario: Add with preview dialog disabled

- GIVEN `preview_dialog_enabled` is `false`
- WHEN the user clicks **Add** and the clipboard contains text
- THEN a new entry is created and background synthesis starts immediately

#### Scenario: Clipboard read failure

- GIVEN the clipboard cannot be read or contains no text
- WHEN the user clicks **Add**
- THEN an error notification is shown and no entry is created

### Requirement: Entry status lifecycle

The system SHALL move each entry through the statuses `pending` ->
`processing` -> `ready` during background synthesis: the entry is persisted
as `pending`, switched to `processing` once normalization completes, and to
`ready` once the audio file, word timestamps, and `duration_sec` are stored.
On any synthesis failure the system SHALL set the status to `error` and store
a user-visible message in `error_message` — except when the entry already
holds a stored recording from an earlier synthesis (a failed regeneration):
such an entry SHALL return to `ready` with `error_message` set and its audio,
timestamps and generation snapshot untouched, because that recording is still
valid and `error` would make it unplayable. Regeneration starts the same
lifecycle at `pending` but is non-destructive: the existing recording stays
until the fresh synthesis replaces it. After each status change the
system SHALL emit an `entry_updated` event. When the entry was added with
`play_when_ready = true`, the system SHALL start playback automatically once
the entry reaches `ready`; auto-play failures MUST NOT flip the entry into
`error`. The `playing` status is transient only — the storage layer
normalizes `playing` back to `ready` on save. `cancel_synthesis` SHALL move
an entry from `processing` or `pending` to `cancelled`, or back to `ready`
when the entry still has a stored recording from before a regeneration;
`cancelled` is terminal until the entry is regenerated (which restarts the
lifecycle at `pending`). A synthesis completion or failure arriving for an
entry that is no longer `processing` SHALL be discarded without changing its
status (see the Synthesis Cancellation Command requirement in
`ipc-commands`).

On startup, validation of persisted history SHALL NOT leave an entry in
`pending` or `processing` when it has no usable recording: the synthesis task
that would own it lived in the previous process and is gone. Such an entry
SHALL become `error` with the message «Синтез прерван при закрытии приложения»
in `error_message`, and the corrected status SHALL be persisted. An entry with
an existing recording is still repaired to `ready`; a `ready` entry without a
recording keeps the existing reset to `pending`. An entry whose recording was deliberately removed by cache eviction
keeps its own `error_message` and stays `pending` across restarts.

#### Scenario: Successful synthesis

- GIVEN a newly added entry with status `pending`
- WHEN normalization and TTS synthesis complete successfully
- THEN the entry status becomes `ready`, `audio_path`, `timestamps_path` and
  `duration_sec` are populated, and an `entry_updated` event is emitted

#### Scenario: Synthesis failure

- GIVEN an entry without a stored recording, in status `processing`
- WHEN the TTS engine fails
- THEN the entry status becomes `error`, `error_message` is set, and a
  `tts_error` event is emitted

#### Scenario: Failed regeneration keeps the entry ready

- GIVEN a `ready` entry with stored audio whose regeneration is `processing`
- WHEN the TTS engine fails
- THEN the entry status returns to `ready`, its audio, timestamps and
  generation snapshot are unchanged, `error_message` is set, and a
  `tts_error` event is emitted

#### Scenario: Read-now add

- GIVEN an entry added with `play_when_ready = true`
- WHEN the entry reaches status `ready`
- THEN playback of the entry's audio starts automatically

#### Scenario: Cancellation moves the entry to cancelled

- GIVEN an entry without a stored recording, in status `processing`
- WHEN `cancel_synthesis` runs
- THEN the entry status becomes `cancelled` and the entry can be regenerated
  later, which restarts its synthesis from scratch

#### Scenario: Cancelling a regeneration keeps the entry ready

- GIVEN a `ready` entry with stored audio whose regeneration is in flight
- WHEN `cancel_synthesis` runs
- THEN the entry status returns to `ready` and its recording stays playable

#### Scenario: Stale completion does not change status

- GIVEN an entry that left `processing` (cancelled to `cancelled`, or a
  cancelled regeneration restored to `ready`)
- WHEN its late synthesis completion or failure arrives
- THEN the entry status is left unchanged, files the entry still references
  are kept, and the late result's other files are removed

#### Scenario: Interrupted entries fail on restart

- GIVEN a persisted entry with status `processing` or `pending` and no stored
  recording
- WHEN the application loads the history on startup
- THEN the entry status becomes `error`, `error_message` is «Синтез прерван при
  закрытии приложения», and the corrected state is persisted

#### Scenario: Evicted audio stays pending

- GIVEN a `pending` entry whose recording was removed by cache eviction and
  whose `error_message` explains that
- WHEN the application loads the history on startup
- THEN the entry keeps status `pending` and its own message

### Requirement: Queue list rendering

The system SHALL display all entries in the left navbar, sorted by
`created_at` descending (newest first). For each entry the list SHALL show the
entry title — the stored `title`, or the title derived from `original_text`
when the stored value is `null` — as a single line with an ellipsis when it
does not fit, and the full title in the native tooltip; the 60-character
preview of `original_text` SHALL NOT be used as the card identity anymore. The
card SHALL show a color-coded status badge with a Russian label only for
`Готово` / `Играет` / `Отменено`, and the duration formatted as `M:SS` once
`duration_sec` is available. A `pending` or `processing` card SHALL omit the
badge: its stage line already states the status. An `error` card SHALL omit the
badge: its red failure block states the status, using the stored reason or a
localized generic message when no reason was persisted. The list SHALL update
live from `entry_updated` and `entry_removed` events without a full reload.
When the queue is empty the system SHALL show the hint "Скопируйте текст и
нажмите Add".

A `processing` entry SHALL additionally show an indeterminate progress line and
a stage line carrying the current stage name, the elapsed time and — once the
backend has measured the stage — the remaining-time estimate. The stage name
SHALL be «Синтез…» while the engine produces audio and «Сохранение…» while the
command encodes the staged WAV to Opus, and the estimate SHALL read
«осталось ~N мин» with `N` whole minutes, rounded from the backend's `eta_sec`
and never below one, appended after ` · ` (for example «Сохранение… 1:07 ·
осталось ~12 мин»). Until the stage has a measurement the line SHALL carry the
stage name and the elapsed time only (for example «Синтез… 0:42»), and the line
SHALL NOT show a percentage. A `pending` entry SHALL show «В очереди». The
elapsed time SHALL be counted from the moment the frontend observed the entry
become `processing`, and the progress line SHALL disappear when the entry
reaches any other status. Because the persisted entry carries no start
timestamp, the elapsed time SHALL start over after an application restart, and
the stage SHALL start from «Синтез…» without an estimate.

#### Scenario: Entries sorted newest first

- GIVEN entries with different `created_at` timestamps
- WHEN the queue is rendered
- THEN entries appear sorted by `created_at` descending

#### Scenario: Card shows the title, not the text slice

- GIVEN an entry with `original_text` longer than 60 characters and a stored `title`
- WHEN its card is rendered
- THEN the card shows the title on one line with an ellipsis when truncated,
  the full title is exposed as the tooltip, and the 60-character preview of
  `original_text` is not shown

#### Scenario: Legacy card shows the derived title

- GIVEN an entry with `title: null` whose first line is `## Установка`
- WHEN its card is rendered
- THEN the card shows `Установка`

#### Scenario: Live status update

- GIVEN an entry whose card shows the synthesis stage line for `Обработка`
- WHEN an `entry_updated` event arrives with status `ready`
- THEN the stage line is replaced by a `Готово` badge and the duration appears
  without reloading the list

#### Scenario: Processing row shows elapsed time

- GIVEN an entry with status `processing`
- WHEN its card has been rendered for 42 seconds
- THEN the card shows «Синтез… 0:42» and the indeterminate progress line

#### Scenario: Pending row shows no timer

- GIVEN an entry with status `pending`
- WHEN its card is rendered
- THEN the card shows «В очереди» and no elapsed-time text

#### Scenario: Active cards omit the status badge

- GIVEN entries with status `pending` and `processing`
- WHEN their cards are rendered
- THEN neither card shows a status badge, and the stage line carries the status

#### Scenario: Error card omits the status badge

- GIVEN an entry whose synthesis failed, with or without a stored reason
- WHEN its card is rendered
- THEN the card is red, shows the failure text and no status badge

#### Scenario: Error without a stored reason shows a generic message

- GIVEN an entry with status `error` and `error_message` `null`
- WHEN its card is rendered
- THEN the card shows the localized generic failure message and «Повторить»

#### Scenario: Terminal status removes the progress line

- GIVEN a card showing the elapsed time for a `processing` entry
- WHEN `entry_updated` reports `ready`, `error` or `cancelled` for that entry
- THEN the progress line and the elapsed-time text disappear and the
  one-second interval stops; `Готово` and `Отменено` cards gain a badge, an
  `error` card does not

#### Scenario: Restart restarts the elapsed time

- GIVEN an entry that was `processing` when the application restarted
- WHEN the queue loads and renders its card
- THEN the elapsed time counts from 0 again, because the persisted entry
  carries no start timestamp

#### Scenario: The saving stage replaces the synthesis stage

- GIVEN a `processing` card showing «Синтез… 0:42»
- WHEN a `synthesis_progress` event with `stage: "saving"` arrives for that
  entry
- THEN the stage line reads «Сохранение… 0:42» and keeps counting the elapsed
  time from the start of the run

#### Scenario: The estimate appears once the stage is measured

- GIVEN a `processing` card whose line shows only the stage and the elapsed time
- WHEN a `synthesis_progress` event with a non-null `eta_sec` arrives
- THEN the line appends «осталось ~N мин», with `N` the estimate rounded to
  whole minutes and never below one

#### Scenario: A stale estimate does not survive into the next run

- GIVEN a card that showed an estimate for an entry that has since left
  `processing`
- WHEN the entry becomes `processing` again
- THEN the line reads the stage name and the elapsed time without an estimate
  until the new run reports one

### Requirement: Queue search

The system SHALL provide a search field above the queue that filters entries
by a case-insensitive substring match on any of the entry's `title`, `note` or
`original_text`. A match in any of the three fields SHALL keep the entry
visible; an entry that matches none SHALL be hidden. The `Ctrl+F` / `Cmd+F`
hotkey SHALL focus the search field, and `Escape` in the field SHALL clear the
query. When no entry matches, the system SHALL show "Ничего не найдено".

#### Scenario: Filtering entries

- GIVEN a non-empty queue and a search query
- WHEN the user types into the search field
- THEN entries matching any of `title`, `note` or `original_text` are shown;
  entries matching none are hidden

#### Scenario: Filtering entries by title

- GIVEN an entry whose title is `Введение в Rust` and whose `original_text` does not contain the query
- WHEN the user types `rust`
- THEN the entry is shown

#### Scenario: Filtering entries by note

- GIVEN an entry whose note is `про бенчмарки Wasm` and whose text does not contain the query
- WHEN the user types `бенчмарки`
- THEN the entry is shown

#### Scenario: Case-insensitive match across fields

- GIVEN entries whose title or note differs from the query only in letter case
- WHEN the user types the lower-case query
- THEN those entries are shown

### Requirement: Per-entry actions

Each queue item SHALL offer a Play action (enabled only for `ready` entries)
that invokes `play_entry`, and a right-click context menu with the items
"Воспроизвести", "Перегенерировать аудио" (disabled while `processing`),
"Отменить синтез" (enabled while `processing` or `pending` — a queued entry
may still be inside normalization — and disabled while its `cancel_synthesis`
call has not settled; it invokes `cancel_synthesis` without a confirmation
dialog, and cancellation is non-destructive: the entry ends `cancelled`, or
returns to `ready` with its previous audio when it still owns a recording, and
can be regenerated),
and
"Удалить". The currently playing entry SHALL be visually highlighted while
playback is active or paused; the highlight clears on stop or finish. When
the playing entry is scrolled out of view, the system SHALL show a
"К читаемому" button that selects the playing entry and scrolls it into view.

#### Scenario: Play from the queue

- GIVEN an entry with status `ready`
- WHEN the user clicks its Play button
- THEN `play_entry` is invoked and the entry is highlighted as playing

#### Scenario: Cancel a running synthesis from the menu

- GIVEN an entry with status `processing`
- WHEN the user opens its context menu and clicks "Отменить синтез"
- THEN `cancel_synthesis` is invoked for that entry

#### Scenario: Cancel a queued synthesis from the menu

- GIVEN an entry with status `pending` (a queued entry may still be inside
  normalization)
- WHEN the user opens its context menu and clicks "Отменить синтез"
- THEN `cancel_synthesis` is invoked for that entry

#### Scenario: Cancel item is unavailable outside the in-flight states

- GIVEN an entry whose status is neither `processing` nor `pending`
- WHEN the user opens its context menu
- THEN the "Отменить синтез" item is disabled

#### Scenario: Jump to playing entry

- GIVEN an entry is playing and the user scrolled it out of the viewport
- WHEN the user clicks "К читаемому"
- THEN the playing entry becomes selected and is scrolled into the center of
  the list

### Requirement: Entry deletion

The system SHALL ask for confirmation ("Удалить запись?") before deleting an
entry. The confirmation dialog SHALL be reachable from the context menu's
"Удалить" item and from the `Delete` key pressed while an entry is selected in
the queue; the dialog SHALL focus its confirm button («Удалить») on open, so
`Enter` confirms and `Escape` cancels. On confirmation the system SHALL invoke
`delete_entry`, remove the entry and its audio file, emit `entry_removed`, and
clear the selection if the deleted entry was selected.

#### Scenario: Delete with confirmation

- GIVEN an entry in the queue
- WHEN the user chooses "Удалить" and confirms the dialog
- THEN the entry disappears from the list and its audio file is removed

#### Scenario: Cancel deletion

- GIVEN the delete confirmation dialog is open
- WHEN the user clicks "Отмена"
- THEN the entry remains in the queue unchanged

#### Scenario: Delete key opens the confirmation dialog

- GIVEN an entry is selected in the queue
- WHEN the user presses `Delete`
- THEN the confirmation dialog "Удалить запись?" opens for that entry and no
  deletion happens until it is confirmed

#### Scenario: Enter confirms and Escape cancels the dialog

- GIVEN the delete confirmation dialog is open
- WHEN the user presses `Enter`
- THEN the deletion is confirmed, while `Escape` would have cancelled it and
  kept the entry

### Requirement: Resizable queue panel

The system SHALL let the user resize the queue navbar by dragging its right
border, clamping the width between 180 px and 70% of the window width.

#### Scenario: Drag to resize

- GIVEN the queue navbar at its default width
- WHEN the user drags the right border of the navbar
- THEN the navbar width follows the pointer, never going below 180 px or
  above 70% of the window width

### Requirement: Persisted failure reason

The system SHALL persist the latest synthesis failure reason in the entry's
`error_message` field exactly as the engine or pipeline reported it — no
parsing, translation, truncation or classification — and SHALL keep the field
`null` for entries whose last synthesis succeeded. Because the field lives in
the entry history, it SHALL survive an application restart; no transient
event is required to recover it. A regeneration attempt SHALL clear
`error_message` when it starts, so the UI can distinguish an in-flight retry
from the failure it replaces. A failed regeneration SHALL store the failure
reason while keeping the previous recording playable (see the Entry status
lifecycle requirement).

The reason SHALL be the text the failing component reported about itself. An
in-process engine builds a user-facing sentence that names it ("Ошибка синтеза
TeraTTS: …"), so no transport label SHALL be attached to it: the
`ttsd error [code]:` prefix belongs to the Python sidecar's wire payload and
would name a component the run never touched. A failure of the sidecar itself
SHALL keep that label and code, since its payload carries them and the code
distinguishes a missing voice from a crash.

#### Scenario: failure reason survives a restart

- GIVEN an entry whose synthesis failed with the engine message
  "модель не загружена"
- WHEN the application restarts and loads the queue
- THEN the entry still carries status `error` and `error_message`
  "модель не загружена"

#### Scenario: starting a regeneration clears the stored reason

- GIVEN an entry with status `error` or `ready` and `error_message` set
- WHEN `regenerate_entry` is invoked
- THEN the entry moves to `pending` with `error_message: null` and emits
  `entry_updated`

#### Scenario: a successful regeneration leaves no failure reason

- GIVEN an entry whose failed regeneration is retried
- WHEN the fresh synthesis reaches `ready`
- THEN `error_message` is `null`

#### Scenario: an in-process engine's failure carries no sidecar label

- GIVEN an in-process engine fails with "Ошибка синтеза TeraTTS: word count
  changed during preparation"
- WHEN the failure is stored in the entry
- THEN `error_message` is exactly "Ошибка синтеза TeraTTS: word count changed
  during preparation", without a `ttsd error [synthesis_failed]:` prefix

#### Scenario: a sidecar failure keeps its label and code

- GIVEN the `ttsd` sidecar fails with code `voice_not_installed` and message
  "voice xenia missing"
- WHEN the failure is stored in the entry
- THEN `error_message` is "ttsd error [voice_not_installed]: voice xenia
  missing", so the code survives for the UI

### Requirement: Inline synthesis cancel

A `pending` or `processing` queue card SHALL show an inline «Отменить»
action that is visible without hovering and invokes `cancel_synthesis` for
that entry exactly once per activation. The action SHALL be disabled while
its command is in flight. A rejected command SHALL surface the existing
localized red error notification. This action is in addition to the
"Отменить синтез" context-menu item, whose behavior is unchanged.

#### Scenario: Cancel a running synthesis from the card

- GIVEN an entry with status `processing`
- WHEN the user clicks its inline «Отменить» action
- THEN `cancel_synthesis` is invoked exactly once for that entry

#### Scenario: Cancel a queued synthesis from the card

- GIVEN an entry with status `pending`
- WHEN the user clicks its inline «Отменить» action
- THEN `cancel_synthesis` is invoked exactly once for that entry

#### Scenario: Cancel action is disabled while the command is in flight

- GIVEN a card showing the inline «Отменить» action
- WHEN its `cancel_synthesis` command has not settled yet
- THEN the action is disabled and a second click does not invoke the command
  again

#### Scenario: Cancel failure surfaces the localized toast

- GIVEN a card with a visible inline «Отменить» action
- WHEN `cancel_synthesis` rejects
- THEN the existing localized red error notification is shown and the action
  becomes enabled again

### Requirement: Important entries in the queue

Each queue card SHALL render a star toggle in the bottom-right corner of the
card, visually separated from the Play action in the top-right corner. The star
SHALL be dimmed while the card is not hovered or selected and the entry is not
important, and SHALL be filled when the entry's `important` flag is true. The
toggle SHALL carry `aria-pressed` with the flag state and a localized
accessible name («Пометить как важное» / «Снять пометку важного»). Activating
the star SHALL call `commands.setEntryImportant(entryId, !important)` without
selecting the card or starting playback; a rejected call SHALL surface the
localized red error notification. The star SHALL be available for every status,
including `pending` and `processing`.

The queue context menu SHALL include a toggling item labelled «Пометить как
важное» when the entry is not important and «Снять пометку важного» when it
is; activating it SHALL call the same `setEntryImportant` command.

When the `important_entries_on_top` setting is enabled, the queue SHALL render
a duplicated block of important entries above the rest of the list, under the
«Важное» caption and above a horizontal divider; the general list SHALL still
contain those entries (newest-first order unchanged). When the setting is
disabled, the block and the divider SHALL be omitted and only the star on the
card remains. Search filtering SHALL apply to the duplicated block the same way
as to the general list.

#### Scenario: Star marks the important state

- GIVEN a queue with an ordinary entry and an important entry
- WHEN their cards are rendered
- THEN the ordinary card's star has `aria-pressed="false"` and the important
  card's star has `aria-pressed="true"` and is filled

#### Scenario: Star click toggles the flag without playing

- GIVEN an ordinary entry card
- WHEN the user clicks the star
- THEN `setEntryImportant` is called with the entry id and `true`, and playback
  is not started

#### Scenario: Context menu toggles the flag

- GIVEN an ordinary entry's context menu is open
- WHEN the user clicks «Пометить как важное»
- THEN `setEntryImportant` is called with the entry id and `true`

#### Scenario: Context menu offers to unmark an important entry

- GIVEN an important entry's context menu is open
- WHEN the menu renders
- THEN it shows «Снять пометку важного» instead of «Пометить как важное»

#### Scenario: Important block duplicates the entries

- GIVEN the setting is enabled and the queue has one important and one ordinary entry
- WHEN the queue renders
- THEN the «Важное» block and the divider are shown, the important entry appears
  twice (in the block and in the general list), and the ordinary entry appears once

#### Scenario: Important block is omitted when the setting is off

- GIVEN `importantOnTop` is false and the queue has an important entry
- WHEN the queue renders
- THEN no «Важное» block or divider is shown and the important entry appears once
  with its star

#### Scenario: Toggle failure surfaces an error

- GIVEN `setEntryImportant` rejects
- WHEN the user clicks the star
- THEN a red error notification is shown
