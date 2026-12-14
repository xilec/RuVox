## Context

The approximation prefix lives on the number it precedes: `Number.approx`. The
reader turns it into a genitive for the count and a prefix word in front of it
("~30" → «около тридцати», "≈30" → «примерно тридцать»). That works while the
reading is a numeral phrase that can be declined.

Two shapes break the assumption. A date is a separate body (`Body::Date`) with no
place for the prefix, so the symbol survives. A time, a leading-dot number or a
dotted group is a `Number` whose reading is a phrase ("двенадцать часов тридцать
минут", "ноль точка пять"), not a numeral that a genitive can inflect.

## Goals / Non-Goals

**Goals**

- `~10.05.2026` reads «примерно десятое мая две тысячи двадцать шестого года».
- `~12:30`, `~0.5` and `~10.05` keep their own case and read «примерно».
- A declinable number keeps the genitive ("~30" stays «около тридцати»).

**Non-Goals**

- `~3B5` and a glued `~1/2`: both stay unclaimed here.

## Decisions

### D1. The date owns its prefix, the span does not

A `Span`-level prefix field would touch every span literal for one shape. The
`Date` body is the only non-number body the prefix can reach today, and it
already travels as a value, so it carries `approx: Option<Approx>` and
`read_date` renders the word. A future body with the same need repeats the
pattern, and only then is a span-level field worth the churn.

### D2. The genitive needs a declinable head

`Number::has_declinable_head` names the seam: a number with no time, no leading
dot, no dot groups, no ordinal or version suffix and no mixed fraction keeps
today's behaviour; the rest read «примерно» with their own case. The word is
chosen by the construct, not by the symbol: «около двенадцать часов» is
ungrammatical, and «примерно» takes the nominative the reading already has.

### D3. The two remaining shapes are recorded, not half-fixed

`~1/2` parses correctly into a fraction span; a path-shaped span wins the
resolution, which belongs to the URL layer, not to this change. `~3B5` is an
alphanumeric token the numeric layer deliberately leaves alone. Both are named in
the proposal so the class is visible instead of silently dropped.

## Risks / Trade-offs

- [A prefix over a dotted version ("~1.2.3")] → it now reads «примерно один точка
  два точка три» instead of a genitive that never formed; the wording is the same
  one the reading already used, only the prefix word changes.
- [Two prefix wordings for the same symbol] → the symbol still decides the
  meaning ("~" is an approximation, "≈" a comparison, "±" a spread); only the
  case follows the construct. The spec states the rule instead of leaving it
  implicit.
