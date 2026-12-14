## 1. Lock the target reading

- [x] 1.1 Corpus case: `~1/2` → «около одной второй».
- [x] 1.2 Record the drift before the change: «~ один слэш два», claimed by the path phase.

## 2. Path regex

- [x] 2.1 `re_path` accepts a tilde only as `~/` or `~\`.
- [x] 2.2 `~/.config/settings.json` keeps its reading (corpus and the `inline_code_path` golden fixture pin it).

## 3. Verify

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (1203 unit tests, corpus included).
- [x] 3.2 `cargo fmt --check` and `cargo clippy -p tts-normalize --all-targets` clean.
- [x] 3.3 `src-tauri` golden fixtures: the app crate cannot be built in the sandbox; `inline_code_path` still matches a `~/` root by regex inspection, and the CI job runs the suite.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
- [x] 4.3 Reviewer pass over the branch diff.
