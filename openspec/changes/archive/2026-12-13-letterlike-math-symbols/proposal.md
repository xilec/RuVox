# Letterlike letters and super/subscripts keep their reading

## Why

A pasted math page still cannot be previewed on GigaEdge: after the Unicode
symbols were handled, the remaining 46 unreadable characters are *alphanumeric*
compatibility forms no phase reads — `ℝ` (16), `ⁿ` (9), `²`/`¹`/`⁰` (5), `₁`/`₂`
(8), `½`, `⅓` — and the first one, `ℝ` at line 13 of the source, is what the
error card names. A dictionary that spells each glyph out cannot work here: the
reading depends on what the glyph sits on (`3½` is «три с половиной», a lone `½`
is «одна вторая»), and the pipeline's own phases already know how to read the
base character.

## What Changes

- **Compatibility forms are read to their Russian names** before the Latin and
  digit phases: letterlike letters `ℂ ℍ ℕ ℙ ℚ ℝ ℤ` read «цэ аш эн пэ ку эр зэ»,
  super/subscripts `⁰¹²³⁴⁵⁶⁷⁸⁹ ⁺⁻⁼ ⁿ ⁱ ₀₁₂₃₄₅₆₇₈₉ ₊₋₌` read their digit, sign or
  letter name. `ℝⁿ` → «эр эн», `ℝ²` → «эр два», `φ₁` → «фи один», `φ⁻¹` → «фи
  минус один». A replacement is frozen for the later phases, so the phase spells
  the word itself instead of mapping the glyph to ASCII for them to read.
- **A standalone vulgar fraction is spoken**: `½` «одна вторая», `⅓` «одна
  третья», `⅛` «одна восьмая» — every fraction glyph of the block, read through
  the numeric layer's own words. A fraction that follows a standalone number
  stays with the numeric phase, which already reads `3½` as «три с половиной».
- **Set and relation glyphs get their readings**: `−` (U+2212), `∖`, `∘`, `≅`,
  `↑` join the math symbol table, so a formula is spoken instead of falling back
  to the separator rule.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: new requirement for compatibility forms; the symbol tables
  gain the set/relation glyph readings.

## Non-goals

- Unit exponents and powers: `5 м²` still reads «пять м два» — «квадратные
  метры» is the unit phase's job and ships separately.
- Letterlike forms outside the listed set (`ⅅ`, `ℬ`, …) and other
  compatibility blocks (fullwidth forms, CJK, private-use).
- Code-block fences and version tails — separate changes.
- Reading `Charset` inside the pipeline.

## Impact

- `tts-normalize/src/pipeline/normalizers/compat.rs` (new table and matchers),
  one phase in `tts-normalize/src/pipeline/mod.rs`, entries in
  `normalizers/constants.rs`.
- Golden fixtures under `src-tauri/tests/fixtures/pipeline/` and pipeline unit
  tests; `openspec/specs/text-pipeline/spec.md` via the delta.
- `CHANGELOG.md` — one `[Unreleased]` line.
- User-visible: a pasted math page previews and synthesizes on GigaEdge instead
  of stopping on `ℝ`.
