## 1. Lock the target reading

- [x] 1.1 Add the regression unit test for the reported GigaEdge line and the mixed-token shapes (`1а`, `2б`, `10в`, `2ГИС`, `а1`).
- [x] 1.2 Add the corpus case `cardinals/cyrillic-letter-digit-token` and confirm the drift before the fix.
- [x] 1.3 Add the GigaEdge golden fixture input with the reported line.

## 2. Cyrillic mixed-token reading

- [x] 2.1 Extend `re_mixed_alnum` with Russian Cyrillic letter-digit alternatives.
- [x] 2.2 Keep Cyrillic letter runs as written in `mixed_alnum_reading`; read digit runs through the number normalizer.
- [x] 2.3 Cover the Native route: the token stays unchanged and gets code-identifier spans.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (unit and corpus).
- [x] 3.2 GigaEdge golden fixture generated from the fixed pipeline and green.
- [x] 3.3 `cargo fmt --check` and clippy for `tts-normalize` clean.
- [x] 3.4 Full-source GigaEdge audit on the original report text: no digit, Latin letter, or out-of-alphabet character in the narrated output.
- [ ] 3.5 Reviewer pass over the branch diff.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [ ] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
