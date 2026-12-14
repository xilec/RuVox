## Why

`parse_approx` accepts only a number or a range, and a number's reading takes the
prefix's genitive — the prefix is «около» and the count declines ("~30" → «около
тридцати»). Two kinds of construct fall outside that model:

- a date body is not a number, so the prefix is dropped and the "~" reaches the
  output: `~10.05.2026` reads «~десятое мая две тысячи двадцать шестого года»;
- a time or a dotted group is a number whose reading cannot be declined, so the
  genitive produces a case the phrase cannot form: `~12:30` reads «около
  двенадцать часов тридцать минут», `~0.5` reads «около ноль точка пять».

#464 records both.

## What Changes

- A date carries its own approximation prefix, so `~10.05.2026` reads «примерно
  десятое мая две тысячи двадцать шестого года».
- A prefix forces the genitive only when the reading has a numeral head; a time
  and a dotted group keep their own case and read «примерно» before it
  (`~12:30`, `~0.5`, `~10.05`).

## Non-goals

- A digit glued after a Latin letter run (`~3B5`) stays unclaimed: the numeric
  layer does not own that token shape.
- A fraction with a glued tilde (`~1/2`) still loses its span: the numeric layer
  claims it correctly, but a path-shaped span wins the resolution. Tracked
  separately.

## Capabilities

- `text-pipeline` (modified): the `Ranges and percentages` requirement states
  which constructs take the prefix's genitive and which keep their own case.

## Impact

- `tts-normalize` only: the approximation branch of `parse_plain` and the number
  and date readers.
- Closes #464.
