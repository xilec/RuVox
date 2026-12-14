## 1. Lock the target readings

- [x] 1.1 Corpus cases: `~10.05.2026` → «примерно десятое мая две тысячи двадцать шестого года», `~12:30` → «примерно двенадцать часов тридцать минут», `~10.05` → «примерно десять точка ноль пять».
- [x] 1.2 Record the drift before the change: the symbol survived over the date, and the time and dotted group took a genitive the phrase cannot form.

## 2. Span model

- [x] 2.1 `Date` carries `approx`, and `parse_approx` sets it for a date body.
- [x] 2.2 `read_date` renders «примерно» / «плюс-минус» before the date.
- [x] 2.3 `read_number` forces the genitive only for a declinable number (no time, no leading dot, no dot groups) and reads «примерно» otherwise.

## 3. Verify

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (1202 unit tests, corpus included).
- [x] 3.2 `cargo fmt --check` and `cargo clippy -p tts-normalize --all-targets` clean.
- [x] 3.3 `src-tauri` golden fixtures: the app crate cannot be built in the sandbox; no fixture carries an approximated date, time or dotted group (checked by content), and the CI job runs the suite.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
- [x] 4.3 Reviewer pass over the branch diff.
- [x] 4.4 The two remaining shapes (`~3B5`, a glued `~1/2`) recorded as non-goals and carried to a follow-up issue.
