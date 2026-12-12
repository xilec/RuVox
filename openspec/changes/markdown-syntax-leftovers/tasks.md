## 1. Markdown structure

- [x] 1.1 Recognize `~~~` fences like ``` fences in the code-block phase.
- [x] 1.2 Unescape `\*` and the rest of the punctuation before the emphasis
      scan, so an escaped delimiter never pairs as markup.
- [x] 1.3 Strip images, reference links and their definition lines; drop
      task-list checkboxes and footnote labels while keeping their text.
- [x] 1.4 Drop setext underlines and thematic-break lines.
- [x] 1.5 Strip strikethrough, autolink brackets, template markers and math
      delimiters (with the price guard).

## 2. Remaining characters

- [x] 2.1 Read `#` before a digit as «номер» and any other hash as «решётка»
      in the leftover-symbol phase, decided on the source text.
- [x] 2.2 Drop a surviving `[`, `]`, `{`, `}`, `$` as a word boundary.

## 3. Tests and docs

- [x] 3.1 Regression test: 24 Markdown constructs through the GigaEdge
      profile, no character outside its alphabet.
- [x] 3.2 Pinned readings for setext, tilde fence, strikethrough, reference
      link, task list, footnote, escape, hash reference, autolink, math and
      template.
- [x] 3.3 Confirm the report from #446 normalizes with no unreadable
      character and reads «номер триста шестьдесят».
- [ ] 3.4 `openspec validate markdown-syntax-leftovers --strict`.
- [ ] 3.5 Archive the change and commit the synced spec.
