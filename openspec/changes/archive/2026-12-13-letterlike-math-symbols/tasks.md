## 1. Compatibility table

- [x] 1.1 Add `normalizers/compat.rs` with the base-character table (letterlike, super/subscripts), the glyph matcher and the fraction matcher
- [x] 1.2 Add `compat` unit tests covering every mapped glyph

## 2. Pipeline phase

- [x] 2.1 Insert the compatibility phase after quote normalization: map the glyphs, then speak a standalone fraction while leaving one that follows a digit
- [x] 2.2 Add the `−`, `∖`, `∘`, `≅`, `↑` readings to `MATH_SYMBOLS`
- [x] 2.3 Unit-test `ℝⁿ`, `φ₁`, `φ⁻¹`, `ℝ²`, `½`, `3½`, `A ∖ B`

## 3. Golden fixtures

- [x] 3.1 Add `src-tauri/tests/fixtures/pipeline/letterlike-math.input.txt`, `.expected.txt` and `.char_map.json`

## 4. Documentation

- [x] 4.1 Add the `[Unreleased]` line to `CHANGELOG.md`

## 5. Validation

- [x] 5.1 Run `nix develop -c cargo test --manifest-path tts-normalize/Cargo.toml` and `nix develop -c cargo test --manifest-path src-tauri/Cargo.toml --test golden`
- [x] 5.2 Run `nix develop -c just lint`
- [ ] 5.3 Manual check: paste the math page `2026-12-13T13-09-13.txt` into the preview on GigaEdge and confirm the pane shows the text instead of the unreadable-character card
- [ ] 5.4 Validate and archive the change with the pinned CLI (`@fission-ai/openspec@1.6.0`)
