## 1. Regression cases

- [x] 1.1 Corpus cases for unsupported slash ratios and a slash chain (`23/28`, `13/22/24`).
- [x] 1.2 Corpus and unit cases for a slash after a Cyrillic word and a sentence-ending period.
- [x] 1.3 Corpus and unit cases for letter-leading hex hashes (`b7cd7a19`, `d29bf20`, `b87685eac8e2`) and for inline-code hashes (`d29bf20`, the full session token).
- [x] 1.4 Run the corpus before the fix and record the six drifted readings.

## 2. Slash ratios

- [x] 2.1 Keep simple fractions on the existing branch only when there is one slash group.
- [x] 2.2 Read every slash side with the cardinal register when no simple fraction exists, joining with «слэш».
- [x] 2.3 Keep trailing percent/unit/currency/scale agreement and the table fallback above the cardinal range.

## 3. Path boundary

- [x] 3.1 Skip a path match whose preceding character is a Unicode word character (`is_alphanumeric()` or `_`).
- [x] 3.2 Split trailing sentence punctuation before `normalize_filepath` and keep it in the output.
- [x] 3.3 Confirm rooted paths with and without extensions keep their reading.

## 4. Commit hashes

- [x] 4.1 Add one `is_commit_hash` predicate and a hash regex.
- [x] 4.2 Run a dedicated commit-hash phase before alphanumeric abbreviations and identifiers on the narrated route.
- [x] 4.3 Honor a user-dictionary override and leave the Native identifier route and its span unchanged.

## 5. Verification

- [x] 5.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (1205 unit tests, 371 locked corpus cases).
- [x] 5.2 Re-run the normalization audit on the original source text with the fixed probe and all profiles; confirm the accepted rows read as expected and no new misreading appears.
- [x] 5.3 `cargo fmt --check` and `cargo clippy -p tts-normalize --all-targets` clean.
- [x] 5.4 `src-tauri` golden fixtures and the new OpenSpec change validation.

## 6. Process rule

- [x] 6.1 Require the post-fix audit re-run in `ai/rules/conventions.md`.
- [x] 6.2 Repeat the requirement in `.agents/skills/normalization-audit/SKILL.md`.

## 7. Wrap up

- [x] 7.1 `CHANGELOG.md` `[Unreleased]` notes.
- [x] 7.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
- [ ] 7.3 Reviewer pass over the branch diff.
