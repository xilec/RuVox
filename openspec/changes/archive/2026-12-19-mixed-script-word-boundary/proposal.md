## Why

A GigaEdge normalization report leaves `Export` (starting at `E`, U+0045) in
the normalized line `2. Четыре типичных исхода этого столкновенияExport to
Sheets`. The source glues a Latin word to a Cyrillic one; Unicode `\b` treats
both scripts as word characters, so every boundary-checked scan skips the Latin
run and the preview blocks synthesis on a character GigaEdge cannot read. The
surrounding English words (`to Sheets`) are already read correctly, so only the
glued run survives.

## What Changes

- A transition between a Latin letter run (including accented Latin letters
  and attached combining marks) and a Cyrillic run (including combining marks
  and extended Cyrillic letters) SHALL be a word boundary. Before the token
  phases, the pipeline SHALL insert one space
  between the runs, so the existing identifier, dictionary,
  alphanumeric-abbreviation and English phases see the Latin run as their own
  token on every profile.
- The script-boundary phase SHALL run after fenced code blocks, inline code,
  URLs, emails, IPs and paths are consumed, and before the numeric span phase,
  so a fragment owned by an earlier phase is never split.
- The separated Latin run SHALL follow the effective prose route: narrated to
  Cyrillic on a Russian-only profile, kept in Latin with a prose-Latin span on
  a `Native` profile. Cyrillic text SHALL NOT be rewritten.
- Regression coverage: a unit test for the reported line, glued identifiers,
  accented Latin, inline code and entities, and decomposed/extended Cyrillic;
  a GigaEdge golden fixture for the reported line; and a clean full-source
  audit for GigaEdge.

## Capabilities

### New Capabilities

### Modified Capabilities

- `text-pipeline`: the fixed phase order and the shared-block ownership gain
  the script-boundary separator, and a new requirement defines the Latin/Cyrillic
  word boundary and its reading on both prose routes.

## Non-goals

- Transliterating or reading other scripts, changing engine profiles or
  alphabets, or changing the preview's unreadable-character gate.
- Splitting scripts inside URLs, emails, IPs, file paths, inline code or
  fenced code blocks; those phases already own and consume the fragment.
- Changing how adjacent digits are read (`Export2`, `IPv6`, `1а`); the inserted
  boundary only lets the existing mixed-token phases see the token.
- Translating English words; only the boundary and the existing readings
  change.

## Impact

- `tts-normalize`: pipeline phase order, script-boundary helper, unit tests.
- `src-tauri/tests/fixtures/pipeline/gigaedge`: golden fixture for the reported
  line.
- `CHANGELOG.md`: `[Unreleased]` note.
- No API, profile, engine or frontend change.
