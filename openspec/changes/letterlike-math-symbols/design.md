## Context

The pipeline reads text by phases: code blocks, quotes, whitespace, inline code,
Markdown, URLs, numeric spans, operators, special symbols, code identifiers,
English words, then the leftover-symbol pass. Each phase owns characters it
knows; anything else survives to the engine, and a `Charset::ModelAlphabet`
profile reports the first survivor as an unreadable character.

The previous change (`unicode-bullets-and-symbols`) removed the symbols that no
table reads. What remains on a math page are *alphanumeric* compatibility forms:
letterlike letters (U+2100 block), super/subscripts (U+2070–U+209C, U+00B2/B3/B9)
and vulgar fractions (U+00BC–U+00BE, U+2153–U+2154). They are letters and digits
in a compatibility form, not symbols, so the separator rule does not touch them.

## Goals / Non-Goals

**Goals:**

- A compatibility form is read by the phase that already reads its base
  character; the glyph never reaches the engine.
- The fraction reading respects the numeric phase's ownership of `3½`.
- Set/relation glyphs with an obvious reading are spoken.

**Non-Goals:**

- Powers and unit exponents (`x²` → «икс в квадрате», `5 м²` → «пять квадратных
  метров»): the plain base reading is what this change ships.
- Other compatibility blocks and any model-specific alphabet.

## Decisions

**1. Spell the reading at the glyph instead of mapping to the base character.**
`ℝ` → «эр», `ⁿ` → «эн», `₁` → «один». The obvious alternative — map the glyph to
its ASCII base (`ℝ` → `R`, `₁` → `1`) and let the Latin and digit phases read it
— does not work: a replacement is frozen for the later phases (their matchers
skip replacement text, so a phase cannot read its own output twice), and the
mapped `R` never reaches the Latin phase. Spelling the reading here produces the
same words and is profile-independent, because the word is already Russian.

**2. Run it before the Latin and digit phases, as one early phase.**
A new phase sits right after quote normalization. It has to run before the
numeric phase: the reading is spelled once, so a subscript digit that arrives
later would survive to the engine (`φ₁` → «фи 1»). A space goes only where the
reading would otherwise glue to an alphanumeric neighbour — the whitespace
collapse runs after this phase and cannot see inside a frozen replacement.

**3. The fraction rule looks at the preceding character.**
`½` is spoken only when it stands on its own; after a standalone number the
glyph is left for the numeric phase, which parses `3½` as a mixed fraction
(«три с половиной», pinned by the corpus). A fraction glued to a letter (`a3½`)
is a token the numeric phase declines, so it is spoken here instead of reaching
the engine. The neighbour is read from the text while the glyph is replaced, so
there is no look-behind to emulate.

**4. The glyphs with a known name join the shared math table.**
`−`, `∖`, `∘`, `≅`, `↑` go to `MATH_SYMBOLS`; the special-symbols phase already
walks that table, so one entry reaches prose, inline code and identifiers.

**5. The separator rule stays the fallback.**
After this change the math page has no glyph left for the separator rule except
the middle dot and the box-drawing art, which stay structure.

## Risks / Trade-offs

- [A compat glyph inside a native code block is mapped] → native blocks sit
  behind private-use placeholders during every narrating phase and are restored
  verbatim afterwards; the fixtures for code blocks still pass.
- [A unit exponent reads oddly] → accepted and documented as a non-goal; the
  reading is understandable («пять м два») and the preview no longer blocks.
- [A fraction after a non-digit character loses its numeric form] → the corpus
  pins `3½`; a standalone `½` previously reached the engine and blocked the
  preview, so a spoken reading is a strict improvement.
- [A reading glued to its neighbour] → a space goes only next to an alphanumeric
  neighbour, so punctuation keeps its place (`ℝⁿ;` → «эр эн;»).
