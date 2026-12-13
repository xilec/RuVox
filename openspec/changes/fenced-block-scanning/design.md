# Fenced code blocks

## Context

The code-block phase removes a fenced block before the narrating phases, so
prose never sees code. The block boundaries came from one regex,
`(?:```|~~~)(\w*)\n(.*?)(?:```|~~~)`, which has three problems a regex cannot
solve: it accepts either fence character as a closer, it matches a fence
anywhere in a line, and it does not check the run length. A drawing that uses
`~~~` as a horizontal separator inside a ``` block therefore ended the block
early.

## Goals / Non-Goals

**Goals:**

- The block is exactly the CommonMark fenced block: same fence character,
  closing run at least as long, both on their own lines.
- A drawing inside a block can carry any character, the other fence included.
- An unclosed fence still consumes the rest of the text (a paste may cut the
  end).

**Non-Goals:**

- Full CommonMark block parsing (indented code blocks, HTML blocks, nested
  fences in list items are out of scope).
- Changing what a block reads like (brief description, full code, native
  placeholder) — only the boundaries move.

## Decisions

**1. A line scanner replaces the regex.**
`fenced_blocks` walks `split_inclusive('\n')`, tracks the open fence
(character, run length, language, byte range) and closes it on a matching
fence line. The scanner returns byte ranges, so the block replacement keeps
working through `replace_byte_ranges`.

**2. The closing line's newline stays.**
The block range ends before the newline that terminates the closing fence, so
the reading is followed by the same line break the text had. A block that runs
to the end of the text has nothing after it.

**3. A fence must start a line.**
CommonMark requires the fence at the start of the line (up to three spaces);
`код:```python` is not a block. The regex accepted it, and one fixture depended
on that shape — the fixture now uses a real block, and the phase matches what a
Markdown renderer shows the user.

## Risks / Trade-offs

- A fence with trailing text after the run (` ```python extra `) is still
  opened (the info string is everything after the run), matching CommonMark's
  permissive info string handling for backtick fences.
- The scanner is linear and allocates one `String` per block; the previous
  regex captured a substring per block, so the cost is the same order.
