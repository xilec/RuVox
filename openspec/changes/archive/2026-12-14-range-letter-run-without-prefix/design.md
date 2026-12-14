## Context

`parse_plain` claims a shared Latin letter run on a range only under an
approximation prefix (`Letters::Allowed`). The prefix was the original trigger
because `~3B` needed the digits read; a range, however, is unambiguous on its
own: both bounds are plain integers and the run is a shared suffix.

The thousand-scale change already claims a lower-case `k` for a range of plain
bounds (`30–35k`), because there the run is a scale word. Every other run stayed
with the abbreviation layer, which leaves the left bound as raw digits.

## Goals / Non-Goals

**Goals**

- `30–35B токенов` reads «от тридцати до тридцати пяти би токенов».
- A compound token whose run a dash continues (`4-35B-A3B`) keeps its reading.

**Non-Goals**

- A single digit+letter token without a prefix (`45B`).
- Scale meanings for `M`/`B`.

## Decisions

### D1. The claim condition is the bounds, not the prefix

The range branch claims the run when the prefix is present (`Allowed`) or when
both bounds are plain integers. A range whose bounds are not plain keeps the
guard that rejects the span, so a half-readable range never claims a run. The
left-bound check exists because `read_range` declines a bound it cannot read;
claiming the run without it would turn a readable token into a dropped span.

### D2. A dash after the run means a compound token

`letter_run` already rejects a run continued by a letter, a digit or an
underscore. A dash is different: `4-35B-A3B` is a model spec, and treating
`35B` as the right bound of a range would cut the name in two. The
prefix-less claim therefore requires the run to end the token; the prefix case
keeps the looser rule, because a prefix in front of a compound name is not a
shape prose produces.

### D3. The run reads in the Russian register on every route

The letters' names come from the shared Russian table, so a range with a run
has no English wording. `english/constructs.rs` already declines a span whose
bounds carry letters, which keeps the construct on the Russian reading — the
same decision as `~3B` in the approximation change. An English reading with
Russian letter names would mix the languages inside one phrase, which is worse
than a correct Russian range inside a transliterated sentence.


## Risks / Trade-offs

- [A range whose run is not really a shared suffix] → the claim needs plain
  integer bounds on both sides and a run that ends the token; anything else
  falls back to the previous reading.
- [An adjacent-count pair with a run] → the pair branch is skipped once letters
  are present (`is_plain_integer` is false), so `2-3B` reads «от двух до трёх
  би» instead of a hyphenated pair; that is a deliberate, readable result.
