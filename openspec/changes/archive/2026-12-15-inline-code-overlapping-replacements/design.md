## Context

The pipeline runs quote normalization and compatibility glyphs before the
inline-code phase (fixed phase order, `text-pipeline`). Those phases commit
`TrackedText` replacements. The inline-code phase uses `re_inline_code()` via
`TrackedText::sub`, and `flush_pending` rejects a replacement that overlaps a
committed one, so a single folded apostrophe inside `` `'static` `` suppresses
the whole span's normalization and leaves both backticks in the text.

## Goals / Non-Goals

**Goals**

- Inline code containing a folded apostrophe reads as code on GigaEdge and
  leaves no backtick in the engine input.
- The character mapping still covers the original span, including the absorbed
  character, so highlighting stays aligned.
- Any earlier committed replacement inside a span (quote, compatibility glyph,
  collapsed space) is handled the same way.

**Non-Goals**

- Reordering the fixed pipeline phases.
- Changing quote folding for prose or any engine profile.
- Changing the inline-code reading rules themselves.

## Decisions

### D1. Absorb interior replacements in TrackedText, not in the phases

An inline-code span is one construct whose content is read as a unit. Splitting
the span around an earlier replacement (the Markdown marker approach) would
leave the folded quote inside the output and break the reading order. A
dedicated `replace_byte_ranges_absorbing_replacements` call instead computes the
span's original range, drops interior mapping entries, splices the reading in
one pass, and records one replacement covering the whole span.

### D2. The span reading supersedes interior mappings

The spanning replacement's original range includes the absorbed character, so
every character of the reading maps to the full original span. `CharMapping`
stays consistent with the transformed text length and later phases see the
reading as one committed fragment, exactly as for a span without an earlier
replacement.

### D3. Inline-code phase scans a snapshot

`process_inline_code_tracked` collects every `re_inline_code()` match from a
snapshot and passes them in one batch, so spans that overlap replacements and
spans that do not take the same path. The reading logic moves to
`read_inline_code` unchanged.

## Risks / Trade-offs

- [A later replacement overriding an earlier one could double-count a mapping]
  -> interior entries and replacement records inside the absorbed original
  range are removed before the new entry is merged; the unit test checks
  `char_map` length and the span mapping.
- [Range conversion on multi-byte text] -> the batch walks byte offsets to
  character offsets once and maps through the existing interval index, the
  same way `flush_pending` does.
