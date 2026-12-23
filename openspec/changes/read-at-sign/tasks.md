## 1. Lock the target reading

- [x] 1.1 Run the normalization audit on the reported source text and confirm
  the `@` candidate.
- [x] 1.2 Add the unit test `a_lone_at_sign_is_spoken` for the GigaEdge,
  Silero Native and TeraTTS profiles and confirm it fails before the fix.

## 2. Implement the leftover-symbol reading

- [x] 2.1 Add `@` to the early-return guard of `read_leftover_symbols`.
- [x] 2.2 Add `@` to the `readable` set so the shared `SYMBOLS` table reads it
  as «собака» per sign with padding.
- [x] 2.3 Add the GigaEdge golden fixture `at_sign_mention` from the reported
  sentence.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green.
- [x] 3.2 `cargo test --manifest-path src-tauri/Cargo.toml --test golden
  --test span_invariants` green (default profile set).
- [x] 3.3 `cargo fmt --all -- --check` and `cargo clippy --manifest-path
  tts-normalize/Cargo.toml --all-targets --all-features --no-deps -- -D
  warnings` clean.
- [x] 3.4 Full-source re-audit with `norm-audit.sh`: no candidate left for
  GigaEdge, Silero Native, Piper or TeraTTS.
- [ ] 3.5 Reviewer pass over the branch diff.

## 4. Wrap up

- [x] 4.1 Add the `[Unreleased]` note to `CHANGELOG.md`.
- [ ] 4.2 Archive the change and sync the delta into
  `openspec/specs/text-pipeline/spec.md`.
