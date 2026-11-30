## Why

Reason-less `error` entries used to be the one case where the badge was kept
after badge removal. A generic failure message is a better status cue: it fits
the same red failure block as ordinary errors and keeps the badge rule uniform.

## What Changes

- An `error` entry with `error_message === null` renders the red failure block
  with the localized generic message «Ошибка синтеза» and the «Повторить»
  action; no status badge.
- Entries with a stored reason keep the verbatim reason; playable entries keep
  the amber regeneration note.
- The badge is limited to `ready`, `playing` and `cancelled`; RU/EN catalogs get
  the generic key, tests and docs are updated.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui`: queue item badges exclude all error entries; the failure requirement
  defines the generic message for missing reasons.
- `queue-lifecycle`: the queue list rendering requirement records the same
  error presentation.

## Impact

- Affected code: `src/components/QueueList.tsx`, `src/i18n/ru.ts`,
  `src/i18n/en.ts`, `src/components/QueueList.progress.test.tsx`, docs and
  CHANGELOG.
- No IPC or storage changes.
- User-visible: legacy failed entries show a red block with a generic message
  instead of a status badge.

## Non-goals

- Backfilling reasons into stored entries or changing synthesis error writes.
- Changing the verbatim rendering of stored reasons or the retry flow.
