## Context

The decoder has to run inside the `TrackedText` pass to keep the character
mapping back to the document; a pre-pass on the input string would shift the
offsets the app uses for word highlighting. That constrains the design in one
place: the tracker refuses to rewrite an already-replaced region, so a decoded
character cannot be left for a later phase to read.

The path regex is a plain alternation with a closure that filters false
positives (`/2` in `HTTP/2` is not a path). A drive-prefixed form fits the same
shape, so it joins the alternation instead of getting its own phase, and the
path predicate widens to recognize it — the inline-code path route decides with
the same predicate, so a Windows path in backticks reads the same way.

## Goals / Non-Goals

**Goals**

- Every HTML entity a pasted document carries reads as speech, and no entity
  leaves `&` in the engine text.
- A drive-prefixed path reads the way the spec already promised, with both
  profiles, from prose and from inline code.
- A leftover backslash becomes a word boundary instead of blocking synthesis.

**Non-Goals**

- Decoding entities outside the pipeline (the app does not pre-parse input).
- Reading HTML tags as elements: `<div>` keeps its «меньше див больше» reading,
  already fixed by the spec's "Pasted markup tag is narrated" scenario.
- Reading a UNC prefix (`\\server\share`) as a path; it falls through to the
  leftover phase, where each backslash becomes a boundary.

## Decisions

1. **Decode to speech, not to a character.** `&amp;` cannot become `&` and rely
   on the later symbol phase: the phase's `replace` is refused inside a replaced
   region. `speak_entity` therefore returns the reading directly, and
   `entity_char_reading` maps the character a numeric entity encodes — a digit
   through `digit_word`, an ASCII letter through `letter_name`, a dash, quote or
   ellipsis to the form the later phases would have produced, anything else to a
   space. The decoder's whitespace padding is a word boundary; the engine
   ignores the extra space.
2. **Named entities use the symbol table's wording.** `&amp;` produces
   «амперсанд», the same word a literal `&` gets, so the two paths cannot drift.
   The inline-code route consults the same table for a span that is a bare
   symbol: the code-word chain passes an unrecognized character through, and the
   span is a replaced region no later phase can rewrite.
3. **`%` and `\` are treated differently.** A percentage keeps `%` because a
   native profile reads it; a backslash outside a path is not meaningful to any
   engine, so the leftover phase drops it as a boundary. Inside a path the path
   phase consumes the token first, so the two rules cannot fight.
4. **The path predicate widens, the regex gains one alternative.** Both the
   prose phase and the inline-code phase ask `is_filesystem_path`, so the fix is
   one predicate plus one alternative rather than a new phase.

## Risks / Trade-offs

- An entity that decodes to a non-speech symbol (copyright, trademark) reads as
  nothing rather than as a made-up word; keeping it would block the engine.
- A rare numeric entity for a digit reads the digit by name («один»), which is
  right for a standalone entity and slightly off inside a longer number; the
  encoding itself is how such a document reaches us.
