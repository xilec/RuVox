## Why

History entries carry a UUID (`EntryId`) that names their audio file,
timestamps file and export name, and is the only stable key to reference a
single entry — in `history.json`, in logs, or in a bug report. The key is
never surfaced in the UI: to cite an entry during debugging the user has to
dig it out of `history.json` on disk or from a DOM attribute. The recording
parameters dialog is the natural place for it, since it already reports the
entry's generation snapshot.

## What Changes

- The recording parameters dialog shows a «ID записи» row with the entry's
  UUID and a copy button («Копировать») that puts the full UUID on the
  clipboard; copy failures surface as the standard error notification.
- The row renders for every entry the dialog can open (snapshot or legacy),
  placed after «Номер генерации».
- The user guide's parameters-dialog bullet mentions the entry id row.

## Capabilities

### New Capabilities

### Modified Capabilities

- `ui`: the recording parameters dialog requirement gains the entry-id row
  with copy action.

## Impact

- `src/dialogs/GenerationParamsDialog.tsx` — new row plus copy handler.
- `src/i18n/ru.ts`, `src/i18n/en.ts` — new message keys.
- `src/dialogs/GenerationParamsDialog.test.tsx` — row and copy tests.
- `docs/user-guide.md`, `CHANGELOG.md` — user-facing notes.
- No backend, storage or IPC changes: the id already travels in `TextEntry`.