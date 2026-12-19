## Context

`tts-normalize` handles Markdown structure in phase 6. The existing math passes
strip `$$...$$` and marker-bearing `$...$` delimiters, but inline LaTeX math
written as `\(...\)` is not recognized. Worse, `re_md_escape` runs before the
math passes and consumes `\(` / `\)` as Markdown escapes of parentheses, so by
the time a later phase reaches a formula the delimiters are gone and its body
is treated as prose.

In `bug-reports/2026-12-19T17-30-34.txt` the formula
`\(n = z^2 \cdot p(1-p) / E^2\)` becomes `(n равно z^2 cdot ...` / `(эн равно
зет^два кдот ...)`: `\cdot` and `\approx` reach the English-word phase, and
`^` survives to the engine. The GigaEdge acoustic contract reserves `^` for its
own pauses (`text::marked::accepts_text` rejects it), so the preview reports
the caret as unreadable and blocks synthesis for the whole article.

## Goals / Non-Goals

**Goals:**

- Recognize `\(...\)` and `\[...\]` as math delimiters before Markdown escapes,
  remove only the delimiters and keep the formula editable by later phases.
- Read a bounded table of common LaTeX math commands inside math spans through
  the existing symbol readings, without turning command names into English
  words.
- Read a prose `^` as «в степени» and guarantee no caret reaches an
  alphabet-gated engine outside native code blocks.
- Keep `$...$` / `$$...$$` math behavior unchanged except that the caret and
  commands inside those spans now share the same readings.

**Non-Goals:**

- General LaTeX (`\frac`, `\sin`, environments, macro definitions, Greek
  command names): unknown commands keep the existing fallback.
- Changing the literal middle dot `·`, inline-code kebab splitting, engine
  alphabets or the preview probe.

## Decisions

### D1. Run the LaTeX math pass before the Markdown escape pass

`re_md_escape` treats `\(` and `\)` as escaped literal parentheses. The LaTeX
delimiter pass therefore runs at the start of the Markdown phase: a matched
pair `\(...\)` or `\[...\]` on the same line is a math span, while an unmatched
delimiter falls through to the escape pass and stays a literal parenthesis. A
delimiter preceded by an odd backslash run is itself Markdown-escaped (`\\(`)
and is left to the escape pass rather than opening a math span. The pass adds
one pad space for a removed opening LaTeX delimiter only when both the
preceding character and the formula's first character are non-whitespace, so a
formula neither glues to a word nor doubles an existing space; dollar math
keeps its previous delimiter behaviour.

### D2. Strip delimiters as ranges and carry commands as placeholders

Following the existing Markdown math handling, the pass removes only the two
delimiter ranges and never replaces the whole span with its formula. Replacing
the whole construct would make `TrackedText` mark its characters as already
replaced, and the identifier/numeric/English phases would skip the formula.

A matched command inside the content is replaced in place with an internal
placeholder carrying its canonical symbol. The placeholder is not a letter,
digit or approximation sign, so the numeric phase neither inflects a preceding
numeral after the command's spoken word (`2 \cdot` must not become «две
умножить») nor claims `≈`/`±` together with a following number (which would
drop the overlapping numeric span). It lives in the supplementary private-use
plane, outside the native code-block placeholders (U+E000..U+F8FF) and outside
every normalizer pattern.

The leftover phase reads each placeholder through the shared symbol table
after the whitespace post-processing. There the reading is padded only where a
neighbour is not whitespace, so it cannot glue to a word and cannot leave the
double spaces a committed replacement before post-processing would leave. The
delimiter batch goes through `replace_byte_ranges_around_replacements` so a
whitespace collapse committed by the earlier whitespace phase survives.

### D3. Map commands to canonical symbols and reuse the symbol readings

A command table maps a LaTeX command name to a Unicode symbol already owned by
the shared symbol tables (`\approx` → `≈`, `\times` → `×`, `\sqrt` → `√`, …).
The spoken text comes from `SymbolNormalizer`, so the wording has one home.
`\cdot` maps to `×` rather than the literal `·` because the middle dot is also
ordinary prose punctuation and keeps its word-boundary rule there. The table
is bounded to common operators, relations, roots, sums and arrows; an unknown
command keeps the existing fallback.

### D4. Speak the caret in the leftover phase, not the symbol table

The shared `SYMBOLS` table keeps `^` → «каретка» for inline code and
identifiers. In prose the caret is a power operator, so the leftover-symbol
phase reads it as «в степени» — the same split the pipeline already makes for
`/` (prose «слэш» vs code «делить»). The character is added to the leftover
pass's early-exit scan and readable set; a run is read once per sign, and the
text invariant gains `^` alongside the other symbols no engine may receive.
`^` inside a native code block is restored after the narrating phases and is
not affected.

## Risks / Trade-offs

- [A line with an escaped `\(` before a real `\(...\)`] → the regex pairs the
  first opener with the next closer; the rare ambiguous line reads a wider
  span as one formula. A single unmatched `\(` still stays a literal escape,
  which is the common case.
- [Placeholder codepoints] → they never appear in output and use a plane
  disjoint from native code-block placeholders; a literal character in that
  plane, if ever pasted, would be read and dropped by the leftover phase.
- [Prose caret used as a pictograph (`^_^`)] → it reads «в степени»; this is
  rare, and the alphabet invariant requires the caret never reach the engine.
- [Unknown LaTeX commands] → they keep today's behavior (backslash becomes a
  word boundary and the command name goes through the English phase); a full
  LaTeX reader is out of scope.

## Migration Plan

No migration: the pipeline is stateless and the change only affects text that
contains LaTeX math delimiters, a supported LaTeX math command or a prose caret.
