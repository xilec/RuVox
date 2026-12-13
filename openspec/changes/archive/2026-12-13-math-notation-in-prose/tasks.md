## 1. Bars

- [x] 1.1 Read a surviving `|` as a word boundary in the leftover-symbol phase (and run that phase when a bar is present)
- [x] 1.2 Unit-test `|х|` and `ти, |ти|)`

## 2. Numbers before Greek letters

- [x] 2.1 Exempt a Greek letter from the "digit glued to a letter" guard in `parse_number`
- [x] 2.2 Unit-test `2π`, `[0, 2π)`

## 3. Fixtures and validation

- [x] 3.1 Regenerate `teratts/shell_redirect` (the shell pipe is a boundary now)
- [x] 3.2 Golden fixtures pass
- [x] 3.3 The pasted math page from report `2026-12-13T14-05-06` leaves no character outside the GigaEdge alphabet
