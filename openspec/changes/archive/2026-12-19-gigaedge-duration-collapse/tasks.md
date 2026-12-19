## 1. Lock the failure

- [x] 1.1 Reproduce the reported paragraph on the shipped bundle and measure the collapsed rate (about 15 vowels/s, one frame per symbol).
- [x] 1.2 Add the reported raw paragraph as a tempo fixture and a bundle-gated regression test.

## 2. Duration recovery

- [x] 2.1 Detect collapsed `w_ceil` output (at least 16 symbols, average below 2.0 frames per position).
- [x] 2.2 Retry `full_text` with `bert_emb` scaled from 0.9 down to 0.0; reuse `text_emb`, keep the first non-collapsed attempt, otherwise the best average, and log a warning.
- [x] 2.3 Leave the original call and output untouched for normal chunks; add unit tests for the collapse predicate.

## 3. Validation

- [x] 3.1 `cargo test -p gigaedge --lib` green.
- [x] 3.2 `GIGAEDGE_BUNDLE=... cargo test -p gigaedge --test tempo` green.
- [x] 3.3 `cargo fmt --check` and `cargo clippy --all-targets -p gigaedge` clean.
- [x] 3.4 Reviewer pass over the branch diff.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/gigaedge-engine/spec.md`.
