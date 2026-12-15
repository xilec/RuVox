## Why

Checking «Синхронный скроллинг» in the normalization preview dialog only arms the
scroll listeners: the panes stay at whatever positions they had until the user
scrolls again. If the right pane was scrolled while synchronization was off, the
two panes remain visibly out of step after the checkbox is checked.

## What Changes

- `preview-dialog` "Footer controls": checking «Синхронный скроллинг» immediately
  aligns the right pane to the left pane's relative scroll position, in addition
  to mirroring subsequent scrolls in both directions. The ping-pong guard is
  tracked by `syncedTopRef` (the existing mechanism), and the stale `syncingRef`
  mention is corrected.
- A new scenario pins the immediate alignment on enable.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the footer sync-scroll checkbox applies the left pane's
  relative position to the right pane as soon as it is checked.

## Impact

- Affected specs: `preview-dialog`.
- Affected code: `src/dialogs/PreviewDialog.tsx`, `src/dialogs/PreviewDialog.test.tsx`,
  `e2e/runner/preview-scroll.mjs`.
- User-visible: checking «Синхронный скроллинг» aligns the panes immediately
  instead of requiring an extra scroll; documented in `docs/user-guide.md` and
  `CHANGELOG.md`.

## Non-goals

- Changing the relative-position mirroring rule or the ping-pong guard.
- Changing the behavior of the checkbox while it is unchecked.
- Synchronizing scroll positions across a later re-normalization or pane refresh.
