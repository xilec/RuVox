## Why

A range whose right bound carries a Latin letter run is read only when an
approximation prefix precedes it (`~30–35B`). Without the prefix the whole token
falls back to the abbreviation layer, which reads the digits one by one and
never gives the left bound a word: `30–35B токенов` reaches the engine as
«30-тридцать пять би токенов», so the listener hears "thirty" three times and a
number that was never spoken.

#463 tracks this: the `k` half of the class was fixed by the thousand-scale
change (#467), which claims the run for a range of plain bounds; every other
letter run still needs the same treatment.

## What Changes

- A range of plain integer bounds claims a shared Latin letter run without an
  approximation prefix, so both bounds are read and the letters' names are
  spoken once: `30–35B токенов` → «от тридцати до тридцати пяти би токенов».
- A compound token whose run a dash continues (`4-35B-A3B`) stays with the
  abbreviation layer, so a model or part number is not cut into a range.

## Non-goals

- A single digit+letter token without a prefix (`45B`, `Qwen4-35B-A3B`) keeps its
  current reading.
- `M`/`B` as million/billion are not given scale meanings here.

## Capabilities

- `text-pipeline` (modified): the `Ranges and percentages` requirement extends
  the shared letter run to a prefix-less range.

## Impact

- `tts-normalize` only: the range branch of `parse_plain`.
- `30–35B`-shaped tokens change their reading from raw digits to a spoken range.
- Closes #463.
