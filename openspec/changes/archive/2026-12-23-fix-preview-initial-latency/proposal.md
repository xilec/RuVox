## Why

Opening the normalization preview feels slow: even a short clipboard text takes
about a second before the right pane shows the normalized result. The backend
normalization itself is fast (~10-15 ms in a release build for a screenful of
text), and the perceived delay comes entirely from the frontend: the dialog's
normalization effect applies the 1 s edit debounce (`DEBOUNCE_MS = 1000`) to
every run of the effect, **including the very first request after the dialog
opens**. So every open waits a full second before `previewNormalize` is even
called, then shows the loader for another ~10-15 ms.

## What Changes

- The first `previewNormalize` request of each dialog open fires immediately,
  without waiting out the 1 s edit debounce.
- Re-opens of the same mounted dialog reset the "first request fired" flag, so
  every open gets the immediate initial preview.
- The 1 s debounce stays for every later re-normalization trigger: text edits,
  source-format changes, engine switches, and dictionary revisions. Typing
  during editing is still coalesced, exactly as before.
- The loading spinner still covers the request while it is in flight; the only
  difference is that the initial request starts at once instead of after 1 s.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the live-normalization requirement changes — the initial
  preview request on open is no longer debounced, while later re-normalization
  triggers keep the 1 s debounce.

## Impact

- `src/dialogs/PreviewDialog.tsx` — per-open "initial request already fired"
  ref, reset on open, and the effect branches on it.
- `src/dialogs/PreviewDialog.test.tsx` — three new unit tests.
- `openspec/specs/preview-dialog/spec.md` — the debounce requirement text and a
  scenario.
- `CHANGELOG.md` — a "Fixed" entry.
- No backend, IPC, storage, or TTS normalization changes.

## Non-goals

- Removing the debounce for typing or other live re-normalization — it stays at
  1000 ms.
- Measuring or changing the backend `preview_normalize` latency itself.
- Changing the preview dialog for the regeneration mode or the Add-flow gating.