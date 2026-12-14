## 1. Lock the target readings

- [x] 1.1 Add corpus cases in `tts-normalize/tests/corpus/ranges_percentages.toml`: `30k подписчиков` → «тридцать тысяч подписчиков», `1k` → «тысяча», `30–35k токенов` → «от тридцати до тридцати пяти тысяч токенов», `4K видео` → «четыре кей видео» (guard).
- [x] 1.2 Update the cases that pinned the letter name: `46k` → «сорок шесть тысяч», `~30k токенов` → «около тридцати тысяч токенов», `~30–35k токенов` → «примерно от тридцати до тридцати пяти тысяч токенов».
- [x] 1.3 Run the corpus suite and record the drift before touching the layer.

## 2. Span model

- [x] 2.1 Add `scale_run` in `tts-normalize/src/pipeline/numeric/parse.rs`: one lower-case `k`, not continued by a letter, a digit or an underscore.
- [x] 2.2 Claim it in `parse_plain` for a plain integer and in the range branch for the right bound, before any letter run, as `TrailingKind::Scale(Scale::Thousand)`.
- [x] 2.3 A digit glued after the run keeps the token whole (unit test).

## 3. Verify

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (1202 unit tests, corpus included).
- [x] 3.2 `cargo fmt --check` and `cargo clippy -p tts-normalize --all-targets` clean.
- [x] 3.3 `src-tauri` golden fixtures: the app crate cannot be built in the sandbox; no fixture carries a `k`-suffixed count (checked by content), and the CI job runs the suite.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
- [x] 4.3 Reviewer pass over the branch diff.
