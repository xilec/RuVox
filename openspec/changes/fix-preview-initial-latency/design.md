## Context

`PreviewDialog` runs its normalization in a single `useEffect` whose every
execution schedules `commands.previewNormalize` inside a
`window.setTimeout(..., DEBOUNCE_MS)` with `DEBOUNCE_MS = 1000`. The debounce
exists to coalesce typing in edit mode, but the effect fires on every
dependency change — first render included. There is no "is this the first
request of the open" concept anywhere, so the dialog always waits 1 s before
its first request even fires. Measurements: backend `preview_normalize` on a
screenful of Russian technical text completes in ~10-15 ms in release
(`normdump`); the same open measured in the running webview shows the right
pane appearing ~1.02-1.09 s after the Add click — i.e. the debounce timer is
the entire gap.

## Goals / Non-Goals

**Goals:**

- Fire the first `previewNormalize` of each open immediately (same tick as the
  effect runs, no 1 s delay).
- Keep the 1 s coalescing debounce for every later re-normalization
  (edits, format/engine switches, dictionary revisions).
- Minimal, testable diff: a ref + a branch in the existing effect.

**Non-Goals:**

- Changing the debounce delay.
- Changing backend normalization, the loader UI, or the regeneration mode.

## Design

Introduce `initialPreviewStartedRef` (`useRef(false)`). The per-open reset
effect (the one that already resets geometry/state on `opened`) sets it back
to `false`, so each open of the same mounted component gets a fresh
"first request" budget.

In the normalization effect:

1. Compute `firstForOpen = !initialPreviewStartedRef.current` and immediately
   set the ref to `true`.
2. Extract the request into a local `run()` closure (it already carries the
   `stale` guard for out-of-order responses).
3. If `firstForOpen`, call `run()` synchronously and return a cleanup that only
   marks `stale`. No timer is scheduled.
4. Otherwise schedule `window.setTimeout(run, DEBOUNCE_MS)` exactly as today,
   with the same cleanup that clears the timer and marks `stale`.

The `stale` guard still protects both branches: a slow first request is
invalidated by a later edit's cleanup exactly like today.

### Chosen alternative

A ref + branch inside the existing effect was chosen over:

- *Splitting into two effects (initial vs. live)* — duplicating the request,
  error and loading handling invites drift; the branch keeps one code path.
- *Removing the debounce entirely* — defeats the typing coalescing purpose and
  would change the spec contract.
- *A `useEffect` on `opened` that calls preview once* — two sources of truth
  for "what text is under consideration" (edit mode, format extraction, engine
  switches all feed the main effect); the branch keeps the existing single
  source.

## Testing

- Unit tests (jsdom, real timers):
  - opening renders and the first `previewNormalize` call happens immediately
    (before any timer elapses);
  - closing and reopening the same mounted dialog fires the next first request
    immediately too;
  - after the initial request, an edit through the preview textarea does not
    fire a second request until the 1 s debounce elapses.
- `pnpm typecheck`, `pnpm lint`, full `pnpm test:unit` green.
- OpenSpec spec validation for the change.
- A live measurement in the running webview (release-style frontend) is
  reported as evidence: the open-to-normalized delay drops from ~1.02-1.09 s
  to ~15-40 ms.