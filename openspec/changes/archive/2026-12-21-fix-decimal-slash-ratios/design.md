## Context

The report's character is a digit the engine cannot read, so the fix must
remove every digit from the narrated GigaEdge/Silero output of the source, not
just the reported index. The numeric layer already owns slash ratios without a
simple fraction and treats slash as a guard against paths and identifiers. Two
seams failed: the parser stopped at a comma fraction and could also consume a
comma fraction after a slash group, and the digit-start guard rejected a digit
after every slash even when no later phase owned it.

## Decisions

### D1. Ratio sides carry their own decimal tail

`Number.slash_groups` becomes `Vec<RatioSide>`, where a side stores its integer
run and an optional comma or dot fraction. A slash may follow an integer, a
comma decimal or a single dot decimal; a version (two or more dot groups) keeps
its reading. The parser lets a slash continue after a comma fraction and lets a
slash group carry its own decimal tail, so `60,1/65,6` and `1/65,6` are one
span. Simple fractions still require an integer left side and an integer
denominator; otherwise every side is read as a whole quantity around «слэш».

### D2. Decimal sides keep their existing registers

A comma side reads through the same natural-fraction reader as a standalone
decimal (`56,5` → «пятьдесят шесть с половиной», `57,3` → «пятьдесят семь
целых три десятых»); a dot side reads through the dotted technical reader
(`60.1` → «шестьдесят точка один»). A trailing percent, unit, currency or scale
attaches to the final side through the existing trailing reader, so decimal
ratios do not lose their unit. A dot decimal before a scale keeps the existing
natural-fraction scale reading, so `60.1/65.6 тыс.` reads the final side as
«шестьдесят пять целых шесть десятых тысячи». A side of three or more digits
whose integer part has a leading zero, or exceeds the cardinal range, reads
digit by digit, matching the other ratio sides, and still keeps its trailing
construct.

### D3. The slash guard leaves only abbreviation tokens

The digit-start guard rejected every digit after `/` because paths, identifiers
and `HTTP/2` used to rely on later phases. URLs and rooted paths are consumed
earlier; the only remaining later owner is the alphanumeric abbreviation phase,
whose slash branch is an all-caps run of at least two letters followed by
digits and optional dot groups. The guard now skips a digit only when the slash
closes that shape and claims the digit otherwise. `A/1`, `foo/2` and `60,1/65,6`
then reach the numeric or prose phases; `HTTP/2` and `HTTP/1.1` still reach the
abbreviation phase whole. The abbreviation phase consumes dotted versions
(`HTTP/1.1`, `HTTP2.0`, `IPv6.1`), and its reader names each dot as «точка», so
no dotted tail leaks raw digits. The guard tests the abbreviation phase's own
slash regex branch, so the two cannot drift.

## Risks / Trade-offs

- [Standalone `A/1` in an English-only sentence] The number still reads in
  English (`уан`) because the existing English-context rule sees no Cyrillic in
  the sentence; inside the reported Russian article the sentence has Cyrillic and
  reads `один`.
- [Decimal ratios in English context] The numeric layer already keeps comma
  decimals and slash fractions Russian; a decimal ratio follows that rule.
- [Dot decimal ratios] A single dot group followed by `/digits` now becomes a
  ratio instead of a dotted version chain. A version with two or more dot groups
  keeps its old reading.
