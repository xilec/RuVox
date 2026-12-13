# Latin tokens with digits

## Context

The identifier phase runs one regex per shape and reads each match with the
code normalizer. The scans are deliberately narrow so a digit that belongs to
another phase is not stolen: a version prefix (`v1.2`), a hash, a path, a unit
(`100MB`) and a plain number all have their own owners.

Two tokens fell between the scans:

- `Wav2Vec2` / `Wav2vec` / `Wave2Vec2` — letters, a digit, more letters. The
  camel scans need a letter after every capital (`Wav2Vec` has a digit there),
  `re_mixed_case_alnum` needs the digits at the end, `re_alnum_tail` needs two
  capitals up front.
- `GLM-5.3` — the kebab scan claimed `GLM-5` and stopped at the dot.

## Goals / Non-Goals

**Goals:**

- A Latin alphanumeric token is read by some identifier scan, so a Latin letter
  never reaches an engine that lacks one.
- The reading keeps the shape evidence: an acronym stays spelled as before, a
  dotted version keeps «точка».

**Non-Goals:**

- Reading every Latin word in prose — the English phase owns words, this change
  only covers tokens with digits.
- Changing the numeral rules for `utf8`, `H264` or `x86` (no letter after the
  digit; another scan owns those).

## Decisions

**1. A new scan for a digit inside the letter run.**
`re_digit_inside` matches `\b([A-Za-z]+[0-9](?:[A-Za-z0-9]*[A-Za-z])[A-Za-z0-9]*)\b`
and runs last, after the specific scans, so it only claims what nothing else
did. It reads through `normalize_camel_case`, which already splits a letter run
and reads digit runs.

**2. An all-caps match is read in its lower-case form.**
`WAV2VEC` is an acronym with a digit; the declaration already read it as
«вав два век». Lowering the token before the identifier reading keeps that
result instead of spelling the letters («дабл ю эй ви…»), which is what the
camel splitter does with a run it cannot split.

**3. The kebab scan takes an optional dotted numeric tail.**
`(?:-[a-zA-Z0-9]+)+(?:\.[0-9]+)*` claims `GLM-5.3` as a whole; the kebab
normalizer splits on `-` and the dotted part goes to `read_mixed_part`, which
reads the dot as «точка». A trailing non-numeric dot (`GLM-5.txt`) stays
outside the token.

## Risks / Trade-offs

- The new scan is broad by design; a false positive costs one transliteration
  of a token nobody reads as a word anyway, and the scans before it keep their
  shapes.
- `WAV2VEC` losing its letter-by-letter form is a deliberate exception to the
  acronym rule: a token with a digit is a name, not an initialism.
