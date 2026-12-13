## Context

The pipeline hands the engine the text its phases produced. Two passes decide what
happens to "structure": the structural pass strips Markdown (`#`, blockquotes,
emphasis, `*`/`+` list bullets) before any narrating phase, and the leftover-symbol
pass at the very end owns the characters that survived everything else (`/`, `=`,
`*`, `_`, `<`, `>`, `(`, `)`, `{`, `}`, `$`, `\`) — reading them as words where a
reading exists, dropping them as a word boundary where it does not.

Both passes enumerate characters by hand. Everything that is not on a list reaches
the engine, and a `Charset::ModelAlphabet` profile reports the first such character
as unreadable, which replaces the preview with the error card. The two reports in
`bug-reports/` show the two shapes of the same hole: `•` bullets (8 per article) and
pictographs/relational glyphs on a math page (`✔`, `✘`, `▶`, `●`, `∖`, `∘`, `≅`), on
top of `ℝ`/`ⁿ`/`₁` which need a reading and are out of scope here.

## Goals / Non-Goals

**Goals:**

- A pasted document whose structure is written with Unicode bullet glyphs normalizes
  to plain Russian text.
- A non-ASCII symbol that no phase reads becomes a word boundary; it never reaches
  the engine.
- The engine contract stays engine-agnostic: the pipeline does not learn any model's
  alphabet.

**Non-Goals:**

- Readings for letterlike letters and super/subscripts (separate change).
- Code-block fence detection and version tails (separate defects).
- Touching the preview gate or any engine frontend.

## Decisions

**1. Strip the bullet glyph set in the structural pass, not only in the leftover pass.**
`re_md_bullet` (`tts-normalize/src/pipeline/mod.rs:127`) gains `• ‣ ⁃ ◦ ▪ ▫`. The
alternative — let the catch-all rule below turn the marker into a space — was
rejected: it leaves a leading space on every list line and the structural pass is
where Markdown structure belongs (`-` is excluded there for the same reason it is
excluded today: it is the dialogue dash).

**2. The leftover pass gets a catch-all for non-ASCII glyphs instead of a longer list.**
After the existing branches in `read_leftover_symbols` (`mod.rs:1060`), a character
is replaced by a word boundary when it is outside ASCII, is neither alphanumeric nor
whitespace, is not a combining mark, and no earlier phase read it. Alternatives
rejected: extending the fixed list (grows with every report, misses the next glyph);
dropping ASCII signs too (the native route pins `%` and `|` as speech — the profile,
not the pipeline, decides those); and gating the rule on `Charset::ModelAlphabet`
(the spec declares `charset` as data no pipeline phase reads, and filtering to the
alphabet is the adapter's job — a pipeline rule keyed on it would move that decision
into the wrong layer).

**3. Replacement, not deletion, between word characters.**
A dropped glyph between two non-space characters becomes one space; next to a space
or at a line boundary it is removed and the neighbouring space collapses — the same
rule `_` and `*` already follow, so `множество ∖ пустое` stays two words and
`✔ провал` keeps one.

**4. Placeholders, combining marks and stress marks are exempt.**
A `Reading::Native` code block sits behind a U+E000..U+F8FF placeholder until the
finished mapping splices the original text back (`mod.rs:985`); the catch-all must
skip that range or it would erase the block. A combining mark (U+0300..U+036F) is
part of the letter before it, not structure. A stress `+` is emitted by an earlier
branch and never reaches the catch-all, which the fixture pins.

**5. Character mapping spans the whole replacement.**
Each dropped glyph maps its source range to the space it becomes, exactly like the
existing left-over branches, so word highlighting keeps pointing at the source.

## Risks / Trade-offs

- [A legitimate glyph is silently dropped] → only non-ASCII characters no table
  reads are dropped; the project's rule is "imitate a competent reading", and a
  glyph with no reading cannot be imitated.
- [A decomposable letter loses its accent] → combining marks are exempt.
- [Mapping drift breaks the preview highlight] → the branch builds the char map from
  the replaced range in the same way the `_` branch does; the golden fixtures assert
  the mapping for both new cases.
- [Placeholder corruption inside a native code block] → explicit range skip plus the
  existing native-block tests.

## Open Questions

None. `●` and `▶` at the start of a line stay separators rather than list markers:
no report needs them spoken, and the guard already keeps them out of the engine.
