## Why

With Silero Native active, the canonical text «Вызови getUserData() через API»
normalizes to «Вызови гет юзер дата() через эй пи ай». The readability probe
then reports `(` (U+0028) as unreadable because the Silero model alphabet has no
parentheses, and the preview dialog disables «Синтезировать» — although
parentheses are ordinary prose punctuation and the documented conversion already
omits them (`getUserData()` → «гет юзер дата»). TeraTTS and GigaEdge alphabets
do carry parentheses, so the pipeline must know which behavior each engine
needs instead of assuming every frontend handles ASCII punctuation.

## What Changes

- Add `parentheses: Parentheses` (`Keep` or `Drop`) to `TextProfile`. The
  Silero sidecar and native profiles declare `Drop`; TeraTTS, GigaEdge and the
  test-only native profile declare `Keep`.
- The normalization pipeline drops prose parentheses as a word boundary for a
  `Drop` profile: one space when a neighboring character needs one, no duplicate
  space next to existing whitespace. `Keep` profiles leave them untouched.
- Parentheses inside URLs, numeric spans, inline code and code blocks keep the
  reading their own phase gives them; code narration still speaks them as
  «открывающая скобка» / «закрывающая скобка».
- Update the text pipeline and engine contract specs, unit tests and golden
  fixtures, and add a `[Unreleased]` changelog note.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `text-pipeline`: the profile contract gains the parentheses policy; the
  reference-profile normalization example drops parentheses; prose parentheses
  become a word boundary for profiles that declare it.
- `tts-engine`: the text-profile contract gains `parentheses: Parentheses`, and
  the readability probe no longer reports a parenthesis for such a profile.

## Non-goals

- Do not narrate parentheses as words in prose.
- Do not change TeraTTS, GigaEdge or the test-only native profile output, and do
  not change code-block, inline-code, URL or numeric parentheses handling.
- Do not change the engine frontends or the readability probe contract itself.

## Impact

- `tts-contract`: new `Parentheses` enum and `TextProfile::parentheses`.
- `tts-normalize`: profile-derived leftover-symbol behavior and tests.
- `silero-native`, `teratts`, `gigaedge`, `src-tauri`: profile initializers.
- `src-tauri/tests/fixtures/pipeline`: Silero golden fixtures updated plus one
  new regression fixture.
- `openspec/specs` and `CHANGELOG.md`.
