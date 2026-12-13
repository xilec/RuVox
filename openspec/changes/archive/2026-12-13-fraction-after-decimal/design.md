# Fraction after a decimal

## Context

`compat::number_ends_at` answers "does this fraction belong to the number before
it?", and the answer is used to skip the glyph so the numeric phase can read it
as a mixed fraction. The numeric phase's tail parser walks an integer, then an
optional decimal fraction, and asks for a half glyph only from the integer path.
A decimal therefore ends the parse before the glyph.

The predicate walked back over digits and dots but not commas, and it treated
every number shape as equal: `12,5½` and `12.5½` looked standalone, the glyph was
skipped, and it survived to the engine (the compatibility reading never ran).

## Goals / Non-Goals

**Goals:**

- A fraction glyph never reaches the engine, whatever number stands before it.
- The pinned readings do not move: a decimal fraction still reads by the numeric
  phase, the glyph is simply spoken by the compatibility phase after it.

**Non-Goals:**

- Reading `12,5½` as «двенадцать с половиной с половиной» — a mixed reading after
  a decimal would need the numeric tail to accept the glyph, a larger change than
  this gap needs.
- Changing the numeric phase's decimal style (`12,5` → «двенадцать с половиной»).

## Decisions

**1. The predicate answers "is this a plain integer?"**
`number_ends_at` records whether it crossed a `.` or `,` while walking back; a
decimal returns `false`, so the compatibility phase reads the glyph itself. The
integer case is unchanged.

**2. Both separators count.**
The numeric phase accepts `,` and `.` as the decimal separator; the predicate
must recognise both or a comma decimal would keep the old leak.

## Risks / Trade-offs

- A decimal followed by a fraction now reads as two phrases («двенадцать с
  половиной одна вторая»); the alternative is a dropped glyph, and no real text
  is known to use the shape.
