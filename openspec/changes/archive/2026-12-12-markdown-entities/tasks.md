## 1. Entities

- [x] 1.1 Decode HTML entities before the content phases: named forms to their
      reading, numeric forms to the letter name, digit word or punctuation mark
      the character encodes, an unknown entity dropped.
- [x] 1.2 Speak a surviving `&` as «амперсанд» from the shared symbol table, so
      an encoded and a literal ampersand read the same.
- [x] 1.3 Read a symbol inside an inline-code span from the same table, so
      `` `&` `` and `` `|` `` name their characters instead of passing them
      through.

## 2. Backslashes and paths

- [x] 2.1 Recognize a drive-prefixed Windows path in the prose path regex and
      widen `is_filesystem_path`, so the path phase reads it whole and the
      inline-code route reads it the same way.
- [x] 2.2 Drop a backslash that survived the escape, path and math passes as a
      word boundary; keep `%` for the native percentage reading.

## 3. Verification

- [x] 3.1 Extend the GigaEdge alphabet matrix with entities, a Windows path and
      a stray backslash.
- [x] 3.2 Pin the readings: encoded equals literal ampersand, numeric entities,
      unknown entity, Windows path, stray backslash.
- [x] 3.3 `cargo test -p tts-normalize`, clippy `-D warnings`, `cargo fmt
      --check`.
- [x] 3.4 `openspec validate markdown-entities --strict`.
