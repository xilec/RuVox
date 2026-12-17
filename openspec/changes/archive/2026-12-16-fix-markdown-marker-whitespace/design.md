# Design: Markdown markers survive collapsed whitespace

## Context

The pipeline runs whitespace normalization before the Markdown structure
phase. `re_collapse_spaces()` replaces every run of two or more spaces with a
single space through `TrackedText::sub`, which records a committed replacement.
The later Markdown pass uses `TrackedText::sub` for marker regexes that include
their padding, and `sub` skips any match overlapping a committed replacement.
On the reported article, `    1.  **Трансляция...` therefore never matched the
numbered-list rewrite; the marker leaked into the numeric phase as «один.».

## Goals / Non-Goals

**Goals**

- Recognize numbered-list markers with the same optional indentation as bullet
  markers, including nested lists.
- Make prefix and inline structural markers win over whitespace already
  collapsed inside their matched span.
- Keep the character mapping anchored to the marker's whole original range.
- Cover the change with unit tests and a GigaEdge golden fixture.

**Non-Goals**

- Reordering the fixed pipeline phases or changing `TrackedText::sub`'s
  general overlap rule.
- Handling whole-line constructs whose match can overlap a collapsed newline
  run only partially (setext underlines, reference definitions).
- Engine or acoustic model changes.

## Decisions

### D1. Use the absorbing span replacement for structural markers

The inline-code fix introduced
`TrackedText::replace_byte_ranges_absorbing_replacements`. Structural markers
are the same kind of construct: the marker and its padding are one unit whose
match may contain a committed whitespace entry. A helper collects regex
matches from a snapshot and feeds the whole match spans through the absorbing
replacement, so the collapsed padding is dropped with the marker and the
mapping covers the original span.
A match that overlaps a committed replacement whose current text is not
whitespace is skipped: the escape pass has already turned `\#` into a literal
`#`, and the marker must not consume it. Only whitespace entries are absorbed.

The skip check must not rescan the text per marker: each structural pass
precomputes the non-whitespace replacement byte ranges once and walks the
sorted matches with a two-pointer scan. A 128 KB Markdown-list case in
`tts-normalize/tests/perf.rs` keeps that linear.

Alternative rejected: `replace_byte_ranges_around_replacements` with the
Markdown linker approach. It leaves the collapsed padding in place, producing
leading spaces on indented headings/bullets and extra spaces in the marker
replacement, which violates the "no leading space where the marker stood"
behavior and changes existing single-space output.

Alternative rejected: changing `TrackedText::sub` globally to accept overlaps.
Other phases rely on skipping already-rewritten regions to avoid reading
normalized output twice (identifiers, numbers, quotes); the inline-code and
marker cases need an explicit absorbing operation.

### D2. Allow optional indentation on numbered-list markers

`re_md_bullet()` already allows `[ \t]*` before its marker. Numbered items in
nested Markdown lists sit under their parent's content column (four spaces in
the report), so `re_md_list_number()` now starts with `^[ \t]*` before
`(\d+)\.\s+`. The absorbed span removes that indentation together with the
marker.

### D3. Scope the helper to marker matches whose regex consumes whole padding

The helper is used for headings, blockquotes, bullets, task-list checkboxes,
footnote definitions/references, templates, and numbered-list markers. Their
regexes consume a whole whitespace run (or the single character of a collapsed
run), so every overlapping committed replacement is contained in the match.
Setext-under lines and reference-definition lines keep `tracked.sub`: their
optional trailing newline can overlap only one half of a collapsed `\n{3,}`
entry, which the absorbing API treats as an invariant violation. Extending
those whole-line constructs is a separate change.

### D4. Locks

Two pipeline unit tests pin indented/doubled-space numbered markers and the
remaining migrated markers with doubled spaces. Further regression tests pin
escaped line-start markers and doubled-space footnote markers. A GigaEdge golden
fixture (`gigaedge/nested_numbered_list`) pins the normalized nested list and its
character mapping. A 128 KB Markdown-list case in `tts-normalize/tests/perf.rs`
guards the linear marker pass. The inline-code `TrackedText` unit tests continue
to guard the absorbing primitive itself.

## Risks / Trade-offs

- [A structural regex could partially overlap a replacement and trip the
  absorbing assertion] -> only marker patterns that consume complete
  whitespace runs are routed through the helper; setext and reference
  definitions stay on `sub`.
- [Absorbing changes the marker's output spacing compared with single-space
  input] -> tested output stays the same (`первое:Пункт`); the golden fixture
  and unit tests freeze it.
- [Indented lines in an indented code block may now look like numbered-list
  markers] -> the pipeline already treats indented Markdown as prose (there is
  no indented-code path), and the same `is_marker`-style trade-off already
  applies to indented bullet markers.
