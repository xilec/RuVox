## 1. Specs

- [x] 1.1 Add the `teratts-engine` MODIFIED delta: the dictionary-mode
  requirement corrects «года» to «г+ода» and gains the year-genitive scenario.
- [x] 1.2 Confirm the delta keeps every existing scenario name so the archive
  replaces the requirement cleanly.

## 2. Implementation

- [x] 2.1 `teratts/src/text.rs`: correct «года» in the word filter after the
  `ё` step and before the accent lookup, preserving the source casing.
- [x] 2.2 Add the RUAccent entry («года» → «год+а») to the accentizer test
  fixture and a unit test asserting the corrected output.
- [x] 2.3 Add the `[Unreleased]` CHANGELOG entry.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path teratts/Cargo.toml` (unit tier).
- [x] 3.2 `cargo fmt --check` and `cargo clippy --manifest-path teratts/Cargo.toml --all-targets`.
- [x] 3.3 Synthesize «… тысяча девятьсот четырнадцатого года» with the bundle
  and confirm the audio matches the explicit «г+ода» mark sample.
- [x] 3.4 `openspec validate fix-teratts-goda-stress --strict`, archive the
  change, `openspec validate --specs --strict`.
