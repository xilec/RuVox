## 1. Implementation

- [x] Set `DEBOUNCE_MS` to 300 in `src/dialogs/PreviewDialog.tsx`.
- [x] Derive the normalization effect's source from the `text` prop outside edit
      mode (`editMode ? editedText : text`) and add `editMode`/`text` to its deps.
- [x] Drop the per-open `setEditedText(text)` mirror from the open effect and seed
      the buffer in `handleEdit` instead.
- [x] Update the comments that stated the old 1 s figure.

## 2. Tests

- [x] Regression test: a re-open carrying different text fires once, immediately,
      with the new text.
- [x] Regression test: the loading state settles after such a re-open (the spinner
      must not stay on).
- [x] Keep the edit-debounce test green at the new duration.

## 3. Docs

- [x] CHANGELOG `[Unreleased]` → Fixed entry.
- [x] Delta spec for `preview-dialog`; sync on archive.

## 4. Manual pass

- [x] Browser run of the reported scenario: open → cancel → copy different text →
      open. One immediate request with the new text, no duplicate, spinner clears.
- [x] Edit mode: textarea seeded with the current text, typing debounced.