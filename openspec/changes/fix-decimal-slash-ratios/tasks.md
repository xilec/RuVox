## 1. Lock the target readings

- [x] 1.1 Add numeric unit tests for decimal slash ratios (`60,1/65,6`, `56,5/57,3`, `1/65,6`, `60.1/65.6`).
- [x] 1.2 Add corpus cases for decimal ratios, `A/1`, `foo/2`, `HTTP/1.1` and `05/11` in Russian context.
- [x] 1.3 Confirm the new tests fail before the fix.

## 2. Implement the ratio and slash-digit owners

- [x] 2.1 Store decimal tails on slash ratio sides and parse decimal sides as one span.
- [x] 2.2 Read comma and dot decimal sides with their existing registers and trailing constructs.
- [x] 2.3 Let the numeric layer claim a digit after a prose slash unless the slash closes an all-caps abbreviation token.
- [x] 2.4 Share the slash abbreviation shape between the numeric guard and the abbreviation phase.
- [x] 2.5 Keep leading-zero/out-of-range decimal sides and trailing constructs consistent across all ratio sides.
- [x] 2.6 Read dotted abbreviation versions, including slash versions, as one token.
- [x] 2.7 Keep leading-dot and dotted decimals identical before a scale.
- [x] 2.8 Avoid duplicating a scale currency in dotted, leading-dot and ratio readings.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green.
- [x] 3.2 `cargo clippy --manifest-path tts-normalize/Cargo.toml --all-targets --all-features --no-deps -- -D warnings` clean.
- [x] 3.3 App golden and span-invariant tests green.
- [x] 3.4 Full-source re-audit on the original report: GigaEdge and Silero have no digit, Latin letter or out-of-alphabet character.
- [x] 3.5 Add GigaEdge golden fixtures for the reported line, slash-adjacent digits and dotted abbreviation versions.
- [ ] 3.6 Reviewer pass over the branch diff (including the review fixes).

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [ ] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
