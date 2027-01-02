## 1. Lock the target readings

- [x] 1.1 Add numeric unit tests for marker classification (version context, date nouns/year words/prepositions, conflicts, bare triple), structural tails (`7.3.11.2`, `7.3.11-rc1`, `7.3.11.rc1`, `15.01.2024abc`) and the glued year word (`31.12.2024г.`).
- [x] 1.2 Add corpus cases and a golden pipeline fixture for the reported kernel-version sentence, the neutral fallback, a marker-confirmed two-digit-year date, the structural tails and the glued year word.
- [x] 1.3 Confirm the new tests fail before the fix.

## 2. Implement the classifier and structural guards

- [x] 2.1 Add a marker classifier module for ambiguous dotted triples with a bounded, clause-aware word window.
- [x] 2.2 Consult the classifier in the date parser for dotted `DD.MM.YY` triples only and fall through to the dotted version reading otherwise.
- [x] 2.3 Reject date claims followed by another dot group, a pre-release suffix or a non-year alphanumeric continuation, keeping a glued year word.
- [x] 2.4 Keep four-digit-year dotted dates and dash/slash dates unchanged.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green.
- [x] 3.2 `cargo clippy --manifest-path tts-normalize/Cargo.toml --all-targets --all-features --no-deps -- -D warnings` clean.
- [x] 3.3 App golden and span-invariant tests green.
- [x] 3.4 Full-source normalization audit for the reported sentence (TeraTTS and Silero) has no raw digit or Latin leak.
- [x] 3.5 `pnpm dlx @fission-ai/openspec@1.6.0 validate` passes; reviewer pass over the branch diff.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [ ] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
