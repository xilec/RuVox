## 1. Emphasis normalizer

- [x] 1.1 Add `tts-normalize/src/pipeline/normalizers/emphasis.rs`: scan maximal
      `*`/`_` runs, classify them with CommonMark flanking, pair the nearest
      unmatched opener from a per-character stack within a paragraph.
- [x] 1.2 Replace a matched pair through `TrackedText::replace_byte_ranges`, with
      a space when the neighbour is alphanumeric and an empty string otherwise.
- [x] 1.3 Refuse to pair an unspaced run between two word characters with a digit
      on one side, so `2*3*4` and `x**2` keep their operator reading.
- [x] 1.4 Let a pair cross a line break only when neither run is ambiguous; a
      blank line always splits the scope.
- [x] 1.5 Register the module in `normalizers/mod.rs` and call it first in
      `process_markdown_tracked`.

## 2. Bullets and leftovers

- [x] 2.1 Strip a `*`/`+` bullet marker at a line start with `re_md_bullet`;
      keep `-` out of the pattern and document why.
- [x] 2.2 Teach `read_leftover_symbols` to drop a surviving `_` as a word
      boundary, with a space only between two non-whitespace characters.
- [x] 2.3 Read a surviving `*` from the shared `SYMBOLS` table only when it is an
      unspaced run between two word characters with a digit on one side, and drop
      it as a word boundary otherwise. The neighbours come from
      `mapping.original`, because the digit phases run before this one.
- [x] 2.4 Extend the leftover fast path with `*` and `_`.

## 3. Tests and fixtures

- [x] 3.1 Unit-test the normalizer's rules: bold, italic, bold-italic, nested
      pairs, intraword pairs, punctuation around a pair, a soft wrap, a blank
      line, snake_case, a dunder, `2*3`, `x**2`, `**kwargs`, a glob, a bullet, an
      unpaired opener and the ambiguity rule across lines.
- [x] 3.2 Test that a stripped pair keeps a consistent character mapping and that
      the inserted space maps back to the removed markers.
- [x] 3.3 Add end-to-end cases in `tts-normalize/src/pipeline/tests.rs`
      (`**1. Пункт**` → «первое:Пункт», `* пункт` → «пункт», `2*3`,
      `get_user_data`, `слово**склейка**слово`) and extend the cross-profile
      markup invariant with `*`/`_` inputs.
- [x] 3.4 Update the two bolded year cases in
      `tts-normalize/tests/corpus/dates.toml` to the stripped reading.
- [x] 3.5 Add the golden fixture
      `src-tauri/tests/fixtures/pipeline/markdown_emphasis.*` (flat: the same
      text under `silero` and `native_en`) with a generated `char_map`.
- [x] 3.6 Update `teratts/shell_redirect` — its expectation and `char_map` pinned
      a literal `*` from `/home/*/.ssh` in the engine text.
- [x] 3.7 Add a `CHANGELOG.md` `[Unreleased]` line.

## 4. Validation

- [x] 4.1 `cargo test -p tts-normalize` green (unit + locked corpus).
- [x] 4.2 `cargo test -p ruvox-tauri -p gigaedge -p tts-contract -p tts-engine`
      green (golden fixtures included).
- [x] 4.3 `cargo fmt --all` and `cargo clippy -p tts-normalize --all-targets --
      -D warnings` clean.
- [x] 4.4 Probe the reported text and the case matrix through the GigaEdge
      profile: no `*`/`_` reaches the engine, `2*3` still reads «умножить».
- [x] 4.5 `openspec validate markdown-emphasis --strict` passes.
- [x] 4.6 Archive the change and commit the synced spec (autonomous per the
      branch workflow).
