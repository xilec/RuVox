## 1. Lock the target reading

- [x] 1.1 Corpus case in `tts-normalize/tests/corpus/ranges_percentages.toml`: `30–35B токенов` → «от тридцати до тридцати пяти би токенов».
- [x] 1.2 Run the corpus suite and record the drift before touching the layer.

## 2. Span model

- [x] 2.1 The range branch of `parse_plain` claims a shared run when the prefix is present or when both bounds are plain integers.
- [x] 2.2 The prefix-less claim requires the run to end the token, so `4-35B-A3B` keeps the abbreviation layer (unit test).

## 3. Verify

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (1203 unit tests, corpus included).
- [x] 3.2 `cargo fmt --check` and `cargo clippy -p tts-normalize --all-targets` clean.
- [x] 3.3 `src-tauri` golden fixtures: the app crate cannot be built in the sandbox; no fixture carries a range with a letter run (checked by content), and the CI job runs the suite.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
- [x] 4.3 Reviewer pass over the branch diff.
