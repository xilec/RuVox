# Unicode bullets and stray symbols stay out of the engine

## Why

Pasting a document into the preview hands the engine characters its alphabet cannot
read, and the dialog then replaces the normalized text with the unreadable-character
card — the text cannot be previewed or synthesized at all. Two reports from the app
on GigaEdge: `•` (U+2022) at char 426 of a bulleted article (8 occurrences), and `ℝ`
(U+211D) at char 1184 of a math page with **257** characters outside the model
alphabet. Markdown `*`/`+` bullets are already treated as structure; the same
construct written with `•` is not, and every pictograph or symbol without a table
reading (`✔`, `✘`, `▶`, `●`, `∖`, `∘`, `≅`) reaches the engine the same way.

## What Changes

- **Unicode list markers are structure.** The structural pass strips the standard
  list-bullet glyphs at line start (`•` U+2022, `‣` U+2023, `⁃` U+2043, `◦` U+25E6,
  `▪` U+25AA, `▫` U+25AB) the same way it strips `*` and `+`: the item text stays,
  the marker is not spoken, and no leading space is left behind.
- **A symbol with no reading becomes a word boundary.** The leftover-symbol pass
  stops relying on a fixed character list: any non-alphanumeric, non-whitespace
  character that survived every phase, is not contract punctuation and has no
  table reading is replaced by a space (or dropped at a boundary), so the engine
  never receives a glyph its alphabet cannot read. The characters the phase
  already narrates keep their readings.
- **The preview gate stops firing on structure.** A document with `•` bullets or
  status pictographs normalizes to plain Russian text instead of a character the
  model alphabet rejects.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: the structural requirement gains the Unicode bullet set; the
  leftover-symbol requirement changes from a fixed drop list to "any symbol
  without a reading is a word boundary".

## Non-goals

- Narrating letterlike letters and super/subscripts (`ℝ`, `ⁿ`, `²`, `φ₁`,
  `φ⁻¹`, `½`) — they are alphanumeric, need a real reading, and ship as a separate
  change.
- Code-block fence detection (`~~~` inside a ``` block), which leaks whole diagrams
  as prose — a separate defect with its own fix.
- Version tails (`GLM-5.3` → «…пять.3») and any other surviving digit — separate.
- Reading `Charset` inside the pipeline. The alphabet stays declared data; this
  change removes symbols that no engine can read, it does not model each engine's
  alphabet.
- Engine frontends, the preview dialog, and the unreadable-character gate itself.

## Impact

- `tts-normalize/src/pipeline/mod.rs` — the bullet regex and
  `read_leftover_symbols`.
- Golden fixtures under `src-tauri/tests/fixtures/pipeline/` plus the pipeline unit
  tests; `openspec/specs/text-pipeline/spec.md` via the delta.
- `CHANGELOG.md` — one `[Unreleased]` line.
- User-visible: documents pasted with Unicode bullets or pictographs preview and
  synthesize on GigaEdge, Silero Native and Piper instead of being blocked.
