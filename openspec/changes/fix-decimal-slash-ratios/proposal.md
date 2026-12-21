## Why

A normalization report from GigaEdge points at the character `6` at line 10 of
the source text:

- Лучшие публичные числа: EAP-IG — средний лидер MIB; MDAS — SOTA RAVEL (60,1/65,6); Matryoshka — 5 из 8 метрик SAEBench.

The pipeline reads the left decimal `60,1`, speaks the slash, then leaves `65`
raw and reads only the final `6` as a standalone number: GigaEdge receives
`шестьдесят целых одна десятая слэш 65,шесть` and drops the digits because its
alphabet has none. A full-source audit of the same report finds the same shape
on every tight decimal ratio (`56,5/57,3`, `48,6/46,8`, `39,5/39,1`,
`52,2/49,8`, `0,8/0,4`) and one more raw digit in `A/1`.

The parser consumes a comma fraction after a slash group, so `1/65,6` loses its
slash and reads as `1.6`; and the numeric layer refuses any digit after a slash,
although no later phase owns a bare digit there unless the slash closes an
all-caps abbreviation (`HTTP/2`).

## What Changes

- A slash ratio SHALL accept decimal sides. A comma decimal side keeps its
  natural reading, a dot decimal side keeps the technical register (a dot
  decimal with a scale keeps its natural-fraction reading), and the
  sides are joined with «слэш»; `60,1/65,6` reads «шестьдесят целых одна
  десятая слэш шестьдесят пять целых шесть десятых» and `1/65,6` keeps its
  denominator. Simple fractions stay unchanged.
- The numeric layer SHALL read a digit after a prose slash unless the slash
  closes an all-caps abbreviation token (`HTTP/2`, `HTTP/1.1`) owned by the
  abbreviation phase, so `A/1` and `foo/2` no longer leave raw digits; dotted
  versions (`HTTP/1.1`, `HTTP2.0`, `IPv6.1`) read whole instead of leaking a raw tail.
- Regression coverage: numeric unit tests, corpus cases, GigaEdge golden
  fixtures, and a full-source re-audit of the original report.

## Non-goals

- Changing the English-context rule: a standalone `A/1` in an English-only
  sentence still reads the number in English.
- Reading slash-separated Latin paths or URLs as numbers; URLs and paths keep
  their existing phases.
- Changing engine alphabets or profiles.

## Capabilities

- `text-pipeline` (modified): decimal slash ratios, digits after prose
  slashes, and dotted abbreviation versions.

## Impact

- `tts-normalize`: numeric parser/reader, slash digit-start guard, abbreviation
  reader, unit and corpus tests, and GigaEdge golden fixtures.
- `CHANGELOG.md`: `[Unreleased]` note.
- Full-source audit of the original report.
