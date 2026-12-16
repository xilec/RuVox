## Why

A GigaEdge normalization report shows `4.5M` reaching the engine as
«4.пять эм»: the numeric layer declines the token because of the glued `M`,
the alphanumeric phase then matches only `5M`, and `4.` stays in the text.
The digit is outside the engine alphabet, so the preview blocks the whole
article on the first unreadable character. The same partial capture happens
with a comma decimal (`1,5M` → «1,пять эм»), with a leading-dot decimal
(`.5M` → «ноль точка пятьM», with the Latin `M` glued to the word), and in a
range whose bounds are decimals (`1.5–2.5M` leaves the left bound as raw
digits).

This is the second unreadable character in the same source text as the
`~$5` fix. The preview reports only the first one, so a fix that only clears
the reported character can leave the next blocker hidden until a fresh report.

## What Changes

- The numeric span layer claims a decimal with a glued Latin letter run (dot,
  comma or leading-dot decimal) as one span and reads it like the same decimal
  followed by a space: `4.5M` → «четыре точка пять эм», `1,5M` → «полтора эм»,
  `.5M` → «ноль точка пять эм». A range whose bounds are plain integers or
  decimals shares one run and reads both bounds plus the letters' names once:
  `1.5–2.5M токенов` → «от полутора до двух с половиной эм токенов».
- The Russian-register rule for constructs carrying a letter run is unchanged.
- The post-fix validation rule in the normalization-audit skill and
  `ai/rules/conventions.md` becomes a mandatory full-text pass: the reported
  character is only the first blocker, so the fixed normalized text is scanned
  until no unreadable character remains for the engine in the report.

## Non-goals

- `M`/`B` keep their letter names; no million/billion scale meaning is added.
- A letter run continued by a digit (`4.5M2`) keeps the abbreviation layer.
- A decimal inside an identifier-like token (`Qwen4.5M`) is not changed here.
- No engine alphabet or preview code changes.

## Capabilities

- `text-pipeline` (modified): the `Ranges and percentages` requirement gains
  the decimal-with-letter-run reading for single numbers and ranges.

## Impact

- `tts-normalize`: numeric span parser (`parse_plain`, including the range
  branch, and `parse_leading_dot`), unit tests and corpus cases.
- Rule docs: normalization-audit skill, `ai/rules/conventions.md`, the PR
  template.
- The reported source text normalizes without a raw digit or Latin letter for
  GigaEdge after the fix.
