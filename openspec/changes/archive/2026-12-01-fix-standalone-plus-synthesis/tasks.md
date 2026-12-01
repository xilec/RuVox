## 1. Specs

- [x] 1.1 Add the `text-pipeline` MODIFIED delta: the leftover-symbol phase reads
  a lone `+` as «плюс», keeps a dictionary stress mark, and the
  no-stray-delimiters invariant covers `+`.
- [x] 1.2 Add the `teratts-engine` MODIFIED delta: a `+`-only prepared token is
  filtered out of the alignment, and an unexplained mismatch degrades to "this
  chunk has no highlights".
- [x] 1.3 Confirm both deltas repeat their requirement in full with every
  existing scenario name kept, so the archive replaces the requirement cleanly.

## 2. Implementation

- [x] 2.1 `tts-normalize/src/pipeline/mod.rs`: rename `read_leftover_markup` to
  `read_leftover_symbols`, consume a whole run of `+`, read it through the
  `SYMBOLS` table, and keep only the mark a dictionary reading carries.
- [x] 2.2 `tts-normalize/src/dictionary/mod.rs`: `carries_stress_mark` answers
  "is this token a stressed reading?", so the pipeline resolves the exception
  against the dictionary instead of guessing from the letters around the plus.
- [x] 2.3 `teratts/src/timestamps.rs`: drop prepared tokens made only of `+`
  before comparing the counts, and replace the mismatch error with a warning plus
  an empty word list for that chunk.
- [x] 2.4 Add the pipeline regression tests (standalone plus, plus inside a word,
  dictionary stress mark, a mark-shaped plus without an entry, a run of pluses),
  the `standalone_plus` golden fixture with its char map, and the engine tests
  (stray mark keeps the timeline, mismatch skips the timestamps, bundle-gated
  synthesis of a chunk with a literal plus).
- [x] 2.5 Add the `[Unreleased]` CHANGELOG entry.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml`.
- [x] 3.2 `cargo test --manifest-path teratts/Cargo.toml` (unit tier) and the
  bundle-gated suite with `TERATTS_BUNDLE` set.
- [x] 3.3 `cargo fmt --check`, `cargo clippy --all-targets` for both crates.
- [x] 3.4 Run the failing article's text through the pipeline and confirm no `+`
  survives (10 354 chars, zero pluses), then synthesize that exact text with the
  bundle: 356.5 s of audio in 11.2 s, 859 words, no guard failure.
- [x] 3.5 `openspec validate fix-standalone-plus-synthesis --strict`, archive the
  change, `openspec validate --specs --strict`.
