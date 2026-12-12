## Why

The emphasis and identifier fixes (#441, #444) removed the first two ways a
pasted Markdown document reached an engine with characters its alphabet cannot
read. A sweep over the rest of the syntax found more of the same class:

- `#360`, an issue reference, kept its hash — the hash is not in any engine
  alphabet, so the preview showed "Символ вне алфавита движка" for `#`
  ([#447](https://github.com/xilec/RuVox/issues/447)).
- Reference links `[текст][1]`, their definition lines, task-list checkboxes
  `- [ ]`, footnotes `[^1]` and image addressing left brackets behind.
- A backslash escape `\*` left the backslash.
- A `~~~` fence was not recognized as code, so its body was narrated as prose
  and its braces reached the engine.
- Setext underlines (`===`) were spoken as «строго равно» three times, and a
  thematic break stayed in the text.
- Strikethrough `~~текст~~`, template markers `{{ … }}` / `{% … %}` and math
  delimiters `$…$` survived as characters.

None of these is a broken reading alone; each one is a card that blocks the
whole document, and the alphabet-gated engines fail the entire text on the
first one.

## What Changes

- The Markdown pass reads the rest of the syntax as structure: escapes,
  images, reference links and their definitions, task lists, footnotes, `~~~`
  fences, setext underlines and thematic breaks, autolinks, strikethrough,
  template markers and math delimiters.
- An issue or pull-request reference (`#360`) reads «номер 360»; any other hash
  keeps the shared symbol table's «решётка».
- A structural character that survives every phase (`[`, `]`, `{`, `}`, `$`)
  is dropped as a word boundary, the same way an unpaired `_` already is. `%`
  and `\` are deliberately left alone: a native profile reads a percentage and
  a Windows path with them.
- A regression test walks 24 Markdown constructs through the GigaEdge profile
  and fails if any output character is outside that voice's alphabet; a second
  test pins the readings of the constructs this change adds.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: the "Markdown constructs" requirement covers the remaining
  syntax, and a new "Prose references and structural leftovers" requirement
  owns the hash reading and the structural characters no engine alphabet
  carries.

## Impact

- `tts-normalize/src/pipeline/mod.rs`: new Markdown patterns and passes, the
  hash reading in the leftover-symbol phase, and the structural characters
  added to its drop set.
- `tts-normalize/src/pipeline/normalizers/code_blocks.rs`: the fence pattern
  accepts `~~~` alongside ```.
- `tts-normalize/src/pipeline/tests.rs`: the construct sweep and the pinned
  readings.
- No API, profile, engine or UI change; golden fixtures are unaffected.

## Non-goals

- Reading HTML tags: `<div>` keeps its «меньше див больше» reading, because the
  spec deliberately speaks a pasted tag instead of dropping it.
- A full CommonMark parser: the passes are pattern-based and cover the syntax a
  pasted document actually carries, not the whole grammar.
- Reading a template's expression as code: `{{ name }}` reads its name, and a
  jinja filter chain between the braces reads as prose.
