## 1. Lock the target reading

- [ ] 1.1 Add the unit tests for the reported LaTeX formula and its commands,
  display LaTeX math, unmatched escapes and the caret power reading; run them
  before the fix and record the failure.
- [ ] 1.2 Add the GigaEdge golden fixture input and expected text for the
  reported formula line, and tighten the test alphabet to GigaEdge's actual
  keep-set (no `^`).

## 2. Pipeline fix

- [ ] 2.1 Add a shared LaTeX math command table mapping each supported command
  to a canonical symbol whose reading lives in the shared symbol tables.
- [ ] 2.2 Add the `\(...\)` / `\[...\]` math pass before the Markdown escape
  pass: remove only delimiters, speak commands in place, keep content editable,
  and leave unmatched delimiters to the escape pass.
- [ ] 2.3 Apply the same command replacement inside `$$...$$` and marker-bearing
  `$...$` math spans.
- [ ] 2.4 Read a surviving prose `^` as «в степени» in the leftover-symbol
  phase; keep the code table's «каретка» for inline code and add `^` to the
  no-caret engine invariant.
- [ ] 2.5 Generate the golden fixture's `char_map.json` and verify the mapping
  around the removed delimiters and the command replacements.

## 3. Validation

- [ ] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green.
- [ ] 3.2 Golden and span-invariant suites green.
- [ ] 3.3 `cargo fmt --check` and clippy for `tts-normalize` clean.
- [ ] 3.4 Full-source audit on
  `bug-reports/2026-12-19T17-30-34.txt` for GigaEdge (and all profiles): no
  digit, Latin letter, out-of-alphabet character or unexplained candidate
  remains in the narrated text.
- [ ] 3.5 Reviewer pass over the branch diff.

## 4. Wrap up

- [ ] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [ ] 4.2 Archive the change and sync the delta into
  `openspec/specs/text-pipeline/spec.md`.
