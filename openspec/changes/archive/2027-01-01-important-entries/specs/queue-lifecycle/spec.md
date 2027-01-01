## ADDED Requirements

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
