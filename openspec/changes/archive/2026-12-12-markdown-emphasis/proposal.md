## Why

GigaEdge refused to synthesize a Russian memorandum that contained `**bold**`
markers ([#441](https://github.com/xilec/RuVox/issues/441)): the model alphabet
has no `*`, the preview's readability probe named the character unreadable, and
the whole text was blocked behind the "Синтезировать" gate with nothing the user
could do except edit the paste by hand. On the engines whose contract accepts
any character the markers are dropped silently instead, so the spoken sentence
loses the word boundary a bold word stood at (`слово**склейка**слово` glued into
one token).

The Markdown phase already strips headings, blockquotes, links and
numbered-list markers; emphasis is the one structure nobody consumed. Markdown
is the primary authoring format of the workflow RuVox targets, so a pasted
article almost always carries `**bold**` and `_italic_`, and a `*`/`+` bullet is
spoken as "умножить"/"плюс" today.

## What Changes

- A new normalizer, `emphasis`, runs first in the Markdown phase: it pairs `*`
  and `_` delimiter runs by CommonMark flanking and removes the matched pair,
  writing a space only where the removed run sat against a word character.
- An intraword underscore never opens emphasis (`get_user_data` stays one
  identifier), a pair never spans a blank line, and a pair crosses a line break
  only when neither run could also play the other role — so a stray `**kwargs`
  opener cannot capture the opener of a real pair on the next line.
- `*` and `+` list bullets are stripped as structure; a leading `-` is not,
  because it is also the dialogue dash the dash phase owns.
- The leftover-symbol phase narrates what survived: an unspaced `*` between two
  word characters with a digit on one side keeps its multiplication reading
  (`2*3` → "умножить", `x**2` → "степень"), any other star is dropped as a word
  boundary, and a surviving `_` is dropped the same way.
- The engine text invariant grows `*` (and bans `_`), the reader's markup
  sweep covers both characters, and the two corpus year cases plus the
  `teratts/shell_redirect` golden fixture stop pinning a literal `*` in the
  output.
- A golden fixture pins the emphasis readings and the character mapping of the
  inserted spaces end to end.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: the "Markdown constructs" requirement gains emphasis and
  bullet stripping with its scenarios; "Operators and special symbols (Piper
  retired)" gains the leftover `*`/`_` rule and the extended engine-text
  invariant; "Years, ordinals, and decades" loses the claim that emphasis
  markup survives into the output.

## Impact

- `tts-normalize/src/pipeline/normalizers/emphasis.rs` (new) and
  `pipeline/mod.rs` (phase call, bullet regex, leftover pass).
- `tts-normalize/src/pipeline/tests.rs`: the cross-profile markup invariant and
  a new end-to-end emphasis test.
- `tts-normalize/tests/corpus/dates.toml`: the two bolded year cases now expect
  the stripped reading.
- `src-tauri/tests/fixtures/pipeline/`: one new golden fixture, and the
  `teratts/shell_redirect` expectation and char map (a literal `*` in the
  output is exactly this bug class).
- No API, profile, engine or UI change. `2*3`, globs and snake_case keep their
  current readings; only markup that reached the engine changes.

## Non-goals

- A full CommonMark parser. The pass needs emphasis and bullets, not code spans,
  HTML or patterns — those either never reach it or are already owned by an
  earlier phase.
- Touching the `-` bullet. A leading `-` is both a list marker and the dialogue
  dash; the dash phase already gives it a pause, and stripping it would change
  plain prose reading.
- Renaming or re-reading the emphasis inside a native code-block span: the span
  is restored after every narrating phase, so its delimiters are the adapter's
  business.
