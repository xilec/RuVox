## 1. Lock the target reading

- [x] 1.1 Corpus cases in `tts-normalize/tests/corpus/ranges_percentages.toml`: `4.5M токенов`, `1,5M токенов` and `.5M`.
- [x] 1.2 Run the corpus suite and record the drift before touching the layer.

## 2. Decimal letter run

- [x] 2.1 Add `Number::is_decimal` and claim a glued letter run in `parse_plain` and `parse_leading_dot`.
- [x] 2.2 Unit test in `tts-normalize/src/pipeline/tests.rs` covering dot, comma and leading-dot decimals with no ASCII alphanumeric left.
- [x] 2.3 Decimal range bounds share the glued run (`1.5–2.5M`, `1,5–2,5M`, `30–35.5M`); unit and corpus cases cover dot, comma and mixed bounds.

## 3. Validation wording

- [x] 3.1 Move the post-fix rule into a named mandatory section in `.agents/skills/normalization-audit/SKILL.md`.
- [x] 3.2 Strengthen the matching bullet in `ai/rules/conventions.md` and add the PR template checkbox.
- [x] 3.3 Point `systematic-debugging` step 6 at the mandatory normalization validation.
- [x] 3.4 Scope the validation wording to narrated text (native TeraTTS spans excepted) and remove the duplicated conventions bullet found by review.

## 4. Verify

- [x] 4.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green; `cargo fmt --check` and `cargo clippy --all-targets` clean.
- [x] 4.2 Re-run the audit on the full report source for the reported engine; no raw digit, Latin or out-of-alphabet character remains.
- [x] 4.3 Reviewer pass over the branch diff.
- [x] 4.4 After the range follow-up and review fixes, rerun tests, fmt, clippy and the full-source audit.

## 5. Wrap up

- [x] 5.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 5.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
