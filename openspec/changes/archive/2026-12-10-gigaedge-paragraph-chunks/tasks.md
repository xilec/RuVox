# Tasks

- [x] 1.1 Add `text::split_paragraph_chunks` with blank-line paragraphs, the
  700-code-point and 650-marked-symbol budgets, sentence/word cuts and the
  500 ms pause.
- [x] 1.2 Preserve paragraph breaks through `format`, collapse a CRLF pair into
  one newline, and turn newlines into spaces only for the acoustic frontend.
- [x] 1.3 Make `Engine` synthesize paragraph chunks and set noise scales to 0/0.
- [x] 1.4 Update `profile::CHUNK.limit` to 700 and the profile test.
- [x] 1.5 Add unit tests for short paragraphs, over-long paragraphs, long words,
  paragraph isolation, punctuation-only text and preserved breaks.
- [x] 1.6 Add bundle-gated tests for the paragraph pause, a >700-character
  paragraph, a punctuation-heavy paragraph, a CRLF soft wrap and bit-identical
  repeat synthesis.
- [x] 2.1 Update the GigaEdge engine spec through this change.
- [x] 2.2 Add the `[Unreleased]` CHANGELOG note and the project-memory note.
- [x] 3.1 Run `cargo test -p gigaedge` with `GIGAEDGE_BUNDLE` and
  `ORT_DYLIB_PATH`, plus `cargo fmt --check` and `cargo clippy -p gigaedge
  --all-targets -- -D warnings`.
- [x] 3.2 Run the 10-text paragraph survey on the fixed engine and compare the
  WAVs with the experiment baseline.
