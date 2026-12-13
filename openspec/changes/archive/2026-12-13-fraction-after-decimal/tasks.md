## 1. Predicate

- [x] 1.1 `number_ends_at` reports a plain integer only (a `.` or `,` separator disqualifies)
- [x] 1.2 Unit-test `12,5`, `a12,5`, `3.`, `1e3` next to the existing cases

## 2. Behavior

- [x] 2.1 Pipeline test `12,5½` → «двенадцать с половиной одна вторая», no U+00BD
- [x] 2.2 The pinned readings `3½`, `a3½`, `½` stay

## 3. Validation

- [x] 3.1 Golden fixtures pass
- [x] 3.2 The math page from report `2026-12-13T14-05-06` still leaves no character outside the GigaEdge alphabet
