## Context

`re_english_words` and the identifier scans are bounded with Unicode `\b`.
Rust's `\b` counts every Unicode letter as a word character, so a Latin word
that touches a Cyrillic letter (`столкновенияExport`) has no boundary on that
side and is not a match. The Latin run stays verbatim and an alphabet-gated
engine reports its first letter on the preview's unreadable-character card.
The reported source text (`bug-reports/2026-12-19T06-59-09.txt`) also contains
the same line with the Latin words separated by spaces, which read correctly;
the glued form is the whole defect.

## Goals / Non-Goals

**Goals**

- Treat the change between a Latin letter run and a Cyrillic letter as a word
  boundary on every profile.
- Let the existing identifier, dictionary, alphanumeric-abbreviation and
  English phases read the Latin run exactly as if the source had a space.
- Keep URLs, emails, IPs, file paths, inline code and fenced code blocks
  untouched by the split.

**Non-Goals**

- Rewriting or translating the English word itself; its existing reading is the
  target.
- Changing engine alphabets, profiles or the preview gate.
- Splitting other scripts or touching digit adjacency beyond what the existing
  mixed-token phases own.

## Decisions

### D1. Split scripts in one structural phase, not in every `\b` scan

Every boundary-checked scan would need its own script-aware lookaround and its
own spacing rule; a missing scan would keep leaking Latin. One shared phase
inserts the separator before any token scan runs, so the identifier, user
dictionary, abbreviation and English phases all see an ordinary word boundary.
The phase is profile-independent, like dropping parentheticals or removing
Markdown markers: it changes structure, not pronunciation.

### D2. Insert one space, not just transliterate in place

The two runs are separate words in the intended reading. Replacing only the
Latin run would glue the Russian reading to the Cyrillic word
(`столкновенияэкспорт`) and leave the identifier and abbreviation scans without
a boundary at all. Inserting a space also matches how the pipeline already
turns other word boundaries (dropped parentheses, tokens split into parts) into
separators.

### D3. Place the phase after the structured-fragment phases

URLs, emails, IPs, paths, inline code and fenced code blocks can legitimately
contain mixed scripts in one token (a URL slug, a code identifier inside
backticks). They are consumed before the new phase, and a replacement that
enters the interior of text an earlier phase already replaced is refused. An
empty insertion at the boundary of such a reading is allowed: the source has a
Latin/Cyrillic transition there, and separating it does not split the earlier
fragment. Running the phase before the numeric span phase also lets numeric and
alphanumeric scans see the boundary between a Cyrillic word and a Latin token.

### D4. Use a zero-width replacement for the separator

Replacing either neighbouring letter would freeze it for later phases: a
rewritten Cyrillic letter would no longer match a Cyrillic dictionary entry or
the numeric scanner, and a rewritten Latin letter would never reach the English
phase. A zero-width replacement inserts the space without claiming either run;
TrackedText records an empty original range at the boundary and allows it at
either edge of an earlier replacement's range, while the interior still blocks
an insertion. That interior check runs in current-text coordinates, before a
position inside a replacement collapses to its original start. Runs are matched
by Unicode script (including attached combining marks), so decomposed and
extended Cyrillic neighbours are boundaries too.

### D5. Leave the reading to the existing route

On `Narrate`, the separated Latin run goes through the existing identifier /
dictionary / abbreviation / English chain. On `Native`, the run stays in
Latin, is annotated as a prose-Latin span, and the Cyrillic neighbour is
untouched. No engine-specific rule is added.

## Risks / Trade-offs

- All profiles gain a space in glued mixed-script text (`столкновенияExport`
  becomes `столкновения Export` before the Latin route is applied). This is the
  intended word boundary and makes `Export` annotatable on TeraTTS; existing
  fixtures had no glued script tokens.
- The inserted space maps to an empty original range `(i, i)`. Word-range
  highlighting expands to whitespace on both sides, so the whole source token
  remains one highlightable range.
- A glued identifier now reads as its identifier parts instead of staying
  opaque Latin. That is the same reading it gets with a space and fixes the
  remaining unreadable Latin on narration routes.

## Migration Plan

No migration: the pipeline is stateless and the change affects only input that
contains a direct Latin/Cyrillic letter transition.

## Open Questions

None.
