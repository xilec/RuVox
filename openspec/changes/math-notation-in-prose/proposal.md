# Math notation in prose reads as words

## Why

The pasted math page still tripped the GigaEdge alphabet after the fenced
drawings were fixed: four `|` from absolute-value bars (`график y = |x|`,
`(t, |t|)`) and two `2` from `[0, 2π)` survived every phase. A bar is a
separator in a formula, not a syllable, and no engine alphabet carries it; `2π`
is a number standing on its own before a Greek letter, not an identifier tail.

## What Changes

- **A bar that survived the table, code and math passes reads as a word
  boundary.** It is dropped like an unreadable glyph, taking a space only where
  it stood between two words. Inside inline code the symbol table still names
  it «пайп».
- **A number directly before a Greek letter is read.** `2π` reads «два пи»,
  `[0, 2π)` reads «ноль, два пи)». The numeric layer declines a digit glued to
  a letter because that is an identifier (`3d`, `42x`); a Greek letter is not
  an identifier part, so the digit stays a number.
- A digit glued to a Latin letter is still declined (`utf8`, `H264`).

## Impact

- Affected specs: `text-pipeline` (leftover symbols, numeric spans).
- Affected code: `tts-normalize/src/pipeline/mod.rs` (leftover-symbol phase),
  `tts-normalize/src/pipeline/numeric/parse.rs` (digit boundary).
- Affected fixtures: `teratts/shell_redirect` — the shell pipe is now a
  boundary instead of a literal bar.
