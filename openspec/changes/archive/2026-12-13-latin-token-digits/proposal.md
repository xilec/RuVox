# A Latin token with a digit inside it is read

## Why

A pasted article still could not be previewed on GigaEdge: the report named
`W` at line 12 of the source, inside `Wav2Vec2`. The identifier phase has one
scan per shape — camelCase, PascalCase, a mixed-case token with trailing digits,
an all-caps acronym with digits and a lowercase tail — and a letter run whose
digit sits *inside* it (`Wav2vec`, `Wav2Vec2`, `Wave2Vec2`) matched none, so the
Latin token reached an engine without a Latin alphabet.

The same page also ended a sentence with `GLM-5.3.`: the kebab scan claimed
`GLM-5`, left `.3` for the numeric phase (which declines a dot after a letter),
and the digit reached the engine.

## What Changes

- **A Latin token with a digit inside the letter run is read**: a run of letters,
  a digit, then a letter somewhere after it (`Wav2vec`, `Wav2Vec2`,
  `Wave2Vec2`, `MP3player`) goes through the identifier reading. A token in all
  caps is read through its lower-case form, so `WAV2VEC` keeps the word reading
  it already had instead of turning into spelled-out letters.
- **A dotted version after a name belongs to the kebab token**: `GLM-5.3` is one
  token; its dotted tail is read by the numeric part of the identifier reading
  («пять точка три»).
- Shape guards stay: a digit glued to a letter with no letter after it (`utf8`,
  `H264`, `x86`) is not claimed by the new scan, so the identifier scan that
  owns those shapes keeps them.

## Impact

- Affected specs: `text-pipeline` (code identifiers).
- Affected code: `tts-normalize/src/pipeline/mod.rs` (identifier scans).
