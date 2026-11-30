## Why

The previous change hid the badge on `error` cards because the red failure
block states the status. That block is rendered only when `error_message` is
set; a legacy entry with `status: "error"` and no stored reason would then have
no status cue at all, and the `ui` spec still requires such cards to render as
before.

## What Changes

- Keep the status badge for `error` entries whose `error_message` is `null`.
  Those entries have neither the red failure block nor a stage line, so the
  badge is their only status cue.
- `error` entries with a stored failure reason stay badge-free, as do
  `pending`/`processing` entries.
- Tests pin both error variants; the queue specs and user docs are updated.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui`: the queue item requirement distinguishes the two error variants and
  preserves the badge for the reason-less one.
- `queue-lifecycle`: the queue list rendering requirement records the same
  fallback in the card-scope rule.

## Impact

- Affected code: `src/components/QueueList.tsx`,
  `src/components/QueueList.progress.test.tsx`, `docs/user-guide.md`,
  `docs/index.md`, `openspec/specs/ui/spec.md`.
- No IPC or storage changes; the fallback reads the already-loaded
  `error_message` field.
- User-visible: legacy failed entries without a reason keep their «Ошибка»
  badge.

## Non-goals

- Restoring the badge for errors that have a stored failure reason.
- Changing the failure block, its text, or any other status presentation.
