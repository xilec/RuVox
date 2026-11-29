## Why

A queue card in `processing` currently repeats the same fact three times: the
status badge «Обработка», the stage line «Синтез… M:SS» with its cancel action,
and the synthesis notification. The badge adds a row to the card exactly while
synthesis is running, which is when the user cares most about a compact queue.

## What Changes

- Queue cards in `pending` and `processing` no longer render the status badge:
  the existing stage line («В очереди» / «Синтез… M:SS») already states the
  status, and the notification covers the running synthesis.
- Cards in terminal states (`ready`, `playing`, `error`, `cancelled`) keep their
  color-coded badge with the Russian label — there the badge is the only status
  cue on the card.
- The viewer header keeps its status badge unchanged.
- Component tests pin the absence of the badge for active states and its
  presence for terminal states; the user guide's queue mockup is updated.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui`: the queue item requirement no longer mandates a status badge for
  `pending`/`processing` entries.
- `queue-lifecycle`: the queue list rendering requirement scopes the status
  badge to terminal statuses, with the stage line carrying the status for
  active ones.

## Impact

- Affected code: `src/components/QueueList.tsx`,
  `src/components/QueueList.progress.test.tsx`, `docs/user-guide.md`.
- No IPC, storage or backend changes; no i18n keys added or removed.
- User-visible: active queue cards become shorter and stop repeating status
  information already shown by the stage line and the notification.

## Non-goals

- Removing the badge from the viewer header or from terminal-status cards.
- Changing the stage line, the inline cancel action, or the notification text.
- Adding a new compact badge variant or a tooltip explaining the hidden status.
