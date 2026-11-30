## Why

When the application exits in the middle of synthesis, the entry is persisted
as `processing` (or as `pending` if it had not started yet). On the next launch
`validate_statuses` rewinds it to `pending`, but no synthesis task is created
for it — the task lived only in the process that died. The card keeps showing
«В очереди» forever and only «Отменить» is actionable.

Leaving an entry in a state with no owner is worse than failing it: the user
cannot tell a hang from a queue that will never run. Marking those entries as
failed with an explicit reason is cheap, needs no new persisted marker, and
does not start synthesizing recordings the user no longer expects after a
restart. Regeneration remains available as the retry action.

## What Changes

- On history load, an entry with status `pending` or `processing` and no usable
  stored recording becomes `error` with the message «Синтез прерван при закрытии
  приложения». The corrected status and message are persisted immediately.
- An interrupted recording whose file is missing is treated the same way after
  its stale audio metadata is cleared.
- `ready` entries without audio keep the existing reset to `pending` (that is
  an inconsistent-state repair, not an interrupted synthesis).
- No auto-resume: the user regenerates the entry explicitly.

Out of scope: distinguishing a freshly queued `pending` entry from one that was
already running at crash time. Both are treated as interrupted on load because
neither has a runner after a restart.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `queue-lifecycle`: status validation on startup turns ownerless queued /
  running entries into `error` with a persisted message.

## Impact

- `src-tauri/src/storage/service.rs` — `validate_entry_status` and its tests.
- `openspec/specs/queue-lifecycle/spec.md` — startup recovery requirement.
- `CHANGELOG.md` — `[Unreleased]` Fixed entry.
