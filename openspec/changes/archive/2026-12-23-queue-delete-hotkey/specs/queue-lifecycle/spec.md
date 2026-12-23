## MODIFIED Requirements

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
