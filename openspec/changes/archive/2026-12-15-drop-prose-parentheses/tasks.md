## 1. Regression coverage

- [x] 1.1 Add a Silero golden fixture proving prose parentheses are dropped at word boundaries.
- [x] 1.2 Update the Silero golden fixtures that previously pinned parentheses and regenerate their char maps.
- [x] 1.3 Add pipeline tests for `Drop` semantics (spaced and unspaced parentheses) and for `Keep`.

## 2. Text profile contract

- [x] 2.1 Add `Parentheses` and `TextProfile::parentheses` to `tts-contract`.
- [x] 2.2 Set `Drop` on both Silero profiles and `Keep` on TeraTTS, GigaEdge and the test-only native profile.
- [x] 2.3 Keep the profile drift and validation tests green.

## 3. Pipeline behavior

- [x] 3.1 Read `profile.parentheses` once per normalization run.
- [x] 3.2 Drop leftover prose parentheses as a word boundary only for a `Drop` profile, leaving code/URL/numeric parentheses to their own phases.

## 4. Specs and changelog

- [x] 4.1 Update the pipeline entry scenario and the engine text profile requirement.
- [x] 4.2 Add the parentheses requirement to the text-pipeline and tts-engine delta specs.
- [x] 4.3 Add an `[Unreleased]` changelog note.

## 5. Verification

- [x] 5.1 `cargo test` for `tts-contract`, `tts-normalize` and the `src-tauri` golden/profiling tests.
- [x] 5.2 Re-run the normalization audit on «Вызови getUserData() через API» for Silero and TeraTTS: Silero output has no parentheses and no unreadable character; TeraTTS keeps them.
- [x] 5.3 `cargo fmt --check`, `cargo clippy -p tts-normalize --all-targets` and `openspec validate --specs --strict` are clean.

## 6. Wrap up

- [x] 6.1 Archive the change and sync the delta specs into `openspec/specs/`.
- [ ] 6.2 Review the branch diff and report the checklist finding with the fix.
