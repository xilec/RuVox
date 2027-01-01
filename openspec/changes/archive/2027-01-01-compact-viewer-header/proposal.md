## Why

The viewer header takes three rows above the reading area (title, note
affordance, metadata row with the controls), and its metadata row repeats the
queue card's «Готово» status. A compact metadata chip in the title line keeps
the entry identity and engine visible while the header returns to two rows.

## What Changes

- Move the entry metadata into a compact chip at the right end of the title
  line: the chip shows the engine (or «не озвучено») and, only while the entry
  is not ready, the localized status; activating it opens a popover with the
  date added and the voice.
- Stop showing the `ready` status («Готово») in the header; non-ready statuses
  stay visible in the chip.
- Put the note area («Добавить заметку», the note or the note editor) and the
  viewer controls (format switch, reading width and scale) on the same second
  header row, with the controls at the right end and wrapping below on narrow
  panes.
- Update the affected specs, unit and e2e tests, and the user guide.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-display`: the viewer entry header requirement changes its layout and
  metadata presentation (chip plus popover, hidden ready status, shared
  note/controls row).
- `ui`: the reading-controls requirement names the header's metadata row; the
  controls now live in the header's controls row.

## Non-goals

- No changes to queue card badges, entry data, IPC commands or storage.
- No changes to title/note editing behavior or the note clamp/expand logic.
- No redesign of the viewer controls themselves or of reading typography.

## Impact

- `src/components/EntryHeader.tsx` and `EntryHeader.module.css`
- `src/i18n/ru.ts`, `src/i18n/en.ts`
- `src/components/EntryHeader.test.tsx`, `TextViewer.header.test.tsx`,
  `e2e/runner/use-cases.mjs`
- `docs/user-guide.md`, `CHANGELOG.md`
- OpenSpec specs `text-display` and `ui`
