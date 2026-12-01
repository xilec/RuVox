## 1. Specs

- [ ] 1.1 Add the `text-pipeline` MODIFIED delta: the leftover-symbol phase reads
  a lone `+` as «плюс», keeps a dictionary stress mark, and the
  no-stray-delimiters invariant covers `+`.
- [ ] 1.2 Add the `teratts-engine` MODIFIED delta: a `+`-only prepared token is
  filtered out of the alignment, and an unexplained mismatch degrades to "this
  chunk has no highlights".
- [ ] 1.3 Confirm both deltas repeat their requirement in full with every
  existing scenario name kept, so the archive replaces the requirement cleanly.

## 2. Implementation

- [ ] 2.1 `tts-normalize/src/pipeline/mod.rs`: rename `read_leftover_markup` to
  `read_leftover_symbols`, consume a whole run of `+`, read it through the
  `SYMBOLS` table, and keep a `+` that sits inside a word right before a Russian
  vowel.
- [ ] 2.2 `tts-normalize/src/dictionary/mod.rs`: make the stress-vowel predicate
  crate-visible so the pipeline and the dictionary share one rule.
- [ ] 2.3 `teratts/src/timestamps.rs`: drop prepared tokens made only of `+`
  before comparing the counts, and replace the mismatch error with a warning plus
  an empty word list for that chunk.
- [ ] 2.4 Add the pipeline regression tests (standalone plus, plus inside a word,
  dictionary stress mark, a run of pluses) and the engine tests (stray mark keeps
  the timeline, mismatch skips the timestamps, bundle-gated synthesis of a chunk
  with a literal plus).
- [ ] 2.5 Add the `[Unreleased]` CHANGELOG entry.

## 3. Validation

- [ ] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml`.
- [ ] 3.2 `cargo test --manifest-path teratts/Cargo.toml` (unit tier) and the
  bundle-gated suite with `TERATTS_BUNDLE` set.
- [ ] 3.3 `cargo fmt --check`, `cargo clippy --all-targets` for both crates.
- [ ] 3.4 Run the failing article's text through the pipeline and confirm no `+`
  survives, then narrate that entry in the app and confirm the recording lands.
- [ ] 3.5 `openspec validate fix-standalone-plus-synthesis --strict`, archive the
  change, `openspec validate --specs --strict`.
