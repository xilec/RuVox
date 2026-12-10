## 1. Shared year-word tokenizer

- [x] 1.1 Add the `YearWord` enum (eight full forms, `г.`, `гг.`) with
      `from_token`, `is_range_word` and `follows_date` to
      `tts-normalize/src/pipeline/numeric/parse.rs`.
- [x] 1.2 Add `year_word_at(text, pos)`: skip the `next_token` whitespace set,
      read the token, match exact first and then with the glued-punctuation set
      stripped; return the form and the end of the word (not the punctuation).
- [x] 1.3 Unit-test the tokenizer on `год`, `год.`, `года,`, `году)`, `год**`,
      `г.`, `годы.`, `годовой.`, a newline before the word and a
      punctuation-only token.

## 2. Wire the five lookup sites

- [x] 2.1 `read_year` reads the form through `year_word_at`; the `с/со/от … по/до`
      frame keeps `next_token`.
- [x] 2.2 `read_suffix`'s `AmbiguousM` arm uses the shared tokenizer.
- [x] 2.3 `year_word_case` becomes an exhaustive match on `YearWord`.
- [x] 2.4 `consume_optional_year_word`, `parse_range_trailing` and
      `year_plural_after` use the shared tokenizer and its subsets.

## 3. Locks

- [x] 3.1 Add numerics unit tests for sentence-final, comma, closing-paren,
      Markdown, written-date and dash-range year words (including the reported
      paragraph).
- [x] 3.2 Add locked corpus cases for those shapes in
      `tts-normalize/tests/corpus/dates.toml`.
- [x] 3.3 Flip the 199 `target` corpus cases to `locked` and update the corpus
      README/harness note that the #343 targets are armed.
- [x] 3.4 Add the golden fixture
      `src-tauri/tests/fixtures/pipeline/silero/year_word_punctuation.*` from
      the reported paragraph (input, expected, char_map).
- [x] 3.5 Add a `CHANGELOG.md` `[Unreleased]` Fixed line for the year reading.

## 4. Validation

- [x] 4.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (unit +
      locked corpus; `--ignored corpus_target_rate` has no targets left).
- [x] 4.2 `cargo fmt --check` and `cargo clippy --manifest-path
      tts-normalize/Cargo.toml --all-targets -- -D warnings` green.
- [x] 4.3 Release-mode normalization benchmark on the year-heavy and mixed
      samples shows no regression versus `origin/main` (record the numbers in
      `design.md`).
- [x] 4.4 `openspec validate fix-year-word-punctuation` passes.
- [ ] 4.5 Archive the change and commit the synced spec (autonomous per the
      branch workflow).
