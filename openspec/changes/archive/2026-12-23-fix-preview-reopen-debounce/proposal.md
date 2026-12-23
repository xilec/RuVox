## Why

Re-opening the normalization preview with different clipboard text still waited
out the edit debounce. Copying a text, opening the dialog, cancelling, copying
*a different* text and opening again sent the **previous** text immediately and
the new one ~1 s later behind the debounce — so the pane flashed the wrong
result before correcting itself.

The cause is a stale read, not the flag: the normalization effect derived its
request source from the `editedText` state mirror, while the open effect
mirrored the `text` prop into that mirror one commit later. On a re-open the
parent updates `text` and `opened` in the same batch, so the effect ran with the
previous clipboard text in hand.

The edit debounce of 1000 ms is also heavier than the interaction needs: with
backend normalization at ~10-15 ms for a screenful of text, a quarter of a
second already coalesces typing without the pane visibly lagging.

## What Changes

- The first `previewNormalize` request of an open derives its source from the
  `text` prop (the edited buffer only while the dialog is in edit mode), so a
  re-open always previews the text it was opened with.
- The `editedText` mirror is no longer refreshed on every open; it is seeded
  when the user enters edit mode, which is the only moment it matters. This
  also removes the extra commit that used to re-enter the effect and fire a
  duplicate request for the text just sent.
- The edit debounce drops from 1000 ms to 300 ms. Later re-normalization
  triggers (edits, format/engine switches, dictionary revisions) stay debounced.
- The initial request of an open keeps firing immediately, as before.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the live-normalization requirement changes — the debounce
  is 300 ms instead of 1000 ms, and the first request of an open reads the
  current text prop rather than the edited-text mirror.

## Impact

- `src/dialogs/PreviewDialog.tsx` — `DEBOUNCE_MS` value, the effect's source
  derivation and dependency list, and `handleEdit` seeding the edit buffer.
- `src/dialogs/PreviewDialog.test.tsx` — the debounce-polling budget, a
  re-open-with-new-text regression test and a loading-state test.
- `openspec/specs/preview-dialog/spec.md` — the debounce requirement text and
  its scenarios.
- `CHANGELOG.md` — a "Fixed" entry.
- No backend, IPC, storage, or TTS normalization changes.

## Non-goals

- Removing the debounce for typing entirely — it stays, at 300 ms.
- Measuring or changing the backend `preview_normalize` latency itself.
- Changing the preview dialog for the regeneration mode or the Add-flow gating.