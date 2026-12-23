## Context

The pipeline has three places that handle special signs in prose:

1. Phase 14 (`Special symbols`) replaces Greek letters, math and arrow symbols
   and reads `<`, `>`, `&` from the shared `SYMBOLS` table.
2. `read_leftover_symbols` reads signs that survived every phase. Its
   early-return guard lists every character it can touch, and its `readable`
   match decides which survivors are spoken per sign instead of kept verbatim.
   `is_unread_symbol` is non-ASCII only, so an ASCII sign missing from
   `readable` passes through unchanged.
3. `SymbolNormalizer` already contains `("@", "собака")` and
   `URLPathNormalizer` uses the same word for `@` inside an email or URL.

Today `@` is not in the leftover guard or in `readable`, so a mention survives
as `@`. GigaEdge's voice alphabet has no `@` (the voice `supported_characters`
is `_ ~*.,;:?!-()"` plus Cyrillic), so the readability probe reports it and the
preview blocks synthesis; Silero/TeraTTS drop it, gluing the neighbours.

## Goals / Non-Goals

**Goals**

- No `@` reaches any engine from prose that is not an email/URL/identifier the
  pipeline reads itself.
- The reading matches the existing table entry: «собака», one word with spaces
  on both sides.
- Email readings stay byte-identical.
- The dirty tree's existing tests and golden fixtures stay green.

**Non-Goals**

- Changing how `@` is read inside emails, URLs, inline code or code blocks.
- Introducing a special mention syntax or dropping the word «собака» for
  `@nickname`.
- Other ASCII signs (`~` outside approximations, a lone backtick in prose).

## Decisions

### D1. Read `@` in the leftover-symbol phase, not a new phase

`read_leftover_symbols` is the single gate for every sign a phase did not
narrate and the place that already speaks `#`, `^`, `=`, `/`, `&` and the
LaTeX placeholders per sign. Adding `'@'` to its `readable` match makes the
existing `_ => self.symbol_reading(character, end - index)` arm look the word
up in `SYMBOLS` and pad it with spaces.

Rejected: a dedicated `@` phase before identifiers. Email detection must stay
first, and a second replacement pass for one character would duplicate the
padding logic the leftover loop already has. Rejected: dropping `@` as a word
boundary like `_` and `$`. The table defines its spoken name and emails already
say «собака»; silently dropping would lose the mention sign between words.

### D2. Add `@` to the early-return guard too

The guard returns early when none of its listed characters is present; without
`@` in it, a text containing only `@` would skip the pass. Both the guard and
the `readable` match must list the sign, mirroring every other sign the pass
owns.

### D3. Email/the URL phase stays the owner of address `@`

The email regex runs in Phase 7, before the leftover phase, and rewrites the
whole address into the «собака» form; the leftover phase never sees that `@`.
A URL path segment `@user` is also consumed by the URL phase (it reads `@` as
«собака» inside a segment). Inline code already reads an isolated `@` from the
shared table. Only prose `@` that survived all phases reaches the new reading.

## Risks / Trade-offs

- [Reading noise for `@username`] Every mention now says «собака» before the
  handle: `by @tianyicui` → «би собака тианиикуи». That is the existing
  email/URL convention for `@` and is better than an unreadable character that
  blocks the preview or glues the handle to the preceding word.
- [TeraTTS output] TeraTTS keeps Latin prose native but its indexer also has
  no `@`; with the fix its output gains the same «собака» word between Latin
  words, which the model can read.
- [Golden fixtures] No existing fixture contains a literal `@` in expected
  output (only `email`, whose reading is unchanged), so only the new fixture is
  added; `golden` and `span_invariants` stay green.
