# Math notation in prose

## Context

The leftover-symbol phase reads the ASCII symbols that survived the narrating
phases (`<`, `>`, `+`, `/`, `=`, `*`, `#`, brackets, backslash) and turns the
ones no engine can pronounce into a word boundary. Bars were not in that set:
they passed through to the engine, which drops them silently — the contract
forbids relying on that, and the app's preview reports the first dropped
character as an unreadable character.

`2π` failed in the numeric layer, not in a symbol table: `parse_number` returns
`None` when a letter follows the digit run, because a digit glued to a letter is
an alphanumeric token (`3d`, `42x`) that the identifier phase reads as a whole.
A Greek letter is not part of an identifier in a formula, so the number was
lost while π itself read as «пи», leaving a bare digit in the text.

## Goals / Non-Goals

**Goals:**

- No bar survives into the engine text; a formula reads as words around it.
- A number before a Greek letter is spoken.
- Nothing changes for Latin tokens (`utf8`, `H264`, `3d`).

**Non-Goals:**

- Pronouncing absolute-value bars as «модуль» (pairing them would need a
  matcher; a boundary is what every other structural symbol does).
- General LaTeX support (`\frac`, `\sin`) — the numeric and symbol phases read
  what they read today.

## Decisions

**1. A bar is a boundary, not a reading.**
`read_leftover_symbols` handles `|` next to the unreadable-glyph branch: a
space only between two words, the same rule `_` and the dropped glyphs use.
The symbol table keeps its «пайп» entry for inline code, where a bar is a
programming token rather than a formula separator.

**2. The digit boundary exempts Greek letters.**
`is_greek_letter` covers the Greek block (U+0370–U+03FF) and its extended
forms (U+1F00–U+1FFF). The guard in `parse_number` becomes
"alphabetic and not Greek", so `2π` reads «два пи» while `3d` still goes to the
identifier phase.

## Risks / Trade-offs

- A bar inside a broken table row is now a boundary instead of reaching the
  engine; both engines dropped it silently anyway, so the sound is unchanged
  and the preview stops reporting it.
- A Greek letter glued after an identifier (`abc2α`) now starts a number where
  it used to be one token; no real text is known to use that shape.
