## Why

The Markdown sweep (#447) removed the constructs a pasted document carries as
structure, but two characters still reached an alphabet-gated engine:

- An HTML entity kept its ampersand: `&amp;` reads «амперсанд» nowhere, so the
  preview blocked synthesis on `&` (U+0026), which is not in the GigaEdge
  alphabet. `&nbsp;`, `&mdash;` and numeric entities failed the same way, and an
  unknown entity leaked both its name and the ampersand.
- A backslash survived outside a Markdown escape: a LaTeX command (`\alpha`),
  an escape of a non-punctuation character (`\q`) or a drive-prefixed Windows
  path (`C:\tmp\app.yml`) left `\` in the engine text.

The Windows path was a spec gap, not a design decision: the text-pipeline spec
already requires «си двоеточие бэкслэш» for `C:\Users\Admin\file.txt`, while the
path regex only matched rooted POSIX forms and the pipeline test pinned the
unread behavior with a note calling it a pre-existing gap.

## What Changes

- The Markdown pass decodes HTML entities before every content phase, mapping
  each to the reading it produces: `&amp;` «амперсанд», `&lt;`/`&gt` «меньше»/
  «больше», `&nbsp;` a space, `&mdash;` a dash, a numeric entity the letter name,
  digit word or punctuation mark it encodes, an unknown entity dropped.
- A literal `&` that survives the phases reads «амперсанд» from the shared
  symbol table, so an encoded and a literal ampersand read the same. A symbol
  inside an inline-code span names the same way, so `` `&` `` does not keep the
  character the code-word chain passed through.
- The path regex recognizes a drive-prefixed Windows path, and the path phase
  reads it through the same `normalize_filepath` a rooted POSIX path uses.
- A backslash that survived the escape, path and math passes is dropped as a
  word boundary in the leftover phase; `%` stays, because a native profile reads
  a percentage with it.

## Impact

- Affected specs: `text-pipeline` (prose references and structural leftovers).
- Affected code: `tts-normalize/src/pipeline/mod.rs` (entity decoder, path
  regex, path predicate, leftover phase, ampersand reading).
- No API change: `ProcessedText` keeps the same shape and the char mapping back
  to the document stays accurate because the decoder runs inside `TrackedText`.
