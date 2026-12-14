## Why

A lower-case `k` glued to a count (`30k`, `46k`, `~30k`) is the usual prose
spelling of "thousand", but the pipeline reads it as a letter name: «тридцать
кей», «сорок шесть кей». The abbreviation layer has no way to know that the
letter is a scale, and the numeric layer never sees the token at all — a
digit+letter token deliberately stays with that layer, which is right for
`Qwen4-35B-A3B` and wrong here.

The reported case (`активны ~3B`, then `~30k токенов` during the audit of the
same fix) shows the cost: the meaning of the number is spoken, its magnitude is
not. A Russian reader hears «около тридцати кей» instead of «около тридцати
тысяч».

## What Changes

- The numeric span layer claims a bare lower-case `k` right after a plain
  integer as the thousand scale, with or without an approximation prefix, and
  for a range whose right bound carries it (`30–35k`).
- The scale reuses the existing `TrailingKind::Scale` reading, so the noun is
  declined by the count: «тридцать тысяч», «1k» → «тысяча», «46k» → «сорок
  шесть тысяч», «~30–35k» → «примерно от тридцати до тридцати пяти тысяч».
- An upper-case `K` keeps the letter name, because it names a resolution
  standard (`4K` → «четыре кей»). Every other letter run stays with the
  abbreviation layer, as before.

## Non-goals

- `k` on a decimal (`3.5k`), inside an identifier (`30kb`) or glued to another
  digit (`30k2`) keeps its current reading.
- Other scale letters (`M`, `B`) keep their letter names; they are ambiguous in
  prose (`3B` is a billion in English, but also a model's parameter count) and
  need their own decision.

## Capabilities

- `text-pipeline` (modified): the `Ranges and percentages` requirement gains the
  thousand-scale rule and its scenarios.

## Impact

- `tts-normalize` only: `parse.rs` (span model) and the existing scale reading;
  no profile, route or engine change.
- A behavior change for existing output: `46k` used to read «сорок шесть кей»
  and now reads «сорок шесть тысяч».
