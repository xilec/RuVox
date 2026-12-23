## Why

A GigaEdge normalization report points at `@` (U+0040) in the sentence
«Improved composer statistics: generation speed now appears after the first
Session step finishes, and turn and step counts come from Session stats. by
@tianyicui» — the GitHub author credit RuVox release notes and changelogs
commonly contain. The collected source text is saved to
`/home/evgen/.local/share/ruvox/bug-reports/2026-12-23T16-20-01.txt`.

`SymbolNormalizer` already maps `@` to «собака», and email addresses already
read their `@` through that table, but the leftover-symbol phase never reads a
lone `@` in prose: it is not in the `readable` set, and `is_unread_symbol`
deliberately excludes ASCII. The sign therefore survives normalization as a
literal `@`, which no engine alphabet contains — GigaEdge blocks the preview
with the «Символ вне алфавита движка» card, and Silero silently drops the
character and glues its neighbours («би тианиикуи» instead of «би собака
тианиикуи»).

## What Changes

- The leftover-symbol phase SHALL read a surviving `@` as «собака» on every
  profile, using the shared `SYMBOLS` table entry (the same reading email
  addresses use), surrounded by spaces. This covers mentions (`@tianyicui`),
  at-sign separators (`foo @ bar`) and a bare `@`.
- Email addresses keep their existing reading (`user@example.com` →
  «юзер собака экзампл точка ком»): the email phase consumes their `@` before
  the leftover phase runs.
- No engine profile, alphabet or API changes.

## Non-goals

- Changing `@` in URLs, inline code or code blocks, which their own phases
  already read (`/` path segments read `@` as «собака»; inline code reads the
  isolated symbol from the shared table).
- Adding a dedicated mention detector that would skip the word «собака» for
  `@username`; the pipeline transliterates rather than interprets, and the
  email rule already speaks `@` as «собака».
- Fixing other ASCII signs that survive the leftover phase (`~` outside
  approximations, a lone backtick in prose); they are outside this report.

## Capabilities

### Modified Capabilities

- `text-pipeline`: the leftover-symbol phase reads `@` as «собака» on every
  profile; the alphabet-gated invariants can no longer receive a stray `@`.

## Impact

- `tts-normalize/src/pipeline/mod.rs` — add `@` to the leftover-symbol early
  return guard and to the `readable` set of `read_leftover_symbols`.
- `tts-normalize/src/pipeline/tests.rs` — unit test pinning the reading for
  GigaEdge, Silero Native and TeraTTS profiles.
- `src-tauri/tests/fixtures/pipeline/gigaedge/at_sign_mention.*` — GigaEdge
  golden fixture from the reported sentence.
- `openspec/specs/text-pipeline/spec.md` — spec delta and archived change.
- `CHANGELOG.md` — `[Unreleased]` note.
