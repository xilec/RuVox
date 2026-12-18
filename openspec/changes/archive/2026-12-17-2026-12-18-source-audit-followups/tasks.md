## 1. Lock the target reading

- [x] 1.1 Add unit tests for accented Latin narration (including NFD and `İstanbul`) and the native `ProseLatin` annotation.
- [x] 1.2 Add corpus cases for accented Latin, a bare `%`, and a Cyrillic hyphenated year.
- [x] 1.3 Confirm the new tests fail before the fix and lock the exact readings.
- [x] 1.4 Add a GigaEdge golden fixture covering accented Latin, `%`, `а1`, and the Cyrillic hyphen-year.

## 2. Implement the three owners

- [x] 2.1 Compose the English word scan to NFC, match Unicode Latin letters and combining marks, fold diacritics/ligatures, and make `transliterate_simple` character-aware.
- [x] 2.2 Read a leftover `%` when units are expanded; keep it for native units.
- [x] 2.3 Allow a numeric start after a Cyrillic letter-hyphen while keeping the Latin/underscore guard.
- [x] 2.4 Claim accented Latin letter-digit tokens on both routes without disturbing the ASCII camelCase rule; annotate them as `CodeIdentifier` on the native route.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (unit and corpus).
- [x] 3.2 App golden and span-invariant tests green.
- [x] 3.3 `cargo fmt --check` and clippy for `tts-normalize` clean.
- [x] 3.4 Full-source re-audit on the original report text: GigaEdge has no digit, Latin letter or out-of-alphabet character; Silero Native and Piper have no digit or Latin letter.
- [x] 3.5 Reviewer pass over the branch diff (re-run after the review fixes).

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` notes.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
