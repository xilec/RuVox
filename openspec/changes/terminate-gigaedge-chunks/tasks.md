## 1. Implementation

- [x] 1.1 Add `ends_with_sentence_mark` and terminate every chunk in
  `stream_phrase` before the stresser and the model.
- [x] 1.2 Keep the appended mark out of the word source ranges.
- [x] 1.3 Add unit tests for the terminal-mark check.

## 2. Documentation

- [x] 2.1 Update the `gigaedge-engine` spec delta.
- [x] 2.2 Add the `[Unreleased]` CHANGELOG note.

## 3. Verification

- [x] 3.1 `cargo fmt --all -- --check`
- [x] 3.2 `cargo clippy -p gigaedge --all-targets -- -D warnings`
- [x] 3.3 `cargo test -p gigaedge --lib`
- [x] 3.4 Bundle-gated `termination` test (fails without the fix: 299 vs
  502 ms, ratio 0.60)
- [x] 3.5 Bundle-gated `tempo` suite
- [ ] 3.6 Manual pass: listen to the two sample texts in the dev app
