## 1. Lock the regressions (red before the fix)

- [x] 1.1 Add corpus cases in `tts-normalize/tests/corpus/ranges_percentages.toml` for the reported readings: `~3B` → «около трёх би», `~30k` → «около тридцати кей», `~10–14 тыс. токенов` → «примерно от десяти до четырнадцати тысяч токенов», `~30–35k токенов` → «примерно от тридцати до тридцати пяти кей токенов», `10–14 тыс.` → «от десяти до четырнадцати тысяч».
- [x] 1.2 Add the guard cases that must not change: `46k` → «сорок шесть кей», `Qwen4-35B-A3B` → «квен четыре-тридцать пять би-эй три би», `~5 минут` → «около пяти минут`.
- [x] 1.3 Run the corpus suite and record the failing output of every new case before touching the layer.

## 2. Span model: a glued letter run

- [x] 2.1 Add `letters: Option<String>` to `Number` in `tts-normalize/src/pipeline/numeric/parse.rs`, with `is_plain_integer` returning `false` for it and `Number::default()` covering the field.
- [x] 2.2 Add a `letter_run` helper returning an ASCII Latin run at a position and its end; a digit or an underscore right after the run keeps the token whole.
- [x] 2.3 Thread a `Letters::{Denied, Allowed}` mode through `parse_plain`/`parse_at_digit`; a run is claimed only under `Allowed`, and the "letter after the number rejects the span" guard runs after the attempt.

## 3. Prefix claims a range

- [x] 3.1 `parse_approx` accepts `Body::Range` as well as `Body::Number`, storing the prefix in the range's left bound.
- [x] 3.2 `parse_at_digit` gains the `Letters` parameter; only `parse_approx` passes `Allowed`, so the letter run is only reachable under a prefix.
- [x] 3.3 Unit test in `parse.rs` for the prefix over a range and over a letter-suffixed number, plus the bare-token guards.

## 4. Readings

- [x] 4.1 `read_number` appends the letters' names through the shared `letter_name` table after the number reading.
- [x] 4.2 `read_range` renders the left bound's prefix once — «примерно от … до …» for `~`/`≈`, «плюс-минус от … до …» for `±` — and appends the right bound's letter run.
- [x] 4.3 `read_range` speaks a shared `TrailingKind::Scale` in the genitive plural, then the currency the trailing carries.

## 5. Verify

- [x] 5.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (1201 unit tests, corpus included, the new cases `locked`).
- [x] 5.2 Run the audit probe on the reported article: no `~`/`≈`/`±` and no raw digit bound survives; the four reported spots read «около трёх би», «около тридцати кей», «примерно от тридцати до тридцати пяти кей», «примерно от десяти до четырнадцати тысяч».
- [x] 5.3 `src-tauri` golden fixtures: the app crate cannot be built in the agent sandbox (no `dbus`/`cairo`/`webkit` dev packages). The fixture surface this change can move was checked by content — only `silero/tilde_approx` and `silero/tilde_approx_space` carry a prefix, both are plain numbers, and no fixture has a range with a scale word — so the readings there are unchanged by construction. The CI job runs the suite.
- [x] 5.4 `cargo fmt --check` and `cargo clippy -p tts-normalize --all-targets` clean.

## 6. Wrap up

- [x] 6.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 6.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
- [x] 6.3 Reviewer pass over the branch diff.
