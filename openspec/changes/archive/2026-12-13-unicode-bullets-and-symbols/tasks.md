## 1. Structural pass

- [x] 1.1 Extend `re_md_bullet` with the Unicode bullet set (`• ‣ ⁃ ◦ ▪ ▫`) and add a unit test next to the `*`/`+` cases in `tts-normalize/src/pipeline/tests.rs`
- [x] 1.2 Add the catch-all separator branch to `read_leftover_symbols`: skip whitespace, alphanumerics, combining marks and the U+E000..U+F8FF placeholder range; replace every other non-ASCII character with one space, or with nothing at a boundary, and carry the character mapping
- [x] 1.3 Unit-test the branch with a pictograph, a glued relational glyph and a native-block placeholder

## 2. Golden fixtures

- [x] 2.1 Add `src-tauri/tests/fixtures/pipeline/unicode-bullets.input.txt`, `.expected.txt` and `.char_map.json`
- [x] 2.2 Add `src-tauri/tests/fixtures/pipeline/stray-symbols.input.txt`, `.expected.txt` and `.char_map.json`

## 3. Documentation

- [x] 3.1 Add the `[Unreleased]` line to `CHANGELOG.md`

## 4. Validation

- [x] 4.1 Run `nix develop -c cargo test --manifest-path tts-normalize/Cargo.toml` and `nix develop -c cargo test --manifest-path src-tauri/Cargo.toml` (pipeline and golden fixtures)
- [x] 4.2 Run `nix develop -c just lint`
- [x] 4.3 Manual check: paste `2026-12-13T04-31-17.txt` into the preview on GigaEdge and confirm the pane shows the normalized text instead of the unreadable-character card (the math page `2026-12-13T04-36-06.txt` still stops on `ℝ` until the follow-up change)
- [x] 4.4 Validate and archive the change with the pinned CLI (`@fission-ai/openspec@1.6.0`)
