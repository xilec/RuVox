## 1. Table normalization

- [x] 1.1 Add the table block detector to the Markdown phase in `tts-normalize/src/pipeline/mod.rs`: a delimiter row after a row with at least two cells, body rows until a line stops looking like a row.
- [x] 1.2 Rewrite each row as `Label. value; value.` by replacing only the structural ranges (delimiter line, pipes and the spaces between cells), so cell text keeps its mapping through the later numeric and English phases.
- [x] 1.3 Drop a trailing `:`/`;`/`,` on the label and let the row stop follow the last cell's own punctuation.
- [x] 1.4 Call the phase before the `expand_digits` gate so native-digit profiles still get row boundaries.
- [x] 1.5 Cover the row shape, alignment colons, a prose line with a pipe, cell text going through the content phases, empty cells and label punctuation in `tts-normalize/src/pipeline/tests.rs`.

## 2. Engine regression check

- [x] 2.1 Add the two reported texts as fixtures under `gigaedge/tests/fixtures/tempo/`.
- [x] 2.2 Add the test-only `tts-normalize` dev-dependency to `gigaedge/Cargo.toml`.
- [x] 2.3 Add `gigaedge/tests/tempo.rs`: normalize with the GigaEdge profile, synthesize in `voice_2`, assert the table span ≤ 6.0 vowels/s and no four-second voiced window in the status message > 8.0.

## 3. Validation

- [x] 3.1 Run `cargo fmt --check` and the `tts-normalize` suite.
- [x] 3.2 Run the `gigaedge` suite with and without `GIGAEDGE_BUNDLE`.
- [x] 3.3 Run clippy for the touched crates and the `src-tauri` golden/span tests.
- [x] 3.4 Run `openspec validate --changes --strict` on this change.
- [x] 3.5 Audition the fixed table on the shipped bundle: 3.84 vowels/s against 8.18 before; the status message window stays at 6.95 against 10.47 for the old chunking mode.

## 4. Release notes and archive

- [x] 4.1 Add the `[Unreleased]` CHANGELOG entry.
- [x] 4.2 Archive the change, sync the delta spec, and commit the archive with the implementation.
