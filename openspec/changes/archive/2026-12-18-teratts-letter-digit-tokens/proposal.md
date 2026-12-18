## Why

TeraTTSv2 reads Latin prose and identifiers natively, but its model alphabet has
no digits, so its profile expands digits (`digits: Expanded`). A letter-digit
token under the `Native` route still survived untouched: `Taylor C602` kept
`602` in the normalized text, the preview reported `6` as unreadable, and the
reported article could not be synthesized. The same gap leaves every
digit-bearing token (`p95`, `Qwen4`, `Wav2Vec2`, `getUserData2`, `UTF-8`,
`b7cd7a19`, `1а`) unexpanded on TeraTTS.

## What Changes

- When a profile expands digits, a token mixing letters and digits SHALL be
  narrated even when its Latin prose or identifier route is `Native`; its
  reading SHALL match the `Narrate` route, so no ASCII digit or Latin letter of
  such a token survives.
- Digit-bearing identifiers owned by the identifier phase (`Wav2Vec2`,
  `getUserData2`, `UTF-8`, `GLM-5`, `b7cd7a19`) SHALL be narrated when digits
  are expanded even on a `Native` identifier route. Pure Latin words and
  digit-free identifiers SHALL keep their native text and annotation.
- A profile that leaves digits `Native` keeps the existing Native-route
  behavior: the token survives verbatim and carries a code-identifier span.
- Regression coverage: unit tests for the TeraTTS profile combination, an
  updated expectation for native tokens that used to leak digits, and a TeraTTS
  golden fixture with the reported line.

## Capabilities

### New Capabilities

### Modified Capabilities

- `text-pipeline`: letter-digit tokens and the fragment route must expand
  digit-bearing tokens when the profile expands digits, regardless of a
  `Native` Latin route; `Native` routes leave only digit-free fragments
  verbatim.

## Non-goals

- Reading fenced code blocks left `Native` by a profile route; `code_block` is a
  separate explicit route and the reported token is in prose.
- Changing engine profiles, alphabets, or pure Latin prose/identifiers without
  digits.
- Adding digits to the TeraTTSv2 model alphabet.

## Impact

- `tts-normalize`: identifier and English phases, unit tests.
- `src-tauri`: TeraTTS golden fixture for the reported line.
- `CHANGELOG.md`: `[Unreleased]` note.
- No API, profile, or engine-alphabet change.
