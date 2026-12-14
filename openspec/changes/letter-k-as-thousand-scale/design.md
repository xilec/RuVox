## Context

`parse_plain` deliberately rejects a number glued to a letter, so the mixed-token
(abbreviation) phase reads `46k` as the digits plus the letter's name. The
numeric layer only takes a letter run under an approximation prefix, where the
prefix is the thing that needs the digits read (`~3B` → «около трёх би»).

A lower-case `k` is not a letter name in that position: it is the thousand
scale, the same construct as the word «тыс.», which the layer already parses as
`TrailingKind::Scale(Scale::Thousand)` and already reads with a declined noun.

## Goals / Non-Goals

**Goals**

- `30k`, `46k`, `1k` read the count plus «тысяча/тысячи/тысяч», agreeing with the
  number.
- The same scale works under a prefix (`~30k`) and on a range whose right bound
  carries it (`30–35k`, `~30–35k`).
- An upper-case `K` and every other letter run keep their current reading.

**Non-Goals**

- A decimal (`3.5k`), an identifier tail (`30kb`) and a digit after the run
  (`30k2`).
- `M`/`B` as million/billion: ambiguous in prose, a separate decision.

## Decisions

### D1. The scale is a trailing construct, not a letter run

`k` becomes `TrailingKind::Scale(Scale::Thousand)`, the same trailing the word
«тыс.» produces. The reading then comes from `read_scale`, so the noun agrees
with the count without new morphology: `1k` → «тысяча» (a lone scale word drops
the leading one, as «1 тыс.» does), `2k` → «две тысячи», `46k` → «сорок шесть
тысяч», and the range reader speaks the shared trailing in the genitive plural
(«от тридцати до тридцати пяти тысяч»).

Storing it as `Number.letters` would have kept the raw letter name path, which
cannot decline «тысяча» by gender and count.

### D2. Only a bare lower-case `k` right after a plain integer

`scale_run` matches exactly one `k`, only in lower case, and only when the next
character does not continue the token (a letter, a digit or an underscore).
`4K` is a resolution standard and `30kb` a size, so both keep their own reading;
`M`/`B` stay out of scope. The run is claimed regardless of the approximation
mode, because the scale is the whole point of the token — unlike `3B`, whose
meaning depends on the prefix.

### D3. The range claims the scale for its right bound

A range shares one trailing, so the right bound's `k` is attached to the range,
and the existing `read_range` scale arm renders it once. That also fixes the
left bound of `30–35k`, which used to stay as raw digits. The claim requires
both bounds to be plain integers, so a range the reader cannot fully decline
never takes the scale and keeps its previous reading.

## Risks / Trade-offs

- [A token that means kilometres or a shorthand in a specific text] → the scale
  is claimed only for a plain integer and only in lower case; a false positive
  reads a count as thousands, which is the same risk the word «тыс.» already
  carries.
- [A behavior change for existing output] → `46k` and `~30k` change their
  reading; the corpus cases that pinned the letter name are updated in the same
  change, so the drift is intentional and visible in review.
- [The English route] → a scale trailing makes the construct a measurement, so
  the English reader renders "thirty thousand" on the narrated route and the
  Russian reading keeps it on the native route; no span is lost.
