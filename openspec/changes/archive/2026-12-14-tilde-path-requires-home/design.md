## Context

`re_path` in the pipeline runs in the URL/path phase, before the numeric span
phase, and matches `[~/][a-zA-Z0-9_./\-]+`: a leading `~` or `/` followed by
path characters. The branch exists for home paths (`~/Documents/report.pdf`),
and it is one character class away from every token that a tilde happens to
precede.

`~1/2` is such a token: the numeric layer parses it correctly into a fraction
with an approximation prefix, but the path phase consumes the text first, the
path reader splits it on `/`, and the leading `~1` segment is not a home
directory, so the output keeps a literal `~`.

## Goals / Non-Goals

**Goals**

- `~1/2` reads «около одной второй».
- `~/.config/settings.json` keeps reading as a home path.

**Non-Goals**

- `~user/path` support; the shape is rare and previously read with a literal `~`
  segment anyway.

## Decisions

### D1. The regex, not the path reader

The path reader already renders a `~` segment as «тильда»; the problem is which
tokens reach it. Tightening the regex is the smaller change and keeps the reader
honest: a token is a path because it names one, not because a symbol opens it.
The reader gains nothing from a per-call check on the first segment.

### D2. `~\` matches too, and the inline-code check follows the same rule

The Windows branch of the requirement reads `~` as a home directory as well, and
a backslash root is as valid there as a forward slash. Both separators therefore
open the tilde alternative. `is_filesystem_path`, which decides an inline-code
token, applies the same root: a spec that promises one rule cannot leave the
other phase reading `~user/file` as a path.

## Risks / Trade-offs

- [A real `~user/path` in prose] → it stops being read as a path and falls back
  to symbol-by-symbol reading, which is the same outcome the path reader already
  produced for its unknown first segment.
- [A path regex change is easy to over-tighten] → the corpus and the golden
  fixture `inline_code_path` both pin `~/`-rooted reading, and the new corpus
  case pins the fraction.
