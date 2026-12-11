## 1. Implementation

- [x] 1.1 Replace the `3..=4` clamp in `gigaedge/src/acoustic/prosody.rs` with
  the fixed `speed` label `2`, bounded by `embedding_dims`.
- [x] 1.2 Keep `force_feature_label_dict` and `question_label_dict` overrides
  applied after the fixed value.
- [x] 1.3 Update the unit tests for the fixed value, the dimensions bound and
  both overrides.

## 2. Documentation

- [x] 2.1 Update the `gigaedge-engine` spec delta.
- [x] 2.2 Add the `[Unreleased]` CHANGELOG note.

## 3. Verification

- [x] 3.1 `cargo fmt --all -- --check`
- [x] 3.2 `cargo clippy -p gigaedge --all-targets -- -D warnings`
- [x] 3.3 `cargo test -p gigaedge --lib`
- [x] 3.4 Bundle-gated tempo suite on the two sample texts
- [ ] 3.5 Manual pass: listen to the two sample texts in the dev app
