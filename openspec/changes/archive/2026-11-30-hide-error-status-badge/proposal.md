## Why

An `error` card already states its status three ways: the red card tone, the
localized failure text «Ошибка синтеза: …», and the «ОШИБКА» badge. The failure
block is already the tallest part of the card, so the badge adds a row of
purely duplicate information.

## What Changes

- Queue cards in `error` no longer render the status badge. The red treatment
  and the failure text carry the status.
- Badges remain on `ready`, `playing` and `cancelled` cards and in the viewer
  header; `pending`/`processing` stay badge-free as before.
- Component tests pin the error card's badge absence and the remaining badge
  states; the user guide, docs index and the earlier CHANGELOG note are updated.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui`: the queue item requirement scopes the status badge to `ready`,
  `playing` and `cancelled` entries.
- `queue-lifecycle`: the queue list rendering requirement records that error
  cards omit the badge because the failure block already names the status.

## Impact

- Affected code: `src/components/QueueList.tsx`,
  `src/components/QueueList.progress.test.tsx`, `docs/user-guide.md`,
  `docs/index.md`, `CHANGELOG.md`.
- No IPC, storage or backend changes; no i18n keys added or removed.
- User-visible: failed cards become shorter and repeat the failure less.

## Non-goals

- Changing the failure block, its localized text, the retry action or the red
  card treatment.
- Removing the badge from `ready`, `playing`, `cancelled` or the viewer header.
- Changing `pending`/`processing` behavior established by the previous change.
