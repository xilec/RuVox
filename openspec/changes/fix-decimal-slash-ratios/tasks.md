## 1. Lock the target readings

- [x] 1.1 Add numeric unit tests for decimal slash ratios (`60,1/65,6`, `56,5/57,3`, `1/65,6`, `60.1/65.6`).
- [x] 1.2 Add corpus cases for decimal ratios, `A/1` and `foo/2` in Russian context.
- [x] 1.3 Confirm the new tests fail before the fix.

## 2. Implement the ratio and slash-digit owners

- [x] 2.1 Store decimal tails on slash ratio sides and parse decimal sides as one span.
- [x] 2.2 Read comma and dot decimal sides with their existing registers and trailing constructs.
- [x] 2.3 Let the numeric layer claim a digit after a prose slash unless the slash closes an all-caps abbreviation token.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green.
- [x] 3.2 `cargo clippy --manifest-path tts-normalize/Cargo.toml --all-targets --all-features --no-deps -- -D warnings` clean.
- [x] 3.3 App golden and span-invariant tests green.
- [x] 3.4 Full-source re-audit on the original report: GigaEdge and Silero have no digit, Latin letter or out-of-alphabet character.
- [ ] 3.5 Reviewer pass over the branch diff.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [ ] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
