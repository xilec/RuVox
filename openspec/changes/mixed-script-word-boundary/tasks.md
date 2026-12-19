## 1. Lock the target reading

- [x] 1.1 Add the unit test for the reported line, glued identifiers, `IPv6`
  and accented Latin (`a_latin_run_glued_to_cyrillic_is_a_separate_word`); run
  it before the fix and record the failure.
- [x] 1.2 Add the GigaEdge golden fixture input and expected text for the
  reported line.

## 2. Pipeline fix

- [x] 2.1 Add the script-boundary phase after URLs/emails/IPs/paths and before
  numeric spans; insert one space between a Latin run and an adjacent Cyrillic
  letter on every profile.
- [x] 2.2 Keep the inserted spaces zero-width so the Latin run still reaches
  the identifier and English phases.
- [x] 2.3 Generate the golden fixture's `char_map.json` and verify the mapping
  around the inserted separator.

- [x] 2.4 Cover the both-sides boundary, inline-code and HTML-entity edges,
  and decomposed/extended Cyrillic neighbours; allow the empty separator at
  an earlier replacement's edge in current coordinates and refuse it strictly
  inside the replacement.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green.
- [x] 3.2 Golden and span-invariant suites green.
- [x] 3.3 `cargo fmt --check` and clippy for `tts-normalize` clean.
- [x] 3.4 Full-source audit on
  `bug-reports/2026-12-19T06-59-09.txt` for GigaEdge: no Latin letter, digit or
  out-of-alphabet character remains in the narrated text.
- [ ] 3.5 Reviewer pass over the branch diff.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [ ] 4.2 Archive the change and sync the delta into
  `openspec/specs/text-pipeline/spec.md`.
