## Context

`QueueItem` renders a Mantine `Badge` for every entry. Since the
`show-synthesis-progress` change, a `processing` card also renders the stage
line «Синтез… M:SS» with an inline cancel button, while a notification reports
the running synthesis. That design explicitly rejected removing the badge as
"the existing status contract"; the user has now reversed that decision for
the active states because the same information is shown three times and the
extra row makes the card taller during synthesis.

## Goals / Non-Goals

**Goals:**

- Hide the status badge on `pending` and `processing` cards, leaving the stage
  line as the single status cue there.
- Keep the badge on `ready`, `playing`, `error` and `cancelled` cards and in
  the viewer header.
- Pin both cases in component tests and update the user guide mockup.

**Non-Goals:**

- Removing i18n status keys or the shared status helpers: `STATUS_KEY` and
  `statusBadgeColor` are still used by terminal cards and the viewer header.
- Changing the stage line, the inline cancel action, notifications, or the
  backend status lifecycle.

## Decisions

**Guard the badge with a two-status check inside `QueueItem`.**
`entry.status === 'pending' || entry.status === 'processing'` skips the whole
row that currently holds the badge. For `processing` cards `duration_sec` is
absent, so this also removes the now-empty row and shortens the card; for
`pending` cards it removes the duplicate of «В очереди». The stage line stays
untouched and keeps its own render isolation.

*Alternatives considered:* removing the badge for every status (rejected —
terminal cards would lose their only status cue on the card); replacing the
badge with an icon-only variant (rejected — still duplicates the stage line);
dropping the stage line instead (rejected — it carries the elapsed time and
the cancel action).

**Expose the badge through `data-status-badge` for tests.**
The other card states already use `data-*` hooks (`data-synthesis-progress`,
`data-synthesis-elapsed`). The same hook on the badge lets a test assert both
the absence of the badge and the label of the badge that replaces the stage
line after completion, without depending on Mantine's DOM structure or on
notification text elsewhere in the page.

## Risks / Trade-offs

- [An active card no longer names its status explicitly] → the stage line
  («В очереди» / «Синтез… M:SS») states the same status in words, and the
  notification covers the running synthesis.
- [A stale badge could survive a status transition] → React re-renders the
  card from `entry_updated`; a test pins the active → terminal transition.

## Migration Plan

Pure frontend presentation change: no storage migration and no rollback
procedure beyond reverting the commit.

## Open Questions

(none)
