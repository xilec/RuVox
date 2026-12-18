## 1. Lock the target reading

- [x] 1.1 Add the TeraTTS regression test for the reported line `Taylor C602` and digit-bearing token shapes (pre-fix failure reproduced with `normdump`).
- [x] 1.2 Add the TeraTTS golden fixture input for the reported line.

## 2. Pipeline fix

- [x] 2.1 Run the identifier patterns on a `Native` identifier route when digits are expanded, replacing only digit-bearing matches and recording native spans after replacement.
- [x] 2.2 Read mixed letter-digit and accented-alnum tokens in the English phase on a `Native` prose route when digits are expanded; leave pure Latin words native.
- [x] 2.3 Keep the `digits: Native` native-route behavior unchanged.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green.
- [x] 3.2 TeraTTS golden fixture and span invariants green.
- [x] 3.3 `cargo fmt --check` and clippy for `tts-normalize` clean.
- [x] 3.4 Post-fix readability audit on the reported line with the TeraTTS indexer and profile; no digit or out-of-alphabet character in the text the engine receives.
- [x] 3.5 Reviewer pass over the branch diff.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
