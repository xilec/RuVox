## Context

`parse_plain` returns `None` when a parsed number is followed by a Latin letter
run unless the caller is an approximation prefix (`Letters::Allowed`). For
`4.5M` that rejection is deliberate, but it leaves the whole token to the
alphanumeric phase, which only matches `5M` (the decimal dot is a token
boundary) and leaves `4.`. `parse_leading_dot` has no letter guard, so `.5`
is claimed while its `M` remains glued to the replacement word.

The spaced forms already read correctly: `4.5 M` → «четыре точка пять эм»,
`1,5 M` → «полтора эм», `.5 M` → «ноль точка пять эм». The glued forms should
produce the same output. A range whose bounds are decimals fails in the same
way: `1.5–2.5M` leaves the left bound as raw digits because the range branch
shares a run only between plain integers. Its spaced form, `1.5–2.5 M`, reads
«от полутора до двух с половиной эм».

## Goals / Non-Goals

**Goals**

- A decimal (dot, comma or leading-dot) with a glued Latin letter run reads as
  one span, identical to the spaced form.
- A decimal-bound range shares one glued run and reads both bounds plus the
  letters' names once (`1.5–2.5M токенов`).
- The exact reported text (`4.5M токенов`) no longer leaves a digit for
  GigaEdge.

**Non-Goals**

- Scale meanings for `M`/`B`; the letters keep their names.
- Letter runs continued by a digit (`4.5M2`) or dotted versions (`1.2.3beta`).
- A decimal inside an identifier-like token (`Qwen4.5M`).

## Decisions

### D1. The numeric layer owns the decimal plus its letter run

The reader already renders a number and appends the letter names for an
approximation prefix. Claiming the run for a decimal reuses that path and
keeps the comma-fraction, dotted and leading-dot readers consistent with the
spaced form. Extending `re_mixed_alnum` to include dots was rejected: it would
duplicate the number reading for each decimal shape and would not preserve the
comma-fraction output.

### D2. Only a decimal claims a prefix-less run

A new `Number::is_decimal` predicate is true for a comma fraction, a single
dot group or a leading-dot decimal, and false for a plain integer, a dotted
version, a time, a slash, an ordinal or a half. `parse_plain` and
`parse_leading_dot` claim a letter run only when `trailing` is empty and the
number is decimal, so plain integers (`3B`, `30k`) stay with the abbreviation
layer. The range branch of `parse_plain` shares one run when both bounds are
plain integers or decimals (`is_plain_or_decimal`): `30–35B` keeps working and
`1.5–2.5M` matches `1.5–2.5 M`.

### D3. The existing letter-run guard stays

`letter_run` already refuses a run continued by an alphanumeric character or
an underscore. A token like `4.5M2` therefore keeps its current reading; the
change's Non-goals name that shape.

### D4. Validation is a full-text pass, not a single-row check

The preview reports only the first unreadable character. The post-fix rule
therefore requires the whole original source text to be audited after the
fix, and repeated until no unreadable character remains for the engine in the
report. The wording moves out of the skill's buried Rules tail into a named
mandatory section, and the conventions and PR template point at it. The rule
exempts native code/identifier spans that a Latin-reading engine (TeraTTS)
reads itself.
