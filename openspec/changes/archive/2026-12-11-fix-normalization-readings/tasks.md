## 1. Specs

- [x] 1.1 Add the `text-pipeline` MODIFIED delta for "Operators and special
  symbols": the leftover-symbol phase reads `/` as «слэш» and `=` as «равно»,
  one reading per sign, and the invariant covers both.
- [x] 1.2 Add the `text-pipeline` MODIFIED delta for "Letter-digit tokens": a
  hex hash (6+ chars of `[0-9a-f]`, at least one digit and one letter) reads
  character by character.
- [x] 1.3 `openspec validate fix-normalization-readings --strict`.

## 2. Implementation

- [x] 2.1 `tts-normalize/src/pipeline/mod.rs`: the leftover-symbol phase also
  wakes up for `/` and `=`, reads a run of slashes as one «слэш» per sign and a
  bare `=` as «равно», keeps the `+` stress-mark exception untouched.
- [x] 2.2 `tts-normalize/src/pipeline/mod.rs`: a `hex_hash_reading` predicate
  before the letter/digit split; a match reads every character by
  `letter_name` / numeral name instead of splitting into runs.
- [x] 2.3 `tts-normalize/src/pipeline/normalizers/english.rs`: dictionary
  entries — `ui`, `ai`, `pnpm`, `npm`, `npx`, `tauri`, `md` in `IT_TERMS`;
  `qmetrics`, `width`, `changelog` in `ENGLISH_WORDS` (plus the `width` mirror
  in `AS_WORD`, required by the one-home guard).
- [x] 2.4 `tts-normalize/src/pipeline/normalizers/code.rs`: a camelCase part
  reads through the prose rules whatever its original case (`Width` → «видс»),
  keeping the all-caps abbreviation branch intact.
- [x] 2.5 Add the regression coverage: four pipeline tests
  (`audit_readings_are_spoken_in_prose`, `hex_hashes_read_character_by_character`,
  `audit_dictionary_entries_read_as_curated`,
  `camel_case_identifier_parts_read_by_prose_rules`), the
  `tests/corpus/audit_readings.toml` locked corpus, and the two golden fixtures
  whose pinned readings this change corrects (`greek_letters`,
  `silero/kebab_case`).
- [x] 2.6 Add the `[Unreleased]` CHANGELOG entry.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` — 1112 passed.
- [x] 3.2 `cargo test --manifest-path src-tauri/Cargo.toml --test golden
  --test golden_profiles` — both green after the fixture update.
- [x] 3.3 `cargo fmt` and `cargo clippy --all-targets -- -D warnings` for
  `tts-normalize` — clean.
- [x] 3.4 The audit sentences are pinned by the corpus; the skill's probe
  (`normdump.rs`) does not compile against this crate layout
  (`tts_normalize::profiles` is gone) and needs its own fix.
- [x] 3.5 Archived the change and validated the synced specs.
