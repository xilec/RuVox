## Context

`StorageService::load_history` calls `validate_entry_status` for every persisted
entry before inserting it into the in-memory map, then saves the history again
if any status was repaired. Today `processing` without audio becomes `pending`.
Nothing on startup registers a synthesis task for such an entry, so it stays in
the queue with no runner until the user cancels it manually.

The storage layer already has all the information needed to make the state
honest: a `processing` or `pending` entry has no runner after a restart, and an
entry without a usable recording has nothing to play. No new persisted field is
needed.

## Goals

- No entry remains `pending`/`processing` without a synthesis task after load.
- The user sees a concrete reason and can retry with the existing regenerate action.
- The repaired state and message survive the load-time save and later restarts.

## Decisions

### 1. Failure instead of auto-resume

Auto-resuming would synthesize entries the user may no longer expect and could
start a long batch on launch. Marking them as `error` is a single status change
with a message; regeneration is already wired as the retry action from the
queue card.

### 2. Both `pending` and `processing` are interrupted

An entry can be persisted as `pending` if the process died before the queue
runner switched it to `processing`. A `pending` entry without a recording has
no runner after a restart either, so both statuses are treated identically.
This is a deliberate simplification: there is no persisted marker that
distinguishes "just queued" from "was running".

### 3. Only entries without a usable recording

If `audio_path` names an existing file, the old rule stands: the entry is
`ready` (the completed recording is still valid). When the file is missing,
stale audio metadata is cleared first, then the interrupted-status rule applies.

`ready` without audio remains a repair case and resets to `pending`: it is an
inconsistent state, not a synthesis that died mid-flight, and the existing
tests pin that behavior.

Cache eviction deliberately writes `pending` with no audio. It now persists
«Запись удалена из кэша — перегенерируйте», and startup leaves such entries
alone: an explanatory message means the state is not an interrupted synthesis.
The same message is written when a missing audio file is repaired.

### 4. Message and persistence

The message «Синтез прерван при закрытии приложения» lives in one associated
constant on `StorageService`, used when setting the status and in tests.
`load_history` already re-saves when `validate_entry_status` returns `true`, so
the message is persisted without extra I/O.

## Risks

- A user who queued several entries just before closing the app sees them all as
  failed. They can regenerate each one; no text or dictionary state is lost.
- The message is Russian like all other `error_message` values today; the app
  has no localized error-message store yet.
