## Context

The normalization pipeline must leave a Russian-only engine nothing it cannot
read. English rendering is split between two phases: the identifier phase
claims camelCase, PascalCase, snake_case and kebab-case tokens and reads their
parts; the English phase reads prose words, and its letter-digit rule splits a
token like `p95` or `sha256` into letter and digit runs. Every scan is a regex
over the tracked text, so a token none of the patterns matches keeps its Latin
and, on an alphabet-gated engine, blocks the whole document.

`Qwen4` is such a token ([#450](https://github.com/xilec/RuVox/issues/450)): the
English word scan needs a word boundary that a digit does not provide, and the
letter-digit rule requires the whole letter run to be one case. The identifier
patterns end on a word boundary too, so a numeric suffix disqualifies the token
there as well.

## Goals / Non-Goals

**Goals**

- A Latin token whose letter run mixes cases and ends with a digit run reads in
  Russian on every narrated profile, with the digit run as numerals.
- The same holds for an all-caps run with a digit and a lower-case tail.
- The native route keeps the token and marks it as an identifier, like `p95`.
- Every reading the letter-digit rule already owns is byte-identical.

**Non-Goals**

- Touching `re_camel_lower` / `re_pascal`: they also feed span annotation, and
  widening their captures would change what counts as a pure-letter identifier.
- A lowercase word glued to digits (`qwen4`) or an all-caps run (`H264`): both
  already read through the letter-digit rule.
- Any shape whose digit run is followed by an upper-case tail (`Qwen4X`).

## Decisions

### Decision: the identifier phase owns the token, not the English phase

The letter run is an identifier (`getUserData`, `ChatGPT`, `Qwen` in the
title-case sense the project already treats as a Pascal-style name), and the
identifier chain already reads digits inside a part (`read_mixed_part`). The
English chain would read `getUserData` as one transliterated word — «гетюзердата»
instead of «гет юзер дата» — so handing the token to `mixed_alnum_reading`
would silently corrupt every camelCase name.

### Decision: two separate owner patterns instead of widening the existing ones

`re_camel_lower` and `re_pascal` are also the contract for span annotation on
the native route (`find_identifier_ranges`); an optional digit suffix inside
them would make a digit run part of "an identifier" for every caller. A
dedicated `re_mixed_case_alnum` keeps the ownership explicit and leaves the
pure-letter patterns byte-identical:

```text
\b(?:[A-Za-z]*[A-Z][A-Za-z]*[a-z][A-Za-z]*|[A-Za-z]*[a-z][A-Za-z]*[A-Z][A-Za-z]*)\d+(?:\.\d+)*\b
```

The alternation is the "letter run carries both cases" condition spelled out
without look-around (the `regex` crate has none): one branch for an upper-case
letter before a lower-case one, one for the reverse. `re_alnum_tail`
(`\b[A-Z]{2,}\d+[a-z]+\b`) covers `GPT4o`, whose letter run is all caps and
whose lower-case tail follows the digits, so the mixed-case condition cannot
see it.

### Decision: a dotted digit run stays one part

`split_camel_case` used to consume digits without the dot, so `Qwen2.5` would
have read «квен два пять». The digit branch now takes `\d+(?:\.\d+)*` as one
part, which `read_part` hands to `read_mixed_part`; that function already reads
a dot between two digit runs as «точка» because of #444, so the version reading
comes for free and stays consistent with `2.5` in prose.

### Decision: the native route annotates the token

Both patterns feed `find_identifier_ranges`, so a Latin-native profile records
the token as a code-identifier span instead of leaving an unannotated Latin
run. The text is unchanged, the number phase does not split it, and the viewer
highlights it like any other identifier.

## Consequences

- `Qwen4`, `Web3`, `getUserData2`, `ChatGPT4` and `GPT4o` read in Russian on
  every narrated profile; the reported article normalizes with no Latin or digit
  left, so GigaEdge's preview no longer blocks it.
- A plain word with a trailing number (`Section2`) now reads «секшн два» instead
  of leaking; that is the same class, and no existing test pinned the leak.
- The native route gains identifier spans where it had none; a profile that
  reads Latin natively is unaffected in text.
- The hex-hash rule, the curated table and the all-lower/all-upper split keep
  their order, so `IPv6`, `H264`, `mp3` and `50c6792` are unchanged.
