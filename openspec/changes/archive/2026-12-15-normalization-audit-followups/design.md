## Context

The three defects sit on different pipeline seams and share a common symptom:
the narrated output still contains a fragment the engine cannot read, or reads a
separator as structure. The audit report was produced with the real profiles, so
the fix has to be verified the same way, not only at the unit level.

## Decisions

### D1. Ratio fallback reads every side with the cardinal register

`read_slash` currently calls `morphology::simple_fraction`, which only names
denominators 2–10. When it returns `None`, the numeric span is not replaced and
the `23/28` digits survive to the model alphabet; the leftover symbol phase then
speaks only the slash. The reader therefore falls back to
`morphology::count` for the numerator and every slash group, joining them with
«слэш». A chain (`13/22/24`) is not a simple fraction even if its first
denominator is small, so the simple-fraction branch requires exactly one slash
group. A trailing measurement is read as a count of the final denominator
(`23/28 %` -> «…двадцать восемь процентов»), keeping the unit agreement that the
ratio would otherwise lose. Values above the cardinal range keep the existing
digit-by-digit reading.

### D2. A path boundary is Unicode-aware, and sentence punctuation is not an extension

The path regex has no lookbehind, so its closure rejects a match whose preceding
character is a word character. The old ASCII byte check missed Cyrillic: the
`/` in `ветки/worktree` was read as the root of a path and the replacement had
no separating space, producing a glued «веткислэш». The check now uses the
previous Unicode scalar and `is_alphanumeric() || '_'`, and the unmatched slash
falls through to the leftover-symbol phase, which supplies the surrounding
spaces. The path regex also consumes a sentence period at the end of a segment
(`/OpenSpec.`); splitting trailing punctuation before `normalize_filepath` keeps
the period silent and still allows a real extension (`file.txt`) in the middle
of the path. Rooted paths after whitespace or punctuation keep their existing
reading.

### D3. Hex hashes are resolved before identifiers

`hex_hash_reading` already implements the requirement, but it lived in the
English phase after the identifier phase claimed `b7cd7a19` and split its digit
runs as numbers. A dedicated phase runs before the alphanumeric abbreviation
phase on `narrate_identifiers && expand_digits`: it finds every hash-shaped token
with one shared `is_commit_hash` predicate, resolves a user-dictionary override
first, and otherwise uses `hex_hash_reading`. Tokens that fail the predicate are
left for the identifier/abbreviation phases. The same predicate and character
reading also live in `CodeIdentifierNormalizer`, where inline code and
hyphen/underscore identifier parts are resolved: `session-b7cd7a19-...` and the
standalone `` `d29bf20` `` therefore never split a hash part into number runs.
The prose phase is gated by the narrated route; the Native prose identifier
route never runs it, so its token stays verbatim and keeps the CodeIdentifier
span. This updates the old inline-code `f34168f` expectation to the letter-name
reading required by `Letter-digit tokens`.

### D4. The audit re-run is a rule, not only a test gate

Corpus and unit cases pin fragments, but the acceptance criterion is the full
source text. `ai/rules/conventions.md` now requires a normalization fix to re-run
`.agents/skills/normalization-audit/scripts/norm-audit.sh` on the original source
text, compare the fixed normalized output against the report, try all profiles,
and record the result. The normalization-audit skill repeats the same rule in
its fix checklist so an agent that loads only the skill sees it too.

## Risks / Trade-offs

- [Prose reading of a camel-case name after a slash] `CI/релиз/доки/OpenSpec.`
  now goes through the English prose rules, where `OpenSpec` splits into
  «оупен спек»; it previously read «опенспек» only because it was (wrongly)
  treated as a path segment. The punctuation and gluing defects are fixed; the
  word split follows the existing camel-case prose contract.
- [A filename ending in punctuation] `/OpenSpec.` is treated as a sentence
  period, not an extension. A literal file with a trailing dot is rare and was
  already ambiguous in prose.
- [Trailing ratio units] The fallback declines the final denominator as a count,
  so `23/28 %` says «двадцать восемь процентов»; a simple fraction keeps its
  adjectival genitive because «одна вторая процента» is not a count.
