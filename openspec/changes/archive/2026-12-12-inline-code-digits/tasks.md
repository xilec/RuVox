## 1. Split the mixed part

- [x] 1.1 Extract the per-part chain into `read_part`/`read_word` without
      changing behaviour for digits-only, dictionary, table, curated, all-caps
      and plain-word shapes.
- [x] 1.2 Add `read_mixed_part`: letter runs through `read_word`, digit runs
      through `number_to_russian` (digit-by-digit beyond `u64`), a dot between
      two digits as «точка», other punctuation dropped, another script passed
      through.
- [x] 1.3 Consult the code-word table and the curated English list before the
      split so `mp3` keeps «эм пэ три».

## 2. Tests and docs

- [x] 2.1 Unit tests: `foo1;` → «фу один», `v0.7.0`, `f34168f`, `utf8`.
- [x] 2.2 Pipeline test: `v0.7.0`, `f34168f` and `utf8` in backticks.
- [x] 2.3 Confirm the #441 report text normalizes with no ASCII digit left.
- [x] 2.4 `openspec validate inline-code-digits --strict`.
- [x] 2.5 Archive the change and commit the synced spec.
